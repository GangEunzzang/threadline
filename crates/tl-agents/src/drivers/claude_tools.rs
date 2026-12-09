//! Which of the person's own Claude Code setup an agent run picks up.
//!
//! `--setting-sources project,local` keeps user hooks (which can rewrite replies), user plugins and
//! user permission rules out of runs, but it also drops the user's MCP servers (`~/.claude.json`) and
//! `~/.claude/{skills,agents,commands}`. "Tools" brings those back: the servers through `--mcp-config`,
//! the folders through `--add-dir` on a folder of links. Claude resolves links before checking write
//! permission, so the agent can read those folders but not change them.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use tl_core::machine::mcp_rule;
use tl_core::{AgentTool, AgentToolsView, ToolOrigin, UserTools};

const LINKED: [&str; 3] = ["skills", "agents", "commands"];

pub struct ClaudeSetup {
    user_tools: RwLock<UserTools>,
    allow_user_mcp: AtomicBool,
    home: Option<PathBuf>,
    /// Holds `.claude/{skills,agents,commands}` links to the person's own folders.
    links_dir: PathBuf,
}

impl ClaudeSetup {
    pub fn new(links_dir: PathBuf) -> Self {
        Self::with_home(std::env::var_os("HOME").map(PathBuf::from), links_dir)
    }

    pub fn with_home(home: Option<PathBuf>, links_dir: PathBuf) -> Self {
        Self { user_tools: RwLock::new(UserTools::default()), allow_user_mcp: AtomicBool::new(false), home, links_dir }
    }

    pub fn set(&self, mode: UserTools) {
        if let Ok(mut m) = self.user_tools.write() {
            *m = mode;
        }
    }

    pub fn set_allow_user_mcp(&self, on: bool) {
        self.allow_user_mcp.store(on, Ordering::Relaxed);
    }

    pub fn mode(&self) -> UserTools {
        self.user_tools.read().map(|m| *m).unwrap_or_default()
    }

    fn user_file(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join(".claude.json"))
    }

    fn user_dir(&self) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join(".claude"))
    }

    /// Arguments that decide which settings, servers and folders the run loads, and which of the
    /// person's MCP servers it may use without asking. Read-only runs never get extra tools.
    pub fn args(&self, read_only: bool) -> Vec<String> {
        let mode = self.mode();
        let user_servers = match (mode, self.user_file()) {
            (UserTools::Off, _) | (_, None) => Vec::new(),
            (_, Some(file)) => servers(&file),
        };
        let mut args = Vec::new();
        if mode != UserTools::All {
            args.extend(["--setting-sources".to_string(), "project,local".to_string()]);
        }
        if mode == UserTools::Tools {
            if let Some(file) = self.user_file().filter(|_| !user_servers.is_empty()) {
                args.push("--mcp-config".into());
                args.push(file.to_string_lossy().into_owned());
            }
            if self.link_user_folders() {
                args.push("--add-dir".into());
                args.push(self.links_dir.to_string_lossy().into_owned());
            }
        }
        if !read_only && self.allow_user_mcp.load(Ordering::Relaxed) {
            for (name, _) in &user_servers {
                args.push("--allowedTools".into());
                args.push(mcp_rule(name));
            }
        }
        args
    }

    fn link_user_folders(&self) -> bool {
        let Some(user) = self.user_dir() else { return false };
        let target = self.links_dir.join(".claude");
        let mut any = false;
        for name in LINKED {
            let from = user.join(name);
            let link = target.join(name);
            if !from.is_dir() {
                let _ = std::fs::remove_file(&link);
                continue;
            }
            if std::fs::read_link(&link).is_ok_and(|p| p == from) {
                any = true;
                continue;
            }
            let _ = std::fs::create_dir_all(&target);
            let _ = std::fs::remove_file(&link);
            any |= link_dir(&from, &link).is_ok();
        }
        any
    }

    /// What a run in `repo` will see. Secrets in server settings (env, headers, query strings) are never read out.
    pub fn view(&self, repo: Option<&Path>, allowed: Vec<String>) -> AgentToolsView {
        let mode = self.mode();
        let mut view = AgentToolsView { user_tools: mode, allowed, ..AgentToolsView::default() };
        if mode != UserTools::Off {
            if let Some(file) = self.user_file() {
                view.mcp_servers.extend(servers(&file).into_iter().map(|(name, detail)| AgentTool { rule: Some(mcp_rule(&name)), name, origin: ToolOrigin::User, detail }));
            }
            if let Some(dir) = self.user_dir() {
                view.skills.extend(skills(&dir.join("skills"), ToolOrigin::User));
            }
        }
        if let Some(repo) = repo {
            view.mcp_servers.extend(servers(&repo.join(".mcp.json")).into_iter().map(|(name, detail)| AgentTool { rule: Some(mcp_rule(&name)), name, origin: ToolOrigin::Project, detail }));
            view.skills.extend(skills(&repo.join(".claude").join("skills"), ToolOrigin::Project));
        }
        if let Some(settings) = self.user_dir().and_then(|d| read_json(&d.join("settings.json"))) {
            view.user_hooks = settings
                .get("hooks")
                .and_then(Value::as_object)
                .map(|h| h.values().filter_map(Value::as_array).map(|a| a.len() as u32).sum())
                .unwrap_or(0);
            view.user_plugins = settings
                .get("enabledPlugins")
                .and_then(Value::as_object)
                .map(|p| p.iter().filter(|(_, on)| on.as_bool() == Some(true)).map(|(k, _)| k.split('@').next().unwrap_or(k).to_string()).collect())
                .unwrap_or_default();
            view.user_rules = ["allow", "deny", "ask"]
                .iter()
                .filter_map(|k| settings.pointer(&format!("/permissions/{k}")).and_then(Value::as_array))
                .map(|a| a.len() as u32)
                .sum();
        }
        view
    }
}

