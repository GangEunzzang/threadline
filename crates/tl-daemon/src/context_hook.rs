use crate::agent_hooks::{claude_dir, codex_dir, home, read, unreadable};
use indexmap::IndexMap;
use serde_json::value::RawValue;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use crate::hook_consent::{self, Change};
use tl_api::{AgentHook, ContextHook, HookPlan};
use tl_core::t;

/// The file `threadline context-hook` reads to learn which repositories asked for the pointer, without waking the service.
pub const LIST: &str = "context-hook.json";
const EVENT: &str = "SessionStart";
pub(crate) const MARK: &str = " context-hook ";

struct Target {
    id: &'static str,
    name: &'static str,
    config: fn(&Path) -> PathBuf,
    home: fn(&Path) -> PathBuf,
}

const TARGETS: &[Target] = &[
    Target { id: "claude_code", name: "Claude Code", config: |h| claude_dir(h).join("settings.json"), home: claude_dir },
    Target { id: "codex", name: "Codex", config: |h| codex_dir(h).join("hooks.json"), home: codex_dir },
];

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn is_ours(hook: &Value) -> bool {
    hook.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(MARK) && c.contains("threadline"))
}

fn command(cli: &Path, data_dir: &Path, agent: &str) -> String {
    format!("[ ! -x {cli} ] || THREADLINE_DATA_DIR={dir} {cli}{MARK}{agent} 2>/dev/null || true", cli = quote(&cli.to_string_lossy()), dir = quote(&data_dir.to_string_lossy()))
}

fn group(command: &str) -> Value {
    json!({ "hooks": [{ "type": "command", "command": command, "timeout": 5 }] })
}

type Raw = IndexMap<String, Box<RawValue>>;

/// A JSON value rebuilt only where it changes; the rest is written back as it was read.
#[derive(serde::Serialize)]
#[serde(untagged)]
enum Node {
    Map(IndexMap<String, Node>),
    List(Vec<Node>),
    Raw(Box<RawValue>),
    New(Value),
}

/// Whether the session-start event has exactly this command.
fn has(text: &str, command: &str) -> Result<bool, String> {
    if text.trim().is_empty() {
        return Ok(false);
    }
    let top: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let groups = top.get("hooks").and_then(|h| h.get(EVENT)).and_then(Value::as_array);
    Ok(groups.is_some_and(|groups| groups.iter().any(|g| g.get("hooks").and_then(Value::as_array).is_some_and(|hs| hs.iter().any(|h| h.get("command").and_then(Value::as_str) == Some(command))))))
}

/// Puts the session-start hook in, or takes it out (`None`); every other key, event and hook keeps its text.
fn merge(text: &str, command: Option<&str>) -> Result<String, String> {
    if let Some(c) = command
        && has(text, c).unwrap_or(false)
    {
        return Ok(text.to_string());
    }
    let top: Raw = if text.trim().is_empty() { Raw::new() } else { serde_json::from_str(text).map_err(|e| e.to_string())? };
    let events: Raw = match top.get("hooks") {
        Some(raw) => serde_json::from_str(raw.get()).map_err(|_| "hooks isn't an object".to_string())?,
        None if command.is_none() => return Ok(text.to_string()),
        None => Raw::new(),
    };
    let mut changed = false;
    let mut placed = false;
    let mut inner: IndexMap<String, Node> = IndexMap::new();
    for (event, raw) in events {
        if event != EVENT {
            inner.insert(event, Node::Raw(raw));
            continue;
        }
        let groups: Vec<Box<RawValue>> = serde_json::from_str(raw.get()).map_err(|_| format!("hooks.{event} isn't a list"))?;
        let mut kept: Vec<Node> = Vec::new();
        for g in groups {
            let mut v: Value = serde_json::from_str(g.get()).map_err(|e| e.to_string())?;
            let Some(hooks) = v.get_mut("hooks").and_then(Value::as_array_mut) else {
                kept.push(Node::Raw(g));
                continue;
            };
            let before = hooks.len();
            hooks.retain(|h| !is_ours(h));
            if hooks.len() == before {
                kept.push(Node::Raw(g));
                continue;
            }
            changed = true;
            if !hooks.is_empty() {
                kept.push(Node::New(v));
            }
        }
        if let Some(c) = command {
            kept.push(Node::New(group(c)));
            changed = true;
            placed = true;
        }
        if !kept.is_empty() {
            inner.insert(event, Node::List(kept));
        }
    }
    if let Some(c) = command
        && !placed
    {
        inner.insert(EVENT.to_string(), Node::List(vec![Node::New(group(c))]));
        changed = true;
    }
    if !changed {
        return Ok(text.to_string());
    }
    let mut out: IndexMap<String, Node> = top.into_iter().filter(|(k, _)| k != "hooks" || !inner.is_empty()).map(|(k, v)| (k, Node::Raw(v))).collect();
    if !inner.is_empty() {
        out.insert("hooks".into(), Node::Map(inner));
    }
    if out.is_empty() {
        return Ok(String::new());
    }
    let mut text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    text.push('\n');
    Ok(text)
}

