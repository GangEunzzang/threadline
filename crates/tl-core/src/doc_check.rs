use crate::doc_pins::{find_symbol, Code, PinState, PinView};
use crate::docs::{frontmatter, headings};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A small prose style for the docs, kept in `threadline/config.json` as `docs_style`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocStyle {
    /// Words to write differently: `{"e-mail": "email", "Github": "GitHub"}`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub terms: BTreeMap<String, String>,
    /// Words not to use at all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub banned: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_case: Option<HeadingCase>,
    /// Style findings fail a check only when this is `error`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Level>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocHeadingCase"))]
#[serde(rename_all = "snake_case")]
pub enum HeadingCase {
    Sentence,
    Title,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocLevel"))]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocCheckRule"))]
#[serde(rename_all = "snake_case")]
pub enum CheckRule {
    StalePin,
    MissingPin,
    BrokenLink,
    BrokenAnchor,
    MissingFile,
    MissingSymbol,
    Term,
    Banned,
    HeadingCase,
}

impl CheckRule {
    pub fn key(self) -> &'static str {
        match self {
            CheckRule::StalePin => "stale-pin",
            CheckRule::MissingPin => "missing-pin",
            CheckRule::BrokenLink => "broken-link",
            CheckRule::BrokenAnchor => "broken-anchor",
            CheckRule::MissingFile => "missing-file",
            CheckRule::MissingSymbol => "missing-symbol",
            CheckRule::Term => "term",
            CheckRule::Banned => "banned-word",
            CheckRule::HeadingCase => "heading-case",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocFinding"))]
pub struct Finding {
    pub doc: String,
    pub line: u32,
    pub rule: CheckRule,
    pub level: Level,
    pub message: String,
    /// The pin a stale or missing paragraph has, to act on it.
    #[serde(default)]
    pub pin: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocCheckReport"))]
pub struct CheckReport {
    pub findings: Vec<Finding>,
    pub errors: u32,
    pub warnings: u32,
    pub docs: u32,
    pub pins: u32,
}

impl CheckReport {
    pub fn new(mut findings: Vec<Finding>, docs: u32, pins: u32) -> Self {
        findings.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.doc.cmp(&b.doc)).then_with(|| a.line.cmp(&b.line)));
        let errors = findings.iter().filter(|f| f.level == Level::Error).count() as u32;
        let warnings = findings.len() as u32 - errors;
        CheckReport { findings, errors, warnings, docs, pins }
    }

    /// One line per finding and a count, for a terminal or a CI log.
    pub fn compact(&self) -> String {
        let mut out = String::new();
        for f in &self.findings {
            out.push_str(&format!("{}:{}  {}  {}  {}\n", f.doc, f.line, if f.level == Level::Error { "error" } else { "warning" }, f.rule.key(), f.message));
        }
        let plural = |n: u32, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
        out.push_str(&format!("{}, {} in {} · {} checked\n", plural(self.errors, "error"), plural(self.warnings, "warning"), plural(self.docs, "doc"), plural(self.pins, "pinned paragraph")));
        out
    }
}

pub fn pin_findings(doc: &str, pins: &[PinView]) -> Vec<Finding> {
    pins.iter()
        .filter(|p| matches!(p.state, PinState::Changed | PinState::Missing))
        .map(|p| {
            let target = match &p.symbol {
                Some(s) => format!("{}#{s}", p.file),
                None => format!("{}:{}-{}", p.file, p.start, p.end),
            };
            let (rule, message) = if p.state == PinState::Changed {
                (CheckRule::StalePin, crate::t!("The code this paragraph describes changed: {target}", "이 문단이 설명하는 코드가 바뀌었어요: {target}"))
            } else {
                (CheckRule::MissingPin, crate::t!("The code this paragraph is pinned to is gone: {target}", "이 문단이 묶인 코드가 없어졌어요: {target}"))
            };
            Finding { doc: doc.to_string(), line: p.line, rule, level: Level::Error, message, pin: Some(p.id.clone()) }
        })
        .collect()
}

pub fn link_findings(broken: &[crate::doc_health::BrokenLink]) -> Vec<Finding> {
    broken
        .iter()
        .map(|b| Finding {
            doc: b.doc.clone(),
            line: b.line,
            rule: if b.anchor { CheckRule::BrokenAnchor } else { CheckRule::BrokenLink },
            level: Level::Error,
            message: if b.anchor { crate::t!("No heading for {}", "{} 제목이 없어요", b.target) } else { crate::t!("Nothing at {}", "{} 대상이 없어요", b.target) },
            pin: None,
        })
        .collect()
}

/// Lines outside code fences, with their 1-based numbers, inline code taken out.
fn prose(text: &str) -> Vec<(u32, String)> {
    let (_, body) = frontmatter(text);
    let skipped = (text.lines().count() - body.lines().count()) as u32;
    let mut out = Vec::new();
    let mut fence = false;
    for (i, line) in body.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence || t.starts_with("<!--") {
            continue;
        }
        let mut plain = String::new();
        let mut code = false;
        let mut rest = line;
        while let Some(c) = rest.chars().next() {
            if c == '`' {
                code = !code;
            } else if !code {
                if rest.starts_with("](") {
                    let end = rest.find(')').unwrap_or(rest.len() - 1);
                    plain.push(']');
                    rest = &rest[end + 1..];
                    continue;
                }
                plain.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
        out.push((skipped + i as u32 + 1, plain));
    }
    out
}

/// A whole-word use of `right` written with other casing.
fn wrong_case(line: &str, right: &str) -> bool {
    let lower = line.to_lowercase();
    let w = right.to_lowercase();
    if lower.len() != line.len() {
        return false;
    }
    let mut from = 0;
    while let Some(at) = lower[from..].find(&w).map(|i| i + from) {
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        if edge(lower[..at].chars().last()) && edge(lower[at + w.len()..].chars().next()) && &line[at..at + w.len()] != right {
            return true;
        }
        from = at + w.len().max(1);
    }
    false
}

fn word_at(line: &str, word: &str) -> bool {
    let lower = line.to_lowercase();
    let w = word.to_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(&w).map(|i| i + from) {
        let before = lower[..at].chars().last();
        let after = lower[at + w.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        if edge(before) && edge(after) {
            return true;
        }
        from = at + w.len().max(1);
    }
    false
}

const SMALL: &[&str] = &["a", "an", "and", "as", "at", "but", "by", "for", "in", "of", "on", "or", "the", "to", "vs", "via", "with", "from", "into"];

fn heading_problem(h: &str, case: HeadingCase, proper: &[&str]) -> bool {
    let words: Vec<&str> = h.split_whitespace().collect();
    match case {
        HeadingCase::Sentence => words.iter().enumerate().skip(1).any(|(i, w)| {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric());
            let after_colon = words[i - 1].ends_with(':');
            let mut cs = w.chars();
            let first = cs.next();
            first.is_some_and(char::is_uppercase) && !w.chars().skip(1).any(char::is_uppercase) && !w.chars().any(|c| c.is_ascii_digit()) && !after_colon && !proper.iter().any(|p| p.split_whitespace().any(|x| x == w)) && w.len() > 1
        }),
        HeadingCase::Title => words.iter().enumerate().any(|(i, w)| {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric());
            w.chars().next().is_some_and(char::is_lowercase) && (i == 0 || !SMALL.contains(&w)) && !w.contains('_')
        }),
    }
}

/// Terms, banned words and heading case, in the spirit of Vale.
pub fn style(doc: &str, text: &str, style: &DocStyle) -> Vec<Finding> {
    let level = style.level.unwrap_or(Level::Warning);
    let mut out = Vec::new();
    let lines = prose(text);
    for (n, line) in &lines {
        for (wrong, right) in &style.terms {
            let same = wrong.to_lowercase() == right.to_lowercase();
            if !same && word_at(line, wrong) || same && wrong_case(line, right) {
                out.push(Finding { doc: doc.into(), line: *n, rule: CheckRule::Term, level, message: crate::t!("Write “{right}”, not “{wrong}”", "“{wrong}” 대신 “{right}”"), pin: None });
            }
        }
        for b in &style.banned {
            if word_at(line, b) {
                out.push(Finding { doc: doc.into(), line: *n, rule: CheckRule::Banned, level, message: crate::t!("Leave out “{b}”", "“{b}” 빼기"), pin: None });
            }
        }
    }
    if let Some(case) = style.heading_case {
        let proper: Vec<&str> = style.terms.values().map(String::as_str).collect();
        let heads = headings(text);
        for (n, line) in &lines {
            let t = line.trim();
            let hashes = t.chars().take_while(|c| *c == '#').count();
            if hashes == 0 || !t[hashes..].starts_with(' ') {
                continue;
            }
            let h = t[hashes..].trim();
            if heads.iter().any(|(_, x)| x == h) && heading_problem(h, case, &proper) {
                let want = if case == HeadingCase::Sentence { crate::t!("sentence case", "문장형 대소문자") } else { crate::t!("title case", "제목형 대소문자") };
                out.push(Finding { doc: doc.into(), line: *n, rule: CheckRule::HeadingCase, level, message: crate::t!("Write “{h}” in {want}", "“{h}”을(를) {want}(으)로"), pin: None });
            }
        }
    }
    out
}

/// Code spans that name a file that isn't there (under a folder that is) or a symbol its file no longer defines.
pub fn ref_findings(doc: &str, text: &str, code: &dyn Code, index: &crate::doc_index::RepoIndex) -> Vec<Finding> {
    let tops: std::collections::HashSet<&str> = code.files().iter().filter_map(|f| f.split_once('/').map(|(d, _)| d)).collect();
    let mut out = Vec::new();
    let (_, body) = frontmatter(text);
    let skipped = (text.lines().count() - body.lines().count()) as u32;
    let mut fence = false;
    for (i, line) in body.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let mut rest = line;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('`') else { break };
            let span = after[..close].trim();
            rest = &after[close + 1..];
            if span.contains(char::is_whitespace) || span.contains("://") || !span.contains('/') || span.starts_with('/') || span.starts_with('@') || span.contains(['*', '{', '<', '$']) {
                continue;
            }
            let (path, symbol) = match span.split_once('#').or_else(|| span.split_once("::")) {
                Some((p, s)) if !s.starts_with('L') => (p, Some(s)),
                Some((p, _)) => (p, None),
                None => (span.split(':').next().unwrap_or(span), None),
            };
            let path = path.trim_start_matches("./");
            let top = path.split('/').next().unwrap_or("");
            let ext = path.rsplit('/').next().unwrap_or("").rsplit_once('.').map(|(_, e)| e.len() <= 5).unwrap_or(false);
            let n = skipped + i as u32 + 1;
            match index.resolve(doc, path) {
                None if tops.contains(top) && ext => out.push(Finding { doc: doc.into(), line: n, rule: CheckRule::MissingFile, level: Level::Error, message: crate::t!("{path} isn't in the repository", "{path} 파일이 저장소에 없어요"), pin: None }),
                Some((file, true)) => {
                    if let Some(sym) = symbol.filter(|s| !s.is_empty())
                        && code.read(&file).is_some_and(|t| find_symbol(&t, sym).is_none())
                    {
                        out.push(Finding { doc: doc.into(), line: n, rule: CheckRule::MissingSymbol, level: Level::Error, message: crate::t!("{file} no longer defines {sym}", "{file}에 {sym}이(가) 더 이상 없어요"), pin: None });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc_pins::PinView;

    struct Mem(Vec<(String, String)>, Vec<String>);
    impl Code for Mem {
        fn read(&self, path: &str) -> Option<String> {
            self.0.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone())
        }
        fn files(&self) -> &[String] {
            &self.1
        }
    }

    #[test]
    fn lints_terms_banned_words_and_heading_case() {
        crate::i18n::in_language(false, lints);
    }

    fn lints() {
        let s = DocStyle { terms: [("e-mail".to_string(), "email".to_string()), ("github".to_string(), "GitHub".to_string())].into_iter().collect(), banned: vec!["simply".into()], heading_case: Some(HeadingCase::Sentence), level: None };
        let text = "# Sending E-mail\n\nSimply push to Github. `simply` in code is fine, and GitHub is right.\n\n## Set up the GitHub app\n\n## Ship It Now\n\n```\ne-mail\n```\n";
        let f = style("docs/a.md", text, &s);
        let got: Vec<(u32, &str)> = f.iter().map(|x| (x.line, x.rule.key())).collect();
        assert_eq!(got, vec![(1, "term"), (3, "term"), (3, "banned-word"), (1, "heading-case"), (7, "heading-case")]);
        assert!(f.iter().all(|x| x.level == Level::Warning));
        let title = DocStyle { heading_case: Some(HeadingCase::Title), ..DocStyle::default() };
        assert_eq!(style("a.md", "# Set up the app\n", &title).len(), 1);
        assert!(style("a.md", "# Set Up the App\n", &title).is_empty());
    }

    #[test]
    fn flags_missing_files_and_symbols_but_not_examples() {
        let code = Mem(vec![("app/orders/router.py".into(), "def read_order():\n    pass\n".into())], vec!["app/orders/router.py".into()]);
        let text = "Read `app/orders/router.py#read_order`, `app/orders/router.py#delete_order` and `app/orders/gone.py`.\nNot `src/example.ts`, `npm run dev` or `https://x.y/z`.\n";
        let index = crate::doc_index::RepoIndex::new(code.files());
        let f = ref_findings("docs/orders.md", text, &code, &index);
        assert_eq!(f.iter().map(|x| (x.line, x.rule)).collect::<Vec<_>>(), vec![(1, CheckRule::MissingSymbol), (1, CheckRule::MissingFile)]);
    }

    #[test]
    fn reports_compactly_errors_first() {
        crate::i18n::in_language(false, reports);
    }

    fn reports() {
        let pin = PinView { id: "p1".into(), block: "x".into(), heading: None, file: "app/a.py".into(), symbol: Some("run".into()), start: 1, end: 3, state: PinState::Changed, now_file: None, now_start: 0, now_end: 0, before: None, after: None, line: 4 };
        let mut all = pin_findings("docs/a.md", &[pin]);
        all.push(Finding { doc: "docs/a.md".into(), line: 1, rule: CheckRule::Banned, level: Level::Warning, message: "Leave out “simply”".into(), pin: None });
        all.extend(link_findings(&[crate::doc_health::BrokenLink { doc: "docs/b.md".into(), line: 2, target: "gone.md".into(), anchor: false }]));
        let r = CheckReport::new(all, 2, 1);
        assert_eq!((r.errors, r.warnings), (2, 1));
        assert_eq!(r.compact(), "docs/a.md:4  error  stale-pin  The code this paragraph describes changed: app/a.py#run\ndocs/b.md:2  error  broken-link  Nothing at gone.md\ndocs/a.md:1  warning  banned-word  Leave out “simply”\n2 errors, 1 warning in 2 docs · 1 pinned paragraph checked\n");
    }
}
