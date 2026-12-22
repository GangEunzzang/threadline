use indexmap::IndexMap;
use serde_json::value::RawValue;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use crate::hook_consent::{self, Change};
use tl_api::{AgentHook, AgentHooks, HookPlan};
use tl_core::t;

/// The variable Threadline sets in its own terminals; every hook it installs names it, which is how they're told apart.
pub const ENV: &str = "THREADLINE_AGENT_HOOK";

struct HookAgent {
    id: &'static str,
    name: &'static str,
    config: fn(&Path) -> PathBuf,
    home: fn(&Path) -> PathBuf,
    events: &'static [&'static str],
    /// Claude Code can run a hook without waiting for it.
    detached: bool,
}

pub(crate) fn claude_dir(home: &Path) -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".claude"))
}

pub(crate) fn codex_dir(home: &Path) -> PathBuf {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".codex"))
}

const AGENTS: &[HookAgent] = &[
    HookAgent {
        id: "claude_code",
        name: "Claude Code",
        config: |h| claude_dir(h).join("settings.json"),
        home: claude_dir,
        events: &["UserPromptSubmit", "PostToolUse", "Notification", "Stop", "StopFailure", "SessionEnd"],
        detached: true,
    },
    HookAgent { id: "codex", name: "Codex", config: |h| codex_dir(h).join("hooks.json"), home: codex_dir, events: &["UserPromptSubmit", "PostToolUse", "PermissionRequest", "Stop"], detached: false },
];

/// Inside a Threadline terminal the variable names the tool; elsewhere `bin` is called, which only reports for repositories that are collected.
fn command(agent: &str, bin: Option<&Path>) -> String {
    let bin = bin.map(|b| b.to_string_lossy().into_owned()).filter(|b| !b.contains(['"', '$', '`', '\\', '}', '\n']));
    match bin {
        Some(bin) => format!("\"${{{ENV}:-{bin}}}\" agent-hook {agent} >/dev/null 2>&1 || true"),
        None => format!("[ -z \"${{{ENV}:-}}\" ] || \"${ENV}\" agent-hook {agent} >/dev/null 2>&1 || true"),
    }
}

/// No matcher: both agents then run it for every tool, and Codex reads a matcher as a regex, where `*` alone is invalid.
fn group(a: &HookAgent, bin: Option<&Path>) -> Value {
    let mut hook = json!({ "type": "command", "command": command(a.id, bin), "timeout": 5 });
    if a.detached {
        hook["async"] = json!(true);
    }
    json!({ "hooks": [hook] })
}

pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn status() -> AgentHooks {
    let ready = crate::cli::bundled().is_some();
    let Some(home) = home() else { return AgentHooks { ready, agents: Vec::new() } };
    AgentHooks { ready, agents: AGENTS.iter().map(|a| view(a, &home)).collect() }
}

fn view(a: &HookAgent, home: &Path) -> AgentHook {
    let config = (a.config)(home);
    let bin = crate::cli::bundled();
    let (installed, anywhere, error) = match read(&config) {
        Ok(text) => match (installed(&text, a, None), installed(&text, a, bin.as_deref().map(Some))) {
            (Ok(i), Ok(w)) => (i, w && bin.is_some(), None),
            (Err(e), _) | (_, Err(e)) => (false, false, Some(unreadable(&config, &e))),
        },
        Err(e) => (false, false, Some(e)),
    };
    AgentHook { agent: a.id.into(), name: a.name.into(), found: (a.home)(home).is_dir() || config.is_file(), installed, anywhere, config: config.to_string_lossy().into_owned(), error }
}

fn chosen(agents: Option<&[String]>) -> Result<Vec<&'static HookAgent>, String> {
    match agents {
        None => Ok(AGENTS.iter().collect()),
        Some(ids) => ids.iter().map(|id| AGENTS.iter().find(|a| a.id == id).ok_or_else(|| t!("Threadline has no hooks for {id}.", "{id}용 훅은 없어요.", id = id))).collect(),
    }
}

