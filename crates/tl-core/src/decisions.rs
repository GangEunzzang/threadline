//! Decisions people make while they work, caught in sessions, spec answers and pull requests, and kept as decision records.

use serde::{Deserialize, Serialize};

/// Where a repository's decision records go when it has no convention of its own.
pub const DEFAULT_DIR: &str = "docs/decisions";
/// Where they go while the record is kept on this Mac.
pub const PRIVATE_DIR: &str = "threadline/decisions";
const DIRS: &[&str] = &["docs/adr", "doc/adr", "docs/adrs", "docs/architecture/decisions", "docs/decisions", "docs/architecture/adr", "architecture/decisions", "adr", "decisions"];
const MAX_CHARS: usize = 1200;
const SECTION: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DecisionStatus {
    Proposed,
    Accepted,
    Rejected,
    Superseded,
    Deprecated,
}

impl DecisionStatus {
    pub fn word(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Superseded => "superseded",
            Self::Deprecated => "deprecated",
        }
    }

    fn read(text: &str) -> Option<Self> {
        let l = text.trim().trim_start_matches(['[', '*', '_']).to_lowercase();
        let pick = [("superseded", Self::Superseded), ("deprecated", Self::Deprecated), ("rejected", Self::Rejected), ("proposed", Self::Proposed), ("draft", Self::Proposed), ("accepted", Self::Accepted), ("approved", Self::Accepted), ("done", Self::Accepted)];
        pick.iter().find(|(w, _)| l.starts_with(w)).map(|(_, s)| *s)
    }
}

