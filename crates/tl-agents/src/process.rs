use tl_core::t;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use tl_core::ports::{AgentEvent, AgentSink, PortError, PortResult, RunHandle};

pub fn version(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let text = if text.trim().is_empty() { String::from_utf8_lossy(&out.stderr) } else { text };
    parse_version(&text)
}

/// The version in a CLI's `--version` output, e.g. `2.4.1` from `crush version v2.4.1`.
pub fn parse_version(text: &str) -> Option<String> {
    let first = text.lines().find(|l| !l.trim().is_empty())?.trim();
    let token = first.split_whitespace().map(|t| t.trim_start_matches('v')).find(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()));
    Some(token.unwrap_or(first).trim_start_matches('v').trim_end_matches([',', ')']).to_string())
}

pub struct ChildHandle {
    child: Arc<Mutex<Option<Child>>>,
    pid: u32,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
}

impl RunHandle for ChildHandle {
    fn cancel(&self) {
        self.cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut guard) = self.child.lock()
            && let Some(child) = guard.as_mut()
        {
            let _ = child.kill();
        }
    }

    fn pid(&self) -> Option<u32> {
        Some(self.pid)
    }
}

/// Where and how the agent's process starts: this Mac, or a machine elsewhere through `remote`.
pub struct Launch<'a> {
    pub cwd: &'a Path,
    pub home: Option<(&'a str, &'a Path)>,
    pub env: &'a [(String, String)],
    pub remote: Option<&'a tl_core::cloud::RemoteExec>,
}

impl<'a> Launch<'a> {
    pub fn of(req: &'a tl_core::ports::RunRequest, home_env: &'a str) -> Self {
        Launch { cwd: &req.cwd, home: req.home.as_deref().map(|h| (home_env, h)), env: &req.env, remote: req.remote.as_ref() }
    }
}

pub fn spawn_lines(
    bin: &str,
    args: &[String],
    launch: Launch<'_>,
    stdin: &str,
    sink: AgentSink,
    on_line: impl FnMut(&str, &AgentSink) -> bool + Send + 'static,
) -> PortResult<Box<dyn RunHandle>> {
    let (handle, input) = spawn(bin, args, launch, sink, on_line)?;
    if let Some(mut input) = input {
        input.write_all(stdin.as_bytes()).map_err(|e| PortError::new(e.to_string()))?;
    }
    Ok(Box::new(handle))
}

fn bin_name(bin: &str) -> &str {
    match Path::new(bin).file_name().and_then(|n| n.to_str()).unwrap_or(bin) {
        "claude" => "Claude Code",
        "codex" => "Codex",
        other => other,
    }
}

/// Why a run ended without its agent saying so, for a thread that would otherwise show nothing.
pub(crate) fn ended_early(name: &str, status: Option<std::process::ExitStatus>) -> String {
    #[cfg(unix)]
    let signal = status.and_then(|s| std::os::unix::process::ExitStatusExt::signal(&s));
    #[cfg(not(unix))]
    let signal: Option<i32> = None;
    match (status.and_then(|s| s.code()), signal) {
        (_, Some(sig)) => t!("{name} was stopped (signal {sig}) before it finished.", "{name}이(가) 끝나기 전에 멈췄어요 (신호 {sig})."),
        (Some(0), _) => t!("{name} ended without a reply.", "{name}이(가) 답 없이 끝났어요."),
        (Some(code), _) => t!("{name} quit with exit code {code} before it finished, and said nothing about why.", "{name}이(가) 끝나기 전에 종료 코드 {code}(으)로 나갔고, 이유는 남기지 않았어요."),
        (None, None) => t!("{name} ended before it finished, and said nothing about why.", "{name}이(가) 끝나기 전에 멈췄고, 이유는 남기지 않았어요."),
    }
}