#[cfg(unix)]
fn link_dir(from: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, link)
}

#[cfg(not(unix))]
fn link_dir(_from: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("folder links aren't supported here"))
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn servers(file: &Path) -> Vec<(String, String)> {
    let Some(v) = read_json(file) else { return Vec::new() };
    let Some(list) = v.get("mcpServers").and_then(Value::as_object) else { return Vec::new() };
    let mut out: Vec<(String, String)> = list
        .iter()
        .map(|(name, s)| {
            let detail = match s.get("url").and_then(Value::as_str) {
                Some(url) => url.split(['?', '#']).next().unwrap_or(url).split('/').take(3).collect::<Vec<_>>().join("/"),
                None => s.get("command").and_then(Value::as_str).map(|c| c.rsplit('/').next().unwrap_or(c).to_string()).unwrap_or_default(),
            };
            (name.clone(), detail)
        })
        .collect();
    out.sort();
    out
}

fn skills(dir: &Path, origin: ToolOrigin) -> Vec<AgentTool> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<AgentTool> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let body = std::fs::read_to_string(e.path().join("SKILL.md")).ok()?;
            Some(AgentTool { name, origin, detail: description(&body), rule: None })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn description(skill: &str) -> String {
    let Some(front) = skill.strip_prefix("---").and_then(|rest| rest.split("\n---").next()) else { return String::new() };
    front
        .lines()
        .find_map(|l| l.strip_prefix("description:"))
        .map(|d| d.trim().trim_matches(['"', '\'']).chars().take(160).collect())
        .unwrap_or_default()
}

