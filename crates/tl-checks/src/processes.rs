use tl_core::t;
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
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
    /// Set once everything the command printed has been read.
    drained: Arc<std::sync::atomic::AtomicBool>,
    /// The exit code and when it was first seen, until the output is all read.
    ended: Option<(i32, std::time::Instant)>,
    exit: Option<i32>,
}

/// How long a command that has ended waits for its last output before it is called finished. A helper it left behind can
/// hold the pipe open for good, so this is not forever.
const DRAIN: std::time::Duration = std::time::Duration::from_millis(500);

#[derive(Default)]
pub struct ShellProcesses {
    procs: Mutex<HashMap<String, Proc>>,
    pickers: crate::picker::Pickers,
    record: crate::orphans::Record,
}

impl ShellProcesses {
    /// Keeps what runs in `file`, so a later background service can stop what this one leaves behind.
    pub fn recording_to(file: PathBuf) -> Self {
        Self { procs: Mutex::default(), pickers: crate::picker::Pickers::default(), record: crate::orphans::Record::at(file) }
    }

    /// Stops every command and what it started, before the background service exits.
    pub fn stop_all(&self) {
        let all: Vec<Proc> = self.procs.lock().map(|mut p| p.drain().map(|(_, v)| v).collect()).unwrap_or_default();
        for mut p in all {
            // A command that already ended may have left helpers in its group (an idb_companion, say) meant to outlive it.
            if p.exit.is_none() && matches!(p.child.try_wait(), Ok(None)) {
                crate::orphans::stop_group(p.child.id());
            }
        }
        self.record.clear();
    }

    /// A command started under `key` by an earlier background service that still runs, such as a preview holding its port.
    fn stop_orphan(&self, key: &str) {
        if let Some((pgid, command)) = self.record.get(key)
            && crate::orphans::still_running(pgid, &command)
        {
            crate::orphans::stop_group(pgid);
        }
        self.record.remove(key);
    }
}

fn kill_group(child: &Child) {
    let _ = Command::new("kill").args(["-TERM", &format!("-{}", child.id())]).status();
}

impl Processes for ShellProcesses {
    fn picker(&self, upstream: &str) -> PortResult<String> {
        self.pickers.picker(upstream)
    }

    fn picker_with(&self, upstream: &str, jar: Option<std::sync::Arc<dyn tl_core::ports::CookieJar>>) -> PortResult<String> {
        self.pickers.picker_with(upstream, jar)
    }