fn listed(data_dir: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(data_dir.join(LIST)).unwrap_or_default();
    serde_json::from_str::<Value>(&text).ok().and_then(|v| v.get("repos").and_then(Value::as_array).map(|a| a.iter().filter_map(|r| r.as_str().map(String::from)).collect())).unwrap_or_default()
}

fn save(data_dir: &Path, repos: &[String]) -> Result<(), String> {
    let file = data_dir.join(LIST);
    std::fs::write(&file, format!("{}\n", json!({ "repos": repos }))).map_err(|e| format!("{}: {e}", file.display()))
}

pub fn status(data_dir: &Path, repo: &str) -> ContextHook {
    let cli = crate::cli::bundled();
    let on = listed(data_dir).iter().any(|r| r == repo);
    let agents = match home() {
        Some(home) => TARGETS
            .iter()
            .map(|a| {
                let config = (a.config)(&home);
                let (installed, error) = match (read(&config), cli.as_deref()) {
                    (Ok(text), Some(cli)) => match has(&text, &command(cli, data_dir, a.id)) {
                        Ok(i) => (i, None),
                        Err(e) => (false, Some(unreadable(&config, &e))),
                    },
                    (Ok(_), None) => (false, None),
                    (Err(e), _) => (false, Some(e)),
                };
                AgentHook { agent: a.id.into(), name: a.name.into(), found: (a.home)(&home).is_dir() || config.is_file(), installed, anywhere: true, config: config.to_string_lossy().into_owned(), untrusted: false, outdated: false, error }
            })
            .collect(),
        None => Vec::new(),
    };
    ContextHook { on, ready: cli.is_some(), agents }
}

fn changes(data_dir: &Path, repos: &[String]) -> Result<Vec<Change>, String> {
    let cli = crate::cli::bundled();
    let home = home().ok_or("HOME isn't set.")?;
    let mut out = Vec::new();
    for a in TARGETS {
        let config = (a.config)(&home);
        let present = (a.home)(&home).is_dir() || config.is_file();
        if repos.is_empty() && !config.is_file() || !repos.is_empty() && !present {
            continue;
        }
        let before = read(&config)?;
        let wanted = cli.as_deref().filter(|_| !repos.is_empty()).map(|cli| command(cli, data_dir, a.id));
        let after = merge(&before, wanted.as_deref()).map_err(|e| unreadable(&config, &e))?;
        out.push(Change { agent: a.id, name: a.name, path: config, before, after });
    }
    Ok(out)
}

fn with(data_dir: &Path, repo: &str, on: bool) -> Vec<String> {
    let mut repos = listed(data_dir);
    repos.retain(|r| r != repo);
    if on {
        repos.push(repo.to_string());
    }
    repos
}

