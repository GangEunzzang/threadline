use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use tl_core::t;
use tl_core::ports::{PortError, PortResult};

const SCRIPT: &str = include_str!("picker.js");
const MAX_HEAD: usize = 64 * 1024;
const MAX_HTML: usize = 20 * 1024 * 1024;

/// Local proxies that serve a preview with the element picker added to each HTML page, one per preview address.
#[derive(Default)]
pub struct Pickers {
    by_upstream: Mutex<HashMap<String, String>>,
}

#[derive(Clone)]
struct Upstream {
    origin: String,
    host_port: String,
}

fn parse(upstream: &str) -> Option<Upstream> {
    let rest = upstream.trim().strip_prefix("http://")?;
    let host_port = rest.split(['/', '?', '#']).next()?.to_string();
    if host_port.is_empty() {
        return None;
    }
    let host_port = if host_port.contains(':') { host_port } else { format!("{host_port}:80") };
    Some(Upstream { origin: format!("http://{host_port}"), host_port })
}

impl Pickers {
    pub fn picker(&self, upstream: &str) -> PortResult<String> {
        let up = parse(upstream).ok_or_else(|| PortError::new(t!("Picking works with http:// preview addresses.", "요소 고르기는 http:// 미리보기 주소에서만 돼요.")))?;
        let path = upstream.trim().strip_prefix("http://").and_then(|r| r.find('/').map(|i| r[i..].to_string())).unwrap_or_default();
        let mut map = self.by_upstream.lock().map_err(|_| PortError::new("picker lock"))?;
        if let Some(origin) = map.get(&up.origin) {
            return Ok(format!("{origin}{path}"));
        }
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| PortError::new(e.to_string()))?;
        let port = listener.local_addr().map_err(|e| PortError::new(e.to_string()))?.port();
        let host = if up.host_port.starts_with("127.0.0.1") { "127.0.0.1" } else { "localhost" };
        let origin = format!("http://{host}:{port}");
        let served = up.clone();
        let own = origin.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let up = served.clone();
                let own = own.clone();
                thread::spawn(move || {
                    let _ = serve(stream, &up, &own);
                });
            }
        });
        map.insert(up.origin, origin.clone());
        Ok(format!("{origin}{path}"))
    }
}

fn read_head(stream: &mut TcpStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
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

fn connect(up: &Upstream) -> io::Result<TcpStream> {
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

fn serve(mut client: TcpStream, up: &Upstream, own: &str) -> io::Result<()> {
    let (head, rest) = read_head(&mut client)?;
    let text = String::from_utf8_lossy(&head);
    let lines: Vec<String> = text.split("\r\n").filter(|l| !l.is_empty()).map(str::to_string).collect();
    let Some(first) = lines.first() else { return Ok(()) };
    let mut upstream = connect(up)?;
    let upgrade = header(&lines, "upgrade").is_some();
    let keep = |l: &&String| {
        let name = l.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        !matches!(name.as_str(), "host" | "accept-encoding" | "connection" | "keep-alive" | "proxy-connection" | "origin" | "referer")
            || (upgrade && name == "connection")
    };
    let mut out = String::new();
    if upgrade {
        out.push_str(first);
    } else {
        let mut parts = first.splitn(3, ' ');
        let (method, target) = (parts.next().unwrap_or("GET"), parts.next().unwrap_or("/"));
        out.push_str(&format!("{method} {target} HTTP/1.0"));
    }
    out.push_str(&format!("\r\nHost: {}", up.host_port));
    for l in lines.iter().skip(1).filter(keep) {
        out.push_str("\r\n");
        out.push_str(l);
    }
    if let Some(v) = header(&lines, "origin") {
        out.push_str(&format!("\r\nOrigin: {}", v.replace(own, &up.origin)));
    }
    if let Some(v) = header(&lines, "referer") {
        out.push_str(&format!("\r\nReferer: {}", v.replace(own, &up.origin)));
    }
    if !upgrade {
        out.push_str("\r\nConnection: close");
    }
    out.push_str("\r\n\r\n");
    upstream.write_all(out.as_bytes())?;
    upstream.write_all(&rest)?;

    if upgrade {
        let (c2, u2) = (client.try_clone()?, upstream.try_clone()?);
        let t = thread::spawn(move || pipe(c2, u2));
        pipe(upstream, client);
        let _ = t.join();
        return Ok(());
    }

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
    for l in rlines.iter().skip(1) {
        let name = l.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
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
        let body = inject(&body);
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
fn inject(body: &[u8]) -> Vec<u8> {
    let tag = format!("<script data-threadline-picker>{SCRIPT}</script>");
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
    fn the_script_goes_into_the_head() {
        let out = String::from_utf8(inject(b"<!doctype html><HTML><Head lang=en><title>x</title></head><body></body>")).expect("utf8");
        assert!(out.starts_with("<!doctype html><HTML><Head lang=en><script data-threadline-picker>"));
        assert!(String::from_utf8(inject(b"<p>bare</p>")).expect("utf8").starts_with("<script"));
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
        assert!(pickers.picker("https://example.com").is_err());
    }
}
