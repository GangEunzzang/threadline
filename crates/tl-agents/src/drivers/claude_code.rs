use crate::process::{spawn, version, ChildHandle};
use serde_json::Value;
use std::io::Write;
use std::process::ChildStdin;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortError, PortResult, RunHandle, RunRequest};
use tl_core::session::{SessionSummary, TaskKind, TaskStatus, Transcript};

pub struct ClaudeCode;

const BIN: &str = "claude";

impl AgentDriver for ClaudeCode {
    fn id(&self) -> &'static str {
        "claude_code"
    }

    fn label(&self) -> &'static str {
        "Claude Code"
    }

    fn detect(&self) -> Detection {
        let version = version(BIN, &["--version"]);
        Detection { agent: self.id().into(), label: self.label().into(), installed: version.is_some(), version, live_input: true }
    }

    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let mut args = run_args(req.allow_commands, req.read_only);
        for dir in &req.extra_dirs {
            args.push("--add-dir".into());
            args.push(dir.to_string_lossy().into_owned());
        }
        args.extend(resume_args(&req));
        let turns = Arc::new(Mutex::new(Turns::default()));
        let reader = turns.clone();
        let started = Instant::now();
        let mut last_message: Option<String> = None;
        let mut compacting: Option<AgentEvent> = None;
        let (child, stdin) = spawn(BIN, &args, &req.cwd, sink, move |line, sink| {
            if let Some(summary) = compact_summary(line)
                && let Some(AgentEvent::Compacted { before_tokens, after_tokens, .. }) = compacting.take()
            {
                sink(AgentEvent::Compacted { before_tokens, after_tokens, summary: Some(summary) });
            }
            if is_replay(line) {
                if let Ok(mut t) = reader.lock() {
                    t.replayed = true;
                    t.unread = t.unread.saturating_sub(1);
                }
                return false;
            }
            if let Some(id) = main_message(line) {
                last_message = Some(id);
            }
            // A resumed session first reports what was left over from its last run (a background command that ended with it) as a result of its own.
            if leftover_result(line) && reader.lock().is_ok_and(|t| !t.replayed) {
                return false;
            }
            let mut done = false;
            for event in parse_line(line) {
                match event {
                    AgentEvent::Finished { ok, summary, cost_usd, .. } => {
                        if let Some(pending) = compacting.take() {
                            sink(pending);
                        }
                        if let Some(id) = last_message.take() {
                            sink(AgentEvent::Checkpoint(id));
                        }
                        if !reader.lock().map(|mut t| t.turn_ended()).unwrap_or(true) {
                            continue;
                        }
                        done = true;
                        sink(AgentEvent::Finished { ok, summary, duration_ms: started.elapsed().as_millis() as u64, cost_usd });
                    }
                    compacted @ AgentEvent::Compacted { .. } => compacting = Some(compacted),
                    other => sink(other),
                }
            }
            done
        })?;
        let session = Session { child, turns };
        if let Ok(mut t) = session.turns.lock() {
            t.stdin = stdin;
        }
        session.send(&req.prompt)?;
        Ok(Box::new(session))
    }

    fn can_resume(&self) -> bool {
        true
    }

    fn can_rewind(&self) -> bool {
        true
    }

    fn sessions(&self, root: &std::path::Path, query: &str) -> Vec<SessionSummary> {
        crate::sessions::claude_sessions(root, query)
    }

    fn transcript(&self, id: &str) -> Option<Transcript> {
        crate::sessions::claude_transcript(id)
    }
}

/// Messages written to a running session. Claude Code echoes each one back once it reads it,
/// so a result with nothing left unread ends the run, and closing stdin lets the process exit.
#[derive(Default)]
struct Turns {
    stdin: Option<ChildStdin>,
    unread: usize,
    replayed: bool,
}

impl Turns {
    fn turn_ended(&mut self) -> bool {
        if self.unread > 0 && self.replayed {
            return false;
        }
        self.stdin = None;
        true
    }
}

struct Session {
    child: ChildHandle,
    turns: Arc<Mutex<Turns>>,
}

impl RunHandle for Session {
    fn cancel(&self) {
        self.child.cancel();
    }

    fn send(&self, text: &str) -> PortResult<()> {
        let mut turns = self.turns.lock().map_err(|_| PortError::new("session lock"))?;
        let stdin = turns.stdin.as_mut().ok_or_else(|| PortError::new("the run is ending"))?;
        let line = serde_json::json!({"type": "user", "message": {"role": "user", "content": text}});
        writeln!(stdin, "{line}").and_then(|_| stdin.flush()).map_err(|e| PortError::new(e.to_string()))?;
        turns.unread += 1;
        Ok(())
    }

