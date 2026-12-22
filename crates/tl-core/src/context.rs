//! One compact briefing about a part of a repository, for an agent about to work there.

use crate::doc_index::{Commit, DocKind};
use crate::docs::DocEntry;
use crate::map::FeatureMap;
use crate::rules::{covers, rules_for, Area, Fit, RuleFile, RuleKind, RuleLayer};
use serde::{Deserialize, Serialize};

pub const DEFAULT_BUDGET: u32 = 1200;
pub const MIN_BUDGET: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Repo,
    Area,
    Path,
    Issue,
    Text,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Target {
    pub kind: TargetKind,
    pub label: String,
    pub paths: Vec<String>,
    pub area: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BriefRule {
    pub path: String,
    pub title: String,
    pub layer: RuleLayer,
    pub kind: RuleKind,
    pub fit: Fit,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BriefDoc {
    pub path: String,
    pub title: String,
    pub summary: String,
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BriefChange {
    pub sha: String,
    pub subject: String,
    pub files: u32,
}

/// A feature not shipped yet, or a check known to fail, with the files it is about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BriefItem {
    pub what: String,
    pub detail: String,
    #[serde(default, skip_serializing)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Briefing {
    pub query: String,
    pub target: Target,
    pub rules: Vec<BriefRule>,
    pub docs: Vec<BriefDoc>,
    pub changes: Vec<BriefChange>,
    /// Work collected from sessions, commits and pull requests outside Threadline, when the repository collects it.
    #[serde(default)]
    pub threads: Vec<BriefItem>,
    /// Decision records about the place asked about, accepted ones first.
    #[serde(default)]
    pub decisions: Vec<BriefItem>,
    pub open: Vec<BriefItem>,
    pub failing: Vec<BriefItem>,
    pub budget: u32,
    /// Roughly how many tokens the Markdown form takes.
    pub tokens: u32,
    /// Something was left out to fit the budget.
    pub trimmed: bool,
}

pub struct Sources<'a> {
    pub rules: &'a [RuleFile],
    pub areas: &'a [Area],
    pub map: &'a FeatureMap,
    pub files: &'a [String],
    pub docs: &'a [DocEntry],
    /// Newest first.
    pub history: &'a [Commit],
    /// Collected work threads, newest first.
    pub threads: &'a [BriefItem],
    /// Decision records, accepted ones first; `paths` holds the code of their areas.
    pub decisions: &'a [BriefItem],
    pub open: &'a [BriefItem],
    pub failing: &'a [BriefItem],
}

fn key(s: &str) -> String {
    crate::doc_index::name_key(s)
}

fn issue_key(q: &str) -> Option<String> {
    let q = q.trim();
    if let Some(n) = q.strip_prefix('#')
        && !n.is_empty()
        && n.chars().all(|c| c.is_ascii_digit())
    {
        return Some(q.to_string());
    }
    let (head, tail) = q.split_once('-')?;
    let ok = !head.is_empty() && head.len() <= 10 && head.chars().all(|c| c.is_ascii_alphanumeric()) && head.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit());
    ok.then(|| q.to_ascii_uppercase())
}

fn names_issue(subject: &str, issue: &str) -> bool {
    let upper = subject.to_ascii_uppercase();
    upper.match_indices(issue).any(|(at, _)| !upper[at + issue.len()..].starts_with(|c: char| c.is_ascii_digit()))
}

