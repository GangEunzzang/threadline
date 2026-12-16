use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

const PANE_ENV: &str = "THREADLINE_PANE";
const MAX_INPUT: u64 = 4 * 1024 * 1024;
const WAIT: Duration = Duration::from_secs(2);

/// The hook call as the background service wants it, or `None` when the input isn't one.
pub fn request(pane: &str, agent: &str, input: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(input).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let event = text("hook_event_name")?;
    let message = text("message").or_else(|| v.pointer("/tool_input/description").and_then(Value::as_str).map(str::to_string));
    Some(json!({
        "method": "term_agents.report",
        "params": { "pane": pane, "agent": agent, "event": event, "prompt": text("prompt"), "message": message, "kind": text("notification_type") }
    }))
}

/// Runs from an agent CLI's hook. It never fails and never prints, so the agent goes on whatever happens here.
pub fn run(agent: &str) {
    let Some(pane) = std::env::var(PANE_ENV).ok().filter(|p| !p.is_empty()) else { return };
    let mut input = String::new();
    if std::io::stdin().take(MAX_INPUT).read_to_string(&mut input).is_err() {
        return;
    }
    let Some(mut msg) = request(&pane, agent, &input) else { return };
    msg["id"] = json!(1);
    let Ok(stream) = UnixStream::connect(crate::client::socket_path()) else { return };
    let _ = stream.set_read_timeout(Some(WAIT));
    let _ = stream.set_write_timeout(Some(WAIT));
    let Ok(mut writer) = stream.try_clone() else { return };
    if writeln!(writer, "{msg}").is_err() {
        return;
    }
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
        if serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("id").cloned()) == Some(json!(1)) {
            return;
        }
        line.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_claude_code_and_codex_send() {
        let claude = r#"{"session_id":"s","hook_event_name":"Notification","message":"Claude needs your permission to use Bash","notification_type":"permission_prompt","cwd":"/x"}"#;
        let v = request("p1", "claude_code", claude).expect("a request");
        assert_eq!(v["method"], "term_agents.report");
        assert_eq!(v["params"]["event"], "Notification");
        assert_eq!(v["params"]["kind"], "permission_prompt");
        let codex = r#"{"hook_event_name":"UserPromptSubmit","prompt":"fix it","turn_id":"t"}"#;
        assert_eq!(request("p1", "codex", codex).expect("a request")["params"]["prompt"], "fix it");
        assert!(request("p1", "codex", "not json").is_none());
        assert!(request("p1", "codex", "{}").is_none());
        let parsed: tl_api::Request = serde_json::from_value(request("p1", "codex", codex).expect("a request")).expect("the service reads it");
        assert!(matches!(parsed, tl_api::Request::TermAgentReport { .. }));
    }
}
