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
    let first = text.lines().next()?.trim();
    let token = first.split_whitespace().find(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()));
    Some(token.unwrap_or(first).trim_start_matches('v').to_string())
}

pub struct ChildHandle {
    child: Arc<Mutex<Option<Child>>>,
}

impl RunHandle for ChildHandle {
    fn cancel(&self) {
        if let Ok(mut guard) = self.child.lock()
            && let Some(child) = guard.as_mut()
        {
            let _ = child.kill();
        }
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
        .map_err(|e| PortError::new(t!("could not start {bin}: {e}", "{bin}을 시작하지 못했어요: {e}")))?;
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
    Ok((ChildHandle { child: shared }, input))
}
