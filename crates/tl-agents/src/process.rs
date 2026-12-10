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
}

impl RunHandle for ChildHandle {
    fn cancel(&self) {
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

pub fn spawn_lines(
    bin: &str,
    args: &[String],
    cwd: &Path,
    env: &[(String, String)],
    stdin: &str,
    sink: AgentSink,
    on_line: impl FnMut(&str, &AgentSink) -> bool + Send + 'static,
) -> PortResult<Box<dyn RunHandle>> {
    let (handle, input) = spawn(bin, args, cwd, env, sink, on_line)?;
    if let Some(mut input) = input {
        input.write_all(stdin.as_bytes()).map_err(|e| PortError::new(e.to_string()))?;
    }
    Ok(Box::new(handle))
}

/// Starts the process and hands back its stdin open, for agents that take more input while they run.
pub fn spawn(
    bin: &str,
    args: &[String],
    cwd: &Path,
    env: &[(String, String)],
    sink: AgentSink,
    mut on_line: impl FnMut(&str, &AgentSink) -> bool + Send + 'static,
) -> PortResult<(ChildHandle, Option<ChildStdin>)> {
    let mut command = Command::new(bin);
    let mut child = command
        .args(args)
        .current_dir(cwd)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| PortError::new(t!("could not start {bin}: {e}", "{bin}을 시작하지 못했어요: {e}")))?;
    let pid = child.id();
    let input = child.stdin.take();
    let stdout = child.stdout.take().ok_or_else(|| PortError::new("no stdout"))?;
    let stderr = child.stderr.take();
    let shared = Arc::new(Mutex::new(Some(child)));
    let waiter = shared.clone();
    let started = Instant::now();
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
        let ok = waiter
            .lock()
            .ok()
            .and_then(|mut g| g.as_mut().map(|c| c.wait().map(|s| s.success()).unwrap_or(false)))
            .unwrap_or(false);
        if !finished {
            let summary = (!err_text.trim().is_empty()).then(|| err_text.trim().to_string());
            sink(AgentEvent::Finished {
                ok,
                summary,
                duration_ms: started.elapsed().as_millis() as u64,
                cost_usd: None,
            });
        }
    });
    Ok((ChildHandle { child: shared, pid }, input))
}

/// What the agent process gets on top of this one's environment: the run's own variables and the account's config folder.
pub fn run_env(req: &tl_core::ports::RunRequest, home_var: &str) -> Vec<(String, String)> {
    let mut env = req.env.clone();
    if let Some(home) = &req.home {
        env.push((home_var.to_string(), home.to_string_lossy().into_owned()));
    }
    env
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_are_found_in_what_clis_print() {
        assert_eq!(super::parse_version("2.0.14 (Claude Code)").as_deref(), Some("2.0.14"));
        assert_eq!(super::parse_version("codex-cli 0.98.0").as_deref(), Some("0.98.0"));
        assert_eq!(super::parse_version("crush version v0.105.0").as_deref(), Some("0.105.0"));
        assert_eq!(super::parse_version("\naider 0.86.2\n").as_deref(), Some("0.86.2"));
        assert_eq!(super::parse_version("2026.12.04-3564be9").as_deref(), Some("2026.12.04-3564be9"));
    }
}
