use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};
use tl_core::ports::{PaneActivity, PaneSnapshot, PortError, PortResult, TermOutput, Terminals};
use tl_core::t;

/// Output kept per pane for a window that opens it later.
const KEEP: usize = 512 * 1024;

pub type TermSink = Arc<dyn Fn(TermOutput) + Send + Sync>;

/// How often output that changed is written to disk, so a crash loses little.
const SAVE_EVERY: Duration = Duration::from_secs(20);

struct Scrollback {
    data: Vec<u8>,
    end: u64,
    saved_end: u64,
    exit: Option<Option<i32>>,
}

struct Pane {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    out: Arc<Mutex<Scrollback>>,
    /// Output this pane had before the background service last stopped.
    before: Vec<u8>,
    pid: Option<u32>,
    /// When something was last typed into it or shown by it.
    last: Arc<Mutex<Instant>>,
    asleep: Arc<AtomicBool>,
}

impl Pane {
    fn touch(&self) {
        if let Ok(mut l) = self.last.lock() {
            *l = Instant::now();
        }
    }
}

type Panes = Arc<Mutex<HashMap<String, Arc<Pane>>>>;

pub struct PtyTerminals {
    panes: Panes,
    sink: TermSink,
    store: Option<PathBuf>,
    env: Vec<(String, String)>,
}

impl PtyTerminals {
    pub fn new(sink: TermSink) -> Self {
        Self { panes: Arc::new(Mutex::new(HashMap::new())), sink, store: None, env: Vec::new() }
    }

    /// Set in every pane, next to `THREADLINE_PANE`, so programs inside can reach the background service.
    pub fn with_env(mut self, env: Vec<(String, String)>) -> Self {
        self.env = env;
        self
    }

    /// Keeps each pane's output in `dir` as well, and saves what changed every little while.
    pub fn saving_to(sink: TermSink, dir: PathBuf) -> Self {
        let terms = Self { panes: Arc::new(Mutex::new(HashMap::new())), sink, store: Some(dir.clone()), env: Vec::new() };
        let panes = Arc::downgrade(&terms.panes);
        thread::spawn(move || saver(panes, dir));
        terms
    }

    fn pane(&self, id: &str) -> PortResult<Arc<Pane>> {
        self.panes.lock().ok().and_then(|p| p.get(id).cloned()).ok_or_else(|| PortError(t!("This terminal has closed.", "이 터미널은 닫혔어요.")))
    }
}

fn saved_file(dir: &Path, pane: &str) -> Option<PathBuf> {
    let safe = !pane.is_empty() && pane.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    safe.then(|| dir.join(format!("{pane}.log")))
}

fn save(dir: &Path, panes: &Mutex<HashMap<String, Arc<Pane>>>) {
    let all: Vec<(String, Arc<Pane>)> = match panes.lock() {
        Ok(p) => p.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Err(_) => return,
    };
    save_panes(dir, all);
}

