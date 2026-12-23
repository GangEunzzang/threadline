use crate::doc_index::{name_key, DocKind, Placed};
use crate::docs::{field, frontmatter, headings, DocEntry};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// What a reader comes to a doc for, after Diátaxis: to learn by doing, to get a task done, to look something up, or to understand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Tutorial,
    HowTo,
    Reference,
    Explanation,
}

impl Purpose {
    pub const ALL: [Purpose; 4] = [Purpose::Tutorial, Purpose::HowTo, Purpose::Reference, Purpose::Explanation];

    pub fn label(self) -> String {
        match self {
            Purpose::Tutorial => crate::t!("Tutorial", "튜토리얼"),
            Purpose::HowTo => crate::t!("How-to", "방법 안내"),
            Purpose::Reference => crate::t!("Reference", "레퍼런스"),
            Purpose::Explanation => crate::t!("Explanation", "설명"),
        }
    }

    /// The name as written in front matter and agent replies.
    pub fn key(self) -> &'static str {
        match self {
            Purpose::Tutorial => "tutorial",
            Purpose::HowTo => "how_to",
            Purpose::Reference => "reference",
            Purpose::Explanation => "explanation",
        }
    }

    pub fn parse(s: &str) -> Option<Purpose> {
        Some(match s.trim().to_ascii_lowercase().replace(['_', ' '], "-").as_str() {
            "tutorial" | "tutorials" | "learn" | "getting-started" | "quickstart" => Purpose::Tutorial,
            "how-to" | "howto" | "how-tos" | "how-to-guide" | "guide" | "recipe" | "recipes" => Purpose::HowTo,
            "reference" | "references" | "api" => Purpose::Reference,
            "explanation" | "explanations" | "concept" | "concepts" | "background" | "discussion" => Purpose::Explanation,
            _ => return None,
        })
    }
}

/// Kinds that aren't written for a reader of the product: they get no purpose.
pub fn has_purpose(kind: DocKind) -> bool {
    !matches!(kind, DocKind::Changelog | DocKind::Agent | DocKind::Meta)
}

fn quote(s: &str) -> String {
    format!("“{s}”")
}

const TUTORIAL_DIRS: &[&str] = &["tutorial", "tutorials", "getting-started", "quickstart", "quick-start", "learn", "first-steps", "walkthrough", "walkthroughs"];
const HOWTO_DIRS: &[&str] = &["how-to", "howto", "how-tos", "howtos", "guides", "guide", "recipes", "cookbook", "troubleshooting", "faq", "faqs"];
const REFERENCE_DIRS: &[&str] = &["reference", "references", "api", "api-reference", "cli", "configuration", "config", "schema", "glossary", "endpoints"];
const EXPLANATION_DIRS: &[&str] = &["concepts", "concept", "explanation", "explanations", "background", "architecture", "design", "internals", "about", "why", "overview"];

const TUTORIAL_PHRASES: &[&str] = &["in this tutorial", "you will build", "you'll build", "you will learn", "you'll learn", "we will build", "we'll build", "let's build", "let's start", "by the end of this"];
const TUTORIAL_HEADS: &[&str] = &["step 1", "step one", "what you'll build", "what you will build", "what you'll learn", "what you will learn", "next steps", "your first"];
const HOWTO_HEADS: &[&str] = &["prerequisites", "before you begin", "before you start", "requirements", "steps", "troubleshooting"];
const REFERENCE_HEADS: &[&str] = &["parameters", "options", "returns", "arguments", "fields", "properties", "environment variables", "endpoints", "commands", "flags", "methods", "types", "columns", "response", "request", "api", "configuration", "settings"];
const EXPLANATION_HEADS: &[&str] = &["why", "background", "overview", "how it works", "concepts", "architecture", "design", "motivation", "alternatives", "trade-offs", "tradeoffs", "context", "rationale", "introduction"];
const EXPLANATION_WORDS: &[&str] = &[" because ", " why ", "trade-off", "tradeoff", "the reason", "in contrast", "instead of", "we chose", "the idea", "background"];
const VERBS: &[&str] = &["run", "install", "click", "open", "add", "create", "set", "go", "select", "type", "copy", "enter", "choose", "start", "use", "configure", "deploy", "edit", "make", "call", "press", "restart", "check", "update", "remove", "build", "clone", "sign"];

const METHODS: &[&str] = &["GET ", "POST ", "PUT ", "PATCH ", "DELETE ", "HEAD ", "OPTIONS "];

fn heads_starting(heads: &[String], words: &[&str]) -> Vec<String> {
    heads.iter().filter(|h| words.iter().any(|w| h.as_str() == *w || h.starts_with(&format!("{w} ")) || h.starts_with(&format!("{w}:")))).cloned().collect()
}

