use crate::http::{basic, call, encode, Http, Request};
use base64::Engine;
use serde_json::Value;
use sha2::Digest;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tl_core::ports::{PortError, PortResult};
use tl_core::{t, Service};

/// Registered redirect URIs must match exactly, so browser sign-ins always come back on this port.
pub const PORT: u16 = 53117;

#[derive(Clone, Debug, PartialEq)]
pub struct Endpoints {
    pub authorize: String,
    pub token: String,
    /// Where the account and its places are read.
    pub api: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub id: String,
    pub secret: Option<String>,
}

/// The real addresses, or `{base}/{service}/…` on a stand-in server for tests.
pub fn endpoints(service: Service, server: Option<&str>, base: Option<&str>) -> Endpoints {
    if let Some(b) = base {
        let b = format!("{}/{}", b.trim_end_matches('/'), service.key());
        return Endpoints { authorize: format!("{b}/oauth/authorize"), token: format!("{b}/oauth/token"), api: format!("{b}/api") };
    }
    let server = server.map(|s| s.trim_end_matches('/').to_string());
    match service {
        Service::Linear => Endpoints { authorize: "https://linear.app/oauth/authorize".into(), token: "https://api.linear.app/oauth/token".into(), api: "https://api.linear.app/graphql".into() },
        Service::Gitlab => {
            let s = server.unwrap_or_else(|| "https://gitlab.com".into());
            Endpoints { authorize: format!("{s}/oauth/authorize"), token: format!("{s}/oauth/token"), api: format!("{s}/api/v4") }
        }
        Service::Gitea => {
            let s = server.unwrap_or_default();
            Endpoints { authorize: format!("{s}/login/oauth/authorize"), token: format!("{s}/login/oauth/access_token"), api: format!("{s}/api/v1") }
        }
        Service::Bitbucket => Endpoints {
            authorize: "https://bitbucket.org/site/oauth2/authorize".into(),
            token: "https://bitbucket.org/site/oauth2/access_token".into(),
            api: "https://api.bitbucket.org/2.0".into(),
        },
        Service::Azure => Endpoints {
            authorize: "https://login.microsoftonline.com/organizations/oauth2/v2.0/authorize".into(),
            token: "https://login.microsoftonline.com/organizations/oauth2/v2.0/token".into(),
            api: "https://app.vssps.visualstudio.com".into(),
        },
        Service::Jira => Endpoints { authorize: "https://auth.atlassian.com/authorize".into(), token: "https://auth.atlassian.com/oauth/token".into(), api: "https://api.atlassian.com".into() },
        Service::Github => Endpoints { authorize: String::new(), token: String::new(), api: "https://api.github.com".into() },
    }
}

/// The scopes asked for, in the service's own spelling.
pub fn scopes(service: Service) -> &'static str {
    match service {
        Service::Linear => "read,write",
        Service::Gitlab => "api",
        Service::Gitea => "",
        Service::Bitbucket => "account repository:write pullrequest:write",
        Service::Azure => "499b84ac-1321-427f-aa17-267ca6975798/.default offline_access",
        Service::Jira => "read:jira-work read:jira-user offline_access",
        Service::Github => "",
    }
}

/// The service hands out a secret with the client ID and wants it at the token endpoint.
pub fn needs_secret(service: Service) -> bool {
    matches!(service, Service::Bitbucket | Service::Jira)
}

/// Where an app is registered with the service.
pub fn register_url(service: Service, server: Option<&str>) -> String {
    let server = server.map(|s| s.trim_end_matches('/').to_string());
    match service {
        Service::Linear => "https://linear.app/settings/api/applications/new".into(),
        Service::Gitlab => format!("{}/-/user_settings/applications", server.unwrap_or_else(|| "https://gitlab.com".into())),
        Service::Gitea => format!("{}/user/settings/applications", server.unwrap_or_default()),
        Service::Bitbucket => "https://bitbucket.org/account/workspaces/".into(),
        Service::Azure => "https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade".into(),
        Service::Jira => "https://developer.atlassian.com/console/myapps/".into(),
        Service::Github => String::new(),
    }
}

fn random(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    let filled = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_ok();
    if !filled {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = (seed >> ((i % 16) * 8)) as u8 ^ (i as u8).wrapping_mul(31);
        }
    }
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

impl Default for Pkce {
    fn default() -> Self {
        Self::new()
    }
}

impl Pkce {
    pub fn new() -> Self {
        let verifier = random(48);
        Self { challenge: challenge(&verifier), verifier, state: random(24) }
    }
}

pub fn challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()))
}

