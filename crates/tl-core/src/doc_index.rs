use crate::docs::{field, frontmatter, headings, plain, strip_tags, DocEntry, AGENT_FILES};
use crate::map::{FeatureMap, MapScreen};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    #[default]
    Guide,
    Reference,
    Spec,
    Decision,
    Runbook,
    Changelog,
    Agent,
    Meta,
}

impl DocKind {
    pub const ALL: [DocKind; 8] = [DocKind::Guide, DocKind::Reference, DocKind::Spec, DocKind::Decision, DocKind::Runbook, DocKind::Changelog, DocKind::Agent, DocKind::Meta];

    pub fn label(self) -> String {
        match self {
            DocKind::Guide => crate::t!("Guide", "가이드"),
            DocKind::Reference => crate::t!("Reference", "레퍼런스"),
            DocKind::Spec => crate::t!("Spec", "명세"),
            DocKind::Decision => crate::t!("Decision", "결정 기록"),
            DocKind::Runbook => crate::t!("Runbook", "운영 절차"),
            DocKind::Changelog => crate::t!("Changelog", "변경 기록"),
            DocKind::Agent => crate::t!("Agent instructions", "에이전트 지침"),
            DocKind::Meta => crate::t!("Repo meta", "저장소 메타"),
        }
    }

    /// A kind as people write it in front matter or as an old filing (`product`, `engineering`…).
    pub fn parse(s: &str) -> Option<DocKind> {
        Some(match s.trim().to_ascii_lowercase().replace(['_', ' '], "-").as_str() {
            "guide" | "guides" | "tutorial" | "how-to" | "howto" | "design" => DocKind::Guide,
            "reference" | "api" | "api-reference" | "engineering" => DocKind::Reference,
            "spec" | "specs" | "prd" | "product" | "requirements" | "proposal" => DocKind::Spec,
            "decision" | "adr" | "rfc" => DocKind::Decision,
            "runbook" | "playbook" | "operations" | "ops" => DocKind::Runbook,
            "changelog" | "release-notes" | "releases" => DocKind::Changelog,
            "agent" | "agent-instructions" => DocKind::Agent,
            "meta" | "repo-meta" => DocKind::Meta,
            _ => return None,
        })
    }
}

/// Who put a doc where it is. `Guess` means no rule matched: the doc shows as unsorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Placed {
    #[default]
    Rules,
    Guess,
    Hand,
    Agent,
}

/// Files the doc points at that changed in commits after the doc's own last change.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Stale {
    pub files: Vec<String>,
    pub commits: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocsHealth {
    pub total: u32,
    pub stale: u32,
    pub unsorted: u32,
    pub linked: u32,
    pub duplicates: u32,
    pub meta: u32,
    pub screens: u32,
    pub screens_without_docs: u32,
}

/// `threadline/docs.json`: every doc with where it was placed, so people and agents share one index.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DocIndex {
    #[serde(default)]
    pub docs: Vec<IndexEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IndexEntry {
    pub path: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: DocKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dup_of: Option<String>,
    #[serde(default)]
    pub placed: Placed,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub obsolete: bool,
    /// The doc a person agreed this one repeats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
    /// A hash of the doc's text when this entry was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// The text (by hash) an agent last sorted, so the same text isn't sent twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sorted_hash: Option<String>,
    /// A purpose a person or Tidy set; read from the doc when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<crate::doc_health::Purpose>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose_by: Option<Placed>,
    /// Paragraphs held to code.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<crate::doc_pins::DocPin>,
}

/// A stable hash of a doc's text.
pub fn text_hash(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// What the sorting agent says about one doc.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Sorted {
    pub path: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub area: Option<String>,
    #[serde(default)]
    pub summary: String,
}

/// The agent ends its reply with a ```sort block holding a JSON array.
pub fn sort_block(text: &str) -> Option<Vec<Sorted>> {
    let open = "```sort";
    let start = text.rfind(open)? + open.len();
    serde_json::Deserializer::from_str(&text[start..]).into_iter::<Vec<Sorted>>().next()?.ok()
}

/// The docs the sorting agent should look at: no rule placed them and their text hasn't been sorted before.
pub fn to_sort<'a>(docs: &'a [DocEntry], saved: Option<&DocIndex>) -> Vec<&'a DocEntry> {
    docs.iter().filter(|d| d.placed == Placed::Guess && !d.obsolete && saved.and_then(|i| i.docs.iter().find(|e| e.path == d.path)).and_then(|e| e.sorted_hash.as_deref()) != Some(d.hash.as_str())).collect()
}

/// One commit, newest first in a history.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
    pub files: Vec<String>,
    /// Lines added and removed in each of `files`; missing counts as a big change.
    pub lines: Vec<u32>,
}

pub struct Inputs<'a> {
    /// Each listed doc with its text.
    pub docs: Vec<(DocEntry, String)>,
    pub map: &'a FeatureMap,
    /// Every file in the repository, relative to its root.
    pub files: &'a [String],
    /// Recent commits, newest first.
    pub history: &'a [Commit],
    /// Docs with changes not committed yet.
    pub dirty: &'a HashSet<String>,
    pub saved: Option<&'a DocIndex>,
    /// The old `filed` entries of `threadline/config.json`.
    pub filed: &'a BTreeMap<String, String>,
    /// Each feature's id and the files it changed.
    pub features: &'a [(String, Vec<String>)],
}

const META: &[&str] = &[
    "license", "licence", "copying", "code_of_conduct", "code-of-conduct", "contributing", "security", "cla", "support", "governance", "maintainers", "codeowners", "pull_request_template", "issue_template", "funding", "authors", "contributors", "code_style", "code-style",
    "writing_style", "writing-style", "styleguide", "style_guide", "style-guide", "backers", "sponsors", "notice", "patents", "manifest", "manifesto",
];

fn has_dir(dirs: &[String], names: &[&str]) -> bool {
    dirs.iter().any(|d| names.contains(&d.as_str()))
}

fn stem_has(stem: &str, words: &[&str]) -> bool {
    words.iter().any(|w| stem == *w || stem.starts_with(&format!("{w}-")) || stem.starts_with(&format!("{w}_")) || stem.ends_with(&format!("-{w}")) || stem.ends_with(&format!("_{w}")) || stem.contains(&format!("-{w}-")))
}

fn heads_with(heads: &[String], words: &[&str]) -> usize {
    words.iter().filter(|w| heads.iter().any(|h| h == *w || h.starts_with(&format!("{w} ")))).count()
}

