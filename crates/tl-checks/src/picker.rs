use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tl_core::t;
use tl_core::ports::{CookieJar, PortError, PortResult};

const SCRIPT: &str = include_str!("picker.js");
const MAX_HEAD: usize = 64 * 1024;
const MAX_HTML: usize = 20 * 1024 * 1024;

/// Local proxies that serve a preview with the element picker added to each HTML page, one per preview address.
#[derive(Default)]
pub struct Pickers {
    by_upstream: Mutex<HashMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Upstream {
    origin: String,
    host: String,
    host_port: String,
    tls: bool,
}

fn parse(upstream: &str) -> Option<Upstream> {
    let url = upstream.trim();
    let (rest, tls) = match url.strip_prefix("http://") {
        Some(r) => (r, false),
        None => (url.strip_prefix("https://")?, true),
    };
    let authority = rest.split(['/', '?', '#']).next()?.to_string();
    if authority.is_empty() {
        return None;
    }
    let host = authority.rsplit_once(':').map_or(authority.as_str(), |(h, _)| h).to_string();
    let host_port = if authority.contains(':') { authority.clone() } else { format!("{authority}:{}", if tls { 443 } else { 80 }) };
    let scheme = if tls { "https" } else { "http" };
    Some(Upstream { origin: format!("{scheme}://{authority}"), host, host_port, tls })
}

fn path_of(upstream: &str) -> String {
    let url = upstream.trim();
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.find('/').map(|i| rest[i..].to_string()).unwrap_or_default()
}

/// Local dev servers use self-signed certificates; anything else must have a valid one.
fn local(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]") || host.ends_with(".localhost") || host.ends_with(".local") || host.ends_with(".test")
}

trait Duplex: Read + Write + Send {}
impl<T: Read + Write + Send> Duplex for T {}

type Jar = Option<Arc<dyn CookieJar>>;

impl Pickers {
    pub fn picker(&self, upstream: &str) -> PortResult<String> {
        self.picker_with(upstream, None)
    }

    /// One proxy per preview address and cookie jar, so each browser profile gets its own address.
    pub fn picker_with(&self, upstream: &str, jar: Jar) -> PortResult<String> {
        let up = parse(upstream).ok_or_else(|| PortError::new(t!("Picking needs a preview address that starts with http:// or https://.", "요소 고르기는 http:// 또는 https:// 미리보기 주소에서 돼요.")))?;
        let path = path_of(upstream);
        let mut map = self.by_upstream.lock().map_err(|_| PortError::new("picker lock"))?;
        let key = format!("{}#{}", up.origin, jar.as_ref().map(|j| j.id()).unwrap_or_default());
        if let Some(origin) = map.get(&key) {
            return Ok(format!("{origin}{path}"));
        }
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| PortError::new(e.to_string()))?;
        let port = listener.local_addr().map_err(|e| PortError::new(e.to_string()))?.port();
        let host = if up.host == "127.0.0.1" { "127.0.0.1" } else { "localhost" };
        let origin = format!("http://{host}:{port}");
        let served = up.clone();
        let own = origin.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let up = served.clone();
                let own = own.clone();
                let jar = jar.clone();
                thread::spawn(move || {
                    let _ = serve(stream, &up, &own, jar.as_deref());
                });
            }
        });
        map.insert(key, origin.clone());
        Ok(format!("{origin}{path}"))
    }
}

fn read_head(stream: &mut dyn Read) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        if let Some(end) = find(&buf, b"\r\n\r\n") {
            let rest = buf.split_off(end + 4);
            return Ok((buf, rest));
        }
        if buf.len() > MAX_HEAD {
            return Err(io::Error::other("head too large"));
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "closed"));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn header<'a>(lines: &'a [String], name: &str) -> Option<&'a str> {
    lines.iter().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

fn target_path(first: &str) -> &str {
    first.split(' ').nth(1).unwrap_or("/")
}

