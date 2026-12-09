use serde::{Deserialize, Serialize};

/// A separate set of cookies for the preview and screen captures, such as an admin and a shopper.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
    /// Starts empty every time the preview starts.
    pub guest: bool,
    pub cookies: u32,
}

/// A browser on this Mac whose cookies can be copied in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CookieSource {
    pub id: String,
    pub label: String,
    /// The browser's own profiles that have cookies, Default first; empty when it has just one store.
    pub profiles: Vec<SourceProfile>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SourceProfile {
    /// The profile's folder, such as `Default` or `Profile 2`.
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserView {
    pub profiles: Vec<BrowserProfile>,
    pub active: String,
    pub sources: Vec<CookieSource>,
}

pub const DEFAULT_PROFILE: &str = "default";
pub const GUEST_PROFILE: &str = "guest";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// Lowercase, without a leading dot.
    pub domain: String,
    /// Sent only to `domain` itself, not its subdomains.
    pub host_only: bool,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    pub expires_ms: Option<i64>,
}

/// Cookies kept by Threadline for one profile, sent by the preview's proxy instead of the window's own cookies.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jar {
    pub cookies: Vec<Cookie>,
}

impl Jar {
    pub fn put(&mut self, cookie: Cookie, now_ms: i64) {
        self.cookies.retain(|c| !(c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path));
        if cookie.expires_ms.is_none_or(|e| e > now_ms) {
            self.cookies.push(cookie);
        }
    }

    /// Keeps a `Set-Cookie` header from a response to `host` at `path`. False when it can't be read.
    pub fn set(&mut self, header: &str, host: &str, path: &str, now_ms: i64) -> bool {
        match parse_set_cookie(header, host, path, now_ms) {
            Some(c) => {
                self.put(c, now_ms);
                true
            }
            None => false,
        }
    }

    pub fn live(&self, now_ms: i64) -> impl Iterator<Item = &Cookie> {
        self.cookies.iter().filter(move |c| c.expires_ms.is_none_or(|e| e > now_ms))
    }

    /// The `Cookie` header for a request, longest paths first; None when nothing matches.
    pub fn header(&self, host: &str, path: &str, secure: bool, now_ms: i64) -> Option<String> {
        let host = host.to_ascii_lowercase();
        let mut hits: Vec<&Cookie> = self.live(now_ms).filter(|c| domain_matches(c, &host) && path_matches(&c.path, path) && (secure || !c.secure)).collect();
        hits.sort_by_key(|c| std::cmp::Reverse(c.path.len()));
        let text = hits.iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ");
        (!text.is_empty()).then_some(text)
    }
}

fn domain_matches(c: &Cookie, host: &str) -> bool {
    host == c.domain || (!c.host_only && host.ends_with(&format!(".{}", c.domain)))
}

fn path_matches(cookie: &str, path: &str) -> bool {
    let path = path.split(['?', '#']).next().unwrap_or("/");
    path == cookie || (path.starts_with(cookie) && (cookie.ends_with('/') || path[cookie.len()..].starts_with('/')))
}

fn default_path(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or("");
    match path.rfind('/') {
        Some(0) | None => "/".into(),
        Some(i) => path[..i].into(),
    }
}

pub fn parse_set_cookie(header: &str, host: &str, request_path: &str, now_ms: i64) -> Option<Cookie> {
    let mut parts = header.split(';');
    let (name, value) = parts.next()?.split_once('=')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let mut c = Cookie {
        name: name.into(),
        value: value.trim().into(),
        domain: host.to_ascii_lowercase(),
        host_only: true,
        path: default_path(request_path),
        secure: false,
        http_only: false,
        expires_ms: None,
    };
    let mut max_age = None;
    for attr in parts {
        let (k, v) = attr.split_once('=').map_or((attr.trim(), ""), |(k, v)| (k.trim(), v.trim()));
        match k.to_ascii_lowercase().as_str() {
            "domain" if !v.is_empty() => {
                let d = v.trim_start_matches('.').to_ascii_lowercase();
                let h = host.to_ascii_lowercase();
                if h != d && !h.ends_with(&format!(".{d}")) {
                    return None;
                }
                c.domain = d;
                c.host_only = false;
            }
            "path" if v.starts_with('/') => c.path = v.into(),
            "secure" => c.secure = true,
            "httponly" => c.http_only = true,
            "max-age" => max_age = v.parse::<i64>().ok(),
            "expires" if c.expires_ms.is_none() => c.expires_ms = http_date_ms(v),
            _ => {}
        }
    }
    if let Some(secs) = max_age {
        c.expires_ms = Some(if secs <= 0 { 0 } else { now_ms + secs * 1000 });
    }
    Some(c)
}

/// Reads dates like `Wed, 21 Oct 2026 07:28:00 GMT` (also with dashes, as old servers send).
pub fn http_date_ms(text: &str) -> Option<i64> {
    let words: Vec<&str> = text.split([' ', '-', ',']).filter(|w| !w.is_empty()).collect();
    let mut day = None;
    let mut month = None;
    let mut year = None;
    let mut time = None;
    for w in words {
        if w.contains(':') {
            let t: Vec<i64> = w.split(':').filter_map(|p| p.parse().ok()).collect();
            if t.len() == 3 {
                time = Some(t[0] * 3600 + t[1] * 60 + t[2]);
            }
        } else if let Ok(n) = w.parse::<i64>() {
            if day.is_none() && n <= 31 && w.len() <= 2 {
                day = Some(n);
            } else {
                year = Some(if n < 70 { 2000 + n } else if n < 100 { 1900 + n } else { n });
            }
        } else if let Some(m) = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|m| w.to_ascii_lowercase().starts_with(m)) {
            month = Some(m as i64 + 1);
        }
    }
    let days = days_from_civil(year?, month?, day?);
    Some((days * 86_400 + time.unwrap_or(0)) * 1000)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_and_sends_cookies_like_a_browser() {
        let mut jar = Jar::default();
        assert!(jar.set("sid=abc; Path=/; HttpOnly; Secure", "localhost", "/login", 0));
        assert!(jar.set("theme=dark", "localhost", "/account/settings", 0));
        assert!(jar.set("wide=1; Domain=.shop.test", "app.shop.test", "/", 0));
        assert!(!jar.set("evil=1; Domain=other.test", "localhost", "/", 0));
        assert_eq!(jar.header("localhost", "/account/settings?x=1", true, 0).as_deref(), Some("theme=dark; sid=abc"));
        assert_eq!(jar.header("localhost", "/", false, 0), None);
        assert_eq!(jar.header("api.shop.test", "/x", false, 0).as_deref(), Some("wide=1"));
        jar.set("sid=gone; Max-Age=0; Path=/", "localhost", "/", 10);
        assert_eq!(jar.header("localhost", "/", true, 10), None);
    }

    #[test]
    fn reads_http_dates() {
        assert_eq!(http_date_ms("Thu, 01 Jan 1970 00:00:10 GMT"), Some(10_000));
        assert_eq!(http_date_ms("Wed, 21-Oct-2026 07:28:00 GMT"), Some(1_792_567_680_000));
        let c = parse_set_cookie("a=1; Expires=Thu, 01 Jan 1970 00:00:10 GMT", "localhost", "/", 0).expect("parses");
        assert_eq!(c.expires_ms, Some(10_000));
    }
}
