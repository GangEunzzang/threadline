//! One place for every agent's MCP servers and skills: read them all, add a server once for several agents, install and export skills.

use crate::agent_links::{self, Client, Format, CLIENTS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use tl_api::{HubAgent, HubChangeInput, HubExport, HubFileChange, HubPlan, HubServer, HubSkill, HubSkillFile, HubSkillReview, HubUndo, ToolsHub};
use tl_core::t;

/// The first argument of the launcher that hands Keychain values to a server as it starts.
pub const LAUNCHER: &str = "mcp-env";
const OURS: &str = "threadline";
const SKILL_AGENTS: &[&str] = &["claude_code", "codex"];
const SCRIPT_EXT: &[&str] = &["sh", "bash", "zsh", "fish", "py", "js", "mjs", "cjs", "ts", "rb", "pl", "php", "ps1", "bat", "cmd", "exe"];
const MAX_FILES: usize = 2000;

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn secret_service() -> String {
    tl_core::secrets::keychain_service(std::env::var(tl_core::secrets::KEYCHAIN_ENV).ok().as_deref(), "mcp")
}

fn account(server: &str, key: &str) -> String {
    format!("{server}/{key}")
}

/// A server as written in one agent's settings.
#[derive(Clone, Debug, Default, PartialEq)]
struct Def {
    command: Option<String>,
    args: Vec<String>,
    url: Option<String>,
    env: Vec<(String, String)>,
}

/// The server behind the launcher, and the variables it takes from the Keychain.
fn unwrap(def: &Def) -> (Def, Vec<String>) {
    if def.args.first().map(String::as_str) != Some(LAUNCHER) {
        return (def.clone(), Vec::new());
    }
    let mut secrets = Vec::new();
    let mut it = def.args.iter().skip(1);
    let mut rest: Vec<String> = Vec::new();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--secret" => {
                if let Some(k) = it.next() {
                    secrets.push(k.clone());
                }
            }
            "--server" | "--keychain" | "--data" => {
                it.next();
            }
            "--" => {
                rest = it.cloned().collect();
                break;
            }
            _ => {}
        }
    }
    let mut real = Def { command: None, args: Vec::new(), url: None, env: def.env.clone() };
    if let Some((cmd, args)) = rest.split_first() {
        real.command = Some(cmd.clone());
        real.args = args.to_vec();
    }
    (real, secrets)
}

fn wrap(name: &str, def: &Def, secrets: &[String], cli: &Path, data_dir: &Path) -> Def {
    if secrets.is_empty() || def.command.is_none() {
        return def.clone();
    }
    let mut args = vec![LAUNCHER.to_string(), "--server".into(), name.to_string(), "--keychain".into(), secret_service()];
    if tl_keychain::file_mode() {
        args.push("--data".into());
        args.push(data_dir.to_string_lossy().into_owned());
    }
    for k in secrets {
        args.push("--secret".into());
        args.push(k.clone());
    }
    args.push("--".into());
    args.extend(def.command.clone());
    args.extend(def.args.iter().cloned());
    Def { command: Some(cli.to_string_lossy().into_owned()), args, url: None, env: def.env.clone() }
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn def_json(v: &Value) -> Def {
    let env = v.get("env").and_then(Value::as_object).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect()).unwrap_or_default();
    let url = ["url", "httpUrl", "serverUrl"].iter().find_map(|k| v.get(*k).and_then(Value::as_str)).map(str::to_string);
    Def { command: v.get("command").and_then(Value::as_str).map(str::to_string), args: strings(v.get("args")), url, env }
}

fn http_key(client: &str) -> Option<&'static str> {
    match client {
        "claude_desktop" => None,
        "windsurf" => Some("serverUrl"),
        "gemini" => Some("httpUrl"),
        _ => Some("url"),
    }
}

fn to_json(client: &Client, def: &Def) -> Result<Value, String> {
    let typed = matches!(client.format, Format::Json { typed: true, .. });
    let mut v = json!({});
    if let Some(url) = &def.url {
        let key = http_key(client.id).ok_or_else(|| t!("{agent} can't use servers reached over HTTP.", "{agent}은(는) HTTP 서버를 쓸 수 없어요.", agent = client.name))?;
        if typed {
            v["type"] = json!("http");
        }
        v[key] = json!(url);
        return Ok(v);
    }
    if typed {
        v["type"] = json!("stdio");
    }
    v["command"] = json!(def.command.clone().unwrap_or_default());
    v["args"] = json!(def.args);
    if !def.env.is_empty() {
        v["env"] = Value::Object(def.env.iter().map(|(k, val)| (k.clone(), json!(val))).collect());
    }
    Ok(v)
}

