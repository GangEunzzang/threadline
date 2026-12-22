use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use tl_core::ports::{PortError, PortResult};

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Value>,
    /// A form-encoded body, as OAuth token endpoints want.
    pub form: Option<String>,
}

impl Request {
    pub fn new(method: &'static str, url: impl Into<String>) -> Self {
        Self { method, url: url.into(), headers: Vec::new(), body: None, form: None }
    }

    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn json(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }

    pub fn form(mut self, pairs: &[(&str, &str)]) -> Self {
        self.form = Some(pairs.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&"));
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    pub status: u16,
    pub body: Value,
}

pub trait Http: Send + Sync {
    fn send(&self, req: &Request) -> PortResult<Response>;
}

/// Sends a request and fails on anything but a 2xx answer, with the host's own message.
pub fn call(http: &dyn Http, req: Request) -> PortResult<Value> {
    let resp = http.send(&req)?;
    if !(200..300).contains(&resp.status) {
        return Err(PortError::new(format!("{} {}: {}", resp.status, req.method, error_text(&resp.body))));
    }
    Ok(resp.body)
}

fn error_text(body: &Value) -> String {
    for key in ["message", "error_description", "error"] {
        match &body[key] {
            Value::String(s) => return s.clone(),
            Value::Object(o) => {
                if let Some(Value::String(s)) = o.get("message") {
                    return s.clone();
                }
            }
            _ => {}
        }
    }
    let text = body.to_string();
    text.chars().take(200).collect()
}

/// curl with every header and the body passed on stdin and in a private file, so tokens never show up in the process list.
pub struct Curl;

static SEQ: AtomicU64 = AtomicU64::new(0);

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Http for Curl {
    fn send(&self, req: &Request) -> PortResult<Response> {
        let mut config = format!("url = {}\nrequest = {}\n", quoted(&req.url), req.method);
        for (k, v) in &req.headers {
            config.push_str(&format!("header = {}\n", quoted(&format!("{k}: {v}"))));
        }
        let payload = match (&req.body, &req.form) {
            (Some(body), _) => Some((body.to_string(), "application/json")),
            (None, Some(form)) => Some((form.clone(), "application/x-www-form-urlencoded")),
            (None, None) => None,
        };
        let file = match payload {
            Some((body, kind)) => {
                let path = std::env::temp_dir().join(format!("threadline-host-{}-{}.json", std::process::id(), SEQ.fetch_add(1, Ordering::SeqCst)));
                std::fs::write(&path, body).map_err(|e| PortError::new(e.to_string()))?;
                config.push_str(&format!("header = \"Content-Type: {kind}\"\n"));
                config.push_str(&format!("data-binary = {}\n", quoted(&format!("@{}", path.display()))));
                Some(path)
            }
            None => None,
        };
        let child = Command::new("curl")
            .args(["-sS", "--max-time", "30", "-w", "\n%header{retry-after}\n%{http_code}", "-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let result = child.map_err(|e| PortError::new(format!("curl: {e}"))).and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(config.as_bytes());
            }
            child.wait_with_output().map_err(|e| PortError::new(e.to_string()))
        });
        if let Some(path) = file {
            let _ = std::fs::remove_file(path);
        }
        let out = result?;
        if !out.status.success() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let (rest, code) = text.rsplit_once('\n').unwrap_or(("", &text));
        let (body, wait) = rest.rsplit_once('\n').unwrap_or(("", rest));
        let status = code.trim().parse().map_err(|_| PortError::new("curl gave no status"))?;
        let mut body = if body.trim().is_empty() { Value::Null } else { serde_json::from_str(body).unwrap_or_else(|_| Value::String(body.chars().take(200).collect())) };
        // The host's Retry-After header rides along in the body, where the callers that slow down look for it.
        if let (Value::Object(o), Ok(seconds)) = (&mut body, wait.trim().parse::<u64>()) {
            o.entry("retry_after").or_insert(seconds.into());
        }
        Ok(Response { status, body })
    }
}

/// Encodes one path segment, such as a GitLab project path.
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn basic(user: &str, password: &str) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = format!("{user}:{password}").into_bytes();
    let mut out = String::from("Basic ");
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(CHARS[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// RFC 3339 time in milliseconds since 1970, for comment times.
pub fn parse_time(s: &str) -> Option<i64> {
    let (date, rest) = s.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>());
    let (y, m, day) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
    let time: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == ':' || *c == '.').collect();
    let zone = &rest[time.len()..];
    let mut t = time.split(':');
    let (h, min) = (t.next()?.parse::<i64>().ok()?, t.next()?.parse::<i64>().ok()?);
    let sec: f64 = t.next().unwrap_or("0").parse().ok()?;
    let offset_min = match zone.chars().next() {
        Some(sign @ ('+' | '-')) => {
            let mut z = zone[1..].split(':');
            let oh: i64 = z.next()?.parse().ok()?;
            let om: i64 = z.next().unwrap_or("0").parse().ok()?;
            let total = oh * 60 + om;
            if sign == '-' { -total } else { total }
        }
        _ => 0,
    };
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 86_400 + h * 3600 + min * 60 - offset_min * 60) as f64 * 1000.0 + sec * 1000.0) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_reads_times() {
        assert_eq!(encode("group/sub proj"), "group%2Fsub%20proj");
        assert_eq!(basic("a", ":tok"), "Basic YTo6dG9r");
        assert_eq!(parse_time("1970-01-01T00:00:01Z"), Some(1000));
        assert_eq!(parse_time("2026-12-10T09:30:00.500+09:00"), parse_time("2026-12-10T00:30:00.5Z"));
        assert_eq!(parse_time("2024-02-29T12:00:00Z"), Some(1_709_208_000_000));
    }
}