/// How the repository writes decision records.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AdrStyle {
    /// Front matter with status, date and area, then Context, Decision and Consequences.
    #[default]
    Threadline,
    /// adr-tools: `# N. Title`, `Date:`, then Status, Context, Decision and Consequences sections.
    AdrTools,
    /// MADR as log4brains writes it: `- Status:` and `- Date:` lines, then Context and Problem Statement and Decision Outcome.
    Madr,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Convention {
    pub dir: String,
    pub style: AdrStyle,
    /// File names start with the date (`20240131-…`) instead of a number.
    pub dated: bool,
    pub digits: u32,
    /// The folder is already there.
    pub found: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Decision {
    pub path: String,
    pub number: Option<u32>,
    pub title: String,
    pub status: DecisionStatus,
    pub date: Option<String>,
    pub areas: Vec<String>,
    /// Paths of the records this one replaces, and of those that replace it.
    pub supersedes: Vec<String>,
    pub superseded_by: Vec<String>,
    pub context: String,
    pub decision: String,
    pub consequences: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Session,
    Feature,
    /// An answer to one of the spec's questions.
    Spec,
    PullRequest,
}

/// Something said that may hold a decision.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub at_ms: i64,
    pub text: String,
    /// What it answers: the spec question, or the message before it.
    pub before: Option<String>,
    pub from: String,
    /// `feature:FEAT-3`, `thread:<id>` or a pull request's address.
    pub link: Option<String>,
    pub area: Option<String>,
    pub kind: Option<SourceKind>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DecisionDraft {
    pub id: String,
    pub title: String,
    pub context: String,
    pub decision: String,
    pub consequences: String,
    pub date: String,
    pub area: Option<String>,
    /// The record it replaces.
    pub supersedes: Option<String>,
    pub kind: SourceKind,
    pub from: String,
    pub link: Option<String>,
    /// The words it was caught in.
    pub quote: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DecisionsView {
    /// Newest first.
    pub decisions: Vec<Decision>,
    pub proposals: Vec<DecisionDraft>,
    pub convention: Convention,
    pub private: bool,
    pub areas: Vec<String>,
}

const PHRASES: &[&str] = &[
    "let's go with", "lets go with", "let us go with", "we'll go with", "we will go with", "going with", "we decided", "we've decided", "we have decided", "i decided", "decided to", "decision:", "let's use", "lets use", "we'll use", "we will use", "settled on", "agreed to", "agreed on", "let's stick with", "we'll stick with",
    "결정", "로 가자", "으로 가자", "로 하자", "으로 하자", "쓰기로", "하기로", "로 가죠", "으로 가죠", "로 갑시다", "으로 갑시다",
];

fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let b = text.as_bytes();
    for (i, c) in text.char_indices() {
        let end = matches!(c, '\n' | '!' | '?' | '。') || (c == '.' && b.get(i + 1).is_none_or(|n| n.is_ascii_whitespace()));
        if end {
            let s = text[start..i + c.len_utf8()].trim();
            if !s.is_empty() {
                out.push(s);
            }
            start = i + c.len_utf8();
        }
    }
    let s = text[start..].trim();
    if !s.is_empty() {
        out.push(s);
    }
    out
}

/// The sentence that makes a decision, when the text makes one.
pub fn detect(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_CHARS || text.starts_with('/') {
        return None;
    }
    sentences(text)
        .into_iter()
        .find(|s| {
            let l = s.to_lowercase();
            !s.ends_with('?') && !l.starts_with("should we") && !l.contains("결정할까") && !l.contains("할까") && PHRASES.iter().any(|p| l.contains(p))
        })
        .map(|s| s.trim_end_matches(['.', '!', '。']).trim().to_string())
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A title for the record from the sentence that decided.
pub fn title_of(sentence: &str) -> String {
    let s = sentence.trim().trim_start_matches(|c: char| c == '-' || c == '*' || c.is_whitespace());
    let lower = s.to_lowercase();
    let strip = |s: &str| s.trim().trim_start_matches(['—', '-', ':', ',']).trim().trim_end_matches(['.', '!']).to_string();
    for (lead, prefix) in [
        ("let's go with ", "Use "), ("lets go with ", "Use "), ("let us go with ", "Use "), ("we'll go with ", "Use "), ("we will go with ", "Use "), ("going with ", "Use "), ("let's use ", "Use "), ("lets use ", "Use "), ("we'll use ", "Use "), ("we will use ", "Use "), ("settled on ", "Use "), ("let's stick with ", "Keep "), ("we'll stick with ", "Keep "),
        ("we decided to ", ""), ("we've decided to ", ""), ("we have decided to ", ""), ("i decided to ", ""), ("decided to ", ""), ("we decided on ", "Use "), ("we decided that ", ""), ("decision: ", ""), ("we agreed to ", ""), ("agreed to ", ""), ("agreed on ", "Use "),
    ] {
        if let Some(at) = lower.find(lead) {
            let rest = strip(&s[at + lead.len()..]);
            let rest = rest.split([',', ';']).next().unwrap_or(&rest).trim().to_string();
            let words: Vec<&str> = rest.split_whitespace().take(12).collect();
            return format!("{prefix}{}", if prefix.is_empty() { upper_first(&words.join(" ")) } else { words.join(" ") });
        }
    }
    let whole = strip(s);
    let words: Vec<&str> = whole.split_whitespace().take(12).collect();
    upper_first(&words.join(" "))
}

const WHY: &[&str] = &["because", "so that", "which means", "trade-off", "tradeoff", "downside", "the cost", "instead of", "that way", "때문", "그래서", "대신", "덕분", "단점"];

fn date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", if m <= 2 { y + 1 } else { y })
}

fn short(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max { flat } else { format!("{}…", flat.chars().take(max).collect::<String>().trim_end()) }
}

const TITLE_CHARS: usize = 64;

/// As many whole words as fit in `max` characters: nothing cut mid-word, no ellipsis.
fn whole_words(text: &str, max: usize) -> String {
    let mut out = String::new();
    for w in text.split_whitespace() {
        if !out.is_empty() && out.chars().count() + 1 + w.chars().count() > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    let cut: String = out.chars().take(max).collect();
    cut.trim_end_matches([',', ';', ':', '.', '-', '—', ' ']).to_string()
}

/// A title for an answered spec question: what was chosen, with the question in front only when the answer says too little alone.
fn spec_title(question: &str, answer: &str) -> String {
    let first = sentences(answer).into_iter().next().unwrap_or(answer);
    let mut end = first.len();
    for stop in [", so ", " so that ", ", because ", " because ", ", which ", "; ", " (", " — ", " - "] {
        if let Some(at) = first.find(stop).filter(|at| *at > 0) {
            end = end.min(at);
        }
    }
    let chosen = whole_words(&first[..end], TITLE_CHARS);
    if chosen.split_whitespace().count() >= 3 {
        return upper_first(&chosen);
    }
    let mut asked = whole_words(question.trim().trim_end_matches(['?', '？']), TITLE_CHARS.saturating_sub(chosen.chars().count() + 2).max(24));
    while let Some((rest, _)) = asked.rsplit_once(' ').filter(|(_, last)| ["and", "or", "the", "a", "an", "of", "to", "per", "in", "for", "with"].contains(last)) {
        asked = rest.trim_end_matches([',', ';', ':']).to_string();
    }
    if asked.is_empty() { upper_first(&chosen) } else { format!("{asked}: {chosen}") }
}

/// A draft record from what was said.
pub fn draft(s: &Source) -> Option<DecisionDraft> {
    let kind = s.kind.unwrap_or(SourceKind::Session);
    let (sentence, decision) = match kind {
        SourceKind::Spec => {
            let answer = s.text.trim();
            if answer.is_empty() {
                return None;
            }
            (answer.to_string(), answer.to_string())
        }
        _ => {
            let sentence = detect(&s.text)?;
            let all = sentences(&s.text);
            let at = all.iter().position(|x| x.trim_end_matches(['.', '!', '。']).trim() == sentence).unwrap_or(0);
            let around: Vec<&str> = all.iter().skip(at).take(3).copied().collect();
            (sentence, around.join(" "))
        }
    };
    let consequences: Vec<String> = sentences(&s.text)
        .into_iter()
        .filter_map(|x| {
            let lower = x.to_lowercase();
            let at = WHY.iter().filter_map(|w| lower.find(w)).min()?;
            let part = if x.trim_end_matches(['.', '!', '。']).trim() == sentence && at > 0 && x.is_char_boundary(at) { upper_first(x[at..].trim()) } else { x.to_string() };
            Some(part)
        })
        .collect();
    let title = match (&kind, &s.before) {
        (SourceKind::Spec, Some(q)) => spec_title(q, &sentence),
        _ => title_of(&sentence),
    };
    let context = match (&kind, &s.before) {
        (SourceKind::Spec, Some(q)) => q.trim().to_string(),
        (_, Some(b)) => short(b, SECTION),
        _ => crate::t!("Decided while working on {}.", "{} 작업 중에 정했어요.", s.from),
    };
    let id = format!("d{}", &crate::doc_index::text_hash(&format!("{}\n{}", s.link.as_deref().unwrap_or(&s.from), sentence))[..10]);
    Some(DecisionDraft { id, title, context, decision: short(&decision, SECTION), consequences: short(&consequences.join(" "), SECTION), date: date(s.at_ms), area: s.area.clone(), supersedes: None, kind, from: s.from.clone(), link: s.link.clone(), quote: short(&sentence, 200), at_ms: s.at_ms })
}

/// Drafts from everything said, newest first, one per decision.
pub fn proposals(sources: &[Source], skip: &[String], known: &[Decision]) -> Vec<DecisionDraft> {
    let titles: Vec<String> = known.iter().map(|d| crate::doc_index::name_key(&d.title)).collect();
    let mut out: Vec<DecisionDraft> = Vec::new();
    for s in sources {
        let Some(d) = draft(s) else { continue };
        if skip.contains(&d.id) || out.iter().any(|o| o.id == d.id) || titles.contains(&crate::doc_index::name_key(&d.title)) {
            continue;
        }
        out.push(d);
    }
    out.sort_by_key(|d| std::cmp::Reverse(d.at_ms));
    out
}

fn leading_number(name: &str) -> Option<(u32, usize)> {
    let digits: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !name[digits.len()..].starts_with(['-', '_', '.']) {
        return None;
    }
    Some((digits.parse().ok()?, digits.len()))
}

fn front(text: &str) -> (Vec<(String, String)>, &str) {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = body.strip_prefix("---\n") else { return (Vec::new(), body) };
    let Some(end) = rest.find("\n---") else { return (Vec::new(), body) };
    let fields = rest[..end].lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().trim_matches(['"', '\'']).to_string())).collect();
    let after = &rest[end + 4..];
    (fields, after.strip_prefix('\n').unwrap_or(after))
}