/// A doc's purpose and the reason, or None for changelogs, agent instructions and repo meta.
pub fn purpose(path: &str, fields: &[(String, String)], heads: &[(u8, String)], body: &str, kind: DocKind) -> Option<(Purpose, String)> {
    for key in ["diataxis", "purpose", "doc_purpose", "doc-purpose"] {
        if let Some(p) = field(fields, key).and_then(Purpose::parse) {
            return Some((p, crate::t!("Its front matter says {}", "앞머리에 {}(이)라고 적혀 있어요", quote(field(fields, key).unwrap_or_default()))));
        }
    }
    if !has_purpose(kind) {
        return None;
    }
    let lower = path.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').collect();
    let name = parts.last().copied().unwrap_or("");
    let stem = name.rsplit_once('.').map(|(n, _)| n).unwrap_or(name);
    let dirs = &parts[..parts.len().saturating_sub(1)];
    let placed = |list: &[&str]| -> Option<String> {
        if let Some(d) = dirs.iter().rev().find(|d| list.contains(*d)) {
            return Some(crate::t!("Filed under {}", "{} 아래에 있어요", quote(d)));
        }
        list.contains(&stem).then(|| crate::t!("Named {}", "이름이 {}예요", quote(name)))
    };
    for (list, p) in [(TUTORIAL_DIRS, Purpose::Tutorial), (REFERENCE_DIRS, Purpose::Reference), (EXPLANATION_DIRS, Purpose::Explanation), (HOWTO_DIRS, Purpose::HowTo)] {
        if let Some(why) = placed(list) {
            return Some((p, why));
        }
    }
    if matches!(kind, DocKind::Decision | DocKind::Spec) {
        return Some((Purpose::Explanation, crate::t!("Decisions and specs explain why", "결정 기록과 명세는 이유를 설명해요")));
    }

    let heads: Vec<String> = heads.iter().filter(|(l, _)| *l <= 3).map(|(_, h)| h.to_ascii_lowercase()).collect();
    let title = heads.first().cloned().unwrap_or_else(|| stem.replace(['-', '_'], " "));
    let mut fence = false;
    let (mut steps, mut imperative, mut table_rows, mut paras) = (0u32, 0u32, 0u32, 0u32);
    let mut text = String::new();
    let mut methods = 0u32;
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence || t.is_empty() {
            continue;
        }
        if t.starts_with('|') {
            table_rows += 1;
            continue;
        }
        if t.starts_with('#') {
            if METHODS.iter().any(|m| t.trim_start_matches('#').trim_start().starts_with(m)) {
                methods += 1;
            }
            continue;
        }
        let item = t.split_once(". ").filter(|(n, _)| !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit())).map(|(_, r)| r);
        if item.is_some() {
            steps += 1;
        }
        let rest = item.or_else(|| t.strip_prefix("- ")).or_else(|| t.strip_prefix("* "));
        if let Some(first) = rest.and_then(|r| r.split_whitespace().next()) {
            let w = first.trim_matches(|c: char| !c.is_alphabetic()).to_ascii_lowercase();
            if VERBS.contains(&w.as_str()) {
                imperative += 1;
            }
        } else if t.len() > 80 {
            paras += 1;
        }
        text.push(' ');
        text.push_str(&t.to_ascii_lowercase());
        text.push(' ');
    }
    let tut_phrases: Vec<&str> = TUTORIAL_PHRASES.iter().copied().filter(|p| text.contains(p)).collect();
    let tut_heads = heads_starting(&heads, TUTORIAL_HEADS);
    let how_heads = heads_starting(&heads, HOWTO_HEADS);
    let how_title = title.starts_with("how to") || heads.iter().any(|h| h.starts_with("how to "));
    let ref_heads = heads_starting(&heads, REFERENCE_HEADS);
    let exp_heads = heads_starting(&heads, EXPLANATION_HEADS);
    let exp_words = EXPLANATION_WORDS.iter().filter(|w| text.contains(*w)).count() as u32;

    let mut scored: Vec<(Purpose, u32, String)> = Vec::new();
    let tut = 3 * tut_phrases.len() as u32 + 2 * tut_heads.len() as u32 + u32::from(steps >= 3 && !tut_phrases.is_empty());
    scored.push((Purpose::Tutorial, tut, match (tut_phrases.first(), tut_heads.first()) {
        (Some(p), _) => crate::t!("Says {} and walks through steps", "{}(이)라고 하며 단계를 따라가요", quote(p)),
        (None, Some(h)) => crate::t!("A {} heading", "{} 제목이 있어요", quote(h)),
        _ => String::new(),
    }));
    let how = 3 * u32::from(how_title) + 2 * how_heads.len().min(2) as u32 + if steps >= 3 { 2 } else { 0 } + u32::from(imperative >= 3);
    scored.push((Purpose::HowTo, how, if how_title {
        crate::t!("Its title starts with “How to”", "제목이 “How to”로 시작해요")
    } else if let Some(h) = how_heads.first() {
        crate::t!("A {} heading and {} steps", "{} 제목과 {}단계", quote(h), steps.max(imperative))
    } else {
        crate::t!("{} numbered steps", "번호 붙은 단계 {}개", steps.max(imperative))
    }));
    let refs = 3 * u32::from(!ref_heads.is_empty()) + u32::from(ref_heads.len() >= 2) + if table_rows >= 4 { 2 } else { 0 } + if methods > 0 { 3 } else { 0 };
    scored.push((Purpose::Reference, refs, if methods > 0 {
        crate::t!("Lists {} endpoints", "엔드포인트 {}개를 나열해요", methods)
    } else if let Some(h) = ref_heads.first() {
        crate::t!("A {} heading and tables", "{} 제목과 표", quote(h))
    } else {
        crate::t!("Mostly tables", "대부분 표예요")
    }));
    let exp = 3 * u32::from(!exp_heads.is_empty()) + if exp_words >= 3 { 2 } else { 0 } + u32::from(paras >= 4 && steps == 0 && table_rows == 0);
    scored.push((Purpose::Explanation, exp, if let Some(h) = exp_heads.first() {
        crate::t!("A {} heading and prose that explains", "{} 제목과 설명하는 글", quote(h))
    } else {
        crate::t!("Prose about why, not steps", "단계가 아니라 이유를 다뤄요")
    }));
    scored.sort_by_key(|a| std::cmp::Reverse(a.1));
    if let Some((p, score, why)) = scored.first().filter(|(_, s, _)| *s >= 3)
        && scored.get(1).is_none_or(|second| second.1 < *score)
    {
        return Some((*p, why.clone()));
    }
    Some(match kind {
        DocKind::Reference => (Purpose::Reference, crate::t!("Typed as reference", "레퍼런스 종류예요")),
        DocKind::Runbook => (Purpose::HowTo, crate::t!("Runbooks are steps for one task", "운영 절차는 한 작업의 단계예요")),
        _ if stem == "readme" && steps + imperative >= 2 => (Purpose::Tutorial, crate::t!("A README that gets you started", "시작을 돕는 README예요")),
        _ if stem == "readme" || stem == "index" => (Purpose::Explanation, crate::t!("A README that says what this is", "무엇인지 말하는 README예요")),
        _ if paras >= 3 && steps == 0 => (Purpose::Explanation, crate::t!("Prose about why, not steps", "단계가 아니라 이유를 다뤄요")),
        _ => (Purpose::HowTo, crate::t!("A guide with no stronger signal", "다른 단서가 없는 가이드예요")),
    })
}