fn is_feature_doc(stem: &str) -> bool {
    stem.strip_prefix("feat-").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// The doc's kind from its front matter, path, headings and place, and whether a rule placed it rather than a guess.
pub fn classify(path: &str, fields: &[(String, String)], heads: &[(u8, String)]) -> (DocKind, bool) {
    let lower = path.to_ascii_lowercase();
    let parts: Vec<String> = lower.split('/').map(String::from).collect();
    let name = parts.last().cloned().unwrap_or_default();
    let stem = name.rsplit_once('.').map(|(n, _)| n.to_string()).unwrap_or(name.clone());
    let dirs = &parts[..parts.len() - 1];
    let heads: Vec<String> = heads.iter().filter(|(l, _)| *l <= 3).map(|(_, h)| h.to_ascii_lowercase()).collect();

    for key in ["type", "kind", "doc_type", "category"] {
        if let Some(k) = field(fields, key).and_then(DocKind::parse) {
            return (k, true);
        }
    }
    if field(fields, "openapi").is_some() || field(fields, "api").is_some() {
        return (DocKind::Reference, true);
    }
    if crate::rules::is_team_rule(path) || AGENT_FILES.contains(&name.as_str()) || stem == "skill" || has_dir(dirs, &["skills", "prompts", "agents"]) && stem != "readme" {
        return (DocKind::Agent, true);
    }
    let in_site = dirs.iter().any(|d| crate::docs::DOC_DIRS.contains(&d.as_str())) && dirs.len() > 1;
    if !in_site && (META.contains(&stem.as_str()) || stem.starts_with("license") || stem.starts_with("code_of_conduct")) {
        return (DocKind::Meta, true);
    }
    if lower == "threadline/map-changelog.md" || stem_has(&stem, &["changelog", "changes", "history", "releases", "release-notes", "news"]) || has_dir(dirs, &["changelog", "changelogs", "changelog-entries", "release-notes", "releases"]) {
        return (DocKind::Changelog, true);
    }
    if has_dir(dirs, &["adr", "adrs", "decisions", "decision-records", "rfcs", "rfc"]) || stem.starts_with("adr-") || stem.starts_with("rfc-") {
        return (DocKind::Decision, true);
    }
    if is_feature_doc(&stem) || has_dir(dirs, &["specs", "spec", "prd", "prds", "requirements", "proposals", "product"]) || stem_has(&stem, &["roadmap", "prd", "spec", "requirements", "proposal"]) {
        return (DocKind::Spec, true);
    }
    if has_dir(dirs, &["runbooks", "runbook", "playbooks", "ops", "operations", "self-hosting", "hosting", "deployment", "deploy", "ci-cd", "infra", "oncall", "incidents", "docker"])
        || stem_has(&stem, &["deploy", "deployment", "deploying", "runbook", "releasing", "release-process", "troubleshooting", "self-hosting", "hosting", "docker", "upgrade", "upgrading", "migration", "backup", "rollback", "oncall", "incident", "maintenance", "signing"])
    {
        return (DocKind::Runbook, true);
    }
    if has_dir(dirs, &["api", "api-reference", "reference", "references", "endpoint", "endpoints", "cli", "configuration", "sdk", "schema"])
        || stem_has(&stem, &["architecture", "api", "reference", "config", "configuration", "environment", "env", "schema", "glossary", "cli", "commands", "structure", "conventions", "rules"])
    {
        return (DocKind::Reference, true);
    }
    if has_dir(dirs, &["guides", "guide", "tutorials", "getting-started", "how-to", "howto", "recipes", "essentials", "users", "learn", "quickstart", "examples"]) {
        return (DocKind::Guide, true);
    }
    if heads_with(&heads, &["status", "context", "decision", "consequences", "considered options", "decision outcome"]) >= 2 {
        return (DocKind::Decision, true);
    }
    if heads_with(&heads, &["problem", "goals", "non-goals", "requirements", "user stories", "acceptance criteria", "done when", "out of scope", "motivation", "proposal"]) >= 2 {
        return (DocKind::Spec, true);
    }
    if heads_with(&heads, &["deploy", "deployment", "rollback", "troubleshooting", "incident", "backup", "restore", "monitoring", "upgrade", "prerequisites"]) >= 2 {
        return (DocKind::Runbook, true);
    }
    if heads_with(&heads, &["parameters", "props", "options", "returns", "arguments", "response", "request", "endpoints", "configuration", "environment variables", "api", "methods", "types"]) >= 2 {
        return (DocKind::Reference, true);
    }
    if stem == "readme" {
        return (if dirs.is_empty() || has_dir(dirs, crate::docs::DOC_DIRS) { DocKind::Guide } else { DocKind::Reference }, true);
    }
    if stem_has(&stem, &["guide", "tutorial", "getting-started", "quickstart", "setup", "install", "installation", "usage", "faq", "overview", "introduction", "intro", "index", "tips"]) {
        return (DocKind::Guide, true);
    }
    if heads_with(&heads, &["getting started", "installation", "install", "usage", "quick start", "quickstart", "setup"]) >= 1 {
        return (DocKind::Guide, true);
    }
    // A page of a docs site (it has front matter) reads as a guide; a bare note in docs/ is only a guess.
    (DocKind::Guide, has_dir(dirs, crate::docs::DOC_DIRS) && !fields.is_empty())
}

const SUMMARY: usize = 220;

/// The front matter's description, else the first paragraph that reads as prose.
pub fn summary(text: &str) -> String {
    let (fields, body) = frontmatter(text);
    if let Some(d) = field(&fields, "description") {
        return cut(&plain(d));
    }
    let mut fence = false;
    let mut para = String::new();
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let skip = t.starts_with('#') || t.starts_with('<') || t.starts_with("![") || t.starts_with("[![") || t.starts_with('|') || t.starts_with(":::") || t.starts_with("import ") || t.starts_with("export ") || t.starts_with('>') || t.starts_with("---");
        if t.is_empty() || skip {
            let text = plain(&strip_tags(&para));
            if text.chars().filter(|c| c.is_alphabetic()).count() >= 24 {
                return cut(&text);
            }
            para.clear();
            continue;
        }
        if !para.is_empty() {
            para.push(' ');
        }
        para.push_str(t);
    }
    let text = plain(&strip_tags(&para));
    if text.chars().filter(|c| c.is_alphabetic()).count() >= 24 { cut(&text) } else { String::new() }
}

fn cut(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= SUMMARY {
        return s.to_string();
    }
    let head: String = s.chars().take(SUMMARY).collect();
    let at = head.rfind(' ').unwrap_or(head.len());
    format!("{}…", head[..at].trim_end_matches([',', '.', ';', ':']))
}

