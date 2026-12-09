use tl_core::t;
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use tl_core::ports::{PortError, PortResult, ProcessView, Processes};
use tl_core::OpenApp;

const KEEP: usize = 200_000;

struct Proc {
    command: String,
    child: Child,
    output: Arc<Mutex<Vec<u8>>>,
    exit: Option<i32>,
}

#[derive(Default)]
pub struct ShellProcesses {
    procs: Mutex<HashMap<String, Proc>>,
    pickers: crate::picker::Pickers,
}

fn kill_group(child: &Child) {
    let _ = Command::new("kill").args(["-TERM", &format!("-{}", child.id())]).status();
}

impl Processes for ShellProcesses {
    fn picker(&self, upstream: &str) -> PortResult<String> {
        self.pickers.picker(upstream)
    }

    fn start_with(&self, key: &str, dir: &Path, command: &str, env: &[(String, String)]) -> PortResult<()> {
        self.stop(key);
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(format!("{{ {command}\n}} 2>&1"))
            .current_dir(dir)
            .env("FORCE_COLOR", "0")
            .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| PortError(t!("Could not start the command: {e}", "명령을 시작하지 못했어요: {e}")))?;
        let output = Arc::new(Mutex::new(Vec::new()));
        if let Some(mut out) = child.stdout.take() {
            let sink = output.clone();
            thread::spawn(move || {
                let mut buf = [0u8; 8192];
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if let Ok(mut all) = sink.lock() {
                        all.extend_from_slice(&buf[..n]);
                        if all.len() > KEEP {
                            let cut = all.len() - KEEP;
                            all.drain(..cut);
                        }
                    }
                }
            });
        }
        self.procs.lock().map_err(|_| PortError("lock".into()))?.insert(key.into(), Proc { command: command.into(), child, output, exit: None });
        Ok(())
    }

    fn view(&self, key: &str) -> Option<ProcessView> {
        let mut procs = self.procs.lock().ok()?;
        let p = procs.get_mut(key)?;
        if p.exit.is_none()
            && let Ok(Some(status)) = p.child.try_wait()
        {
            p.exit = Some(status.code().unwrap_or(-1));
        }
        let output = p.output.lock().map(|o| String::from_utf8_lossy(&o).into_owned()).unwrap_or_default();
        Some(ProcessView { command: p.command.clone(), running: p.exit.is_none(), exit_code: p.exit, output })
    }

    fn stop(&self, key: &str) {
        let removed = self.procs.lock().ok().and_then(|mut procs| procs.remove(key));
        if let Some(mut p) = removed
            && p.exit.is_none()
        {
            kill_group(&p.child);
            let _ = p.child.wait();
        }
    }

    fn open_terminal(&self, dir: &Path, command: Option<&str>) -> PortResult<()> {
        let status = match command {
            None => Command::new("open").args(["-a", "Terminal"]).arg(dir).status(),
            Some(cmd) => {
                let script = std::env::temp_dir().join(format!("threadline-{}.command", std::process::id()));
                let quoted = dir.to_string_lossy().replace('\'', "'\\''");
                std::fs::write(&script, format!("#!/bin/sh\ncd '{quoted}' || exit 1\n{cmd}\nexec \"${{SHELL:-/bin/zsh}}\" -l\n")).map_err(|e| PortError(e.to_string()))?;
                let _ = Command::new("chmod").arg("+x").arg(&script).status();
                Command::new("open").args(["-a", "Terminal"]).arg(&script).status()
            }
        };
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(_) => Err(PortError(t!("Terminal didn't open.", "터미널이 열리지 않았어요."))),
            Err(e) => Err(PortError(e.to_string())),
        }
    }

    fn installed_apps(&self) -> Vec<OpenApp> {
        OpenApp::ALL.into_iter().filter(|app| *app == OpenApp::Finder || app_path(*app).is_some()).collect()
    }

    fn open_in(&self, app: OpenApp, dir: &Path) -> PortResult<()> {
        let mut open = Command::new("open");
        if app != OpenApp::Finder {
            let path = app_path(app).ok_or_else(|| PortError(t!("{} isn't installed.", "{}이(가) 설치돼 있지 않아요.", app.app_name())))?;
            open.arg("-a").arg(path);
        }
        match open.arg(dir).status() {
            Ok(s) if s.success() => Ok(()),
            Ok(_) => Err(PortError(t!("{} didn't open.", "{}이(가) 열리지 않았어요.", app.app_name()))),
            Err(e) => Err(PortError(e.to_string())),
        }
    }
}

/// Where the app is: the usual Applications folders first, then a Spotlight lookup by bundle id.
fn app_path(app: OpenApp) -> Option<std::path::PathBuf> {
    let bundle = format!("{}.app", app.app_name());
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let usual = [Some(std::path::PathBuf::from("/Applications")), home.map(|h| h.join("Applications"))];
    if let Some(found) = usual.into_iter().flatten().map(|d| d.join(&bundle)).find(|p| p.is_dir()) {
        return Some(found);
    }
    let out = Command::new("mdfind").arg(format!("kMDItemCFBundleIdentifier == '{}'", app.bundle_id())).output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().map(std::path::PathBuf::from).find(|p| p.is_dir())
}

impl Drop for ShellProcesses {
    fn drop(&mut self) {
        if let Ok(procs) = self.procs.get_mut() {
            for p in procs.values() {
                if p.exit.is_none() {
                    kill_group(&p.child);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn runs_reads_and_stops() {
        let p = ShellProcesses::default();
        let dir = std::env::temp_dir();
        p.start("a", &dir, "echo hello; echo oops >&2").expect("starts");
        for _ in 0..50 {
            if p.view("a").is_some_and(|v| !v.running) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let v = p.view("a").expect("view");
        assert_eq!(v.exit_code, Some(0));
        assert!(v.output.contains("hello") && v.output.contains("oops"));
        p.start_with("e", &dir, "echo \"$TL_X\"", &[("TL_X".into(), "seen".into())]).expect("starts");
        for _ in 0..50 {
            if p.view("e").is_some_and(|v| !v.running) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(p.view("e").expect("view").output.contains("seen"));
        p.start("b", &dir, "sleep 30").expect("starts");
        assert!(p.view("b").expect("view").running);
        p.stop("b");
        assert!(p.view("b").is_none());
    }
}
