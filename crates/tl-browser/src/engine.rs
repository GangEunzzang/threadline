//! Finds a Chromium-family browser on this Mac and starts it headless with the DevTools protocol on.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine {
    pub path: PathBuf,
    pub name: String,
    shell: bool,
}

const APPS: &[(&str, &str)] = &[
    ("Google Chrome.app/Contents/MacOS/Google Chrome", "Google Chrome"),
    ("Chromium.app/Contents/MacOS/Chromium", "Chromium"),
    ("Microsoft Edge.app/Contents/MacOS/Microsoft Edge", "Microsoft Edge"),
    ("Brave Browser.app/Contents/MacOS/Brave Browser", "Brave"),
    ("Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing", "Chrome for Testing"),
];

/// The command that installs a small headless Chromium when there's no browser to use.
pub const INSTALL: &str = "npx -y playwright@latest install --only-shell chromium";
pub const DOWNLOAD_URL: &str = "https://www.google.com/chrome/";

fn playwright_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PLAYWRIGHT_BROWSERS_PATH").filter(|p| !p.is_empty() && p != "0") {
        return Some(PathBuf::from(p));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Caches/ms-playwright"))
}

/// Playwright's own Chromium builds, newest first: the headless shell, then full Chromium.
fn playwright_engines(dir: &Path) -> Vec<Engine> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<(u32, Engine)> = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let (prefix, shell) = if name.starts_with("chromium_headless_shell-") {
            ("chromium_headless_shell-", true)
        } else if name.starts_with("chromium-") {
            ("chromium-", false)
        } else {
            continue;
        };
        let rev: u32 = name[prefix.len()..].parse().unwrap_or(0);
        let Ok(inner) = fs::read_dir(e.path()) else { continue };
        for sub in inner.flatten() {
            let candidates: Vec<PathBuf> = if shell {
                vec![sub.path().join("chrome-headless-shell"), sub.path().join("headless_shell")]
            } else {
                APPS.iter().map(|(p, _)| sub.path().join(p)).collect()
            };
            if let Some(path) = candidates.into_iter().find(|p| p.is_file()) {
                found.push((rev * 2 + u32::from(shell), Engine { path, name: "Chromium".into(), shell }));
            }
        }
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.0));
    found.into_iter().map(|(_, e)| e).collect()
}

pub fn find() -> Option<Engine> {
    if let Some(p) = std::env::var_os("THREADLINE_CHROME").filter(|p| !p.is_empty()).map(PathBuf::from) {
        let shell = p.file_name().is_some_and(|n| n.to_string_lossy().contains("headless"));
        return p.is_file().then(|| Engine { path: p, name: "Chromium".into(), shell });
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    for root in [Some(PathBuf::from("/Applications")), home.map(|h| h.join("Applications"))].into_iter().flatten() {
        for (rel, name) in APPS {
            let p = root.join(rel);
            if p.is_file() {
                return Some(Engine { path: p, name: (*name).into(), shell: false });
            }
        }
    }
    playwright_dir().and_then(|d| playwright_engines(&d).into_iter().next())
}

pub struct Process {
    child: Child,
    pub ws: String,
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A browser a stopped background service left running on this profile is stopped first; one profile, one browser.
fn stop_stale(profile: &Path) {
    let pid_file = profile.join("threadline.pid");
    let Some(pid) = fs::read_to_string(&pid_file).ok().and_then(|s| s.trim().parse::<u32>().ok()) else { return };
    let Ok(out) = Command::new("ps").args(["-p", &pid.to_string(), "-o", "command="]).output() else { return };
    if String::from_utf8_lossy(&out.stdout).contains(&profile.to_string_lossy().to_string()) {
        let _ = Command::new("kill").arg(pid.to_string()).status();
        std::thread::sleep(Duration::from_millis(300));
    }
    let _ = fs::remove_file(pid_file);
}

pub fn launch(engine: &Engine, profile: &Path, width: u32, height: u32) -> Result<Process, String> {
    fs::create_dir_all(profile).map_err(|e| e.to_string())?;
    stop_stale(profile);
    let port_file = profile.join("DevToolsActivePort");
    let _ = fs::remove_file(&port_file);
    let child = Command::new(&engine.path)
        .arg(if engine.shell { "--headless" } else { "--headless=new" })
        .args([
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-gpu",
            "--mute-audio",
            "--disable-extensions",
            "--disable-background-networking",
            "--disable-sync",
            "--password-store=basic",
            "--use-mock-keychain",
        ])
        .arg(format!("--window-size={width},{height}"))
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Couldn't start {}: {e}", engine.name))?;
    let _ = fs::write(profile.join("threadline.pid"), child.id().to_string());
    let mut process = Process { child, ws: String::new() };
    let started = Instant::now();
    loop {
        if let Ok(text) = fs::read_to_string(&port_file) {
            let mut lines = text.lines();
            if let (Some(port), Some(path)) = (lines.next(), lines.next()) {
                process.ws = format!("ws://127.0.0.1:{}{}", port.trim(), path.trim());
                return Ok(process);
            }
        }
        if let Ok(Some(status)) = process.child.try_wait() {
            return Err(format!("{} quit as it started ({status}).", engine.name));
        }
        if started.elapsed() > Duration::from_secs(20) {
            return Err(format!("{} didn't start in 20 s.", engine.name));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_the_newest_playwright_shell() {
        let root = std::env::temp_dir().join(format!("tl-browser-engines-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (dir, file) in [
            ("chromium_headless_shell-1100/chrome-mac", "headless_shell"),
            ("chromium_headless_shell-1255/chrome-headless-shell-mac-arm64", "chrome-headless-shell"),
            ("chromium-1200/chrome-mac/Chromium.app/Contents/MacOS", "Chromium"),
        ] {
            let d = root.join(dir);
            fs::create_dir_all(&d).expect("dir");
            fs::write(d.join(file), "").expect("file");
        }
        let found = playwright_engines(&root);
        assert_eq!(found.len(), 3);
        assert!(found[0].path.ends_with("chromium_headless_shell-1255/chrome-headless-shell-mac-arm64/chrome-headless-shell"));
        assert!(found[0].shell);
        assert!(found[1].path.to_string_lossy().contains("chromium-1200"));
        let _ = fs::remove_dir_all(&root);
    }
}