/// What a doc points at in its text: repository paths in code spans and links, app routes in code spans, and `FEAT-n` mentions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mentions {
    pub paths: Vec<String>,
    pub routes: Vec<String>,
    pub features: Vec<String>,
}

const CODE_EXT: &[&str] = &[
    "ts", "tsx", "js", "jsx", "mjs", "cjs", "rs", "py", "go", "rb", "java", "kt", "swift", "json", "yml", "yaml", "toml", "prisma", "sql", "sh", "css", "scss", "html", "vue", "svelte", "astro", "graphql", "proto", "env", "lock", "gradle", "xml", "plist", "dart", "php", "cs", "c", "h", "cpp", "ex", "exs",
];

fn looks_like_path(s: &str) -> bool {
    if s.is_empty() || s.contains(char::is_whitespace) || s.contains("://") || s.starts_with('@') || s.starts_with('-') || s.starts_with('$') || s.contains(['*', '<', '>', '{', '}', '=', '"', '\'', ',', '|']) {
        return false;
    }
    let last = s.trim_end_matches('/').rsplit('/').next().unwrap_or(s);
    let ext = last.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    s.contains('/') || ext.as_deref().is_some_and(|e| CODE_EXT.contains(&e))
}

fn clean_ref(s: &str) -> String {
    let mut s = s.trim().trim_start_matches("./").trim_end_matches(['.', ',', ';', ':']).to_string();
    if let Some((head, tail)) = s.rsplit_once(':')
        && !tail.is_empty()
        && tail.chars().all(|c| c.is_ascii_digit() || c == '-')
    {
        s = head.to_string();
    }
    s
}

fn is_route(s: &str) -> bool {
    s.starts_with('/') && s.len() > 1 && !s.contains(char::is_whitespace) && !s.contains("//") && !s.rsplit('/').next().unwrap_or("").contains('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "/-_[]:{}.$()".contains(c))
}

/// `path` joined to the folder of `from`, or None when it leaves the repository.
fn join(from: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = if path.starts_with('/') { Vec::new() } else { from.split('/').collect::<Vec<_>>()[..from.split('/').count() - 1].to_vec() };
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

pub fn mentions(path: &str, text: &str) -> Mentions {
    let (_, body) = frontmatter(text);
    let mut m = Mentions::default();
    let push = |list: &mut Vec<String>, v: String| {
        if !v.is_empty() && !list.contains(&v) && list.len() < 80 {
            list.push(v);
        }
    };
    let mut fence = false;
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        let mut rest = t;
        while let Some(at) = rest.find("FEAT-") {
            let digits: String = rest[at + 5..].chars().take_while(|c| c.is_ascii_digit()).collect();
            let before = rest[..at].chars().last();
            if !digits.is_empty() && !before.is_some_and(|c| c.is_ascii_alphanumeric()) {
                push(&mut m.features, format!("FEAT-{}", digits.parse::<u64>().unwrap_or(0)));
            }
            rest = &rest[at + 5..];
        }
        if fence {
            continue;
        }
        let mut code = t;
        while let Some(open) = code.find('`') {
            let after = &code[open + 1..];
            let Some(close) = after.find('`') else { break };
            let span = clean_ref(&after[..close]);
            if is_route(&span) {
                push(&mut m.routes, span);
            } else if looks_like_path(&span) {
                push(&mut m.paths, span);
            }
            code = &after[close + 1..];
        }
        for attr in ["file=\"", "path=\"", "filename=\""] {
            let mut rest = t;
            while let Some(at) = rest.find(attr) {
                let after = &rest[at + attr.len()..];
                let Some(end) = after.find('"') else { break };
                let v = clean_ref(&after[..end]);
                if looks_like_path(&v) {
                    push(&mut m.paths, v);
                }
                rest = &after[end..];
            }
        }
        let mut link = t;
        while let Some(at) = link.find("](") {
            let after = &link[at + 2..];
            let Some(end) = after.find(')') else { break };
            let target = after[..end].split_whitespace().next().unwrap_or("").split('#').next().unwrap_or("");
            let lower = target.to_ascii_lowercase();
            if !target.is_empty() && !lower.contains(':') && !crate::docs::is_markdown(&lower) && !lower.ends_with(".png") && !lower.ends_with(".jpg") && !lower.ends_with(".svg") && !lower.ends_with(".gif") && !lower.ends_with(".webp") && !target.starts_with('/')
                && let Some(p) = join(path, target)
            {
                push(&mut m.paths, p);
            }
            link = &after[end..];
        }
    }
    m
}

/// A route with group folders dropped and every parameter as `*`, so `/(app)/[id]/settings` and `/:id/settings` meet.
pub fn route_key(route: &str) -> String {
    route
        .split('/')
        .filter(|s| !s.is_empty() && !(s.starts_with('(') && s.ends_with(')')))
        .map(|s| if s.starts_with('[') || s.starts_with(':') || s.starts_with('{') || s.starts_with('$') { "*".to_string() } else { s.to_ascii_lowercase() })
        .collect::<Vec<_>>()
        .join("/")
}

/// Lowercase words with a plural `s` dropped, for matching a doc's title to a screen or area name.
pub fn name_key(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let w = w.to_lowercase();
            if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") { w[..w.len() - 1].to_string() } else { w }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

const GENERIC_DIRS: &[&str] = &["src", "app", "apps", "packages", "content", "pages", "lib", "libs", "public", "components", "docs", "doc", "documentation", "guides", "users", "developers", "essentials", "en", "website", "site"];

/// A folder a doc names is watched for changes only when it is this small; bigger ones would always look changed.
const SMALL_DIR: usize = 10;

struct Repo<'a> {
    files: HashSet<&'a str>,
    dirs: HashSet<String>,
    sizes: HashMap<String, usize>,
    by_name: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Repo<'a> {
    fn new(files: &'a [String]) -> Self {
        let mut dirs = HashSet::new();
        let mut sizes: HashMap<String, usize> = HashMap::new();
        let mut by_name: HashMap<&str, Vec<&str>> = HashMap::new();
        for f in files {
            let mut at = f.as_str();
            while let Some((d, _)) = at.rsplit_once('/') {
                dirs.insert(d.to_string());
                *sizes.entry(d.to_string()).or_default() += 1;
                at = d;
            }
            by_name.entry(f.rsplit('/').next().unwrap_or(f)).or_default().push(f);
        }
        Repo { files: files.iter().map(String::as_str).collect(), dirs, sizes, by_name }
    }

    fn size(&self, dir: &str) -> usize {
        self.sizes.get(dir).copied().unwrap_or(0)
    }

    /// The repository file or folder a mention means: as written, next to the doc, or a unique file ending in it.
    fn resolve(&self, doc: &str, mention: &str) -> Option<(String, bool)> {
        let trimmed = mention.trim_end_matches('/');
        let local = join(doc, trimmed);
        for cand in [Some(trimmed.to_string()), local].into_iter().flatten() {
            if self.files.contains(cand.as_str()) {
                return Some((cand, true));
            }
            if self.dirs.contains(&cand) {
                return Some((cand, false));
            }
        }
        if trimmed.contains('/') {
            let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
            let hits: Vec<&&str> = self.by_name.get(name).map(|v| v.iter().filter(|f| f.ends_with(&format!("/{trimmed}"))).collect()).unwrap_or_default();
            if hits.len() == 1 {
                return Some((hits[0].to_string(), true));
            }
        }
        None
    }
}

/// The repository's files, ready to look up the paths that docs and rule files mention.
pub struct RepoIndex<'a>(Repo<'a>);

