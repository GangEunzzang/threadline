use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tl_core::ports::{CheckOutcome, Checks};

const LIMIT: Duration = Duration::from_secs(15 * 60);
const KEEP: usize = 20_000;

pub struct ShellChecks;

impl Checks for ShellChecks {
    fn suggest(&self, dir: &Path) -> Option<String> {
        suggest(dir)
    }

    fn run(&self, dir: &Path, command: &str) -> CheckOutcome {
        self.run_with(dir, command, &[])
    }

    fn run_with(&self, dir: &Path, command: &str, env: &[(String, String)]) -> CheckOutcome {
        let started = Instant::now();
        let spawned = Command::new("sh")
            .arg("-c")
            .arg(format!("{{ {command}\n}} 2>&1"))
            .current_dir(dir)
            .env("CI", "1")
            .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => return CheckOutcome { ok: false, output: format!("Could not start the command: {e}"), duration_ms: 0 },
        };
        let mut stdout = child.stdout.take();
        let reader = thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(out) = stdout.as_mut() {
                let _ = out.read_to_end(&mut buf);
            }
            buf
        });
        let mut timed_out = false;
        let mut code = None;
        let ok = loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    code = status.code();
                    break status.success();
                }
                Ok(None) if started.elapsed() > LIMIT => {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break false;
                }
                Ok(None) => thread::sleep(Duration::from_millis(200)),
                Err(_) => break false,
            }
        };
        let mut output = tail(&String::from_utf8_lossy(&reader.join().unwrap_or_default()));
        if !ok && output.is_empty() && let Some(code) = code {
            output = format!("The command printed nothing and exited with code {code}.");
        }
        if timed_out {
            output.push_str("\n\nStopped after 15 minutes. If this starts a server or a watcher, use a command that exits.");
        }
        CheckOutcome { ok, output, duration_ms: started.elapsed().as_millis() as u64 }
    }
}

fn tail(text: &str) -> String {
    let count = text.chars().count();
    if count <= KEEP {
        return text.trim_end().to_string();
    }
    let kept: String = text.chars().skip(count - KEEP).collect();
    format!("…\n{}", kept.trim_end())
}

pub fn suggest(dir: &Path) -> Option<String> {
    let has = |name: &str| dir.join(name).exists();
    if let Ok(text) = std::fs::read_to_string(dir.join("package.json")) {
        let script = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.pointer("/scripts/test").and_then(|s| s.as_str()).map(str::to_string));
        if script.is_some_and(|s| !s.contains("no test specified")) {
            let runner = if has("pnpm-lock.yaml") {
                "pnpm"
            } else if has("yarn.lock") {
                "yarn"
            } else if has("bun.lockb") || has("bun.lock") {
                "bun run"
            } else {
                "npm"
            };
            return Some(format!("{runner} test"));
        }
    }
    if has("Cargo.toml") {
        return Some("cargo test".into());
    }
    if has("go.mod") {
        return Some("go test ./...".into());
    }
    if has("pyproject.toml") || has("pytest.ini") || has("setup.py") {
        return Some("pytest".into());
    }
    let makefile = std::fs::read_to_string(dir.join("Makefile")).unwrap_or_default();
    makefile.lines().any(|l| l.starts_with("test:")).then(|| "make test".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn dir(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tl-checks-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        for (f, body) in files {
            fs::write(d.join(f), body).expect("write");
        }
        d
    }

    #[test]
    fn suggests_the_project_test_command() {
        let pnpm = dir("pnpm", &[("package.json", r#"{"scripts":{"test":"vitest"}}"#), ("pnpm-lock.yaml", "")]);
        assert_eq!(suggest(&pnpm).as_deref(), Some("pnpm test"));
        let npm_default = dir("npmdef", &[("package.json", r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#)]);
        assert_eq!(suggest(&npm_default), None);
        assert_eq!(suggest(&dir("cargo", &[("Cargo.toml", "")])).as_deref(), Some("cargo test"));
        assert_eq!(suggest(&dir("make", &[("Makefile", "build:\n\ttrue\ntest:\n\ttrue\n")])).as_deref(), Some("make test"));
        assert_eq!(suggest(&dir("none", &[("index.html", "")])), None);
    }

    #[test]
    fn runs_commands_and_keeps_combined_output() {
        let d = dir("run", &[]);
        let pass = ShellChecks.run(&d, "echo out; echo err >&2");
        assert!(pass.ok);
        assert_eq!(pass.output, "out\nerr");
        let fail = ShellChecks.run(&d, "exit 3");
        assert!(!fail.ok);
        assert!(fail.output.contains("code 3"));
    }
}
mod orphans;
mod probes;
pub use probes::LocalProbes;
mod processes;
pub use processes::ShellProcesses;
mod remote_open;
pub use remote_open::{open_remote, REMOTE_APPS};
mod picker;
mod terminals;
pub use terminals::{PtyTerminals, TermSink};
