use serde_json::Value;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tl_api::Request;

use crate::fail::Fail;

pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next: u64,
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("THREADLINE_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(sock) = std::env::var_os("THREADLINE_SOCKET").map(PathBuf::from)
        && let Some(dir) = sock.parent()
    {
        return dir.to_path_buf();
    }
    dirs::data_dir().map(|d| d.join("dev.threadline")).unwrap_or_else(|| PathBuf::from(".threadline-data"))
}

pub fn socket_path() -> PathBuf {
    std::env::var_os("THREADLINE_SOCKET").map(PathBuf::from).unwrap_or_else(|| data_dir().join("daemon.sock"))
}

fn daemon_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok().and_then(|e| std::fs::canonicalize(e).ok());
    let beside = exe.as_deref().and_then(Path::parent).map(|d| d.join("threadline-daemon"));
    [beside, Some(PathBuf::from("/Applications/Threadline.app/Contents/MacOS/threadline-daemon"))].into_iter().flatten().find(|p| p.is_file())
}

fn start_daemon() -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let bin = daemon_binary().ok_or("Threadline isn't installed here: no threadline-daemon next to this command or in /Applications/Threadline.app.")?;
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let log = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("daemon.log")).ok();
    let mut cmd = Command::new(bin);
    cmd.env("THREADLINE_DATA_DIR", &dir).stdin(Stdio::null()).stdout(Stdio::null()).process_group(0);
    match log {
        Some(file) => cmd.stderr(file),
        None => cmd.stderr(Stdio::null()),
    };
    cmd.spawn().map(|_| ()).map_err(|e| format!("Couldn't start the Threadline background service: {e}"))
}

/// A socket given on its own belongs to a service someone else runs (an agent run, a plugin); starting one there would use its folder as data.
fn may_start(socket_set: bool, data_dir_set: bool) -> bool {
    !socket_set || data_dir_set
}

impl Client {
    /// Connects to the running background service, starting it when nothing answers.
    pub fn connect() -> Result<Self, Fail> {
        Self::connect_raw().map_err(Fail::unreachable)
    }

    fn connect_raw() -> Result<Self, String> {
        let sock = socket_path();
        if let Ok(stream) = UnixStream::connect(&sock) {
            return Self::over(stream);
        }
        if !may_start(std::env::var_os("THREADLINE_SOCKET").is_some(), std::env::var_os("THREADLINE_DATA_DIR").is_some()) {
            return Err(format!("Nothing answers at {}. Is Threadline running?", sock.display()));
        }
        start_daemon()?;
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(100));
            if let Ok(stream) = UnixStream::connect(&sock) {
                return Self::over(stream);
            }
        }
        Err(format!("The Threadline background service didn't start. See {}.", data_dir().join("daemon.log").display()))
    }

    fn over(stream: UnixStream) -> Result<Self, String> {
        let writer = stream.try_clone().map_err(|e| e.to_string())?;
        Ok(Self { reader: BufReader::new(stream), writer, next: 1 })
    }

    pub fn call(&mut self, req: &Request) -> Result<Value, Fail> {
        let id = self.next;
        self.next += 1;
        let mut msg = serde_json::to_value(req).map_err(|e| Fail::from(e.to_string()))?;
        if let Some(obj) = msg.as_object_mut() {
            obj.insert("id".into(), Value::from(id));
        }
        let mut line = msg.to_string();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).map_err(|e| Fail::unreachable(format!("Lost the background service: {e}")))?;
        self.reader.get_ref().set_read_timeout(None).map_err(|e| Fail::unreachable(e.to_string()))?;
        loop {
            let Some(msg) = self.read_line().map_err(Fail::unreachable)? else { return Err(Fail::unreachable("The background service closed the connection.".into())) };
            if msg.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            let result = msg.get("result").cloned().unwrap_or(Value::Null);
            return if msg.get("ok").and_then(Value::as_bool) == Some(true) {
                Ok(result)
            } else {
                Err(Fail::rejected(result.as_str().map(str::to_string).unwrap_or_else(|| result.to_string())))
            };
        }
    }

    /// The next thread event's feature id, or `None` when `timeout` passes first.
    pub fn next_event(&mut self, timeout: Duration) -> Result<Option<String>, Fail> {
        self.next_event_raw(timeout).map_err(Fail::unreachable)
    }

    fn next_event_raw(&mut self, timeout: Duration) -> Result<Option<String>, String> {
        let until = Instant::now() + timeout;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            self.reader.get_ref().set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
            match self.read_line() {
                Ok(Some(msg)) => {
                    if let Some(feature) = msg.pointer("/event/event/feature_id").and_then(Value::as_str) {
                        return Ok(Some(feature.to_string()));
                    }
                }
                Ok(None) => return Err("The background service closed the connection.".into()),
                Err(e) if e == TIMED_OUT => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }

    fn read_line(&mut self) -> Result<Option<Value>, String> {
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(serde_json::from_str(&line).unwrap_or(Value::Null))),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Err(TIMED_OUT.into()),
            Err(e) => Err(e.to_string()),
        }
    }
}

const TIMED_OUT: &str = "timed out";

#[cfg(test)]
mod tests {
    #[test]
    fn starts_a_service_only_where_it_owns_the_data() {
        assert!(super::may_start(false, false));
        assert!(super::may_start(true, true));
        assert!(!super::may_start(true, false));
    }
}