impl<'a> RepoIndex<'a> {
    pub fn new(files: &'a [String]) -> Self {
        RepoIndex(Repo::new(files))
    }

    /// The file or folder (`false`) a mention in `doc` means: as written, next to the doc, or the one file ending in it.
    pub fn resolve(&self, doc: &str, mention: &str) -> Option<(String, bool)> {
        self.0.resolve(doc, mention)
    }

    /// Every file with this name, wherever it sits.
    pub fn named(&self, name: &str) -> &[&'a str] {
        self.0.by_name.get(name).map(Vec::as_slice).unwrap_or(&[])
    }
}

struct Linked {
    refs: Vec<String>,
    files: Vec<String>,
    screens: Vec<String>,
    areas: Vec<String>,
    features: Vec<String>,
}

fn add(list: &mut Vec<String>, v: &str) {
    if !list.iter().any(|x| x == v) {
        list.push(v.to_string());
    }
}

fn link(path: &str, title: &str, m: &Mentions, repo: &Repo, map: &FeatureMap, features: &[(String, Vec<String>)]) -> Linked {
    let screens: Vec<(&str, &MapScreen)> = map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a.name.as_str(), s))).collect();
    let mut out = Linked { refs: Vec::new(), files: Vec::new(), screens: Vec::new(), areas: Vec::new(), features: Vec::new() };
    for p in &m.paths {
        if let Some((found, is_file)) = repo.resolve(path, p) {
            if found == path {
                continue;
            }
            add(&mut out.refs, &found);
            if is_file {
                add(&mut out.files, &found);
                for (_, s) in screens.iter().filter(|(_, s)| s.touches(&found)) {
                    add(&mut out.screens, &s.id);
                }
            } else {
                if repo.size(&found) <= SMALL_DIR {
                    add(&mut out.files, &found);
                }
                let under: Vec<&&MapScreen> = screens.iter().map(|(_, s)| s).filter(|s| s.touches(&found) || s.files.iter().any(|f| f.starts_with(&format!("{found}/")))).collect();
                if under.len() <= 3 {
                    for s in under {
                        add(&mut out.screens, &s.id);
                    }
                }
            }
        }
    }
    for r in &m.routes {
        let key = route_key(r);
        if key.is_empty() {
            continue;
        }
        for (_, s) in screens.iter().filter(|(_, s)| route_key(&s.route) == key) {
            add(&mut out.screens, &s.id);
        }
    }
    let lower = path.to_ascii_lowercase();
    let stem = lower.rsplit('/').next().unwrap_or(&lower);
    let stem = stem.rsplit_once('.').map(|(n, _)| n).unwrap_or(stem);
    if is_feature_doc(stem) {
        add(&mut out.features, &stem.to_ascii_uppercase());
    }
    for f in &m.features {
        add(&mut out.features, f);
    }
    for f in &out.features.clone() {
        if let Some((_, files)) = features.iter().find(|(id, _)| id == f) {
            for (_, s) in screens.iter().filter(|(_, s)| files.iter().any(|c| s.touches(c))) {
                add(&mut out.screens, &s.id);
            }
        }
    }
    let title_key = name_key(title);
    if title_key.len() >= 4 {
        for (_, s) in screens.iter().filter(|(_, s)| name_key(&s.name) == title_key || s.id == stem) {
            add(&mut out.screens, &s.id);
        }
    }
    out.screens.truncate(24);
    let segments: Vec<String> = lower.split('/').rev().skip(1).filter(|d| !GENERIC_DIRS.contains(d)).map(name_key).collect();
    for a in &map.areas {
        let key = name_key(&a.name);
        if key.len() >= 3 && (key == title_key || segments.contains(&key)) {
            add(&mut out.areas, &a.name);
        }
    }
    let mut counted: Vec<(&str, usize)> = Vec::new();
    for (area, s) in &screens {
        if out.screens.iter().any(|id| id == &s.id) {
            match counted.iter_mut().find(|(a, _)| a == area) {
                Some((_, n)) => *n += 1,
                None => counted.push((area, 1)),
            }
        }
    }
    counted.sort_by_key(|a| std::cmp::Reverse(a.1));
    for (area, _) in counted {
        add(&mut out.areas, area);
    }
    out
}

const SHINGLE: usize = 5;

fn shingles(text: &str) -> HashSet<u64> {
    use std::hash::{Hash, Hasher};
    let (_, body) = frontmatter(text);
    let mut words = Vec::new();
    let mut fence = false;
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            fence = !fence;
            continue;
        }
        if fence || t.starts_with("import ") {
            continue;
        }
        words.extend(plain(&strip_tags(t)).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase));
    }
    words
        .windows(SHINGLE)
        .map(|w| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            w.hash(&mut h);
            h.finish()
        })
        .collect()
}

/// For each doc, the doc it mostly repeats: the larger of a pair sharing most of the smaller one's text.
pub fn duplicates(docs: &[(&str, &str)]) -> HashMap<String, String> {
    let sets: Vec<HashSet<u64>> = docs.iter().map(|(_, t)| shingles(t)).collect();
    let mut owners: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, s) in sets.iter().enumerate() {
        for h in s {
            owners.entry(*h).or_default().push(i);
        }
    }
    let mut shared: HashMap<(usize, usize), usize> = HashMap::new();
    for list in owners.values().filter(|l| l.len() > 1 && l.len() <= 8) {
        for (x, &a) in list.iter().enumerate() {
            for &b in &list[x + 1..] {
                *shared.entry((a, b)).or_default() += 1;
            }
        }
    }
    let mut out = HashMap::new();
    let mut pairs: Vec<_> = shared.into_iter().collect();
    pairs.sort();
    for ((a, b), n) in pairs {
        let (sa, sb) = (sets[a].len(), sets[b].len());
        let small = sa.min(sb);
        if small < 30 || (n as f64) < small as f64 * 0.6 {
            continue;
        }
        let (dup, of) = if sa < sb || (sa == sb && docs[a].0 > docs[b].0) { (a, b) } else { (b, a) };
        out.entry(docs[dup].0.to_string()).or_insert_with(|| docs[of].0.to_string());
    }
    out
}

