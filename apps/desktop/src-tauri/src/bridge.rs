use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::io::Lines;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;
use tokio::sync::{oneshot, Mutex};

pub const EVENT: &str = "daemon://event";
pub const STATUS: &str = "daemon://status";

pub struct Bridge {
    app: AppHandle,
    writer: Mutex<Option<OwnedWriteHalf>>,
    pending: Mutex<HashMap<u64, oneshot::Sender<(bool, Value)>>>,
    next: AtomicU64,
}

pub(crate) fn data_dir() -> PathBuf {
    std::env::var_os("THREADLINE_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|d| d.join("dev.threadline")))
        .unwrap_or_else(|| PathBuf::from(".threadline-data"))
}

fn daemon_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join("threadline-daemon");
    candidate.exists().then_some(candidate)
}

async fn request(write: &mut OwnedWriteHalf, lines: &mut Lines<BufReader<OwnedReadHalf>>, method: &str) -> Option<Value> {
    let line = format!("{}\n", json!({ "id": 0, "method": method }));
    write.write_all(line.as_bytes()).await.ok()?;
    let read = async {
        while let Ok(Some(line)) = lines.next_line().await {
            let msg: Value = serde_json::from_str(&line).ok()?;
            if msg.get("id").and_then(Value::as_u64) == Some(0) {
                return msg.get("ok").and_then(Value::as_bool).unwrap_or(false).then(|| msg["result"].clone());
            }
        }
        None
    };
    tokio::time::timeout(Duration::from_secs(3), read).await.ok().flatten()
}

fn modified_ms(path: &std::path::Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// A daemon left over from another build keeps serving old code; swap it when nothing is running.
async fn replace_if_stale(write: &mut OwnedWriteHalf, lines: &mut Lines<BufReader<OwnedReadHalf>>) -> bool {
    let Some(ours) = daemon_binary() else { return false };
    let Some(info) = request(write, lines, "daemon.info").await else { return false };
    let theirs = info.get("exe").and_then(Value::as_str).unwrap_or_default();
    let same_binary = std::fs::canonicalize(theirs).ok() == std::fs::canonicalize(&ours).ok();
    let started = info.get("started_ms").and_then(Value::as_i64).unwrap_or(0);
    let stale = !same_binary || modified_ms(&ours) > started;
    let idle = info.get("running").and_then(Value::as_u64) == Some(0);
    stale && idle && request(write, lines, "daemon.shutdown").await.is_some()
}

impl Bridge {
    pub fn new(app: AppHandle) -> Self {
        Self { app, writer: Mutex::new(None), pending: Mutex::new(HashMap::new()), next: AtomicU64::new(1) }
    }

    pub async fn run(self: std::sync::Arc<Self>) {
        loop {
            match self.open().await {
                Some(lines) => self.read_loop(lines).await,
                None => tokio::time::sleep(Duration::from_secs(2)).await,
            }
        }
    }

    async fn open(&self) -> Option<Lines<BufReader<OwnedReadHalf>>> {
        let sock = data_dir().join("daemon.sock");
        let mut started = false;
        let mut replaced = false;
        for attempt in 0..60 {
            if let Ok(stream) = UnixStream::connect(&sock).await {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                if !replaced && replace_if_stale(&mut write, &mut lines).await {
                    replaced = true;
                    started = false;
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    continue;
                }
                *self.writer.lock().await = Some(write);
                let _ = self.app.emit(STATUS, json!({ "connected": true }));
                return Some(lines);
            }
            if !started {
                started = true;
                self.spawn_daemon();
            }
            let _ = self.app.emit(STATUS, json!({ "connected": false, "attempt": attempt }));
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let _ = self.app.emit(STATUS, json!({ "connected": false, "failed": true }));
        None
    }

    fn spawn_daemon(&self) {
        let Some(bin) = daemon_binary() else {
            eprintln!("threadline: daemon binary not found next to the app");
            return;
        };
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let log = std::fs::File::create(dir.join("daemon.log")).ok();
        let mut cmd = Command::new(bin);
        cmd.stdin(Stdio::null()).stdout(Stdio::null());
        match log {
            Some(file) => cmd.stderr(file),
            None => cmd.stderr(Stdio::null()),
        };
        if let Err(e) = cmd.spawn() {
            eprintln!("threadline: could not start the daemon: {e}");
        }
    }

    async fn read_loop(&self, mut lines: Lines<BufReader<OwnedReadHalf>>) {
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(event) = msg.get("event") {
                let _ = self.app.emit(EVENT, event.clone());
            } else if let Some(id) = msg.get("id").and_then(Value::as_u64) {
                let ok = msg.get("ok").and_then(Value::as_bool).unwrap_or(false);
                let result = msg.get("result").cloned().unwrap_or(Value::Null);
                if let Some(tx) = self.pending.lock().await.remove(&id) {
                    let _ = tx.send((ok, result));
                }
            }
        }
        *self.writer.lock().await = None;
        for (_, tx) in self.pending.lock().await.drain() {
            let _ = tx.send((false, Value::String("Lost the connection to the background service.".into())));
        }
        let _ = self.app.emit(STATUS, json!({ "connected": false }));
    }

    pub async fn is_connected(&self) -> bool {
        self.writer.lock().await.is_some()
    }

    pub async fn call(&self, method: &str, params: Option<Value>) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let mut msg = json!({ "id": id, "method": method });
        if let Some(p) = params {
            msg["params"] = p;
        }
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);
        {
            let mut guard = self.writer.lock().await;
            let writer = guard.as_mut().ok_or("Starting the background service…")?;
            let mut line = msg.to_string();
            line.push('\n');
            writer.write_all(line.as_bytes()).await.map_err(|e| e.to_string())?;
        }
        match rx.await {
            Ok((true, result)) => Ok(result),
            Ok((false, err)) => Err(err.as_str().map(str::to_string).unwrap_or_else(|| err.to_string())),
            Err(_) => Err("The background service stopped responding.".into()),
        }
    }
}
