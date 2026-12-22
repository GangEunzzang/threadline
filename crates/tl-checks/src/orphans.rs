//! Commands a previous background service left running (a preview still holding its port, say), found from a file of what was started.
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Process group and command of each running command, by key, kept on disk.
#[derive(Default)]
pub struct Record {
    file: Option<PathBuf>,
    lock: Mutex<()>,
}

impl Record {
    pub fn at(file: PathBuf) -> Self {
        Self { file: Some(file), lock: Mutex::new(()) }
    }

    fn read(&self) -> Map<String, Value> {
        self.file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn write(&self, all: &Map<String, Value>) {
        if let Some(f) = &self.file {
            let _ = std::fs::write(f, Value::Object(all.clone()).to_string());
        }
    }

    pub fn get(&self, key: &str) -> Option<(u32, String)> {
        let _g = self.lock.lock();
        let entry = self.read().get(key).cloned()?;
        Some((entry.get("pgid")?.as_u64()? as u32, entry.get("command")?.as_str()?.to_string()))
    }

    pub fn add(&self, key: &str, pgid: u32, command: &str) {
        let _g = self.lock.lock();
        let mut all = self.read();
        all.insert(key.to_string(), json!({ "pgid": pgid, "command": command }));
        self.write(&all);
    }

    pub fn remove(&self, key: &str) {
        let _g = self.lock.lock();
        let mut all = self.read();
        if all.remove(key).is_some() {
            self.write(&all);
        }
    }

    pub fn clear(&self) {
        let _g = self.lock.lock();
        self.write(&Map::new());
    }
}

fn output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// The group's processes that still run. Linux lists one that has exited and waits to be reaped; that one holds nothing.
pub(crate) fn members(pgid: u32) -> Vec<u32> {
    output("pgrep", &["-g", &pgid.to_string()])
        .lines()
        .filter_map(|l| l.trim().parse::<u32>().ok())
        .filter(|pid| {
            let state = output("ps", &["-o", "state=", "-p", &pid.to_string()]);
            !state.trim().is_empty() && !state.trim().starts_with('Z')
        })
        .collect()
}

/// What a group member's command line must contain: the command itself for the `sh` that ran it, or what follows the program name
/// (`-m http.server 4719`, `run dev`) for what it started, whose program path differs.
pub fn matches(command: &str, line: &str) -> bool {
    let first = command.lines().next().unwrap_or_default().trim();
    if first.is_empty() {
        return false;
    }
    if line.contains(first) {
        return true;
    }
    let rest = first.split_once(char::is_whitespace).map(|(_, r)| r.trim()).unwrap_or_default();
    !rest.is_empty() && line.contains(rest)
}

/// True when the group still runs and one of its processes is the recorded command, so a reused process id is never killed.
pub fn still_running(pgid: u32, command: &str) -> bool {
    members(pgid).into_iter().any(|pid| matches(command, &output("ps", &["-o", "command=", "-p", &pid.to_string()])))
}

/// True when process `pid` runs the same program as this one.
pub fn same_program(pid: u32) -> bool {
    let Some(name) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) else { return false };
    // Linux cuts `comm` to 15 characters, shorter than `threadline-daemon`; /proc has the whole path there.
    if let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe")) {
        return exe.file_name().is_some_and(|n| n.to_string_lossy().trim_end_matches(" (deleted)") == name);
    }
    let line = output("ps", &["-o", "comm=", "-p", &pid.to_string()]);
    std::path::Path::new(line.trim()).file_name().is_some_and(|n| n.to_string_lossy() == name)
}

/// Stops a whole process group: TERM, then KILL if it hasn't gone within two seconds.
pub fn stop_group(pgid: u32) {
    let _ = Command::new("kill").args(["-TERM", &format!("-{pgid}")]).stderr(Stdio::null()).status();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if members(pgid).is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = Command::new("kill").args(["-KILL", &format!("-{pgid}")]).stderr(Stdio::null()).status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_matches_its_shell_or_what_it_started() {
        assert!(matches("python3 -m http.server 4719", "sh -c { python3 -m http.server 4719\\012} 2>&1"));
        assert!(matches("python3 -m http.server 4719", "/opt/homebrew/Cellar/python/Python -m http.server 4719"));
        assert!(matches("npm run dev", "npm run dev"));
        assert!(!matches("npm run dev", "node /x/node_modules/.bin/vite"));
        assert!(!matches("python3 -m http.server 4719", "/usr/sbin/cfprefsd agent"));
        assert!(!matches("", "anything"));
    }

    #[test]
    fn only_a_process_of_the_same_program_counts_as_a_service() {
        assert!(same_program(std::process::id()));
        let mut other = Command::new("sleep").arg("5").spawn().expect("spawns");
        assert!(!same_program(other.id()));
        let _ = other.kill();
        let _ = other.wait();
    }

    #[test]
    fn the_record_keeps_what_runs_by_key() {
        let file = std::env::temp_dir().join(format!("tl-orphans-{}.json", std::process::id()));
        let r = Record::at(file.clone());
        r.add("a", 42, "npm run dev");
        assert_eq!(Record::at(file.clone()).get("a"), Some((42, "npm run dev".into())));
        r.remove("a");
        assert_eq!(r.get("a"), None);
        let _ = std::fs::remove_file(file);
    }
}
