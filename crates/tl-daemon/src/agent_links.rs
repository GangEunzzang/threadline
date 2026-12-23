use indexmap::IndexMap;
use serde_json::value::RawValue;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tl_api::{AgentLink, AgentLinks};
use tl_core::t;

const NAME: &str = "threadline";
const MARK: &str = "<!-- Installed by Threadline. Settings → AI agents removes it. -->";

#[derive(Clone, Copy)]
pub(crate) enum Format {
    /// A JSON file with the servers under this key.
    Json { key: &'static str, typed: bool },
    /// Codex's config.toml, `[mcp_servers.<name>]`.
    Toml,
}

pub(crate) struct Client {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) format: Format,
    pub(crate) config: fn(&Path) -> PathBuf,
    /// Exists when the client is installed.
    pub(crate) home: fn(&Path) -> PathBuf,
    /// Where its skill goes, for clients that read skills.
    pub(crate) skill: Option<fn(&Path) -> PathBuf>,
}

pub(crate) fn claude_dir(home: &Path) -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".claude"))
}

pub(crate) fn codex_dir(home: &Path) -> PathBuf {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".codex"))
}

fn app_support(home: &Path) -> PathBuf {
    home.join("Library").join("Application Support")
}

pub(crate) const CLIENTS: &[Client] = &[
    Client {
        id: "claude_code",
        name: "Claude Code",
        format: Format::Json { key: "mcpServers", typed: true },
        config: |h| match std::env::var_os("CLAUDE_CONFIG_DIR") {
            Some(dir) => PathBuf::from(dir).join(".claude.json"),
            None => h.join(".claude.json"),
        },
        home: claude_dir,
        skill: Some(|h| claude_dir(h).join("skills").join(NAME).join("SKILL.md")),
    },
    Client { id: "codex", name: "Codex", format: Format::Toml, config: |h| codex_dir(h).join("config.toml"), home: codex_dir, skill: Some(|h| codex_dir(h).join("skills").join(NAME).join("SKILL.md")) },
    Client { id: "cursor", name: "Cursor", format: Format::Json { key: "mcpServers", typed: false }, config: |h| h.join(".cursor").join("mcp.json"), home: |h| h.join(".cursor"), skill: None },
    Client {
        id: "claude_desktop",
        name: "Claude Desktop",
        format: Format::Json { key: "mcpServers", typed: false },
        config: |h| app_support(h).join("Claude").join("claude_desktop_config.json"),
        home: |h| app_support(h).join("Claude"),
        skill: None,
    },
    Client { id: "vscode", name: "VS Code", format: Format::Json { key: "servers", typed: true }, config: |h| app_support(h).join("Code").join("User").join("mcp.json"), home: |h| app_support(h).join("Code").join("User"), skill: None },
    Client { id: "windsurf", name: "Windsurf", format: Format::Json { key: "mcpServers", typed: false }, config: |h| h.join(".codeium").join("windsurf").join("mcp_config.json"), home: |h| h.join(".codeium").join("windsurf"), skill: None },
    Client { id: "gemini", name: "Gemini CLI", format: Format::Json { key: "mcpServers", typed: false }, config: |h| h.join(".gemini").join("settings.json"), home: |h| h.join(".gemini"), skill: None },
];

/// The server entry as a client sees it.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    command: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
}

pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// What every client should run: the bundled command, pointed at this service's data when it isn't the default.
fn wanted(data_dir: &Path) -> Option<Entry> {
    let bin = crate::cli::bundled()?;
    let default = dirs::data_dir().map(|d| d.join("dev.threadline"));
    let env = if default.as_deref() == Some(data_dir) { Vec::new() } else { vec![("THREADLINE_DATA_DIR".to_string(), data_dir.to_string_lossy().into_owned())] };
    Some(Entry { command: bin.to_string_lossy().into_owned(), args: vec!["mcp".into()], env })
}

pub fn list(data_dir: &Path) -> AgentLinks {
    let want = wanted(data_dir);
    let Some(home) = home() else { return AgentLinks { command: want.map(|w| w.command), clients: Vec::new() } };
    let clients = CLIENTS.iter().map(|c| link(c, &home, want.as_ref())).collect();
    AgentLinks { command: want.map(|w| w.command), clients }
}