/// The jar's cookies first; the window's own ones only for names the jar doesn't have.
fn cookie_line(lines: &[String], up: &Upstream, path: &str, jar: Option<&dyn CookieJar>) -> Option<String> {
    let own = header(lines, "cookie").map(str::to_string);
    let Some(jar) = jar else { return own.map(|c| format!("Cookie: {c}")) };
    let mark = prefix(jar);
    let kept = jar.header(&up.host, path, up.tls || local(&up.host));
    let names: Vec<&str> = kept.iter().flat_map(|k| k.split("; ")).filter_map(|p| p.split('=').next()).collect();
    let extra: Vec<&str> = own
        .iter()
        .flat_map(|o| o.split(';'))
        .map(str::trim)
        .filter_map(|p| p.strip_prefix(mark.as_str()))
        .filter(|p| !p.is_empty() && !names.contains(&p.split('=').next().unwrap_or("")))
        .collect();
    let all: Vec<String> = kept.into_iter().chain(extra.into_iter().map(str::to_string)).collect();
    (!all.is_empty()).then(|| format!("Cookie: {}", all.join("; ")))
}

/// Every profile shares the window's cookies for the proxy's host, so the window keeps each profile's under its own name prefix.
pub(crate) fn prefix(jar: &dyn CookieJar) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    jar.id().hash(&mut h);
    format!("tl{:06x}_", h.finish() & 0xff_ffff)
}

/// Makes `document.cookie` read and write only this profile's cookies, without the prefix.
fn cookie_script(mark: &str) -> String {
    format!(
        r#"<script data-threadline-cookies>(function(){{var P="{mark}";var d=Object.getOwnPropertyDescriptor(Document.prototype,"cookie");if(!d||window.__threadlineCookies)return;window.__threadlineCookies=1;Object.defineProperty(document,"cookie",{{configurable:true,get:function(){{return d.get.call(document).split(/;\s*/).filter(function(c){{return c.indexOf(P)===0;}}).map(function(c){{return c.slice(P.length);}}).join("; ");}},set:function(v){{d.set.call(document,P+String(v).replace(/^\s+/,""));}}}});}})();</script>"#
    )
}

/// A cookie the page's own script may read goes on to the window, made to work on the proxy's plain http address.
fn for_window(set_cookie: &str, mark: &str) -> Option<String> {
    let mut parts = set_cookie.split(';').map(str::trim);
    let first = format!("{mark}{}", parts.next()?);
    let mut out = vec![first];
    for p in parts {
        let name = p.split('=').next().unwrap_or("").trim().to_ascii_lowercase();
        match name.as_str() {
            "httponly" => return None,
            "domain" | "secure" | "samesite" | "partitioned" => {}
            _ => out.push(p.to_string()),
        }
    }
    Some(out.join("; "))
}

fn connect(up: &Upstream) -> io::Result<Box<dyn Duplex>> {
    let tcp = connect_tcp(up)?;
    if !up.tls {
        return Ok(Box::new(tcp));
    }
    let insecure = local(&up.host);
    let connector = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(insecure)
        .danger_accept_invalid_hostnames(insecure)
        .build()
        .map_err(io::Error::other)?;
    connector.connect(&up.host, tcp).map(|s| Box::new(s) as Box<dyn Duplex>).map_err(io::Error::other)
}

