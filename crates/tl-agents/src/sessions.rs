use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use tl_core::session::{SavedSession, SessionSummary, SessionTurn, Transcript, TurnRole};
use tl_core::session_search::{IndexedTurn, SessionChunk, SessionFile};

const MAX_TURNS: usize = 300;
const MAX_TEXT: usize = 4000;
const CODEX_SCAN: usize = 400;

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

pub fn claude_projects() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home().join(".claude")).join("projects")
}

pub fn codex_sessions() -> PathBuf {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".codex")).join("sessions")
}

/// How Claude Code names a folder's project directory.
pub fn project_dir_name(path: &str) -> String {
    path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// The root as given and as the system resolves it, since agents record the resolved path (/private/var for /var).
fn roots(root: &Path) -> Vec<String> {
    let mut out = vec![root.to_string_lossy().trim_end_matches('/').to_string()];
    if let Ok(real) = fs::canonicalize(root) {
        let real = real.to_string_lossy().trim_end_matches('/').to_string();
        if !out.contains(&real) {
            out.push(real);
        }
    }
    out
}

fn inside(cwd: &str, roots: &[String]) -> bool {
    roots.iter().any(|r| cwd == r || cwd.starts_with(&format!("{r}/")))
}

pub fn iso_ms(s: &str) -> Option<i64> {
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let time = time.trim_end_matches('Z');
    let time = time.split(['+']).next()?;
    let mut t = time.split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let min: i64 = t.next()?.parse().ok()?;
    let sec: f64 = t.next().unwrap_or("0").parse().ok()?;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400_000 + h * 3_600_000 + min * 60_000 + (sec * 1000.0) as i64)
}

fn clip(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_string();
    }
    format!("{}…", text.chars().take(max).collect::<String>().trim_end())
}

fn title_of(text: &str) -> String {
    clip(&tl_core::system_text::human_title(text), 80)
}

/// The first line as it was typed, which is what the search index keeps to name and classify a session later.
fn first_line(text: &str) -> String {
    clip(text.lines().find(|l| !l.trim().is_empty()).unwrap_or(""), 80)
}

fn lines(path: &Path) -> impl Iterator<Item = String> {
    fs::File::open(path).ok().into_iter().flat_map(|f| BufReader::new(f).lines().map_while(Result::ok))
}

fn modified_ms(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Text a person typed, leaving out tool results, command output and injected reminders.
fn human_text(content: &Value) -> Option<String> {
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => {
            if blocks.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result")) {
                return None;
            }
            blocks
                .iter()
                .filter(|b| matches!(b.get("type").and_then(Value::as_str), Some("text" | "input_text")))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .filter(|t| !t.trim_start().starts_with('<'))
                .collect::<Vec<_>>()
                .join("\n")
        }
        _ => return None,
    };
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.starts_with('<') || trimmed.starts_with("This session is being continued") {
        return None;
    }
    Some(trimmed.to_string())
}

fn tool_line(name: &str, input: Option<&Value>) -> String {
    let target = ["file_path", "path", "command", "pattern", "description"]
        .iter()
        .find_map(|k| input.and_then(|i| i.get(*k)).and_then(Value::as_str))
        .unwrap_or("");
    clip(&format!("{name} {target}"), 160)
}

#[derive(Default)]
struct Reading {
    id: String,
    title: Option<String>,
    first: Option<String>,
    /// The first message that says something in words, when the first is only links.
    worded: Option<String>,
    cwd: Option<String>,
    origin: Option<String>,
    branch: Option<String>,
    model: Option<String>,
    messages: u32,
    started: Option<i64>,
    updated: Option<i64>,
    turns: Vec<SessionTurn>,
    matched: bool,
    around: Option<u32>,
}

impl Reading {
    fn at(&mut self, stamp: Option<&str>) {
        if let Some(ms) = stamp.and_then(iso_ms) {
            self.started.get_or_insert(ms);
            self.updated = Some(ms);
        }
    }

