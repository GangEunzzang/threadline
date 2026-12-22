//! `threadline tools`: every agent's MCP servers and skills, read-only; and `mcp-env`, the launcher that hands a server its Keychain values.

use serde_json::Value;
use std::process::ExitCode;

fn agent_name(hub: &Value, id: &str) -> String {
    hub["agents"].as_array().into_iter().flatten().find(|a| a["id"] == id).and_then(|a| a["name"].as_str()).unwrap_or(id).to_string()
}

pub fn servers_text(hub: &Value) -> String {
    let servers: Vec<&Value> = hub["servers"].as_array().into_iter().flatten().collect();
    if servers.is_empty() {
        return "No MCP servers in any agent's settings.".into();
    }
    let mut out = vec!["MCP servers".to_string()];
    for s in servers {
        let what = match s["url"].as_str() {
            Some(u) => u.to_string(),
            None => std::iter::once(s["command"].as_str().unwrap_or("")).chain(s["args"].as_array().into_iter().flatten().filter_map(Value::as_str)).collect::<Vec<_>>().join(" "),
        };
        let agents: Vec<String> = s["agents"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|a| agent_name(hub, a)).collect();
        let scope = if s["scope"] == "project" { " (this repository)" } else { "" };
        let secrets = s["secrets"].as_array().map(Vec::len).unwrap_or(0);
        let note = if secrets > 0 { format!(" · {secrets} in Keychain") } else { String::new() };
        out.push(format!("  {}{scope} — {}{note}\n    {what}", s["name"].as_str().unwrap_or(""), agents.join(", ")));
    }
    out.join("\n")
}

pub fn skills_text(hub: &Value) -> String {
    let skills: Vec<&Value> = hub["skills"].as_array().into_iter().flatten().collect();
    if skills.is_empty() {
        return "No skills installed for Claude Code or Codex.".into();
    }
    let mut out = vec!["Skills".to_string()];
    for s in skills {
        let scope = if s["scope"] == "project" { "this repository" } else { "yours" };
        out.push(format!("  {} — {}, {scope}\n    {}", s["name"].as_str().unwrap_or(""), agent_name(hub, s["agent"].as_str().unwrap_or("")), s["description"].as_str().unwrap_or("")));
    }
    out.join("\n")
}

/// `threadline mcp-env --server <name> --keychain <service> [--data <dir>] --secret KEY … -- <command> <args…>`
pub fn launch(args: &[String]) -> ExitCode {
    use std::os::unix::process::CommandExt;
    let mut server = None;
    let mut service = None;
    let mut file_store = None;
    let mut keys = Vec::new();
    let mut it = args.iter();
    let mut rest = Vec::new();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--server" => server = it.next().cloned(),
            "--keychain" => service = it.next().cloned(),
            "--data" => file_store = it.next().map(|d| tl_keychain::FileStore::new(std::path::Path::new(d))),
            "--secret" => keys.extend(it.next().cloned()),
            "--" => {
                rest = it.cloned().collect();
                break;
            }
            _ => {}
        }
    }
    let (Some(server), Some(service), Some((cmd, cmd_args))) = (server, service, rest.split_first()) else {
        eprintln!("threadline mcp-env: usage: --server <name> --keychain <service> --secret KEY -- <command> [args]");
        return ExitCode::from(2);
    };
    let mut command = std::process::Command::new(cmd);
    command.args(cmd_args);
    for k in &keys {
        let account = format!("{server}/{k}");
        let value = match &file_store {
            Some(store) => store.get(&service, &account),
            None => tl_keychain::get(&service, &account),
        };
        match value {
            Some(v) => {
                command.env(k, v);
            }
            None => eprintln!("threadline mcp-env: {k} for {server} isn't in the Keychain; add it again in Threadline → Settings → Tools for agents."),
        }
    }
    let err = command.exec();
    eprintln!("threadline mcp-env: couldn't start {cmd}: {err}");
    ExitCode::from(127)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lists_servers_and_skills_by_agent() {
        let hub = json!({
            "agents": [{ "id": "claude_code", "name": "Claude Code" }, { "id": "codex", "name": "Codex" }],
            "servers": [{ "name": "docs", "scope": "user", "command": "npx", "args": ["-y", "@acme/docs-mcp"], "url": null, "agents": ["claude_code", "codex"], "secrets": ["API_TOKEN"] }],
            "skills": [{ "name": "pdf-tools", "agent": "codex", "scope": "user", "description": "Fill PDF forms" }]
        });
        let s = servers_text(&hub);
        assert!(s.contains("docs — Claude Code, Codex · 1 in Keychain") && s.contains("npx -y @acme/docs-mcp"), "{s}");
        assert!(skills_text(&hub).contains("pdf-tools — Codex, yours"));
        assert!(servers_text(&json!({})).starts_with("No MCP servers"));
    }
}
