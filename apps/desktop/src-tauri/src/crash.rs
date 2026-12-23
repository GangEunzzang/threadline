use crate::watchdog::{Action, Watchdog};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_TEXT: usize = 64 * 1024;
/// The daemon keeps the same number; a window that freezes often must not fill the folder.
const KEEP: usize = 50;

fn folder() -> PathBuf {
    crate::bridge::data_dir().join("logs").join("crashes")
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => format!("{}\n…", &text[..at]),
        None => text.to_string(),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Same file shape as the daemon's `tl_core::crash::CrashRecord`; nothing leaves this Mac from here.
fn write_at(dir: &Path, at_ms: i64, source: &str, kind: &str, message: &str, details: &str) -> Option<PathBuf> {
    let record = json!({
        "source": source,
        "kind": kind,
        "at_ms": at_ms,
        "version": env!("CARGO_PKG_VERSION"),
        "os": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        "message": clip(message),
        "details": clip(details),
    });
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join(format!("{at_ms}-{source}.json"));
    std::fs::write(&path, serde_json::to_string_pretty(&record).ok()?).ok()?;
    prune(dir);
    Some(path)
}

fn stamp(path: &Path) -> i64 {
    path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.split('-').next()).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn prune(dir: &Path) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map(|it| it.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    files.sort_by_key(|p| std::cmp::Reverse(stamp(p)));
    for old in files.into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(old);
    }
}

pub fn write(source: &str, kind: &str, message: &str, details: &str) -> Option<PathBuf> {
    write_at(&folder(), now_ms(), source, kind, message, details)
}

fn panic_hook(dir: PathBuf) -> Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Send + Sync> {
    let previous = std::panic::take_hook();
    Box::new(move |info| {
        write_at(&dir, now_ms(), "shell", "panic", &info.to_string(), &std::backtrace::Backtrace::force_capture().to_string());
        previous(info);
    })
}

pub fn record_panics() {
    std::panic::set_hook(panic_hook(folder()));
}

#[tauri::command]
pub fn record_crash(kind: String, message: String, details: String) -> Result<(), String> {
    if kind != "error" {
        return Err("unknown crash kind".into());
    }
    write("app", &kind, &message, &details);
    Ok(())
}

#[derive(Default)]
pub struct Hangs {
    dog: Mutex<Watchdog>,
    screen: Mutex<String>,
    open: Mutex<Option<i64>>,
}

/// A page that starts over while a freeze is open was reloaded (for example after WebKit replaced a stuck web process).
fn ended(secs: u64, reloaded: bool) -> (String, String) {
    if reloaded {
        (format!("The window stopped responding and was reloaded after {secs} s"), format!("Reloaded after {secs} s"))
    } else {
        (format!("The window stopped responding for {secs} s"), format!("Recovered after {secs} s"))
    }
}

impl Hangs {
    fn apply(&self, action: Option<Action>, reloaded: bool) {
        let screen = self.screen.lock().map(|s| s.clone()).unwrap_or_default();
        let Ok(mut open) = self.open.lock() else { return };
        match action {
            Some(Action::Started { secs }) => {
                let at = now_ms() - secs as i64 * 1000;
                let path = write_at(&folder(), at, "app", "hang", "The window stopped responding", &format!("Still not responding after {secs} s\nScreen: {screen}"));
                *open = path.map(|_| at);
            }
            Some(Action::Ended { secs }) => {
                if let Some(at) = open.take() {
                    let (message, details) = ended(secs, reloaded);
                    write_at(&folder(), at, "app", "hang", &message, &format!("{details}\nScreen: {screen}"));
                }
            }
            None => {}
        }
    }

    pub fn watch(self: Arc<Self>) {
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            let action = self.dog.lock().ok().and_then(|mut d| d.tick(Instant::now()));
            self.apply(action, false);
        });
    }
}

#[tauri::command]
pub fn heartbeat(awake: bool, screen: String, first: bool, hangs: tauri::State<'_, Arc<Hangs>>, tray: tauri::State<'_, Arc<crate::tray::Tray>>) {
    tray.alive();
    // The beat that ends a freeze names the screen that was being drawn, so it is stored before the report is written.
    if let Ok(mut s) = hangs.screen.lock() {
        *s = screen;
    }
    let action = hangs.dog.lock().ok().and_then(|mut d| d.beat(Instant::now(), awake));
    hangs.apply(action, first);
}

/// Debug builds only: `THREADLINE_CRASH_TEST=shell-panic,app-error,app-freeze,app-loop` exercises every capture path for real.
pub fn crash_test(app: &tauri::AppHandle, hangs: Arc<Hangs>) {
    if !cfg!(debug_assertions) {
        return;
    }
    let Ok(list) = std::env::var("THREADLINE_CRASH_TEST") else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        while hangs.dog.lock().map(|d| !d.has_beat()).unwrap_or(false) {
            std::thread::sleep(Duration::from_millis(500));
        }
        std::thread::sleep(Duration::from_secs(2));
        use tauri::Manager;
        let window = app.get_webview_window("main");
        for test in list.split(',').map(str::trim) {
            let js = match test {
                "shell-panic" => {
                    let _ = std::thread::spawn(|| panic!("crash test: shell panic")).join();
                    continue;
                }
                "app-error" => "setTimeout(() => { throw new Error('crash test: window error in ' + location.href) }, 0)",
                "app-hang" => "setTimeout(() => { const t = Date.now(); while (Date.now() - t < 8000) {} }, 0)",
                "app-loop" => "setTimeout(() => { for (;;) {} }, 0)",
                "app-freeze" => "setTimeout(() => { const t = Date.now(); while (Date.now() - t < 60000) {} }, 0)",
                _ => continue,
            };
            if let Some(w) = &window {
                let _ = w.eval(js);
            }
            std::thread::sleep(Duration::from_secs(12));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freeze_ended_by_a_reload_says_so() {
        assert_eq!(ended(40, true).0, "The window stopped responding and was reloaded after 40 s");
        assert_eq!(ended(12, false), ("The window stopped responding for 12 s".to_string(), "Recovered after 12 s".to_string()));
    }

    #[test]
    fn panics_and_window_errors_become_report_files() {
        let dir = std::env::temp_dir().join(format!("tl-shell-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::panic::set_hook(panic_hook(dir.clone()));
        let _ = std::thread::spawn(|| panic!("boom from the shell")).join();
        let _ = std::panic::take_hook();
        let files: Vec<_> = std::fs::read_dir(&dir).expect("folder").flatten().map(|e| e.path()).collect();
        assert_eq!(files.len(), 1);
        let text = std::fs::read_to_string(&files[0]).expect("report");
        let v: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!((v["source"].as_str(), v["kind"].as_str()), (Some("shell"), Some("panic")));
        assert!(v["message"].as_str().unwrap_or_default().contains("boom from the shell"));
        assert!(files[0].to_string_lossy().ends_with("-shell.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
