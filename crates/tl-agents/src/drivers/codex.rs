use crate::process::{spawn_lines, version};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RateLimitWindow, RunHandle, RunRequest, TokenUsage};

pub struct Codex;

const BIN: &str = "codex";

impl AgentDriver for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn label(&self) -> &'static str {
        "Codex"
    }

    fn detect(&self) -> Detection {
        let version = version(BIN, &["--version"]);
        Detection { agent: self.id().into(), label: self.label().into(), installed: version.is_some(), version, live_input: false }
    }

    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let args = run_args(&req);
        let sessions = sessions_dir();
        // `turn.completed` reports the whole thread's tokens, so a resumed run starts from what it already used.
        let before = req
            .resume_session
            .as_deref()
            .and_then(|id| sessions.as_deref().and_then(|dir| rollout_file(dir, id)))
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|text| rollout_usage(&text))
            .unwrap_or_default();
        let state = Arc::new(Mutex::new(Turn { offline: !req.read_only && !network(&req), ..Turn::resumed(req.cwd.clone(), before) }));
        let started = Instant::now();
        spawn_lines(BIN, &args, &req.cwd, &req.prompt, sink, move |line, sink| {
            let Ok(mut turn) = state.lock() else { return false };
            let mut done = false;
            for event in turn.read(line) {
                match event {
                    AgentEvent::Finished { ok, summary, cost_usd, .. } => {
                        let limits = turn
                            .thread
                            .as_deref()
                            .and_then(|id| sessions.as_deref().and_then(|dir| rollout_file(dir, id)))
                            .and_then(|f| std::fs::read_to_string(f).ok())
                            .and_then(|text| rollout_limits(&text));
                        if let Some(limits) = limits {
                            sink(AgentEvent::RateLimits(limits));
                        }
                        done = true;
                        sink(AgentEvent::Finished { ok, summary, duration_ms: started.elapsed().as_millis() as u64, cost_usd });
                    }
                    other => sink(other),
                }
            }
            done
        })
    }
}

/// Codex's sandbox stands in for Claude Code's permission modes: spec and design rounds read only,
/// builds write in the feature's folder, and "can run commands" (or allowing [`NETWORK`]) lets commands reach the network.
pub fn run_args(req: &RunRequest) -> Vec<String> {
    let mut args: Vec<String> = vec!["exec".into()];
    if let Some(session) = &req.resume_session {
        args.push("resume".into());
        args.push(session.clone());
    }
    args.extend(["--json", "--skip-git-repo-check"].map(String::from));
    let mode = if req.read_only { "read-only" } else { "workspace-write" };
    let mut config = vec![format!("sandbox_mode=\"{mode}\""), "approval_policy=\"never\"".to_string()];
    if !req.read_only {
        config.push(format!("sandbox_workspace_write.network_access={}", network(req)));
        if !req.extra_dirs.is_empty() {
            let dirs: Vec<String> = req.extra_dirs.iter().map(|d| d.to_string_lossy().into_owned()).collect();
            config.push(format!("sandbox_workspace_write.writable_roots={}", serde_json::to_string(&dirs).unwrap_or_else(|_| "[]".into())));
        }
    }
    for c in config {
        args.push("-c".into());
        args.push(c);
    }
    args.push("-".into());
    args
}

/// The rule that lets a Codex run reach the network, allowed from a refused command in the chat.
pub const NETWORK: &str = "codex:network";

fn network(req: &RunRequest) -> bool {
    req.allow_commands || req.allowed_tools.iter().any(|r| r == NETWORK)
}

/// What the sandbox prints when a command can't reach the network.
const OFFLINE: [&str; 6] = ["Could not resolve host", "ENOTFOUND", "EAI_AGAIN", "getaddrinfo", "Network is unreachable", "nodename nor servname"];

#[derive(Default)]
pub struct Turn {
    cwd: PathBuf,
    thread: Option<String>,
    last_message: Option<String>,
    before: TokenUsage,
    /// The sandbox blocks the network, so a command failing to reach it was refused, not broken.
    offline: bool,
    refused: Vec<AgentEvent>,
}