/// A link in a doc that leads nowhere.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrokenLink {
    pub doc: String,
    pub line: u32,
    pub target: String,
    /// The file is there but the heading the link names isn't.
    pub anchor: bool,
}

/// A heading's id on GitHub, the same as the Docs screen gives it.
pub fn slug(text: &str) -> String {
    crate::doc_anchor::github_slug(text)
}

/// Every id a link to a heading of this doc may use, under any of the renderers `doc_anchor` knows.
pub fn anchors(text: &str) -> HashSet<String> {
    crate::doc_anchor::anchors(text)
}

/// Each `](target)` outside code with its 1-based line.
pub fn links(text: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let mut fence = false;
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let mut plain = String::new();
        let mut code = false;
        for c in line.chars() {
            if c == '`' {
                code = !code;
            } else if !code {
                plain.push(c);
            }
        }
        let mut rest = plain.as_str();
        while let Some(at) = rest.find("](") {
            let after = &rest[at + 2..];
            let Some(end) = after.find(')') else { break };
            let target = after[..end].split_whitespace().next().unwrap_or("").trim_matches(['<', '>']).to_string();
            if !target.is_empty() {
                out.push((i as u32 + 1, target));
            }
            rest = &after[end..];
        }
    }
    out
}

fn join(from: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

/// Docs and files a link can point at.
pub struct LinkTargets<'a> {
    pub files: HashSet<&'a str>,
    pub dirs: HashSet<String>,
    /// Heading ids per doc.
    pub anchors: HashMap<&'a str, HashSet<String>>,
}