/// The folders most of `files` sit in, two levels deep, busiest first.
fn top_dirs(files: &[&String], max: usize) -> Vec<String> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for f in files {
        let parts: Vec<&str> = f.split('/').collect();
        let dir = match parts.len() {
            0 | 1 => continue,
            2 => parts[0].to_string(),
            _ => format!("{}/{}", parts[0], parts[1]),
        };
        match counts.iter_mut().find(|(d, _)| *d == dir) {
            Some((_, n)) => *n += 1,
            None => counts.push((dir, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts.into_iter().take(max).map(|(d, _)| d).collect()
}

/// What a query means: an issue key, an area or screen, a path, or words to look for.
pub fn resolve(query: &str, s: &Sources) -> Target {
    let q = query.trim().trim_start_matches("./");
    if q.is_empty() || q == "." {
        return Target { kind: TargetKind::Repo, label: String::new(), paths: Vec::new(), area: None };
    }
    if let Some(issue) = issue_key(q) {
        let touched: Vec<&String> = s.history.iter().filter(|c| names_issue(&c.subject, &issue)).flat_map(|c| c.files.iter()).collect();
        let mut paths = top_dirs(&touched, 4);
        let named = |w: &&BriefItem| w.what.to_ascii_uppercase().starts_with(&issue);
        let files: Vec<&String> = s.open.iter().filter(named).flat_map(|w| w.paths.iter()).collect();
        for d in top_dirs(&files, 4).into_iter().chain(s.threads.iter().filter(named).flat_map(|t| t.paths.iter().cloned())) {
            if !paths.contains(&d) {
                paths.push(d);
            }
        }
        return Target { kind: TargetKind::Issue, label: issue, paths, area: None };
    }
    let k = key(q);
    if let Some(a) = s.areas.iter().find(|a| key(&a.name) == k) {
        return Target { kind: TargetKind::Area, label: a.name.clone(), paths: a.paths.clone(), area: Some(a.name.clone()) };
    }
    for a in &s.map.areas {
        if let Some(screen) = a.screens.iter().find(|x| x.id == q || key(&x.name) == k) {
            return Target { kind: TargetKind::Area, label: screen.name.clone(), paths: screen.files.clone(), area: Some(a.name.clone()) };
        }
    }
    let path = q.trim_end_matches('/');
    if !path.contains(char::is_whitespace) && s.files.iter().any(|f| f == path || f.starts_with(&format!("{path}/"))) {
        let area = s.areas.iter().find(|a| a.paths.iter().any(|p| covers(p, path))).map(|a| a.name.clone());
        return Target { kind: TargetKind::Path, label: path.to_string(), paths: vec![path.to_string()], area };
    }
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
    let hits: Vec<&String> = s.files.iter().filter(|f| words.iter().all(|w| f.to_lowercase().contains(w))).take(400).collect();
    Target { kind: TargetKind::Text, label: q.to_string(), paths: top_dirs(&hits, 3), area: None }
}

fn has_words(text: &str, words: &[String]) -> bool {
    let lower = text.to_lowercase();
    !words.is_empty() && words.iter().all(|w| lower.contains(w))
}

fn one_line(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    format!("{}…", flat.chars().take(max).collect::<String>().trim_end())
}

const RULE_LINES: usize = 6;
const MAX_RULES: usize = 14;
const MAX_DOCS: usize = 10;
const MAX_CHANGES: usize = 10;
const MAX_ITEMS: usize = 8;

fn gather(query: &str, s: &Sources) -> Briefing {
    let target = resolve(query, s);
    let words: Vec<String> = if target.kind == TargetKind::Text { target.label.to_lowercase().split_whitespace().map(String::from).collect() } else { Vec::new() };
    let whole = target.kind == TargetKind::Repo;
    let near = |paths: &[String]| paths.iter().any(|p| target.paths.iter().any(|t| covers(t, p)));

    let mut rules: Vec<BriefRule> = rules_for(s.rules, &target.paths, target.area.as_deref())
        .into_iter()
        .map(|r| BriefRule { path: r.path, title: r.title, layer: r.layer, kind: r.kind, fit: r.fit, lines: r.rules.into_iter().take(RULE_LINES).collect() })
        .collect();
    if !words.is_empty() {
        for f in s.rules.iter().filter(|f| has_words(&format!("{} {} {}", f.path, f.title, f.rules.join(" ")), &words)) {
            match rules.iter_mut().find(|r| r.path == f.path) {
                Some(r) => r.fit = r.fit.min(Fit::Area),
                None => rules.push(BriefRule { path: f.path.clone(), title: f.title.clone(), layer: f.layer, kind: f.kind, fit: Fit::Area, lines: f.rules.iter().take(RULE_LINES).cloned().collect() }),
            }
        }
        rules.sort_by_key(|r| r.fit);
    }
    rules.truncate(MAX_RULES);

    let area_key = target.area.as_deref().map(key);
    let mut docs: Vec<(u8, BriefDoc)> = Vec::new();
    for d in s.docs.iter().filter(|d| !matches!(d.kind, DocKind::Agent | DocKind::Meta | DocKind::Changelog) && !d.obsolete) {
        let in_area = area_key.as_ref().is_some_and(|k| d.areas.iter().any(|a| key(a) == *k) || d.path.split('/').rev().skip(1).any(|seg| key(seg) == *k));
        let rank = if in_area || near(std::slice::from_ref(&d.path)) {
            0
        } else if near(&d.refs) {
            1
        } else if has_words(&format!("{} {} {}", d.path, d.title, d.summary), &words) {
            2
        } else if whole && !d.path.contains('/') {
            3
        } else {
            continue;
        };
        docs.push((rank, BriefDoc { path: d.path.clone(), title: d.title.clone(), summary: one_line(&d.summary, 140), stale: d.stale.is_some() }));
    }
    docs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.path.cmp(&b.1.path)));
    let docs: Vec<BriefDoc> = docs.into_iter().map(|(_, d)| d).take(MAX_DOCS).collect();

    let changes: Vec<BriefChange> = s
        .history
        .iter()
        .filter(|c| match target.kind {
            TargetKind::Repo => true,
            TargetKind::Issue => names_issue(&c.subject, &target.label),
            _ => near(&c.files) || has_words(&c.subject, &words),
        })
        .take(MAX_CHANGES)
        .map(|c| BriefChange { sha: c.sha.chars().take(8).collect(), subject: one_line(&c.subject, 100), files: c.files.len() as u32 })
        .collect();

    let pick = |items: &[BriefItem]| -> Vec<BriefItem> {
        items.iter().filter(|i| whole || near(&i.paths) || has_words(&format!("{} {}", i.what, i.detail), &words) || (target.kind == TargetKind::Issue && i.what.to_ascii_uppercase().starts_with(&target.label))).take(MAX_ITEMS).cloned().collect()
    };
    let (threads, open, failing) = (pick(s.threads), pick(s.open), pick(s.failing));
    let decisions: Vec<BriefItem> = s.decisions.iter().filter(|d| (!whole && near(&d.paths)) || has_words(&format!("{} {}", d.what, d.detail), &words) || (whole && !d.paths.is_empty())).take(MAX_ITEMS).cloned().collect();
    Briefing { query: query.trim().to_string(), target, rules, docs, changes, threads, decisions, open, failing, budget: 0, tokens: 0, trimmed: false }
}

/// A rough token count: four bytes a token, which also holds for Korean text.
pub fn tokens(text: &str) -> u32 {
    text.len().div_ceil(4) as u32
}

fn layer_word(layer: RuleLayer) -> &'static str {
    match layer {
        RuleLayer::Global => "global",
        RuleLayer::Team => "team",
        RuleLayer::Personal => "personal",
    }
}