/// Starts the process and hands back its stdin open, for agents that take more input while they run.
pub fn spawn(
    bin: &str,
    args: &[String],
    launch: Launch<'_>,
    sink: AgentSink,
    mut on_line: impl FnMut(&str, &AgentSink) -> bool + Send + 'static,
) -> PortResult<(ChildHandle, Option<ChildStdin>)> {
    let argv = match launch.remote {
        Some(remote) => remote.argv(bin, args),
        None => std::iter::once(bin.to_string()).chain(args.iter().cloned()).collect(),
    };
    let mut command = Command::new(&argv[0]);
    if launch.remote.is_none()
        && let Some((key, dir)) = launch.home
    {
        command.env(key, dir);
    }
    command.envs(launch.env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let mut child = command
        .args(&argv[1..])
        .current_dir(launch.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| PortError::new(t!("could not start {bin}: {e}", "{bin}을(를) 시작하지 못했어요: {e}")))?;
    let pid = child.id();
    let input = child.stdin.take();
    let stdout = child.stdout.take().ok_or_else(|| PortError::new("no stdout"))?;
    let stderr = child.stderr.take();
    let shared = Arc::new(Mutex::new(Some(child)));
    let waiter = shared.clone();
    let started = Instant::now();
    let bin = bin.to_string();
    let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped = cancelled.clone();
    thread::spawn(move || {
        let mut finished = false;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if on_line(&line, &sink) {
                finished = true;
            }
        }
        let mut err_text = String::new();
        if let Some(stderr) = stderr {
            for line in BufReader::new(stderr).lines().map_while(Result::ok).take(20) {
                err_text.push_str(&line);
                err_text.push('\n');
            }
        }
        let status = waiter.lock().ok().and_then(|mut g| g.as_mut().and_then(|c| c.wait().ok()));
        let ok = status.is_some_and(|s| s.success());
        if !finished {
            let summary = if !err_text.trim().is_empty() {
                Some(err_text.trim().to_string())
            } else if stopped.load(std::sync::atomic::Ordering::Relaxed) {
                None
            } else {
                Some(ended_early(bin_name(&bin), status))
            };
            sink(AgentEvent::Finished {
                ok,
                summary,
                duration_ms: started.elapsed().as_millis() as u64,
                cost_usd: None,
            });
        }
    });
    Ok((ChildHandle { child: shared, pid, cancelled }, input))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// Runs `script` as an agent that never reports a result, and returns how its run ended.
    fn end_of(script: &str, cancel: bool) -> (bool, Option<String>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let sink: AgentSink = Arc::new(move |e| {
            if let AgentEvent::Finished { ok, summary, .. } = e
                && let Ok(tx) = tx.lock()
            {
                let _ = tx.send((ok, summary));
            }
        });
        let args = vec!["-c".to_string(), script.to_string()];
        let (handle, _stdin) = spawn("sh", &args, Launch { cwd: Path::new("."), home: None, env: &[], remote: None }, sink, |_, _| false).expect("starts");
        if cancel {
            std::thread::sleep(Duration::from_millis(200));
            handle.cancel();
        }
        rx.recv_timeout(Duration::from_secs(10)).expect("the run ends")
    }

    #[test]
    fn a_run_that_dies_silently_still_says_why() {
        let (ok, why) = end_of("echo '{\"type\":\"system\"}'; kill -TERM $$", false);
        assert!(!ok);
        assert!(why.as_deref().is_some_and(|w| w.contains("signal 15")), "{why:?}");
        let (_, why) = end_of("exit 3", false);
        assert!(why.as_deref().is_some_and(|w| w.contains("exit code 3")), "{why:?}");
        let (_, why) = end_of("echo oops >&2; exit 1", false);
        assert_eq!(why.as_deref(), Some("oops"), "its own words come first");
    }

    #[test]
    fn a_run_the_person_stopped_needs_no_reason() {
        let (ok, why) = end_of("sleep 5", true);
        assert!(!ok);
        assert_eq!(why, None);
    }

    #[test]
    fn versions_are_found_in_what_clis_print() {
        assert_eq!(super::parse_version("2.0.14 (Claude Code)").as_deref(), Some("2.0.14"));
        assert_eq!(super::parse_version("codex-cli 0.98.0").as_deref(), Some("0.98.0"));
        assert_eq!(super::parse_version("crush version v0.105.0").as_deref(), Some("0.105.0"));
        assert_eq!(super::parse_version("\naider 0.86.2\n").as_deref(), Some("0.86.2"));
        assert_eq!(super::parse_version("2026.12.04-3564be9").as_deref(), Some("2026.12.04-3564be9"));
    }
}
