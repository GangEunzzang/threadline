//! Agent rules: instruction files, skills, subagents and commands, the docs they point to, and where they apply.

use crate::docs::{frontmatter, headings, plain, title_of, TEST_DIRS};
use crate::map::FeatureMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};

/// How far links are followed from an instruction file.
pub const MAX_HOPS: u8 = 3;
const MAX_FILES: usize = 400;
const MAX_LINKS: usize = 80;
const MAX_RULES: usize = 12;
const LINE: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RuleLayer {
    /// The person's own agent settings on this Mac, for every repository.
    Global,
    /// Committed with the repository.
    Team,
    /// In the repository but the person's own, such as `CLAUDE.local.md`.
    Personal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Instructions,
    Skill,
    Agent,
    Command,
    /// A document an instruction file points to.
    Linked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RulePlace {
    Repo,
    /// An agent's settings folder under the home folder.
    Home,
    /// A folder outside the repository the person allowed.
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PointerVia {
    Link,
    Import,
    Path,
    Wiki,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PointerState {
    Ok,
    Missing,
    /// Outside the repository, in a folder nobody allowed yet.
    Ask,
    Refused,
    /// Looks like secrets; never read.
    Secret,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RulePointer {
    pub target: String,
    pub state: PointerState,
    pub via: PointerVia,
    pub line: u32,
    /// A folder rather than a file.
    pub folder: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleFile {
    /// Relative to the repository, `~/…` under the home folder, absolute elsewhere. Also its id.
    pub path: String,
    pub place: RulePlace,
    pub layer: RuleLayer,
    pub kind: RuleKind,
    pub title: String,
    pub summary: String,
    /// Short lines: imperative list items first, headings when there are few.
    pub rules: Vec<String>,
    pub links: Vec<RulePointer>,
    pub linked_from: Vec<String>,
    pub hops: u8,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub changed_ms: Option<i64>,
    /// Its declared scope: front matter paths or globs, or the folder it sits in. Empty means everywhere.
    pub applies: Vec<String>,
    /// `applies` is not empty.
    pub scoped: bool,
    /// Code paths the text names. They place the file near that code; they are not its scope.
    #[serde(default)]
    pub mentions: Vec<String>,
    pub areas: Vec<String>,
    pub agent: String,
    /// Listed on the Docs screen too.
    pub in_docs: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    Broken,
    /// Opposite instructions about the same thing.
    Conflict,
    /// The same rule in different words.
    Differs,
    Duplicate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FindingLine {
    pub file: String,
    pub line: u32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleFinding {
    pub id: String,
    pub kind: FindingKind,
    pub files: Vec<String>,
    /// Pairs of lines for conflicts and duplicates; the pointer's line for a broken one.
    pub lines: Vec<FindingLine>,
    /// How many pairs there are in all; `lines` shows the first few.
    pub count: u32,
    /// A broken pointer's target, and the file in the repository it most likely means.
    pub target: Option<String>,
    pub suggest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConsentAsk {
    pub folder: String,
    /// The rule files that point into it, with what they point at.
    pub pointers: Vec<FindingLine>,
}

/// Folders outside the repository the person answered for. Kept on this Mac.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RulesLocal {
    #[serde(default)]
    pub allowed: Vec<String>,
    #[serde(default)]
    pub refused: Vec<String>,
    /// Findings the person dismissed, by id.
    #[serde(default)]
    pub dismissed: Vec<String>,
    /// Agents get a pointer to `threadline context` when a session starts here.
    #[serde(default)]
    pub context_on_start: bool,
    /// Agent-written summaries by path, with the text hash they were written for.
    #[serde(default)]
    pub summaries: BTreeMap<String, (String, String)>,
    /// Groups of corrections the person dismissed, by id.
    #[serde(default)]
    pub corrections_dismissed: Vec<String>,
    /// Names an agent gave groups of corrections, by id.
    #[serde(default)]
    pub correction_names: BTreeMap<String, String>,
    /// Decision proposals dismissed or already written, by id.
    #[serde(default)]
    pub decisions_dismissed: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RulesView {
    pub files: Vec<RuleFile>,
    pub findings: Vec<RuleFinding>,
    pub asks: Vec<ConsentAsk>,
    pub allowed: Vec<String>,
    pub refused: Vec<String>,
    /// Pointers left unread because they look like secrets.
    pub secrets: Vec<FindingLine>,
    pub areas: Vec<String>,
    pub context_on_start: bool,
    /// A summary is being written for these paths.
    pub summarising: Vec<String>,
    /// An AGENTS.md is being drafted from the repository's conventions.
    pub drafting: bool,
    /// That draft is written and waits for review on the Docs screen.
    pub draft_ready: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stat {
    File,
    Dir,
    Missing,
}

pub struct FileText {
    pub text: String,
    pub changed_ms: Option<i64>,
}

/// The files a crawl may look at. Paths are absolute; `build` asks only for what its policy allows.
pub trait World {
    fn stat(&self, path: &str) -> Stat;
    fn read(&self, path: &str) -> Option<FileText>;
    /// File names directly inside a folder.
    fn children(&self, path: &str) -> Vec<String>;
}

const SKIP_DIRS: &[&str] = &["node_modules", "target", "dist", "build", "vendor", "coverage", "worktrees", "plugins", "projects", "cache", "todos", "shell-snapshots", "statsig", "ide", "sessions", "log", "logs", "tmp"];
const AGENT_HOMES: &[&str] = &[".claude", ".codex", ".gemini", ".cursor", ".agents"];
/// Dot-folders in a repository that hold agent instructions.
pub const RULE_DIRS: &[&str] = &[".claude", ".codex", ".cursor", ".github", ".agents", ".gemini", ".windsurf", ".opencode"];
const DOC_EXT: &[&str] = &["md", "mdx", "mdc", "markdown", "txt"];
const INDEX_NAMES: &[&str] = &["readme.md", "index.md", "_index.md", "agents.md", "claude.md"];

fn ext(name: &str) -> Option<String> {
    name.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase())
}

fn is_doc_file(path: &str) -> bool {
    ext(path).is_some_and(|e| DOC_EXT.contains(&e.as_str()))
}

/// Names that look like they hold secrets: never read, whatever the person allowed.
pub fn is_secret(path: &str) -> bool {
    path.split('/').filter(|s| !s.is_empty() && *s != "~").any(|seg| {
        let s = seg.to_ascii_lowercase();
        let bare = s.trim_start_matches(['_', '.']);
        let stem = bare.split('.').next().unwrap_or(bare);
        s.starts_with(".env")
            || matches!(s.as_str(), ".ssh" | ".gnupg" | ".aws" | ".kube" | ".netrc" | ".npmrc" | ".pypirc" | ".docker")
            || s.contains("secret")
            || s.contains("credential")
            || s.contains("password")
            || matches!(stem, "keys" | "key" | "apikeys" | "api-keys" | "api_keys" | "keychain" | "keychains" | "private-keys")
            || s.starts_with("id_rsa")
            || s.starts_with("id_ed25519")
            || ext(&s).is_some_and(|e| matches!(e.as_str(), "pem" | "key" | "p12" | "pfx" | "keystore" | "jks" | "asc" | "gpg"))
    })
}

fn agent_of(dir: Option<&str>, name: &str) -> &'static str {
    match (dir, name) {
        (Some(".claude"), _) => "Claude Code",
        (Some(".codex"), _) => "Codex",
        (Some(".gemini"), _) => "Gemini",
        (Some(".cursor"), _) | (_, ".cursorrules") => "Cursor",
        (Some(".windsurf"), _) | (_, ".windsurfrules") => "Windsurf",
        (Some(".github"), _) => "Copilot",
        (_, n) if n.starts_with("claude.") => "Claude Code",
        (_, n) if n.starts_with("gemini.") => "Gemini",
        (_, n) if n.starts_with("copilot-") => "Copilot",
        _ => "Any agent",
    }
}

fn instruction_name(name: &str) -> bool {
    matches!(name, "claude.md" | "agents.md" | "gemini.md" | "copilot-instructions.md" | "claude.local.md" | "agents.local.md" | "agents.override.md")
}

/// What a path is as an agent rule file, relative to the repository (or, with `home`, to the home folder).
pub fn classify(rel: &str, home: bool) -> Option<(RuleKind, RuleLayer, &'static str)> {
    let lower = rel.trim_start_matches("./").to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').collect();
    let name = *parts.last()?;
    let dirs = &parts[..parts.len() - 1];
    if is_secret(&lower) || dirs.iter().any(|d| SKIP_DIRS.contains(d) || TEST_DIRS.contains(d) || d.is_empty() || *d == "..") {
        return None;
    }
    let layer = |personal: bool| if home { RuleLayer::Global } else if personal { RuleLayer::Personal } else { RuleLayer::Team };
    let personal = name.contains(".local.");
    let dot = dirs.first().copied().filter(|d| d.starts_with('.'));
    let Some(dot) = dot else {
        if home || dirs.iter().any(|d| d.starts_with('.')) {
            return None;
        }
        if instruction_name(name) || (dirs.is_empty() && matches!(name, ".cursorrules" | ".windsurfrules" | ".clinerules")) {
            return Some((RuleKind::Instructions, layer(personal), agent_of(None, name)));
        }
        return None;
    };
    let known: &[&str] = if home { AGENT_HOMES } else { RULE_DIRS };
    if !known.contains(&dot) || dirs.iter().skip(1).any(|d| d.starts_with('.')) {
        return None;
    }
    let agent = agent_of(Some(dot), name);
    let md = ext(name).is_some_and(|e| matches!(e.as_str(), "md" | "mdc" | "mdx" | "markdown"));
    let inside = &dirs[1..];
    let kind = match inside {
        [] if instruction_name(name) => RuleKind::Instructions,
        ["rules", ..] | ["instructions", ..] if md && inside.len() <= 3 => RuleKind::Instructions,
        ["skills", _] if name == "skill.md" => RuleKind::Skill,
        ["agents", ..] if md && inside.len() <= 2 && name != "readme.md" => RuleKind::Agent,
        ["commands", ..] | ["prompts", ..] if md && inside.len() <= 3 && name != "readme.md" => RuleKind::Command,
        _ => return None,
    };
    Some((kind, layer(personal), agent))
}

/// A repository path that is a team rule file, so Docs lists it too. Personal files stay out of the shared index.
pub fn is_team_rule(rel: &str) -> bool {
    matches!(classify(rel, false), Some((_, RuleLayer::Team, _))) && ext(rel).is_some_and(|e| matches!(e.as_str(), "md" | "mdx" | "mdc" | "markdown"))
}

/// Where the repository and the home folder are, as absolute paths without a trailing slash.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub repo: String,
    pub home: Option<String>,
}

fn under<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    let dir = dir.trim_end_matches('/');
    if path == dir {
        return Some("");
    }
    path.strip_prefix(dir).and_then(|r| r.strip_prefix('/'))
}

impl Roots {
    /// A path as people read it: relative to the repository, `~/…` at home, absolute elsewhere.
    pub fn show(&self, abs: &str) -> String {
        if let Some(rel) = under(abs, &self.repo) {
            return rel.to_string();
        }
        match self.home.as_deref().and_then(|h| under(abs, h)) {
            Some("") => "~".into(),
            Some(rel) => format!("~/{rel}"),
            None => abs.to_string(),
        }
    }

    /// The absolute path a shown path stands for.
    pub fn abs(&self, shown: &str) -> String {
        if shown == "~" {
            return self.home.clone().unwrap_or_default();
        }
        if let Some(rel) = shown.strip_prefix("~/") {
            return format!("{}/{rel}", self.home.as_deref().unwrap_or(""));
        }
        if shown.starts_with('/') {
            return shown.to_string();
        }
        format!("{}/{shown}", self.repo)
    }

    fn place(&self, abs: &str) -> RulePlace {
        if under(abs, &self.repo).is_some() {
            return RulePlace::Repo;
        }
        let in_agent_home = self.home.as_deref().and_then(|h| under(abs, h)).is_some_and(|rel| AGENT_HOMES.iter().any(|a| under(rel, a).is_some()));
        if in_agent_home { RulePlace::Home } else { RulePlace::Outside }
    }
}

enum May {
    Yes,
    Secret,
    Refused,
    Ask,
}

fn may_read(abs: &str, roots: &Roots, local: &RulesLocal) -> May {
    if is_secret(&roots.show(abs)) {
        return May::Secret;
    }
    if roots.place(abs) != RulePlace::Outside {
        return May::Yes;
    }
    let listed = |list: &[String]| list.iter().any(|f| under(abs, &roots.abs(f)).is_some());
    if listed(&local.refused) {
        May::Refused
    } else if listed(&local.allowed) {
        May::Yes
    } else {
        May::Ask
    }
}

/// Names outside the repository that read like credentials. Wider than `is_secret`, which also judges the repository's own files.
fn secret_outside(shown: &str) -> bool {
    is_secret(shown)
        || shown.split('/').any(|seg| {
            let s = seg.to_ascii_lowercase();
            let words: Vec<&str> = s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
            let pair = |a: &str, b: &[&str]| words.windows(2).any(|w| w[0] == a && b.contains(&w[1]));
            !words.contains(&"design")
                && (words.iter().any(|w| matches!(*w, "token" | "tokens" | "oauth" | "apikey" | "apikeys" | "passwd" | "passwords" | "htpasswd"))
                    || pair("api", &["key", "keys"])
                    || pair("service", &["account"])
                    || pair("private", &["key", "keys"])
                    || pair("access", &["key", "keys", "token"]))
        })
}

/// Whether a target outside the repository is something a rule file sends a reader to: a document, or a path written as a folder.
/// A data or settings file is not, a bare name may be anything, and a tool's hidden folder is that tool's own.
fn readable_outside(shown: &str, folder: bool) -> bool {
    if is_doc_file(shown) && !folder {
        return true;
    }
    folder && !shown.split('/').any(|seg| seg.starts_with('.') && seg.len() > 1)
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).filter(|d| !d.is_empty()).unwrap_or("/")
}

/// The folder to ask for: the vault or repository the target sits in, else its own folder. Never the home folder itself.
fn ask_folder(target: &str, folder: bool, roots: &Roots, world: &dyn World) -> String {
    let home = roots.home.as_deref().unwrap_or("");
    let start = if folder { target } else { parent(target) };
    let mut at = start;
    let mut depth = 0;
    while at != "/" && at != home && depth < 12 {
        if world.stat(&format!("{at}/.obsidian")) == Stat::Dir || world.stat(&format!("{at}/.git")) != Stat::Missing {
            return at.to_string();
        }
        at = parent(at);
        depth += 1;
    }
    if start == home || start == "/" { target.to_string() } else { start.to_string() }
}

/// `path` with `.` and `..` resolved; None when it climbs above the root.
fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pointer {
    pub raw: String,
    pub via: PointerVia,
    pub line: u32,
    /// Written so that a missing target is a mistake rather than a guess at a path.
    pub sure: bool,
}

/// Marks of a path written as a pattern (`<slug>.md`, `{id}/`, `$HOME/…`, `*.md`): it names no file.
const PLACEHOLDER: [char; 10] = ['*', '{', '}', '$', '=', '|', '\\', '<', '>', '…'];

fn path_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '~' | '@' | '+' | '(' | ')' | '[' | ']')
}

fn clean(token: &str) -> &str {
    let t = token.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | ',' | ';' | ':' | '*' | '<' | '>' | '!' | '?'));
    let t = t.trim_end_matches(['.', ')', ']', '·']);
    t.trim_start_matches(['(', '['])
}

