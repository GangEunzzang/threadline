use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use tl_core::ports::{PaneSnapshot, PortError, PortResult, TermOutput, Terminals};
use tl_core::t;

/// Output kept per pane for a window that opens it later.
const KEEP: usize = 512 * 1024;

pub type TermSink = Arc<dyn Fn(TermOutput) + Send + Sync>;

struct Scrollback {
    data: Vec<u8>,
    end: u64,
    exit: Option<Option<i32>>,
}

struct Pane {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    out: Arc<Mutex<Scrollback>>,
}

pub struct PtyTerminals {
    panes: Mutex<HashMap<String, Arc<Pane>>>,
    sink: TermSink,
}

impl PtyTerminals {
    pub fn new(sink: TermSink) -> Self {
        Self { panes: Mutex::new(HashMap::new()), sink }
    }

    fn pane(&self, id: &str) -> PortResult<Arc<Pane>> {
        self.panes.lock().ok().and_then(|p| p.get(id).cloned()).ok_or_else(|| PortError(t!("This terminal has closed.", "이 터미널은 닫혔어요.")))
    }
}

fn shell() -> String {
    std::env::var("SHELL")
        .ok()
        .filter(|s| Path::new(s).exists())
        .or_else(|| ["/bin/zsh", "/bin/bash"].into_iter().find(|s| Path::new(s).exists()).map(String::from))
        .unwrap_or_else(|| "/bin/sh".into())
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { rows: rows.max(2), cols: cols.max(10), pixel_width: 0, pixel_height: 0 }
}

/// Drops the start of the kept output, at a line break when there's one near, so replays don't begin mid-sequence.
fn trim(data: &mut Vec<u8>) {
    if data.len() <= KEEP {
        return;
    }
    let mut cut = data.len() - KEEP;
    if let Some(nl) = data[cut..].iter().take(4096).position(|b| *b == b'\n') {
        cut += nl + 1;
    }
    data.drain(..cut);
}

fn command(dir: &Path, program: Option<&str>) -> CommandBuilder {
    let shell = shell();
    let mut cmd = CommandBuilder::new(&shell);
    cmd.arg("-l");
    if let Some(program) = program {
        cmd.arg("-c");
        cmd.arg(format!("{program}; exec \"{shell}\" -l"));
    }
    cmd.cwd(dir);
    for key in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_SSE_PORT", "NO_COLOR", "FORCE_COLOR"] {
        cmd.env_remove(key);
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "Threadline");
    if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() && std::env::var_os("LC_CTYPE").is_none() {
        cmd.env("LANG", "en_US.UTF-8");
    }
    cmd
}