fn save_panes(dir: &Path, all: Vec<(String, Arc<Pane>)>) {
    let _ = std::fs::create_dir_all(dir);
    for (id, pane) in all {
        let Some(path) = saved_file(dir, &id) else { continue };
        let data = match pane.out.lock() {
            Ok(mut o) if o.end != o.saved_end => {
                o.saved_end = o.end;
                o.data.clone()
            }
            _ => continue,
        };
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, &data).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

fn saver(panes: Weak<Mutex<HashMap<String, Arc<Pane>>>>, dir: PathBuf) {
    loop {
        thread::sleep(SAVE_EVERY);
        let Some(panes) = panes.upgrade() else { return };
        save(&dir, &panes);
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

pub const PANE_ENV: &str = "THREADLINE_PANE";

fn command(dir: &Path, program: Option<&str>, pane: &str, env: &[(String, String)]) -> CommandBuilder {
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
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.env(PANE_ENV, pane);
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
        let child = pair.slave.spawn_command(command(dir, program, id, &self.env)).map_err(|e| fail(e.to_string()))?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| fail(e.to_string()))?;
        let writer = pair.master.take_writer().map_err(|e| fail(e.to_string()))?;
        let out = Arc::new(Mutex::new(Scrollback { data: Vec::new(), end: 0, saved_end: 0, exit: None }));
        let before = self.store.as_deref().and_then(|d| saved_file(d, id)).and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
        let pid = child.process_id();
        let last = Arc::new(Mutex::new(Instant::now()));
        let asleep = Arc::new(AtomicBool::new(false));
        let pane = Arc::new(Pane { master: Mutex::new(pair.master), writer: Mutex::new(writer), child: Arc::new(Mutex::new(child)), out: out.clone(), before, pid, last: last.clone(), asleep: asleep.clone() });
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
                        if let Ok(mut l) = last.lock() {
                            *l = Instant::now();
                        }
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
            sink(TermOutput::Exit { pane: key, code, asleep: asleep.load(Ordering::SeqCst) });
        });
        Ok(true)
    }

    fn snapshot(&self, id: &str) -> Option<PaneSnapshot> {
        let pane = self.pane(id).ok()?;
        let out = pane.out.lock().ok()?;
        Some(PaneSnapshot { data: out.data.clone(), end: out.end, running: out.exit.is_none(), exit_code: out.exit.flatten(), before: pane.before.clone() })
    }

    fn write(&self, id: &str, data: &[u8]) -> PortResult<()> {
        let pane = self.pane(id)?;
        pane.touch();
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

    fn flush(&self) {
        if let Some(dir) = &self.store {
            save(dir, &self.panes);
        }
    }

    fn activity(&self) -> Vec<PaneActivity> {
        let Ok(panes) = self.panes.lock() else { return Vec::new() };
        panes
            .iter()
            .filter(|(_, p)| p.out.lock().map(|o| o.exit.is_none()).unwrap_or(false))
            .map(|(id, p)| PaneActivity { pane: id.clone(), pid: p.pid, idle_ms: p.last.lock().map(|l| l.elapsed().as_millis() as u64).unwrap_or(0) })
            .collect()
    }

    fn sleep(&self, id: &str) {
        let Some(pane) = self.panes.lock().ok().and_then(|mut p| p.remove(id)) else { return };
        if let Some(dir) = &self.store {
            if let Ok(mut o) = pane.out.lock() {
                o.saved_end = u64::MAX;
            }
            save_panes(dir, vec![(id.to_string(), pane.clone())]);
        }
        pane.asleep.store(true, Ordering::SeqCst);
        if let Some(pid) = pane.pid {
            let _ = std::process::Command::new("kill").args(["-HUP", &format!("-{pid}")]).status();
        }
        if let Ok(mut child) = pane.child.lock() {
            let _ = child.kill();
        }
    }

    fn close(&self, id: &str) {
        if let Some(path) = self.store.as_deref().and_then(|d| saved_file(d, id)) {
            let _ = std::fs::remove_file(path);
        }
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
        self.flush();
        if let Ok(panes) = self.panes.lock() {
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
        assert!(wait_for(|| seen.lock().expect("lock").iter().any(|o| matches!(o, TermOutput::Exit { pane, code: Some(3), asleep: false } if pane == "p3"))));
        let snap = terms.snapshot("p3").expect("snapshot");
        assert!(!snap.running && snap.exit_code == Some(3));
        let streamed: u64 = seen.lock().expect("lock").iter().map(|o| if let TermOutput::Data { pane, bytes, .. } = o && pane == "p3" { bytes.len() as u64 } else { 0 }).sum();
        assert_eq!(streamed, snap.end, "every byte kept was also streamed");
        assert!(terms.write("p1", b"x").is_err());
    }

    #[test]
    fn output_saved_before_a_restart_comes_back_above_the_new_shell() {
        let dir = std::env::temp_dir().join(format!("tl-term-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = PtyTerminals::saving_to(Arc::new(|_| {}), dir.clone());
        let tmp = std::env::temp_dir();
        first.open("p1", &tmp, Some("printf 'built ok'; sleep 30"), 80, 24).expect("opens");
        assert!(wait_for(|| first.snapshot("p1").is_some_and(|s| String::from_utf8_lossy(&s.data).contains("built ok"))));
        assert!(first.snapshot("p1").expect("snapshot").before.is_empty());
        first.flush();
        drop(first);
        assert!(String::from_utf8_lossy(&std::fs::read(dir.join("p1.log")).expect("saved")).contains("built ok"));

        let second = PtyTerminals::saving_to(Arc::new(|_| {}), dir.clone());
        second.open("p1", &tmp, Some("sleep 30"), 80, 24).expect("opens again");
        let snap = second.snapshot("p1").expect("snapshot");
        assert!(String::from_utf8_lossy(&snap.before).contains("built ok"));
        assert!(!String::from_utf8_lossy(&snap.data).contains("built ok"));
        second.close("p1");
        assert!(!dir.join("p1.log").exists(), "closing a pane forgets its output");
        assert!(saved_file(&dir, "../x").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pane_knows_its_id_and_the_service_env() {
        let terms = PtyTerminals::new(Arc::new(|_| {})).with_env(vec![("THREADLINE_AGENT_HOOK".into(), "/x/threadline".into())]);
        terms.open("pane-7", &std::env::temp_dir(), Some("printf '<%s|%s>' \"$THREADLINE_PANE\" \"$THREADLINE_AGENT_HOOK\"; sleep 5"), 80, 24).expect("opens");
        assert!(wait_for(|| terms.snapshot("pane-7").is_some_and(|s| String::from_utf8_lossy(&s.data).contains("<pane-7|/x/threadline>"))));
        terms.close("pane-7");
    }

    #[test]
    fn keeps_the_end_of_long_output() {
        let mut data = vec![b'a'; KEEP + 100];
        data[150] = b'\n';
        trim(&mut data);
        assert_eq!(data.len(), KEEP + 100 - 151);
    }
}