fn connect_tcp(up: &Upstream) -> io::Result<TcpStream> {
    let mut last = io::Error::other("no address");
    for addr in up.host_port.to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn pipe(mut from: TcpStream, mut to: TcpStream) {
    let _ = io::copy(&mut from, &mut to);
    let _ = to.shutdown(Shutdown::Write);
}

fn upgrade_head(first: &str, lines: &[String], up: &Upstream, own: &str, jar: Option<&dyn CookieJar>) -> String {
    let mut out = format!("{first}\r\nHost: {}", up.host_port);
    if let Some(c) = cookie_line(lines, up, target_path(first), jar) {
        out.push_str(&format!("\r\n{c}"));
    }
    for l in lines.iter().skip(1) {
        let name = l.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        match name.as_str() {
            "host" | "accept-encoding" | "cookie" => {}
            "origin" | "referer" => out.push_str(&format!("\r\n{}", l.replace(own, &up.origin))),
            _ => out.push_str(&format!("\r\n{l}")),
        }
    }
    out.push_str("\r\n\r\n");
    out
}

/// A TLS stream can't be split across threads, so websocket traffic to an https preview is pumped from one thread.
fn pump_tls(mut client: TcpStream, up: &Upstream, own: &str, first: &str, lines: &[String], rest: &[u8], jar: Option<&dyn CookieJar>) -> io::Result<()> {
    let tcp = connect_tcp(up)?;
    let raw = tcp.try_clone()?;
    let insecure = local(&up.host);
    let connector = native_tls::TlsConnector::builder().danger_accept_invalid_certs(insecure).danger_accept_invalid_hostnames(insecure).build().map_err(io::Error::other)?;
    let mut tls = connector.connect(&up.host, tcp).map_err(io::Error::other)?;
    tls.write_all(upgrade_head(first, lines, up, own, jar).as_bytes())?;
    tls.write_all(rest)?;
    let tick = Some(Duration::from_millis(15));
    client.set_read_timeout(tick)?;
    raw.set_read_timeout(tick)?;
    let mut buf = [0u8; 16 * 1024];
    let idle = |e: &io::Error| matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut);
    loop {
        match client.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => tls.write_all(&buf[..n])?,
            Err(e) if idle(&e) => {}
            Err(e) => return Err(e),
        }
        match tls.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => client.write_all(&buf[..n])?,
            Err(e) if idle(&e) => {}
            Err(e) => return Err(e),
        }
    }
    let _ = client.shutdown(Shutdown::Both);
    Ok(())
}