impl Terminals for PtyTerminals {
    fn open(&self, id: &str, dir: &Path, program: Option<&str>, cols: u16, rows: u16) -> PortResult<bool> {
        let mut panes = self.panes.lock().map_err(|_| PortError("lock".into()))?;
        if panes.contains_key(id) {
            return Ok(false);
        }
        let fail = |e: String| PortError(t!("The terminal didn't start: {e}", "터미널을 시작하지 못했어요: {e}"));
        let pair = native_pty_system().openpty(size(cols, rows)).map_err(|e| fail(e.to_string()))?;
        let child = pair.slave.spawn_command(command(dir, program)).map_err(|e| fail(e.to_string()))?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| fail(e.to_string()))?;
        let writer = pair.master.take_writer().map_err(|e| fail(e.to_string()))?;
        let out = Arc::new(Mutex::new(Scrollback { data: Vec::new(), end: 0, exit: None }));
        let pane = Arc::new(Pane { master: Mutex::new(pair.master), writer: Mutex::new(writer), child: Arc::new(Mutex::new(child)), out: out.clone() });
        let child = pane.child.clone();
        panes.insert(id.to_string(), pane);
        drop(panes);
        let sink = self.sink.clone();
        let key = id.to_string();
        thread::spawn(move || {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let at = match out.lock() {
                            Ok(mut o) => {
                                let at = o.end;
                                o.data.extend_from_slice(&buf[..n]);
                                o.end += n as u64;
                                trim(&mut o.data);
                                at
                            }
                            Err(_) => break,
                        };
                        sink(TermOutput::Data { pane: key.clone(), at, bytes: buf[..n].to_vec() });
                    }
                }
            }
            let code = child.lock().ok().and_then(|mut c| c.wait().ok()).map(|s| s.exit_code() as i32);
            if let Ok(mut o) = out.lock() {
                o.exit = Some(code);
            }
            sink(TermOutput::Exit { pane: key, code });
        });
        Ok(true)
    }

    fn snapshot(&self, id: &str) -> Option<PaneSnapshot> {
        let pane = self.pane(id).ok()?;
        let out = pane.out.lock().ok()?;
        Some(PaneSnapshot { data: out.data.clone(), end: out.end, running: out.exit.is_none(), exit_code: out.exit.flatten() })
    }

    fn write(&self, id: &str, data: &[u8]) -> PortResult<()> {
        let pane = self.pane(id)?;
        let mut w = pane.writer.lock().map_err(|_| PortError("lock".into()))?;
        w.write_all(data).and_then(|_| w.flush()).map_err(|e| PortError(e.to_string()))
    }

    fn resize(&self, id: &str, cols: u16, rows: u16) -> PortResult<()> {
        let pane = self.pane(id)?;
        let master = pane.master.lock().map_err(|_| PortError("lock".into()))?;
        let next = size(cols, rows);
        if master.get_size().is_ok_and(|now| now.cols == next.cols && now.rows == next.rows) {
            return Ok(());
        }
        master.resize(next).map_err(|e| PortError(e.to_string()))
    }

    fn redraw(&self, id: &str) {
        let Ok(pane) = self.pane(id) else { return };
        let Ok(master) = pane.master.lock() else { return };
        let Ok(now) = master.get_size() else { return };
        let _ = master.resize(PtySize { rows: now.rows.saturating_sub(1).max(2), ..now });
        let _ = master.resize(now);
    }

    fn close(&self, id: &str) {
        let removed = self.panes.lock().ok().and_then(|mut p| p.remove(id));
        if let Some(pane) = removed
            && let Ok(mut child) = pane.child.lock()
        {
            let _ = child.kill();
        }
    }
}

impl Drop for PtyTerminals {
    fn drop(&mut self) {
        if let Ok(panes) = self.panes.get_mut() {
            for pane in panes.values() {
                if let Ok(mut child) = pane.child.lock() {
                    let _ = child.kill();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_for(what: impl Fn() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if what() {
                return true;
            }
            thread::sleep(Duration::from_millis(30));
        }
        false
    }

    #[test]
    fn a_pane_runs_takes_input_resizes_and_closes() {
        let seen: Arc<Mutex<Vec<TermOutput>>> = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let terms = PtyTerminals::new(Arc::new(move |o| log.lock().expect("lock").push(o)));
        let dir = std::env::temp_dir();
        assert!(terms.open("p1", &dir, Some("cat"), 80, 24).expect("opens"));
        assert!(!terms.open("p1", &dir, Some("cat"), 80, 24).expect("already open"));
        terms.write("p1", "héllo 한글\n".as_bytes()).expect("writes");
        assert!(wait_for(|| terms.snapshot("p1").is_some_and(|s| String::from_utf8_lossy(&s.data).contains("héllo 한글"))));
        assert!(terms.open("p2", &dir, Some("read x; stty size"), 80, 24).expect("opens"));
        terms.resize("p2", 120, 40).expect("resizes");
        terms.write("p2", b"\n").expect("writes");
        assert!(wait_for(|| terms.snapshot("p2").is_some_and(|s| String::from_utf8_lossy(&s.data).contains("40 120"))));
        terms.close("p2");
        terms.close("p1");
        assert!(terms.snapshot("p1").is_none());
        assert!(terms.open("p3", &dir, Some("printf done; exit 3"), 80, 24).expect("opens"));
        assert!(wait_for(|| seen.lock().expect("lock").iter().any(|o| matches!(o, TermOutput::Exit { pane, code: Some(3) } if pane == "p3"))));
        let snap = terms.snapshot("p3").expect("snapshot");
        assert!(!snap.running && snap.exit_code == Some(3));
        let streamed: u64 = seen.lock().expect("lock").iter().map(|o| if let TermOutput::Data { pane, bytes, .. } = o && pane == "p3" { bytes.len() as u64 } else { 0 }).sum();
        assert_eq!(streamed, snap.end, "every byte kept was also streamed");
        assert!(terms.write("p1", b"x").is_err());
    }

    #[test]
    fn keeps_the_end_of_long_output() {
        let mut data = vec![b'a'; KEEP + 100];
        data[150] = b'\n';
        trim(&mut data);
        assert_eq!(data.len(), KEEP + 100 - 151);
    }
}
