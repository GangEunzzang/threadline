mod browser;
mod device;
mod session;
mod terminal;
mod tools;

use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub use session::Session;

const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
const GUIDE_URI: &str = "threadline://guide";

pub const INSTRUCTIONS: &str = "Threadline is a desktop app that runs coding agents on features, each in its own git worktree and branch. \
Use these tools to drive it: all_work to see what's going on, create_feature to start one from a sentence, then get_feature, \
answer_spec_question / edit_spec / approve_spec, optionally draft_designs and pick_design, send_message to build, wait_for until it settles, \
get_changes / get_diff / run_checks / run_map to verify, and ship (confirm: true) to open a pull request. \
Every tool takes `repo` (a path or a name from list_repos); it defaults to the repository the client runs in. \
Features are named FEAT-n. Read the guide resource (threadline://guide) or call the guide tool for the full manual.";

/// Serves MCP over stdin and stdout, one JSON-RPC message per line, until stdin closes.
pub fn serve() -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut session = Session::default();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let out: Vec<Value> = batch.iter().filter_map(|m| handle(&mut session, m)).collect();
                (!out.is_empty()).then_some(Value::Array(out))
            }
            Ok(msg) => handle(&mut session, &msg),
            Err(e) => Some(error(Value::Null, -32700, &format!("Parse error: {e}"))),
        };
        if let Some(reply) = reply {
            writeln!(stdout, "{reply}").map_err(|e| e.to_string())?;
            stdout.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// The reply to one message; none for notifications and replies.
pub fn handle(session: &mut Session, msg: &Value) -> Option<Value> {
    let method = msg.get("method").and_then(Value::as_str)?;
    let id = msg.get("id").cloned()?;
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(initialize(&params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::list() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match tools::find(name) {
                Some(tool) => Ok(tools::call(session, tool, &args)),
                None => Err((-32602, format!("Unknown tool: {name}"))),
            }
        }
        "resources/list" => Ok(json!({ "resources": [{ "uri": GUIDE_URI, "name": "guide", "title": "Threadline operating manual", "description": "How to drive Threadline: the workflow, every tool and command, examples and errors.", "mimeType": "text/markdown" }] })),
        "resources/templates/list" => Ok(json!({ "resourceTemplates": [] })),
        "resources/read" => match params.get("uri").and_then(Value::as_str) {
            Some(GUIDE_URI) => Ok(json!({ "contents": [{ "uri": GUIDE_URI, "mimeType": "text/markdown", "text": tl_core::orchestration::AGENT_GUIDE }] })),
            other => Err((-32002, format!("Unknown resource: {}", other.unwrap_or("")))),
        },
        "prompts/list" => Ok(json!({ "prompts": prompts() })),
        "prompts/get" => prompt(&params),
        "logging/setLevel" => Ok(json!({})),
        _ => Err((-32601, format!("Method not found: {method}"))),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error(id, code, &message),
    })
}

fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(VERSIONS[0]);
    let version = VERSIONS.iter().find(|v| **v == asked).copied().unwrap_or(VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false }, "resources": { "listChanged": false, "subscribe": false }, "prompts": { "listChanged": false }, "logging": {} },
        "serverInfo": { "name": "threadline", "title": "Threadline", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

fn prompts() -> Value {
    json!([
        {
            "name": "build_feature",
            "title": "Build a feature with Threadline",
            "description": "Start a feature from one line and take it through spec, build, checks and a pull request.",
            "arguments": [{ "name": "description", "description": "What to build, in a sentence", "required": true }, { "name": "repo", "description": "Repository path or name", "required": false }],
        },
        {
            "name": "check_and_ship",
            "title": "Check and ship a feature",
            "description": "Review a feature's changes, run its checks and the map, then open a pull request.",
            "arguments": [{ "name": "id", "description": "The feature, like FEAT-3", "required": true }, { "name": "repo", "description": "Repository path or name", "required": false }],
        },
    ])
}

fn prompt(params: &Value) -> Result<Value, (i64, String)> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
    let arg = |k: &str| params.pointer(&format!("/arguments/{k}")).and_then(Value::as_str).unwrap_or_default().to_string();
    let repo = match arg("repo") {
        r if r.is_empty() => String::new(),
        r => format!(" Pass repo: \"{r}\" to every tool."),
    };
    let text = match name {
        "build_feature" => format!(
            "Use the Threadline tools to build this: {}\n\n1. create_feature with that description.{repo}\n2. get_feature: read the drafted spec. Answer its open questions with answer_spec_question (ask me when you can't decide), fix what's wrong with edit_spec, then approve_spec.\n3. send_message with what to build. Then wait_for until it settles; if it asks something, answer with reply_to_agent or ask me.\n4. get_changes and get_diff to review; run_checks; run_map for the screens it touched.\n5. Tell me what changed and how it was checked. Ship only when I say so (ship with confirm: true).",
            arg("description")
        ),
        "check_and_ship" => format!(
            "Check {} with the Threadline tools and get it ready to ship.{repo}\n\n1. get_feature and get_changes: what changed and why.\n2. get_diff: review it; send_message with fixes if something is wrong, then wait_for.\n3. run_checks and run_map; read map_results and fix failures the same way.\n4. When everything passes, summarise and ask me before calling ship with confirm: true.",
            arg("id")
        ),
        other => return Err((-32602, format!("Unknown prompt: {other}"))),
    };
    Ok(json!({ "description": name, "messages": [{ "role": "user", "content": { "type": "text", "text": text } }] }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(session: &mut Session, method: &str, params: Value) -> Value {
        handle(session, &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).expect("a reply")
    }

    #[test]
    fn initializes_and_lists_without_a_service() {
        let mut s = Session::default();
        let init = ask(&mut s, "initialize", json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }));
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(init["result"]["serverInfo"]["name"], "threadline");
        assert!(init["result"]["instructions"].as_str().is_some_and(|i| i.contains("create_feature")));
        let newer = ask(&mut s, "initialize", json!({ "protocolVersion": "2099-01-01" }));
        assert_eq!(newer["result"]["protocolVersion"], VERSIONS[0]);
        assert!(handle(&mut s, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = ask(&mut s, "tools/list", json!({}));
        let tools = list["result"]["tools"].as_array().expect("tools");
        assert!(tools.len() >= 20);
        for t in tools {
            assert!(t["description"].as_str().is_some_and(|d| d.len() > 40), "{} needs a description", t["name"]);
            assert_eq!(t["inputSchema"]["type"], "object");
        }
        let guide = ask(&mut s, "resources/read", json!({ "uri": GUIDE_URI }));
        assert!(guide["result"]["contents"][0]["text"].as_str().is_some_and(|t| t.contains("threadline")));
        let p = ask(&mut s, "prompts/get", json!({ "name": "build_feature", "arguments": { "description": "Dark mode" } }));
        assert!(p["result"]["messages"][0]["content"]["text"].as_str().is_some_and(|t| t.contains("Dark mode")));
        assert_eq!(ask(&mut s, "nope", json!({}))["error"]["code"], -32601);
        assert_eq!(ask(&mut s, "tools/call", json!({ "name": "nope" }))["error"]["code"], -32602);
    }

    #[test]
    fn destructive_tools_need_confirm() {
        let mut s = Session::default();
        let r = ask(&mut s, "tools/call", json!({ "name": "ship", "arguments": { "repo": "/nowhere", "id": "FEAT-1" } }));
        assert_eq!(r["result"]["isError"], true);
        assert_eq!(r["result"]["structuredContent"]["error"]["code"], "needs_confirm");
        let m = ask(&mut s, "tools/call", json!({ "name": "merge_pr", "arguments": { "id": "FEAT-1", "confirm": false } }));
        assert_eq!(m["result"]["structuredContent"]["error"]["code"], "needs_confirm");
    }
}