impl<'a> LinkTargets<'a> {
    pub fn new(files: &'a [String], docs: &[(&'a str, &str)]) -> Self {
        let mut dirs = HashSet::new();
        for f in files.iter().map(String::as_str).chain(docs.iter().map(|(p, _)| *p)) {
            let mut at = f;
            while let Some((d, _)) = at.rsplit_once('/') {
                dirs.insert(d.to_string());
                at = d;
            }
        }
        let mut set: HashSet<&str> = files.iter().map(String::as_str).collect();
        set.extend(docs.iter().map(|(p, _)| *p));
        let mut by_doc: HashMap<&str, HashSet<String>> = docs.iter().map(|(p, t)| (*p, anchors(t))).collect();
        // A long reference page is split into parts; a link to a heading it used to hold still lands, on the part that holds it now.
        for (part, _) in docs.iter().filter(|(p, _)| crate::reference::is_part_path(p)) {
            let Some(parent) = part.rsplit_once('/').map(|(dir, _)| format!("{dir}.md")) else { continue };
            let Some(whole) = set.get(parent.as_str()).copied() else { continue };
            let ids = by_doc.get(part).cloned().unwrap_or_default();
            by_doc.entry(whole).or_default().extend(ids);
        }
        LinkTargets { files: set, dirs, anchors: by_doc }
    }

    /// The file a relative link means, trying the extensions and index pages docs sites leave out.
    fn find(&self, path: &str) -> Option<String> {
        if self.files.contains(path) {
            return Some(path.to_string());
        }
        for ext in [".md", ".mdx"] {
            let p = format!("{path}{ext}");
            if self.files.contains(p.as_str()) {
                return Some(p);
            }
        }
        let dir = path.trim_end_matches('/');
        for index in ["index.md", "index.mdx", "README.md", "readme.md"] {
            let p = if dir.is_empty() { index.to_string() } else { format!("{dir}/{index}") };
            if self.files.contains(p.as_str()) {
                return Some(p);
            }
        }
        self.dirs.contains(dir).then(|| dir.to_string())
    }

    /// The links in `doc` that lead nowhere, and the docs it links to.
    pub fn check(&self, doc: &str, text: &str) -> (Vec<BrokenLink>, Vec<String>) {
        let mut broken = Vec::new();
        let mut to = Vec::new();
        let (_, body) = frontmatter(text);
        let skipped = text.lines().count() - body.lines().count();
        for (line, target) in links(body) {
            let lower = target.to_ascii_lowercase();
            if lower.contains("://") || lower.starts_with("mailto:") || lower.starts_with("tel:") || lower.starts_with('/') || lower.starts_with("{") || lower.contains("{{") {
                continue;
            }
            let (path, anchor) = match target.split_once('#') {
                Some((p, a)) => (p, Some(a)),
                None => (target.as_str(), None),
            };
            let path = path.split('?').next().unwrap_or(path);
            let line = line + skipped as u32;
            let found = if path.is_empty() { Some(doc.to_string()) } else { join(doc, &percent_decode(path)).and_then(|p| self.find(&p)) };
            let Some(found) = found else {
                broken.push(BrokenLink { doc: doc.to_string(), line, target: target.clone(), anchor: false });
                continue;
            };
            if found != doc && crate::docs::is_markdown(&found) && !to.contains(&found) {
                to.push(found.clone());
            }
            if let Some(a) = anchor.filter(|a| !a.is_empty())
                && let Some(known) = self.anchors.get(found.as_str())
                && !crate::doc_anchor::resolves(known, &percent_decode(a))
            {
                broken.push(BrokenLink { doc: doc.to_string(), line, target: target.clone(), anchor: true });
            }
        }
        (broken, to)
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A part of the code docs are scored per: a map area, a backend domain, or a code folder when there is neither.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HealthArea {
    pub name: String,
    /// Folders and files whose docs belong to it.
    pub dirs: Vec<String>,
}

/// Areas from the code folders under the usual source roots, for a repository with no map.
pub fn code_areas(files: &[String]) -> Vec<HealthArea> {
    const ROOTS: &[&str] = &["app", "src", "lib", "api", "server", "backend", "services", "internal", "pkg", "modules", "domains", "features", "apps", "packages"];
    const GENERIC: &[&str] = &["components", "utils", "util", "helpers", "lib", "shared", "common", "types", "hooks", "styles", "assets", "config", "tests", "test", "__tests__", "fixtures", "static", "public", "migrations", "__pycache__", "core", "src", "app"];
    const CODE: &[&str] = &["py", "ts", "tsx", "js", "jsx", "mjs", "go", "rs", "rb", "java", "kt", "swift", "php", "cs", "ex", "dart", "vue", "svelte"];
    let mut counts: HashMap<String, usize> = HashMap::new();
    for f in files {
        let parts: Vec<&str> = f.split('/').collect();
        if parts.len() < 3 || parts.iter().any(|p| crate::docs::TEST_DIRS.contains(p) || *p == "node_modules" || *p == "tests" || p.starts_with('.')) {
            continue;
        }
        let ext = parts[parts.len() - 1].rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        if !CODE.contains(&ext) {
            continue;
        }
        let Some(root) = parts.iter().position(|p| ROOTS.contains(p)) else { continue };
        let mut at = root + 1;
        while at < parts.len() - 1 && (ROOTS.contains(&parts[at]) || parts[at] == "src") {
            at += 1;
        }
        if at >= parts.len() - 1 || GENERIC.contains(&parts[at]) || parts[at].starts_with('(') || parts[at].starts_with('[') {
            continue;
        }
        *counts.entry(parts[..=at].join("/")).or_default() += 1;
    }
    let mut list: Vec<(String, usize)> = counts.into_iter().filter(|(_, n)| *n >= 2).collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.truncate(16);
    list.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out: Vec<HealthArea> = Vec::new();
    for (dir, _) in list {
        let name = dir.rsplit('/').next().unwrap_or(&dir).replace(['_', '-'], " ");
        match out.iter_mut().find(|a| a.name == name) {
            Some(a) => a.dirs.push(dir),
            None => out.push(HealthArea { name, dirs: vec![dir] }),
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum GapKind {
    /// No doc covers the area at all.
    NoDocs,
    NoOverview,
    NoReference,
    NoHowTo,
    Stale,
    Broken,
    Duplicates,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Gap {
    pub kind: GapKind,
    /// The docs it is about: the stale ones, those with broken links, the copies.
    pub docs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AreaHealth {
    pub name: String,
    pub score: u8,
    pub docs: Vec<String>,
    pub gaps: Vec<Gap>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ScorePart {
    Coverage,
    Freshness,
    Links,
    Duplicates,
    Orphans,
}

impl ScorePart {
    pub fn weight(self) -> u8 {
        match self {
            ScorePart::Coverage => 40,
            ScorePart::Freshness => 25,
            ScorePart::Links => 15,
            ScorePart::Duplicates => 10,
            ScorePart::Orphans => 10,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PartScore {
    pub part: ScorePart,
    /// Points out of the part's weight.
    pub points: u8,
    pub weight: u8,
    /// How many count against it, and out of how many.
    pub bad: u32,
    pub of: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocsScore {
    /// 0 to 100.
    pub score: u8,
    pub parts: Vec<PartScore>,
    /// Weakest first.
    pub areas: Vec<AreaHealth>,
    pub broken: Vec<BrokenLink>,
    /// Docs nothing links to that belong to no area, screen or feature.
    pub orphans: Vec<String>,
    /// Where the areas come from: `map`, `domains` or `folders`.
    pub source: String,
}

fn ratio_points(weight: u8, bad: u32, of: u32) -> u8 {
    if of == 0 {
        return weight;
    }
    (f64::from(weight) * (1.0 - f64::from(bad.min(of)) / f64::from(of))).round() as u8
}

fn under(path: &str, dir: &str) -> bool {
    path == dir || path.starts_with(&format!("{dir}/"))
}

/// Which docs belong to an area: placed there, pointing into its folders, kept in them, or named after it.
fn belongs(d: &DocEntry, a: &HealthArea) -> bool {
    if d.areas.iter().any(|x| x == &a.name) {
        return true;
    }
    if a.dirs.iter().any(|dir| d.refs.iter().any(|r| under(r, dir) || under(dir, r) && r.contains('/')) || under(&d.path, dir)) {
        return true;
    }
    let key = name_key(&a.name);
    let stem = d.path.rsplit('/').next().unwrap_or(&d.path);
    let stem = stem.rsplit_once('.').map(|(n, _)| n).unwrap_or(stem);
    key.len() >= 3 && (name_key(&d.title) == key || name_key(stem) == key)
}

pub struct ScoreInputs<'a> {
    pub docs: &'a [DocEntry],
    pub texts: &'a [(String, String)],
    pub files: &'a [String],
    pub areas: &'a [HealthArea],
    pub source: &'a str,
    /// Docs a docs-site sidebar lists: they aren't orphans.
    pub listed: &'a HashSet<String>,
}

/// The docs' health: coverage per area, freshness, links, copies and orphans, as a score out of 100 with its parts.
pub fn score(input: ScoreInputs) -> DocsScore {
    let prose: Vec<&DocEntry> = input.docs.iter().filter(|d| has_purpose(d.kind) && !d.obsolete).collect();
    let pairs: Vec<(&str, &str)> = input.texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let targets = LinkTargets::new(input.files, &pairs);
    let mut broken: Vec<BrokenLink> = Vec::new();
    let mut inbound: HashMap<String, u32> = HashMap::new();
    let mut total_links = 0u32;
    for (path, text) in input.texts {
        total_links += links(frontmatter(text).1).iter().filter(|(_, t)| !t.contains("://") && !t.starts_with('/') && !t.starts_with("mailto:")).count() as u32;
        let (bad, to) = targets.check(path, text);
        broken.extend(bad);
        for t in to {
            *inbound.entry(t).or_default() += 1;
        }
    }
    let broken_docs: HashSet<&str> = broken.iter().map(|b| b.doc.as_str()).collect();
    let orphans: Vec<String> = prose
        .iter()
        .filter(|d| {
            let name = d.path.rsplit('/').next().unwrap_or(&d.path).to_ascii_lowercase();
            d.path.contains('/') && !name.starts_with("readme.") && !name.starts_with("index.") && d.areas.is_empty() && d.screens.is_empty() && d.features.is_empty() && inbound.get(&d.path).is_none_or(|n| *n == 0) && !input.listed.contains(&d.path) && !d.path.starts_with("threadline/")
        })
        .map(|d| d.path.clone())
        .collect();

    let mut areas: Vec<AreaHealth> = Vec::new();
    let mut coverage_sum = 0f64;
    for a in input.areas {
        let mine: Vec<&&DocEntry> = prose.iter().filter(|d| belongs(d, a)).collect();
        let has = |p: crate::doc_health::Purpose| mine.iter().any(|d| d.purpose == Some(p));
        let overview = has(Purpose::Explanation) || has(Purpose::Tutorial);
        let reference = has(Purpose::Reference);
        let howto = has(Purpose::HowTo) || has(Purpose::Tutorial);
        let coverage = if mine.is_empty() { 0.0 } else { 0.4 * f64::from(u8::from(overview)) + 0.3 * f64::from(u8::from(reference)) + 0.3 * f64::from(u8::from(howto)) };
        coverage_sum += coverage;
        let stale: Vec<String> = mine.iter().filter(|d| d.stale.is_some() || d.stale_pins > 0).map(|d| d.path.clone()).collect();
        let dupes: Vec<String> = mine.iter().filter(|d| d.dup_of.is_some()).map(|d| d.path.clone()).collect();
        let bad_links: Vec<String> = mine.iter().filter(|d| broken_docs.contains(d.path.as_str())).map(|d| d.path.clone()).collect();
        let n = mine.len().max(1) as f64;
        let fresh = 1.0 - stale.len() as f64 / n;
        let linked = 1.0 - bad_links.len() as f64 / n;
        let unique = 1.0 - dupes.len() as f64 / n;
        let s = if mine.is_empty() { 0.0 } else { 100.0 * (0.5 * coverage + 0.3 * fresh + 0.1 * linked + 0.1 * unique) };
        let mut gaps = Vec::new();
        if mine.is_empty() {
            gaps.push(Gap { kind: GapKind::NoDocs, docs: Vec::new() });
        } else {
            if !overview {
                gaps.push(Gap { kind: GapKind::NoOverview, docs: Vec::new() });
            }
            if !reference {
                gaps.push(Gap { kind: GapKind::NoReference, docs: Vec::new() });
            }
            if !howto {
                gaps.push(Gap { kind: GapKind::NoHowTo, docs: Vec::new() });
            }
        }
        if !stale.is_empty() {
            gaps.push(Gap { kind: GapKind::Stale, docs: stale });
        }
        if !bad_links.is_empty() {
            gaps.push(Gap { kind: GapKind::Broken, docs: bad_links });
        }
        if !dupes.is_empty() {
            gaps.push(Gap { kind: GapKind::Duplicates, docs: dupes });
        }
        areas.push(AreaHealth { name: a.name.clone(), score: s.round() as u8, docs: mine.iter().map(|d| d.path.clone()).collect(), gaps });
    }
    areas.sort_by(|a, b| a.score.cmp(&b.score).then_with(|| a.name.cmp(&b.name)));

    let coverage = if input.areas.is_empty() {
        let has = |p: Purpose| prose.iter().any(|d| d.purpose == Some(p));
        0.4 * f64::from(u8::from(has(Purpose::Explanation) || has(Purpose::Tutorial))) + 0.3 * f64::from(u8::from(has(Purpose::Reference))) + 0.3 * f64::from(u8::from(has(Purpose::HowTo) || has(Purpose::Tutorial)))
    } else {
        coverage_sum / input.areas.len() as f64
    };
    // The parts of a split reference page are one document, counted once as the page they belong to.
    let whole: Vec<&&DocEntry> = prose.iter().filter(|d| !crate::reference::is_part_path(&d.path)).collect();
    let n = whole.len() as u32;
    let weak = |pts: f64, of: u32| ((1.0 - pts) * f64::from(of)).round() as u32;
    let stale = whole.iter().filter(|d| d.stale.is_some() || d.stale_pins > 0).count() as u32;
    let dupes = whole.iter().filter(|d| d.dup_of.is_some()).count() as u32;
    let cov_of = input.areas.len().max(1) as u32;
    let parts = vec![
        PartScore { part: ScorePart::Coverage, points: (f64::from(ScorePart::Coverage.weight()) * coverage).round() as u8, weight: ScorePart::Coverage.weight(), bad: weak(coverage, cov_of), of: cov_of },
        PartScore { part: ScorePart::Freshness, points: ratio_points(ScorePart::Freshness.weight(), stale, n), weight: ScorePart::Freshness.weight(), bad: stale, of: n },
        PartScore { part: ScorePart::Links, points: ratio_points(ScorePart::Links.weight(), broken.len() as u32, total_links), weight: ScorePart::Links.weight(), bad: broken.len() as u32, of: total_links },
        PartScore { part: ScorePart::Duplicates, points: ratio_points(ScorePart::Duplicates.weight(), dupes, n), weight: ScorePart::Duplicates.weight(), bad: dupes, of: n },
        PartScore { part: ScorePart::Orphans, points: ratio_points(ScorePart::Orphans.weight(), orphans.len() as u32, n), weight: ScorePart::Orphans.weight(), bad: orphans.len() as u32, of: n },
    ];
    let total: u32 = parts.iter().map(|p| u32::from(p.points)).sum();
    DocsScore { score: if input.docs.is_empty() { 0 } else { total.min(100) as u8 }, parts, areas, broken, orphans, source: input.source.to_string() }
}

/// A doc's purpose as people or Tidy set it, else as read from the doc.
pub fn place(doc: &mut DocEntry, text: &str, kept: Option<(Purpose, Placed)>) {
    let (fields, body) = frontmatter(text);
    let heads = headings(text);
    match (kept, has_purpose(doc.kind)) {
        (Some((p, by)), true) => {
            doc.purpose = Some(p);
            doc.purpose_placed = by;
            doc.purpose_reason = match by {
                Placed::Agent => crate::t!("Set by Tidy", "정리에서 정했어요"),
                _ => crate::t!("Set by hand", "직접 정했어요"),
            };
        }
        _ => {
            let found = purpose(&doc.path, &fields, &heads, body, doc.kind);
            doc.purpose = found.as_ref().map(|(p, _)| *p);
            doc.purpose_reason = found.map(|(_, r)| r).unwrap_or_default();
            doc.purpose_placed = Placed::Rules;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(path: &str, text: &str, kind: DocKind) -> Option<Purpose> {
        let (fields, body) = frontmatter(text);
        purpose(path, &fields, &headings(text), body, kind).map(|(p, _)| p)
    }

    #[test]
    fn classifies_along_diataxis() {
        assert_eq!(of("docs/a.md", "---\ndiataxis: how-to\n---\n# A", DocKind::Guide), Some(Purpose::HowTo));
        assert_eq!(of("docs/tutorials/first-app.md", "# First app", DocKind::Guide), Some(Purpose::Tutorial));
        assert_eq!(of("docs/concepts/sync.md", "# Sync", DocKind::Guide), Some(Purpose::Explanation));
        assert_eq!(of("docs/reference/cli.md", "# CLI", DocKind::Reference), Some(Purpose::Reference));
        assert_eq!(of("docs/guides/deploy.md", "# Deploy", DocKind::Guide), Some(Purpose::HowTo));
        assert_eq!(of("CHANGELOG.md", "# Changes", DocKind::Changelog), None);
        assert_eq!(of("CLAUDE.md", "# Rules", DocKind::Agent), None);
        assert_eq!(of("docs/adr/0001-db.md", "# Use Postgres", DocKind::Decision), Some(Purpose::Explanation));
        let tutorial = "# Build a todo app\n\nIn this tutorial you'll build a small app.\n\n1. Install it\n2. Run it\n3. Open it\n";
        assert_eq!(of("docs/todo.md", tutorial, DocKind::Guide), Some(Purpose::Tutorial));
        let howto = "# How to rotate keys\n\n## Prerequisites\n\nAccess.\n\n1. Open settings\n2. Click rotate\n3. Copy the key\n";
        assert_eq!(of("docs/keys.md", howto, DocKind::Guide), Some(Purpose::HowTo));
        let reference = "# Orders\n\n## Parameters\n\n| name | type |\n|---|---|\n| id | int |\n| status | str |\n| total | dec |\n\n## Returns\n\nAn order.";
        assert_eq!(of("docs/orders.md", reference, DocKind::Guide), Some(Purpose::Reference));
        let explain = "# Why we cache\n\n## Background\n\nWe cache because reads dominate, and the trade-off is staleness. The reason is cost, in contrast to writes.";
        assert_eq!(of("docs/cache.md", explain, DocKind::Guide), Some(Purpose::Explanation));
        let (fields, body) = frontmatter(howto);
        let (_, why) = purpose("docs/keys.md", &fields, &headings(howto), body, DocKind::Guide).expect("purpose");
        assert!(why.contains("How to"), "{why}");
    }

    #[test]
    fn finds_broken_links_and_anchors() {
        let files: Vec<String> = ["docs/a.md", "docs/b.md", "src/x.ts", "docs/img/shot.png", "docs/site/setup.mdx"].iter().map(|s| s.to_string()).collect();
        let a = "# A\n\nSee [b](b.md#install), [gone](missing.md), [x](../src/x.ts), [top](#a), [nope](#nope), [site](site/setup), [web](https://x.y), `[code](no.md)`\n![shot](img/shot.png) ![lost](img/lost.png)\n```\n[fenced](gone.md)\n```";
        let b = "# B\n\n## Install\n\nText";
        let docs = [("docs/a.md", a), ("docs/b.md", b)];
        let targets = LinkTargets::new(&files, &docs);
        let (broken, to) = targets.check("docs/a.md", a);
        assert_eq!(broken.iter().map(|b| (b.target.as_str(), b.anchor, b.line)).collect::<Vec<_>>(), vec![("missing.md", false, 3), ("#nope", true, 3), ("img/lost.png", false, 4)]);
        assert_eq!(to, vec!["docs/b.md", "docs/site/setup.mdx"]);
    }

    #[test]
    fn folders_of_one_name_are_one_area() {
        let files: Vec<String> = ["api/shipments/admin.py", "api/shipments/external.py", "app/shipments/service.py", "app/shipments/models.py", "app/pick_lists/models.py", "app/pick_lists/schemas.py"].iter().map(|s| s.to_string()).collect();
        let areas = code_areas(&files);
        assert_eq!(areas.iter().map(|a| (a.name.as_str(), a.dirs.clone())).collect::<Vec<_>>(), vec![("shipments", vec!["api/shipments".to_string(), "app/shipments".to_string()]), ("pick lists", vec!["app/pick_lists".to_string()])]);
    }

    #[test]
    fn links_to_numbered_and_non_latin_headings_are_not_broken() {
        let files: Vec<String> = ["docs/rules.md", "docs/index.md"].iter().map(|s| s.to_string()).collect();
        let rules = "# 규칙\n\n## 1. Error code 규칙\n\n### 1.2 이름 짓기\n\n## インストール方法\n\n## `orders-v2` 내보내기 (beta)\n\n## FAQ\n\n## FAQ\n";
        let index = "[a](rules.md#1-error-code-규칙) [b](rules.md#12-이름-짓기) [c](rules.md#%EC%9D%B4%EB%A6%84-%EC%A7%93%EA%B8%B0) [d](rules.md#インストール方法) [e](rules.md#orders-v2-내보내기-beta) [f](rules.md#faq-1) [g](rules.md#_1-error-code-규칙)\n[bad](rules.md#2-error-code-규칙) [bad](rules.md#faq-2)\n";
        let docs = [("docs/rules.md", rules), ("docs/index.md", index)];
        let (broken, _) = LinkTargets::new(&files, &docs).check("docs/index.md", index);
        assert_eq!(broken.iter().map(|b| (b.target.as_str(), b.line)).collect::<Vec<_>>(), vec![("rules.md#2-error-code-규칙", 2), ("rules.md#faq-2", 2)]);
    }

    fn doc(path: &str, purpose: Option<Purpose>, areas: &[&str]) -> DocEntry {
        DocEntry { path: path.into(), title: path.into(), purpose, areas: areas.iter().map(|s| s.to_string()).collect(), ..DocEntry::default() }
    }

    #[test]
    fn scores_areas_and_lists_gaps() {
        let mut stale = doc("docs/checkout-howto.md", Some(Purpose::HowTo), &["Checkout"]);
        stale.stale = Some(crate::doc_index::Stale { files: vec!["src/cart.ts".into()], commits: 3 });
        let docs = vec![
            doc("docs/checkout.md", Some(Purpose::Explanation), &["Checkout"]),
            stale,
            doc("docs/checkout-api.md", Some(Purpose::Reference), &["Checkout"]),
            doc("docs/notes/lonely.md", Some(Purpose::HowTo), &[]),
            doc("README.md", Some(Purpose::Tutorial), &[]),
        ];
        let texts: Vec<(String, String)> = vec![("docs/checkout.md".into(), "# Checkout\n[api](checkout-api.md) [gone](gone.md)".into()), ("README.md".into(), "[c](docs/checkout.md)".into())];
        let areas = vec![HealthArea { name: "Checkout".into(), dirs: vec![] }, HealthArea { name: "Attend".into(), dirs: vec!["app/attend".into()] }];
        let files = vec!["docs/checkout.md".to_string(), "docs/checkout-api.md".to_string()];
        let s = score(ScoreInputs { docs: &docs, texts: &texts, files: &files, areas: &areas, source: "map", listed: &HashSet::new() });
        assert_eq!(s.areas[0].name, "Attend");
        assert_eq!(s.areas[0].score, 0);
        assert_eq!(s.areas[0].gaps, vec![Gap { kind: GapKind::NoDocs, docs: vec![] }]);
        let checkout = &s.areas[1];
        assert_eq!(checkout.gaps.iter().map(|g| g.kind).collect::<Vec<_>>(), vec![GapKind::Stale, GapKind::Broken]);
        assert!(checkout.score > 70 && checkout.score < 100, "{}", checkout.score);
        assert_eq!(s.orphans, vec!["docs/notes/lonely.md"]);
        assert_eq!(s.broken.len(), 1);
        let part = |p: ScorePart| s.parts.iter().find(|x| x.part == p).expect("part").clone();
        assert_eq!((part(ScorePart::Coverage).points, part(ScorePart::Freshness).bad, part(ScorePart::Orphans).bad), (20, 1, 1));
        assert_eq!(s.score as u32, s.parts.iter().map(|p| u32::from(p.points)).sum::<u32>());
    }

    #[test]
    fn code_folders_become_areas_without_a_map() {
        let files: Vec<String> = ["app/orders/router.py", "app/orders/models.py", "app/customers/router.py", "app/customers/service.py", "app/main.py", "app/utils/x.py", "app/utils/y.py", "tests/orders/test_a.py", "tests/orders/test_b.py"].iter().map(|s| s.to_string()).collect();
        let areas = code_areas(&files);
        assert_eq!(areas.iter().map(|a| (a.name.as_str(), a.dirs[0].as_str())).collect::<Vec<_>>(), vec![("customers", "app/customers"), ("orders", "app/orders")]);
        let d = DocEntry { path: "docs/orders.md".into(), title: "Orders".into(), ..DocEntry::default() };
        assert!(belongs(&d, &areas[1]));
    }
    #[test]
    fn a_split_page_counts_once_and_keeps_the_anchors_of_its_parts() {
        let docs = vec![doc("docs/guide.md", Some(Purpose::HowTo), &[]), doc("threadline/reference/database.md", Some(Purpose::Reference), &[]), doc("threadline/reference/database/orders.md", Some(Purpose::Reference), &[]), doc("threadline/reference/database/users.md", Some(Purpose::Reference), &[])];
        let texts = vec![
            ("docs/guide.md".to_string(), "# Guide\n\nSee [orders](../threadline/reference/database.md#orders) and [nothing](../threadline/reference/database.md#gone).\n".to_string()),
            ("threadline/reference/database.md".to_string(), "# Database\n\n- [orders](database/orders.md#orders)\n".to_string()),
            ("threadline/reference/database/orders.md".to_string(), "# Database · orders\n\n## orders\n".to_string()),
            ("threadline/reference/database/users.md".to_string(), "# Database · users\n\n## users\n".to_string()),
        ];
        let files: Vec<String> = Vec::new();
        let s = score(ScoreInputs { docs: &docs, texts: &texts, files: &files, areas: &[], source: "folders", listed: &HashSet::new() });
        assert_eq!(s.broken.iter().map(|b| b.target.as_str()).collect::<Vec<_>>(), vec!["../threadline/reference/database.md#gone"], "a heading that moved to a part still resolves");
        let of = |p: ScorePart| s.parts.iter().find(|x| x.part == p).map(|x| x.of);
        assert_eq!((of(ScorePart::Freshness), of(ScorePart::Duplicates), of(ScorePart::Orphans)), (Some(2), Some(2), Some(2)), "two documents, however many parts");
    }

}