/// The referenced files changed in commits newer than both the doc's last commit and the commit it was last marked reviewed at.
/// Files whose changes say little about whether prose still holds: tooling, CI, environment, locks and generated output.
pub fn is_tooling(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    const NAMES: &[&str] = &["package.json", "package-lock.json", "pnpm-lock.yaml", "pnpm-workspace.yaml", "yarn.lock", "bun.lockb", "bun.lock", "cargo.lock", "gemfile.lock", "poetry.lock", "go.sum", "go.mod", "makefile", "turbo.json", "nx.json", "lerna.json", ".nvmrc", ".npmrc", ".gitignore", ".prettierrc", ".editorconfig", "renovate.json", "env.ts", "env.js", "env.mjs"];
    NAMES.contains(&name)
        || name.starts_with(".env")
        || name.starts_with("tsconfig")
        || name.starts_with("jsconfig")
        || name.starts_with(".eslintrc")
        || name.starts_with("eslint.config")
        || name.starts_with("dockerfile")
        || name.starts_with("docker-compose")
        || name.starts_with("compose.")
        || name.ends_with(".lock")
        || name.ends_with(".d.ts")
        || name.ends_with(".snap")
        || name.contains(".config.")
        || lower.starts_with(".github/")
        || lower.contains("/.github/")
        || lower.split('/').any(|d| matches!(d, "generated" | "__generated__" | "dist" | "build" | ".husky" | "migrations" | "assets" | "public" | "static" | "images" | "fixtures" | "__tests__" | "__snapshots__"))
        || [".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".ico", ".woff", ".woff2", ".ttf", ".mp4", ".pdf"].iter().any(|e| name.ends_with(e))
}

/// Lines a later commit has to have changed in what a doc names before the doc counts as out of date.
const MIN_LINES: u32 = 20;

/// `watched` holds the files and small folders the doc points at. A doc is out of date when, after its own last commit
/// (or the commit it was marked reviewed at), at least `MIN_LINES` lines changed in one of them, leaving out tooling files.
pub fn staleness(doc: &str, watched: &[String], history: &[Commit], reviewed: Option<&str>, dirty: bool) -> Option<Stale> {
    let files: Vec<&String> = watched.iter().filter(|f| !is_tooling(f)).collect();
    if dirty || files.is_empty() || history.is_empty() {
        return None;
    }
    let own = history.iter().position(|c| c.files.iter().any(|f| f == doc));
    let seen = reviewed.and_then(|sha| history.iter().position(|c| c.sha.starts_with(sha) || sha.starts_with(&c.sha)));
    let base = match (own, seen) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => history.len(),
    };
    let later = &history[..base];
    let under = |w: &str, f: &str| (f == w || f.starts_with(&format!("{w}/"))) && !is_tooling(f);
    let mut changed = Vec::new();
    for w in &files {
        let lines: u32 = later.iter().flat_map(|c| c.files.iter().enumerate().filter(|(_, f)| under(w, f)).map(|(i, _)| c.lines.get(i).copied().unwrap_or(MIN_LINES))).sum();
        if lines >= MIN_LINES {
            add(&mut changed, w);
        }
    }
    let commits = later.iter().filter(|c| c.files.iter().any(|f| changed.iter().any(|w| under(w, f)))).count() as u32;
    (!changed.is_empty()).then_some(Stale { files: changed, commits })
}

fn hand_place(filed: &BTreeMap<String, String>, path: &str) -> Option<(Option<DocKind>, Option<String>)> {
    let place = filed.get(&format!("doc:{path}"))?;
    if let Some(k) = place.strip_prefix("kind:") {
        return Some((DocKind::parse(k), None));
    }
    place.strip_prefix("screen:").map(|s| (None, Some(s.to_string())))
}