/// A token read as a path: anchored (`~/`, `./`, `../`), a folder (`a/b/`), or a doc (`a/b.md`, `CLAUDE.md`).
fn as_path(token: &str) -> Option<(String, bool)> {
    let mut t = clean(token).to_string();
    if t.is_empty() || t.contains("://") || t.starts_with("www.") || t.contains(PLACEHOLDER) || ["...", "YYYY", "XXX", "xxx"].iter().any(|p| t.contains(p)) || t.starts_with('@') || t.starts_with('-') {
        return None;
    }
    if t.contains(char::is_whitespace) && !(is_doc_file(&t) || t.ends_with('/')) {
        return None;
    }
    // Korean particles stick to a path: cut after the extension, or after a name in Latin letters.
    if let Some(cut) = PARTICLES.iter().find_map(|p| t.strip_suffix(p).filter(|head| head.chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '/'))) {
        t = cut.to_string();
    }
    for e in DOC_EXT {
        if let Some(at) = t.to_ascii_lowercase().rfind(&format!(".{e}"))
            && t[at + e.len() + 1..].chars().all(|c| !c.is_ascii())
            && !t[at + e.len() + 1..].is_empty()
        {
            t.truncate(at + e.len() + 1);
        }
    }
    if let Some((head, tail)) = t.rsplit_once(':')
        && !tail.is_empty()
        && tail.chars().all(|c| c.is_ascii_digit() || c == '-')
    {
        t = head.to_string();
    }
    let anchored = t.starts_with("~/") || t.starts_with("./") || t.starts_with("../");
    let folder = t.ends_with('/') && t.trim_end_matches('/').contains(|c: char| c.is_alphanumeric());
    let doc = is_doc_file(&t) && !t.ends_with('/');
    let named = t.rsplit('/').next().is_some_and(|n| n.split('.').next().is_some_and(|s| s.chars().any(|c| c.is_alphabetic())));
    if anchored && (folder || doc || !t.trim_start_matches("~/").is_empty()) {
        return Some((t, true));
    }
    if (t.contains('/') && (folder || doc) || doc && named) && !t.starts_with('/') {
        return Some((t, false));
    }
    if t.starts_with('/') && (doc || folder) && t.matches('/').count() >= 2 {
        return Some((t, false));
    }
    None
}

fn without_urls(text: &str) -> String {
    text.split_whitespace().filter(|w| !w.contains("://") && !w.contains("www.")).collect::<Vec<_>>().join(" ")
}

/// Every place a rule file points to: Markdown links, wiki links, `@path` imports and plain paths. Code blocks are skipped.
pub fn pointers(text: &str) -> Vec<Pointer> {
    let (_, body) = frontmatter(text);
    let offset = text.lines().count().saturating_sub(body.lines().count()) as u32;
    let mut out: Vec<Pointer> = Vec::new();
    let mut push = |raw: String, via: PointerVia, line: u32, sure: bool| {
        if !raw.is_empty() && out.len() < MAX_LINKS && !out.iter().any(|p: &Pointer| p.raw == raw) {
            out.push(Pointer { raw, via, line, sure });
        }
    };
    let mut fence = false;
    for (i, line) in body.lines().enumerate() {
        let n = offset + i as u32 + 1;
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let mut rest = t;
        while let Some(at) = rest.find("](") {
            let after = &rest[at + 2..];
            let Some(end) = after.find(')') else { break };
            let target = after[..end].trim().trim_matches(['<', '>']).split_whitespace().next().unwrap_or("").split('#').next().unwrap_or("");
            let lower = target.to_ascii_lowercase();
            let image = [".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp"].iter().any(|e| lower.ends_with(e));
            if !target.is_empty() && !lower.contains("://") && !lower.starts_with("mailto:") && !image {
                push(target.to_string(), PointerVia::Link, n, true);
            }
            rest = &after[end..];
        }
        let mut rest = t;
        while let Some(at) = rest.find("[[") {
            let after = &rest[at + 2..];
            let Some(end) = after.find("]]") else { break };
            let target = after[..end].split('|').next().unwrap_or("").split('#').next().unwrap_or("").trim();
            if !target.is_empty() {
                push(if is_doc_file(target) { target.to_string() } else { format!("{target}.md") }, PointerVia::Wiki, n, false);
            }
            rest = &after[end + 2..];
        }
        // Outside code spans: imports and bare paths. Inside: paths only.
        for (k, part) in t.split('`').enumerate() {
            let code = k % 2 == 1;
            if code {
                if let Some((p, sure)) = as_path(part.trim()) {
                    push(p, PointerVia::Path, n, sure);
                }
                continue;
            }
            let part = without_urls(part);
            let mut cut = false;
            let mut tokens: Vec<(&str, bool)> = Vec::new();
            let mut start = 0;
            for (at, c) in part.char_indices().chain([(part.len(), ' ')]) {
                if c.is_whitespace() || !path_char(c) {
                    let pattern = PLACEHOLDER.contains(&c);
                    if at > start {
                        tokens.push((&part[start..at], cut || pattern));
                    }
                    cut = pattern;
                    start = at + c.len_utf8();
                }
            }
            for token in tokens.into_iter().filter(|(_, pattern)| !pattern).map(|(t, _)| t) {
                if let Some(import) = token.strip_prefix('@') {
                    let import = clean(import);
                    let anchored = import.starts_with("~/") || import.starts_with("./") || import.starts_with("../") || import.starts_with('/');
                    if anchored || is_doc_file(import) {
                        push(import.to_string(), PointerVia::Import, n, true);
                    }
                    continue;
                }
                if token.contains("](") || token.starts_with("[[") {
                    continue;
                }
                if let Some((p, sure)) = as_path(token) {
                    push(p, PointerVia::Path, n, sure);
                }
            }
        }
    }
    out
}