/// What turning the pointer on for this repository would write into the agents' settings.
pub fn plan(data_dir: &Path, repo: &str) -> Result<HookPlan, String> {
    Ok(hook_consent::plan(data_dir, &changes(data_dir, &with(data_dir, repo, true))?))
}

/// Turns the pointer on or off for one repository. The agents' session-start hook goes in with the first repository and out with the last; other hooks stay as they are.
pub fn set(data_dir: &Path, repo: &str, on: bool, consent: Option<&str>) -> Result<ContextHook, String> {
    if on && crate::cli::bundled().is_none() {
        return Err(t!("This copy of Threadline has no command-line tool for the hook to call.", "이 Threadline에는 훅이 부를 명령줄 도구가 없어요."));
    }
    let repos = with(data_dir, repo, on);
    hook_consent::apply(data_dir, changes(data_dir, &repos)?, consent)?;
    save(data_dir, &repos)?;
    crate::agent_hooks::trust_agreed(consent);
    Ok(status(data_dir, repo))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHERS: &str = r#"{
  "model": "opus",
  "hooks": {
    "SessionStart": [
      { "hooks": [ { "type": "command", "command": "/bin/sh \"$HOME/.orca/agent-hooks/claude-hook.sh\"" } ] }
    ],
    "Stop": [ { "hooks": [ { "type": "command", "command": "[ -z \"${THREADLINE_AGENT_HOOK:-}\" ] || \"$THREADLINE_AGENT_HOOK\" agent-hook claude_code >/dev/null 2>&1 || true", "timeout": 5, "async": true } ] } ]
  }
}
"#;

    fn ours() -> String {
        command(Path::new("/Applications/Threadline.app/Contents/MacOS/threadline"), Path::new("/Users/me/Library/Application Support/dev.threadline"), "claude_code")
    }

    #[test]
    fn goes_in_next_to_other_hooks_and_comes_out_alone() {
        let on = merge(OTHERS, Some(&ours())).expect("installs");
        assert!(has(&on, &ours()).expect("reads"));
        let v: Value = serde_json::from_str(&on).expect("json");
        assert_eq!(v["hooks"]["SessionStart"].as_array().map(Vec::len), Some(2), "next to Orca's");
        assert!(on.contains("claude-hook.sh") && on.contains("agent-hook claude_code"), "the terminal status hooks stay: {on}");
        assert_eq!(v["hooks"]["Stop"].as_array().map(Vec::len), Some(1));
        assert_eq!(merge(&on, Some(&ours())).expect("again"), on, "twice changes nothing");
        let off = merge(&on, None).expect("removes");
        let (a, b): (Value, Value) = (serde_json::from_str(&off).expect("json"), serde_json::from_str(OTHERS).expect("json"));
        assert_eq!(a, b, "{off}");
    }

    #[test]
    fn a_moved_app_replaces_its_old_hook() {
        let old = command(Path::new("/old/threadline"), Path::new("/d"), "claude_code");
        let on = merge("", Some(&old)).expect("installs");
        assert!(!has(&on, &ours()).expect("reads"));
        let moved = merge(&on, Some(&ours())).expect("replaces");
        let v: Value = serde_json::from_str(&moved).expect("json");
        assert_eq!(v["hooks"]["SessionStart"].as_array().map(Vec::len), Some(1));
        assert!(has(&moved, &ours()).expect("reads") && !moved.contains("/old/threadline"));
        assert_eq!(merge(&moved, None).expect("removes"), "");
    }

    #[test]
    fn the_command_is_quiet_when_the_app_is_gone() {
        let command = command(Path::new("/nowhere/thread'line"), Path::new("/d"), "codex");
        let out = std::process::Command::new("/bin/sh").arg("-c").arg(&command).output().expect("runs");
        assert!(out.status.success() && out.stdout.is_empty() && out.stderr.is_empty(), "{command}");
    }
}