/// What installing would change in the settings of every chosen agent that's on this Mac; others' hooks stay as they are.
fn changes(agents: Option<&[String]>) -> Result<Vec<Change>, String> {
    let Some(bin) = crate::cli::bundled() else {
        return Err(t!("This copy of Threadline has no command-line tool for the hooks to call.", "이 Threadline에는 훅이 부를 명령줄 도구가 없어요."));
    };
    let home = home().ok_or("HOME isn't set.")?;
    let explicit = agents.is_some();
    let mut out = Vec::new();
    for a in chosen(agents)? {
        let config = (a.config)(&home);
        if !explicit && !((a.home)(&home).is_dir() || config.is_file()) {
            continue;
        }
        let before = read(&config)?;
        let after = set(&before, a, Some(&bin)).map_err(|e| unreadable(&config, &e))?;
        out.push(Change { agent: a.id, name: a.name, path: config, before, after });
    }
    Ok(out)
}

pub fn plan(data_dir: &Path, agents: Option<&[String]>) -> Result<HookPlan, String> {
    Ok(hook_consent::plan(data_dir, &changes(agents)?))
}

/// True when installing would add hooks the person hasn't agreed to.
pub fn asks(data_dir: &Path, agents: Option<&[String]>) -> Result<bool, String> {
    Ok(!hook_consent::agreed_to(data_dir, &changes(agents)?))
}

pub fn install(data_dir: &Path, agents: Option<&[String]>, consent: Option<&str>) -> Result<AgentHooks, String> {
    hook_consent::apply(data_dir, changes(agents)?, consent)?;
    Ok(status())
}

pub fn uninstall(agents: Option<&[String]>) -> Result<AgentHooks, String> {
    let home = home().ok_or("HOME isn't set.")?;
    for a in chosen(agents)? {
        let config = (a.config)(&home);
        if !config.is_file() {
            continue;
        }
        let text = read(&config)?;
        let out = set(&text, a, None).map_err(|e| unreadable(&config, &e))?;
        write(&config, &text, &out)?;
    }
    Ok(status())
}

pub(crate) fn read(path: &Path) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub(crate) fn unreadable(path: &Path, e: &str) -> String {
    t!("Couldn't read {path}: {e}. Threadline won't change it.", "{path}를 읽지 못했어요: {e}. 바꾸지 않아요.", path = path.display(), e = e)
}

pub(crate) fn write(path: &Path, before: &str, after: &str) -> Result<(), String> {
    if before == after {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = path.with_extension(format!("threadline-{}", std::process::id()));
    std::fs::write(&tmp, after).map_err(|e| format!("{}: {e}", tmp.display()))?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

fn is_ours(hook: &Value) -> bool {
    hook.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(ENV))
}

/// Whether every event has one of Threadline's hooks; with `exact`, whether it is the one that calls that tool (or needs a Threadline terminal, for `Some(None)`).
fn installed(text: &str, a: &HookAgent, exact: Option<Option<&Path>>) -> Result<bool, String> {
    if text.trim().is_empty() {
        return Ok(false);
    }
    let top: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let want = exact.map(|bin| command(a.id, bin));
    let ours = |h: &Value| match &want {
        Some(want) => h.get("command").and_then(Value::as_str) == Some(want.as_str()),
        None => is_ours(h) && h.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(&format!("agent-hook {}", a.id))),
    };
    Ok(a.events.iter().all(|event| {
        top.get("hooks").and_then(|h| h.get(*event)).and_then(Value::as_array).is_some_and(|groups| groups.iter().any(|g| g.get("hooks").and_then(Value::as_array).is_some_and(|hs| hs.iter().any(&ours))))
    }))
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

/// Takes Threadline's hooks out of one event's groups; `None` when there were none.
fn without_ours(groups: &[Box<RawValue>]) -> Result<Option<Vec<Node>>, String> {
    let mut changed = false;
    let mut out = Vec::new();
    for raw in groups {
        let mut g: Value = serde_json::from_str(raw.get()).map_err(|e| e.to_string())?;
        let Some(hooks) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
            out.push(Node::Raw(raw.clone()));
            continue;
        };
        let before = hooks.len();
        hooks.retain(|h| !is_ours(h));
        if hooks.len() == before {
            out.push(Node::Raw(raw.clone()));
            continue;
        }
        changed = true;
        if !hooks.is_empty() {
            out.push(Node::New(g));
        }
    }
    Ok(changed.then_some(out))
}