fn list_marker(line: &str) -> Option<&str> {
    let t = line.trim_start();
    for m in ["- [ ] ", "- [x] ", "- ", "* ", "+ "] {
        if let Some(rest) = t.strip_prefix(m) {
            return Some(rest);
        }
    }
    let (n, rest) = t.split_once(". ")?;
    (!n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit())).then_some(rest)
}

const NEGATIVE: &[&str] = &["never", "don't", "do not", "must not", "mustn't", "avoid", "forbidden", "no ", "not allowed", "금지", "않는다", "않아", "않음", "하지 않", "하지 말", "말 것", "마라", "안 된다", "쓰지 않"];
const POSITIVE: &[&str] = &["always", "must", "required", "prefer", "only", "use ", "필수", "의무", "반드시", "항상", "한다", "쓴다", "우선"];
const VERBS: &[&str] = &[
    "use", "run", "keep", "add", "write", "prefer", "avoid", "never", "always", "do", "don't", "follow", "read", "check", "put", "name", "call", "return", "test", "commit", "make", "ask", "update", "create", "place", "wrap", "split", "group", "remove", "delete", "ensure", "verify", "start", "stop",
    "open", "close", "import", "export", "handle", "log", "raise", "throw", "format", "lint", "document", "record", "prefix", "suffix", "set", "leave", "treat", "push", "merge", "branch", "rebase", "fix", "report", "say", "explain", "show", "pass", "store", "save", "load", "validate", "reuse", "only",
];

/// Whether `lower` has the keyword: ASCII words on word boundaries (`use` is not in "warehouse"), Korean endings anywhere.
fn says(lower: &str, word: &str) -> bool {
    let w = word.trim();
    if !w.is_ascii() {
        return lower.contains(w);
    }
    lower.match_indices(w).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + w.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric()) && !after.is_some_and(|c| c.is_alphanumeric())
    })
}

/// One instruction a rule file gives, as a list item reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
    pub line: u32,
    pub text: String,
    score: u8,
    negative: bool,
    words: Vec<String>,
}

fn shorten(text: &str) -> String {
    let text = text.trim().trim_end_matches([':', ',', ';', '.']).trim();
    let mut cut = text.len();
    for sep in [" — ", " - ", " – ", ". ", " (", ": "] {
        if let Some(at) = text.find(sep)
            && text[..at].chars().count() >= 14
        {
            cut = cut.min(at);
        }
    }
    let head = text[..cut].trim();
    if head.chars().count() <= LINE {
        return head.to_string();
    }
    let short: String = head.chars().take(LINE).collect();
    let at = short.rfind(' ').filter(|a| *a > LINE / 2).unwrap_or(short.len());
    format!("{}…", short[..at].trim_end_matches([',', '.', ';', ':']))
}

const STOP: &[&str] = &["the", "a", "an", "to", "of", "in", "on", "for", "and", "or", "is", "are", "be", "with", "that", "this", "it", "as", "at", "by", "from", "all", "any", "every", "you", "your", "when", "before", "after", "etc", "등", "및", "또는", "것", "수"];
const PARTICLES: &[&str] = &["에서는", "에서", "에는", "으로", "에게", "까지", "부터", "은", "는", "이", "가", "을", "를", "에", "의", "로", "와", "과", "도", "만"];

fn words(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for w in lower.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()) {
        let mut w = w.to_string();
        if !w.is_ascii() {
            for p in PARTICLES {
                if w.chars().count() > p.chars().count() + 1 && w.ends_with(p) {
                    w.truncate(w.len() - p.len());
                    break;
                }
            }
        } else if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
            w.pop();
        }
        let polar = ["never", "always", "must", "not", "don", "dont", "avoid", "no", "only", "forbidden", "required", "금지", "필수", "의무", "반드시", "항상", "절대", "t"].contains(&w.as_str());
        if !polar && !STOP.contains(&w.as_str()) && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// Each instruction a rule file gives, with its line.
pub fn rule_lines(text: &str) -> Vec<(u32, String)> {
    statements(text).into_iter().map(|s| (s.line, s.text)).collect()
}

/// The instructions in a rule file: list items that read as an order, most of them short.
pub fn statements(text: &str) -> Vec<Statement> {
    let (_, body) = frontmatter(text);
    let offset = text.lines().count().saturating_sub(body.lines().count()) as u32;
    let mut out = Vec::new();
    let mut fence = false;
    // The last instruction kept, as (indent, score, negative): a named definition nested under it is part of that rule.
    let mut above: Option<(usize, u8, bool)> = None;
    for (i, line) in body.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let Some(item) = list_marker(line).filter(|_| !fence) else {
            if !t.is_empty() && indent == 0 {
                above = None;
            }
            continue;
        };
        let read = plain(item);
        let lower = read.to_lowercase();
        if read.chars().filter(|c| c.is_alphabetic()).count() < 6 {
            continue;
        }
        if let Some((at, score, negative)) = above
            && indent > at
        {
            let named = item.trim_start().strip_prefix('`').and_then(|r| r.split_once('`')).is_some_and(|(name, rest)| !name.trim().is_empty() && rest.trim_start().starts_with([':', '-', '—', '–', '=', '→']));
            if named {
                out.push(Statement { line: offset + i as u32 + 1, text: shorten(&read), score, negative, words: words(&read) });
            }
            continue;
        }
        let negative = NEGATIVE.iter().any(|w| says(&lower, w));
        let strong = negative || POSITIVE.iter().any(|w| says(&lower, w)) || lower.contains("절대") || lower.contains("최소");
        let first = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').find(|w| !w.is_empty()).unwrap_or("");
        let imperative = VERBS.contains(&first) || lower.trim_end_matches(['.', ')']).ends_with('다') || lower.ends_with("것") || lower.ends_with("할 것.");
        let lead = item.trim_start().starts_with("**");
        let pointer_only = match item.find("](") {
            Some(at) => {
                let open = item[..at].rfind('[').unwrap_or(at);
                let close = item[at..].find(')').map(|c| at + c + 1).unwrap_or(item.len());
                plain(&item[..open]).chars().count() < 28 && plain(&item[close..]).chars().count() < 28 && !strong
            }
            None => false,
        };
        let score = u8::from(strong) * 2 + u8::from(imperative) + u8::from(lead) + u8::from(item.contains("**") && (strong || imperative));
        if score == 0 || pointer_only {
            if above.is_some_and(|(at, _, _)| indent <= at) {
                above = None;
            }
            continue;
        }
        above = Some((indent, score, negative));
        out.push(Statement { line: offset + i as u32 + 1, text: shorten(&read), score, negative, words: words(&read) });
    }
    out
}

const SECRET_KEYS: &str = r"(?i)\b(password|passwd|pwd|secret|token|api[_-]?key|access[_-]?key|비밀번호|암호)\b(\s*[:=]\s*)(\S+)";
const DB_URL: &str = r"(?i)\b(?:jdbc:)?(?:mysql|mariadb|postgres|postgresql|mongodb(?:\+srv)?|redis|rediss|mssql|sqlserver|amqp|amqps|oracle|sqlite|ssh|sftp|ftp)://[^\s`'\x22)>\]]+";
const URL_LOGIN: &str = r"(?i)\b[a-z][a-z0-9+.-]*://[^\s/@:]+:[^\s/@]+@[^\s`'\x22)>\]]+";
const IPV4: &str = r"\b(?:\d{1,3}\.){3}\d{1,3}(?::\d{2,5})?\b";
const HOST: &str = r"(?i)\b(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+(?:amazonaws\.com|rds\.[a-z0-9-]+\.[a-z]+|internal|local|lan|corp|database\.windows\.net|cloudapp\.azure\.com|supabase\.co|example)(?::\d{2,5})?\b";
const HOST_WORDS: &str = r"(?i)\b(host|hostname|server|database|db|endpoint|port|rds|bastion|ssh|tunnel|dsn|호스트|접속|서버|포트)\b";
const NAMED_HOST: &str = r"(?i)\b(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.){2,}[a-z]{2,}(?::\d{2,5})?\b";
const FILE_ENDINGS: &[&str] = &["md", "mdx", "py", "ts", "tsx", "js", "jsx", "json", "yml", "yaml", "toml", "rs", "go", "java", "kt", "rb", "sh", "sql", "txt", "html", "css", "lock", "xml", "ini", "cfg", "env", "pem"];
pub const MASK: &str = "•••";