fn kind_word(kind: RuleKind) -> &'static str {
    match kind {
        RuleKind::Instructions => "instructions",
        RuleKind::Skill => "skill",
        RuleKind::Agent => "subagent",
        RuleKind::Command => "command",
        RuleKind::Linked => "linked doc",
    }
}

fn fit_word(fit: Fit) -> &'static str {
    match fit {
        Fit::Scope => "scoped to this",
        Fit::Path => "names files here",
        Fit::Area => "names this area",
        Fit::Everywhere => "applies everywhere",
    }
}

fn rule_head(r: &BriefRule) -> String {
    format!("- `{}` — {} ({} {}, {})", r.path, r.title, layer_word(r.layer), kind_word(r.kind), fit_word(r.fit))
}

fn doc_line(d: &BriefDoc) -> String {
    let stale = if d.stale { " (may be out of date)" } else { "" };
    if d.summary.is_empty() { format!("- `{}` — {}{stale}", d.path, d.title) } else { format!("- `{}` — {}: {}{stale}", d.path, d.title, d.summary) }
}

fn change_line(c: &BriefChange) -> String {
    format!("- {} {} ({} {})", c.sha, c.subject, c.files, if c.files == 1 { "file" } else { "files" })
}

fn item_line(i: &BriefItem) -> String {
    if i.detail.is_empty() { format!("- {}", i.what) } else { format!("- {} — {}", i.what, i.detail) }
}

