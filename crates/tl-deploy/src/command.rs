use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use tl_core::ports::{Checkout, Deployer, PortError, PortResult, StepCommand, StepEnd};
use tl_core::t;

const LIMIT: Duration = Duration::from_secs(30 * 60);

/// Runs build, deploy and health commands with `sh`, from a detached git worktree of the release's commit.
#[derive(Default)]
pub struct CommandDeployer {
    limit: Option<Duration>,
}

impl CommandDeployer {
    pub fn with_limit(limit: Duration) -> Self {
        Self { limit: Some(limit) }
    }
}

fn folder(repo: &Path, release: u32) -> PathBuf {
    repo.join(".threadline").join("releases").join(release.to_string()).join("src")
}

fn git(cwd: &Path, args: &[&str]) -> PortResult<String> {
    let out = Command::new("git").current_dir(cwd).args(args).output().map_err(|e| PortError(e.to_string()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(PortError(String::from_utf8_lossy(&out.stderr).trim().to_string()))
    }
}

fn kill_group(child: &mut Child) {
    let _ = Command::new("kill").args(["-TERM", &format!("-{}", child.id())]).status();
    let _ = child.wait();
}

/// Splits bytes into text without cutting a character in half; the rest waits for the next chunk.
fn take_text(pending: &mut Vec<u8>) -> String {
    let upto = match std::str::from_utf8(pending) {
        Ok(_) => pending.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(_) => pending.len(),
    };
    let text = String::from_utf8_lossy(&pending[..upto]).into_owned();
    pending.drain(..upto);
    text
}

impl Deployer for CommandDeployer {
    fn checkout(&self, repo: &Path, release: u32, git_ref: &str) -> PortResult<Checkout> {
        let commit = git(repo, &["rev-parse", "--verify", &format!("{git_ref}^{{commit}}")])
            .map_err(|_| PortError(t!("There is no commit or branch called {git_ref}.", "그런 커밋이나 브랜치가 없어요: {git_ref}")))?;
        let dir = folder(repo, release);
        if dir.is_dir() && git(&dir, &["rev-parse", "HEAD"]).is_ok_and(|head| head == commit) {
            return Ok(Checkout { dir, commit, fresh: false });
        }
        self.remove_checkout(repo, release);
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent).map_err(|e| PortError(e.to_string()))?;
        }
        let target = dir.to_string_lossy().into_owned();
        git(repo, &["worktree", "add", "--detach", "--force", &target, &commit]).map_err(|e| PortError(t!("Couldn't check out {git_ref}: {e}", "코드를 꺼내지 못했어요 ({git_ref}): {e}")))?;
        Ok(Checkout { dir, commit, fresh: true })
    }

    fn remove_checkout(&self, repo: &Path, release: u32) {
        let dir = folder(repo, release);
        if dir.exists() {
            let _ = git(repo, &["worktree", "remove", "--force", &dir.to_string_lossy()]);
            let _ = std::fs::remove_dir_all(&dir);
        }
        let _ = git(repo, &["worktree", "prune"]);
    }

    fn run(&self, step: StepCommand<'_>, log: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> PortResult<StepEnd> {
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(format!("{{ {}\n}} 2>&1", step.command))
            .current_dir(step.dir)
            .env("FORCE_COLOR", "0")
            .envs(step.env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| PortError(t!("Could not start the command: {e}", "명령을 시작하지 못했어요: {e}")))?;
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        if let Some(mut out) = child.stdout.take() {
            // A server the command leaves running keeps the pipe open; keep draining it so the server never blocks or gets SIGPIPE.
            thread::spawn(move || {
                let mut buf = [0u8; 8192];
                let mut listening = true;
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if listening && tx.send(buf[..n].to_vec()).is_err() {
                        listening = false;
                    }
                }
            });
        }
        let started = Instant::now();
        let limit = self.limit.unwrap_or(LIMIT);
        let mut pending = Vec::new();
        let pass = |pending: &mut Vec<u8>, chunk: Vec<u8>| {
            pending.extend(chunk);
            let text = take_text(pending);
            if !text.is_empty() {
                log(&text);
            }
        };
        loop {
            if let Ok(chunk) = rx.recv_timeout(Duration::from_millis(150)) {
                pass(&mut pending, chunk);
            }
            if stop() {
                kill_group(&mut child);
                return Ok(StepEnd::Stopped);
            }
            if started.elapsed() > limit {
                kill_group(&mut child);
                return Ok(StepEnd::TimedOut);
            }
            if let Ok(Some(status)) = child.try_wait() {
                let until = Instant::now() + Duration::from_millis(300);
                while let Ok(chunk) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    pass(&mut pending, chunk);
                }
                if !pending.is_empty() {
                    log(&String::from_utf8_lossy(&pending));
                }
                return Ok(StepEnd::Exited(status.code().unwrap_or(-1)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn run(d: &CommandDeployer, command: &str, stop: &dyn Fn() -> bool) -> (StepEnd, String) {
        let out = Mutex::new(String::new());
        let env = vec![("TL_X".to_string(), "seen".to_string())];
        let end = d
            .run(StepCommand { dir: &std::env::temp_dir(), command, env: &env }, &|s| out.lock().expect("lock").push_str(s), stop)
            .expect("runs");
        (end, out.into_inner().expect("lock"))
    }

    #[test]
    fn runs_commands_streams_output_and_stops() {
        let d = CommandDeployer::default();
        let (end, out) = run(&d, "echo \"$TL_X\"; echo 가나 >&2; exit 3", &|| false);
        assert_eq!(end, StepEnd::Exited(3));
        assert_eq!(out, "seen\n가나\n");
        let stop = AtomicBool::new(false);
        let started = Instant::now();
        let (end, _) = run(&d, "sleep 20", &|| stop.swap(true, Ordering::SeqCst));
        assert_eq!(end, StepEnd::Stopped);
        assert!(started.elapsed() < Duration::from_secs(5));
        let (end, _) = run(&CommandDeployer::with_limit(Duration::from_millis(200)), "sleep 20", &|| false);
        assert_eq!(end, StepEnd::TimedOut);
    }

    #[test]
    fn a_server_left_running_does_not_hold_the_step() {
        let started = Instant::now();
        let (end, out) = run(&CommandDeployer::default(), "(sleep 5; echo late) & echo deployed", &|| false);
        assert_eq!(end, StepEnd::Exited(0));
        assert!(out.contains("deployed") && !out.contains("late"));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn keeps_characters_whole_across_chunks() {
        let mut bytes = "가".as_bytes()[..2].to_vec();
        assert_eq!(take_text(&mut bytes), "");
        bytes.push("가".as_bytes()[2]);
        assert_eq!(take_text(&mut bytes), "가");
        assert!(bytes.is_empty());
    }

    #[test]
    fn checks_out_a_commit_into_its_own_folder() {
        let repo = std::env::temp_dir().join(format!("tl-deploy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).expect("dir");
        for args in [&["init", "-q", "-b", "main"][..], &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "one"]] {
            git(&repo, args).expect("git");
        }
        std::fs::write(repo.join("index.html"), "v1").expect("write");
        git(&repo, &["add", "."]).expect("add");
        git(&repo, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "-m", "two"]).expect("commit");
        let d = CommandDeployer::default();
        let c = d.checkout(&repo, 4, "main").expect("checks out");
        assert!(c.dir.ends_with(".threadline/releases/4/src"));
        assert_eq!(std::fs::read_to_string(c.dir.join("index.html")).expect("file"), "v1");
        assert_eq!(c.commit.len(), 40);
        assert!(c.fresh);
        std::fs::write(c.dir.join("built.txt"), "out").expect("write");
        let again = d.checkout(&repo, 4, &c.commit).expect("same folder");
        assert!(!again.fresh && again.dir.join("built.txt").exists());
        assert!(d.checkout(&repo, 5, "nope").is_err());
        d.remove_checkout(&repo, 4);
        assert!(!c.dir.exists());
        let _ = std::fs::remove_dir_all(&repo);
    }
}
