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
    let Some(msg) = request(&pane, agent, &input) else { return };
    let _ = exchange(msg);
}

/// Sends one request to the running background service and waits a moment for its answer. Never starts the service.
fn exchange(mut msg: Value) -> Option<Value> {
    msg["id"] = json!(1);
    let stream = UnixStream::connect(crate::client::socket_path()).ok()?;
    let _ = stream.set_read_timeout(Some(WAIT));
    let _ = stream.set_write_timeout(Some(WAIT));
    let mut writer = stream.try_clone().ok()?;
    writeln!(writer, "{msg}").ok()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
        if let Ok(v) = serde_json::from_str::<Value>(&line)
            && v.get("id") == Some(&json!(1))
        {
            return Some(v);
        }
        line.clear();
    }
    None
}

const POINTER: &str = "Threadline keeps this repository's rules, linked docs, recent changes and open work. Before changing an area, get them in one briefing: run `threadline context <area | path | issue key | words>` (add `--budget <tokens>` or `--json`), or call the MCP tool `get_context`.";

/// The repositories that asked for the session-start pointer.
fn listed() -> Vec<String> {
    let text = std::fs::read_to_string(crate::client::data_dir().join("context-hook.json")).unwrap_or_default();
    serde_json::from_str::<Value>(&text).ok().and_then(|v| v.get("repos").and_then(Value::as_array).map(|a| a.iter().filter_map(|r| r.as_str().map(String::from)).collect())).unwrap_or_default()
}

/// What a session-start hook prints for the agent: a few lines of context when the repository asked for them, nothing otherwise.
pub fn context_output(input: &str, repos: &[String], repo_of: impl Fn(&std::path::Path) -> Option<String>, pointer: impl Fn(&str) -> Option<String>) -> Option<Value> {
    if repos.is_empty() {
        return None;
    }
    let v: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    if v.get("source").and_then(Value::as_str) == Some("resume") {
        return None;
    }
    let cwd = v.get("cwd").and_then(Value::as_str).map(std::path::PathBuf::from).or_else(|| std::env::current_dir().ok())?;
    let repo = repo_of(&cwd).filter(|r| repos.contains(r))?;
    let text = pointer(&repo).unwrap_or_else(|| POINTER.to_string());
    Some(json!({ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": text } }))
}

/// Runs from an agent CLI's session-start hook, anywhere on this Mac. Prints nothing unless the repository turned the pointer on.
pub fn context() {
    use std::io::IsTerminal;
    let repos = listed();
    if repos.is_empty() {
        return;
    }
    let mut input = String::new();
    if !std::io::stdin().is_terminal() {
        let _ = std::io::stdin().take(MAX_INPUT).read_to_string(&mut input);
    }
    let repo_of = |cwd: &std::path::Path| {
        let out = std::process::Command::new("git").arg("-C").arg(cwd).args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).output().ok().filter(|o| o.status.success())?;
        let common = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        common.file_name().is_some_and(|n| n == ".git").then(|| common.parent().map(|p| p.to_string_lossy().into_owned())).flatten()
    };
    let pointer = |repo: &str| exchange(json!({ "method": "context.pointer", "params": { "repo": repo } })).filter(|v| v.get("ok") == Some(&json!(true))).and_then(|v| v.get("result").and_then(Value::as_str).map(String::from));
    if let Some(out) = context_output(&input, &repos, repo_of, pointer) {
        println!("{out}");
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

    #[test]
    fn the_session_pointer_goes_only_to_repositories_that_asked() {
        let on = vec!["/w/shop".to_string()];
        let repo_of = |cwd: &std::path::Path| cwd.to_string_lossy().strip_suffix("/src").map(String::from).or_else(|| Some(cwd.to_string_lossy().into_owned()));
        let start = r#"{"hook_event_name":"SessionStart","source":"startup","cwd":"/w/shop/src"}"#;
        let out = context_output(start, &on, repo_of, |_| Some("Threadline knows 3 rule files.".into())).expect("prints");
        assert_eq!(out["hookSpecificOutput"]["hookEventName"], "SessionStart");
        assert_eq!(out["hookSpecificOutput"]["additionalContext"], "Threadline knows 3 rule files.");
        let fallback = context_output(start, &on, repo_of, |_| None).expect("prints");
        assert!(fallback["hookSpecificOutput"]["additionalContext"].as_str().is_some_and(|t| t.contains("threadline context") && t.len() < 400));
        assert!(context_output(r#"{"source":"startup","cwd":"/w/other"}"#, &on, repo_of, |_| None).is_none(), "a repository that didn't ask");
        assert!(context_output(r#"{"source":"resume","cwd":"/w/shop"}"#, &on, repo_of, |_| None).is_none(), "a resumed session already has it");
        assert!(context_output(start, &[], repo_of, |_| None).is_none());
    }
}
