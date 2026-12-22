//! A small Chrome DevTools Protocol client over one websocket, with flattened sessions per tab.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::Message;

type Waiter = Sender<Result<Value, String>>;

/// What `call_unless` answers when it stopped waiting.
pub const STOPPED: &str = "stopped waiting";

struct Shared {
    out: Mutex<Sender<String>>,
    pending: Mutex<HashMap<u64, Waiter>>,
    next: AtomicU64,
    alive: AtomicBool,
}

impl Shared {
    fn post(&self, session: Option<&str>, method: &str, params: Value) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = json!(s);
        }
        if let Ok(out) = self.out.lock() {
            let _ = out.send(msg.to_string());
        }
        id
    }
}

/// Sends without waiting for the answer; safe to use from the event callback.
#[derive(Clone)]
pub struct Poster(Arc<Shared>);

impl Poster {
    pub fn post(&self, session: Option<&str>, method: &str, params: Value) {
        self.0.post(session, method, params);
    }
}

pub struct Cdp {
    shared: Arc<Shared>,
}

pub type OnEvent = Box<dyn FnMut(&Poster, Option<&str>, &str, &Value) + Send>;

impl Cdp {
    pub fn connect(ws_url: &str, mut on_event: OnEvent) -> Result<Self, String> {
        let rest = ws_url.strip_prefix("ws://").ok_or_else(|| format!("not a ws:// address: {ws_url}"))?;
        let host = rest.split('/').next().unwrap_or(rest);
        let stream = TcpStream::connect(host).map_err(|e| format!("Couldn't reach the browser: {e}"))?;
        let (mut ws, _) = tungstenite::client(ws_url, stream).map_err(|e| format!("Couldn't talk to the browser: {e}"))?;
        ws.get_mut().set_read_timeout(Some(Duration::from_millis(15))).map_err(|e| e.to_string())?;
        let (tx, rx): (Sender<String>, Receiver<String>) = mpsc::channel();
        let shared = Arc::new(Shared { out: Mutex::new(tx), pending: Mutex::default(), next: AtomicU64::new(1), alive: AtomicBool::new(true) });
        let io = shared.clone();
        std::thread::spawn(move || {
            let poster = Poster(io.clone());
            'outer: loop {
                while let Ok(text) = rx.try_recv() {
                    if ws.send(Message::text(text)).is_err() {
                        break 'outer;
                    }
                }
                match ws.read() {
                    Ok(Message::Text(t)) => {
                        let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                        if let Some(id) = v.get("id").and_then(Value::as_u64) {
                            let waiter = io.pending.lock().ok().and_then(|mut p| p.remove(&id));
                            if let Some(w) = waiter {
                                let r = match v.get("error") {
                                    Some(e) => Err(e.get("message").and_then(Value::as_str).unwrap_or("the browser refused").to_string()),
                                    None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
                                };
                                let _ = w.send(r);
                            }
                        } else if let Some(method) = v.get("method").and_then(Value::as_str) {
                            let params = v.get("params").cloned().unwrap_or(Value::Null);
                            on_event(&poster, v.get("sessionId").and_then(Value::as_str), method, &params);
                        }
                    }
                    Ok(Message::Close(_)) => break,
                    Ok(_) => {}
                    Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                    Err(_) => break,
                }
            }
            io.alive.store(false, Ordering::Relaxed);
            if let Ok(mut p) = io.pending.lock() {
                for (_, w) in p.drain() {
                    let _ = w.send(Err("The browser closed.".into()));
                }
            }
        });
        Ok(Self { shared })
    }

    pub fn alive(&self) -> bool {
        self.shared.alive.load(Ordering::Relaxed)
    }

    pub fn poster(&self) -> Poster {
        Poster(self.shared.clone())
    }

    pub fn call(&self, session: Option<&str>, method: &str, params: Value) -> Result<Value, String> {
        self.call_for(session, method, params, Duration::from_secs(30))
    }

    pub fn call_for(&self, session: Option<&str>, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        self.call_unless(session, method, params, wait, &|| false)
    }

    /// Like `call_for`, but gives up early with [`STOPPED`] once `stop` says so, such as when the page opened a dialog.
    pub fn call_unless(&self, session: Option<&str>, method: &str, params: Value, wait: Duration, stop: &dyn Fn() -> bool) -> Result<Value, String> {
        if !self.alive() {
            return Err("The browser closed.".into());
        }
        let (tx, rx) = mpsc::channel();
        let id = self.shared.next.fetch_add(1, Ordering::Relaxed);
        self.shared.pending.lock().map_err(|e| e.to_string())?.insert(id, tx);
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = json!(s);
        }
        self.shared.out.lock().map_err(|e| e.to_string())?.send(msg.to_string()).map_err(|_| "The browser closed.".to_string())?;
        let started = std::time::Instant::now();
        loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(r) => return r,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err("The browser closed.".into()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let stopped = stop();
            if stopped || started.elapsed() > wait {
                if let Ok(mut p) = self.shared.pending.lock() {
                    p.remove(&id);
                }
                return Err(if stopped { STOPPED.to_string() } else { format!("The browser didn't answer {method} in {} s.", wait.as_secs()) });
            }
        }
    }
}
