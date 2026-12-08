use crate::process::{spawn_lines, version};
use serde_json::Value;
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RunHandle, RunRequest};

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
        Detection { agent: self.id().into(), label: self.label().into(), installed: version.is_some(), version }
    }

    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let mut args = run_args(req.allow_commands, req.read_only);
        for dir in &req.extra_dirs {
            args.push("--add-dir".into());
            args.push(dir.to_string_lossy().into_owned());
        }
        if let Some(session) = &req.resume_session {
            args.push("--resume".into());
            args.push(session.clone());
        }
        spawn_lines(BIN, &args, &req.cwd, &req.prompt, sink, |line, sink| {
            let events = parse_line(line);
            let done = events.iter().any(|e| matches!(e, AgentEvent::Finished { .. }));
            events.into_iter().for_each(|e| sink(e));
            done
        })
    }
}

fn run_args(allow_commands: bool, read_only: bool) -> Vec<String> {
    let mode = if read_only { "plan" } else { "acceptEdits" };
    // User-level settings carry personal hooks that rewrite replies; project settings still apply.
    let mut args: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose", "--permission-mode", mode, "--setting-sources", "project,local"]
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
