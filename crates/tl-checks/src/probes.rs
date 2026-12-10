use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tl_core::blocker::{MachineFacts, Probe, ProbeState};
use tl_core::ports::{MachineProbes, PortError, PortResult};

/// Looks at this Mac with the CLIs themselves: `docker info`, `xcrun simctl`, `adb`, `lsof`, the idb companion's socket.
#[derive(Default)]
pub struct LocalProbes {
    facts: Mutex<Option<(Instant, MachineFacts)>>,
}

const FACTS_FOR: Duration = Duration::from_secs(20);
const LIMIT: Duration = Duration::from_secs(6);

/// Where CLIs are often installed that the PATH of an app opened from Finder leaves out. `THREADLINE_TOOL_DIRS` replaces them.
fn extra_dirs() -> Vec<PathBuf> {
    if let Ok(dirs) = std::env::var("THREADLINE_TOOL_DIRS") {
        return std::env::split_paths(&dirs).filter(|d| !d.as_os_str().is_empty()).collect();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut dirs: Vec<PathBuf> = ["/opt/homebrew/bin", "/usr/local/bin", "/Applications/Docker.app/Contents/Resources/bin"].iter().map(PathBuf::from).collect();
    dirs.extend([".maestro/bin", "Library/Android/sdk/platform-tools", "Library/Android/sdk/emulator", ".local/bin"].iter().map(|d| home.join(d)));
    dirs
}

pub fn locate(bin: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(extra_dirs());
    dirs.into_iter().map(|d| d.join(bin)).find(|p| p.is_file())
}

fn apps_dir() -> PathBuf {
    std::env::var_os("THREADLINE_APPS_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/Applications"))
}

fn idb_dir() -> PathBuf {
    std::env::var_os("THREADLINE_IDB_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp/idb"))
}

/// Runs a probe command for at most `LIMIT`; `None` when it couldn't start or took too long.
fn run(bin: &Path, args: &[&str]) -> Option<(bool, String)> {
    let mut child = Command::new(bin).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut out, &mut s);
        s
    });
    let until = Instant::now() + LIMIT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some((status.success(), reader.join().unwrap_or_default())),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// A simulator line from `simctl list devices`: `    iPhone 16e (UDID) (Booted)`.
fn device_line(line: &str) -> Option<(String, String, bool)> {
    let line = line.trim();
    let (name, rest) = line.split_once(" (")?;
    let (udid, rest) = rest.split_once(") (")?;
    (udid.len() == 36).then(|| (udid.to_string(), name.to_string(), rest.starts_with("Booted")))
}

/// The simulator to start when the output named none: a booted one, else the first iPhone.
pub fn pick_simulator(list: &str) -> Option<(String, String)> {
    let devices: Vec<(String, String, bool)> = list.lines().filter_map(device_line).collect();
    devices.iter().find(|d| d.2).or_else(|| devices.iter().find(|d| d.1.starts_with("iPhone"))).map(|d| (d.0.clone(), d.1.clone()))
}

fn listening(port: u16) -> Option<(u32, String)> {
    let lsof = ["/usr/sbin/lsof", "/usr/bin/lsof"].iter().map(PathBuf::from).find(|p| p.is_file())?;
    let (_, out) = run(&lsof, &["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-Fpc"])?;
    let pid = out.lines().find_map(|l| l.strip_prefix('p')).and_then(|p| p.parse().ok())?;
    let process = out.lines().find_map(|l| l.strip_prefix('c')).unwrap_or("another program").to_string();
    Some((pid, process))
}

fn socket_answers(path: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(path).is_ok()
}

