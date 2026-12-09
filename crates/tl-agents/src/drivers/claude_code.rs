use super::claude_tools::{allow_rule, ClaudeSetup};
use crate::process::{spawn, version, ChildHandle};
use serde_json::Value;
use std::io::Write;
use std::process::ChildStdin;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortError, PortResult, RunHandle, RunRequest};

pub struct ClaudeCode {
    pub setup: Arc<ClaudeSetup>,
}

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
        let mut args = run_args(req.allow_commands, req.read_only, &req.allowed_tools);
        args.extend(self.setup.args());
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
        let mut tools: std::collections::HashMap<String, (String, Option<Value>)> = std::collections::HashMap::new();
        // Refusals are reported as they happen and again in the result; each rule is told once per run.
        let mut told = std::collections::HashSet::new();
        let (child, stdin) = spawn(BIN, &args, &req.cwd, sink, move |line, sink| {
            if is_replay(line) {
                if let Ok(mut t) = reader.lock() {
                    t.replayed = true;
                    t.unread = t.unread.saturating_sub(1);
                }
                return false;
            }
            tools.extend(tool_uses(line));
            for id in refused(line) {
                let Some((name, input)) = tools.get(&id) else { continue };
                let rule = allow_rule(name, input.as_ref());
                if name != "AskUserQuestion" && told.insert(rule.clone()) {
                    sink(AgentEvent::Refused { name: name.clone(), target: target_of(input.as_ref()), rule });
                }
            }
            let mut done = false;
            for event in parse_line(line) {
                if let AgentEvent::Refused { rule, .. } = &event
                    && !told.insert(rule.clone())
                {
                    continue;
                }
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

fn run_args(allow_commands: bool, read_only: bool, allowed: &[String]) -> Vec<String> {
    let mode = if read_only { "plan" } else { "acceptEdits" };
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
    ]
    .iter()
        .map(|s| s.to_string())
        .collect();
    if read_only {
        return args;
    }
    let commands = allow_commands.then(|| "Bash".to_string());
    for rule in commands.iter().chain(allowed.iter().filter(|r| !r.trim().is_empty() && !r.starts_with("codex:"))) {
        args.push("--allowedTools".into());
        args.push(rule.clone());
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
        (Some("result"), _) => {
            let mut events = refusals(&v);
            events.push(AgentEvent::Finished {
                ok: !v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
                summary: s("result").map(str::to_string),
                duration_ms: v.get("duration_ms").and_then(Value::as_u64).unwrap_or(0),
                cost_usd: v.get("total_cost_usd").and_then(Value::as_f64),
            });
            events
        }
        _ => Vec::new(),
    }
}

/// Tool calls in an assistant line, by id, so a refusal mid-run can say what was refused.
fn tool_uses(line: &str) -> Vec<(String, (String, Option<Value>))> {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    if v.get("type").and_then(Value::as_str) != Some("assistant") {
        return Vec::new();
    }
    v.pointer("/message/content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
        .filter_map(|b| Some((b.get("id")?.as_str()?.to_string(), (b.get("name")?.as_str()?.to_string(), b.get("input").cloned()))))
        .collect()
}

fn refusals(result: &Value) -> Vec<AgentEvent> {
    let mut seen = std::collections::HashSet::new();
    result
        .get("permission_denials")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let name = d.get("tool_name")?.as_str()?.to_string();
            let input = d.get("tool_input");
            let rule = allow_rule(&name, input);
            seen.insert(rule.clone()).then(|| AgentEvent::Refused { target: target_of(input), name, rule })
        })
        .collect()
}

/// Tool calls the permission settings turned down, from a tool-result line.
fn refused(line: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    if v.get("type").and_then(Value::as_str) != Some("user") {
        return Vec::new();
    }
    let mut ids: Vec<String> = v
        .get("tool_result_meta")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|m| m.pointer("/permission_decision/decision").and_then(Value::as_str) == Some("reject"))
        .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    if ids.is_empty() {
        ids = v
            .pointer("/message/content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|b| b.get("is_error").and_then(Value::as_bool) == Some(true))
            .filter(|b| b.get("content").and_then(Value::as_str).is_some_and(|c| c.contains("requires approval") || c.contains("haven't granted")))
            .filter_map(|b| b.get("tool_use_id").and_then(Value::as_str).map(str::to_string))
            .collect();
    }
    ids
}

fn target_of(input: Option<&Value>) -> String {
    ["file_path", "path", "command", "url", "pattern", "query", "description"]
        .iter()
        .find_map(|k| input.and_then(|i| i.get(*k)).and_then(Value::as_str))
        .unwrap_or("")
        .chars()
        .take(160)
        .collect()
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
            if name == "AskUserQuestion" {
                let question = input.and_then(|i| i.pointer("/questions/0/question")).and_then(Value::as_str).unwrap_or_default().trim();
                return (!question.is_empty()).then(|| AgentEvent::Asked(question.to_string()));
            }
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
            Some(AgentEvent::Tool { name, target: target_of(input) })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_allowed_only_when_asked() {
        let with = run_args(true, false, &[]);
        assert!(with.windows(2).any(|w| w[0] == "--allowedTools" && w[1] == "Bash"));
        assert!(!run_args(false, false, &[]).iter().any(|a| a == "--allowedTools"));
        let review = run_args(true, true, &["mcp__pencil".into()]);
        assert!(review.windows(2).any(|w| w[0] == "--permission-mode" && w[1] == "plan"));
        assert!(!review.iter().any(|a| a == "--allowedTools"), "read-only runs never get shell access");
        assert!(with.windows(2).any(|w| w[0] == "--input-format" && w[1] == "stream-json"));
        let extra = run_args(false, false, &["mcp__pencil".into(), "Bash(npm:*)".into(), "codex:network".into()]);
        let allowed: Vec<&String> = extra.windows(2).filter(|w| w[0] == "--allowedTools").map(|w| &w[1]).collect();
        assert_eq!(allowed, ["mcp__pencil", "Bash(npm:*)"]);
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

    #[test]
    fn finds_questions_and_refused_tools() {
        let call = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"curl -s https://example.com"}}]}}"#;
        let uses = tool_uses(call);
        assert_eq!((uses[0].0.as_str(), uses[0].1.0.as_str()), ("t1", "Bash"));
        assert_eq!(target_of(uses[0].1.1.as_ref()), "curl -s https://example.com");
        let denied = r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"This command requires approval","is_error":true,"tool_use_id":"t1"}]},"tool_result_meta":[{"id":"t1","non_execution_kind":"user-rejected","permission_decision":{"decision":"reject","source":"config"}}]}"#;
        assert_eq!(refused(denied), vec!["t1".to_string()]);
        let older = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"Claude requested permissions to use Bash, but you haven't granted it yet.","is_error":true,"tool_use_id":"t2"}]}}"#;
        assert_eq!(refused(older), vec!["t2".to_string()]);
        let ran = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"hello","is_error":false,"tool_use_id":"t3"}]},"tool_result_meta":[{"id":"t3","permission_decision":{"decision":"accept"}}]}"#;
        assert!(refused(ran).is_empty());
        let ask = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"q1","name":"AskUserQuestion","input":{"questions":[{"question":"Which table holds coupons?","options":[]}]}}]}}"#;
        assert_eq!(parse_line(ask), vec![AgentEvent::Asked("Which table holds coupons?".into())]);
    }

    #[test]
    fn refused_calls_come_before_the_end_of_the_turn_once_each() {
        let result = r#"{"type":"result","is_error":false,"result":"done","duration_ms":10,"permission_denials":[
            {"tool_name":"Bash","tool_use_id":"a","tool_input":{"command":"curl -s https://x.dev"}},
            {"tool_name":"Bash","tool_use_id":"b","tool_input":{"command":"curl https://y.dev"}},
            {"tool_name":"mcp__pencil__get_guidelines","tool_use_id":"c","tool_input":{}}]}"#;
        let events = parse_line(&result.replace('\n', ""));
        assert_eq!(
            events[..2],
            [
                AgentEvent::Refused { name: "Bash".into(), target: "curl -s https://x.dev".into(), rule: "Bash(curl:*)".into() },
                AgentEvent::Refused { name: "mcp__pencil__get_guidelines".into(), target: String::new(), rule: "mcp__pencil__get_guidelines".into() },
            ]
        );
        assert!(matches!(events[2], AgentEvent::Finished { ok: true, .. }));
    }
}