impl Turn {
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self { cwd: cwd.into(), ..Self::default() }
    }

    /// A turn whose sandbox has no network.
    pub fn offline(cwd: impl Into<PathBuf>) -> Self {
        Self { cwd: cwd.into(), offline: true, ..Self::default() }
    }

    /// A turn on a thread that had already used `before` tokens.
    pub fn resumed(cwd: impl Into<PathBuf>, before: TokenUsage) -> Self {
        Self { cwd: cwd.into(), before, ..Self::default() }
    }

    /// Maps one line of `codex exec --json` to the events Claude Code's driver produces.
    pub fn read(&mut self, line: &str) -> Vec<AgentEvent> {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        match s("type") {
            Some("thread.started") => s("thread_id")
                .map(|id| {
                    self.thread = Some(id.to_string());
                    vec![AgentEvent::Session(id.into())]
                })
                .unwrap_or_default(),
            Some(kind @ ("item.started" | "item.updated" | "item.completed")) => v.get("item").map(|item| self.item(kind, item)).unwrap_or_default(),
            Some("turn.completed") => {
                let total = usage(v.get("usage"));
                let used = TokenUsage {
                    input_tokens: total.input_tokens.saturating_sub(self.before.input_tokens),
                    cached_input_tokens: total.cached_input_tokens.saturating_sub(self.before.cached_input_tokens),
                    output_tokens: total.output_tokens.saturating_sub(self.before.output_tokens),
                };
                let mut events = std::mem::take(&mut self.refused);
                events.push(AgentEvent::Usage(used));
                events.push(AgentEvent::Finished { ok: true, summary: self.last_message.clone(), duration_ms: 0, cost_usd: None });
                events
            }
            Some("turn.failed") => {
                let message = v.pointer("/error/message").and_then(Value::as_str).map(str::to_string);
                let mut events = std::mem::take(&mut self.refused);
                events.push(AgentEvent::Finished { ok: false, summary: message, duration_ms: 0, cost_usd: None });
                events
            }
            _ => Vec::new(),
        }
    }

    fn item(&mut self, phase: &str, item: &Value) -> Vec<AgentEvent> {
        let s = |k: &str| item.get(k).and_then(Value::as_str);
        let tool = |name: &str, target: &str| vec![AgentEvent::Tool { name: name.into(), target: target.chars().take(160).collect() }];
        match (s("type"), phase) {
            (Some("agent_message"), "item.completed") => {
                let text = s("text").unwrap_or_default().trim();
                if text.is_empty() {
                    return Vec::new();
                }
                self.last_message = Some(text.to_string());
                vec![AgentEvent::Text(text.into())]
            }
            (Some("command_execution"), "item.started") => tool("Bash", &unwrap_shell(s("command").unwrap_or_default())),
            (Some("command_execution"), "item.completed") if self.offline && s("status") == Some("failed") => {
                let output = s("aggregated_output").unwrap_or_default();
                if self.refused.is_empty() && OFFLINE.iter().any(|m| output.contains(m)) {
                    let target = unwrap_shell(s("command").unwrap_or_default()).chars().take(160).collect();
                    self.refused.push(AgentEvent::Refused { name: "Bash".into(), target, rule: NETWORK.into() });
                }
                Vec::new()
            }
            (Some("file_change"), "item.completed") if s("status") != Some("failed") => item
                .get("changes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .flat_map(|c| {
                    let name = match c.get("kind").and_then(Value::as_str) {
                        Some("add") => "Write",
                        Some("delete") => "Delete",
                        _ => "Edit",
                    };
                    tool(name, &self.relative(c.get("path").and_then(Value::as_str).unwrap_or_default()))
                })
                .collect(),
            (Some("mcp_tool_call"), "item.started") => tool(&format!("mcp__{}__{}", s("server").unwrap_or("mcp"), s("tool").unwrap_or("tool")), ""),
            (Some("web_search"), "item.completed") => tool("WebSearch", s("query").unwrap_or_default()),
            (Some("todo_list"), _) => {
                let plan = item
                    .get("items")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|t| {
                        let mark = if t.get("completed").and_then(Value::as_bool).unwrap_or(false) { "[x]" } else { "[ ]" };
                        t.get("text").and_then(Value::as_str).map(|text| format!("{mark} {text}"))
                    })
                    .collect::<Vec<_>>();
                let plan = mark_current(plan).join("\n");
                if plan.is_empty() { Vec::new() } else { vec![AgentEvent::Tool { name: "TodoWrite".into(), target: plan }] }
            }
            _ => Vec::new(),
        }
    }

    fn relative(&self, path: &str) -> String {
        Path::new(path).strip_prefix(&self.cwd).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string())
    }
}