/// How the repository already writes decisions, from its files.
pub fn convention(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Convention {
    let md: Vec<&String> = files.iter().filter(|f| f.ends_with(".md")).collect();
    let configured = read(".log4brains.yml").and_then(|y| y.lines().find_map(|l| l.trim().strip_prefix("adrFolder:").map(|v| v.trim().trim_matches(['"', '\'']).trim_start_matches("./").trim_end_matches('/').to_string())));
    let adr_dir = read(".adr-dir").map(|d| d.trim().trim_start_matches("./").trim_end_matches('/').to_string()).filter(|d| !d.is_empty());
    let dir = configured.clone().or(adr_dir.clone()).or_else(|| DIRS.iter().find(|d| md.iter().any(|f| f.starts_with(&format!("{d}/")))).map(|d| d.to_string()));
    let Some(dir) = dir else { return Convention { dir: DEFAULT_DIR.into(), style: AdrStyle::Threadline, dated: false, digits: 4, found: false } };
    let inside: Vec<&&String> = md.iter().filter(|f| f.strip_prefix(&format!("{dir}/")).is_some_and(|n| !n.contains('/'))).collect();
    let names: Vec<&str> = inside.iter().filter_map(|f| f.rsplit('/').next()).collect();
    let dated = configured.is_some() || names.iter().any(|n| leading_number(n).is_some_and(|(_, w)| w == 8));
    let digits = names.iter().filter_map(|n| leading_number(n)).map(|(_, w)| w as u32).filter(|w| *w < 8).max().unwrap_or(4);
    let sample = inside.iter().filter(|f| !f.ends_with("README.md") && !f.ends_with("index.md") && !f.contains("template")).find_map(|f| read(f));
    let style = match sample.as_deref() {
        _ if configured.is_some() => AdrStyle::Madr,
        Some(t) if front(t).0.iter().any(|(k, _)| k == "status") => AdrStyle::Threadline,
        Some(t) if t.lines().any(|l| l.trim_start().to_lowercase().starts_with("- status:")) => AdrStyle::Madr,
        Some(t) if t.lines().any(|l| l.trim() == "## Status") => AdrStyle::AdrTools,
        _ if adr_dir.is_some() => AdrStyle::AdrTools,
        _ => AdrStyle::Threadline,
    };
    Convention { dir, style, dated, digits, found: true }
}

fn slug(title: &str) -> String {
    let words: Vec<String> = title.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
    let mut out = String::new();
    for w in words {
        if out.chars().count() + w.chars().count() > 60 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(&w);
    }
    if out.is_empty() { "decision".into() } else { out }
}

/// The next record's path and number.
pub fn next_path(c: &Convention, existing: &[String], title: &str, date: &str) -> (String, Option<u32>) {
    let names: Vec<&str> = existing.iter().filter_map(|p| p.strip_prefix(&format!("{}/", c.dir))).filter(|n| !n.contains('/')).collect();
    if c.dated {
        let base = format!("{}-{}", date.replace('-', ""), slug(title));
        let mut name = format!("{base}.md");
        let mut n = 2;
        while names.contains(&name.as_str()) {
            name = format!("{base}-{n}.md");
            n += 1;
        }
        return (format!("{}/{name}", c.dir), None);
    }
    let next = names.iter().filter_map(|n| leading_number(n)).filter(|(_, w)| *w < 8).map(|(n, _)| n).max().unwrap_or(0) + 1;
    (format!("{}/{:0width$}-{}.md", c.dir, next, slug(title), width = c.digits as usize), Some(next))
}

fn rel(from_dir: &str, to: &str) -> String {
    to.strip_prefix(&format!("{from_dir}/")).map(String::from).unwrap_or_else(|| format!("/{to}"))
}

fn or_todo(s: &str) -> &str {
    if s.trim().is_empty() { "_To be written: what becomes easier or harder because of this._" } else { s.trim() }
}

/// A decision record in the repository's own style.
pub fn render(c: &Convention, d: &DecisionDraft, number: Option<u32>, supersedes: Option<&Decision>) -> String {
    let links: Vec<String> = d.link.iter().map(|l| format!("- {}: {l}", d.from)).collect();
    let mut sup = String::new();
    if let Some(old) = supersedes {
        sup = format!("Supersedes [{}]({})", old.title, rel(&c.dir, &old.path));
    }
    match c.style {
        AdrStyle::AdrTools => {
            let head = match number {
                Some(n) => format!("# {n}. {}", d.title),
                None => format!("# {}", d.title),
            };
            let status = if sup.is_empty() { "Accepted".to_string() } else { format!("Accepted\n\n{sup}") };
            let mut out = format!("{head}\n\nDate: {}\n\n## Status\n\n{status}\n\n## Context\n\n{}\n\n## Decision\n\n{}\n\n## Consequences\n\n{}\n", d.date, d.context.trim(), d.decision.trim(), or_todo(&d.consequences));
            if !links.is_empty() {
                out.push_str(&format!("\n## Links\n\n{}\n", links.join("\n")));
            }
            out
        }
        AdrStyle::Madr => {
            let mut meta = vec!["- Status: accepted".to_string(), format!("- Date: {}", d.date)];
            if let Some(a) = &d.area {
                meta.push(format!("- Tags: {a}"));
            }
            if !sup.is_empty() {
                meta.push(format!("- {sup}"));
            }
            let mut out = format!("# {}\n\n{}\n\n## Context and Problem Statement\n\n{}\n\n## Decision Outcome\n\n{}\n\n### Consequences\n\n{}\n", d.title, meta.join("\n"), d.context.trim(), d.decision.trim(), or_todo(&d.consequences));
            if !links.is_empty() {
                out.push_str(&format!("\n## Links\n\n{}\n", links.join("\n")));
            }
            out
        }
        AdrStyle::Threadline => {
            let mut fm = vec!["status: accepted".to_string(), format!("date: {}", d.date)];
            if let Some(a) = &d.area {
                fm.push(format!("area: {a}"));
            }
            if let Some(old) = supersedes {
                fm.push(format!("supersedes: {}", rel(&c.dir, &old.path)));
            }
            let head = match number {
                Some(n) => format!("# {n}. {}", d.title),
                None => format!("# {}", d.title),
            };
            let mut out = format!("---\n{}\n---\n\n{head}\n\n## Context\n\n{}\n\n## Decision\n\n{}\n\n## Consequences\n\n{}\n", fm.join("\n"), d.context.trim(), d.decision.trim(), or_todo(&d.consequences));
            if !sup.is_empty() || !links.is_empty() {
                let mut l = links;
                if !sup.is_empty() {
                    l.insert(0, format!("- {sup}"));
                }
                out.push_str(&format!("\n## Links\n\n{}\n", l.join("\n")));
            }
            out
        }
    }
}

fn section(body: &str, names: &[&str]) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut inside = false;
    let mut level = 0;
    for l in body.lines() {
        let t = l.trim_start();
        if t.starts_with('#') {
            let lv = t.chars().take_while(|c| *c == '#').count();
            let h = t[lv..].trim().to_lowercase();
            if inside && lv <= level {
                break;
            }
            if !inside && names.iter().any(|n| h.starts_with(n)) {
                inside = true;
                level = lv;
                continue;
            }
            if inside {
                continue;
            }
        }
        if inside && !t.is_empty() {
            out.push(t);
        }
    }
    short(&out.join(" "), SECTION)
}