fn pattern(cell: &'static std::sync::OnceLock<regex::Regex>, source: &str) -> &'static regex::Regex {
    cell.get_or_init(|| regex::Regex::new(source).expect("a fixed pattern"))
}

/// A line with what looks like connection details masked: database addresses, logins in URLs, IP addresses, internal host names and values of password-like keys.
pub fn redact(text: &str) -> String {
    use std::sync::OnceLock;
    static KEYS: OnceLock<regex::Regex> = OnceLock::new();
    static DB: OnceLock<regex::Regex> = OnceLock::new();
    static LOGIN: OnceLock<regex::Regex> = OnceLock::new();
    static IP: OnceLock<regex::Regex> = OnceLock::new();
    static KNOWN: OnceLock<regex::Regex> = OnceLock::new();
    static WORDS: OnceLock<regex::Regex> = OnceLock::new();
    static NAMED: OnceLock<regex::Regex> = OnceLock::new();
    let mut out = pattern(&DB, DB_URL).replace_all(text, MASK).into_owned();
    out = pattern(&LOGIN, URL_LOGIN).replace_all(&out, MASK).into_owned();
    out = pattern(&KEYS, SECRET_KEYS).replace_all(&out, |c: &regex::Captures| format!("{}{}{MASK}", &c[1], &c[2])).into_owned();
    out = pattern(&IP, IPV4).replace_all(&out, MASK).into_owned();
    out = pattern(&KNOWN, HOST).replace_all(&out, MASK).into_owned();
    if pattern(&WORDS, HOST_WORDS).is_match(&out) {
        out = pattern(&NAMED, NAMED_HOST)
            .replace_all(&out, |c: &regex::Captures| {
                let host = &c[0];
                let end = host.rsplit('.').next().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase();
                if FILE_ENDINGS.contains(&end.as_str()) { host.to_string() } else { MASK.to_string() }
            })
            .into_owned();
    }
    out
}

/// The line names a host, a login or a secret value.
pub fn sensitive(text: &str) -> bool {
    redact(text) != text
}

/// A rule file's key rules: its strongest instructions in the order written, then headings when there are few.
pub fn key_rules(text: &str) -> Vec<String> {
    let all = statements(text);
    let mut ranked: Vec<&Statement> = all.iter().collect();
    ranked.sort_by_key(|s| std::cmp::Reverse(s.score));
    ranked.truncate(MAX_RULES);
    ranked.sort_by_key(|s| s.line);
    let mut out: Vec<String> = Vec::new();
    for s in ranked {
        if !out.contains(&s.text) {
            out.push(s.text.clone());
        }
    }
    if out.len() < 3 {
        for (_, h) in headings(text).into_iter().filter(|(l, _)| (2..=3).contains(l)) {
            let h = shorten(&h);
            if out.len() < 4 && !out.contains(&h) {
                out.push(h);
            }
        }
    }
    out
}

/// A list value in front matter, written inline (`a, b` or `["a", "b"]`) or as `- item` lines.
fn front_list(text: &str, keys: &[&str]) -> Vec<String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = body.strip_prefix("---\n").or_else(|| body.strip_prefix("---\r\n")) else { return Vec::new() };
    let Some(end) = rest.find("\n---") else { return Vec::new() };
    let mut out = Vec::new();
    let mut inside = false;
    let item = |s: &str| s.trim().trim_matches(|c| matches!(c, '"' | '\'' | '[' | ']')).trim().to_string();
    for line in rest[..end].lines() {
        if let Some(v) = line.trim_start().strip_prefix("- ").filter(|_| inside && line.starts_with([' ', '\t', '-'])) {
            out.push(item(v));
            continue;
        }
        inside = false;
        if let Some((k, v)) = line.split_once(':')
            && keys.contains(&k.trim().to_ascii_lowercase().as_str())
        {
            inside = true;
            out.extend(v.split(',').map(item));
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// A named part of the code a rule can apply to: a map area, or a folder of the code such as `app/notification`.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub name: String,
    pub paths: Vec<String>,
    pub from_map: bool,
}

const CONTAINERS: &[&str] = &["app", "apps", "src", "packages", "crates", "services", "api", "modules", "domains", "lib", "libs", "internal", "pkg", "cmd", "features", "plugins", "worker", "workers"];

fn key(name: &str) -> String {
    crate::doc_index::name_key(name)
}

/// The map's areas, then the folders of code directly under `app/`, `src/`, `packages/` and the like.
pub fn areas(map: &FeatureMap, files: &[String]) -> Vec<Area> {
    let mut out: Vec<Area> = map.areas.iter().map(|a| Area { name: a.name.clone(), paths: a.screens.iter().flat_map(|s| s.files.iter().cloned()).collect(), from_map: true }).collect();
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for f in files {
        let parts: Vec<&str> = f.split('/').collect();
        if parts.len() >= 3 && CONTAINERS.contains(&parts[0]) && !parts[1].starts_with(['_', '.']) {
            *counts.entry((parts[1].to_string(), format!("{}/{}", parts[0], parts[1]))).or_default() += 1;
        }
    }
    for ((name, path), n) in counts {
        if n < 2 {
            continue;
        }
        match out.iter_mut().find(|a| key(&a.name) == key(&name)) {
            Some(a) if !a.from_map => a.paths.push(path),
            Some(_) => {}
            None => out.push(Area { name, paths: vec![path], from_map: false }),
        }
    }
    out
}

fn overlaps(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim_end_matches('/'), b.trim_end_matches('/'));
    a == b || a.starts_with(&format!("{b}/")) || b.starts_with(&format!("{a}/"))
}

/// Whether a scope written as a folder, a file or a glob covers `path`.
pub fn covers(scope: &str, path: &str) -> bool {
    if !scope.contains('*') {
        return overlaps(scope, path);
    }
    fn seg(p: &str, s: &str) -> bool {
        match p.split_once('*') {
            None => p == s,
            Some((head, tail)) => s.starts_with(head) && s.len() >= head.len() + tail.trim_start_matches('*').len() && s.ends_with(tail.rsplit('*').next().unwrap_or("")),
        }
    }
    fn go(p: &[&str], s: &[&str]) -> bool {
        match p.split_first() {
            None => true,
            Some((&"**", rest)) => (0..=s.len()).any(|i| go(rest, &s[i..])),
            Some((first, rest)) => s.split_first().is_some_and(|(sf, sr)| seg(first, sf) && go(rest, sr)),
        }
    }
    let p: Vec<&str> = scope.trim_matches('/').split('/').collect();
    let s: Vec<&str> = path.trim_matches('/').split('/').collect();
    go(&p, &s) || (0..s.len()).any(|i| go(&p, &s[..i]))
}

pub struct Inputs<'a> {
    pub world: &'a dyn World,
    pub roots: &'a Roots,
    /// Possible rule files, absolute: the repository's and the agents' own folders under home.
    pub candidates: &'a [String],
    pub local: &'a RulesLocal,
    /// Every file in the repository, relative to its root.
    pub files: &'a [String],
    pub map: &'a FeatureMap,
}

#[derive(Default)]
pub struct Built {
    pub files: Vec<RuleFile>,
    pub findings: Vec<RuleFinding>,
    pub asks: Vec<ConsentAsk>,
    pub secrets: Vec<FindingLine>,
    pub areas: Vec<Area>,
    /// Each file's text by its shown path.
    pub texts: HashMap<String, String>,
}

struct Visit {
    abs: String,
    kind: RuleKind,
    layer: RuleLayer,
    agent: &'static str,
    hops: u8,
    from: Option<String>,
}

fn id_of(kind: FindingKind, parts: &[&str]) -> String {
    format!("{}-{}", format!("{kind:?}").to_lowercase(), crate::doc_index::text_hash(&parts.join("\n")))
}

/// Where a pointer written in `from` may lead, most likely first.
fn candidates_for(from: &str, p: &Pointer, roots: &Roots, local: &RulesLocal) -> Vec<String> {
    let raw = p.raw.trim_end_matches('/');
    let home = roots.home.as_deref().unwrap_or("");
    let mut out: Vec<String> = Vec::new();
    let mut add = |path: String| {
        if let Some(n) = normalize(&path)
            && !out.contains(&n)
        {
            out.push(n);
        }
    };
    if let Some(rest) = raw.strip_prefix("~/") {
        add(format!("{home}/{rest}"));
        return out;
    }
    if raw.starts_with('/') {
        if under(raw, &roots.repo).is_some() || (!home.is_empty() && under(raw, home).is_some()) {
            add(raw.to_string());
        } else {
            add(format!("{}{raw}", roots.repo));
        }
        return out;
    }
    add(format!("{}/{raw}", parent(from)));
    let base = match roots.place(from) {
        RulePlace::Repo => roots.repo.clone(),
        RulePlace::Home => {
            let rel = under(from, home).unwrap_or("");
            format!("{home}/{}", rel.split('/').next().unwrap_or(""))
        }
        RulePlace::Outside => local.allowed.iter().map(|f| roots.abs(f)).find(|f| under(from, f).is_some()).unwrap_or_else(|| parent(from).to_string()),
    };
    add(format!("{base}/{raw}"));
    add(format!("{}/{raw}", roots.repo));
    out
}