    fn stop_task(&self, handle: &str) -> PortResult<()> {
        let mut turns = self.turns.lock().map_err(|_| PortError::new("session lock"))?;
        let stdin = turns.stdin.as_mut().ok_or_else(|| PortError::new("the run is ending"))?;
        let line = serde_json::json!({"type": "control_request", "request_id": format!("stop-{handle}"), "request": {"subtype": "stop_task", "task_id": handle}});
        writeln!(stdin, "{line}").and_then(|_| stdin.flush()).map_err(|e| PortError::new(e.to_string()))
    }
}

fn resume_args(req: &RunRequest) -> Vec<String> {
    let Some(session) = &req.resume_session else { return Vec::new() };
    let mut args = vec!["--resume".to_string(), session.clone()];
    if let Some(at) = &req.resume_at {
        args.push("--resume-session-at".into());
        args.push(at.clone());
    }
    if req.fork_session || req.resume_at.is_some() {
        args.push("--fork-session".into());
    }
    args
}

/// The id of a message the main agent wrote, not one of its helpers.
fn main_message(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("type").and_then(Value::as_str) != Some("assistant") || v.get("parent_tool_use_id").is_some_and(|p| !p.is_null()) {
        return None;
    }
    v.get("uuid").and_then(Value::as_str).map(str::to_string)
}

fn leftover_result(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| v.get("type").and_then(Value::as_str) == Some("result") && v.get("num_turns").and_then(Value::as_u64) == Some(0))
}

fn compact_summary(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("type").and_then(Value::as_str) != Some("user") {
        return None;
    }
    let text = v.pointer("/message/content").and_then(Value::as_str)?;
    if !text.starts_with("This session is being continued") {
        return None;
    }
    let body = text.split_once("Summary:").map(|(_, rest)| rest).unwrap_or(text);
    Some(body.trim().chars().take(4000).collect())
}

fn is_replay(line: &str) -> bool {
    serde_json::from_str::<Value>(line)
        .is_ok_and(|v| v.get("type").and_then(Value::as_str) == Some("user") && v.get("isReplay").and_then(Value::as_bool) == Some(true))
}

fn run_args(allow_commands: bool, read_only: bool) -> Vec<String> {
    let mode = if read_only { "plan" } else { "acceptEdits" };
    // User-level settings carry personal hooks that rewrite replies; project settings still apply.
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--replay-user-messages",
        "--verbose",
        "--permission-mode",
        mode,
        "--setting-sources",
        "project,local",
    ]
    .iter()
        .map(|s| s.to_string())
        .collect();
    if allow_commands && !read_only {
        args.push("--allowedTools".into());
        args.push("Bash".into());
    }
    args
}