    fn said(&mut self, role: TurnRole, text: String, query: &str) {
        if role != TurnRole::Tool {
            self.messages += 1;
        }
        if !query.is_empty() && text.to_lowercase().contains(query) {
            self.matched = true;
        }
        if role == TurnRole::User {
            if self.worded.is_none() && self.messages <= 12 && tl_core::system_text::says_something(&text) {
                self.worded = Some(text.clone());
            }
            if self.first.is_none() {
                self.first = Some(text.clone());
            }
        }
        // Read before the cut: what Threadline wrapped around a message can be longer than the part that is kept.
        let mut turn = SessionTurn::new(role, text);
        turn.text = clip(&turn.text, MAX_TEXT);
        self.turns.push(turn);
    }

    fn finish(self, agent: &str, path: &Path, query: &str) -> Option<Transcript> {
        if self.messages == 0 || (!query.is_empty() && !self.matched && !self.title.as_ref().is_some_and(|t| t.to_lowercase().contains(query))) {
            return None;
        }
        let newest = self.turns.len().saturating_sub(MAX_TURNS);
        let omitted = self.around.map(|n| n as usize).filter(|n| *n < newest).map_or(newest, |n| n.saturating_sub(MAX_TURNS / 3));
        let later = self.turns.len() - omitted - (self.turns.len() - omitted).min(MAX_TURNS);
        let system = self.first.as_deref().and_then(tl_core::system_text::system_run);
        let summary = SessionSummary {
            agent: agent.into(),
            id: self.id,
            system,
            title: self.title.map(|t| tl_core::system_text::shown_title(&t)).or_else(|| system.map(tl_core::system_text::run_label)).or_else(|| self.worded.as_deref().or(self.first.as_deref()).map(title_of)).unwrap_or_default(),
            cwd: self.cwd.unwrap_or_default(),
            origin: self.origin.unwrap_or_default(),
            branch: self.branch.filter(|b| !b.is_empty() && b != "HEAD"),
            model: self.model,
            messages: self.messages,
            started_ms: self.started.unwrap_or_else(|| modified_ms(path)),
            updated_ms: self.updated.unwrap_or_else(|| modified_ms(path)),
        };
        Some(Transcript { summary, turns: self.turns.into_iter().skip(omitted).take(MAX_TURNS).collect(), omitted: omitted as u32, later: later as u32 })
    }
}

