use super::Companion;
use super::push::Subscription;
use super::store::Redeem;
use crate::repos::Repos;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tl_api::{PhoneScope, Request};
use tl_core::companion::{AddressKind, address_kind, automation_say, device_name, push_say};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

const MAX_BODY: usize = 256 * 1024;

struct Req {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl Req {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map(String::as_str).unwrap_or("")
    }

    fn token(&self) -> Option<&str> {
        self.header("authorization").strip_prefix("Bearer ").map(str::trim).filter(|t| !t.is_empty())
    }

    fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

struct Res {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
    headers: Vec<(&'static str, String)>,
}

impl Res {
    fn json(status: u16, value: Value) -> Self {
        Self { status, kind: "application/json", body: value.to_string().into_bytes(), headers: vec![("Cache-Control", "no-store".into())] }
    }

    fn error(status: u16, code: &str) -> Self {
        Self::json(status, json!({ "error": code }))
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        301 => "Moved Permanently",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Error",
    }
}

/// Phones on the local network, and on Tailscale when that's turned on; never the open internet.
fn allowed_peer(peer: IpAddr, tunnel: bool) -> bool {
    peer.is_loopback()
        || match address_kind(peer) {
            Some(AddressKind::Lan) => true,
            Some(AddressKind::Tailscale) => tunnel,
            None => false,
        }
}

async fn read_request<R: AsyncRead + Unpin>(reader: &mut BufReader<R>) -> Option<Result<Req, u16>> {
    let mut line = String::new();
    if reader.read_line(&mut line).await.ok()? == 0 {
        return None;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).await.ok()? == 0 || headers.len() > 100 {
            return None;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > MAX_BODY {
        return Some(Err(413));
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await.ok()?;
    Some(Ok(Req { method, path, headers, body }))
}

async fn write_response<W: AsyncWrite + Unpin>(w: &mut W, res: &Res) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n",
        res.status,
        reason(res.status),
        res.kind,
        res.body.len()
    );
    for (k, v) in &res.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    w.write_all(head.as_bytes()).await?;
    w.write_all(&res.body).await?;
    w.flush().await
}

pub async fn accept_https(listener: TcpListener, c: Arc<Companion>) {
    loop {
        let Ok((stream, peer)) = listener.accept().await else { continue };
        if !allowed_peer(peer.ip(), c.prefs().tunnel) {
            continue;
        }
        let Some(acceptor) = c.acceptor() else { continue };
        let c = c.clone();
        tokio::spawn(async move {
            if let Ok(Ok(tls)) = tokio::time::timeout(Duration::from_secs(10), acceptor.accept(stream)).await {
                serve(tls, c, peer).await;
            }
        });
    }
}

/// Plain http only hands out the certificate and the steps to trust it; everything else moves to https.
pub async fn accept_setup(listener: TcpListener, c: Arc<Companion>) {
    loop {
        let Ok((stream, peer)) = listener.accept().await else { continue };
        if !allowed_peer(peer.ip(), c.prefs().tunnel) {
            continue;
        }
        let c = c.clone();
        tokio::spawn(async move {
            let (read, mut write) = tokio::io::split(stream);
            let mut reader = BufReader::new(read);
            let Some(Ok(req)) = read_request(&mut reader).await else { return };
            let res = setup_route(&c, &req);
            let _ = write_response(&mut write, &res).await;
        });
    }
}

fn setup_route(c: &Companion, req: &Req) -> Res {
    let path = req.path.split('?').next().unwrap_or("/");
    match path {
        "/threadline.crt" => ca(c),
        "/" => {
            let korean = req.header("accept-language").to_ascii_lowercase().starts_with("ko");
            let host = req.header("host").split(':').next().unwrap_or("localhost").to_string();
            let page = setup_page(korean, &format!("https://{host}:{}/", c.prefs().port), &c.fingerprint());
            Res { status: 200, kind: "text/html; charset=utf-8", body: page.into_bytes(), headers: vec![("Cache-Control", "no-store".into())] }
        }
        _ => Res::error(404, "not_found"),
    }
}

fn ca(c: &Companion) -> Res {
    match c.ca_der() {
        Some(der) => Res { status: 200, kind: "application/x-x509-ca-cert", body: der, headers: vec![("Content-Disposition", "attachment; filename=\"threadline.crt\"".into())] },
        None => Res::error(404, "not_found"),
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn setup_page(korean: bool, app: &str, fingerprint: &str) -> String {
    let (lang, title, one, two_ios, two_android, three, open, fp) = if korean {
        ("ko", "이 Mac 인증서 설치", "인증서 받기", "iPhone: 설정 → 일반 → VPN 및 기기 관리에서 프로필 설치, 그다음 설정 → 일반 → 정보 → 인증서 신뢰 설정에서 Threadline 켜기", "Android: 설정 → 보안 → 인증서 설치 → CA 인증서", "Threadline 열기", "열기", "SHA-256 지문")
    } else {
        (
            "en",
            "Trust this Mac",
            "Get the certificate",
            "iPhone: install the profile in Settings → General → VPN & Device Management, then turn on Threadline in Settings → General → About → Certificate Trust Settings.",
            "Android: Settings → Security → Install a certificate → CA certificate.",
            "Then open Threadline",
            "Open",
            "SHA-256 fingerprint",
        )
    };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{title}</title>
<style>body{{font:16px/1.5 -apple-system,system-ui,sans-serif;margin:0;padding:24px 20px;max-width:520px;color:#191f28;background:#fff}}@media(prefers-color-scheme:dark){{body{{color:#f2f1f6;background:#1b1922}}}}
h1{{font-size:24px;margin:24px 0 16px}}ol{{padding-left:20px}}li{{margin:0 0 14px}}a.b{{display:inline-block;margin-top:6px;padding:12px 18px;border-radius:12px;background:#7c5cff;color:#fff;text-decoration:none;font-weight:600}}code{{font:12px/1.5 ui-monospace,monospace;word-break:break-all;opacity:.8}}</style></head>
<body><h1>{title}</h1><ol><li><a class="b" href="/threadline.crt">{one}</a></li><li>{two_ios}<br>{two_android}</li><li>{three}<br><a class="b" href="{app}">{open}</a></li></ol><p>{fp}<br><code>{fingerprint}</code></p></body></html>"#,
        app = escape(app),
        fingerprint = escape(fingerprint)
    )
}

async fn serve<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(stream: S, c: Arc<Companion>, _peer: SocketAddr) {
    let (read, mut write) = tokio::io::split(stream);
    let mut reader = BufReader::new(read);
    loop {
        let req = match tokio::time::timeout(Duration::from_secs(60), read_request(&mut reader)).await {
            Ok(Some(Ok(req))) => req,
            Ok(Some(Err(status))) => {
                let _ = write_response(&mut write, &Res::error(status, "too_large")).await;
                return;
            }
            _ => return,
        };
        let close = req.header("connection").eq_ignore_ascii_case("close");
        if req.method == "GET" && req.path.split('?').next() == Some("/api/events") {
            stream_events(&mut write, &c, &req).await;
            return;
        }
        let res = route(&c, req).await;
        if write_response(&mut write, &res).await.is_err() || close {
            return;
        }
    }
}

async fn route(c: &Arc<Companion>, req: Req) -> Res {
    let path = req.path.split('?').next().unwrap_or("/").to_string();
    match (req.method.as_str(), path.as_str()) {
        ("POST", "/api/pair") => pair(c, &req),
        ("GET", "/api/key") => match c.vapid() {
            Ok(v) => Res::json(200, json!({ "key": v.public_key() })),
            Err(e) => Res::json(500, json!({ "error": e })),
        },
        ("GET", "/threadline.crt") => ca(c),
        (_, p) if p.starts_with("/api/") => {
            let Some(device) = req.token().and_then(|t| c.device(t)) else { return Res::error(401, "unpaired") };
            match (req.method.as_str(), p) {
                ("GET", "/api/me") => Res::json(200, json!({ "device": device.view(), "mac": super::net::local_name().unwrap_or_default().trim_end_matches(".local") })),
                ("POST", "/api/rpc") => rpc(c, &req).await,
                ("POST", "/api/push") => match req.json().and_then(|v| subscription(&v)) {
                    Some(sub) => result(c.set_push(&device.id, Some(sub))),
                    None => Res::error(400, "bad_subscription"),
                },
                ("DELETE", "/api/push") => result(c.set_push(&device.id, None)),
                ("POST", "/api/unpair") => result(c.revoke(&device.id)),
                _ => Res::error(404, "not_found"),
            }
        }
        ("GET", p) => static_file(c.web(), p),
        _ => Res::error(404, "not_found"),
    }
}

fn result(r: Result<(), String>) -> Res {
    match r {
        Ok(()) => Res::json(200, json!({ "ok": true })),
        Err(e) => Res::json(500, json!({ "error": e })),
    }
}

fn subscription(v: &Value) -> Option<Subscription> {
    let endpoint = v.get("endpoint")?.as_str()?.to_string();
    if !endpoint.starts_with("https://") {
        return None;
    }
    let keys = v.get("keys")?;
    let lang = v.get("lang").and_then(Value::as_str).unwrap_or("").chars().take(12).collect();
    Some(Subscription { endpoint, p256dh: keys.get("p256dh")?.as_str()?.to_string(), auth: keys.get("auth")?.as_str()?.to_string(), lang })
}

fn pair(c: &Companion, req: &Req) -> Res {
    let body = req.json().unwrap_or(Value::Null);
    let code = body.get("code").and_then(Value::as_str).unwrap_or("");
    let name = body.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().take(40).collect()).unwrap_or_else(|| device_name(req.header("user-agent")));
    match c.redeem(code, &name) {
        Ok(Redeem::Paired { token, device }) => Res::json(200, json!({ "token": token, "device": device.view() })),
        Ok(Redeem::Wrong) => Res::error(400, "wrong_code"),
        Ok(Redeem::Expired) => Res::error(400, "expired_code"),
        Err(e) => Res::json(500, json!({ "error": e })),
    }
}

async fn rpc(c: &Arc<Companion>, req: &Req) -> Res {
    let Some(repos) = c.repos() else { return Res::error(503, "starting") };
    let Some(value) = req.json() else { return Res::error(400, "bad_request") };
    let mut request: Request = match serde_json::from_value(value) {
        Ok(r) => r,
        Err(e) => return Res::json(400, json!({ "ok": false, "result": e.to_string() })),
    };
    match request.for_phone() {
        None => return Res::error(403, "not_from_phone"),
        Some(PhoneScope::Repo(repo)) if !repos.saved_recent().iter().any(|r| r.path == repo) => return Res::error(403, "unknown_repo"),
        _ => {}
    }
    let prefs = c.prefs();
    match &mut request {
        Request::MessageSend { allow_commands, attachments, .. } => {
            *allow_commands = Some(prefs.allow_commands);
            attachments.clear();
        }
        Request::ToolsAllow { allow_commands, .. } => *allow_commands = Some(prefs.allow_commands),
        _ => {}
    }
    let korean = phone_korean(req);
    let wire = serde_json::to_value(&request).unwrap_or_default();
    let answer = match crate::remote::target(&wire) {
        Some(host) => remote_answer(&repos, host, wire).await,
        None => tokio::task::spawn_blocking(move || tl_core::i18n::in_language(korean, || crate::handler::handle(&repos, request))).await.unwrap_or_else(|e| Err(e.to_string())),
    };
    match answer {
        Ok(result) => Res::json(200, json!({ "ok": true, "result": result })),
        Err(e) => Res::json(200, json!({ "ok": false, "result": e })),
    }
}

/// A repository on a remote host goes through the same link the Mac's window uses.
async fn remote_answer(repos: &Arc<Repos>, host: String, wire: Value) -> Result<Value, String> {
    let method = wire.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
    let rx = repos.remotes.forward(&host, wire).await?;
    match rx.await {
        Ok((true, mut result)) => {
            repos.remotes.finish(&host, &method, &mut result).await;
            Ok(result)
        }
        Ok((false, err)) => Err(err.as_str().map(str::to_string).unwrap_or_else(|| err.to_string())),
        Err(_) => Err(tl_core::t!("Lost the connection to the host.", "호스트와 연결이 끊겼어요.")),
    }
}

/// The phone's own language, for text the daemon writes while answering it (errors).
fn phone_korean(req: &Req) -> bool {
    let lang = match req.header("x-threadline-lang") {
        "" => req.header("accept-language"),
        l => l,
    };
    lang.trim().to_ascii_lowercase().starts_with("ko")
}

/// Thread events for the phone as newline-delimited JSON, until it disconnects or is unpaired.
async fn stream_events<W: AsyncWrite + Unpin>(w: &mut W, c: &Arc<Companion>, req: &Req) {
    let device = match req.token().and_then(|t| c.device(t)) {
        Some(d) => d,
        None => {
            let _ = write_response(w, &Res::error(401, "unpaired")).await;
            return;
        }
    };
    let Some(repos) = c.repos() else { return };
    let mut events = repos.events.subscribe();
    let mut revoked = c.revoked.subscribe();
    let head = "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nCache-Control: no-store\r\nTransfer-Encoding: chunked\r\nX-Content-Type-Options: nosniff\r\n\r\n";
    if w.write_all(head.as_bytes()).await.is_err() {
        return;
    }
    let mut tick = tokio::time::interval(Duration::from_secs(20));
    loop {
        let line = tokio::select! {
            got = events.recv() => match got {
                Ok(line) => match thread_event(&line) {
                    Some(event) => event,
                    None => continue,
                },
                Err(broadcast::error::RecvError::Lagged(_)) => "{\"kind\":\"lagged\"}".to_string(),
                Err(broadcast::error::RecvError::Closed) => break,
            },
            id = revoked.recv() => match id {
                Ok(id) if id == device.id => break,
                _ => continue,
            },
            _ = tick.tick() => String::new(),
        };
        let data = format!("{line}\n");
        let chunk = format!("{:x}\r\n{data}\r\n", data.len());
        if w.write_all(chunk.as_bytes()).await.is_err() || w.flush().await.is_err() {
            return;
        }
    }
    let _ = w.write_all(b"0\r\n\r\n").await;
}

fn thread_event(line: &str) -> Option<String> {
    let value: Value = serde_json::from_str(line).ok()?;
    let event = value.get("event")?;
    (event.get("kind")?.as_str()? == "thread").then(|| event.to_string())
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn static_file(dir: Option<&Path>, path: &str) -> Res {
    let Some(dir) = dir else {
        let body = "<!doctype html><meta name=viewport content='width=device-width'><p style='font:16px system-ui;padding:24px'>The phone app isn't built. Run <code>pnpm --filter @threadline/mobile build</code>.</p>";
        return Res { status: 200, kind: "text/html; charset=utf-8", body: body.into(), headers: vec![] };
    };
    let rel = path.trim_start_matches('/');
    let safe = !rel.split('/').any(|p| p == ".." || p.starts_with('.'));
    let file = if rel.is_empty() || !safe { dir.join("index.html") } else { dir.join(rel) };
    let (file, rel) = if file.is_file() { (file, rel) } else { (dir.join("index.html"), "index.html") };
    let Ok(body) = std::fs::read(&file) else { return Res::error(404, "not_found") };
    let cache = if rel.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let mut headers = vec![("Cache-Control", cache.to_string())];
    if rel == "sw.js" {
        headers.push(("Service-Worker-Allowed", "/".into()));
    }
    Res { status: 200, kind: content_type(&file.to_string_lossy()), body, headers }
}

/// Turns thread events into phone notifications, with the Mac's notification switch and mutes.
pub fn watch_for_push(c: Arc<Companion>, repos: Arc<Repos>) {
    let mut events = repos.events.subscribe();
    let weak = Arc::downgrade(&repos);
    drop(repos);
    c.runtime.clone().spawn(async move {
        loop {
            let line = match events.recv().await {
                Ok(line) => line,
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            };
            let Some(value) = serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("event").cloned()) else { continue };
            if value.get("kind").and_then(Value::as_str) == Some("automations") {
                automation_push(&c, &value);
                continue;
            }
            if value.get("kind").and_then(Value::as_str) != Some("thread") {
                continue;
            }
            let (Some(repo), Ok(event)) = (value.get("repo").and_then(Value::as_str).map(str::to_string), serde_json::from_value::<tl_core::Event>(value["event"].clone())) else { continue };
            let Some(say) = push_say(&event.kind) else { continue };
            let prefs = c.prefs();
            if !prefs.enabled || !prefs.notify || prefs.is_muted(&repo, event.feature_id.as_str()) {
                continue;
            }
            let (c, weak) = (c.clone(), weak.clone());
            tokio::task::spawn_blocking(move || {
                let id = event.feature_id.to_string();
                let title = weak.upgrade().and_then(|r| r.get(&repo).ok()).and_then(|app| app.feature(&event.feature_id).ok()).map(|f| f.title).unwrap_or_default();
                let url = format!("/#/f/{}/{}", urlencode(&repo), id);
                let payload = json!({ "title": if title.is_empty() { id.clone() } else { format!("{id} · {title}") }, "say": say, "url": url, "tag": format!("{repo}#{id}") });
                if let Err(e) = c.notify(None, &payload) {
                    eprintln!("threadline-daemon: phone notification: {e}");
                }
            });
        }
    });
}

fn automation_push(c: &Arc<Companion>, value: &Value) {
    let Some(repo) = value.get("repo").and_then(Value::as_str).map(str::to_string) else { return };
    let Some(notice) = value.get("notice").filter(|n| !n.is_null()).and_then(|n| serde_json::from_value::<tl_core::AutomationNotice>(n.clone()).ok()) else { return };
    let Some(say) = automation_say(&notice.outcome) else { return };
    let prefs = c.prefs();
    if !prefs.enabled || !prefs.notify || notice.feature.as_ref().is_some_and(|f| prefs.is_muted(&repo, f.as_str())) {
        return;
    }
    let url = notice.feature.as_ref().map(|f| format!("/#/f/{}/{}", urlencode(&repo), f)).unwrap_or_else(|| "/".into());
    let payload = json!({ "title": notice.name, "say": say, "url": url, "tag": format!("{repo}#auto-{}", notice.automation) });
    let c = c.clone();
    tokio::task::spawn_blocking(move || {
        if let Err(e) = c.notify(None, &payload) {
            eprintln!("threadline-daemon: phone notification: {e}");
        }
    });
}

fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_peers_get_in() {
        let ip = |s: &str| s.parse::<IpAddr>().expect("ip");
        assert!(allowed_peer(ip("192.168.0.20"), false));
        assert!(allowed_peer(ip("127.0.0.1"), false));
        assert!(!allowed_peer(ip("100.100.1.2"), false));
        assert!(allowed_peer(ip("100.100.1.2"), true));
        assert!(!allowed_peer(ip("203.0.113.7"), true));
    }

    #[test]
    fn static_files_stay_inside_the_app_folder() {
        let dir = std::env::temp_dir().join(format!("tl-web-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("assets")).expect("dir");
        std::fs::write(dir.join("index.html"), "index").expect("index");
        std::fs::write(dir.join("assets/a.js"), "js").expect("js");
        assert_eq!(static_file(Some(&dir), "/assets/a.js").body, b"js");
        assert_eq!(static_file(Some(&dir), "/../../etc/passwd").body, b"index");
        assert_eq!(static_file(Some(&dir), "/f/x/FEAT-1").body, b"index");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn answers_in_the_phone_language() {
        let req = |h: &[(&str, &str)]| Req { method: "POST".into(), path: "/api/rpc".into(), headers: h.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), body: vec![] };
        assert!(phone_korean(&req(&[("x-threadline-lang", "ko")])));
        assert!(!phone_korean(&req(&[("x-threadline-lang", "en"), ("accept-language", "ko-KR")])));
        assert!(phone_korean(&req(&[("accept-language", "ko-KR,ko;q=0.9")])));
        assert!(!phone_korean(&req(&[])));
    }

    #[test]
    fn remote_repositories_take_the_host_link() {
        let (_, req) = tl_api::split_request(r#"{"id":1,"method":"features.list","params":{"repo":"ssh://box/home/k/api"}}"#).expect("request");
        assert_eq!(crate::remote::target(&serde_json::to_value(&req).expect("wire")), Some("box".into()));
        let (_, local) = tl_api::split_request(r#"{"id":1,"method":"features.list","params":{"repo":"/Users/me/api"}}"#).expect("request");
        assert_eq!(crate::remote::target(&serde_json::to_value(&local).expect("wire")), None);
    }

    #[test]
    fn subscriptions_keep_the_phone_language() {
        let sub = subscription(&json!({ "endpoint": "https://fcm.googleapis.com/x", "keys": { "p256dh": "k", "auth": "a" }, "lang": "ko" })).expect("sub");
        assert_eq!(sub.lang, "ko");
        assert!(subscription(&json!({ "endpoint": "http://evil.test/x", "keys": { "p256dh": "k", "auth": "a" } })).is_none());
    }

    #[test]
    fn only_thread_events_reach_phones() {
        assert!(thread_event(r#"{"event":{"kind":"term_data","pane":"p","at":0,"data":""}}"#).is_none());
        assert!(thread_event(r#"{"event":{"kind":"thread","repo":"/r","event":{}}}"#).is_some());
        assert_eq!(urlencode("/a b"), "%2Fa%20b");
    }
}