    fn start_with(&self, key: &str, dir: &Path, command: &str, env: &[(String, String)]) -> PortResult<()> {
        if !self.procs.lock().is_ok_and(|p| p.contains_key(key)) {
            self.stop_orphan(key);
        }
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
        let drained = Arc::new(std::sync::atomic::AtomicBool::new(false));
        if let Some(mut out) = child.stdout.take() {
            let sink = output.clone();
            let done = drained.clone();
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
                done.store(true, std::sync::atomic::Ordering::SeqCst);
            });
        } else {
            drained.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        self.record.add(key, child.id(), command);
        self.procs.lock().map_err(|_| PortError("lock".into()))?.insert(key.into(), Proc { command: command.into(), child, output, drained, ended: None, exit: None });
        Ok(())
    }

    fn view(&self, key: &str) -> Option<ProcessView> {
        let mut procs = self.procs.lock().ok()?;
        let p = procs.get_mut(key)?;
        if p.exit.is_none() {
            if p.ended.is_none()
                && let Ok(Some(status)) = p.child.try_wait()
            {
                p.ended = Some((status.code().unwrap_or(-1), std::time::Instant::now()));
            }
            // Finished means its output is all here: the last lines are still in the pipe for a moment after the process ends.
            if let Some((code, at)) = p.ended
                && (p.drained.load(std::sync::atomic::Ordering::SeqCst) || at.elapsed() > DRAIN)
            {
                p.exit = Some(code);
                self.record.remove(key);
            }
        }
        let output = p.output.lock().map(|o| String::from_utf8_lossy(&o).into_owned()).unwrap_or_default();
        Some(ProcessView { command: p.command.clone(), running: p.exit.is_none(), exit_code: p.exit, output })
    }

    fn running(&self) -> Vec<(String, u32)> {
        let Ok(mut procs) = self.procs.lock() else { return Vec::new() };
        procs
            .iter_mut()
            .filter_map(|(k, p)| (p.exit.is_none() && matches!(p.child.try_wait(), Ok(None))).then(|| (k.clone(), p.child.id())))
            .collect()
    }

    fn service_alive(&self, pid: u32) -> bool {
        crate::orphans::same_program(pid)
    }

    fn terminate(&self, pid: u32) -> PortResult<()> {
        let signal = |name: &str| Command::new("kill").args([name, &pid.to_string()]).stdin(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if !signal("-TERM") {
            return Err(PortError(t!("That process has already ended.", "이미 끝난 프로세스예요.")));
        }
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while signal("-0") {
            if std::time::Instant::now() >= until {
                signal("-KILL");
                break;
            }
            thread::sleep(std::time::Duration::from_millis(50));
        }
        Ok(())
    }

    fn stop(&self, key: &str) {
        self.record.remove(key);
        let removed = self.procs.lock().ok().and_then(|mut procs| procs.remove(key));
        if let Some(mut p) = removed
            && p.exit.is_none()
            && matches!(p.child.try_wait(), Ok(None))
        {
            let id = p.child.id();
            // Reaped here while the group is stopped, so the ended shell isn't waited for as if it still ran.
            let stopping = thread::spawn(move || crate::orphans::stop_group(id));
            let _ = p.child.wait();
            let _ = stopping.join();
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
        let found = app_paths(&OpenApp::ALL);
        OpenApp::ALL.into_iter().filter(|app| *app == OpenApp::Finder || found.iter().any(|(a, _)| a == app)).collect()
    }

    fn open_in(&self, app: OpenApp, dir: &Path) -> PortResult<()> {
        let mut open = Command::new("open");
        if app != OpenApp::Finder {
            let (_, path) = app_paths(&[app]).into_iter().next().ok_or_else(|| PortError(t!("{} isn't installed.", "{}이(가) 설치돼 있지 않아요.", app.app_name())))?;
            open.arg("-a").arg(path);
        }
        match open.arg(dir).status() {
            Ok(s) if s.success() => Ok(()),
            Ok(_) => Err(PortError(t!("{} didn't open.", "{}이(가) 열리지 않았어요.", app.app_name()))),
            Err(e) => Err(PortError(e.to_string())),
        }
    }
}

/// Where each app is: the usual Applications folders first (JetBrains Toolbox installs to ~/Applications),
/// then one Spotlight lookup by bundle id for the rest.
fn app_paths(apps: &[OpenApp]) -> Vec<(OpenApp, PathBuf)> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let dirs: Vec<PathBuf> = [
        Some(PathBuf::from("/Applications")),
        home.as_ref().map(|h| h.join("Applications")),
        Some(PathBuf::from("/System/Applications/Utilities")),
        Some(PathBuf::from("/Applications/Utilities")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for app in apps.iter().copied().filter(|a| *a != OpenApp::Finder) {
        let hit = app.app_names().iter().flat_map(|n| dirs.iter().map(move |d| d.join(format!("{n}.app")))).find(|p| p.is_dir());
        match hit {
            Some(path) => found.push((app, path)),
            None => missing.push(app),
        }
    }
    if missing.is_empty() {
        return found;
    }
    let query = missing.iter().flat_map(|a| a.bundle_ids()).map(|id| format!("kMDItemCFBundleIdentifier == '{id}'")).collect::<Vec<_>>().join(" || ");
    let Ok(out) = Command::new("mdfind").args(["-attr", "kMDItemCFBundleIdentifier"]).arg(query).output() else { return found };
    let listed: Vec<(PathBuf, String)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_once("   kMDItemCFBundleIdentifier = ").map(|(p, id)| (PathBuf::from(p.trim()), id.trim().to_string())))
        .filter(|(p, _)| p.is_dir())
        .collect();
    for app in missing {
        if let Some((path, _)) = listed.iter().find(|(_, id)| app.bundle_ids().contains(&id.as_str())) {
            found.push((app, path.clone()));
        }
    }
    found
}

impl Drop for ShellProcesses {
    fn drop(&mut self) {
        if let Ok(procs) = self.procs.get_mut() {
            for p in procs.values_mut() {
                if p.exit.is_none() && matches!(p.child.try_wait(), Ok(None)) {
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

    fn group_alive(pgid: u32) -> bool {
        !crate::orphans::members(pgid).is_empty()
    }

    /// A test runner opens its web server in a group of its own, which a signal to the runner's group never reaches.
    #[test]
    fn stopping_a_command_stops_the_server_it_opened_in_its_own_group() {
        let dir = std::env::temp_dir();
        for all in [false, true] {
            let pid_file = dir.join(format!("tl-own-group-{}-{all}.pid", std::process::id()));
            let _ = std::fs::remove_file(&pid_file);
            let p = ShellProcesses::default();
            let runner = format!("perl -e 'if (!($p = fork)) {{ setpgrp(0, 0); exec \"sleep\", \"65\" }} open F, \">\", \"{0}.new\"; print F $p; close F; rename \"{0}.new\", \"{0}\"; sleep 65'", pid_file.display());
            p.start("repo#map#shop", &dir, &runner).expect("starts");
            let mut server = None;
            for _ in 0..200 {
                server = std::fs::read_to_string(&pid_file).ok().and_then(|s| s.trim().parse::<u32>().ok()).filter(|g| group_alive(*g));
                if server.is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            let server = server.expect("the server started in its own group");
            if all {
                p.stop_all();
            } else {
                p.stop("repo#map#shop");
            }
            assert!(!group_alive(server), "the server was left running");
            let _ = std::fs::remove_file(pid_file);
        }
    }

    /// A journey command that leaves a helper behind (idb_companion, say) and ends: shutting the service down must not take the helper with it.
    #[test]
    fn helpers_left_by_a_finished_command_outlive_the_service() {
        let file = std::env::temp_dir().join(format!("tl-procs-helper-{}.json", std::process::id()));
        let dir = std::env::temp_dir();
        let marker = std::env::temp_dir().join(format!("tl-helper-{}.sh", std::process::id()));
        std::fs::write(&marker, "sleep 64\n").expect("writes");
        let marker = marker.display().to_string();
        let p = ShellProcesses::recording_to(file.clone());
        p.start("repo#map#budget", &dir, &format!("sh '{marker}' >/dev/null 2>&1 &\necho started")).expect("starts");
        let helper = || Command::new("pgrep").args(["-f", &marker]).output().ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().and_then(|l| l.trim().parse::<u32>().ok()));
        let mut pid = None;
        for _ in 0..100 {
            pid = helper();
            if pid.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let pid = pid.expect("the helper started");
        thread::sleep(Duration::from_millis(300));
        p.stop_all();
        assert!(helper().is_some(), "the helper a finished command left was killed");
        let _ = Command::new("kill").arg(pid.to_string()).status();
        let _ = std::fs::remove_file(file);
        let _ = std::fs::remove_file(marker);
    }

    #[test]
    fn a_new_service_stops_what_the_last_one_left_running_and_stop_all_ends_everything() {
        let file = std::env::temp_dir().join(format!("tl-procs-{}.json", std::process::id()));
        let dir = std::env::temp_dir();
        let before = ShellProcesses::recording_to(file.clone());
        before.start("preview", &dir, "sleep 61 && echo left").expect("starts");
        let orphan = before.running()[0].1;
        std::mem::forget(before);
        assert!(group_alive(orphan), "left running, as when the service is killed");

        let after = ShellProcesses::recording_to(file.clone());
        after.start("preview", &dir, "sleep 62").expect("starts again");
        assert!(!group_alive(orphan), "the old preview was stopped first");
        let other = ShellProcesses::recording_to(file.clone());
        other.start("unrelated", &dir, "sleep 63").expect("starts");
        let fresh = after.running()[0].1;
        let unrelated = other.running()[0].1;
        after.stop_all();
        assert!(!group_alive(fresh));
        assert!(group_alive(unrelated), "only its own commands");
        other.stop_all();
        let _ = std::fs::remove_file(file);
    }
}