fn claude_line(r: &mut Reading, v: &Value, query: &str) {
    let s = |k: &str| v.get(k).and_then(Value::as_str);
    match s("type") {
        Some("ai-title") => r.title = s("aiTitle").map(str::to_string),
        Some("summary") if r.title.is_none() => r.title = s("summary").map(str::to_string),
        Some(kind @ ("user" | "assistant")) => {
            if v.get("isSidechain").and_then(Value::as_bool) == Some(true) {
                return;
            }
            r.at(s("timestamp"));
            if r.cwd.is_none() {
                r.cwd = s("cwd").map(str::to_string);
            }
            if r.origin.is_none() {
                r.origin = s("entrypoint").map(str::to_string);
            }
            if let Some(b) = s("gitBranch") {
                r.branch = Some(b.to_string());
            }
            let content = v.pointer("/message/content").cloned().unwrap_or(Value::Null);
            if kind == "user" {
                if v.get("isMeta").and_then(Value::as_bool) == Some(true) || v.get("isCompactSummary").and_then(Value::as_bool) == Some(true) {
                    return;
                }
                if let Some(text) = human_text(&content) {
                    r.said(TurnRole::User, text, query);
                }
                return;
            }
            if let Some(m) = v.pointer("/message/model").and_then(Value::as_str).filter(|m| !m.starts_with('<')) {
                r.model = Some(m.to_string());
            }
            for b in content.as_array().into_iter().flatten() {
                match b.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(text) = b.get("text").and_then(Value::as_str).filter(|t| !t.trim().is_empty()) {
                            r.said(TurnRole::Agent, text.trim().to_string(), query);
                        }
                    }
                    Some("tool_use") => {
                        let name = b.get("name").and_then(Value::as_str).unwrap_or("Tool");
                        r.said(TurnRole::Tool, tool_line(name, b.get("input")), query);
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

pub fn read_claude(path: &Path, query: &str) -> Option<Transcript> {
    read_claude_around(path, query, None)
}

fn read_claude_around(path: &Path, query: &str, around: Option<u32>) -> Option<Transcript> {
    let query = query.trim().to_lowercase();
    let mut r = Reading { id: path.file_stem()?.to_string_lossy().into_owned(), around, ..Reading::default() };
    for line in lines(path) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        claude_line(&mut r, &v, &query);
    }
    r.finish("claude_code", path, &query)
}

pub fn claude_sessions(root: &Path, query: &str) -> Vec<SessionSummary> {
    let roots = roots(root);
    let names: Vec<String> = roots.iter().map(|r| project_dir_name(r)).collect();
    let Ok(dirs) = fs::read_dir(claude_projects()) else { return Vec::new() };
    let mut out = Vec::new();
    for dir in dirs.flatten() {
        let name = dir.file_name().to_string_lossy().into_owned();
        if !names.iter().any(|n| name == *n || name.starts_with(&format!("{n}-"))) {
            continue;
        }
        for file in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "jsonl")
                && let Some(t) = read_claude(&path, query)
                && inside(&t.summary.cwd, &roots)
            {
                out.push(t.summary);
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.updated_ms));
    out
}

const MAX_PROMPTS: usize = 400;
const MAX_FILES: usize = 400;

/// What a session file says was asked and written, read without parsing replies or tool output: session files grow to hundreds of megabytes.
pub fn read_claude_saved(path: &Path) -> Option<SavedSession> {
    let mut r = Reading { id: path.file_stem()?.to_string_lossy().into_owned(), ..Reading::default() };
    let (mut prompts, mut files): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for line in lines(path) {
        let asked = line.contains(r#""type":"user""#) && !line.contains(r#""tool_result""#);
        let wrote = line.contains(r#""tool_use""#) && ["Edit", "Write", "MultiEdit", "NotebookEdit"].iter().any(|t| line.contains(&format!(r#""name":"{t}""#)));
        let titled = line.contains(r#""type":"ai-title""#);
        if !(asked || wrote || titled) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        if titled {
            r.title = s("aiTitle").map(str::to_string).or(r.title);
            continue;
        }
        if v.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        r.at(s("timestamp"));
        if r.cwd.is_none() {
            r.cwd = s("cwd").map(str::to_string);
        }
        if r.origin.is_none() {
            r.origin = s("entrypoint").map(str::to_string);
        }
        if let Some(b) = s("gitBranch") {
            r.branch = Some(b.to_string());
        }
        let content = v.pointer("/message/content").cloned().unwrap_or(Value::Null);
        if s("type") == Some("user") {
            let meta = v.get("isMeta").and_then(Value::as_bool) == Some(true) || v.get("isCompactSummary").and_then(Value::as_bool) == Some(true);
            if let Some(text) = human_text(&content).filter(|_| !meta) {
                r.messages += 1;
                if prompts.len() < MAX_PROMPTS {
                    prompts.push(clip(&text, MAX_TEXT));
                }
            }
            continue;
        }
        for b in content.as_array().into_iter().flatten().filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use")) {
            let file = ["file_path", "notebook_path"].iter().find_map(|k| b.pointer(&format!("/input/{k}")).and_then(Value::as_str));
            if let Some(file) = file.filter(|f| files.len() < MAX_FILES && !files.iter().any(|x| x == f)) {
                files.push(file.to_string());
            }
        }
    }
    if prompts.is_empty() {
        return None;
    }
    let summary = SessionSummary {
        agent: "claude_code".into(),
        id: r.id,
        system: tl_core::system_text::system_run(&prompts[0]),
        title: r.title.map(|t| tl_core::system_text::shown_title(&t)).or_else(|| tl_core::system_text::system_run(&prompts[0]).map(tl_core::system_text::run_label)).unwrap_or_else(|| title_of(&prompts[0])),
        cwd: r.cwd.unwrap_or_default(),
        origin: r.origin.unwrap_or_default(),
        branch: r.branch.filter(|b| !b.is_empty() && b != "HEAD"),
        model: None,
        messages: r.messages,
        started_ms: r.started.unwrap_or_else(|| modified_ms(path)),
        updated_ms: modified_ms(path).max(r.updated.unwrap_or(0)),
    };
    Some(SavedSession { summary, prompts, files })
}

/// Sessions Claude Code saved for a folder and touched since `since_ms`; older files aren't opened.
pub fn claude_saved(root: &Path, since_ms: i64) -> Vec<SavedSession> {
    let roots = roots(root);
    let names: Vec<String> = roots.iter().map(|r| project_dir_name(r)).collect();
    let Ok(dirs) = fs::read_dir(claude_projects()) else { return Vec::new() };
    let mut out = Vec::new();
    for dir in dirs.flatten() {
        let name = dir.file_name().to_string_lossy().into_owned();
        if !names.iter().any(|n| name == *n || name.starts_with(&format!("{n}-"))) {
            continue;
        }
        for file in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "jsonl")
                && modified_ms(&path) >= since_ms
                && let Some(saved) = read_claude_saved(&path)
                && inside(&saved.summary.cwd, &roots)
            {
                out.push(saved);
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.summary.updated_ms));
    out
}

pub fn claude_transcript(id: &str) -> Option<Transcript> {
    claude_transcript_around(id, None)
}

pub fn claude_transcript_around(id: &str, around: Option<u32>) -> Option<Transcript> {
    let file = format!("{id}.jsonl");
    fs::read_dir(claude_projects()).ok()?.flatten().map(|d| d.path().join(&file)).find(|p| p.is_file()).and_then(|p| read_claude_around(&p, "", around))
}

fn codex_line(r: &mut Reading, v: &Value, query: &str) {
    let p = v.get("payload").cloned().unwrap_or(Value::Null);
    let s = |k: &str| p.get(k).and_then(Value::as_str);
    match v.get("type").and_then(Value::as_str) {
        Some("session_meta") => {
            r.id = s("id").or(s("session_id")).unwrap_or_default().to_string();
            r.cwd = s("cwd").map(str::to_string);
            r.origin = s("originator").map(str::to_string);
            r.branch = p.pointer("/git/branch").and_then(Value::as_str).map(str::to_string);
            r.at(s("timestamp"));
        }
        Some("turn_context") => {
            if let Some(m) = s("model") {
                r.model = Some(m.to_string());
            }
        }
        Some("response_item") => {
            r.at(v.get("timestamp").and_then(Value::as_str));
            match (s("type"), s("role")) {
                (Some("message"), Some("user")) => {
                    if let Some(text) = human_text(p.get("content").unwrap_or(&Value::Null)).filter(|t| !t.starts_with("# AGENTS.md")) {
                        r.said(TurnRole::User, text, query);
                    }
                }
                (Some("message"), Some("assistant")) => {
                    let text = p
                        .get("content")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|b| b.get("text").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !text.trim().is_empty() {
                        r.said(TurnRole::Agent, text.trim().to_string(), query);
                    }
                }
                (Some("function_call" | "custom_tool_call"), _) => {
                    let name = s("name").unwrap_or("tool");
                    let raw = s("arguments").or(s("input"));
                    let args = raw.and_then(|a| serde_json::from_str::<Value>(a).ok());
                    let calls = raw.filter(|_| args.is_none()).map(script_calls).unwrap_or_default();
                    if !calls.is_empty() {
                        for line in calls {
                            r.said(TurnRole::Tool, line, query);
                        }
                        return;
                    }
                    let input = args.as_ref().map(|a| match a.get("command") {
                        Some(Value::Array(parts)) => serde_json::json!({"command": parts.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")}),
                        _ => a.clone(),
                    });
                    r.said(TurnRole::Tool, tool_line(name, input.as_ref()), query);
                }
                _ => {}
            }
        }
        _ => {}
    }
}

/// A JavaScript string literal at the start of `text`, unescaped.
fn literal(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let quote = chars.next().filter(|q| matches!(q, '"' | '\'' | '`'))?;
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            c if c == quote => return Some(out),
            c => out.push(c),
        }
    }
    None
}

/// Codex 0.177 calls its tools from a short script (`tools.exec_command({cmd:"…"})`, `tools.apply_patch("…")`): one line for each call, named the way the other readers name them.
fn script_calls(script: &str) -> Vec<String> {
    const FILES: [(&str, &str); 3] = [("*** Update File: ", "Edit"), ("*** Add File: ", "Write"), ("*** Delete File: ", "Delete")];
    let mut out = Vec::new();
    let mut rest = script;
    while let Some(at) = rest.find("tools.") {
        rest = &rest[at + "tools.".len()..];
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let Some(args) = rest[name.len()..].strip_prefix('(') else { continue };
        match name.as_str() {
            "apply_patch" => {
                let patch = literal(args).unwrap_or_default();
                let files: Vec<String> = patch.lines().filter_map(|l| FILES.iter().find_map(|(mark, tool)| l.strip_prefix(mark).map(|f| format!("{tool} {}", f.trim())))).collect();
                if files.is_empty() {
                    out.push(name);
                } else {
                    out.extend(files.iter().map(|f| clip(f, 160)));
                }
            }
            "exec_command" => {
                let cmd = args.find("cmd").and_then(|i| args[i + 3..].trim_start_matches(['"', '\'']).trim_start().strip_prefix(':')).and_then(|v| literal(v.trim_start()));
                out.push(clip(&format!("Bash {}", cmd.unwrap_or_default()), 160));
            }
            _ => out.push(name),
        }
    }
    out
}

pub fn read_codex(path: &Path, query: &str) -> Option<Transcript> {
    read_codex_around(path, query, None)
}

fn read_codex_around(path: &Path, query: &str, around: Option<u32>) -> Option<Transcript> {
    let query = query.trim().to_lowercase();
    let mut r = Reading { around, ..Reading::default() };
    for line in lines(path) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        codex_line(&mut r, &v, &query);
    }
    if r.id.is_empty() {
        return None;
    }
    r.finish("codex", path, &query)
}

fn codex_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("rollout-")) && path.extension().is_some_and(|e| e == "jsonl") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&codex_sessions(), &mut out);
    out.sort();
    out.reverse();
    out
}