impl MachineProbes for LocalProbes {
    fn state(&self, probe: &Probe) -> ProbeState {
        match probe {
            Probe::Docker => match locate("docker") {
                None => ProbeState::Missing,
                Some(bin) => match run(&bin, &["info", "--format", "{{.ServerVersion}}"]) {
                    Some((true, _)) => ProbeState::Ready,
                    _ => ProbeState::Stopped,
                },
            },
            Probe::Simulator { device } => {
                let Some(xcrun) = locate("xcrun") else { return ProbeState::Missing };
                let Some((_, list)) = run(&xcrun, &["simctl", "list", "devices"]) else { return ProbeState::Unknown };
                let booted = list.lines().filter_map(device_line).any(|(udid, name, on)| on && device.as_ref().is_none_or(|d| *d == udid || *d == name));
                if booted { ProbeState::Ready } else { ProbeState::Stopped }
            }
            Probe::Emulator => {
                let Some(adb) = locate("adb") else { return ProbeState::Missing };
                match run(&adb, &["devices"]) {
                    Some((_, out)) if out.lines().skip(1).any(|l| l.trim_end().ends_with("\tdevice")) => ProbeState::Ready,
                    Some(_) => ProbeState::Stopped,
                    None => ProbeState::Unknown,
                }
            }
            Probe::Cli { name } => {
                if locate(name).is_some() {
                    ProbeState::Ready
                } else {
                    ProbeState::Missing
                }
            }
            Probe::Port { port } => match listening(*port) {
                Some((pid, process)) => ProbeState::Taken { pid, process },
                None => ProbeState::Ready,
            },
            Probe::IdbCompanion { udid } => {
                let up = match udid {
                    Some(u) => socket_answers(&idb_dir().join(format!("{u}_companion.sock"))),
                    None => std::fs::read_dir(idb_dir()).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().ends_with("_companion.sock") && socket_answers(&e.path())),
                };
                if up { ProbeState::Ready } else { ProbeState::Stopped }
            }
        }
    }

    fn facts(&self) -> MachineFacts {
        if let Ok(cached) = self.facts.lock()
            && let Some((at, facts)) = cached.as_ref()
            && at.elapsed() < FACTS_FOR
        {
            return facts.clone();
        }
        let simulator = locate("xcrun").and_then(|x| run(&x, &["simctl", "list", "devices", "available"])).and_then(|(_, list)| pick_simulator(&list));
        let emulator = locate("emulator").and_then(|e| {
            let (_, out) = run(&e, &["-list-avds"])?;
            out.lines().map(str::trim).find(|l| !l.is_empty()).map(|avd| (avd.to_string(), e.display().to_string()))
        });
        let facts = MachineFacts { brew: locate("brew").is_some(), docker_app: apps_dir().join("Docker.app").exists(), simulator, emulator, idb_dir: idb_dir().display().to_string() };
        if let Ok(mut cached) = self.facts.lock() {
            *cached = Some((Instant::now(), facts.clone()));
        }
        facts
    }

    fn auto_fixes(&self, repo: &Path) -> Vec<String> {
        std::fs::read_to_string(prefs_file(repo))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v["auto"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
            .unwrap_or_default()
    }

    fn set_auto_fixes(&self, repo: &Path, ids: &[String]) -> PortResult<()> {
        let file = prefs_file(repo);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| PortError(e.to_string()))?;
        }
        std::fs::write(file, serde_json::json!({ "auto": ids }).to_string()).map_err(|e| PortError(e.to_string()))
    }
}

/// Fixes a repository runs without asking, in its git-ignored `.threadline/fixes.json`.
fn prefs_file(repo: &Path) -> PathBuf {
    repo.join(".threadline").join("fixes.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_a_booted_simulator_then_an_iphone() {
        let list = "== Devices ==\n-- iOS 18.2 --\n    iPad Air (11111111-2222-3333-4444-555555555555) (Shutdown)\n    iPhone 16e (AAAAAAAA-2222-3333-4444-555555555555) (Shutdown)\n";
        assert_eq!(pick_simulator(list), Some(("AAAAAAAA-2222-3333-4444-555555555555".into(), "iPhone 16e".into())));
        let booted = format!("{list}    iPad mini (BBBBBBBB-2222-3333-4444-555555555555) (Booted)\n");
        assert_eq!(pick_simulator(&booted).map(|d| d.1), Some("iPad mini".into()));
        assert_eq!(pick_simulator("nothing"), None);
    }

    #[test]
    fn a_port_someone_listens_on_is_taken_and_the_auto_list_is_kept() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let port = server.local_addr().expect("addr").port();
        let p = LocalProbes::default();
        assert!(matches!(p.state(&Probe::Port { port }), ProbeState::Taken { pid, .. } if pid == std::process::id()));
        drop(server);
        assert_eq!(p.state(&Probe::Port { port }), ProbeState::Ready);
        assert_eq!(p.state(&Probe::Cli { name: "surely-not-a-tool-xyz".into() }), ProbeState::Missing);
        let repo = std::env::temp_dir().join(format!("tl-fixes-{}", std::process::id()));
        p.set_auto_fixes(&repo, &["docker".into()]).expect("saves");
        assert_eq!(p.auto_fixes(&repo), vec!["docker".to_string()]);
        let _ = std::fs::remove_dir_all(repo);
    }

    #[test]
    fn the_idb_companion_counts_as_running_only_when_its_socket_answers() {
        let dir = std::env::temp_dir().join(format!("tl-idb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let sock = dir.join("U_companion.sock");
        let _ = std::fs::remove_file(&sock);
        assert!(!socket_answers(&sock));
        let listener = std::os::unix::net::UnixListener::bind(&sock).expect("binds");
        assert!(socket_answers(&sock));
        drop(listener);
        // A command another test spawns at that moment can hold the listener open for a while (macOS sets close-on-exec after creating it).
        let gone = (0..40).any(|_| {
            let up = socket_answers(&sock);
            if up {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            !up
        });
        assert!(gone, "a socket file left behind is not a running companion");
        let _ = std::fs::remove_dir_all(dir);
    }
}