fn head(b: &Briefing) -> String {
    let what = match b.target.kind {
        TargetKind::Repo => "this repository".to_string(),
        TargetKind::Area => format!("{} (area)", b.target.label),
        TargetKind::Path => format!("`{}`", b.target.label),
        TargetKind::Issue => format!("{} (issue)", b.target.label),
        TargetKind::Text => format!("\"{}\"", b.target.label),
    };
    let mut out = format!("# Context: {what}\n");
    if !b.target.paths.is_empty() && b.target.kind != TargetKind::Path {
        out.push_str(&format!("Code: {}\n", b.target.paths.iter().take(6).map(|p| format!("`{p}`")).collect::<Vec<_>>().join(", ")));
    }
    out
}

/// The briefing as Markdown, sections in a fixed order.
pub fn markdown(b: &Briefing) -> String {
    let mut out = head(b);
    let mut section = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            out.push_str(&format!("\n## {title}\n{}\n", lines.join("\n")));
        }
    };
    section("Rules (most specific first)", b.rules.iter().flat_map(|r| std::iter::once(rule_head(r)).chain(r.lines.iter().map(|l| format!("  - {l}")))).collect());
    section("Docs", b.docs.iter().map(doc_line).collect());
    section("Recent changes", b.changes.iter().map(change_line).collect());
    section("Decisions", b.decisions.iter().map(item_line).collect());
    section("Work threads", b.threads.iter().map(item_line).collect());
    section("Open work", b.open.iter().map(item_line).collect());
    section("Failing checks", b.failing.iter().map(item_line).collect());
    if b.rules.is_empty() && b.docs.is_empty() && b.changes.is_empty() && b.threads.is_empty() && b.decisions.is_empty() && b.open.is_empty() && b.failing.is_empty() {
        out.push_str("\nThreadline has nothing on this yet: no rule, doc, commit or open work matches.\n");
    }
    out.push_str(&footer(b));
    out
}

fn footer(b: &Briefing) -> String {
    let q = if b.query.is_empty() { String::new() } else { format!(" \"{}\"", b.query) };
    if b.trimmed {
        format!("\n---\nTrimmed to about {} tokens. More: `threadline context{q} --budget {}`; any path above can be read as a file.\n", b.budget, b.budget.saturating_mul(3))
    } else {
        "\n---\nAny path above can be read as a file. Another area, path or issue: `threadline context <query>`.\n".to_string()
    }
}