fn serve(mut client: TcpStream, up: &Upstream, own: &str, jar: Option<&dyn CookieJar>) -> io::Result<()> {
    let (head, rest) = read_head(&mut client)?;
    let text = String::from_utf8_lossy(&head);
    let lines: Vec<String> = text.split("\r\n").filter(|l| !l.is_empty()).map(str::to_string).collect();
    let Some(first) = lines.first() else { return Ok(()) };
    let upgrade = header(&lines, "upgrade").is_some();
    if upgrade && up.tls {
        return pump_tls(client, up, own, first, &lines, &rest, jar);
    }
    if upgrade {
        let mut upstream = connect_tcp(up)?;
        upstream.write_all(upgrade_head(first, &lines, up, own, jar).as_bytes())?;
        upstream.write_all(&rest)?;
        let (c2, u2) = (client.try_clone()?, upstream.try_clone()?);
        let t = thread::spawn(move || pipe(c2, u2));
        pipe(upstream, client);
        let _ = t.join();
        return Ok(());
    }
    let mut upstream = connect(up)?;
    let keep = |l: &&String| {
        let name = l.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        !matches!(name.as_str(), "host" | "accept-encoding" | "connection" | "keep-alive" | "proxy-connection" | "origin" | "referer" | "cookie")
    };
    let path = target_path(first).to_string();
    let mut out = String::new();
    {
        let mut parts = first.splitn(3, ' ');
        let (method, target) = (parts.next().unwrap_or("GET"), parts.next().unwrap_or("/"));
        out.push_str(&format!("{method} {target} HTTP/1.0"));
    }
    out.push_str(&format!("\r\nHost: {}", up.host_port));
    for l in lines.iter().skip(1).filter(keep) {
        out.push_str("\r\n");
        out.push_str(l);
    }
    if let Some(c) = cookie_line(&lines, up, &path, jar) {
        out.push_str(&format!("\r\n{c}"));
    }
    if let Some(v) = header(&lines, "origin") {
        out.push_str(&format!("\r\nOrigin: {}", v.replace(own, &up.origin)));
    }
    if let Some(v) = header(&lines, "referer") {
        out.push_str(&format!("\r\nReferer: {}", v.replace(own, &up.origin)));
    }
    out.push_str("\r\nConnection: close");
    out.push_str("\r\n\r\n");
    upstream.write_all(out.as_bytes())?;
    upstream.write_all(&rest)?;

    let body_len: usize = header(&lines, "content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if body_len > rest.len() {
        let mut remaining = (&mut client).take((body_len - rest.len()) as u64);
        io::copy(&mut remaining, &mut upstream)?;
    }

    let (rhead, rrest) = read_head(&mut upstream)?;
    let rtext = String::from_utf8_lossy(&rhead);
    let rlines: Vec<String> = rtext.split("\r\n").filter(|l| !l.is_empty()).map(str::to_string).collect();
    let html = header(&rlines, "content-type").is_some_and(|v| v.to_ascii_lowercase().contains("text/html"));
    let mut reply = rlines.first().cloned().unwrap_or_else(|| "HTTP/1.1 502 Bad Gateway".into());
    if let Some(jar) = jar {
        let set: Vec<String> = rlines.iter().skip(1).filter_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("set-cookie")).map(|(_, v)| v.trim().to_string())).collect();
        if !set.is_empty() {
            jar.keep(&up.host, &path, &set);
        }
    }
    for l in rlines.iter().skip(1) {
        let name = l.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        if name == "set-cookie" && jar.is_some() {
            if let Some(c) = l.split_once(':').and_then(|(_, v)| for_window(v.trim(), &jar.map(prefix).unwrap_or_default())) {
                reply.push_str(&format!("\r\nSet-Cookie: {c}"));
            }
            continue;
        }
        if matches!(name.as_str(), "x-frame-options" | "content-security-policy" | "content-security-policy-report-only" | "connection" | "keep-alive") {
            continue;
        }
        if html && matches!(name.as_str(), "content-length" | "transfer-encoding") {
            continue;
        }
        reply.push_str("\r\n");
        if name == "location" {
            reply.push_str(&l.replace(&up.origin, own));
        } else {
            reply.push_str(l);
        }
    }
    if html {
        let mut body = rrest;
        (&mut upstream).take(MAX_HTML as u64).read_to_end(&mut body)?;
        let body = inject(&body, &jar.map(|j| cookie_script(&prefix(j))).unwrap_or_default());
        reply.push_str(&format!("\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()));
        client.write_all(reply.as_bytes())?;
        client.write_all(&body)?;
    } else {
        reply.push_str("\r\nConnection: close\r\n\r\n");
        client.write_all(reply.as_bytes())?;
        client.write_all(&rrest)?;
        io::copy(&mut upstream, &mut client)?;
    }
    client.flush()?;
    let _ = client.shutdown(Shutdown::Both);
    Ok(())
}

/// Puts the picker script first in `<head>`, or at the top when the page has none.
fn inject(body: &[u8], before: &str) -> Vec<u8> {
    let tag = format!("{before}<script data-threadline-picker>{}\n{SCRIPT}</script>", tl_core::app_notes::ANCHOR_JS);
    let lower: Vec<u8> = body.iter().map(u8::to_ascii_lowercase).collect();
    let at = find(&lower, b"<head").and_then(|i| lower[i..].iter().position(|&c| c == b'>').map(|j| i + j + 1)).unwrap_or(0);
    let mut out = Vec::with_capacity(body.len() + tag.len());
    out.extend_from_slice(&body[..at]);
    out.extend_from_slice(tag.as_bytes());
    out.extend_from_slice(&body[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_http_and_https_addresses() {
        let up = parse("https://localhost:5173/app").expect("https");
        assert_eq!((up.origin.as_str(), up.host.as_str(), up.host_port.as_str(), up.tls), ("https://localhost:5173", "localhost", "localhost:5173", true));
        assert_eq!(parse("https://shop.test").expect("default port").host_port, "shop.test:443");
        assert_eq!(parse("http://127.0.0.1").expect("http").host_port, "127.0.0.1:80");
        assert_eq!(path_of("https://localhost:5173/app?x=1"), "/app?x=1");
        assert!(local("localhost") && local("shop.test") && !local("example.com"));
    }

    #[test]
    fn the_script_goes_into_the_head() {
        let out = String::from_utf8(inject(b"<!doctype html><HTML><Head lang=en><title>x</title></head><body></body>", "")).expect("utf8");
        assert!(out.starts_with("<!doctype html><HTML><Head lang=en><script data-threadline-picker>"));
        assert!(String::from_utf8(inject(b"<p>bare</p>", "")).expect("utf8").starts_with("<script"));
    }

    #[test]
    fn pages_come_back_with_the_picker_and_without_frame_blocking() {
        let server = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = server.local_addr().expect("addr").port();
        thread::spawn(move || {
            for mut s in server.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let body = if req.starts_with("GET /app.js") { "console.log(1)".to_string() } else { format!("<html><head></head><body>{}</body></html>", req.lines().next().unwrap_or("")) };
                let kind = if req.starts_with("GET /app.js") { "text/javascript" } else { "text/html; charset=utf-8" };
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nX-Frame-Options: DENY\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            }
        });
        let pickers = Pickers::default();
        let url = pickers.picker(&format!("http://127.0.0.1:{port}/start")).expect("proxy");
        assert!(url.ends_with("/start"));
        assert_eq!(pickers.picker(&format!("http://127.0.0.1:{port}/")).expect("same proxy"), format!("{}/", url.trim_end_matches("/start")));
        let get = |path: &str| {
            let addr = url.trim_start_matches("http://").split('/').next().expect("addr").to_string();
            let mut s = TcpStream::connect(addr).expect("connect");
            write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\nAccept-Encoding: gzip\r\n\r\n").expect("write");
            let mut out = String::new();
            s.read_to_string(&mut out).expect("read");
            out
        };
        let page = get("/start");
        assert!(page.contains("<script data-threadline-picker>"));
        assert!(page.contains("GET /start HTTP/1.0"), "{page}");
        assert!(!page.to_lowercase().contains("x-frame-options"));
        let js = get("/app.js");
        assert!(js.ends_with("console.log(1)") && !js.contains("threadline-picker"));
        assert!(pickers.picker("ftp://example.com").is_err());
    }

    struct TestJar(Mutex<tl_core::browser::Jar>);

    impl CookieJar for TestJar {
        fn id(&self) -> String {
            "test".into()
        }
        fn header(&self, host: &str, path: &str, secure: bool) -> Option<String> {
            self.0.lock().ok()?.header(host, path, secure, 0)
        }
        fn keep(&self, host: &str, path: &str, set_cookies: &[String]) {
            if let Ok(mut jar) = self.0.lock() {
                for c in set_cookies {
                    jar.set(c, host, path, 0);
                }
            }
        }
    }

    #[test]
    fn a_profile_keeps_the_apps_cookies_and_sends_them_back() {
        let server = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = server.local_addr().expect("addr").port();
        thread::spawn(move || {
            for mut s in server.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let cookie = req.lines().find(|l| l.to_ascii_lowercase().starts_with("cookie:")).unwrap_or("Cookie: none").to_string();
                let set = if req.starts_with("GET /login") { "Set-Cookie: sid=s3cret; Path=/; HttpOnly; Secure\r\nSet-Cookie: csrf=t1; Path=/; SameSite=None; Secure\r\n" } else { "" };
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n{set}Content-Length: {}\r\n\r\n{cookie}", cookie.len());
            }
        });
        let pickers = Pickers::default();
        let jar: Arc<dyn CookieJar> = Arc::new(TestJar(Mutex::new(tl_core::browser::Jar::default())));
        let url = pickers.picker_with(&format!("http://127.0.0.1:{port}/"), Some(jar.clone())).expect("proxy");
        let plain = pickers.picker(&format!("http://127.0.0.1:{port}/")).expect("proxy");
        assert_ne!(url, plain);
        let get = |base: &str, path: &str, cookie: &str| {
            let addr = base.trim_start_matches("http://").split('/').next().expect("addr").to_string();
            let mut s = TcpStream::connect(addr).expect("connect");
            write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n{cookie}\r\n").expect("write");
            let mut out = String::new();
            s.read_to_string(&mut out).expect("read");
            out
        };
        let mark = prefix(jar.as_ref());
        let login = get(&url, "/login", "");
        assert!(!login.contains("sid=s3cret"), "{login}");
        assert!(login.contains(&format!("Set-Cookie: {mark}csrf=t1; Path=/\r\n")), "{login}");
        let after = get(&url, "/cart", &format!("Cookie: {mark}csrf=old; {mark}seen=1; other=1; tl000000_x=9\r\n"));
        assert!(after.ends_with("Cookie: sid=s3cret; csrf=t1; seen=1"), "{after}");
        assert!(get(&plain, "/cart", "").ends_with("Cookie: none"));
    }
}
