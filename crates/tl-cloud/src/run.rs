use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tl_core::ports::{Exec, PortError, PortResult};

/// How long a readiness check may take before its CLI counts as not answering.
pub const PROBE: Duration = Duration::from_secs(6);
/// For checks that go over the network.
pub const PROBE_NETWORK: Duration = Duration::from_secs(15);

/// Where CLIs are installed that an app opened from Finder may not have on its PATH. `THREADLINE_TOOL_DIRS` replaces them.
const EXTRA_DIRS: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/Applications/Docker.app/Contents/Resources/bin"];

fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let extras: Vec<PathBuf> = match std::env::var("THREADLINE_TOOL_DIRS") {
        Ok(set) => std::env::split_paths(&set).filter(|d| !d.as_os_str().is_empty()).collect(),
        Err(_) => EXTRA_DIRS.iter().map(PathBuf::from).collect(),
    };
    for extra in extras {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    dirs
}

fn search_path() -> OsString {
    std::env::join_paths(search_dirs()).unwrap_or_default()
}

/// The program `bin` on the PATH, or in the usual install folders.
pub fn locate(bin: &str) -> Option<PathBuf> {
    if bin.contains('/') {
        return Some(PathBuf::from(bin)).filter(|p| executable(p));
    }
    search_dirs().into_iter().map(|d| d.join(bin)).find(|p| executable(p))
}

fn executable(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

struct Running {
    child: Child,
    stdout: std::thread::JoinHandle<Vec<u8>>,
    stderr: std::thread::JoinHandle<String>,
}

fn spawn(argv: &[String], dir: Option<&Path>, input: &[u8]) -> PortResult<Running> {
    let (bin, args) = argv.split_first().ok_or_else(|| PortError::new("empty command"))?;
    let mut cmd = Command::new(bin);
    cmd.args(args).env("PATH", search_path()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().map_err(|e| PortError::new(format!("{bin}: {e}")))?;
    let mut stdin = child.stdin.take();
    let data = input.to_vec();
    std::thread::spawn(move || {
        if let Some(s) = stdin.as_mut() {
            let _ = s.write_all(&data);
        }
        drop(stdin);
    });
    let mut err = child.stderr.take();
    let stderr = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut text);
        }
        text
    });
    let mut out = child.stdout.take();
    let stdout = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(o) = out.as_mut() {
            let _ = o.read_to_end(&mut bytes);
        }
        bytes
    });
    Ok(Running { child, stdout, stderr })
}

/// Runs a program to its end, feeding it `input`; a missing program is an error, a failing one is `ok: false`.
pub fn run(argv: &[String], dir: Option<&Path>, input: &[u8]) -> PortResult<Exec> {
    let Running { mut child, stdout, stderr } = spawn(argv, dir, input)?;
    let status = child.wait().map_err(|e| PortError::new(e.to_string()))?;
    Ok(Exec { ok: status.success(), stdout: stdout.join().unwrap_or_default(), stderr: stderr.join().unwrap_or_default() })
}

/// What a readiness check found.
#[derive(Debug)]
pub enum Probe {
    Missing,
    /// Still going after the time allowed, so it was stopped.
    Slow,
    Done(Exec),
}

impl Probe {
    pub fn ok(&self) -> bool {
        matches!(self, Probe::Done(out) if out.ok)
    }
}

/// Runs a short check and stops it after `limit`, so a CLI that hangs can't hold up the providers list.
pub fn probe(argv: &[String], dir: Option<&Path>, limit: Duration) -> Probe {
    let Ok(Running { mut child, stdout, stderr }) = spawn(argv, dir, &[]) else { return Probe::Missing };
    let until = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Probe::Done(Exec { ok: status.success(), stdout: stdout.join().unwrap_or_default(), stderr: stderr.join().unwrap_or_default() });
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            // The output readers are left behind: a helper the CLI started may still hold its pipes.
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Probe::Slow;
            }
        }
    }
}

/// The last line a program said, to show beside a provider instead of all of it.
pub fn last_line(text: &str) -> String {
    text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or_default().to_string()
}

pub fn words(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

/// Runs and fails with what the program said when it fails.
pub fn must(argv: &[String], dir: Option<&Path>) -> PortResult<String> {
    let out = run(argv, dir, &[])?;
    if !out.ok {
        let said = out.stderr.trim();
        let said = if said.is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { said.to_string() };
        return Err(PortError::new(format!("{}: {said}", argv.iter().take(3).cloned().collect::<Vec<_>>().join(" "))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn installed(bin: &str) -> bool {
    locate(bin).is_some()
}

/// A script that makes sure git is there, on Alpine, Debian or Ubuntu images.
pub const ENSURE_GIT: &str = "command -v git >/dev/null 2>&1 || { (apk add --no-cache git || (apt-get update -qq && apt-get install -y -qq git) || (sudo apt-get update -qq && sudo apt-get install -y -qq git)) >/dev/null 2>&1; }; git --version";

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(line: &str) -> Vec<String> {
        words(&["sh", "-c", line])
    }

    #[test]
    fn a_check_that_hangs_is_stopped_in_time() {
        let start = Instant::now();
        assert!(matches!(probe(&sh("sleep 30"), None, Duration::from_millis(300)), Probe::Slow));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_check_tells_missing_from_failing() {
        assert!(matches!(probe(&words(&["threadline-no-such-cli"]), None, PROBE), Probe::Missing));
        let failed = probe(&sh("echo 0 0; echo cannot connect >&2; exit 1"), None, PROBE);
        assert!(matches!(&failed, Probe::Done(out) if !out.ok && out.stderr.contains("cannot connect")));
        assert!(probe(&sh("true"), None, PROBE).ok());
    }

    #[test]
    fn programs_are_found_on_the_path_or_not_at_all() {
        assert!(locate("sh").is_some());
        assert!(locate("/bin/sh").is_some());
        assert!(locate("threadline-no-such-cli").is_none());
        assert!(!installed("threadline-no-such-cli"));
    }

    #[test]
    fn only_the_last_thing_said_is_shown() {
        assert_eq!(last_line("Warning: banner\nPermission denied (publickey).\n\n"), "Permission denied (publickey).");
        assert_eq!(last_line(""), "");
    }
}