/// Everything Threadline knows that bears on `query`, cut to about `budget` tokens. The same inputs always give the same text.
pub fn brief(query: &str, budget: u32, s: &Sources) -> Briefing {
    let budget = budget.max(MIN_BUDGET);
    let full = gather(query, s);
    let mut whole = Briefing { budget, ..full.clone() };
    whole.tokens = tokens(&markdown(&whole));
    if whole.tokens <= budget {
        return whole;
    }

    // (priority, section, item, sub-item, cost). A rule's lines come with sub-item 1..; its heading is sub-item 0.
    let mut parts: Vec<(u8, u8, usize, usize, u32)> = Vec::new();
    for (i, r) in full.rules.iter().enumerate() {
        let specific = r.fit != Fit::Everywhere;
        parts.push((if specific { 1 } else { 3 }, 0, i, 0, tokens(&rule_head(r)) + 1));
        for (j, l) in r.lines.iter().enumerate() {
            let prio = match (specific, j < 3) {
                (true, true) => 1,
                (true, false) => 2,
                (false, true) => 3,
                (false, false) => 6,
            };
            parts.push((prio, 0, i, j + 1, tokens(l) + 2));
        }
    }
    for (i, d) in full.docs.iter().enumerate() {
        parts.push((if i < 3 { 2 } else { 4 }, 1, i, 0, tokens(&doc_line(d)) + 1));
    }
    for (i, c) in full.changes.iter().enumerate() {
        parts.push((if i < 5 { 3 } else { 5 }, 2, i, 0, tokens(&change_line(c)) + 1));
    }
    for (i, w) in full.open.iter().enumerate() {
        parts.push((2, 3, i, 0, tokens(&item_line(w)) + 1));
    }
    for (i, f) in full.failing.iter().enumerate() {
        parts.push((1, 4, i, 0, tokens(&item_line(f)) + 1));
    }
    for (i, t) in full.threads.iter().enumerate() {
        parts.push((if i < 3 { 3 } else { 5 }, 5, i, 0, tokens(&item_line(t)) + 1));
    }
    for (i, d) in full.decisions.iter().enumerate() {
        parts.push((if i < 3 { 2 } else { 4 }, 6, i, 0, tokens(&item_line(d)) + 1));
    }
    parts.sort();

    let trimmed_shell = Briefing { budget, trimmed: true, rules: Vec::new(), docs: Vec::new(), changes: Vec::new(), threads: Vec::new(), decisions: Vec::new(), open: Vec::new(), failing: Vec::new(), ..full.clone() };
    let fixed = tokens(&head(&trimmed_shell)) + tokens(&footer(&trimmed_shell)) + 8;
    let mut left = budget.saturating_sub(fixed);
    let mut kept: Vec<(u8, usize, usize)> = Vec::new();
    let mut heads: Vec<u8> = Vec::new();
    for (_, section, item, sub, cost) in parts {
        if section == 0 && sub > 0 && !kept.contains(&(0, item, 0)) {
            continue;
        }
        let heading = if heads.contains(&section) { 0 } else { 8 };
        if cost + heading > left {
            continue;
        }
        left -= cost + heading;
        if heading > 0 {
            heads.push(section);
        }
        kept.push((section, item, sub));
    }
    let has = |section: u8, item: usize, sub: usize| kept.contains(&(section, item, sub));
    let mut out = trimmed_shell;
    out.rules = full.rules.iter().enumerate().filter(|(i, _)| has(0, *i, 0)).map(|(i, r)| BriefRule { lines: r.lines.iter().enumerate().filter(|(j, _)| has(0, i, j + 1)).map(|(_, l)| l.clone()).collect(), ..r.clone() }).collect();
    out.docs = full.docs.iter().enumerate().filter(|(i, _)| has(1, *i, 0)).map(|(_, d)| d.clone()).collect();
    out.changes = full.changes.iter().enumerate().filter(|(i, _)| has(2, *i, 0)).map(|(_, c)| c.clone()).collect();
    out.open = full.open.iter().enumerate().filter(|(i, _)| has(3, *i, 0)).map(|(_, w)| w.clone()).collect();
    out.failing = full.failing.iter().enumerate().filter(|(i, _)| has(4, *i, 0)).map(|(_, f)| f.clone()).collect();
    out.threads = full.threads.iter().enumerate().filter(|(i, _)| has(5, *i, 0)).map(|(_, t)| t.clone()).collect();
    out.decisions = full.decisions.iter().enumerate().filter(|(i, _)| has(6, *i, 0)).map(|(_, d)| d.clone()).collect();
    out.tokens = tokens(&markdown(&out));
    out
}