/// Codex has no "in progress" mark; the first unfinished step is the one it is on.
fn mark_current(mut plan: Vec<String>) -> Vec<String> {
    if let Some(first) = plan.iter_mut().find(|l| l.starts_with("[ ]")) {
        *first = first.replacen("[ ]", "[~]", 1);
    }
    plan
}

/// `/bin/zsh -lc 'npm test'` reads better as `npm test`.
fn unwrap_shell(command: &str) -> String {
    let Some((shell, rest)) = command.split_once(' ') else { return command.to_string() };
    let is_shell = ["sh", "bash", "zsh"].contains(&shell.rsplit('/').next().unwrap_or(shell));
    let Some(inner) = ["-lc ", "-c "].iter().find_map(|flag| rest.strip_prefix(flag)).filter(|_| is_shell).map(str::trim) else {
        return command.to_string();
    };
    let quoted = |q: char| inner.len() >= 2 && inner.starts_with(q) && inner.ends_with(q);
    if quoted('\'') {
        inner[1..inner.len() - 1].replace("'\\''", "'")
    } else if quoted('"') {
        inner[1..inner.len() - 1].replace("\\\"", "\"").replace("\\$", "$").replace("\\\\", "\\")
    } else {
        inner.to_string()
    }
}

fn usage(v: Option<&Value>) -> TokenUsage {
    let n = |k: &str| v.and_then(|u| u.get(k)).and_then(Value::as_u64).unwrap_or(0);
    TokenUsage { input_tokens: n("input_tokens"), cached_input_tokens: n("cached_input_tokens"), output_tokens: n("output_tokens") }
}

fn sessions_dir() -> Option<PathBuf> {
    let home = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".codex")))?;
    Some(home.join("sessions"))
}

/// Codex keeps each thread in `sessions/YYYY/MM/DD/rollout-…-<thread id>.jsonl`; a resumed thread stays in its first day's file.
fn rollout_file(sessions: &Path, thread: &str) -> Option<PathBuf> {
    let suffix = format!("{thread}.jsonl");
    let sorted = |dir: &Path| -> Vec<PathBuf> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        entries.sort();
        entries.reverse();
        entries
    };
    sorted(sessions)
        .into_iter()
        .flat_map(|year| sorted(&year))
        .flat_map(|month| sorted(&month))
        .take(120)
        .find_map(|day| sorted(&day).into_iter().find(|f| f.file_name().is_some_and(|n| n.to_string_lossy().ends_with(&suffix))))
}

fn last_token_count(text: &str) -> Option<Value> {
    text.lines().rev().filter(|l| l.contains("\"token_count\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        (v.pointer("/payload/type").and_then(Value::as_str) == Some("token_count")).then(|| v["payload"].clone())
    })
}

pub fn rollout_usage(text: &str) -> Option<TokenUsage> {
    last_token_count(text).map(|p| usage(p.pointer("/info/total_token_usage")))
}