fn codex_cwd(path: &Path) -> Option<String> {
    let first = lines(path).next()?;
    let v: Value = serde_json::from_str(&first).ok()?;
    v.pointer("/payload/cwd").and_then(Value::as_str).map(str::to_string)
}

pub fn codex_list(root: &Path, query: &str) -> Vec<SessionSummary> {
    let roots = roots(root);
    let mut out: Vec<SessionSummary> = codex_files()
        .into_iter()
        .take(CODEX_SCAN)
        .filter(|p| codex_cwd(p).is_some_and(|c| inside(&c, &roots)))
        .filter_map(|p| read_codex(&p, query).map(|t| t.summary))
        .collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.updated_ms));
    out
}

pub fn codex_transcript(id: &str) -> Option<Transcript> {
    codex_transcript_around(id, None)
}

pub fn codex_transcript_around(id: &str, around: Option<u32>) -> Option<Transcript> {
    let suffix = format!("-{id}.jsonl");
    codex_files().into_iter().find(|p| p.to_string_lossy().ends_with(&suffix)).and_then(|p| read_codex_around(&p, "", around))
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn session_file(agent: &str, path: &Path) -> SessionFile {
    SessionFile { agent: agent.into(), path: path.to_string_lossy().into_owned(), size: file_size(path), mtime_ms: modified_ms(path) }
}

/// Every session file the agents saved for these folders or inside them, for the search index.
/// `cwd_of` answers a Codex file's folder when the caller already knows it, so the file isn't opened again.
pub fn session_files(folders: &[String], cwd_of: &dyn Fn(&str) -> Option<String>) -> Vec<SessionFile> {
    let roots: Vec<String> = folders.iter().flat_map(|f| roots(Path::new(f))).collect();
    let names: Vec<String> = roots.iter().map(|r| project_dir_name(r)).collect();
    let mut out = Vec::new();
    for dir in fs::read_dir(claude_projects()).into_iter().flatten().flatten() {
        let name = dir.file_name().to_string_lossy().into_owned();
        if !names.iter().any(|n| name == *n || name.starts_with(&format!("{n}-"))) {
            continue;
        }
        for file in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "jsonl") {
                out.push(session_file("claude_code", &path));
            }
        }
    }
    for path in codex_files() {
        let known = cwd_of(&path.to_string_lossy());
        if known.or_else(|| codex_cwd(&path)).is_some_and(|c| inside(&c, &roots)) {
            out.push(session_file("codex", &path));
        }
    }
    out
}