fn links_to(text: &str, marker: &str, dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    for l in text.lines().filter(|l| l.to_lowercase().contains(marker)) {
        let mut rest = l;
        while let Some(at) = rest.find("](") {
            let after = &rest[at + 2..];
            let Some(end) = after.find(')') else { break };
            let target = &after[..end];
            if target.ends_with(".md") && !target.contains("://") {
                let path = match target.strip_prefix('/') {
                    Some(abs) => abs.to_string(),
                    None => format!("{dir}/{}", target.trim_start_matches("./")),
                };
                out.push(path);
            }
            rest = &after[end..];
        }
    }
    out
}

/// What a decision record says: its title, status, date, area and sections.
pub fn parse(path: &str, text: &str) -> Decision {
    let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let (fields, body) = front(text);
    let get = |k: &str| fields.iter().find(|(f, _)| f == k).map(|(_, v)| v.clone());
    let name = path.rsplit('/').next().unwrap_or(path);
    let number = leading_number(name).filter(|(_, w)| *w < 8).map(|(n, _)| n);
    let heading = body.lines().find_map(|l| l.strip_prefix("# ")).unwrap_or(name.trim_end_matches(".md")).trim();
    let title = match heading.split_once(". ") {
        Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => rest.trim().to_string(),
        _ => heading.to_string(),
    };
    let line_value = |key: &str| body.lines().find_map(|l| {
        let t = l.trim_start().trim_start_matches("- ").trim_start_matches("* ");
        let (k, v) = t.split_once(':')?;
        (k.trim().eq_ignore_ascii_case(key)).then(|| v.trim().to_string())
    });
    let status_text = get("status").or_else(|| line_value("status")).or_else(|| {
        let s = section(body, &["status"]);
        (!s.is_empty()).then_some(s)
    });
    let status = status_text.as_deref().and_then(DecisionStatus::read).unwrap_or(DecisionStatus::Accepted);
    let date = get("date").or_else(|| line_value("date")).map(|d| d.chars().take(10).collect());
    let mut areas: Vec<String> = get("area").or_else(|| get("tags")).or_else(|| line_value("tags")).map(|v| v.trim_matches(['[', ']']).split(',').map(|s| s.trim().trim_matches(['"', '\'']).to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    areas.dedup();
    let mut supersedes = links_to(text, "supersedes", dir);
    if let Some(s) = get("supersedes").filter(|s| s.ends_with(".md")) {
        supersedes.push(format!("{dir}/{}", s.trim_start_matches("./")));
    }
    supersedes.dedup();
    let mut superseded_by = links_to(text, "superseded by", dir);
    if let Some(s) = get("superseded_by").filter(|s| s.ends_with(".md")) {
        superseded_by.push(format!("{dir}/{}", s.trim_start_matches("./")));
    }
    superseded_by.dedup();
    Decision {
        path: path.to_string(),
        number,
        title,
        status,
        date,
        areas,
        supersedes,
        superseded_by,
        context: section(body, &["context"]),
        decision: section(body, &["decision"]),
        consequences: section(body, &["consequences", "positive consequences"]),
    }
}

/// `superseded_by` filled in from the records that say they supersede another, and statuses that follow.
pub fn link(decisions: &mut [Decision]) {
    let pairs: Vec<(String, String)> = decisions.iter().flat_map(|d| d.supersedes.iter().map(move |old| (old.clone(), d.path.clone()))).collect();
    for d in decisions.iter_mut() {
        for (old, by) in &pairs {
            if *old == d.path && !d.superseded_by.contains(by) {
                d.superseded_by.push(by.clone());
            }
        }
        if !d.superseded_by.is_empty() && d.status == DecisionStatus::Accepted {
            d.status = DecisionStatus::Superseded;
        }
    }
}

/// The record with its status changed, in the record's own style. `by` names the record that replaces it.
pub fn set_status(text: &str, status: DecisionStatus, by: Option<(&str, &str)>) -> String {
    let word = status.word();
    let note = by.map(|(title, file)| format!("Superseded by [{title}]({file})"));
    let (fields, _) = front(text);
    if fields.iter().any(|(k, _)| k == "status") {
        let mut out = String::new();
        let mut fences = 0;
        for l in text.lines() {
            if l == "---" && fences < 2 {
                fences += 1;
                if fences == 2
                    && let Some((_, file)) = by
                {
                    out.push_str(&format!("superseded_by: {file}\n"));
                }
                out.push_str("---\n");
                continue;
            }
            if fences == 1 && l.trim_start().to_lowercase().starts_with("status:") {
                out.push_str(&format!("status: {word}\n"));
            } else {
                out.push_str(l);
                out.push('\n');
            }
        }
        return out;
    }
    if let Some(i) = text.lines().position(|l| l.trim_start().to_lowercase().starts_with("- status:")) {
        let value = match &note {
            Some(n) => format!("{word} — {n}"),
            None => word.to_string(),
        };
        return text.lines().enumerate().map(|(j, l)| if j == i { format!("- Status: {value}") } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    }
    let lines: Vec<&str> = text.lines().collect();
    if let Some(h) = lines.iter().position(|l| l.trim() == "## Status")
        && let Some(v) = lines.iter().skip(h + 1).position(|l| !l.trim().is_empty()).map(|p| p + h + 1)
    {
        let value = note.unwrap_or_else(|| upper_first(word));
        return lines.iter().enumerate().map(|(j, l)| if j == v { value.clone() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    }
    text.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn catches_decisions_not_questions() {
        assert_eq!(detect("Looks good. Let's go with the outbox table for retries, so a crash doesn't lose a message.").as_deref(), Some("Let's go with the outbox table for retries, so a crash doesn't lose a message"));
        assert!(detect("We decided to keep exports synchronous for now.").is_some());
        assert!(detect("Decision: orders are soft-deleted").is_some());
        assert!(detect("재시도는 아웃박스 테이블로 가자").is_some());
        assert!(detect("Should we go with Redis or the outbox?").is_none());
        assert!(detect("Add a CSV export").is_none());
        assert!(detect("어떤 걸로 결정할까?").is_none());
    }

    #[test]
    fn titles_read_like_records() {
        assert_eq!(title_of("Let's go with the outbox table for retries, so a crash doesn't lose a message"), "Use the outbox table for retries");
        assert_eq!(title_of("We decided to keep exports synchronous for now"), "Keep exports synchronous for now");
        assert_eq!(title_of("Decision: orders are soft-deleted"), "Orders are soft-deleted");
    }

    #[test]
    fn a_draft_has_context_decision_and_consequences() {
        let s = Source { at_ms: 1_766_361_600_000, text: "Let's go with the outbox table for retries, because a crash must not lose a message.".into(), before: Some("How should failed sends be retried?".into()), from: "ABC-12".into(), link: Some("thread:issue:ABC-12".into()), area: Some("Notification".into()), kind: None };
        let d = draft(&s).expect("draft");
        assert_eq!(d.title, "Use the outbox table for retries");
        assert_eq!(d.date, "2025-12-22");
        assert!(d.context.contains("How should failed sends be retried?"));
        assert_eq!(d.consequences, "Because a crash must not lose a message.");
        assert_eq!(d.area.as_deref(), Some("Notification"));
        let spec = Source { kind: Some(SourceKind::Spec), text: "Server-side, in the export job".into(), before: Some("Where should the export be built?".into()), from: "FEAT-2".into(), ..Source::default() };
        let d = draft(&spec).expect("spec draft");
        assert_eq!(d.title, "Server-side, in the export job");
        let long = Source { text: "Change every caller and leave no re-exports behind, so there is exactly one place each helper is imported from.".into(), before: Some("Should the old import paths keep working through re-exports from the root module, or should every caller be changed?".into()), ..spec.clone() };
        let d = draft(&long).expect("long draft");
        assert_eq!(d.title, "Change every caller and leave no re-exports behind");
        assert!(d.context.contains("or should every caller be changed?") && d.decision.starts_with("Change every caller"), "the whole question and answer stay in the record");
        assert_eq!(next_path(&Convention { dir: "doc/adr".into(), found: true, digits: 4, ..Convention::default() }, &[], &d.title, &d.date).0, "doc/adr/0001-change-every-caller-and-leave-no-re-exports-behind.md");
        let brief = Source { text: "In total".into(), before: Some("Should the header count items per size, per colour and per warehouse, or only in total across everything?".into()), ..spec.clone() };
        let title = draft(&brief).expect("brief draft").title;
        assert_eq!(title, "Should the header count items per size, per colour: In total");
        assert!(title.chars().count() <= TITLE_CHARS + 2 && !title.contains('…'));
        let korean = Source { text: "재수출 없이 호출부를 직접 수정".into(), before: Some("기존 import 경로를 유지할까요?".into()), ..spec.clone() };
        assert_eq!(draft(&korean).expect("korean draft").title, "재수출 없이 호출부를 직접 수정");
        assert!(d.context.starts_with("Should the old import paths"), "the question alone: where it was asked shows beside it");
    }

    #[test]
    fn proposals_skip_dismissed_and_recorded_ones() {
        let s = |at, text: &str| Source { at_ms: at, text: text.into(), from: "s".into(), ..Source::default() };
        let all = [s(1, "We decided to keep exports synchronous."), s(2, "Let's go with the outbox table for retries."), s(3, "Let's go with the outbox table for retries.")];
        let p = proposals(&all, &[], &[]);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].title, "Use the outbox table for retries");
        let known = parse("docs/decisions/0001-keep.md", "# 1. Keep exports synchronous\n");
        assert_eq!(proposals(&all, &[p[0].id.clone()], &[known]).len(), 0);
    }

    #[test]
    fn finds_the_conventions_and_numbers_the_next_record() {
        let none = convention(&files(&["README.md", "app/main.py"]), &|_| None);
        assert_eq!((none.dir.as_str(), none.style, none.found), ("docs/decisions", AdrStyle::Threadline, false));
        assert_eq!(next_path(&none, &[], "Use the outbox", "2025-12-22"), ("docs/decisions/0001-use-the-outbox.md".into(), Some(1)));

        let tools = files(&["doc/adr/0001-record-architecture-decisions.md", "doc/adr/0002-use-postgres.md"]);
        let c = convention(&tools, &|p| (p == ".adr-dir").then(|| "doc/adr\n".to_string()).or_else(|| p.ends_with("0001-record-architecture-decisions.md").then(|| "# 1. Record\n\nDate: 2024-01-01\n\n## Status\n\nAccepted\n".into())));
        assert_eq!((c.dir.as_str(), c.style, c.digits), ("doc/adr", AdrStyle::AdrTools, 4));
        assert_eq!(next_path(&c, &tools, "Use the outbox", "2025-12-22").0, "doc/adr/0003-use-the-outbox.md");

        let l4b = files(&["docs/adr/20240101-use-log4brains.md", "docs/adr/template.md"]);
        let c = convention(&l4b, &|p| (p == ".log4brains.yml").then(|| "project:\n  name: x\n  adrFolder: ./docs/adr\n".to_string()));
        assert_eq!((c.style, c.dated), (AdrStyle::Madr, true));
        assert_eq!(next_path(&c, &l4b, "Use the outbox", "2025-12-22").0, "docs/adr/20251222-use-the-outbox.md");

        let madr = files(&["docs/decisions/001-first.md"]);
        let c = convention(&madr, &|p| p.ends_with("001-first.md").then(|| "# First\n\n- Status: accepted\n- Date: 2024-01-01\n".to_string()));
        assert_eq!((c.style, c.digits), (AdrStyle::Madr, 3));
        assert_eq!(next_path(&c, &madr, "Second one", "2025-12-22").0, "docs/decisions/002-second-one.md");
    }

    #[test]
    fn renders_and_reads_back_each_style() {
        let d = draft(&Source { at_ms: 1_766_361_600_000, text: "Let's go with the outbox table for retries, because a crash must not lose a message.".into(), from: "ABC-12".into(), link: Some("https://example.com/pr/3".into()), area: Some("Notification".into()), ..Source::default() }).expect("draft");
        let old = parse("docs/decisions/0001-retry-in-process.md", "---\nstatus: accepted\ndate: 2024-01-01\n---\n\n# 1. Retry in process\n");
        for style in [AdrStyle::Threadline, AdrStyle::AdrTools, AdrStyle::Madr] {
            let c = Convention { dir: "docs/decisions".into(), style, dated: false, digits: 4, found: true };
            let text = render(&c, &d, Some(2), Some(&old));
            let back = parse("docs/decisions/0002-use-the-outbox-table-for-retries.md", &text);
            assert_eq!(back.title, "Use the outbox table for retries", "{style:?}\n{text}");
            assert_eq!(back.status, DecisionStatus::Accepted, "{style:?}");
            assert_eq!(back.date.as_deref(), Some("2025-12-22"), "{style:?}");
            assert_eq!(back.number, Some(2));
            assert_eq!(back.supersedes, ["docs/decisions/0001-retry-in-process.md"], "{style:?}\n{text}");
            assert!(back.decision.contains("outbox table"), "{style:?}");
            assert!(back.consequences.contains("crash must not lose"), "{style:?}");
        }
    }

    #[test]
    fn superseding_marks_the_old_record() {
        let fm = "---\nstatus: accepted\ndate: 2024-01-01\n---\n\n# 1. Retry in process\n";
        let out = set_status(fm, DecisionStatus::Superseded, Some(("Use the outbox", "0002-use-the-outbox.md")));
        let d = parse("docs/decisions/0001-retry.md", &out);
        assert_eq!(d.status, DecisionStatus::Superseded);
        assert_eq!(d.superseded_by, ["docs/decisions/0002-use-the-outbox.md"]);
        let tools = "# 1. Retry\n\nDate: 2024-01-01\n\n## Status\n\nAccepted\n\n## Context\n\nx\n";
        let out = set_status(tools, DecisionStatus::Superseded, Some(("2. Use the outbox", "0002-use-the-outbox.md")));
        assert!(out.contains("## Status\n\nSuperseded by [2. Use the outbox](0002-use-the-outbox.md)\n"), "{out}");
        assert_eq!(parse("doc/adr/0001-retry.md", &out).status, DecisionStatus::Superseded);
        let madr = "# Retry\n\n- Status: accepted\n- Date: 2024-01-01\n";
        assert_eq!(parse("docs/adr/20240101-retry.md", &set_status(madr, DecisionStatus::Deprecated, None)).status, DecisionStatus::Deprecated);
    }

    #[test]
    fn links_records_that_supersede_others() {
        let mut all = vec![parse("docs/decisions/0001-a.md", "# 1. A\n"), parse("docs/decisions/0002-b.md", "---\nstatus: accepted\nsupersedes: 0001-a.md\n---\n# 2. B\n")];
        link(&mut all);
        assert_eq!(all[0].status, DecisionStatus::Superseded);
        assert_eq!(all[0].superseded_by, ["docs/decisions/0002-b.md"]);
    }
}