pub fn authorize_url(service: Service, ends: &Endpoints, client: &Client, redirect: &str, pkce: &Pkce) -> String {
    let mut q: Vec<(&str, &str)> = vec![("client_id", &client.id), ("redirect_uri", redirect), ("response_type", "code"), ("state", &pkce.state), ("code_challenge", &pkce.challenge), ("code_challenge_method", "S256")];
    let scope = scopes(service);
    if !scope.is_empty() {
        q.push(("scope", scope));
    }
    match service {
        Service::Jira => q.extend([("audience", "api.atlassian.com"), ("prompt", "consent")]),
        Service::Linear => q.push(("actor", "user")),
        _ => {}
    }
    format!("{}?{}", ends.authorize, q.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    pub expires_at: Option<i64>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or_default()
}

fn tokens(v: &Value) -> PortResult<Tokens> {
    let access = v["access_token"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| PortError::new(t!("The sign-in gave no token.", "로그인에서 토큰을 받지 못했어요.")))?;
    Ok(Tokens {
        access: access.to_string(),
        refresh: v["refresh_token"].as_str().map(String::from),
        expires_at: v["expires_in"].as_i64().or_else(|| v["expires_in"].as_str().and_then(|s| s.parse().ok())).map(|s| now_ms() + s * 1000),
    })
}

fn token_request(service: Service, ends: &Endpoints, client: &Client, pairs: Vec<(&str, &str)>) -> Request {
    let mut req = Request::new("POST", ends.token.clone()).header("Accept", "application/json");
    let mut pairs = pairs;
    pairs.push(("client_id", &client.id));
    if let Some(secret) = &client.secret {
        if service == Service::Bitbucket {
            req = req.header("Authorization", basic(&client.id, secret));
        } else {
            pairs.push(("client_secret", secret));
        }
    }
    if service == Service::Jira {
        req.json(Value::Object(pairs.iter().map(|(k, v)| (k.to_string(), Value::String(v.to_string()))).collect()))
    } else {
        req.form(&pairs)
    }
}

pub fn exchange(http: &dyn Http, service: Service, ends: &Endpoints, client: &Client, code: &str, redirect: &str, verifier: &str) -> PortResult<Tokens> {
    let req = token_request(service, ends, client, vec![("grant_type", "authorization_code"), ("code", code), ("redirect_uri", redirect), ("code_verifier", verifier)]);
    tokens(&call(http, req)?)
}

/// A refused refresh means the sign-in is over; anything else may pass on its own.
pub enum RefreshError {
    Refused(String),
    Failed(String),
}

pub fn refresh(http: &dyn Http, service: Service, ends: &Endpoints, client: &Client, refresh_token: &str, redirect: &str) -> Result<Tokens, RefreshError> {
    let mut pairs = vec![("grant_type", "refresh_token"), ("refresh_token", refresh_token)];
    if service == Service::Gitlab {
        pairs.push(("redirect_uri", redirect));
    }
    let resp = http.send(&token_request(service, ends, client, pairs)).map_err(|e| RefreshError::Failed(e.0))?;
    match resp.status {
        200..=299 => tokens(&resp.body).map_err(|e| RefreshError::Failed(e.0)),
        400 | 401 | 403 => Err(RefreshError::Refused(resp.body.to_string())),
        s => Err(RefreshError::Failed(format!("{s}"))),
    }
}

/// The answer the browser brings back to the loopback address.
#[derive(Debug, PartialEq)]
pub enum Callback {
    Code(String),
    Denied(String),
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%' && i + 2 < bytes.len()).then(|| std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match (bytes[i], hex) {
            (_, Some(b)) => {
                out.push(b);
                i += 2;
            }
            (b'+', None) => out.push(b' '),
            (b, None) => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn query(target: &str) -> Vec<(String, String)> {
    target.split_once('?').map(|(_, q)| q).unwrap_or_default().split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (decode(k), decode(v))).collect()
}

fn page(ok: bool) -> String {
    let (title, line) = if ok {
        ("Connected · 연결됨", "You can close this tab and go back to Threadline.<br>이 탭을 닫고 Threadline으로 돌아가세요.")
    } else {
        ("Not connected · 연결 안 됨", "Go back to Threadline and try again.<br>Threadline으로 돌아가 다시 시도해 주세요.")
    };
    format!(
        "<!doctype html><meta charset=utf-8><title>{title}</title><style>body{{font:15px -apple-system,system-ui,sans-serif;display:grid;place-items:center;height:90vh;margin:0;color:#1d1d1f;background:#fafafa}}@media(prefers-color-scheme:dark){{body{{color:#f2f2f2;background:#161616}}}}h1{{font-size:20px;font-weight:600}}</style><div><h1>{title}</h1><p>{line}</p></div>"
    )
}

fn answer(stream: &mut TcpStream, status: &str, body: &str) {
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

/// The loopback address the browser comes back to after signing in.
pub struct Loopback {
    listener: TcpListener,
    pub redirect: String,
}

impl Loopback {
    pub fn bind(port: u16) -> PortResult<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|_| PortError::new(t!("Port {} on this Mac is busy, so the browser can't come back. Close what's using it and try again.", "이 Mac의 {} 포트를 다른 앱이 쓰고 있어서 브라우저가 돌아올 수 없어요. 그 앱을 닫고 다시 시도해 주세요.", port)))?;
        listener.set_nonblocking(true).map_err(|e| PortError::new(e.to_string()))?;
        let port = listener.local_addr().map_err(|e| PortError::new(e.to_string()))?.port();
        Ok(Self { listener, redirect: format!("http://127.0.0.1:{port}/callback") })
    }

    /// Waits for the browser's answer carrying `state`; other requests to the port get a 404.
    pub fn wait(&self, state: &str, stop: &AtomicBool, limit: Duration) -> PortResult<Callback> {
        let until = Instant::now() + limit;
        while Instant::now() < until {
            if stop.load(Ordering::SeqCst) {
                return Err(PortError::new(t!("Sign-in cancelled.", "로그인을 취소했어요.")));
            }
            let mut stream = match self.listener.accept() {
                Ok((s, _)) => s,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                Err(e) => return Err(PortError::new(e.to_string())),
            };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut line = String::new();
            let _ = BufReader::new(&stream).read_line(&mut line);
            let target = line.split_whitespace().nth(1).unwrap_or_default().to_string();
            if !target.starts_with("/callback") {
                answer(&mut stream, "404 Not Found", "");
                continue;
            }
            let q = query(&target);
            let get = |k: &str| q.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
            if get("state").as_deref() != Some(state) {
                answer(&mut stream, "400 Bad Request", &page(false));
                continue;
            }
            if let Some(code) = get("code") {
                answer(&mut stream, "200 OK", &page(true));
                return Ok(Callback::Code(code));
            }
            answer(&mut stream, "200 OK", &page(false));
            return Ok(Callback::Denied(get("error_description").or_else(|| get("error")).unwrap_or_default()));
        }
        Err(PortError::new(t!("The sign-in took too long. Try again.", "로그인이 너무 오래 걸렸어요. 다시 시도해 주세요.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_pkce_sign_in() {
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let p = Pkce::new();
        assert!(p.verifier.len() >= 43 && p.state.len() >= 20 && p.verifier != Pkce::new().verifier);
        let ends = endpoints(Service::Linear, None, None);
        let url = authorize_url(Service::Linear, &ends, &Client { id: "abc".into(), secret: None }, "http://127.0.0.1:53117/callback", &p);
        assert!(url.starts_with("https://linear.app/oauth/authorize?client_id=abc&redirect_uri=http%3A%2F%2F127.0.0.1%3A53117%2Fcallback&response_type=code"));
        assert!(url.contains("code_challenge_method=S256") && url.contains("scope=read%2Cwrite"));
        assert_eq!(endpoints(Service::Gitlab, Some("https://git.acme.dev/"), None).token, "https://git.acme.dev/oauth/token");
        assert_eq!(endpoints(Service::Linear, None, Some("http://127.0.0.1:9/")).token, "http://127.0.0.1:9/linear/oauth/token");
    }

    #[test]
    fn reads_the_callback_query() {
        assert_eq!(query("/callback?code=a%2Fb+c&state=xy"), vec![("code".into(), "a/b c".into()), ("state".into(), "xy".into())]);
        assert_eq!(decode("100%"), "100%");
    }

    #[test]
    fn the_loopback_takes_only_its_own_state() {
        let lb = Loopback::bind(0).expect("bind");
        let addr = lb.redirect.trim_start_matches("http://").trim_end_matches("/callback").to_string();
        let send = move |path: &str| {
            let mut s = TcpStream::connect(&addr).expect("connect");
            write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").expect("write");
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            let a = send("/favicon.ico");
            let b = send("/callback?code=nope&state=other");
            let c = send("/callback?code=good&state=mine");
            (a, b, c)
        });
        let got = lb.wait("mine", &AtomicBool::new(false), Duration::from_secs(5)).expect("wait");
        let (a, b, c) = t.join().expect("join");
        assert_eq!(got, Callback::Code("good".into()));
        assert!(a.starts_with("HTTP/1.1 404") && b.starts_with("HTTP/1.1 400") && c.contains("Connected"));
    }
}