fn link(c: &Client, home: &Path, want: Option<&Entry>) -> AgentLink {
    let config = (c.config)(home);
    let found = (c.home)(home).is_dir() || config.is_file();
    let read = read_entry(c.format, &config);
    let (entry, error) = match read {
        Ok(e) => (e, None),
        Err(e) => (None, Some(e)),
    };
    let skill = c.skill.map(|s| s(home));
    AgentLink {
        id: c.id.to_string(),
        name: c.name.to_string(),
        found,
        connected: entry.is_some(),
        current: entry.is_some() && entry.as_ref() == want,
        config: config.to_string_lossy().into_owned(),
        guide_installed: skill.as_deref().is_some_and(ours),
        guide: skill.map(|s| s.to_string_lossy().into_owned()),
        error,
    }
}

fn client(id: &str) -> Result<&'static Client, String> {
    CLIENTS.iter().find(|c| c.id == id).ok_or_else(|| t!("Threadline doesn't know the agent {id}.", "Threadline이 모르는 에이전트예요: {id}", id = id))
}

pub fn connect(data_dir: &Path, id: &str) -> Result<AgentLinks, String> {
    let c = client(id)?;
    let want = wanted(data_dir).ok_or_else(|| t!("This copy of Threadline has no command-line tool.", "이 Threadline에는 명령줄 도구가 없어요."))?;
    let home = home().ok_or("HOME isn't set.")?;
    let config = (c.config)(&home);
    edit(c.format, &config, Some(&want))?;
    if let Some(skill) = c.skill.map(|s| s(&home)) {
        write_skill(&skill, &want.command)?;
    }
    Ok(list(data_dir))
}

pub fn disconnect(data_dir: &Path, id: &str) -> Result<AgentLinks, String> {
    let c = client(id)?;
    let home = home().ok_or("HOME isn't set.")?;
    let config = (c.config)(&home);
    if config.is_file() {
        edit(c.format, &config, None)?;
    }
    if let Some(skill) = c.skill.map(|s| s(&home))
        && ours(&skill)
    {
        std::fs::remove_file(&skill).map_err(|e| e.to_string())?;
        if let Some(dir) = skill.parent() {
            let _ = std::fs::remove_dir(dir);
        }
    }
    Ok(list(data_dir))
}

fn ours(skill: &Path) -> bool {
    std::fs::read_to_string(skill).is_ok_and(|s| s.contains(MARK))
}

pub fn skill_text(command: &str) -> String {
    format!(
        "---\nname: threadline\ndescription: Drive the Threadline app on this Mac — start features from a sentence, settle their specs, build them with agents in their own branches, check them and open pull requests. Use when the person mentions Threadline, a feature id like FEAT-3, or wants work built, checked or shipped through Threadline.\n---\n\n{MARK}\n\nPrefer the `threadline` MCP tools when they're available; otherwise run the command at `{command}` (add `--json`).\n\n{}",
        tl_core::orchestration::AGENT_GUIDE
    )
}

fn write_skill(path: &Path, command: &str) -> Result<(), String> {
    if path.is_file() && !ours(path) {
        return Err(t!("{path} is someone else's skill; Threadline leaves it.", "{path}은(는) 다른 스킬이라 그대로 둬요.", path = path.display()));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    write_atomic(path, &skill_text(command))
}

fn read_entry(format: Format, path: &Path) -> Result<Option<Entry>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    match format {
        Format::Json { key, .. } => json_entry(&text, key).map_err(|e| unreadable(path, &e)),
        Format::Toml => toml_entry(&text).map_err(|e| unreadable(path, &e)),
    }
}

fn unreadable(path: &Path, e: &str) -> String {
    t!("Couldn't read {path}: {e}. Threadline won't change it.", "{path}을(를) 읽지 못했어요: {e}. 바꾸지 않아요.", path = path.display(), e = e)
}

