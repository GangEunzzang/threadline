use crate::process::{spawn, version, ChildHandle};
use serde_json::Value;
use std::io::Write;
use std::process::ChildStdin;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tl_core::model::{AgentModels, ModelChoice, ModelOption};
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortError, PortResult, RunHandle, RunRequest};

pub struct ClaudeCode;

const BIN: &str = "claude";
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// Aliases the CLI resolves to the latest model of each family.
const MODELS: [(&str, &str, bool); 4] = [("fable", "Fable", true), ("opus", "Opus", true), ("sonnet", "Sonnet", false), ("haiku", "Haiku", false)];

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
        args.extend(model_args(&req.model));
        for dir in &req.extra_dirs {
            args.push("--add-dir".into());
            args.push(dir.to_string_lossy().into_owned());
        }
        if let Some(session) = &req.resume_session {
            args.push("--resume".into());
            args.push(session.clone());
        }
        let turns = Arc::new(Mutex::new(Turns::default()));
        let reader = turns.clone();
        let started = Instant::now();
        let mut context = Context::default();
        let (child, stdin) = spawn(BIN, &args, &req.cwd, sink, move |line, sink| {
            if let Some(usage) = context.read(line) {
                sink(usage);
            }
            if is_replay(line) {
                if let Ok(mut t) = reader.lock() {
                    t.replayed = true;
                    t.unread = t.unread.saturating_sub(1);
                }
                return false;
            }
            let mut done = false;
            for event in parse_line(line) {
                if let AgentEvent::Finished { ok, summary, cost_usd, .. } = event {
                    if !reader.lock().map(|mut t| t.turn_ended()).unwrap_or(true) {
                        continue;
                    }
                    done = true;
                    sink(AgentEvent::Finished { ok, summary, duration_ms: started.elapsed().as_millis() as u64, cost_usd });
                } else {
                    sink(event);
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

    fn models(&self) -> AgentModels {
        let efforts: Vec<String> = EFFORTS.iter().map(|e| e.to_string()).collect();
        AgentModels {
            agent: self.id().into(),
            models: MODELS
                .iter()
                .map(|(id, label, fast)| ModelOption { id: (*id).into(), label: (*label).into(), efforts: efforts.clone(), context_window: None, fast: *fast })
                .collect(),
            efforts,
            fast: false,
        }
    }
}

fn model_args(choice: &ModelChoice) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(model) = &choice.model {
        args.extend(["--model".into(), model.clone()]);
    }
    if let Some(effort) = &choice.effort {
        args.extend(["--effort".into(), effort.clone()]);
    }
    if choice.fast {
        args.extend(["--settings".into(), r#"{"fastMode":true}"#.into()]);
    }
    args
}

/// Context use from the main conversation's replies; subagents keep their own context.
#[derive(Default)]
struct Context {
    used: Option<u64>,
    model: Option<String>,
}

impl Context {
    fn read(&mut self, line: &str) -> Option<AgentEvent> {
        let v: Value = serde_json::from_str(line).ok()?;
        match v.get("type").and_then(Value::as_str)? {
            "assistant" if v.get("parent_tool_use_id").is_none_or(Value::is_null) => {
                let message = v.get("message")?;
                let usage = message.get("usage")?;
                let n = |k: &str| usage.get(k).and_then(Value::as_u64).unwrap_or(0);
                let used = n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens") + n("output_tokens");
                let model = message.get("model").and_then(Value::as_str).map(str::to_string);
                if used == 0 || (self.used == Some(used) && self.model == model) {
                    return None;
                }
                self.used = Some(used);
                self.model = model.clone();
                Some(AgentEvent::Usage { used, window: None, model })
            }
            "result" => {
                let used = self.used?;
                let windows = v.get("modelUsage")?.as_object()?;
                let window = self
                    .model
                    .as_ref()
                    .and_then(|m| windows.iter().find(|(k, _)| m.starts_with(k.as_str()) || k.starts_with(m.as_str())))
                    .or_else(|| windows.iter().max_by_key(|(_, u)| u.get("contextWindow").and_then(Value::as_u64).unwrap_or(0)))
                    .and_then(|(_, u)| u.get("contextWindow").and_then(Value::as_u64));
                Some(AgentEvent::Usage { used, window, model: self.model.clone() })
            }
            _ => None,
        }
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
    match (s("type"), s("subtype")) {
        (Some("system"), Some("init")) => s("session_id").map(|id| vec![AgentEvent::Session(id.into())]).unwrap_or_default(),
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
    fn model_effort_and_fast_mode_reach_the_cli() {
        assert!(model_args(&ModelChoice::default()).is_empty());
        let args = model_args(&ModelChoice { model: Some("opus".into()), effort: Some("high".into()), fast: true });
        assert_eq!(args, ["--model", "opus", "--effort", "high", "--settings", r#"{"fastMode":true}"#]);
    }

    #[test]
    fn context_use_comes_from_the_main_conversation() {
        let mut c = Context::default();
        let reply = r#"{"type":"assistant","parent_tool_use_id":null,"message":{"model":"claude-opus-4-6","usage":{"input_tokens":10,"cache_creation_input_tokens":2000,"cache_read_input_tokens":30000,"output_tokens":90}}}"#;
        assert_eq!(c.read(reply), Some(AgentEvent::Usage { used: 32100, window: None, model: Some("claude-opus-4-6".into()) }));
        assert_eq!(c.read(reply), None, "each content block repeats the same usage");
        let sub = r#"{"type":"assistant","parent_tool_use_id":"toolu_1","message":{"model":"claude-haiku","usage":{"input_tokens":999}}}"#;
        assert_eq!(c.read(sub), None);
        let result = r#"{"type":"result","modelUsage":{"claude-haiku-4-5":{"contextWindow":100},"claude-opus-4-6":{"contextWindow":200000}}}"#;
        assert_eq!(c.read(result), Some(AgentEvent::Usage { used: 32100, window: Some(200000), model: Some("claude-opus-4-6".into()) }));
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