pub fn parse_line(line: &str) -> Vec<AgentEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let s = |k: &str| v.get(k).and_then(Value::as_str);
    let helper = v.get("parent_tool_use_id").and_then(Value::as_str);
    match (s("type"), s("subtype")) {
        (Some("system"), Some("init")) => s("session_id").map(|id| vec![AgentEvent::Session(id.into())]).unwrap_or_default(),
        (Some("system"), Some("compact_boundary")) => {
            let meta = v.get("compact_metadata");
            let tokens = |k: &str| meta.and_then(|m| m.get(k)).and_then(Value::as_u64);
            vec![AgentEvent::Compacted { before_tokens: tokens("pre_tokens"), after_tokens: tokens("post_tokens"), summary: None }]
        }
        (Some("system"), Some("task_started")) => {
            let Some(id) = s("tool_use_id").or(s("task_id")) else { return Vec::new() };
            let kind = match s("task_type") {
                Some("local_agent" | "remote_agent") => TaskKind::Agent,
                Some("local_bash") => TaskKind::Shell,
                _ => TaskKind::Other,
            };
            vec![AgentEvent::TaskStarted {
                id: id.into(),
                handle: s("task_id").unwrap_or(id).into(),
                kind,
                name: s("subagent_type").unwrap_or_default().into(),
                description: s("description").unwrap_or_default().into(),
                prompt: s("prompt").unwrap_or_default().chars().take(4000).collect(),
            }]
        }
        (Some("system"), Some("task_notification")) => {
            let Some(id) = s("tool_use_id").or(s("task_id")) else { return Vec::new() };
            let duration_ms = v
                .pointer("/usage/duration_ms")
                .or(v.get("duration_ms"))
                .and_then(|d| d.as_u64().or_else(|| d.as_str().and_then(|s| s.parse().ok())))
                .unwrap_or(0);
            vec![AgentEvent::TaskFinished {
                id: id.into(),
                status: TaskStatus::from_agent(s("status").unwrap_or("")),
                summary: s("summary").map(|t| t.chars().take(4000).collect()),
                duration_ms,
            }]
        }
        (Some("assistant"), _) if helper.is_some() => {
            let id = helper.unwrap_or_default();
            v.pointer("/message/content")
                .and_then(Value::as_array)
                .map(|blocks| {
                    blocks
                        .iter()
                        .filter_map(block_event)
                        .filter_map(|e| match e {
                            AgentEvent::Tool { name, target } => Some(AgentEvent::TaskStep { id: id.into(), tool: name, target }),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default()
        }
        (Some("assistant"), _) => v
            .pointer("/message/content")
            .and_then(Value::as_array)
            .map(|blocks| blocks.iter().filter_map(block_event).collect())
            .unwrap_or_default(),
        (Some("result"), _) => vec![AgentEvent::Finished {
            ok: !v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
            summary: s("result").map(str::to_string),
            duration_ms: v.get("duration_ms").and_then(Value::as_u64).unwrap_or(0),
            cost_usd: v.get("total_cost_usd").and_then(Value::as_f64),
        }],
        _ => Vec::new(),
    }
}

fn block_event(b: &Value) -> Option<AgentEvent> {
    match b.get("type")?.as_str()? {
        "text" => {
            let text = b.get("text")?.as_str()?.trim();
            (!text.is_empty()).then(|| AgentEvent::Text(text.to_string()))
        }
        "tool_use" => {
            let input = b.get("input");
            let name = b.get("name")?.as_str()?.to_string();
            if name == "TodoWrite" {
                let plan = input
                    .and_then(|i| i.get("todos"))
                    .and_then(Value::as_array)
                    .map(|todos| {
                        todos
                            .iter()
                            .filter_map(|t| {
                                let mark = match t.get("status").and_then(Value::as_str) {
                                    Some("completed") => "[x]",
                                    Some("in_progress") => "[~]",
                                    _ => "[ ]",
                                };
                                t.get("content").and_then(Value::as_str).map(|c| format!("{mark} {c}"))
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                return Some(AgentEvent::Tool { name, target: plan });
            }
            let target = ["file_path", "path", "command", "pattern", "description"]
                .iter()
                .find_map(|k| input.and_then(|i| i.get(*k)).and_then(Value::as_str))
                .unwrap_or("")
                .chars()
                .take(160)
                .collect();
            Some(AgentEvent::Tool { name, target })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_allowed_only_when_asked() {
        let with = run_args(true, false);
        assert!(with.windows(2).any(|w| w[0] == "--allowedTools" && w[1] == "Bash"));
        assert!(!run_args(false, false).iter().any(|a| a == "--allowedTools"));
        let review = run_args(true, true);
        assert!(review.windows(2).any(|w| w[0] == "--permission-mode" && w[1] == "plan"));
        assert!(!review.iter().any(|a| a == "--allowedTools"), "read-only runs never get shell access");
        assert!(with.windows(2).any(|w| w[0] == "--setting-sources" && w[1] == "project,local"));
        assert!(with.windows(2).any(|w| w[0] == "--input-format" && w[1] == "stream-json"));
    }

    #[test]
    fn a_run_ends_only_once_every_message_was_read() {
        let mut turns = Turns { stdin: None, unread: 1, replayed: true };
        assert!(!turns.turn_ended(), "a message sent mid-run is still waiting for its turn");
        turns.unread = 0;
        assert!(turns.turn_ended());
        let mut silent = Turns { stdin: None, unread: 1, replayed: false };
        assert!(silent.turn_ended(), "without echoes, the first result ends the run");
        assert!(is_replay(r#"{"type":"user","isReplay":true,"message":{"content":"hi"}}"#));
        assert!(!is_replay(r#"{"type":"user","message":{"content":[{"type":"tool_result"}]}}"#));
    }

    #[test]
    fn resumes_at_a_message_in_a_copy() {
        let req = |at: Option<&str>, fork: bool| RunRequest {
            cwd: ".".into(),
            prompt: String::new(),
            resume_session: Some("s1".into()),
            allow_commands: false,
            read_only: false,
            extra_dirs: Vec::new(),
            resume_at: at.map(str::to_string),
            fork_session: fork,
        };
        assert_eq!(resume_args(&req(None, false)), vec!["--resume", "s1"]);
        assert_eq!(resume_args(&req(None, true)), vec!["--resume", "s1", "--fork-session"]);
        assert_eq!(resume_args(&req(Some("m1"), false)), vec!["--resume", "s1", "--resume-session-at", "m1", "--fork-session"]);
    }

    #[test]
    fn parses_helpers_and_compaction() {
        let started = r#"{"type":"system","subtype":"task_started","task_id":"a55","tool_use_id":"toolu_1","description":"Count lines","subagent_type":"general-purpose","task_type":"local_agent","prompt":"Read a.txt"}"#;
        assert_eq!(
            parse_line(started),
            vec![AgentEvent::TaskStarted { id: "toolu_1".into(), handle: "a55".into(), kind: TaskKind::Agent, name: "general-purpose".into(), description: "Count lines".into(), prompt: "Read a.txt".into() }]
        );
        let shell = r#"{"type":"system","subtype":"task_started","task_id":"b7","tool_use_id":"toolu_2","description":"npm run dev","task_type":"local_bash","is_backgrounded":true}"#;
        assert!(matches!(&parse_line(shell)[0], AgentEvent::TaskStarted { kind: TaskKind::Shell, .. }));
        let step = r#"{"type":"assistant","parent_tool_use_id":"toolu_1","uuid":"x","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"a.txt"}},{"type":"text","text":"reading"}]}}"#;
        assert_eq!(parse_line(step), vec![AgentEvent::TaskStep { id: "toolu_1".into(), tool: "Read".into(), target: "a.txt".into() }]);
        assert_eq!(main_message(step), None, "a helper's message is not a point to rewind to");
        assert_eq!(main_message(r#"{"type":"assistant","parent_tool_use_id":null,"uuid":"m1","message":{"content":[]}}"#).as_deref(), Some("m1"));
        let done = r#"{"type":"system","subtype":"task_notification","task_id":"a55","tool_use_id":"toolu_1","status":"completed","summary":"2 lines","usage":{"duration_ms":5172}}"#;
        assert_eq!(parse_line(done), vec![AgentEvent::TaskFinished { id: "toolu_1".into(), status: TaskStatus::Done, summary: Some("2 lines".into()), duration_ms: 5172 }]);
        let boundary = r#"{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"manual","pre_tokens":39741,"post_tokens":4962}}"#;
        assert_eq!(parse_line(boundary), vec![AgentEvent::Compacted { before_tokens: Some(39741), after_tokens: Some(4962), summary: None }]);
        assert!(leftover_result(r#"{"type":"result","num_turns":0,"duration_api_ms":0}"#));
        assert!(!leftover_result(r#"{"type":"result","num_turns":3}"#));
        let summary = r#"{"type":"user","message":{"role":"user","content":"This session is being continued from a previous conversation.\n\nSummary:\n1. Coupons stack."}}"#;
        assert_eq!(compact_summary(summary).as_deref(), Some("1. Coupons stack."));
    }

    #[test]
    fn parses_session_text_tools_and_result() {
        let init = r#"{"type":"system","subtype":"init","session_id":"s1"}"#;
        let msg = r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""},{"type":"text","text":" Done "},{"type":"tool_use","name":"Edit","input":{"file_path":"src/a.rs"}}]}}"#;
        let result = r#"{"type":"result","is_error":false,"result":"ok","duration_ms":1200,"total_cost_usd":0.01}"#;
        assert_eq!(parse_line(init), vec![AgentEvent::Session("s1".into())]);
        assert_eq!(
            parse_line(msg),
            vec![AgentEvent::Text("Done".into()), AgentEvent::Tool { name: "Edit".into(), target: "src/a.rs".into() }]
        );
        assert!(matches!(parse_line(result)[0], AgentEvent::Finished { ok: true, duration_ms: 1200, .. }));
        assert!(parse_line("not json").is_empty());
        let plan = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"TodoWrite","input":{"todos":[{"content":"Add delete button","status":"completed"},{"content":"Update count","status":"in_progress"},{"content":"Test it","status":"pending"}]}}]}}"#;
        assert_eq!(parse_line(plan), vec![AgentEvent::Tool { name: "TodoWrite".into(), target: "[x] Add delete button\n[~] Update count\n[ ] Test it".into() }]);
        assert!(parse_line(r#"{"type":"system","subtype":"hook_started"}"#).is_empty());
    }
}