/// Adds (or replaces) the entry, or removes it with `None`; everything else in the file stays as it was.
fn edit(format: Format, path: &Path, entry: Option<&Entry>) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let out = match format {
        Format::Json { key, typed } => json_set(&text, key, NAME, entry.map(|e| entry_json(e, typed)).as_ref()),
        Format::Toml => toml_set(&text, entry),
    }
    .map_err(|e| unreadable(path, &e))?;
    if out == text {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    write_atomic(path, &out)
}

pub(crate) fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension(format!("threadline-{}", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

fn entry_json(e: &Entry, typed: bool) -> Value {
    let mut v = json!({ "command": e.command, "args": e.args });
    if typed {
        v["type"] = json!("stdio");
    }
    if !e.env.is_empty() {
        v["env"] = Value::Object(e.env.iter().map(|(k, val)| (k.clone(), json!(val))).collect());
    }
    v
}

type Raw = IndexMap<String, Box<RawValue>>;

fn json_entry(text: &str, key: &str) -> Result<Option<Entry>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let top: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let Some(v) = top.get(key).and_then(|s| s.get(NAME)) else { return Ok(None) };
    let strings = |v: Option<&Value>| v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    let env = v.get("env").and_then(Value::as_object).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
    Ok(Some(Entry { command: v.get("command").and_then(Value::as_str).unwrap_or_default().to_string(), args: strings(v.get("args")), env }))
}

/// A JSON value rebuilt only where it changes; the rest is written back as it was read.
#[derive(serde::Serialize)]
#[serde(untagged)]
enum Node {
    Map(IndexMap<String, Node>),
    Raw(Box<RawValue>),
    New(Value),
}

pub(crate) fn json_set(text: &str, key: &str, name: &str, entry: Option<&Value>) -> Result<String, String> {
    let top: Raw = if text.trim().is_empty() { Raw::new() } else { serde_json::from_str(text).map_err(|e| e.to_string())? };
    let mut servers: Raw = match top.get(key) {
        Some(raw) => serde_json::from_str(raw.get()).map_err(|_| format!("{key} isn't an object"))?,
        None if entry.is_none() => return Ok(text.to_string()),
        None => Raw::new(),
    };
    if entry.is_none() && servers.shift_remove(name).is_none() {
        return Ok(text.to_string());
    }
    let mut inner: IndexMap<String, Node> = servers.into_iter().map(|(k, v)| (k, Node::Raw(v))).collect();
    if let Some(e) = entry {
        match inner.get_mut(name) {
            Some(slot) => *slot = Node::New(e.clone()),
            None => {
                inner.insert(name.to_string(), Node::New(e.clone()));
            }
        }
    }
    let mut out: IndexMap<String, Node> = top.into_iter().map(|(k, v)| (k, Node::Raw(v))).collect();
    out.insert(key.to_string(), Node::Map(inner));
    let mut text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    text.push('\n');
    Ok(text)
}

fn toml_entry(text: &str) -> Result<Option<Entry>, String> {
    let doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.message().to_string())?;
    let Some(t) = doc.get("mcp_servers").and_then(|s| s.get(NAME)) else { return Ok(None) };
    let args = t.get("args").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let env = t.get("env").and_then(|e| e.as_table_like()).map(|m| m.iter().map(|(k, v)| (k.to_string(), v.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
    Ok(Some(Entry { command: t.get("command").and_then(|c| c.as_str()).unwrap_or_default().to_string(), args, env }))
}

fn toml_set(text: &str, entry: Option<&Entry>) -> Result<String, String> {
    use toml_edit::{value, Array, Item, Table};
    let Some(e) = entry else { return toml_set_table(text, NAME, None) };
    let mut t = Table::new();
    t.insert("command", value(e.command.as_str()));
    t.insert("args", value(e.args.iter().map(String::as_str).collect::<Array>()));
    if !e.env.is_empty() {
        let mut env = Table::new();
        for (k, v) in &e.env {
            env.insert(k, value(v.as_str()));
        }
        t.insert("env", Item::Table(env));
    }
    toml_set_table(text, NAME, Some(t))
}

/// Adds or replaces `[mcp_servers.<name>]`, or removes it with `None`; comments and other tables stay.
pub(crate) fn toml_set_table(text: &str, name: &str, table: Option<toml_edit::Table>) -> Result<String, String> {
    use toml_edit::{DocumentMut, Item, Table};
    let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.message().to_string())?;
    let Some(t) = table else {
        let removed = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut).and_then(|t| t.remove(name)).is_some();
        return Ok(if removed { doc.to_string() } else { text.to_string() });
    };
    if doc.get("mcp_servers").is_none() {
        let mut servers = Table::new();
        servers.set_implicit(true);
        doc.insert("mcp_servers", Item::Table(servers));
    }
    let servers = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut).ok_or("mcp_servers isn't a table")?;
    servers.insert(name, Item::Table(t));
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> Entry {
        Entry { command: "/Applications/Threadline.app/Contents/MacOS/threadline".into(), args: vec!["mcp".into()], env: vec![("THREADLINE_DATA_DIR".into(), "/tmp/d".into())] }
    }

    #[test]
    fn json_keeps_everything_else_byte_for_byte() {
        let before = "{\n  \"numStartups\": 12,\n  \"projects\": {\n    \"/a\": { \"allowedTools\": [] }\n  },\n  \"mcpServers\": {\n    \"github\": {\n      \"command\": \"gh-mcp\"\n    }\n  }\n}\n";
        let added = json_set(before, "mcpServers", NAME, Some(&entry_json(&entry(), true))).expect("adds");
        assert!(added.contains("\"/a\": { \"allowedTools\": [] }"), "{added}");
        assert!(added.contains("\"github\""));
        let got = json_entry(&added, "mcpServers").expect("reads").expect("there");
        assert_eq!(got, entry());
        let keys: Vec<String> = serde_json::from_str::<Raw>(&added).expect("json").keys().cloned().collect();
        assert_eq!(keys, ["numStartups", "projects", "mcpServers"]);
        let removed = json_set(&added, "mcpServers", NAME, None).expect("removes");
        assert_eq!(removed, before);
        assert_eq!(json_set(before, "mcpServers", NAME, None).expect("nothing to remove"), before);
    }

    #[test]
    fn json_starts_a_missing_file_and_refuses_broken_ones() {
        let out = json_set("", "servers", NAME, Some(&entry_json(&entry(), true))).expect("new file");
        let v: Value = serde_json::from_str(&out).expect("json");
        assert_eq!(v["servers"]["threadline"]["type"], "stdio");
        assert!(json_set("{ not json", "mcpServers", NAME, Some(&json!({}))).is_err());
        assert!(json_set("{\"mcpServers\": []}", "mcpServers", NAME, Some(&json!({}))).is_err());
    }

    #[test]
    fn toml_keeps_comments_and_other_servers() {
        let before = "# my settings\nmodel = \"gpt-5\"\n\n[mcp_servers.docs]\ncommand = \"docs-mcp\" # keep me\n";
        let added = toml_set(before, Some(&entry())).expect("adds");
        assert!(added.starts_with("# my settings\nmodel = \"gpt-5\""), "{added}");
        assert!(added.contains("command = \"docs-mcp\" # keep me"));
        assert!(added.contains("[mcp_servers.threadline]"), "{added}");
        assert_eq!(toml_entry(&added).expect("reads"), Some(entry()));
        let removed = toml_set(&added, None).expect("removes");
        assert!(!removed.contains("threadline"), "{removed}");
        assert!(removed.contains("[mcp_servers.docs]"));
        let fresh = toml_set("", Some(&entry())).expect("new");
        assert!(fresh.contains("[mcp_servers.threadline]") && !fresh.contains("[mcp_servers]\n"), "{fresh}");
    }

    #[test]
    fn the_skill_carries_the_guide_and_a_mark() {
        let s = skill_text("/x/threadline");
        assert!(s.starts_with("---\nname: threadline\n"));
        assert!(s.contains(MARK) && s.contains("/x/threadline") && s.contains("## The workflow"));
    }
}
