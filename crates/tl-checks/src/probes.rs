use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tl_core::android::{self, AndroidDevice, AndroidFacts};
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

/// The Android SDK and its tools, found in the SDK first and on the PATH after.
pub fn android_facts() -> AndroidFacts {
    let sdk = android::find_sdk();
    let tool = |name: &str| sdk.as_deref().and_then(|s| android::sdk_tool(s, name)).or_else(|| locate(name)).map(|p| p.display().to_string());
    AndroidFacts {
        adb: tool("adb"),
        emulator: tool("emulator"),
        sdkmanager: tool("sdkmanager"),
        avdmanager: tool("avdmanager"),
        avds: android::avds_in(&android::avd_home()),
        images: sdk.as_deref().map(android::images_in).unwrap_or_default(),
        abi: android::abi().into(),
        sdk: sdk.map(|s| s.display().to_string()),
    }
}

/// Devices adb can see; an emulator counts once it has finished booting.
pub fn android_devices(adb: &str) -> Vec<AndroidDevice> {
    let adb = Path::new(adb);
    let Some((_, out)) = run(adb, &["devices"]) else { return Vec::new() };
    android::parse_devices(&out)
        .into_iter()
        .map(|mut d| {
            if d.usable() && d.emulator && !run(adb, &["-s", &d.serial, "shell", "getprop", "sys.boot_completed"]).is_some_and(|(_, o)| o.trim() == "1") {
                d.state = "booting".into();
            }
            d
        })
        .collect()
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
    let (_, out) = run(&lsof()?, &["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-Fpc"])?;
    let pid = out.lines().find_map(|l| l.strip_prefix('p')).and_then(|p| p.parse().ok())?;
    let process = out.lines().find_map(|l| l.strip_prefix('c')).unwrap_or("another program").to_string();
    Some((pid, process))
}

/// `THREADLINE_LSOF` names another one, or none at all.
fn lsof() -> Option<PathBuf> {
    match std::env::var_os("THREADLINE_LSOF") {
        Some(given) => Some(PathBuf::from(given)).filter(|p| p.is_file()),
        None => ["/usr/sbin/lsof", "/usr/bin/lsof"].iter().map(PathBuf::from).find(|p| p.is_file()),
    }
}

fn ps() -> PathBuf {
    locate("ps").unwrap_or_else(|| PathBuf::from("/bin/ps"))
}