/// Every doc placed by kind, linked to the map, checked against recent commits and for repeats; plus the counts for the header.
pub fn build(inputs: Inputs) -> (Vec<DocEntry>, DocsHealth) {
    let repo = Repo::new(inputs.files);
    let screen_ids: HashSet<&str> = inputs.map.areas.iter().flat_map(|a| a.screens.iter().map(|s| s.id.as_str())).collect();
    let area_of: HashMap<&str, &str> = inputs.map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (s.id.as_str(), a.name.as_str()))).collect();
    let prose: Vec<(&str, &str)> = inputs.docs.iter().filter(|(d, t)| !crate::reference::is_generated_path(&d.path) && classify(&d.path, &frontmatter(t).0, &[]).0 != DocKind::Changelog).map(|(d, t)| (d.path.as_str(), t.as_str())).collect();
    let dupes = duplicates(&prose);
    let paths: HashSet<String> = inputs.docs.iter().map(|(d, _)| d.path.clone()).collect();
    let saved: HashMap<&str, &IndexEntry> = inputs.saved.map(|i| i.docs.iter().map(|e| (e.path.as_str(), e)).collect()).unwrap_or_default();
    let mut out = Vec::new();
    for (mut doc, text) in inputs.docs {
        let (fields, _) = frontmatter(&text);
        let heads = headings(&text);
        let (kind, sure) = classify(&doc.path, &fields, &heads);
        let m = mentions(&doc.path, &text);
        let linked = link(&doc.path, &doc.title, &m, &repo, inputs.map, inputs.features);
        let kept = saved.get(doc.path.as_str());
        doc.hash = text_hash(&text);
        doc.kind = kind;
        doc.placed = if sure { Placed::Rules } else { Placed::Guess };
        doc.summary = summary(&text);
        doc.screens = linked.screens;
        doc.areas = linked.areas;
        doc.features = linked.features;
        doc.refs = linked.refs;
        if let Some((k, screen)) = hand_place(inputs.filed, &doc.path) {
            if let Some(k) = k {
                doc.kind = k;
                doc.placed = Placed::Hand;
            }
            if let Some(s) = screen.filter(|s| screen_ids.contains(s.as_str())) {
                add(&mut doc.screens, &s);
                doc.placed = Placed::Hand;
            }
        }
        if let Some(e) = kept.filter(|e| matches!(e.placed, Placed::Hand | Placed::Agent)) {
            doc.kind = e.kind;
            doc.placed = e.placed;
            for s in e.screens.iter().filter(|s| screen_ids.contains(s.as_str())) {
                add(&mut doc.screens, s);
            }
            for a in &e.areas {
                add(&mut doc.areas, a);
            }
            for f in &e.features {
                add(&mut doc.features, f);
            }
            if !e.summary.is_empty() && doc.summary.is_empty() {
                doc.summary = e.summary.clone();
            }
        }
        for s in doc.screens.clone() {
            if let Some(a) = area_of.get(s.as_str()) {
                add(&mut doc.areas, a);
            }
        }
        doc.obsolete = kept.is_some_and(|e| e.obsolete);
        let set = kept.and_then(|e| e.purpose.zip(e.purpose_by)).filter(|(_, by)| matches!(by, Placed::Hand | Placed::Agent));
        crate::doc_health::place(&mut doc, &text, set);
        let marked = kept.and_then(|e| e.same_as.clone()).filter(|p| p != &doc.path && paths.contains(p.as_str()));
        doc.dup_of = marked.or_else(|| dupes.get(&doc.path).cloned());
        doc.generated = crate::reference::is_generated(&text) && crate::reference::is_generated_path(&doc.path);
        doc.stale = if doc.kind == DocKind::Changelog || doc.obsolete || doc.generated { None } else { staleness(&doc.path, &linked.files, inputs.history, kept.and_then(|e| e.reviewed_commit.as_deref()), inputs.dirty.contains(&doc.path)) };
        out.push(doc);
    }
    let covered: HashSet<&str> = out.iter().filter(|d| !d.generated).flat_map(|d| d.screens.iter().map(String::as_str)).collect();
    let health = DocsHealth {
        total: out.len() as u32,
        stale: out.iter().filter(|d| d.stale.is_some()).count() as u32,
        unsorted: out.iter().filter(|d| d.placed == Placed::Guess && !d.obsolete).count() as u32,
        linked: out.iter().filter(|d| !d.screens.is_empty()).count() as u32,
        duplicates: out.iter().filter(|d| d.dup_of.is_some()).count() as u32,
        meta: out.iter().filter(|d| d.kind == DocKind::Meta).count() as u32,
        screens: screen_ids.len() as u32,
        screens_without_docs: screen_ids.iter().filter(|s| !covered.contains(*s)).count() as u32,
    };
    (out, health)
}

/// Docs that name one of `changed` (or a folder holding it), or cover a screen made of one of them: the docs a change may have made wrong.
pub fn linked_to(docs: &[DocEntry], changed: &[String], map: &FeatureMap) -> Vec<DocEntry> {
    let touched: Vec<&str> = map.areas.iter().flat_map(|a| &a.screens).filter(|s| changed.iter().any(|c| s.touches(c))).map(|s| s.id.as_str()).collect();
    docs.iter()
        .filter(|d| d.kind != DocKind::Changelog && d.kind != DocKind::Meta && !d.obsolete)
        .filter(|d| d.refs.iter().any(|r| changed.iter().any(|c| c == r || c.starts_with(&format!("{r}/")))) || d.screens.iter().any(|s| touched.contains(&s.as_str())))
        .cloned()
        .collect()
}