/// Reads every rule file and what it points to, a few hops deep, within what the person allowed.
pub fn build(inputs: Inputs) -> Built {
    let Inputs { world, roots, candidates, local, files, map } = inputs;
    let index = crate::doc_index::RepoIndex::new(files);
    let mut queue: VecDeque<Visit> = VecDeque::new();
    let mut seeds: Vec<Visit> = candidates
        .iter()
        .filter_map(|abs| {
            let (rel, home) = match under(abs, &roots.repo) {
                Some(rel) => (rel, false),
                None => (under(abs, roots.home.as_deref()?)?, true),
            };
            let (kind, layer, agent) = classify(rel, home)?;
            Some(Visit { abs: abs.clone(), kind, layer, agent, hops: 0, from: None })
        })
        .collect();
    seeds.sort_by(|a, b| (a.layer, a.kind, &a.abs).cmp(&(b.layer, b.kind, &b.abs)));
    let mut seen: HashMap<String, String> = seeds.iter().map(|s| (s.abs.to_lowercase(), s.abs.clone())).collect();
    queue.extend(seeds);

    let all_areas = areas(map, files);
    let mut built = Built { areas: all_areas.clone(), ..Built::default() };
    let mut asks: BTreeMap<String, Vec<FindingLine>> = BTreeMap::new();
    let mut linked_from: HashMap<String, Vec<String>> = HashMap::new();
    let mut stated: Vec<(String, RuleLayer, Vec<Statement>)> = Vec::new();

    while let Some(v) = queue.pop_front() {
        if built.files.len() >= MAX_FILES {
            break;
        }
        if !matches!(may_read(&v.abs, roots, local), May::Yes) {
            continue;
        }
        let Some(read) = world.read(&v.abs) else { continue };
        let shown = roots.show(&v.abs);
        let place = roots.place(&v.abs);
        let mut links: Vec<RulePointer> = Vec::new();
        let mut segments: Vec<String> = Vec::new();
        for p in pointers(&read.text) {
            let folder_like = p.raw.ends_with('/');
            let folders: Vec<&str> = p.raw.split('/').filter(|s| !s.is_empty() && !s.starts_with(['~', '.'])).collect();
            let named = if folder_like || folders.len() < 2 { folders.len() } else { folders.len() - 1 };
            segments.extend(folders[..named].iter().filter(|s| !s.contains('.')).map(|s| key(s)));
            let cands = candidates_for(&v.abs, &p, roots, local);
            let Some(first) = cands.first().cloned() else { continue };
            let mut found: Option<(String, Stat)> = None;
            let mut blocked: Option<(String, PointerState)> = None;
            let mut ignored = false;
            for c in &cands {
                let outside = roots.place(c) == RulePlace::Outside;
                let shown_c = roots.show(c);
                if outside && !readable_outside(&shown_c, folder_like) {
                    ignored = true;
                    continue;
                }
                if outside && secret_outside(&shown_c) {
                    blocked = blocked.or(Some((c.clone(), PointerState::Secret)));
                    continue;
                }
                match may_read(c, roots, local) {
                    May::Yes => {
                        let stat = world.stat(c);
                        if stat != Stat::Missing {
                            found = Some((c.clone(), stat));
                            break;
                        }
                    }
                    May::Secret => blocked = blocked.or(Some((c.clone(), PointerState::Secret))),
                    May::Refused => blocked = blocked.or(Some((c.clone(), PointerState::Refused))),
                    May::Ask => blocked = blocked.or(Some((c.clone(), PointerState::Ask))),
                }
            }
            if found.is_none()
                && p.via != PointerVia::Link
                && place == RulePlace::Repo
                && p.raw.contains('/')
            {
                let tail = format!("/{}", p.raw.trim_start_matches("./").trim_end_matches('/'));
                let hits: Vec<&&str> = index.named(tail.rsplit('/').next().unwrap_or("")).iter().filter(|f| f.ends_with(&tail)).collect();
                if hits.len() == 1 {
                    found = Some((format!("{}/{}", roots.repo, hits[0]), Stat::File));
                }
            }
            match (found, blocked) {
                (Some((abs, stat)), _) => {
                    let abs = seen.get(&abs.to_lowercase()).cloned().unwrap_or(abs);
                    if abs == v.abs {
                        continue;
                    }
                    let target = roots.show(&abs);
                    if links.iter().any(|l| l.target == target) {
                        continue;
                    }
                    links.push(RulePointer { target: target.clone(), state: PointerState::Ok, via: p.via, line: p.line, folder: stat == Stat::Dir });
                    let follow: Vec<String> = match stat {
                        Stat::Dir => world.children(&abs).into_iter().filter(|n| INDEX_NAMES.contains(&n.to_ascii_lowercase().as_str())).map(|n| format!("{abs}/{n}")).take(2).collect(),
                        _ if is_doc_file(&abs) => vec![abs.clone()],
                        _ => Vec::new(),
                    };
                    for next in follow {
                        linked_from.entry(roots.show(&next)).or_default().push(shown.clone());
                        if v.hops < MAX_HOPS && !seen.contains_key(&next.to_lowercase()) && matches!(may_read(&next, roots, local), May::Yes) {
                            seen.insert(next.to_lowercase(), next.clone());
                            queue.push_back(Visit { abs: next, kind: RuleKind::Linked, layer: v.layer, agent: v.agent, hops: v.hops + 1, from: Some(shown.clone()) });
                        }
                    }
                }
                (None, Some((abs, state))) if cands.first() == Some(&abs) || p.sure => {
                    let target = roots.show(&abs);
                    if links.iter().any(|l| l.target == target) {
                        continue;
                    }
                    links.push(RulePointer { target: target.clone(), state, via: p.via, line: p.line, folder: folder_like });
                    let line = FindingLine { file: shown.clone(), line: p.line, text: target };
                    match state {
                        PointerState::Secret if !built.secrets.iter().any(|s| s.text == line.text) => built.secrets.push(line),
                        PointerState::Ask => {
                            let asked = asks.entry(ask_folder(&abs, folder_like, roots, world)).or_default();
                            if !asked.iter().any(|a| a.text == line.text) {
                                asked.push(line);
                            }
                        }
                        _ => {}
                    }
                }
                (None, _) if ignored => {}
                (None, _) => {
                    let anchored_dir = !p.sure && p.raw.contains('/') && world.stat(&format!("{}/{}", parent(&first), "")) != Stat::Missing && world.stat(parent(&first)) == Stat::Dir && place == RulePlace::Repo && is_doc_file(&p.raw);
                    if !(p.sure || anchored_dir) || p.via == PointerVia::Wiki {
                        continue;
                    }
                    let target = roots.show(&first);
                    if links.iter().any(|l| l.target == target) {
                        continue;
                    }
                    links.push(RulePointer { target: target.clone(), state: PointerState::Missing, via: p.via, line: p.line, folder: folder_like });
                    let name = target.rsplit('/').next().unwrap_or(&target).to_string();
                    let same = index.named(&name);
                    let suggest = (same.len() == 1 && place == RulePlace::Repo).then(|| same[0].to_string());
                    built.findings.push(RuleFinding { id: id_of(FindingKind::Broken, &[&shown, &target]), kind: FindingKind::Broken, files: vec![shown.clone()], lines: vec![FindingLine { file: shown.clone(), line: p.line, text: p.raw.clone() }], count: 1, target: Some(target), suggest });
                }
            }
        }

        let rel = under(&v.abs, &roots.repo);
        let mut applies: Vec<String> = front_list(&read.text, &["paths", "globs", "applyto", "apply_to"]);
        if v.kind == RuleKind::Instructions
            && let Some(rel) = rel
        {
            let dirs: Vec<&str> = rel.split('/').collect();
            let dirs = &dirs[..dirs.len() - 1];
            if !dirs.is_empty() && !dirs[0].starts_with('.') {
                applies.push(format!("{}/", dirs.join("/")));
            }
        }
        let scoped = !applies.is_empty();
        let mut mentions: Vec<String> = Vec::new();
        if !scoped {
            let applies = &mut mentions;
            let m = crate::doc_index::mentions(rel.unwrap_or("x.md"), &read.text);
            let doc = rel.unwrap_or("x.md");
            for (found, is_file) in m.paths.iter().filter_map(|p| index.resolve(doc, p)).filter(|(found, _)| found != doc) {
                let shown_path = if is_file { found } else { format!("{found}/") };
                if !crate::docs::is_markdown(&shown_path) && !applies.contains(&shown_path) && applies.len() < 12 {
                    applies.push(shown_path);
                }
            }
            for l in links.iter().filter(|l| l.folder && l.state == PointerState::Ok && !l.target.starts_with(['~', '/'])) {
                let dir = format!("{}/", l.target.trim_end_matches('/'));
                if !applies.contains(&dir) && applies.len() < 12 {
                    applies.push(dir);
                }
            }
        }
        segments.extend(shown.split('/').rev().skip(1).map(key));
        let mut in_areas: Vec<String> = Vec::new();
        for a in &all_areas {
            let k = key(&a.name);
            let by_path = applies.iter().chain(&mentions).any(|s| a.paths.iter().any(|p| covers(s, p)));
            let by_name = k.len() >= 3 && segments.contains(&k);
            if (by_path || by_name) && !in_areas.contains(&a.name) && in_areas.len() < 12 {
                in_areas.push(a.name.clone());
            }
        }

        let (fields, _) = frontmatter(&read.text);
        let named = crate::docs::field(&fields, "name").map(str::to_string);
        let title = match v.kind {
            RuleKind::Skill => named.unwrap_or_else(|| shown.rsplit('/').nth(1).unwrap_or(&shown).to_string()),
            RuleKind::Agent | RuleKind::Command => named.unwrap_or_else(|| shown.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(n, _)| n.to_string()).unwrap_or_else(|| shown.clone())),
            _ => {
                let name = shown.rsplit('/').next().unwrap_or(&shown);
                let t = title_of(&shown, &read.text);
                if t.is_empty() || name.rsplit_once('.').is_some_and(|(stem, _)| stem == t) { name.to_string() } else { t }
            }
        };
        let mut summary = crate::doc_index::summary(&read.text);
        if let Some((hash, text)) = local.summaries.get(&shown)
            && *hash == crate::doc_index::text_hash(&read.text)
        {
            summary = text.clone();
        }
        let summary = redact(&summary);
        if v.kind == RuleKind::Instructions {
            stated.push((shown.clone(), v.layer, statements(&read.text)));
        }
        built.files.push(RuleFile {
            path: shown.clone(),
            place,
            layer: v.layer,
            kind: v.kind,
            title,
            summary,
            rules: key_rules(&read.text).iter().map(|r| redact(r)).collect(),
            links,
            linked_from: v.from.clone().into_iter().collect(),
            hops: v.hops,
            changed_ms: read.changed_ms,
            applies,
            scoped,
            mentions,
            areas: in_areas,
            agent: v.agent.to_string(),
            in_docs: rel.is_some_and(|r| crate::docs::is_markdown(r) && (is_team_rule(r) || !r.split('/').any(|p| p.starts_with('.')))),
        });
        built.texts.insert(shown, read.text);
    }

    for f in &mut built.files {
        if let Some(from) = linked_from.get(&f.path) {
            for p in from {
                if !f.linked_from.contains(p) && *p != f.path {
                    f.linked_from.push(p.clone());
                }
            }
        }
    }
    built.asks = asks.into_iter().map(|(folder, pointers)| ConsentAsk { folder: roots.show(&folder), pointers }).collect();
    built.findings.extend(compare(&stated));
    built.findings.retain(|f| !local.dismissed.contains(&f.id));
    built.findings.sort_by(|a, b| (a.kind, &a.files, &a.target).cmp(&(b.kind, &b.files, &b.target)));
    built
}