fn to_toml(def: &Def) -> toml_edit::Table {
    use toml_edit::{value, Array, Item, Table};
    let mut t = Table::new();
    if let Some(url) = &def.url {
        t.insert("url", value(url.as_str()));
        return t;
    }
    t.insert("command", value(def.command.clone().unwrap_or_default()));
    t.insert("args", value(def.args.iter().map(String::as_str).collect::<Array>()));
    if !def.env.is_empty() {
        let mut env = Table::new();
        for (k, v) in &def.env {
            env.insert(k, value(v.as_str()));
        }
        t.insert("env", Item::Table(env));
    }
    t
}

fn json_servers(text: &str, key: &str) -> Result<Vec<(String, Def)>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let top: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    Ok(top.get(key).and_then(Value::as_object).map(|m| m.iter().map(|(n, v)| (n.clone(), def_json(v))).collect()).unwrap_or_default())
}

fn toml_servers(text: &str) -> Result<Vec<(String, Def)>, String> {
    let doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.message().to_string())?;
    let Some(servers) = doc.get("mcp_servers").and_then(|s| s.as_table_like()) else { return Ok(Vec::new()) };
    Ok(servers
        .iter()
        .map(|(name, t)| {
            let s = |k: &str| t.get(k).and_then(|v| v.as_str()).map(str::to_string);
            let args = t.get("args").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let env = t.get("env").and_then(|e| e.as_table_like()).map(|m| m.iter().map(|(k, v)| (k.to_string(), v.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
            (name.to_string(), Def { command: s("command"), args, url: s("url"), env })
        })
        .collect())
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn servers_in(client: &Client, text: &str) -> Result<Vec<(String, Def)>, String> {
    match client.format {
        Format::Json { key, .. } => json_servers(text, key),
        Format::Toml => toml_servers(text),
    }
}

/// The file with `name` set to `def`, or without it.
fn set_in(client: &Client, text: &str, name: &str, def: Option<&Def>) -> Result<String, String> {
    match client.format {
        Format::Json { key, .. } => {
            let v = def.map(|d| to_json(client, d)).transpose()?;
            agent_links::json_set(text, key, name, v.as_ref())
        }
        Format::Toml => agent_links::toml_set_table(text, name, def.map(to_toml)),
    }
}

fn client(id: &str) -> Result<&'static Client, String> {
    CLIENTS.iter().find(|c| c.id == id).ok_or_else(|| t!("Threadline doesn't know the agent {id}.", "Threadline이 모르는 에이전트예요: {id}", id = id))
}

fn found(c: &Client, home: &Path) -> bool {
    (c.home)(home).is_dir() || (c.config)(home).is_file()
}

fn skills_dir(agent: &str, home: &Path, repo: Option<&Path>, project: bool) -> Option<PathBuf> {
    match (agent, project) {
        ("claude_code", false) => Some(agent_links::claude_dir(home).join("skills")),
        ("codex", false) => Some(agent_links::codex_dir(home).join("skills")),
        ("claude_code", true) => repo.map(|r| r.join(".claude").join("skills")),
        ("codex", true) => repo.map(|r| r.join(".codex").join("skills")),
        _ => None,
    }
}

struct Seen {
    server: HubServer,
    def: Def,
}

pub fn view(data_dir: &Path, repo: Option<&Path>) -> ToolsHub {
    let home = agent_links::home().unwrap_or_default();
    let mut agents = Vec::new();
    let mut seen: BTreeMap<(String, String), Seen> = BTreeMap::new();
    let mut add = |scope: &str, agent: &str, name: String, def: Def| {
        let (real, secrets) = unwrap(&def);
        let entry = seen.entry((scope.to_string(), name.clone())).or_insert_with(|| Seen {
            server: HubServer {
                name: name.clone(),
                scope: scope.into(),
                transport: if real.url.is_some() { "http".into() } else { "stdio".into() },
                command: real.command.clone(),
                args: real.args.clone(),
                url: real.url.clone(),
                env: real.env.iter().map(|(k, _)| k.clone()).collect(),
                secrets: secrets.clone(),
                agents: Vec::new(),
                differs: false,
                ours: name == OURS,
            },
            def: Def { env: Vec::new(), ..real.clone() },
        });
        if entry.def != (Def { env: Vec::new(), ..real }) {
            entry.server.differs = true;
        }
        if !entry.server.agents.iter().any(|a| a == agent) {
            entry.server.agents.push(agent.to_string());
        }
    };
    for c in CLIENTS {
        let config = (c.config)(&home);
        let is_found = found(c, &home);
        let mut error = None;
        if is_found {
            match read_text(&config).and_then(|t| servers_in(c, t.as_deref().unwrap_or(""))) {
                Ok(list) => list.into_iter().for_each(|(n, d)| add("user", c.id, n, d)),
                Err(e) => error = Some(t!("Couldn't read {path}: {e}. Threadline won't change it.", "{path}을(를) 읽지 못했어요: {e}. 바꾸지 않아요.", path = config.display(), e = e)),
            }
        }
        agents.push(HubAgent {
            id: c.id.into(),
            name: c.name.into(),
            found: is_found,
            config: config.to_string_lossy().into_owned(),
            skills: skills_dir(c.id, &home, None, false).map(|p| p.to_string_lossy().into_owned()),
            http: http_key(c.id).is_some(),
            error,
        });
    }
    if let Some(repo) = repo
        && let Ok(Some(text)) = read_text(&repo.join(".mcp.json"))
        && let Ok(list) = json_servers(&text, "mcpServers")
    {
        list.into_iter().for_each(|(n, d)| add("project", "claude_code", n, d));
    }
    let mut servers: Vec<HubServer> = seen.into_values().map(|s| s.server).collect();
    servers.sort_by(|a, b| a.ours.cmp(&b.ours).then(a.scope.cmp(&b.scope).reverse()).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    ToolsHub {
        agents,
        servers,
        skills: skills(&home, repo),
        undo: load_undo(data_dir).map(|u| HubUndo { label: u.label, at_ms: u.at_ms, files: (u.files.len() + u.dirs.len()) as u32 }),
        keychain: crate::cli::bundled().is_some(),
        downloads: home.join("Downloads").to_string_lossy().into_owned(),
    }
}

fn front_matter(text: &str) -> (Option<String>, String) {
    let mut name = None;
    let mut description = String::new();
    let mut lines = text.lines();
    if lines.next().map(str::trim) == Some("---") {
        for line in lines {
            if line.trim() == "---" {
                break;
            }
            let unq = |v: &str| v.trim().trim_matches(['"', '\'']).to_string();
            if let Some(v) = line.strip_prefix("name:") {
                name = Some(unq(v)).filter(|s| !s.is_empty());
            } else if let Some(v) = line.strip_prefix("description:") {
                description = unq(v);
            }
        }
    }
    (name, description)
}

fn is_script(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    ext.as_deref().is_some_and(|e| SCRIPT_EXT.contains(&e)) || std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Every file under `dir`, relative to it, skipping `.git` and links.
fn files(dir: &Path) -> Vec<HubSkillFile> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            if out.len() >= MAX_FILES {
                return out;
            }
            let p = e.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
            if e.file_name() == ".git" || meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file() {
                let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().into_owned();
                out.push(HubSkillFile { script: is_script(&p), path: rel, bytes: meta.len() });
            }
        }
    }
    out.sort_by(|a, b| (a.path != "SKILL.md").cmp(&(b.path != "SKILL.md")).then(a.path.cmp(&b.path)));
    out
}

fn skills(home: &Path, repo: Option<&Path>) -> Vec<HubSkill> {
    let mut out = Vec::new();
    for agent in SKILL_AGENTS {
        for project in [false, true] {
            let Some(dir) = skills_dir(agent, home, repo, project) else { continue };
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                let path = e.path();
                let Ok(text) = std::fs::read_to_string(path.join("SKILL.md")) else { continue };
                let (name, description) = front_matter(&text);
                let list = files(&path);
                out.push(HubSkill {
                    name: name.unwrap_or_else(|| e.file_name().to_string_lossy().into_owned()),
                    description,
                    agent: (*agent).into(),
                    scope: if project { "project".into() } else { "user".into() },
                    path: path.to_string_lossy().into_owned(),
                    files: list.len() as u32,
                    scripts: list.iter().filter(|f| f.script).count() as u32,
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.agent.cmp(&b.agent)).then(a.scope.cmp(&b.scope)));
    out
}

/// A path under the home folder as `~/…`, the way people read it.
fn tilde(path: &Path) -> String {
    match agent_links::home().and_then(|h| path.strip_prefix(&h).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.to_string_lossy().into_owned(),
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

/// What one change writes: each file's text before and after, and the Keychain values it sets.
struct Planned {
    files: Vec<(String, PathBuf, Option<String>, String)>,
    skipped: Vec<String>,
    secrets: Vec<(String, Option<String>)>,
}

fn plan_change(data_dir: &Path, change: &HubChangeInput) -> Result<Planned, String> {
    let name = change.name.trim();
    if !valid_name(name) {
        return Err(t!("Name the server with letters, numbers, - and _ only.", "서버 이름은 영문·숫자·-·_만 써 주세요."));
    }
    if name == OURS {
        return Err(t!("Threadline's own server is set up in Settings → AI agents.", "Threadline 서버는 설정 → AI 에이전트에서 연결해요."));
    }
    if change.agents.is_empty() {
        return Err(t!("Pick at least one agent.", "에이전트를 하나 이상 골라 주세요."));
    }
    let home = agent_links::home().ok_or("HOME isn't set.")?;
    let (def, secrets) = if change.remove {
        (None, Vec::new())
    } else if let Some(from) = &change.copy_from {
        let c = client(from)?;
        let text = read_text(&(c.config)(&home))?.unwrap_or_default();
        let source = servers_in(c, &text)?.into_iter().find(|(n, _)| n == name).map(|(_, d)| d).ok_or_else(|| t!("{agent} has no server called {name}.", "{agent}에 {name} 서버가 없어요.", agent = c.name, name = name))?;
        let (mut real, kept) = unwrap(&source);
        let mut secrets: Vec<(String, Option<String>)> = kept.into_iter().map(|k| (k, None)).collect();
        let (hide, plain): (Vec<_>, Vec<_>) = real.env.into_iter().partition(|(k, _)| tl_core::secrets::looks_secret(k));
        secrets.extend(hide.into_iter().map(|(k, v)| (k, Some(v))));
        real.env = plain;
        (Some(real), secrets)
    } else {
        let command_line = change.command.as_deref().map(str::trim).filter(|c| !c.is_empty());
        let url = change.url.as_deref().map(str::trim).filter(|u| !u.is_empty());
        if command_line.is_none() == url.is_none() {
            return Err(t!("Give either a command to run or an address.", "실행할 명령이나 주소 중 하나를 적어 주세요."));
        }
        if let Some(u) = url
            && !(u.starts_with("https://") || u.starts_with("http://"))
        {
            return Err(t!("The address starts with https://.", "주소는 https://로 시작해요."));
        }
        let mut env = Vec::new();
        let mut secrets = Vec::new();
        for e in &change.env {
            let key = e.key.trim();
            if key.is_empty() {
                continue;
            }
            if !tl_core::secrets::valid_name(key) {
                return Err(t!("{key} isn't a valid variable name.", "{key}은(는) 쓸 수 없는 변수 이름이에요.", key = key));
            }
            if e.secret {
                secrets.push((key.to_string(), Some(e.value.clone())));
            } else {
                env.push((key.to_string(), e.value.clone()));
            }
        }
        (Some(Def { command: command_line.map(str::to_string), args: change.args.clone(), url: url.map(str::to_string), env }), secrets)
    };
    let keys: Vec<String> = secrets.iter().map(|(k, _)| k.clone()).collect();
    let cli = if keys.is_empty() {
        None
    } else {
        Some(crate::cli::bundled().ok_or_else(|| t!("Keeping a value in the Keychain needs Threadline's command-line tool, which this copy doesn't have.", "키체인에 값을 두려면 Threadline 명령줄 도구가 필요해요."))?)
    };
    let mut out = Planned { files: Vec::new(), skipped: Vec::new(), secrets };
    for id in &change.agents {
        let c = client(id)?;
        if !found(c, &home) {
            out.skipped.push(t!("{agent} isn't installed.", "{agent}이(가) 설치돼 있지 않아요.", agent = c.name));
            continue;
        }
        let path = (c.config)(&home);
        let before = read_text(&path)?;
        let text = before.clone().unwrap_or_default();
        let wrapped = def.as_ref().map(|d| match &cli {
            Some(cli) => wrap(name, d, &keys, cli, data_dir),
            None => d.clone(),
        });
        if wrapped.as_ref().is_some_and(|d| d.url.is_some()) && http_key(c.id).is_none() {
            out.skipped.push(t!("{agent} can't use servers reached over HTTP.", "{agent}은(는) HTTP 서버를 쓸 수 없어요.", agent = c.name));
            continue;
        }
        let after = set_in(c, &text, name, wrapped.as_ref()).map_err(|e| t!("Couldn't read {path}: {e}. Threadline won't change it.", "{path}을(를) 읽지 못했어요: {e}. 바꾸지 않아요.", path = path.display(), e = e))?;
        if after == text {
            out.skipped.push(if change.remove { t!("{agent} doesn't have it.", "{agent}에는 없어요.", agent = c.name) } else { t!("{agent} already has it.", "{agent}에는 이미 있어요.", agent = c.name) });
            continue;
        }
        out.files.push((c.id.to_string(), path, before, after));
    }
    Ok(out)
}

pub fn plan(data_dir: &Path, change: &HubChangeInput) -> Result<HubPlan, String> {
    let p = plan_change(data_dir, change)?;
    Ok(HubPlan {
        files: p
            .files
            .iter()
            .map(|(agent, path, before, after)| {
                let (diff, added, removed) = diff(before.as_deref().unwrap_or(""), after);
                HubFileChange { agent: agent.clone(), path: tilde(path), diff, added, removed }
            })
            .collect(),
        skipped: p.skipped,
        secrets: p.secrets.into_iter().map(|(k, _)| k).collect(),
    })
}

#[derive(Serialize, Deserialize, Default)]
struct Undo {
    label: String,
    at_ms: i64,
    files: Vec<UndoFile>,
    #[serde(default)]
    dirs: Vec<String>,
    #[serde(default)]
    secrets: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct UndoFile {
    path: String,
    before: Option<String>,
    after: String,
}

fn undo_path(data_dir: &Path) -> PathBuf {
    data_dir.join("tools-hub").join("undo.json")
}

fn load_undo(data_dir: &Path) -> Option<Undo> {
    serde_json::from_str(&std::fs::read_to_string(undo_path(data_dir)).ok()?).ok()
}

fn save_undo(data_dir: &Path, undo: &Undo) -> Result<(), String> {
    let path = undo_path(data_dir);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string(undo).map_err(|e| e.to_string())?;
    agent_links::write_atomic(&path, &text)?;
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    Ok(())
}

pub fn apply(data_dir: &Path, change: &HubChangeInput) -> Result<(), String> {
    let p = plan_change(data_dir, change)?;
    if p.files.is_empty() {
        return Err(p.skipped.first().cloned().unwrap_or_else(|| t!("Nothing to change.", "바꿀 게 없어요.")));
    }
    let service = secret_service();
    let mut added_secrets = Vec::new();
    for (key, value) in &p.secrets {
        if let Some(v) = value {
            let acct = account(change.name.trim(), key);
            if tl_keychain::get(&service, &acct).is_none() {
                added_secrets.push(acct.clone());
            }
            tl_keychain::set(&service, &acct, v)?;
        }
    }
    let mut undo = Undo { label: String::new(), at_ms: now_ms(), files: Vec::new(), dirs: Vec::new(), secrets: added_secrets };
    let mut names = Vec::new();
    for (agent, path, before, after) in &p.files {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        agent_links::write_atomic(path, after)?;
        undo.files.push(UndoFile { path: path.to_string_lossy().into_owned(), before: before.clone(), after: after.clone() });
        names.push(client(agent).map(|c| c.name).unwrap_or(agent.as_str()).to_string());
    }
    let who = names.join(", ");
    undo.label = if change.remove {
        t!("Removed {name} from {who}", "{who}에서 {name} 뺌", name = change.name.trim(), who = who)
    } else {
        t!("Added {name} to {who}", "{who}에 {name} 추가", name = change.name.trim(), who = who)
    };
    save_undo(data_dir, &undo)
}

pub fn undo(data_dir: &Path) -> Result<(), String> {
    let u = load_undo(data_dir).ok_or_else(|| t!("There's nothing to undo.", "되돌릴 게 없어요."))?;
    let _ = std::fs::remove_file(undo_path(data_dir));
    for f in &u.files {
        let now = read_text(Path::new(&f.path))?;
        if now.as_deref() != Some(f.after.as_str()) {
            return Err(t!("{path} changed since, so Threadline won't put the old one back.", "{path}이(가) 그 뒤로 바뀌어서 되돌리지 않아요.", path = f.path));
        }
    }
    for f in &u.files {
        match &f.before {
            Some(text) => agent_links::write_atomic(Path::new(&f.path), text)?,
            None => std::fs::remove_file(&f.path).map_err(|e| e.to_string())?,
        }
    }
    for d in &u.dirs {
        let _ = std::fs::remove_dir_all(d);
    }
    let service = secret_service();
    for acct in &u.secrets {
        tl_keychain::delete(&service, acct);
    }
    Ok(())
}

/// The changed lines between the first and last difference, with three lines around them.
pub fn diff(before: &str, after: &str) -> (String, u32, u32) {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a_mid, b_mid) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    const CONTEXT: usize = 3;
    let from = head.saturating_sub(CONTEXT);
    let mut out = format!("@@ line {} @@\n", from + 1);
    for line in &a[from..head] {
        out.push_str(&format!(" {}\n", mask(line)));
    }
    for line in a_mid {
        out.push_str(&format!("-{}\n", mask(line)));
    }
    for line in b_mid {
        out.push_str(&format!("+{}\n", mask(line)));
    }
    for line in a[a.len() - tail..].iter().take(CONTEXT) {
        out.push_str(&format!(" {}\n", mask(line)));
    }
    (out, b_mid.len() as u32, a_mid.len() as u32)
}

/// Hides the value of a `"API_KEY": "…"` or `API_KEY = "…"` line, so a preview never shows a secret.
fn mask(line: &str) -> String {
    let trimmed = line.trim_start();
    let key: String = trimmed.trim_start_matches('"').chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if key.is_empty() || !tl_core::secrets::looks_secret(&key) {
        return line.to_string();
    }
    let Some(i) = line.find([':', '=']) else { return line.to_string() };
    let rest = line[i + 1..].trim_start();
    if !rest.starts_with('"') {
        return line.to_string();
    }
    let comma = if rest.trim_end().ends_with(',') { "," } else { "" };
    format!("{} \"{}\"{comma}", &line[..=i], tl_core::secrets::HIDDEN)
}

fn staging(data_dir: &Path) -> PathBuf {
    data_dir.join("tools-hub").join("staging")
}

#[derive(Serialize, Deserialize)]
struct Staged {
    root: String,
    name: String,
}

fn copy_tree(from: &Path, to: &Path) -> Result<u32, String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut n = 0;
    for f in files(from) {
        let dest = to.join(&f.path);
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::copy(from.join(&f.path), &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        n += 1;
    }
    Ok(n)
}

fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => agent_links::home().unwrap_or_default().join(rest),
        None => PathBuf::from(path),
    }
}

fn is_url(source: &str) -> bool {
    ["https://", "http://", "ssh://", "git://", "file://", "git@"].iter().any(|p| source.starts_with(p))
}

/// Folders under `dir` (or `dir` itself) that hold a SKILL.md, up to three levels down.
fn skill_roots(dir: &Path) -> Vec<PathBuf> {
    if dir.join("SKILL.md").is_file() {
        return vec![dir.to_path_buf()];
    }
    let mut out = Vec::new();
    let mut level = vec![dir.to_path_buf()];
    for _ in 0..3 {
        let mut next = Vec::new();
        for d in level {
            let Ok(entries) = std::fs::read_dir(&d) else { continue };
            for e in entries.flatten() {
                let p = e.path();
                if e.file_name() == ".git" || !std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
                    continue;
                }
                if p.join("SKILL.md").is_file() {
                    out.push(p);
                } else {
                    next.push(p);
                }
            }
        }
        level = next;
    }
    out.sort();
    out
}

pub fn review(data_dir: &Path, source: &str) -> Result<HubSkillReview, String> {
    let source = source.trim();
    if source.is_empty() {
        return Err(t!("Give a folder or a Git address.", "폴더나 Git 주소를 적어 주세요."));
    }
    let id = format!("s{}", now_ms());
    let stage = staging(data_dir).join(&id);
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let (fetched, sub) = if is_url(source) {
        let (url, sub) = match source.split_once('#') {
            Some((u, s)) => (u, Some(s.trim_matches('/'))),
            None => (source, None),
        };
        let dest = stage.join("source");
        let out = Command::new("git")
            .args(["-c", "core.hooksPath=/dev/null", "-c", "protocol.ext.allow=never", "clone", "--depth", "1", "--no-tags", "--quiet", url])
            .arg(&dest)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_LFS_SKIP_SMUDGE", "1")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            let _ = std::fs::remove_dir_all(&stage);
            let why = String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("").to_string();
            return Err(t!("Couldn't get {url}: {why}", "{url}을(를) 받지 못했어요: {why}", url = url, why = why));
        }
        (dest, sub.map(str::to_string))
    } else {
        let dir = expand(source);
        if !dir.is_dir() {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(t!("{path} isn't a folder.", "{path}은(는) 폴더가 아니에요.", path = dir.display()));
        }
        let dest = stage.join("source");
        copy_tree(&dir, &dest)?;
        (dest, None)
    };
    let base = match &sub {
        Some(s) => fetched.join(s),
        None => fetched.clone(),
    };
    let roots = skill_roots(&base);
    let root = match roots.as_slice() {
        [one] => one.clone(),
        [] => {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(t!("There's no SKILL.md in it, so it isn't a skill.", "SKILL.md가 없어 스킬이 아니에요."));
        }
        many => {
            let names: Vec<String> = many.iter().map(|p| p.strip_prefix(&fetched).unwrap_or(p).to_string_lossy().into_owned()).collect();
            let _ = std::fs::remove_dir_all(&stage);
            return Err(t!(
                "It holds {n} skills: {names}. Add #<folder> to the address, or pick one folder.",
                "스킬이 {n}개 있어요: {names}. 주소 뒤에 #<폴더>를 붙이거나 폴더 하나를 골라 주세요.",
                n = many.len(),
                names = names.join(", ")
            ));
        }
    };
    let text = std::fs::read_to_string(root.join("SKILL.md")).map_err(|e| e.to_string())?;
    let (name, description) = front_matter(&text);
    let name = name.unwrap_or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "skill".into()));
    if !valid_name(&name) {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(t!("The skill's name, {name}, can't be a folder name.", "스킬 이름 {name}은(는) 폴더 이름으로 쓸 수 없어요.", name = name));
    }
    let home = agent_links::home().unwrap_or_default();
    let exists_for = SKILL_AGENTS.iter().filter(|a| skills_dir(a, &home, None, false).is_some_and(|d| d.join(&name).exists())).map(|a| (*a).to_string()).collect();
    std::fs::write(stage.join("staged.json"), serde_json::to_string(&Staged { root: root.to_string_lossy().into_owned(), name: name.clone() }).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(HubSkillReview { id, source: source.to_string(), name, description, files: files(&root), exists_for })
}