/// The permission rule that would let the refused call through.
pub fn allow_rule(tool: &str, input: Option<&Value>) -> String {
    let field = |k: &str| input.and_then(|i| i.get(k)).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    match tool {
        "Bash" => match field("command").and_then(|c| c.split_whitespace().next()) {
            Some(word) => format!("Bash({word}:*)"),
            None => "Bash".into(),
        },
        "WebFetch" => match field("url").and_then(|u| u.split("://").nth(1)).and_then(|rest| rest.split(['/', '?', '#', ':']).next()).filter(|h| !h.is_empty()) {
            Some(host) => format!("WebFetch(domain:{host})"),
            None => "WebFetch".into(),
        },
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "Read" => match field("file_path").or_else(|| field("notebook_path")) {
            Some(path) if path.starts_with('/') => format!("{}(/{path})", if tool == "Read" { "Read" } else { "Edit" }),
            _ => tool.into(),
        },
        _ => tool.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-claude-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("test files");
        dir
    }

    #[test]
    fn rules_are_as_narrow_as_the_call() {
        assert_eq!(allow_rule("Bash", Some(&json!({"command": "npm run lint -- --fix"}))), "Bash(npm:*)");
        assert_eq!(allow_rule("WebFetch", Some(&json!({"url": "https://docs.rs/serde/latest?x=1"}))), "WebFetch(domain:docs.rs)");
        assert_eq!(allow_rule("Write", Some(&json!({"file_path": "/Users/me/notes.md"}))), "Edit(//Users/me/notes.md)");
        assert_eq!(allow_rule("mcp__pencil__get_guidelines", Some(&json!({}))), "mcp__pencil__get_guidelines");
        assert_eq!(allow_rule("Bash", None), "Bash");
    }

    #[test]
    fn modes_pick_what_the_run_loads() {
        let home = temp("home");
        std::fs::write(home.join(".claude.json"), r#"{"mcpServers":{"pencil":{"command":"/opt/pencil","env":{"TOKEN":"secret"}}}}"#).expect("test files");
        std::fs::create_dir_all(home.join(".claude/skills/tidy")).expect("test files");
        std::fs::write(home.join(".claude/skills/tidy/SKILL.md"), "---\nname: tidy\ndescription: \"Keeps things tidy\"\n---\nbody").expect("test files");
        std::fs::write(home.join(".claude/settings.json"), r#"{"hooks":{"Stop":[{},{}],"PreToolUse":[{}]},"enabledPlugins":{"vercel@x":true,"off@y":false},"permissions":{"allow":["Bash"]}}"#).expect("test files");
        let links = temp("links");
        let setup = ClaudeSetup::with_home(Some(home.clone()), links.clone());

        let args = setup.args(false);
        assert!(args.windows(2).any(|w| w[0] == "--setting-sources" && w[1] == "project,local"));
        assert!(args.windows(2).any(|w| w[0] == "--mcp-config" && w[1].ends_with(".claude.json")));
        assert!(args.windows(2).any(|w| w[0] == "--add-dir" && Path::new(&w[1]) == links));
        assert_eq!(std::fs::read_link(links.join(".claude/skills")).expect("test files"), home.join(".claude/skills"));
        assert!(!links.join(".claude/agents").exists(), "only folders the person has are linked");

        let view = setup.view(None, vec!["mcp__pencil".into()]);
        assert_eq!(view.mcp_servers, vec![AgentTool { name: "pencil".into(), origin: ToolOrigin::User, detail: "pencil".into(), rule: Some("mcp__pencil__*".into()) }]);
        assert_eq!(view.skills[0].detail, "Keeps things tidy");
        assert_eq!((view.user_hooks, view.user_plugins.clone(), view.user_rules), (3, vec!["vercel".to_string()], 1));
        assert!(!serde_json::to_string(&view).expect("test files").contains("secret"));

        assert!(!args.iter().any(|a| a == "--allowedTools"), "servers ask first unless allowed up front");
        setup.set_allow_user_mcp(true);
        assert!(setup.args(false).windows(2).any(|w| w[0] == "--allowedTools" && w[1] == "mcp__pencil__*"));
        assert!(!setup.args(true).iter().any(|a| a == "--allowedTools"), "read-only runs stay read-only");
        setup.set(UserTools::Off);
        assert_eq!(setup.args(false), vec!["--setting-sources", "project,local"]);
        assert!(setup.view(None, Vec::new()).mcp_servers.is_empty());
        setup.set(UserTools::All);
        assert_eq!(setup.args(false), vec!["--allowedTools", "mcp__pencil__*"], "everything loads; the up-front rule still applies");
    }
}