fn overlap(a: &[String], b: &[String]) -> f32 {
    let shared = a.iter().filter(|w| b.contains(w)).count() as f32;
    let all = (a.len() + b.len()) as f32 - shared;
    if all == 0.0 { 0.0 } else { shared / all }
}

const EXAMPLES: usize = 4;

/// Instructions two files both give: word for word, in different words, or against each other.
fn compare(stated: &[(String, RuleLayer, Vec<Statement>)]) -> Vec<RuleFinding> {
    let mut out = Vec::new();
    for (i, (file_a, _, a)) in stated.iter().enumerate() {
        for (file_b, _, b) in &stated[i + 1..] {
            let mut groups: BTreeMap<FindingKind, Vec<(&Statement, &Statement)>> = BTreeMap::new();
            for x in a.iter().filter(|s| s.words.len() >= 3) {
                let best = b.iter().filter(|s| s.words.len() >= 3).map(|y| (overlap(&x.words, &y.words), y)).max_by(|l, r| l.0.total_cmp(&r.0));
                let Some((score, y)) = best else { continue };
                let kind = if score >= 0.99 && x.negative == y.negative {
                    FindingKind::Duplicate
                } else if score >= 0.6 && x.negative != y.negative {
                    FindingKind::Conflict
                } else if score >= 0.6 {
                    FindingKind::Differs
                } else {
                    continue;
                };
                groups.entry(kind).or_default().push((x, y));
            }
            for (kind, pairs) in groups {
                let lines = pairs.iter().take(EXAMPLES).flat_map(|(x, y)| [FindingLine { file: file_a.clone(), line: x.line, text: x.text.clone() }, FindingLine { file: file_b.clone(), line: y.line, text: y.text.clone() }]).collect();
                out.push(RuleFinding { id: id_of(kind, &[file_a, file_b]), kind, files: vec![file_a.clone(), file_b.clone()], lines, count: pairs.len() as u32, target: None, suggest: None });
            }
        }
    }
    out
}

/// Why a rule file applies somewhere, strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    /// Its own scope covers the place.
    Scope,
    /// It names a path there.
    Path,
    /// It names the area.
    Area,
    Everywhere,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleHere {
    pub path: String,
    pub title: String,
    pub layer: RuleLayer,
    pub kind: RuleKind,
    pub fit: Fit,
    pub rules: Vec<String>,
}

/// The rule files that apply to these paths or this area, most specific first.
pub fn rules_for(files: &[RuleFile], paths: &[String], area: Option<&str>) -> Vec<RuleHere> {
    let mut out: Vec<(Fit, u8, RuleHere)> = Vec::new();
    for f in files {
        let touches = |scope: &String| paths.iter().any(|p| covers(scope, p));
        if f.kind == RuleKind::Linked && f.place == RulePlace::Repo {
            continue;
        }
        // A file of the person's own setup (home folder, or a folder they allowed) is about every repository: a path or
        // an area it happens to name is no sign it is about this place. Only a scope it declares puts it here.
        let own = f.place == RulePlace::Repo;
        let fit = if f.scoped && f.applies.iter().any(touches) {
            Fit::Scope
        } else if own && f.mentions.iter().any(touches) {
            Fit::Path
        } else if own && area.is_some_and(|a| f.areas.iter().any(|x| key(x) == key(a))) {
            Fit::Area
        } else if f.kind == RuleKind::Instructions && !f.scoped {
            Fit::Everywhere
        } else {
            continue;
        };
        let layer = match f.layer {
            RuleLayer::Personal => 0,
            RuleLayer::Team => 1,
            RuleLayer::Global => 2,
        };
        out.push((fit, layer, RuleHere { path: f.path.clone(), title: f.title.clone(), layer: f.layer, kind: f.kind, fit, rules: f.rules.clone() }));
    }
    out.sort_by(|a, b| (a.0, a.2.kind == RuleKind::Linked, a.1, &a.2.path).cmp(&(b.0, b.2.kind == RuleKind::Linked, b.1, &b.2.path)));
    out.into_iter().map(|(_, _, r)| r).collect()
}

/// The prompt for an AGENTS.md drafted from what the repository already does.
pub fn starter_prompt(files: &[String]) -> String {
    let top: Vec<&str> = files.iter().filter(|f| !f.contains('/')).map(String::as_str).take(40).collect();
    format!(
        "This repository has no instructions for coding agents yet. Read the code and write an AGENTS.md at the repository root.\n\nKeep it under 60 lines. Sections: what the project is (one paragraph), how to run, test and lint it (exact commands from the repository's own scripts), the layout (which folder holds what), and conventions you can see in the code (naming, layering, error handling, tests). Write only what the code shows; no generic advice.\n\nFiles at the root: {}\n\nEnd your reply with a ```docs block holding a JSON array with one item: {{\"path\": \"AGENTS.md\", \"reason\": \"…\", \"content\": \"…\"}}.",
        top.join(", ")
    )
}