pub fn rollout_limits(text: &str) -> Option<Vec<RateLimitWindow>> {
    let payload = text
        .lines()
        .rev()
        .filter(|l| l.contains("\"rate_limits\""))
        .find_map(|l| serde_json::from_str::<Value>(l).ok().and_then(|v| v.pointer("/payload/rate_limits").filter(|r| !r.is_null()).cloned()))?;
    let windows: Vec<RateLimitWindow> = ["primary", "secondary"]
        .iter()
        .filter_map(|k| payload.get(*k).filter(|w| !w.is_null()))
        .filter_map(|w| {
            Some(RateLimitWindow {
                used_percent: w.get("used_percent")?.as_f64()?,
                window_minutes: w.get("window_minutes").and_then(Value::as_u64),
                resets_at_ms: w.get("resets_at").and_then(Value::as_i64).map(|s| s * 1000),
            })
        })
        .collect();
    (!windows.is_empty()).then_some(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(resume: Option<&str>, read_only: bool, allow_commands: bool) -> RunRequest {
        RunRequest { cwd: "/w".into(), prompt: "hi".into(), resume_session: resume.map(String::from), allow_commands, read_only, extra_dirs: vec!["/tmp/picks".into()], allowed_tools: Vec::new() }
    }

    #[test]
    fn sandbox_follows_the_run_and_resume_keeps_the_thread() {
        let build = run_args(&req(None, false, true));
        assert_eq!(&build[..3], ["exec", "--json", "--skip-git-repo-check"]);
        assert!(build.contains(&"sandbox_mode=\"workspace-write\"".to_string()));
        assert!(build.contains(&"sandbox_workspace_write.network_access=true".to_string()));
        assert!(build.contains(&"sandbox_workspace_write.writable_roots=[\"/tmp/picks\"]".to_string()));
        assert_eq!(build.last().map(String::as_str), Some("-"));
        let offline = run_args(&req(None, false, false));
        assert!(offline.contains(&"sandbox_workspace_write.network_access=false".to_string()));
        let allowed = run_args(&RunRequest { allowed_tools: vec![NETWORK.into(), "Bash(curl:*)".into()], ..req(None, false, false) });
        assert!(allowed.contains(&"sandbox_workspace_write.network_access=true".to_string()), "allowing the network from the chat turns it on");
        let review = run_args(&req(Some("t-1"), true, true));
        assert_eq!(&review[..3], ["exec", "resume", "t-1"]);
        assert!(review.contains(&"sandbox_mode=\"read-only\"".to_string()));
        assert!(!review.iter().any(|a| a.starts_with("sandbox_workspace_write")), "read-only runs get no writable folders or network");
    }

    #[test]
    fn shell_wrappers_are_dropped_from_commands() {
        assert_eq!(unwrap_shell("/bin/zsh -lc 'cat calc.py'"), "cat calc.py");
        assert_eq!(unwrap_shell("/bin/zsh -lc \"python3 -c 'x'\""), "python3 -c 'x'");
        assert_eq!(unwrap_shell("ls"), "ls");
        assert_eq!(unwrap_shell(r#"/bin/zsh -lc "node -e \"console.log(1)\"""#), r#"node -e "console.log(1)""#);
        assert_eq!(unwrap_shell(r#"/bin/bash -c 'echo '\''hi'\'''"#), "echo 'hi'");
        assert_eq!(unwrap_shell("python3 -c 'print(1)'"), "python3 -c 'print(1)'", "only a shell wrapper is dropped");
    }

    #[test]
    fn plans_web_searches_and_tool_calls_become_steps() {
        let mut turn = Turn::new("/w");
        let plan = r#"{"type":"item.updated","item":{"id":"i","type":"todo_list","items":[{"text":"Read calc.py","completed":true},{"text":"Fix it","completed":false},{"text":"Test","completed":false}]}}"#;
        assert_eq!(turn.read(plan), vec![AgentEvent::Tool { name: "TodoWrite".into(), target: "[x] Read calc.py\n[~] Fix it\n[ ] Test".into() }]);
        let search = r#"{"type":"item.completed","item":{"id":"s","type":"web_search","query":"codex json"}}"#;
        assert_eq!(turn.read(search), vec![AgentEvent::Tool { name: "WebSearch".into(), target: "codex json".into() }]);
        let mcp = r#"{"type":"item.started","item":{"id":"m","type":"mcp_tool_call","server":"docs","tool":"search","status":"in_progress"}}"#;
        assert_eq!(turn.read(mcp), vec![AgentEvent::Tool { name: "mcp__docs__search".into(), target: String::new() }]);
        assert!(turn.read(r#"{"type":"item.completed","item":{"id":"r","type":"reasoning","text":"thinking"}}"#).is_empty());
        assert!(turn.read("not json").is_empty());
    }
}