/// `agent` is `claude_code` or `codex`, with `@project` for the repository's own folder.
pub fn install(data_dir: &Path, review: &str, agents: &[String], repo: Option<&Path>) -> Result<(), String> {
    if !review.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("Unknown review.".into());
    }
    let stage = staging(data_dir).join(review);
    let staged: Staged = std::fs::read_to_string(stage.join("staged.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| t!("That review expired. Look at the skill again.", "검토가 만료됐어요. 스킬을 다시 확인해 주세요."))?;
    if agents.is_empty() {
        return Err(t!("Pick at least one agent.", "에이전트를 하나 이상 골라 주세요."));
    }
    let home = agent_links::home().ok_or("HOME isn't set.")?;
    let mut targets = Vec::new();
    for a in agents {
        let (agent, project) = match a.strip_suffix("@project") {
            Some(x) => (x, true),
            None => (a.as_str(), false),
        };
        let dir = skills_dir(agent, &home, repo, project).ok_or_else(|| t!("{agent} doesn't read skills.", "{agent}은(는) 스킬을 읽지 않아요.", agent = agent))?;
        let dest = dir.join(&staged.name);
        if dest.exists() {
            return Err(t!("{path} already exists; Threadline leaves it.", "{path}이(가) 이미 있어 그대로 둬요.", path = dest.display()));
        }
        targets.push(dest);
    }
    let mut undo = Undo { label: String::new(), at_ms: now_ms(), ..Undo::default() };
    for dest in &targets {
        copy_tree(Path::new(&staged.root), dest)?;
        undo.dirs.push(dest.to_string_lossy().into_owned());
    }
    let _ = std::fs::remove_dir_all(&stage);
    undo.label = t!("Installed the skill {name}", "스킬 {name} 설치", name = staged.name);
    save_undo(data_dir, &undo)
}

pub fn export(paths: &[String], dest: &str, zip: bool) -> Result<HubExport, String> {
    if paths.is_empty() {
        return Err(t!("Pick the skills to export.", "내보낼 스킬을 골라 주세요."));
    }
    let dest = expand(dest.trim());
    if !dest.is_dir() {
        return Err(t!("{path} isn't a folder.", "{path}은(는) 폴더가 아니에요.", path = dest.display()));
    }
    let stamp = chrono_stamp();
    let mut folder = dest.join(format!("skills-{stamp}"));
    let mut n = 2;
    while folder.exists() || folder.with_extension("zip").exists() {
        folder = dest.join(format!("skills-{stamp}-{n}"));
        n += 1;
    }
    let mut used = std::collections::HashSet::new();
    for p in paths {
        let src = PathBuf::from(p);
        if !src.join("SKILL.md").is_file() {
            let _ = std::fs::remove_dir_all(&folder);
            return Err(t!("{path} isn't a skill.", "{path}은(는) 스킬이 아니에요.", path = src.display()));
        }
        let base = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "skill".into());
        let mut name = base.clone();
        let mut i = 2;
        while !used.insert(name.clone()) {
            name = format!("{base}-{i}");
            i += 1;
        }
        copy_tree(&src, &folder.join(&name))?;
    }
    if !zip {
        return Ok(HubExport { path: folder.to_string_lossy().into_owned(), skills: paths.len() as u32 });
    }
    let file = folder.with_extension("zip");
    let ok = Command::new("zip")
        .arg("-qr")
        .arg(&file)
        .arg(folder.file_name().unwrap_or_default())
        .current_dir(&dest)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let _ = std::fs::remove_dir_all(&folder);
    if !ok {
        return Err(t!("Couldn't make the zip file.", "zip 파일을 만들지 못했어요."));
    }
    Ok(HubExport { path: file.to_string_lossy().into_owned(), skills: paths.len() as u32 })
}

