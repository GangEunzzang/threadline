use serde_json::Value;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub struct Response {
    pub status: u16,
    pub body: Value,
    pub retry_after_ms: Option<i64>,
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A GET through curl. Headers go in a config on stdin so tokens never show up in the process list.
pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<Response, String> {
    let mut config = format!("url = {}\n", quoted(url));
    for (k, v) in headers {
        config.push_str(&format!("header = {}\n", quoted(&format!("{k}: {v}"))));
    }
    let mut child = Command::new("curl")
        .args(["-sS", "-m", "15", "-w", "\n%{http_code} %header{retry-after}", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(config.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("curl: ").to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, tail) = text.rsplit_once('\n').unwrap_or(("", &text));
    let mut tail = tail.split_whitespace();
    let status = tail.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let retry_after_ms = tail.next().and_then(|s| s.parse::<i64>().ok()).map(|s| s * 1000);
    Ok(Response { status, body: serde_json::from_str(body).unwrap_or(Value::Null), retry_after_ms })
}

pub fn error_text(status: u16, body: &Value) -> String {
    let message = body.pointer("/error/message").or_else(|| body.get("detail")).and_then(Value::as_str).unwrap_or("").trim();
    match status {
        429 => "rate limited".into(),
        _ if !message.is_empty() => format!("{status}: {}", message.chars().take(160).collect::<String>()),
        _ => format!("HTTP {status}"),
    }
}

pub enum Secret {
    Found(String),
    Missing,
    Denied,
}

/// Reads a generic password from the login keychain. macOS may ask the person first; no answer
/// within a minute counts as a no.
pub fn keychain(service: &str, account: &str) -> Secret {
    if !cfg!(target_os = "macos") {
        return Secret::Missing;
    }
    let Ok(mut child) = Command::new("security")
        .args(["find-generic-password", "-s", service, "-a", account, "-w"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return Secret::Missing;
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < Duration::from_secs(60) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Secret::Denied;
            }
        }
    };
    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut out);
    }
    match status.code() {
        Some(0) if !out.trim().is_empty() => Secret::Found(out.trim().to_string()),
        Some(0) | Some(44) => Secret::Missing,
        _ => Secret::Denied,
    }
}

/// A time in seconds, milliseconds or ISO 8601, as milliseconds.
pub fn time_ms(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_f64() {
        return Some(if n > 1e11 { n as i64 } else { (n * 1000.0) as i64 });
    }
    iso_ms(v.as_str()?)
}

fn iso_ms(s: &str) -> Option<i64> {
    let (date, rest) = s.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let time_end = rest.find(['Z', '+', '-']).unwrap_or(rest.len());
    let (clock, zone) = rest.split_at(time_end);
    let mut c = clock.split(':');
    let h: i64 = c.next()?.parse().ok()?;
    let min: i64 = c.next()?.parse().ok()?;
    let sec: f64 = c.next().unwrap_or("0").parse().ok()?;
    let offset_min = match zone.chars().next() {
        Some(sign @ ('+' | '-')) => {
            let mut z = zone[1..].split(':');
            let zh: i64 = z.next()?.parse().ok()?;
            let zm: i64 = z.next().unwrap_or("0").parse().ok()?;
            let total = zh * 60 + zm;
            if sign == '-' { -total } else { total }
        }
        _ => 0,
    };
    let days = days_from_civil(y, m, day);
    let secs = days * 86_400 + h * 3600 + min * 60 - offset_min * 60;
    Some(secs * 1000 + (sec * 1000.0) as i64)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_times_in_every_shape() {
        assert_eq!(time_ms(&serde_json::json!(1_796_887_614)), Some(1_796_887_614_000));
        assert_eq!(time_ms(&serde_json::json!(1_796_887_614_000_i64)), Some(1_796_887_614_000));
        assert_eq!(time_ms(&serde_json::json!("2026-12-12T15:00:00.330999+00:00")), Some(1_797_087_600_330));
        assert_eq!(time_ms(&serde_json::json!("2026-12-12T15:00:00Z")), Some(1_797_087_600_000));
        assert_eq!(time_ms(&serde_json::json!("2026-12-13T00:00:00+09:00")), Some(1_797_087_600_000));
    }
}