/// The prompt for a short summary of one rule file.
pub fn summary_prompt(path: &str, text: &str) -> String {
    let text: String = text.chars().take(12_000).collect();
    format!("Summarise this instruction file for a person skimming a list of rules. Reply with one or two plain sentences, at most 220 characters, in the language the file is written in. Say what it makes an agent do, not what it is.\n\n{path}\n\n{text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(HashMap<String, String>);

    impl World for Fake {
        fn stat(&self, path: &str) -> Stat {
            if self.0.contains_key(path) {
                Stat::File
            } else if self.0.keys().any(|k| k.starts_with(&format!("{path}/"))) {
                Stat::Dir
            } else {
                Stat::Missing
            }
        }
        fn read(&self, path: &str) -> Option<FileText> {
            self.0.get(path).map(|t| FileText { text: t.clone(), changed_ms: Some(1) })
        }
        fn children(&self, path: &str) -> Vec<String> {
            self.0.keys().filter_map(|k| k.strip_prefix(&format!("{path}/"))).filter(|r| !r.contains('/')).map(String::from).collect()
        }
    }

    fn roots() -> Roots {
        Roots { repo: "/w/repo".into(), home: Some("/home/me".into()) }
    }

    fn world(files: &[(&str, &str)]) -> Fake {
        Fake(files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect())
    }

    fn run(w: &Fake, local: &RulesLocal) -> Built {
        let r = roots();
        let candidates: Vec<String> = w.0.keys().cloned().collect();
        let files: Vec<String> = w.0.keys().filter_map(|k| under(k, &r.repo).map(String::from)).collect();
        build(Inputs { world: w, roots: &r, candidates: &candidates, local, files: &files, map: &FeatureMap::default() })
    }

    fn file<'a>(b: &'a Built, path: &str) -> &'a RuleFile {
        b.files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("{path} not in {:?}", b.files.iter().map(|f| &f.path).collect::<Vec<_>>()))
    }

    #[test]
    fn classifies_rule_files_by_place_and_layer() {
        let c = |p: &str| classify(p, false).map(|(k, l, _)| (k, l));
        assert_eq!(c("AGENTS.md"), Some((RuleKind::Instructions, RuleLayer::Team)));
        assert_eq!(c("mobile/CLAUDE.md"), Some((RuleKind::Instructions, RuleLayer::Team)));
        assert_eq!(c(".claude/CLAUDE.md"), Some((RuleKind::Instructions, RuleLayer::Team)));
        assert_eq!(c(".claude/CLAUDE.local.md"), Some((RuleKind::Instructions, RuleLayer::Personal)));
        assert_eq!(c("CLAUDE.local.md"), Some((RuleKind::Instructions, RuleLayer::Personal)));
        assert_eq!(c(".github/copilot-instructions.md"), Some((RuleKind::Instructions, RuleLayer::Team)));
        assert_eq!(c(".github/instructions/api.instructions.md"), Some((RuleKind::Instructions, RuleLayer::Team)));
        assert_eq!(c(".cursor/rules/style.mdc"), Some((RuleKind::Instructions, RuleLayer::Team)));
        assert_eq!(c(".claude/skills/refactor/SKILL.md"), Some((RuleKind::Skill, RuleLayer::Team)));
        assert_eq!(c(".claude/agents/reviewer.md"), Some((RuleKind::Agent, RuleLayer::Team)));
        assert_eq!(c(".claude/commands/ship.md"), Some((RuleKind::Command, RuleLayer::Team)));
        assert_eq!(c(".codex/prompts/review.md"), Some((RuleKind::Command, RuleLayer::Team)));
        for no in [".claude/worktrees/a/CLAUDE.md", ".claude/skills/refactor/notes.md", ".github/PULL_REQUEST_TEMPLATE.md", "node_modules/x/AGENTS.md", "e2e/fixtures/shop/AGENTS.md", "docs/guide.md", ".vscode/CLAUDE.md", ".claude/settings.json"] {
            assert_eq!(c(no), None, "{no}");
        }
        assert_eq!(classify(".claude/CLAUDE.md", true).map(|(k, l, _)| (k, l)), Some((RuleKind::Instructions, RuleLayer::Global)));
        assert_eq!(classify(".claude/skills/ship/SKILL.md", true).map(|(k, l, _)| (k, l)), Some((RuleKind::Skill, RuleLayer::Global)));
        assert_eq!(classify("AGENTS.md", true), None, "only the agents' own folders count at home");
        assert_eq!(classify(".claude/plugins/x/skills/y/SKILL.md", true), None);
        assert!(is_team_rule(".claude/skills/refactor/SKILL.md") && !is_team_rule(".claude/CLAUDE.local.md") && !is_team_rule("README.md"));
    }

    #[test]
    fn reads_links_imports_plain_paths_and_wiki_links() {
        let text = "---\nname: x\n---\n# Rules\nSee [style](../docs/style.md#naming) and ![shot](a.png) and [site](https://x.y/a.md).\n@docs/convention.md and @~/.claude/extra.md but not @anthropic-ai/sdk or me@mail.com.\nRead `~/vault/harness/_bootstrap.md` first, then `docs/DESIGN.md`·`CLAUDE.md`.\nKeep ~/vault/harness/_secrets/ closed. Paths like `src/app/main.py` or `npm run dev` are not docs.\nNotes in projects/billing/ and [[decisions/storage|Storage]].\n```\n@docs/ignored.md [x](ignored.md)\n```\n한글 문장 속 docs/guide.md에 붙은 조사.";
        let got: Vec<(String, PointerVia, bool)> = pointers(text).into_iter().map(|p| (p.raw, p.via, p.sure)).collect();
        let has = |raw: &str, via: PointerVia, sure: bool| assert!(got.contains(&(raw.to_string(), via, sure)), "{raw} {via:?} in {got:?}");
        has("../docs/style.md", PointerVia::Link, true);
        has("docs/convention.md", PointerVia::Import, true);
        has("~/.claude/extra.md", PointerVia::Import, true);
        has("~/vault/harness/_bootstrap.md", PointerVia::Path, true);
        has("docs/DESIGN.md", PointerVia::Path, false);
        has("CLAUDE.md", PointerVia::Path, false);
        has("~/vault/harness/_secrets/", PointerVia::Path, true);
        has("projects/billing/", PointerVia::Path, false);
        has("decisions/storage.md", PointerVia::Wiki, false);
        has("docs/guide.md", PointerVia::Path, false);
        for no in ["a.png", "https://x.y/a.md", "anthropic-ai/sdk", "docs/ignored.md", "ignored.md", "src/app/main.py", "mail.com"] {
            assert!(!got.iter().any(|(r, _, _)| r == no), "{no} in {got:?}");
        }
        assert_eq!(pointers(text).iter().find(|p| p.raw == "../docs/style.md").map(|p| p.line), Some(5));
    }

    #[test]
    fn follows_links_a_few_hops_and_stops_at_cycles() {
        let w = world(&[
            ("/w/repo/.claude/CLAUDE.md", "# Team\nRead [style](../docs/style.md) and `docs/deep/`.\n"),
            ("/w/repo/docs/style.md", "# Style\nSee [naming](naming.md) and back to [team](../.claude/CLAUDE.md).\n"),
            ("/w/repo/docs/naming.md", "# Naming\nSee [more](level3.md).\n"),
            ("/w/repo/docs/level3.md", "# Three\nSee [four](level4.md) and [style](style.md).\n"),
            ("/w/repo/docs/level4.md", "# Four\n"),
            ("/w/repo/docs/deep/README.md", "# Deep\n"),
            ("/w/repo/docs/deep/other.md", "# Other\n"),
            ("/w/repo/docs/unlinked.md", "# Nobody points here\n"),
        ]);
        let b = run(&w, &RulesLocal::default());
        let paths: Vec<&str> = b.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec![".claude/CLAUDE.md", "docs/style.md", "docs/deep/README.md", "docs/naming.md", "docs/level3.md"], "three hops, each file once");
        assert_eq!(file(&b, "docs/level3.md").hops, 3);
        assert_eq!(file(&b, "docs/style.md").kind, RuleKind::Linked);
        assert_eq!(file(&b, "docs/style.md").linked_from, vec![".claude/CLAUDE.md", "docs/level3.md"]);
        assert!(file(&b, ".claude/CLAUDE.md").links.iter().any(|l| l.target == "docs/deep" && l.folder));
        assert!(b.findings.is_empty(), "{:?}", b.findings);
    }

    #[test]
    fn outside_folders_wait_for_consent_and_secrets_are_never_read() {
        let w = world(&[
            ("/home/me/.claude/CLAUDE.md", "# Global\nRead `~/vault/harness/_bootstrap.md` and `~/vault/projects/_index.md`.\nReusable secrets live in `~/vault/harness/_secrets/`.\nAlso ~/notes/todo.md.\n"),
            ("/home/me/.claude/skills/ship/SKILL.md", "---\nname: ship\ndescription: Commit and open a pull request.\n---\nSteps.\n"),
            ("/home/me/vault/.obsidian/app.json", "{}"),
            ("/home/me/vault/harness/_bootstrap.md", "# Bootstrap\n- Never commit to main.\nKeys are in [connections](_secrets/connections.md). More in [routing](routing.md).\n"),
            ("/home/me/vault/harness/routing.md", "# Routing\n"),
            ("/home/me/vault/harness/_secrets/connections.md", "token: hunter2\n"),
            ("/home/me/vault/projects/_index.md", "# Projects\n"),
            ("/home/me/notes/todo.md", "# Todo\n"),
            ("/w/repo/AGENTS.md", "# Agents\n"),
        ]);
        let before = run(&w, &RulesLocal::default());
        assert_eq!(before.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), vec!["~/.claude/CLAUDE.md", "~/.claude/skills/ship/SKILL.md", "AGENTS.md"], "nothing outside is read before consent");
        assert_eq!(before.asks.iter().map(|a| (a.folder.as_str(), a.pointers.len())).collect::<Vec<_>>(), vec![("~/notes", 1), ("~/vault", 2)], "one card per vault or folder");
        assert_eq!(before.secrets.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), vec!["~/vault/harness/_secrets"]);
        let global = file(&before, "~/.claude/CLAUDE.md");
        assert_eq!((global.layer, global.place), (RuleLayer::Global, RulePlace::Home));
        assert!(global.links.iter().any(|l| l.target == "~/vault/harness/_bootstrap.md" && l.state == PointerState::Ask));
        assert_eq!(file(&before, "~/.claude/skills/ship/SKILL.md").title, "ship");

        let allowed = RulesLocal { allowed: vec!["~/vault".into()], refused: vec!["~/notes".into()], ..RulesLocal::default() };
        let after = run(&w, &allowed);
        let paths: Vec<&str> = after.files.iter().map(|f| f.path.as_str()).collect();
        assert!(paths.contains(&"~/vault/harness/_bootstrap.md") && paths.contains(&"~/vault/harness/routing.md") && paths.contains(&"~/vault/projects/_index.md"), "{paths:?}");
        assert!(!paths.iter().any(|p| p.contains("_secrets")), "secrets stay unread even in an allowed folder: {paths:?}");
        assert!(!paths.contains(&"~/notes/todo.md"));
        assert!(after.asks.is_empty());
        let boot = file(&after, "~/vault/harness/_bootstrap.md");
        assert_eq!((boot.layer, boot.place, boot.kind), (RuleLayer::Global, RulePlace::Outside, RuleKind::Linked));
        assert!(boot.links.iter().any(|l| l.target == "~/vault/harness/_secrets/connections.md" && l.state == PointerState::Secret));
        assert_eq!(after.secrets.len(), 2);
        assert!(file(&after, "~/.claude/CLAUDE.md").links.iter().any(|l| l.target == "~/notes/todo.md" && l.state == PointerState::Refused));
        for p in ["~/vault/harness/_secrets/x.md", ".env", "config/.env.local", "~/.ssh/config", "deploy/server.pem", "docs/api-keys/readme.md", "notes/passwords.md"] {
            assert!(is_secret(p), "{p}");
        }
        for p in ["docs/keyboard.md", "packages/ui/tokens.css", "docs/environment.md", "~/vault/harness/_bootstrap.md"] {
            assert!(!is_secret(p), "{p}");
        }
    }

    #[test]
    fn broken_pointers_are_found_with_a_likely_fix() {
        let w = world(&[
            ("/w/repo/AGENTS.md", "# Agents\nRead [the guide](docs/guide.md), @docs/gone.md and `docs/convention.md`. Maybe `some/unknown.md` too.\n"),
            ("/w/repo/docs/guides/guide.md", "# Guide\n"),
            ("/w/repo/docs/convention.md", "# Convention\n"),
        ]);
        let b = run(&w, &RulesLocal::default());
        let broken: Vec<(&str, Option<&str>)> = b.findings.iter().filter(|f| f.kind == FindingKind::Broken).map(|f| (f.target.as_deref().unwrap_or(""), f.suggest.as_deref())).collect();
        assert_eq!(broken, vec![("docs/gone.md", None), ("docs/guide.md", Some("docs/guides/guide.md"))]);
        assert!(file(&b, "AGENTS.md").links.iter().any(|l| l.target == "docs/convention.md" && l.state == PointerState::Ok));
        let dismissed = RulesLocal { dismissed: vec![b.findings[0].id.clone()], ..RulesLocal::default() };
        assert_eq!(run(&w, &dismissed).findings.len(), 1);
    }

    #[test]
    fn finds_conflicts_restatements_and_duplicates_between_layers() {
        let w = world(&[
            ("/home/me/.claude/CLAUDE.md", "# Global\n- Never commit directly to the main branch.\n- Always write commit messages in English.\n- Keep code comments minimal.\n"),
            ("/w/repo/AGENTS.md", "# Team\n- Never commit directly to the main branch.\n- Never write commit messages in English.\n- Keep code comments to a minimum, minimal.\n- Run the tests before a pull request.\n"),
            ("/w/repo/.claude/CLAUDE.local.md", "# Mine\n- Use port 8001 for the local server.\n"),
        ]);
        let b = run(&w, &RulesLocal::default());
        let kinds: Vec<(FindingKind, u32)> = b.findings.iter().map(|f| (f.kind, f.count)).collect();
        assert_eq!(kinds, vec![(FindingKind::Conflict, 1), (FindingKind::Differs, 1), (FindingKind::Duplicate, 1)]);
        let conflict = &b.findings[0];
        assert_eq!(conflict.files, vec!["~/.claude/CLAUDE.md", "AGENTS.md"]);
        assert_eq!(conflict.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["Always write commit messages in English", "Never write commit messages in English"]);
        assert_eq!(file(&b, ".claude/CLAUDE.local.md").layer, RuleLayer::Personal);
    }

    #[test]
    fn key_rules_are_the_strongest_instructions_then_headings() {
        let text = "# Project\n\nSome intro.\n\n## Rules\n1. **Never commit to main** - open a pull request instead.\n2. Use `find_` for lookups that may return nothing, and `get_` when missing is an error.\n- **Style**: [docs/style.md](docs/style.md)\n- 코드 주석은 **길게 쓰기 금지**\n- 변경 후 테스트를 실행한다.\n- apples\n\n## Layout\nText.\n";
        assert_eq!(key_rules(text), vec!["Never commit to main", "Use find_ for lookups that may return nothing, and get_ when missing is an error", "코드 주석은 길게 쓰기 금지", "변경 후 테스트를 실행한다"]);
        assert_eq!(key_rules("- Keep every `__init__.py` empty.\n- Never edit `a/b_c.py` by hand.\n- Always run `make check`.\n"), vec!["Keep every __init__.py empty", "Never edit a/b_c.py by hand", "Always run make check"]);
        assert_eq!(key_rules("# Title\n## Setup\n## Testing\nProse only.\n"), vec!["Setup", "Testing"]);
    }

    #[test]
    fn rules_apply_by_scope_mentions_and_area_names() {
        let w = world(&[
            ("/w/repo/AGENTS.md", "# Agents\n- New files under `docs/` go on the allow list in `tests/docs_layout_test.py`.\n"),
            ("/w/repo/mobile/CLAUDE.md", "# Mobile\n- Use Expo Router.\n"),
            ("/w/repo/.cursor/rules/api.mdc", "---\nglobs:\n  - app/billing/**\n  - \"api/**/*.py\"\n---\n- Always validate input.\n"),
            ("/w/repo/.claude/skills/notify/SKILL.md", "---\nname: notify\ndescription: Sending rules.\n---\nSee `app/notification/`.\n"),
            ("/w/repo/docs/a.md", "# A\n"),
            ("/w/repo/docs/b.md", "# B\n"),
            ("/w/repo/tests/docs_layout_test.py", "x"),
            ("/w/repo/app/notification/a.py", "x"),
            ("/w/repo/app/notification/b.py", "x"),
            ("/w/repo/app/billing/a.py", "x"),
            ("/w/repo/app/billing/b.py", "x"),
            ("/w/repo/mobile/app.json", "{}"),
        ]);
        let b = run(&w, &RulesLocal::default());
        assert_eq!(b.areas.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["billing", "notification"]);
        assert_eq!(file(&b, "AGENTS.md").mentions, vec!["docs/", "tests/docs_layout_test.py"]);
        assert!(file(&b, "AGENTS.md").applies.is_empty() && !file(&b, "AGENTS.md").scoped, "what a file mentions is not its scope");
        assert_eq!((file(&b, "mobile/CLAUDE.md").applies.clone(), file(&b, "mobile/CLAUDE.md").scoped), (vec!["mobile/".to_string()], true));
        assert_eq!(file(&b, ".cursor/rules/api.mdc").applies, vec!["app/billing/**", "api/**/*.py"]);
        assert_eq!(file(&b, ".cursor/rules/api.mdc").areas, vec!["billing"]);
        assert_eq!(file(&b, ".claude/skills/notify/SKILL.md").areas, vec!["notification"]);

        let here = |paths: &[&str], area: Option<&str>| rules_for(&b.files, &paths.iter().map(|s| s.to_string()).collect::<Vec<_>>(), area).into_iter().map(|r| (r.path, r.fit)).collect::<Vec<_>>();
        assert_eq!(here(&["app/billing/a.py"], Some("billing")), vec![(".cursor/rules/api.mdc".to_string(), Fit::Scope), ("AGENTS.md".to_string(), Fit::Everywhere)]);
        assert_eq!(here(&["app/notification"], Some("notification")), vec![(".claude/skills/notify/SKILL.md".to_string(), Fit::Path), ("AGENTS.md".to_string(), Fit::Everywhere)]);
        assert_eq!(here(&["docs/new.md"], None), vec![("AGENTS.md".to_string(), Fit::Path)]);
        assert_eq!(here(&["mobile/src/x.tsx"], None)[0], ("mobile/CLAUDE.md".to_string(), Fit::Scope));
        assert!(covers("api/**/*.py", "api/v1/users.py") && covers("app/billing/**", "app/billing") && !covers("api/**/*.py", "api/v1/users.ts") && covers("docs/", "docs/a.md"));
    }

    #[test]
    fn nothing_is_asked_for_token_files_tool_folders_or_placeholder_paths() {
        let w = world(&[
            (
                "/home/me/.claude/skills/ship/SKILL.md",
                "---\nname: ship\n---\n- Sign in with `~/.config/shipper/oauth_token` and `~/.config/shipper/service_account.json`.\n- Prices: `~/.shipper/pricing.json`, cache in `~/.cache/shipper/downloads`.\n- One profile each: `~/.shipper/profiles/<slug>.md`, from `~/.shipper/profiles/default.md`.\n- Start from ~/.claude/skills/<skill-name>/SKILL.md or ~/notes/{topic}/index.md.\n- The key is `~/.ssh/ship.pem`. API keys: `~/notes/api_keys.md`.\n- Read `~/notes/review.md` and `~/notes/review.md` again, then ~/handbook/.\n",
            ),
            ("/home/me/notes/review.md", "# Review\n"),
            ("/home/me/.shipper/profiles/default.md", "# Default\n"),
        ]);
        let b = run(&w, &RulesLocal::default());
        let asked: Vec<(String, Vec<String>)> = b.asks.iter().map(|a| (a.folder.clone(), a.pointers.iter().map(|p| p.text.clone()).collect())).collect();
        assert_eq!(
            asked,
            vec![
                ("~/.shipper/profiles".to_string(), vec!["~/.shipper/profiles/default.md".to_string()]),
                ("~/handbook".to_string(), vec!["~/handbook".to_string()]),
                ("~/notes".to_string(), vec!["~/notes/review.md".to_string()]),
            ]
        );
        assert_eq!(b.secrets.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), vec!["~/notes/api_keys.md"], "a document that reads like credentials is never offered; a key file is not a document at all");
        assert!(b.findings.iter().all(|f| f.kind != FindingKind::Broken), "a pointer that is not followed is not a broken one: {:?}", b.findings);
        let loose = world(&[("/home/me/.claude/CLAUDE.md", "- Drafts go in ~/Downloads가 아니라 `~/Desktop/reports`에 둔다. Monthly: `~/Downloads/invoice-YYYYMM/`.\n- Run `./gradlew test` first.\n- Colours: `~/brand/design-tokens/readme.md`. Tokens: `~/brand/access-tokens/readme.md`.\n")]);
        let b = run(&loose, &RulesLocal::default());
        assert_eq!(b.asks.iter().map(|a| a.folder.as_str()).collect::<Vec<_>>(), vec!["~/brand/design-tokens"], "a bare folder name is not asked for, with or without a particle stuck to it");
        assert_eq!(b.secrets.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), vec!["~/brand/access-tokens/readme.md"]);
        assert!(b.findings.is_empty(), "a command is not a pointer: {:?}", b.findings);
    }

    #[test]
    fn the_persons_own_setup_is_not_listed_for_a_place_it_only_mentions() {
        let w = world(&[
            ("/w/repo/AGENTS.md", "# Agents\n- Always validate input.\n"),
            ("/w/repo/.claude/skills/notify/SKILL.md", "---\nname: notify\n---\nSee `app/notification/`.\n"),
            ("/w/repo/app/notification/a.py", "x"),
            ("/w/repo/app/notification/b.py", "x"),
            ("/home/me/.claude/CLAUDE.md", "# Mine\n- Never push to main.\n"),
            ("/home/me/.claude/skills/ship/SKILL.md", "---\nname: ship\n---\nFor the notification work, see `app/notification/`.\n"),
            ("/home/me/.claude/agents/frontend.md", "---\nname: frontend\n---\nKnows the notification screens.\n"),
            ("/home/me/.claude/commands/deploy.md", "Deploy `app/notification/` first.\n"),
        ]);
        let b = run(&w, &RulesLocal::default());
        let here: Vec<(String, Fit)> = rules_for(&b.files, &["app/notification".to_string()], Some("notification")).into_iter().map(|r| (r.path, r.fit)).collect();
        assert_eq!(here, vec![(".claude/skills/notify/SKILL.md".to_string(), Fit::Path), ("AGENTS.md".to_string(), Fit::Everywhere), ("~/.claude/CLAUDE.md".to_string(), Fit::Everywhere)]);
    }

    #[test]
    fn key_rules_keep_code_spans_nested_definitions_and_skip_link_lines() {
        let text = "# Guide\n\n1. **`__init__.py` stays an empty file** - use explicit imports\n2. **Name lookups by what they return**\n   - `find_*`: returns None when nothing matches\n   - `get_*`: raises when nothing matches\n\n## More\n\n- **Warehouse sync**: [`docs/warehouse-sync.md`](../docs/warehouse-sync.md)\n  - copied twice a day\n- Never commit to main\n";
        let rules = key_rules(text);
        assert!(rules.iter().any(|r| r.starts_with("__init__.py stays an empty file")), "{rules:?}");
        assert!(rules.contains(&"find_*: returns None when nothing matches".to_string()), "{rules:?}");
        assert!(rules.contains(&"get_*: raises when nothing matches".to_string()), "{rules:?}");
        assert!(!rules.iter().any(|r| r.contains("Warehouse") || r.contains("twice a day")), "{rules:?}");
        assert!(rules.contains(&"Never commit to main".to_string()));
        assert_eq!(crate::doc_index::summary("The file `__init__.py` stays empty so that imports are always explicit in this codebase."), "The file __init__.py stays empty so that imports are always explicit in this codebase.");
        assert!(says("never use it", "use ") && !says("warehouse sync", "use "));
    }

    #[test]
    fn connection_details_are_masked_and_ordinary_text_is_not() {
        assert_eq!(redact("Connect to db.internal.example:3306 as report_user"), format!("Connect to {MASK} as report_user"));
        assert_eq!(redact("DB host: reports.acme-data.com, port 5432"), format!("DB host: {MASK}, port 5432"));
        assert_eq!(redact("mysql://report:pw@10.0.0.4/main"), MASK);
        assert_eq!(redact("password: hunter2"), format!("password: {MASK}"));
        assert_eq!(redact("Bastion is 10.20.30.40:22"), format!("Bastion is {MASK}"));
        for plain in ["Docs live in docs/architecture.md", "See https://example.org/guide for the style", "Use app.orders.service for lookups", "The server reads config.settings.json on start", "Keep version 1.2.3 pinned"] {
            assert_eq!(redact(plain), plain);
            assert!(!sensitive(plain));
        }
    }
}
