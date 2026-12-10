//! A stand-in web API for contract tests: answers each request from a route function and records what came in.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct Seen {
    pub path: String,
    pub auth: String,
    pub body: Value,
}

pub struct FakeApi {
    pub base: String,
    pub seen: Arc<Mutex<Vec<Seen>>>,
}

impl FakeApi {
    pub fn start(route: impl Fn(&str, &Value) -> Value + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let path = line.split_whitespace().nth(1).unwrap_or_default().to_string();
                let (mut length, mut auth, mut expect) = (0usize, String::new(), false);
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                    let (name, value) = h.split_once(':').unwrap_or_default();
                    match name.trim().to_lowercase().as_str() {
                        "content-length" => length = value.trim().parse().unwrap_or(0),
                        "authorization" => auth = value.trim().to_string(),
                        "expect" => expect = true,
                        _ => {}
                    }
                }
                let mut out = stream;
                if expect {
                    let _ = out.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
                }
                let mut body = vec![0; length];
                let _ = reader.read_exact(&mut body);
                let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                let reply = route(&path, &body).to_string();
                if let Ok(mut l) = log.lock() {
                    l.push(Seen { path, auth, body });
                }
                let _ = write!(out, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
            }
        });
        Self { base, seen }
    }

    pub fn calls(&self, path_part: &str) -> Vec<Seen> {
        self.seen.lock().map(|l| l.iter().filter(|s| s.path.contains(path_part)).cloned().collect()).unwrap_or_default()
    }
}
