use crate::agent_hooks::{claude_dir, codex_dir, has, home, merge, read, unreadable, write, HookSet};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tl_api::{AgentHook, ContextHook};
use tl_core::t;

/// The file `threadline context-hook` reads to learn which repositories asked for the pointer, without waking the service.
pub const LIST: &str = "context-hook.json";
const EVENT: &[&str] = &["SessionStart"];
const MARK: &str = " context-hook ";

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

fn hooks(cli: &Path, data_dir: &Path, agent: &str) -> HookSet<'static> {
    let command = format!("[ ! -x {cli} ] || THREADLINE_DATA_DIR={dir} {cli}{MARK}{agent} 2>/dev/null || true", cli = quote(&cli.to_string_lossy()), dir = quote(&data_dir.to_string_lossy()));
    HookSet { events: EVENT, group: json!({ "hooks": [{ "type": "command", "command": command, "timeout": 5 }] }), ours: is_ours }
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
    let agents = match (home(), cli.as_deref()) {
        (Some(home), cli) => TARGETS
            .iter()
            .map(|a| {
                let config = (a.config)(&home);
                let (installed, error) = match (read(&config), cli) {
                    (Ok(text), Some(cli)) => match has(&text, &hooks(cli, data_dir, a.id)) {
                        Ok(i) => (i, None),
                        Err(e) => (false, Some(unreadable(&config, &e))),
                    },
                    (Ok(_), None) => (false, None),
                    (Err(e), _) => (false, Some(e)),
                };
                AgentHook { agent: a.id.into(), name: a.name.into(), found: (a.home)(&home).is_dir() || config.is_file(), installed, config: config.to_string_lossy().into_owned(), error }
            })
            .collect(),
        (None, _) => Vec::new(),
    };
    ContextHook { on, ready: cli.is_some(), agents }
}

/// Turns the pointer on or off for one repository. The agents' session-start hook goes in with the first repository and out with the last; other hooks stay as they are.
pub fn set(data_dir: &Path, repo: &str, on: bool) -> Result<ContextHook, String> {
    let cli = crate::cli::bundled();
    if on && cli.is_none() {
        return Err(t!("This copy of Threadline has no command-line tool for the hook to call.", "이 Threadline에는 훅이 부를 명령줄 도구가 없어요."));
    }
    let mut repos = listed(data_dir);
    repos.retain(|r| r != repo);
    if on {
        repos.push(repo.to_string());
    }
    let home = home().ok_or("HOME isn't set.")?;
    for a in TARGETS {
        let config = (a.config)(&home);
        let present = (a.home)(&home).is_dir() || config.is_file();
        if repos.is_empty() && !config.is_file() || !repos.is_empty() && !present {
            continue;
        }
        let text = read(&config)?;
        let set = match cli.as_deref() {
            Some(cli) => hooks(cli, data_dir, a.id),
            None => HookSet { events: EVENT, group: json!({ "hooks": [] }), ours: is_ours },
        };
        let out = merge(&text, &set, !repos.is_empty()).map_err(|e| unreadable(&config, &e))?;
        if out.trim().is_empty() && config.is_file() {
            std::fs::remove_file(&config).map_err(|e| format!("{}: {e}", config.display()))?;
        } else {
            write(&config, &text, &out)?;
        }
    }
    save(data_dir, &repos)?;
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

    fn ours() -> HookSet<'static> {
        hooks(Path::new("/Applications/Threadline.app/Contents/MacOS/threadline"), Path::new("/Users/me/Library/Application Support/dev.threadline"), "claude_code")
    }

    #[test]
    fn goes_in_next_to_other_hooks_and_comes_out_alone() {
        let on = merge(OTHERS, &ours(), true).expect("installs");
        assert!(has(&on, &ours()).expect("reads"));
        let v: Value = serde_json::from_str(&on).expect("json");
        assert_eq!(v["hooks"]["SessionStart"].as_array().map(Vec::len), Some(2), "next to Orca's");
        assert!(on.contains("claude-hook.sh") && on.contains("agent-hook claude_code"), "the terminal status hooks stay: {on}");
        assert_eq!(v["hooks"]["Stop"].as_array().map(Vec::len), Some(1));
        assert_eq!(merge(&on, &ours(), true).expect("again"), on, "twice changes nothing");
        let off = merge(&on, &ours(), false).expect("removes");
        let (a, b): (Value, Value) = (serde_json::from_str(&off).expect("json"), serde_json::from_str(OTHERS).expect("json"));
        assert_eq!(a, b, "{off}");
    }

    #[test]
    fn a_moved_app_replaces_its_old_hook() {
        let old = hooks(Path::new("/old/threadline"), Path::new("/d"), "claude_code");
        let on = merge("", &old, true).expect("installs");
        assert!(!has(&on, &ours()).expect("reads"));
        let moved = merge(&on, &ours(), true).expect("replaces");
        let v: Value = serde_json::from_str(&moved).expect("json");
        assert_eq!(v["hooks"]["SessionStart"].as_array().map(Vec::len), Some(1));
        assert!(has(&moved, &ours()).expect("reads") && !moved.contains("/old/threadline"));
    }

    #[test]
    fn the_command_is_quiet_when_the_app_is_gone() {
        let set = hooks(Path::new("/nowhere/thread'line"), Path::new("/d"), "codex");
        let command = set.group["hooks"][0]["command"].as_str().expect("command").to_string();
        let out = std::process::Command::new("/bin/sh").arg("-c").arg(&command).output().expect("runs");
        assert!(out.status.success() && out.stdout.is_empty() && out.stderr.is_empty(), "{command}");
    }
}