/// A process's working folder, from `lsof -d cwd`.
fn cwd_of(pid: u32) -> Option<String> {
    let (_, out) = run(&lsof()?, &["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])?;
    out.lines().find_map(|l| l.strip_prefix('n')).map(str::to_string)
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let bin = locate("git")?;
    let mut all = vec!["-C", dir.to_str()?];
    all.extend_from_slice(args);
    run(&bin, &all).filter(|(ok, _)| *ok).map(|(_, out)| out.trim().to_string()).filter(|s| !s.is_empty())
}

fn canonical(p: &str, base: &Path) -> PathBuf {
    let path = Path::new(p);
    let full = if path.is_absolute() { path.to_path_buf() } else { base.join(path) };
    full.canonicalize().unwrap_or(full)
}

/// `git@github.com:a/b.git`, `https://github.com/a/b` and `/path/to/b/.git` alike.
fn remote_key(url: &str) -> String {
    let u = url.trim().trim_end_matches('/').trim_end_matches(".git").trim_end_matches('/');
    let u = u.split("://").last().unwrap_or(u);
    let u = u.rsplit('@').next().unwrap_or(u).replacen(':', "/", 1);
    u.to_lowercase()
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
                let Some(adb) = android_facts().adb else { return ProbeState::Missing };
                if android_devices(&adb).iter().any(AndroidDevice::usable) { ProbeState::Ready } else { ProbeState::Stopped }
            }
            Probe::AndroidSdk => {
                let f = android_facts();
                if f.sdk.is_some() || f.adb.is_some() { ProbeState::Ready } else { ProbeState::Missing }
            }
            Probe::AndroidTool { name } => {
                let f = android_facts();
                let found = if name == "adb" { f.adb.is_some() } else { f.emulator.is_some() };
                if found { ProbeState::Ready } else { ProbeState::Missing }
            }
            Probe::Avd => {
                if android::avds_in(&android::avd_home()).is_empty() { ProbeState::Missing } else { ProbeState::Ready }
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

    /// The Android part is looked at each time: it is only files, and it changes as soon as a fix installs something.
    fn facts(&self) -> MachineFacts {
        let fresh = |mut facts: MachineFacts| {
            facts.android = android_facts();
            facts.emulator = facts.android.emulator.clone().and_then(|e| Some((facts.android.avds.first()?.clone(), e)));
            facts
        };
        if let Ok(cached) = self.facts.lock()
            && let Some((at, facts)) = cached.as_ref()
            && at.elapsed() < FACTS_FOR
        {
            return fresh(facts.clone());
        }
        let simulator = locate("xcrun").and_then(|x| run(&x, &["simctl", "list", "devices", "available"])).and_then(|(_, list)| pick_simulator(&list));
        let facts = fresh(MachineFacts { brew: locate("brew").is_some(), docker_app: apps_dir().join("Docker.app").exists(), simulator, idb_dir: idb_dir().display().to_string(), ..MachineFacts::default() });
        if let Ok(mut cached) = self.facts.lock() {
            *cached = Some((Instant::now(), facts.clone()));
        }
        facts
    }

    fn android_devices(&self, adb: &str) -> Vec<AndroidDevice> {
        android_devices(adb)
    }

    fn port_holder(&self, port: u16) -> Option<tl_core::ready::PortHolder> {
        let (pid, process) = listening(port)?;
        let command = run(&ps(), &["-o", "command=", "-p", &pid.to_string()]).map(|(_, o)| o.trim().to_string()).unwrap_or_default();
        let dir = cwd_of(pid).map(|cwd| git(Path::new(&cwd), &["rev-parse", "--show-toplevel"]).unwrap_or(cwd));
        Some(tl_core::ready::PortHolder { pid, process, command, dir })
    }

    fn strained(&self) -> bool {
        cfg!(target_os = "macos")
            && run(Path::new("/usr/sbin/sysctl"), &["-n", "kern.memorystatus_vm_pressure_level"])
                .and_then(|(ok, out)| ok.then(|| out.trim().parse().ok()).flatten())
                .is_some_and(|level| tl_core::Pressure::from_level(level) == tl_core::Pressure::Critical)
    }

    fn listening(&self) -> Option<tl_core::listening::Reading> {
        let lsof = lsof()?;
        let procs = run(&ps(), &["-axo", "pid=,ppid=,etime=,command="]).map(|(_, out)| tl_core::listening::parse_procs(&out)).unwrap_or_default();
        let sockets = run(&lsof, &["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"]).map(|(_, out)| tl_core::listening::parse_lsof(&out)).unwrap_or_default();
        Some(tl_core::listening::Reading { procs, sockets })
    }

    fn working_dirs(&self, pids: &[u32]) -> std::collections::HashMap<u32, String> {
        if pids.is_empty() {
            return Default::default();
        }
        let list = pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        lsof().and_then(|lsof| run(&lsof, &["-a", "-d", "cwd", "-p", &list, "-Fpn"])).map(|(_, out)| tl_core::listening::parse_cwds(&out)).unwrap_or_default()
    }

    fn same_project(&self, repo: &Path, dir: &Path) -> bool {
        let common = |d: &Path| git(d, &["rev-parse", "--git-common-dir"]).map(|c| canonical(&c, d));
        if let (Some(a), Some(b)) = (common(repo), common(dir))
            && a == b
        {
            return true;
        }
        let origin = |d: &Path| git(d, &["config", "--get", "remote.origin.url"]);
        let top = |d: &Path| git(d, &["rev-parse", "--show-toplevel"]).map(|t| canonical(&t, d));
        match (origin(repo), origin(dir)) {
            (Some(a), Some(b)) if remote_key(&a) == remote_key(&b) => true,
            (a, b) => a.is_some_and(|u| Some(canonical(&u, repo)) == top(dir)) || b.is_some_and(|u| Some(canonical(&u, dir)) == top(repo)),
        }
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
        // A test on another thread that starts a command carries this socket from its fork until its exec, so the port frees a moment after the drop.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while p.state(&Probe::Port { port }) != ProbeState::Ready && std::time::Instant::now() < until {
            std::thread::yield_now();
        }
        assert_eq!(p.state(&Probe::Port { port }), ProbeState::Ready);
        assert_eq!(p.state(&Probe::Cli { name: "surely-not-a-tool-xyz".into() }), ProbeState::Missing);
        let repo = std::env::temp_dir().join(format!("tl-fixes-{}", std::process::id()));
        p.set_auto_fixes(&repo, &["docker".into()]).expect("saves");
        assert_eq!(p.auto_fixes(&repo), vec!["docker".to_string()]);
        let _ = std::fs::remove_dir_all(repo);
    }

    #[test]
    fn remotes_compare_by_host_and_path() {
        assert_eq!(remote_key("git@github.com:Me/App.git"), remote_key("https://github.com/me/app"));
        assert_ne!(remote_key("git@github.com:me/app.git"), remote_key("git@github.com:me/other.git"));
    }

    #[test]
    fn a_worktree_and_a_local_clone_are_the_same_project() {
        let root = std::env::temp_dir().join(format!("tl-same-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (main, tree, clone, other) = (root.join("main"), root.join("tree"), root.join("clone"), root.join("other"));
        let sh = |dir: &Path, args: &[&str]| std::process::Command::new("git").args(args).current_dir(dir).output().expect("git");
        std::fs::create_dir_all(&main).expect("dir");
        std::fs::create_dir_all(&other).expect("dir");
        sh(&main, &["init", "-q"]);
        sh(&main, &["-c", "user.email=a@b", "-c", "user.name=a", "commit", "-q", "--allow-empty", "-m", "a"]);
        sh(&main, &["worktree", "add", "-q", "--detach", tree.to_str().expect("path")]);
        sh(&root, &["clone", "-q", main.to_str().expect("path"), clone.to_str().expect("path")]);
        sh(&other, &["init", "-q"]);
        let p = LocalProbes::default();
        assert!(p.same_project(&main, &tree), "a worktree");
        assert!(p.same_project(&clone, &main), "a local clone");
        assert!(!p.same_project(&main, &other), "another project");
        let _ = std::fs::remove_dir_all(root);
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