/// Whether a session that ran in `cwd` belongs to one of these folders.
pub fn in_folders(cwd: &str, folders: &[String]) -> bool {
    folders.iter().any(|f| inside(cwd, &roots(Path::new(f))))
}

/// Reads a session file's whole lines from byte `from`, numbering what was asked, said and called the way the transcript does.
/// Stops after about `budget` bytes, so a file of hundreds of megabytes is taken in over several calls.
pub fn read_chunk(agent: &str, path: &Path, from: u64, budget: u64) -> Option<SessionChunk> {
    use std::io::{Seek, SeekFrom};
    let mut file = fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut reader = BufReader::new(file);
    let mut r = Reading::default();
    if agent == "claude_code" {
        r.id = path.file_stem()?.to_string_lossy().into_owned();
    }
    let mut chunk = SessionChunk { end: from, ..SessionChunk::default() };
    let mut line = String::new();
    let mut break_after = false;
    loop {
        line.clear();
        let read = reader.read_line(&mut line).ok()?;
        if read == 0 || !line.ends_with('\n') {
            break;
        }
        chunk.end += read as u64;
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if chunk.end - from > budget {
            break_after = true;
        }
        if agent == "codex" {
            codex_line(&mut r, &v, "");
        } else {
            claude_line(&mut r, &v, "");
        }
        let at_ms = r.updated;
        chunk.turns.extend(r.turns.drain(..).map(|t| IndexedTurn { role: t.role, text: t.text, at_ms }));
        if break_after {
            break;
        }
    }
    chunk.id = Some(r.id).filter(|id| !id.is_empty());
    chunk.title = r.title;
    chunk.first = r.first.as_deref().map(first_line);
    chunk.cwd = r.cwd;
    chunk.origin = r.origin;
    chunk.branch = r.branch.filter(|b| !b.is_empty() && b != "HEAD");
    chunk.started_ms = r.started;
    chunk.updated_ms = r.updated;
    Some(chunk)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(name: &str, lines: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-sessions-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        let path = dir.join(name);
        fs::write(&path, lines.join("\n")).expect("write");
        path
    }

    #[test]
    fn a_chunk_numbers_turns_like_the_transcript_and_goes_on_from_where_it_stopped() {
        let first = [
            r#"{"type":"user","cwd":"/r","entrypoint":"cli","gitBranch":"main","timestamp":"2026-12-09T10:00:00Z","message":{"role":"user","content":"Let a code stack with free shipping."}}"#,
            r#"{"type":"assistant","cwd":"/r","timestamp":"2026-12-09T10:00:05Z","message":{"model":"m","content":[{"type":"text","text":"Free shipping now stacks."},{"type":"tool_use","name":"Edit","input":{"file_path":"coupon_service.py"}}]}}"#,
        ];
        let path = write("chunk.jsonl", &first);
        fs::write(&path, format!("{}\n", first.join("\n"))).expect("write");
        let chunk = read_chunk("claude_code", &path, 0, u64::MAX).expect("chunk");
        let whole = read_claude(&path, "").expect("transcript");
        assert_eq!(chunk.turns.iter().map(|t| (t.role, t.text.clone())).collect::<Vec<_>>(), whole.turns.iter().map(|t| (t.role, t.text.clone())).collect::<Vec<_>>());
        assert_eq!(chunk.turns.len(), 3);
        assert_eq!(chunk.cwd.as_deref(), Some("/r"));
        assert_eq!(chunk.first.as_deref(), Some("Let a code stack with free shipping."));
        assert_eq!(chunk.turns[1].at_ms, iso_ms("2026-12-09T10:00:05Z"));
        assert_eq!(chunk.end, fs::metadata(&path).expect("meta").len());

        let half = r#"{"type":"user","cwd":"/r","timestamp":"2026-12-09T10:01:00Z","message":{"role":"user","content":"Now add a test."}}"#;
        let mut grown = fs::read_to_string(&path).expect("read");
        grown.push_str(half);
        fs::write(&path, &grown).expect("write");
        let unfinished = read_chunk("claude_code", &path, chunk.end, u64::MAX).expect("chunk");
        assert!(unfinished.turns.is_empty());
        assert_eq!(unfinished.end, chunk.end);
        fs::write(&path, format!("{grown}\n")).expect("write");
        let more = read_chunk("claude_code", &path, chunk.end, u64::MAX).expect("chunk");
        assert_eq!(more.turns.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["Now add a test."]);
    }

    #[test]
    fn reads_iso_times() {
        assert_eq!(iso_ms("1970-01-01T00:00:01.500Z"), Some(1500));
        assert_eq!(iso_ms("2026-12-09T15:09:35.957Z"), Some(1_796_828_975_957));
        assert_eq!(project_dir_name("/private/tmp/a.b_c"), "-private-tmp-a-b-c");
    }

    #[test]
    fn reads_a_claude_session_without_tool_results_reminders_or_subagents() {
        let path = write(
            "s1.jsonl",
            &[
                r#"{"type":"user","cwd":"/r","entrypoint":"cli","gitBranch":"main","timestamp":"2026-12-09T10:00:00Z","message":{"role":"user","content":"Let a code stack with free shipping."}}"#,
                r#"{"type":"user","isMeta":true,"cwd":"/r","timestamp":"2026-12-09T10:00:01Z","message":{"role":"user","content":"<command-name>/model</command-name>"}}"#,
                r#"{"type":"assistant","cwd":"/r","timestamp":"2026-12-09T10:00:05Z","message":{"model":"claude-opus-4-5","content":[{"type":"text","text":"Free shipping now stacks."},{"type":"tool_use","name":"Edit","input":{"file_path":"coupon_service.py"}}]}}"#,
                r#"{"type":"user","cwd":"/r","timestamp":"2026-12-09T10:00:06Z","message":{"role":"user","content":[{"type":"tool_result","content":"ok"}]}}"#,
                r#"{"type":"assistant","isSidechain":true,"cwd":"/r","timestamp":"2026-12-09T10:00:07Z","message":{"content":[{"type":"text","text":"subagent says hi"}]}}"#,
                r#"{"type":"ai-title","aiTitle":"Coupon stacking rules","sessionId":"s1"}"#,
            ],
        );
        let t = read_claude(&path, "").expect("reads");
        assert_eq!(t.summary.title, "Coupon stacking rules");
        assert_eq!(t.summary.origin, "cli");
        assert_eq!(t.summary.branch.as_deref(), Some("main"));
        assert_eq!(t.summary.model.as_deref(), Some("claude-opus-4-5"));
        assert_eq!(t.summary.messages, 2);
        assert_eq!(t.summary.updated_ms - t.summary.started_ms, 6000);
        let roles: Vec<TurnRole> = t.turns.iter().map(|t| t.role).collect();
        assert_eq!(roles, vec![TurnRole::User, TurnRole::Agent, TurnRole::Tool]);
        assert_eq!(t.turns[2].text, "Edit coupon_service.py");
        assert!(read_claude(&path, "SHIPPING").is_some(), "search ignores case");
        assert!(read_claude(&path, "pineapple").is_none());
        let saved = read_claude_saved(&path).expect("reads");
        assert_eq!(saved.prompts, ["Let a code stack with free shipping."], "what the person typed; no tool results, reminders or replies");
        assert_eq!(saved.files, ["coupon_service.py"]);
        assert_eq!((saved.summary.title.as_str(), saved.summary.branch.as_deref(), saved.summary.cwd.as_str(), saved.summary.messages), ("Coupon stacking rules", Some("main"), "/r", 1));
        assert_eq!(SavedSession::from_transcript(t.clone()).files, saved.files, "the same as the full reader finds");
    }

    #[test]
    fn a_tools_own_run_is_marked_and_a_link_is_never_a_title() {
        let naming = write(
            "s-naming.jsonl",
            &[
                r#"{"type":"user","cwd":"/r","entrypoint":"sdk-cli","timestamp":"2026-12-09T10:00:00Z","message":{"role":"user","content":"Name this chat from the user's first request.\n\nRequest: stack coupons"}}"#,
                r#"{"type":"assistant","cwd":"/r","timestamp":"2026-12-09T10:00:05Z","message":{"model":"m","content":[{"type":"text","text":"Coupon stacking"}]}}"#,
            ],
        );
        let t = read_claude(&naming, "").expect("reads");
        assert_eq!(t.summary.system, Some(tl_core::system_text::SystemRun::Naming));
        assert!(!t.summary.title.contains("Name this chat"), "the tool's prompt is not the title: {}", t.summary.title);
        assert_eq!(read_chunk("claude_code", &naming, 0, u64::MAX).expect("chunk").first.as_deref(), Some("Name this chat from the user's first request."), "the index keeps the line as typed, to classify it later");

        let link = write(
            "s-link.jsonl",
            &[
                r#"{"type":"user","cwd":"/r","entrypoint":"cli","timestamp":"2026-12-09T10:00:00Z","message":{"role":"user","content":"file:///Users/mina/notes/plan.md\n\nTurn this plan into tasks"}}"#,
                r#"{"type":"assistant","cwd":"/r","timestamp":"2026-12-09T10:00:05Z","message":{"model":"m","content":[{"type":"text","text":"Three tasks."}]}}"#,
            ],
        );
        let t = read_claude(&link, "").expect("reads");
        assert_eq!((t.summary.title.as_str(), t.summary.system), ("Turn this plan into tasks", None));

        let later = write(
            "s-later.jsonl",
            &[
                r#"{"type":"user","cwd":"/r","entrypoint":"cli","timestamp":"2026-12-09T10:00:00Z","message":{"role":"user","content":"file:///Users/mina/notes/plan.md"}}"#,
                r#"{"type":"assistant","cwd":"/r","timestamp":"2026-12-09T10:00:05Z","message":{"model":"m","content":[{"type":"text","text":"Read it."}]}}"#,
                r#"{"type":"user","cwd":"/r","entrypoint":"cli","timestamp":"2026-12-09T10:00:09Z","message":{"role":"user","content":"Now list the next steps"}}"#,
            ],
        );
        assert_eq!(read_claude(&later, "").expect("reads").summary.title, "Now list the next steps", "the first message in words names it");
    }

    #[test]
    fn reads_a_codex_session() {
        let path = write(
            "rollout-x-abc.jsonl",
            &[
                r#"{"type":"session_meta","payload":{"id":"abc","cwd":"/r/sub","originator":"codex_cli_rs","timestamp":"2026-12-09T10:00:00Z"}}"#,
                r#"{"type":"turn_context","payload":{"model":"gpt-5.5"}}"#,
                r#"{"type":"response_item","timestamp":"2026-12-09T10:00:01Z","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}"#,
                r#"{"type":"response_item","timestamp":"2026-12-09T10:00:02Z","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Why is stock cached 60 s?"}]}}"#,
                r#"{"type":"response_item","timestamp":"2026-12-09T10:00:03Z","payload":{"type":"function_call","name":"shell","arguments":"{\"command\":[\"rg\",\"cache\"]}"}}"#,
                r#"{"type":"response_item","timestamp":"2026-12-09T10:00:04Z","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Because of the CDN."}]}}"#,
            ],
        );
        let t = read_codex(&path, "").expect("reads");
        assert_eq!(t.summary.id, "abc");
        assert_eq!(t.summary.title, "Why is stock cached 60 s?");
        assert_eq!(t.summary.messages, 2);
        assert_eq!(t.summary.model.as_deref(), Some("gpt-5.5"));
        assert_eq!(t.turns[1].text, "shell rg cache");
        assert!(inside("/r/sub", &["/r".to_string()]));
        assert!(!inside("/rr", &["/r".to_string()]));
    }
}