/// Puts this agent's hooks in, calling `bin`, or takes them out (`None`); every other key, event and hook keeps its text.
fn set(text: &str, a: &HookAgent, bin: Option<&Path>) -> Result<String, String> {
    let on = bin.is_some();
    if on && installed(text, a, Some(bin)).unwrap_or(false) {
        return Ok(text.to_string());
    }
    let top: Raw = if text.trim().is_empty() { Raw::new() } else { serde_json::from_str(text).map_err(|e| e.to_string())? };
    let events: Raw = match top.get("hooks") {
        Some(raw) => serde_json::from_str(raw.get()).map_err(|_| "hooks isn't an object".to_string())?,
        None if !on => return Ok(text.to_string()),
        None => Raw::new(),
    };
    let mut changed = false;
    let mut inner: IndexMap<String, Node> = IndexMap::new();
    for (event, raw) in events {
        let groups: Vec<Box<RawValue>> = serde_json::from_str(raw.get()).map_err(|_| format!("hooks.{event} isn't a list"))?;
        let mut kept = match without_ours(&groups)? {
            Some(kept) => {
                changed = true;
                kept
            }
            None if on && a.events.contains(&event.as_str()) => groups.into_iter().map(Node::Raw).collect(),
            None => {
                inner.insert(event, Node::Raw(raw));
                continue;
            }
        };
        if on && a.events.contains(&event.as_str()) {
            kept.push(Node::New(group(a, bin)));
            changed = true;
        }
        if !kept.is_empty() {
            inner.insert(event, Node::List(kept));
        }
    }
    if on {
        for event in a.events {
            if !inner.contains_key(*event) {
                inner.insert(event.to_string(), Node::List(vec![Node::New(group(a, bin))]));
                changed = true;
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    const BIN: &str = "/Applications/Threadline.app/Contents/MacOS/threadline";

    fn bin() -> Option<&'static Path> {
        Some(Path::new(BIN))
    }

    fn claude() -> &'static HookAgent {
        &AGENTS[0]
    }

    fn codex() -> &'static HookAgent {
        &AGENTS[1]
    }

    const OTHERS: &str = r#"{
  "model": "opus",
  "hooks": {
    "Stop": [
      { "hooks": [ { "type": "command", "command": "/bin/sh \"$HOME/.orca/agent-hooks/claude-hook.sh\"" } ] }
    ],
    "PreToolUse": [ { "matcher": "Bash", "hooks": [ { "type": "command", "command": "my-guard" } ] } ]
  },
  "permissions": { "allow": [] }
}
"#;

    #[test]
    fn install_keeps_other_tools_hooks_and_is_idempotent() {
        let once = set(OTHERS, claude(), bin()).expect("installs");
        assert!(installed(&once, claude(), None).expect("reads"));
        assert!(once.contains("claude-hook.sh") && once.contains("my-guard"), "{once}");
        assert!(once.contains(r#"{ "matcher": "Bash", "hooks": [ { "type": "command", "command": "my-guard" } ] }"#), "untouched events keep their text: {once}");
        let v: Value = serde_json::from_str(&once).expect("json");
        assert_eq!(v["hooks"]["Stop"].as_array().map(Vec::len), Some(2), "ours goes next to Orca's");
        assert!(v["hooks"]["PostToolUse"][0].get("matcher").is_none());
        assert_eq!(v["hooks"]["Stop"][1]["hooks"][0]["async"], true);
        let keys: Vec<String> = serde_json::from_str::<Raw>(&once).expect("json").keys().cloned().collect();
        assert_eq!(keys, ["model", "hooks", "permissions"]);
        assert_eq!(set(&once, claude(), bin()).expect("again"), once, "installing twice changes nothing");
    }

    #[test]
    fn uninstall_removes_only_ours() {
        let on = set(OTHERS, claude(), bin()).expect("installs");
        let off = set(&on, claude(), None).expect("removes");
        let (a, b): (Value, Value) = (serde_json::from_str(&off).expect("json"), serde_json::from_str(OTHERS).expect("json"));
        assert_eq!(a, b, "{off}");
        assert!(!off.contains(ENV));
        assert_eq!(set(OTHERS, claude(), None).expect("nothing to remove"), OTHERS);
        assert!(!installed(&off, claude(), None).expect("reads"));
    }

    #[test]
    fn a_hook_group_shared_with_someone_else_keeps_their_hook() {
        let mixed = format!(r#"{{"hooks":{{"Stop":[{{"hooks":[{{"type":"command","command":"theirs"}},{{"type":"command","command":"{}"}}]}}]}}}}"#, command("claude_code", bin()).replace('"', "\\\""));
        let off = set(&mixed, claude(), None).expect("removes");
        let v: Value = serde_json::from_str(&off).expect("json");
        assert_eq!(v["hooks"]["Stop"][0]["hooks"], json!([{ "type": "command", "command": "theirs" }]));
    }

    #[test]
    fn codex_gets_a_new_file_and_it_goes_away_again() {
        let on = set("", codex(), bin()).expect("installs");
        let v: Value = serde_json::from_str(&on).expect("json");
        assert!(v["hooks"]["PermissionRequest"][0]["hooks"][0]["command"].as_str().is_some_and(|c| c.contains("agent-hook codex")));
        assert!(v["hooks"]["Stop"][0]["hooks"][0].get("async").is_none());
        assert_eq!(set(&on, codex(), None).expect("removes"), "");
        let empty = "{\"hooks\": {}}\n";
        assert!(installed(&set(empty, codex(), bin()).expect("installs"), codex(), None).expect("reads"));
    }

    #[test]
    fn broken_settings_are_left_alone() {
        assert!(set("{ not json", claude(), bin()).is_err());
        assert!(set("{\"hooks\": []}", claude(), bin()).is_err());
        assert!(set("{\"hooks\": {\"Stop\": {}}}", claude(), bin()).is_err());
    }

    #[test]
    fn the_hook_does_nothing_outside_threadline() {
        for bin in [None, Some(Path::new("/nowhere/threadline"))] {
            let out = std::process::Command::new("/bin/sh").arg("-c").arg(command("claude_code", bin)).env_remove(ENV).output().expect("runs");
            assert!(out.status.success() && out.stdout.is_empty() && out.stderr.is_empty(), "{bin:?}");
        }
    }

    #[test]
    fn hooks_from_before_are_replaced_by_ones_that_reach_outside_sessions() {
        let old = set(OTHERS, claude(), bin()).expect("installs").replace(&command("claude_code", bin()).replace('"', "\\\""), &command("claude_code", None).replace('"', "\\\""));
        assert!(installed(&old, claude(), None).expect("reads"), "still counts as on for Threadline's own terminals");
        assert!(!installed(&old, claude(), Some(bin())).expect("reads"));
        let new = set(&old, claude(), bin()).expect("upgrades");
        assert!(installed(&new, claude(), Some(bin())).expect("reads"));
        let v: Value = serde_json::from_str(&new).expect("json");
        assert_eq!(v["hooks"]["Stop"].as_array().map(Vec::len), Some(2), "one of ours next to Orca's, not two");
        assert!(new.contains(&format!("${{{ENV}:-{BIN}}}")) && new.contains("claude-hook.sh"));
        assert_eq!(command("codex", Some(Path::new("/a\"b/threadline"))), command("codex", None), "a path the shell could misread isn't written");
    }

    /// Events no recording under `crates/tl-testkit/transcripts` holds yet; take one out when a recording gets it.
    const UNRECORDED: &[(&str, &str)] = &[("claude_code", "StopFailure"), ("codex", "PermissionRequest")];

    #[test]
    fn every_event_threadline_hooks_is_one_the_cli_really_sends() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tl-testkit/transcripts");
        for a in AGENTS {
            let mut sent = std::collections::BTreeSet::new();
            for version in std::fs::read_dir(root.join(a.id)).expect("recordings").flatten() {
                for scenario in std::fs::read_dir(version.path()).into_iter().flatten().flatten() {
                    let hooks = std::fs::read_to_string(scenario.path().join("hooks.jsonl")).unwrap_or_default();
                    sent.extend(hooks.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| v["hook_event_name"].as_str().map(str::to_string)));
                }
            }
            for event in a.events {
                let waived = UNRECORDED.contains(&(a.id, event));
                assert!(sent.contains(*event) || waived, "{} never sent `{event}` in any recording: a renamed event would leave the terminal status stuck", a.name);
                assert!(!(sent.contains(*event) && waived), "{} `{event}` is recorded now; take it off UNRECORDED", a.name);
            }
        }
    }
}