/// What a session-start hook hands an agent: what Threadline holds for the repository and how to ask for it. A few lines, never the briefing itself.
pub fn pointer(repo_name: &str, rules: usize, docs: usize, areas: &[String]) -> String {
    let mut known = vec![format!("{rules} rule {}", if rules == 1 { "file" } else { "files" }), format!("{docs} {}", if docs == 1 { "doc" } else { "docs" })];
    if !areas.is_empty() {
        known.push(format!("{} {}", areas.len(), if areas.len() == 1 { "area" } else { "areas" }));
    }
    let sample = if areas.is_empty() { String::new() } else { format!(" Areas: {}{}.", areas.iter().take(8).cloned().collect::<Vec<_>>().join(", "), if areas.len() > 8 { ", …" } else { "" }) };
    format!(
        "Threadline keeps this repository's context ({repo_name}): {}.{sample}\nBefore changing an area, get its rules, linked docs, recent changes and open work in one briefing: run `threadline context <area | path | issue key | words>` (add `--budget <tokens>` or `--json`), or call the MCP tool `get_context`. `threadline context` alone covers the whole repository.",
        known.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc_index::Stale;
    use crate::rules::RulePlace;

    fn rule(path: &str, kind: RuleKind, layer: RuleLayer, applies: &[&str], scoped: bool, areas: &[&str], lines: &[&str]) -> RuleFile {
        RuleFile {
            path: path.into(),
            place: RulePlace::Repo,
            layer,
            kind,
            title: path.rsplit('/').next().unwrap_or(path).into(),
            summary: String::new(),
            rules: lines.iter().map(|s| s.to_string()).collect(),
            links: Vec::new(),
            linked_from: Vec::new(),
            hops: 0,
            changed_ms: None,
            applies: applies.iter().map(|s| s.to_string()).collect(),
            scoped,
            areas: areas.iter().map(|s| s.to_string()).collect(),
            agent: String::new(),
            in_docs: true,
        }
    }

    struct Fixture {
        rules: Vec<RuleFile>,
        areas: Vec<Area>,
        files: Vec<String>,
        docs: Vec<DocEntry>,
        history: Vec<Commit>,
        threads: Vec<BriefItem>,
        decisions: Vec<BriefItem>,
        open: Vec<BriefItem>,
        failing: Vec<BriefItem>,
        map: FeatureMap,
    }

    impl Fixture {
        fn sources(&self) -> Sources<'_> {
            Sources { rules: &self.rules, areas: &self.areas, map: &self.map, files: &self.files, docs: &self.docs, history: &self.history, threads: &self.threads, decisions: &self.decisions, open: &self.open, failing: &self.failing }
        }
    }

    fn fixture() -> Fixture {
        let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let commit = |sha: &str, subject: &str, files: &[&str]| Commit { sha: sha.into(), subject: subject.into(), files: strs(files), lines: Vec::new() };
        Fixture {
            rules: vec![
                rule("~/.claude/CLAUDE.md", RuleKind::Instructions, RuleLayer::Global, &[], false, &[], &["No AI signature in commits", "Never commit to main", "Keep comments minimal", "Verify by running it"]),
                rule("AGENTS.md", RuleKind::Instructions, RuleLayer::Team, &["docs/"], false, &[], &["New docs go on the allow list"]),
                rule(".claude/CLAUDE.md", RuleKind::Instructions, RuleLayer::Team, &[], false, &[], &["router → service → repository", "Lookups that may miss return None", "Keep handlers thin", "Docs live in docs/", "One more rule"]),
                rule(".cursor/rules/notify.mdc", RuleKind::Instructions, RuleLayer::Team, &["app/notification/**"], true, &["notification"], &["Send through the outbox", "Never call the provider directly"]),
                rule(".claude/skills/refactor/SKILL.md", RuleKind::Skill, RuleLayer::Team, &[], false, &[], &["Refactor in small steps"]),
            ],
            areas: vec![Area { name: "notification".into(), paths: strs(&["app/notification", "api/notification"]), from_map: false }, Area { name: "chat".into(), paths: strs(&["app/chat"]), from_map: false }],
            files: strs(&["app/notification/service.py", "app/notification/outbox.py", "api/notification/routes.py", "app/chat/service.py", "docs/notification/usage.md", "README.md"]),
            docs: vec![
                DocEntry { path: "docs/notification/usage.md".into(), title: "Sending".into(), summary: "How to send a message and what happens when it fails.".into(), stale: Some(Stale::default()), ..DocEntry::default() },
                DocEntry { path: "docs/chat.md".into(), title: "Chat".into(), summary: "Rooms and messages.".into(), refs: strs(&["app/chat/service.py"]), ..DocEntry::default() },
                DocEntry { path: "README.md".into(), title: "Backend".into(), summary: "The API server.".into(), ..DocEntry::default() },
                DocEntry { path: "AGENTS.md".into(), title: "Agents".into(), kind: DocKind::Agent, ..DocEntry::default() },
            ],
            history: vec![
                commit("aaaaaaaa11", "ABC-123 retry waiting messages", &["app/notification/service.py", "app/notification/outbox.py"]),
                commit("bbbbbbbb22", "Fix chat pagination", &["app/chat/service.py"]),
                commit("cccccccc33", "ABC-123 results endpoint", &["api/notification/routes.py"]),
                commit("dddddddd44", "ABC-1230 unrelated", &["README.md"]),
            ],
            threads: vec![
                BriefItem { what: "ABC-123 Retry waiting messages".into(), detail: "in review, 2 sessions, 3 commits, PR #41".into(), paths: strs(&["app/notification"]) },
                BriefItem { what: "ABC-200 Chat search".into(), detail: "local, 1 session, 1 commit".into(), paths: strs(&["app/chat"]) },
            ],
            decisions: vec![BriefItem { what: "0002 Use the outbox table for retries (accepted)".into(), detail: "docs/decisions/0002-use-the-outbox-table-for-retries.md".into(), paths: strs(&["app/notification", "api/notification"]) }],
            open: vec![BriefItem { what: "FEAT-3 Retry failed sends".into(), detail: "building".into(), paths: strs(&["app/notification/outbox.py"]) }, BriefItem { what: "FEAT-4 Chat search".into(), detail: "spec".into(), paths: strs(&["app/chat/service.py"]) }],
            failing: vec![BriefItem { what: "FEAT-3 checks".into(), detail: "pytest tests/notification failed".into(), paths: strs(&["app/notification/outbox.py"]) }],
            map: FeatureMap::default(),
        }
    }

    #[test]
    fn decisions_come_with_their_area() {
        let f = fixture();
        let here = brief("notification", 4000, &f.sources());
        assert_eq!(here.decisions.len(), 1);
        assert!(markdown(&here).contains("## Decisions\n- 0002 Use the outbox table for retries (accepted)"));
        assert!(brief("app/chat", 4000, &f.sources()).decisions.is_empty());
        assert_eq!(brief("outbox retries", 4000, &f.sources()).decisions.len(), 1);
    }

    #[test]
    fn resolves_areas_paths_issues_and_words() {
        let f = fixture();
        let s = f.sources();
        assert_eq!(resolve("Notification", &s).kind, TargetKind::Area);
        let path = resolve("./app/chat/", &s);
        assert_eq!((path.kind, path.area.as_deref()), (TargetKind::Path, Some("chat")));
        let issue = resolve("abc-123", &s);
        assert_eq!((issue.kind, issue.label.as_str(), issue.paths.clone()), (TargetKind::Issue, "ABC-123", vec!["app/notification".to_string(), "api/notification".to_string()]));
        assert_eq!(resolve("outbox", &s).paths, vec!["app/notification"]);
        assert_eq!(resolve("", &s).kind, TargetKind::Repo);
    }

    #[test]
    fn an_area_briefing_puts_specific_rules_first_and_keeps_to_the_area() {
        let f = fixture();
        let b = brief("notification", 4000, &f.sources());
        assert_eq!(b.rules.iter().map(|r| (r.path.as_str(), r.fit)).collect::<Vec<_>>(), vec![(".cursor/rules/notify.mdc", Fit::Scope), (".claude/CLAUDE.md", Fit::Everywhere), ("AGENTS.md", Fit::Everywhere), ("~/.claude/CLAUDE.md", Fit::Everywhere)]);
        assert_eq!(b.docs.iter().map(|d| d.path.as_str()).collect::<Vec<_>>(), vec!["docs/notification/usage.md"]);
        assert_eq!(b.changes.iter().map(|c| c.sha.as_str()).collect::<Vec<_>>(), vec!["aaaaaaaa", "cccccccc"]);
        assert_eq!(b.open.len(), 1);
        assert_eq!(b.failing.len(), 1);
        assert_eq!(b.threads.iter().map(|t| t.what.as_str()).collect::<Vec<_>>(), vec!["ABC-123 Retry waiting messages"], "the thread that touched the area");
        assert!(!b.trimmed);
        let text = markdown(&b);
        assert!(text.starts_with("# Context: notification (area)\nCode: `app/notification`, `api/notification`\n"), "{text}");
        assert!(text.contains("`docs/notification/usage.md` — Sending: How to send a message and what happens when it fails. (may be out of date)"));
        assert!(text.find("## Rules").expect("rules") < text.find("## Docs").expect("docs") && text.find("## Docs").expect("docs") < text.find("## Recent changes").expect("changes"));
        assert_eq!(brief("ABC-123", 4000, &f.sources()).changes.len(), 2, "the issue's commits, not ABC-1230's");
        assert!(text.contains("## Work threads\n- ABC-123 Retry waiting messages — in review, 2 sessions, 3 commits, PR #41\n"), "{text}");
        assert_eq!(brief("abc-200", 4000, &f.sources()).threads.len(), 1, "a thread found by its issue key");
        assert_eq!(brief("ABC-200", 4000, &f.sources()).target.paths, vec!["app/chat"], "an issue with no commits yet is placed by its thread");
        assert_eq!(brief("docs/notification", 4000, &f.sources()).rules[0].path, "AGENTS.md");
    }

    #[test]
    fn the_budget_trims_the_least_specific_parts_first_and_is_stable() {
        let f = fixture();
        let full = brief("notification", 4000, &f.sources());
        let small = brief("notification", 220, &f.sources());
        assert!(small.trimmed && small.tokens <= 220, "{} tokens\n{}", small.tokens, markdown(&small));
        assert_eq!(small.rules[0].path, ".cursor/rules/notify.mdc");
        assert_eq!(small.rules[0].lines.len(), 2, "the scoped rule keeps its lines");
        assert_eq!(small.failing.len(), 1);
        assert!(small.rules.iter().filter(|r| r.fit == Fit::Everywhere).all(|r| r.lines.len() <= 3));
        assert!(small.rules.len() + small.docs.len() + small.changes.len() < full.rules.len() + full.docs.len() + full.changes.len());
        assert!(markdown(&small).contains("Trimmed to about 220 tokens"));
        assert_eq!(markdown(&small), markdown(&brief("notification", 220, &f.sources())), "the same inputs give the same text");
        for budget in [200, 300, 500, 800, 1200] {
            let b = brief("", budget, &f.sources());
            assert!(b.tokens <= budget, "{budget}: {}", b.tokens);
        }
        let mid = brief("notification", 320, &f.sources());
        assert!(mid.rules.len() >= small.rules.len() && mid.tokens <= 320);
        assert_eq!(brief("x", 1, &f.sources()).budget, MIN_BUDGET);
    }

    #[test]
    fn the_session_pointer_is_short() {
        let p = pointer("shop", 9, 54, &["notification".into(), "chat".into()]);
        assert!(p.contains("9 rule files, 54 docs, 2 areas") && p.contains("threadline context") && p.contains("get_context"));
        assert!(tokens(&p) < 150, "{}", tokens(&p));
    }
}