fn chrono_stamp() -> String {
    let out = Command::new("date").arg("+%Y%m%d-%H%M").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty());
    out.unwrap_or_else(|| now_ms().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claude() -> &'static Client {
        client("claude_code").expect("claude")
    }

    fn codex() -> &'static Client {
        client("codex").expect("codex")
    }

    fn stdio() -> Def {
        Def { command: Some("npx".into()), args: vec!["-y".into(), "@acme/docs-mcp".into()], url: None, env: vec![("REGION".into(), "eu".into())] }
    }

    #[test]
    fn json_merge_keeps_the_rest_and_comes_back_out() {
        let before = "{\n  \"numStartups\": 3,\n  \"mcpServers\": {\n    \"github\": { \"command\": \"gh-mcp\" }\n  },\n  \"projects\": {}\n}\n";
        let added = set_in(claude(), before, "docs", Some(&stdio())).expect("adds");
        assert!(added.contains("\"github\": { \"command\": \"gh-mcp\" }"), "{added}");
        let list = json_servers(&added, "mcpServers").expect("reads");
        let mut names: Vec<&str> = list.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["docs", "github"]);
        assert_eq!(list.iter().find(|(n, _)| n == "docs").map(|(_, d)| d.clone()), Some(stdio()));
        let v: Value = serde_json::from_str(&added).expect("json");
        assert_eq!(v["mcpServers"]["docs"]["type"], "stdio");
        assert_eq!(v["numStartups"], 3);
        let removed = set_in(claude(), &added, "docs", None).expect("removes");
        assert_eq!(removed, before);
        let replaced = set_in(claude(), &added, "github", Some(&Def { url: Some("https://mcp.acme.dev".into()), ..Def::default() })).expect("replaces");
        let v: Value = serde_json::from_str(&replaced).expect("json");
        assert_eq!(v["mcpServers"]["github"], json!({ "type": "http", "url": "https://mcp.acme.dev" }));
        assert!(replaced.find("\"github\"") < replaced.find("\"docs\""), "{replaced}");
    }

    #[test]
    fn toml_merge_keeps_comments_and_comes_back_out() {
        let before = "# mine\nmodel = \"gpt-5\"\n\n[mcp_servers.github]\ncommand = \"gh-mcp\" # keep\n";
        let added = set_in(codex(), before, "docs", Some(&stdio())).expect("adds");
        assert!(added.starts_with("# mine\nmodel = \"gpt-5\""), "{added}");
        assert!(added.contains("command = \"gh-mcp\" # keep"));
        let list = toml_servers(&added).expect("reads");
        assert_eq!(list.iter().find(|(n, _)| n == "docs").map(|(_, d)| d.clone()), Some(stdio()));
        let removed = set_in(codex(), &added, "docs", None).expect("removes");
        assert_eq!(toml_servers(&removed).expect("reads").len(), 1);
        assert!(removed.contains("# mine") && !removed.contains("docs"), "{removed}");
        let http = set_in(codex(), "", "remote", Some(&Def { url: Some("https://mcp.acme.dev".into()), ..Def::default() })).expect("http");
        assert!(http.contains("[mcp_servers.remote]\nurl = \"https://mcp.acme.dev\""), "{http}");
    }

    #[test]
    fn http_servers_use_each_agents_own_key() {
        let def = Def { url: Some("https://mcp.acme.dev".into()), ..Def::default() };
        let gemini = client("gemini").expect("gemini");
        assert_eq!(to_json(gemini, &def).expect("gemini"), json!({ "httpUrl": "https://mcp.acme.dev" }));
        assert!(to_json(client("claude_desktop").expect("desktop"), &def).is_err());
    }

    #[test]
    fn secrets_go_through_the_launcher_and_read_back() {
        let wrapped = wrap("docs", &stdio(), &["API_TOKEN".into()], Path::new("/x/threadline"), Path::new("/d"));
        assert_eq!(wrapped.command.as_deref(), Some("/x/threadline"));
        assert_eq!(wrapped.args[0], LAUNCHER);
        assert!(!wrapped.args.iter().any(|a| a.contains("secret-value")));
        let (real, secrets) = unwrap(&wrapped);
        assert_eq!(real, stdio());
        assert_eq!(secrets, ["API_TOKEN"]);
        assert_eq!(unwrap(&stdio()), (stdio(), Vec::new()));
    }

    #[test]
    fn the_diff_shows_only_what_changes_and_hides_secrets() {
        let before = "a\nb\nc\nd\ne\nf\n";
        let after = "a\nb\nc\nd\nX\nY\ne\nf\n";
        let (d, added, removed) = diff(before, after);
        assert_eq!((added, removed), (2, 0));
        assert!(d.contains(" b\n c\n d\n+X\n+Y\n e\n f\n"), "{d}");
        assert!(!d.contains(" a\n"));
        assert_eq!(mask("      \"API_TOKEN\": \"abc123\","), format!("      \"API_TOKEN\": \"{}\",", tl_core::secrets::HIDDEN));
        assert_eq!(mask("API_KEY = \"abc\""), format!("API_KEY = \"{}\"", tl_core::secrets::HIDDEN));
        assert_eq!(mask("  \"REGION\": \"eu\""), "  \"REGION\": \"eu\"");
    }

    #[test]
    fn reads_skill_front_matter() {
        let (name, desc) = front_matter("---\nname: pdf-tools\ndescription: \"Fill PDF forms\"\n---\nBody");
        assert_eq!(name.as_deref(), Some("pdf-tools"));
        assert_eq!(desc, "Fill PDF forms");
        assert_eq!(front_matter("No front matter").0, None);
        assert!(valid_name("pdf-tools") && !valid_name("../x") && !valid_name(""));
    }
}