/// The index to commit: every doc as placed now, keeping the commits each was last reviewed at.
pub fn index_of(docs: &[DocEntry], before: Option<&DocIndex>) -> DocIndex {
    let old: HashMap<&str, &IndexEntry> = before.map(|b| b.docs.iter().map(|e| (e.path.as_str(), e)).collect()).unwrap_or_default();
    DocIndex {
        docs: docs
            .iter()
            .map(|d| IndexEntry {
                path: d.path.clone(),
                title: d.title.clone(),
                kind: d.kind,
                summary: d.summary.clone(),
                areas: d.areas.clone(),
                screens: d.screens.clone(),
                features: d.features.clone(),
                refs: d.refs.clone(),
                reviewed_commit: old.get(d.path.as_str()).and_then(|e| e.reviewed_commit.clone()),
                dup_of: d.dup_of.clone(),
                placed: d.placed,
                obsolete: d.obsolete,
                same_as: old.get(d.path.as_str()).and_then(|e| e.same_as.clone()),
                hash: (!d.hash.is_empty()).then(|| d.hash.clone()),
                sorted_hash: old.get(d.path.as_str()).and_then(|e| e.sorted_hash.clone()),
                purpose: d.purpose.filter(|_| matches!(d.purpose_placed, Placed::Hand | Placed::Agent)),
                purpose_by: matches!(d.purpose_placed, Placed::Hand | Placed::Agent).then_some(d.purpose_placed),
                pins: old.get(d.path.as_str()).map(|e| e.pins.clone()).unwrap_or_default(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapArea;

    fn kind(path: &str, text: &str) -> (DocKind, bool) {
        let (fields, _) = frontmatter(text);
        classify(path, &fields, &headings(text))
    }

    #[test]
    fn classifies_real_layouts() {
        assert_eq!(kind("CLAUDE.md", "# Rules").0, DocKind::Agent);
        assert_eq!(kind("mobile/AGENTS.md", "").0, DocKind::Agent);
        assert_eq!(kind("plugins/mcp/skills/triage/SKILL.md", "").0, DocKind::Agent);
        for meta in ["LICENSE.md", "CODE_OF_CONDUCT.md", "CONTRIBUTING.md", "SECURITY.md", "CLA.md", "CODE_STYLE.md", "WRITING_STYLE.md", "MANIFEST.md"] {
            assert_eq!(kind(meta, "# x").0, DocKind::Meta, "{meta}");
        }
        assert_eq!(kind("docs/CONTRIBUTING.md", "").0, DocKind::Meta);
        assert_ne!(kind("apps/docs/content/docs/users/settings/security.mdx", "").0, DocKind::Meta, "a docs-site page about security");
        assert_eq!(kind("docs/changelog.mdx", "").0, DocKind::Changelog);
        assert_eq!(kind("docs/changelog-entries/2025-01.mdx", "").0, DocKind::Changelog);
        assert_eq!(kind("docs/adr/0003-use-postgres.md", "").0, DocKind::Decision);
        assert_eq!(kind("notes/storage.md", "# Storage\n## Status\nAccepted\n## Context\nx\n## Decision\ny").0, DocKind::Decision);
        assert_eq!(kind("docs/features/FEAT-3.md", "").0, DocKind::Spec);
        assert_eq!(kind("apps/docs/content/docs/self-hosting/configuration/email.mdx", "").0, DocKind::Runbook);
        assert_eq!(kind("docs/api-reference/endpoint/get-rules.mdx", "---\nopenapi: get /rules\n---").0, DocKind::Reference);
        assert_eq!(kind("ARCHITECTURE.md", "").0, DocKind::Reference);
        assert_eq!(kind("packages/ui/README.md", "# ui").0, DocKind::Reference);
        assert_eq!(kind("README.md", "# Shop").0, DocKind::Guide);
        assert_eq!(kind("docs/src/content/docs/guides/navigation.mdx", "").0, DocKind::Guide);
        assert_eq!(kind("docs/src/content/docs/faq.md", ""), (DocKind::Guide, true));
        assert_eq!(kind("docs/src/content/docs/storage.md", "---\ntitle: Storage\n---\nx"), (DocKind::Guide, true));
        assert_eq!(kind("docs/notes/gift-wrap.md", "# Gift wrapping"), (DocKind::Guide, false));
        assert_eq!(kind("notes.md", "Some thoughts."), (DocKind::Guide, false));
        assert_eq!(kind("notes.md", "---\ntype: runbook\n---\nx"), (DocKind::Runbook, true));
    }

    #[test]
    fn summaries_skip_html_badges_and_imports() {
        let readme = "<p align=\"center\"><img src=\"x.png\"></p>\n\n[![ci](b.svg)](x)\n\nimport { Tabs } from 'x';\n\nA calm budgeting app for **couples** who share expenses.\n";
        assert_eq!(summary(readme), "A calm budgeting app for couples who share expenses.");
        assert_eq!(summary("---\ndescription: Frequently asked questions\n---\nBody"), "Frequently asked questions");
        let long = format!("{} end", "word ".repeat(80));
        assert!(summary(&long).ends_with('…'));
    }

    #[test]
    fn finds_paths_routes_and_features() {
        let text = "<CodeBlock file=\"src/app/(app)/_layout.tsx\" />\nSee `src/app/settings/page.tsx:12` and [the hook](../src/hooks/use-budget.ts).\nOpen `/settings/profile` or `/t/:teamUrl/documents`.\nShipped in FEAT-12. Not `npm run dev` or `@scope/pkg` or `https://x.y/z`.\n```\nsrc/ignored.ts FEAT-4\n```";
        let m = mentions("docs/guide.md", text);
        assert_eq!(m.paths, vec!["src/app/(app)/_layout.tsx", "src/app/settings/page.tsx", "src/hooks/use-budget.ts"]);
        assert_eq!(m.routes, vec!["/settings/profile", "/t/:teamUrl/documents"]);
        assert_eq!(m.features, vec!["FEAT-12", "FEAT-4"]);
        assert_eq!(route_key("/(app)/[emailAccountId]/settings"), "*/settings");
        assert_eq!(route_key("/:id/settings"), "*/settings");
    }

    fn screen(id: &str, name: &str, route: &str, files: &[&str]) -> MapScreen {
        MapScreen { id: id.into(), name: name.into(), route: route.into(), files: files.iter().map(|s| s.to_string()).collect(), ..MapScreen::default() }
    }

    fn map() -> FeatureMap {
        FeatureMap {
            areas: vec![
                MapArea { name: "Settings".into(), screens: vec![screen("settings", "Settings", "/settings", &["src/app/settings/page.tsx"]), screen("profile", "Profile", "/settings/profile", &["src/app/settings/profile.tsx"])] },
                MapArea { name: "Budget".into(), screens: vec![screen("budget", "Budget", "/budget", &["src/app/budget.tsx"])] },
                MapArea { name: "Cold Email Blocker".into(), screens: vec![screen("blocker", "Blocker", "/(app)/[id]/cold-email", &["src/app/cold.tsx"])] },
            ],
        }
    }

    fn entry(path: &str, title: &str) -> DocEntry {
        DocEntry { path: path.into(), title: title.into(), ..DocEntry::default() }
    }

    #[test]
    fn links_docs_to_screens_areas_and_features_and_flags_stale_ones() {
        let files: Vec<String> = ["src/app/settings/page.tsx", "src/app/settings/profile.tsx", "src/app/budget.tsx", "src/app/cold.tsx", "src/hooks/use-budget.ts", "docs/guide.md", "docs/budget.md", "docs/cold-email-blocker.mdx", "docs/features/FEAT-2.md", "README.md"].iter().map(|s| s.to_string()).collect();
        let history = vec![
            Commit { sha: "c3".into(), subject: String::new(), files: vec!["src/app/settings/page.tsx".into(), "src/hooks/use-budget.ts".into(), "package.json".into()], lines: vec![30, 25, 400] },
            Commit { sha: "c2".into(), subject: String::new(), files: vec!["docs/guide.md".into()], lines: vec![3] },
            Commit { sha: "c1".into(), subject: String::new(), files: files.clone(), lines: Vec::new() },
        ];
        let docs = vec![
            (entry("docs/guide.md", "Guide"), "# Guide\nEdit `src/app/settings/page.tsx` and `/settings/profile`. Uses [hook](../src/hooks/use-budget.ts).".to_string()),
            (entry("docs/budget.md", "Budget"), "# Budget\nHow budgets work.".to_string()),
            (entry("docs/cold-email-blocker.mdx", "Cold email blocker"), "Blocks cold email.".to_string()),
            (entry("docs/features/FEAT-2.md", "FEAT-2"), "What changed.".to_string()),
            (entry("README.md", "Shop"), "# Shop".to_string()),
        ];
        let features = vec![("FEAT-2".to_string(), vec!["src/app/budget.tsx".to_string()])];
        let saved = DocIndex { docs: vec![IndexEntry { path: "README.md".into(), kind: DocKind::Spec, placed: Placed::Hand, reviewed_commit: None, ..IndexEntry::default() }] };
        let (out, health) = build(Inputs { docs, map: &map(), files: &files, history: &history, dirty: &HashSet::new(), saved: Some(&saved), filed: &BTreeMap::new(), features: &features });
        let get = |p: &str| out.iter().find(|d| d.path == p).expect(p);
        let guide = get("docs/guide.md");
        assert_eq!(guide.screens, vec!["settings", "profile"]);
        assert_eq!(guide.areas, vec!["Settings"]);
        assert_eq!(guide.refs, vec!["src/app/settings/page.tsx", "src/hooks/use-budget.ts"]);
        assert_eq!(guide.stale, Some(Stale { files: vec!["src/app/settings/page.tsx".into(), "src/hooks/use-budget.ts".into()], commits: 1 }));
        assert_eq!(get("docs/budget.md").screens, vec!["budget"], "title names the screen");
        assert_eq!(get("docs/cold-email-blocker.mdx").areas, vec!["Cold Email Blocker"], "title names the area");
        let feat = get("docs/features/FEAT-2.md");
        assert_eq!((feat.features.clone(), feat.screens.clone(), feat.kind), (vec!["FEAT-2".to_string()], vec!["budget".to_string()], DocKind::Spec));
        assert_eq!((get("README.md").kind, get("README.md").placed), (DocKind::Spec, Placed::Hand));
        assert_eq!(health.stale, 1);
        assert_eq!(health.screens_without_docs, 1);
        assert_eq!(health.linked, 3);

        let reviewed = DocIndex { docs: vec![IndexEntry { path: "docs/guide.md".into(), reviewed_commit: Some("c3".into()), ..IndexEntry::default() }] };
        let docs = vec![(entry("docs/guide.md", "Guide"), "`src/app/settings/page.tsx`".to_string())];
        let (out, _) = build(Inputs { docs, map: &map(), files: &files, history: &history, dirty: &HashSet::new(), saved: Some(&reviewed), filed: &BTreeMap::new(), features: &[] });
        assert_eq!(out[0].stale, None, "marked reviewed after the change");
    }

    #[test]
    fn finds_the_docs_a_change_touches() {
        let docs = vec![
            DocEntry { path: "docs/guide.md".into(), refs: vec!["src/app/settings".into()], ..DocEntry::default() },
            DocEntry { path: "docs/budget.md".into(), screens: vec!["budget".into()], ..DocEntry::default() },
            DocEntry { path: "CHANGELOG.md".into(), kind: DocKind::Changelog, refs: vec!["src/app/budget.tsx".into()], ..DocEntry::default() },
            DocEntry { path: "docs/other.md".into(), ..DocEntry::default() },
        ];
        let paths = |changed: &[&str]| linked_to(&docs, &changed.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &map()).into_iter().map(|d| d.path).collect::<Vec<_>>();
        assert_eq!(paths(&["src/app/settings/page.tsx"]), vec!["docs/guide.md"]);
        assert_eq!(paths(&["src/app/budget.tsx"]), vec!["docs/budget.md"]);
        assert!(paths(&["README.md"]).is_empty());
    }

    #[test]
    fn small_or_tooling_changes_dont_make_a_doc_stale() {
        let commit = |files: &[&str], lines: &[u32]| Commit { sha: "x".into(), subject: String::new(), files: files.iter().map(|s| s.to_string()).collect(), lines: lines.to_vec() };
        let history = vec![commit(&["src/a.ts", "app.config.ts", ".github/workflows/ci.yml", "env.ts"], &[4, 300, 300, 300]), commit(&["src/a.ts"], &[10]), commit(&["docs/a.md"], &[1])];
        let watched = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(staleness("docs/a.md", &watched(&["src/a.ts", "app.config.ts", ".github/workflows/ci.yml", "env.ts"]), &history, None, false), None, "14 lines in code and the rest tooling");
        let big = vec![commit(&["src/a.ts"], &[12]), commit(&["src/a.ts"], &[9]), commit(&["docs/a.md"], &[1])];
        assert_eq!(staleness("docs/a.md", &watched(&["src/a.ts"]), &big, None, false), Some(Stale { files: vec!["src/a.ts".into()], commits: 2 }));
        assert!(is_tooling("apps/web/tsconfig.json") && is_tooling("docker/Dockerfile.prod") && is_tooling("apps/web/.env.example") && !is_tooling("src/app/_layout.tsx"));
    }

    #[test]
    fn old_filings_still_place_docs() {
        let filed: BTreeMap<String, String> = [("doc:notes.md".to_string(), "kind:product".to_string()), ("doc:ideas.md".to_string(), "screen:budget".to_string())].into_iter().collect();
        let docs = vec![(entry("notes.md", "Notes"), "Hello there.".to_string()), (entry("ideas.md", "Ideas"), "x".to_string())];
        let (out, health) = build(Inputs { docs, map: &map(), files: &[], history: &[], dirty: &HashSet::new(), saved: None, filed: &filed, features: &[] });
        assert_eq!((out[0].kind, out[0].placed), (DocKind::Spec, Placed::Hand));
        assert_eq!((out[1].screens.clone(), out[1].areas.clone(), out[1].placed), (vec!["budget".to_string()], vec!["Budget".to_string()], Placed::Hand));
        assert_eq!(health.unsorted, 0);
    }

    #[test]
    fn reads_the_sort_block_and_picks_docs_to_sort() {
        let reply = "Sorted.\n```sort\n[{\"path\": \"notes.md\", \"kind\": \"runbook\", \"area\": \"Budget\", \"summary\": \"How to restore a backup.\"}]\n```";
        assert_eq!(sort_block(reply).expect("parses")[0].kind, "runbook");
        let docs = vec![DocEntry { path: "a.md".into(), placed: Placed::Guess, hash: "h1".into(), ..DocEntry::default() }, DocEntry { path: "b.md".into(), placed: Placed::Guess, hash: "h2".into(), ..DocEntry::default() }, DocEntry { path: "c.md".into(), hash: "h3".into(), ..DocEntry::default() }];
        let saved = DocIndex { docs: vec![IndexEntry { path: "a.md".into(), sorted_hash: Some("h1".into()), ..IndexEntry::default() }, IndexEntry { path: "b.md".into(), sorted_hash: Some("old".into()), ..IndexEntry::default() }] };
        assert_eq!(to_sort(&docs, Some(&saved)).iter().map(|d| d.path.as_str()).collect::<Vec<_>>(), vec!["b.md"]);
        assert_eq!(text_hash("x"), text_hash("x"));
        assert_ne!(text_hash("x"), text_hash("y"));
    }

    #[test]
    fn finds_duplicates_by_shared_text() {
        let body = (0..60).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
        let docs = [("README.md", format!("# A\n{body} and more text at the end of it all")), ("docs/README-copy.md", format!("# B\n{body}")), ("other.md", "completely different words here".repeat(20))];
        let d = duplicates(&docs.iter().map(|(p, t)| (*p, t.as_str())).collect::<Vec<_>>());
        assert_eq!(d.get("docs/README-copy.md").map(String::as_str), Some("README.md"));
        assert_eq!(d.len(), 1);
    }
}
