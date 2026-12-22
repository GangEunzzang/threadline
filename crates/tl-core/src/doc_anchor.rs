//! Heading ids as GitHub and the common site generators make them. A link to a heading is broken only when none of them
//! would resolve it.

use crate::docs::frontmatter;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// A renderer's way of turning a heading into an id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlugRule {
    /// GitHub, and github-slugger behind Docusaurus, Astro, Gatsby and remark.
    GitHub,
    GitLab,
    /// Jekyll's kramdown ids, which drop everything before the first letter.
    Kramdown,
    /// MkDocs and Python-Markdown, ASCII only.
    MkDocs,
    /// MkDocs with a Unicode slugify, as Material sets it up for non-Latin docs.
    MkDocsUnicode,
    VitePress,
    /// markdown-it-anchor's default, which keeps punctuation.
    MarkdownIt,
    /// Pandoc and Quarto.
    Pandoc,
}

impl SlugRule {
    pub const ALL: [SlugRule; 8] = [SlugRule::GitHub, SlugRule::GitLab, SlugRule::Kramdown, SlugRule::MkDocs, SlugRule::MkDocsUnicode, SlugRule::VitePress, SlugRule::MarkdownIt, SlugRule::Pandoc];

    fn repeat(self, base: &str, n: u32) -> String {
        match self {
            SlugRule::MkDocs | SlugRule::MkDocsUnicode => format!("{base}_{n}"),
            _ => format!("{base}-{n}"),
        }
    }
}

static NOT_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{M}\p{Nd}\p{Pc}\- ]").expect("regex"));
static EXPLICIT_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\{:?\s*#([^\s}]+)[^}]*\}\s*$").expect("regex"));
static CLOSING_HASHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+#+\s*$").expect("regex"));
static HTML_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<h([1-6])\b[^>]*>(.*?)</h[1-6]\s*>").expect("regex"));

/// The base letter of a precomposed Latin letter: std has no Unicode decomposition, and this covers what docs are written in.
fn unaccent(c: char) -> char {
    match c {
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' | 'Ø' => 'O',
        'Ù'..='Ü' => 'U',
        'Ý' => 'Y',
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' | 'ø' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

fn collapse(s: &str, sep: char) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c == sep && out.ends_with(sep) {
            continue;
        }
        out.push(c);
    }
    out
}

/// The id `rule` gives a heading whose rendered text is `text`, before repeats are numbered.
pub fn slug_with(rule: SlugRule, text: &str) -> String {
    let text = text.trim();
    match rule {
        SlugRule::GitHub => NOT_WORD.replace_all(&text.to_lowercase(), "").replace(' ', "-"),
        SlugRule::GitLab => {
            let s = collapse(&slug_with(SlugRule::GitHub, text), '-');
            if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) { format!("anchor-{s}") } else { s }
        }
        SlugRule::Kramdown => {
            let s: String = text.chars().skip_while(|c| !c.is_ascii_alphabetic()).filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-').map(|c| if c == ' ' { '-' } else { c.to_ascii_lowercase() }).collect();
            if s.is_empty() { "section".into() } else { s }
        }
        SlugRule::MkDocs | SlugRule::MkDocsUnicode => {
            let ascii = rule == SlugRule::MkDocs;
            let kept: String = text.chars().map(|c| if ascii { unaccent(c) } else { c }).filter(|c| !ascii || c.is_ascii()).filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || c.is_whitespace()).collect();
            collapse(&kept.trim().to_lowercase().chars().map(|c| if c.is_whitespace() { '-' } else { c }).collect::<String>(), '-')
        }
        SlugRule::VitePress => {
            const SPECIAL: &str = "~`!@#$%^&*()-_+=[]{}|\\;:\"'“”‘’<>,.?/";
            let s: String = text.chars().map(unaccent).filter(|c| !c.is_control()).map(|c| if c.is_whitespace() || SPECIAL.contains(c) { '-' } else { c }).collect();
            let s = collapse(&s, '-').trim_matches('-').to_lowercase();
            if s.starts_with(|c: char| c.is_ascii_digit()) { format!("_{s}") } else { s }
        }
        SlugRule::MarkdownIt => text.to_lowercase().split_whitespace().collect::<Vec<_>>().join("-"),
        SlugRule::Pandoc => {
            let s: String = text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || "_-. ".contains(*c) || c.is_whitespace()).map(|c| if c.is_whitespace() { '-' } else { c }).skip_while(|c| !c.is_alphabetic()).collect();
            if s.is_empty() { "section".into() } else { s }
        }
    }
}

/// GitHub's id for a heading as written in Markdown.
pub fn github_slug(heading: &str) -> String {
    slug_with(SlugRule::GitHub, &heading_text(heading, false))
}

#[derive(Debug)]
enum Piece {
    Text(String),
    /// A run of `*`, `_` or `~`: how many are still literal, and whether it may open or close emphasis.
    Mark { ch: char, left: usize, open: bool, close: bool },
}

fn closing(chars: &[char], open: usize, a: char, b: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            c if c == a => depth += 1,
            c if c == b => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn entity(rest: &[char]) -> Option<(char, usize)> {
    const NAMED: &[(&str, char)] = &[("amp;", '&'), ("lt;", '<'), ("gt;", '>'), ("quot;", '"'), ("nbsp;", ' '), ("#39;", '\''), ("apos;", '\'')];
    let head: String = rest.iter().skip(1).take(6).collect();
    NAMED.iter().find(|(n, _)| head.starts_with(n)).map(|(n, c)| (*c, n.len() + 1))
}

/// A heading's inline Markdown as the text a reader sees: link labels, code without its backticks, no emphasis marks or
/// tags. `alt` keeps an image's alt text, which github-slugger counts and GitHub doesn't.
pub fn heading_text(raw: &str, alt: bool) -> String {
    let raw = EXPLICIT_ID.replace(raw.trim(), "");
    let raw = CLOSING_HASHES.replace(&raw, "");
    let chars: Vec<char> = raw.chars().collect();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if chars.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) => {
                text.push(chars[i + 1]);
                i += 2;
                continue;
            }
            '`' => {
                let n = chars[i..].iter().take_while(|x| **x == '`').count();
                let mut j = i + n;
                let mut end = None;
                while j < chars.len() {
                    if chars[j] == '`' {
                        let m = chars[j..].iter().take_while(|x| **x == '`').count();
                        if m == n {
                            end = Some(j);
                            break;
                        }
                        j += m;
                    } else {
                        j += 1;
                    }
                }
                if let Some(end) = end {
                    let code: String = chars[i + n..end].iter().collect();
                    let padded = code.len() > 2 && code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty();
                    text.push_str(if padded { &code[1..code.len() - 1] } else { &code });
                    i = end + n;
                    continue;
                }
                text.extend(std::iter::repeat_n('`', n));
                i += n;
                continue;
            }
            '!' | '[' => {
                let image = c == '!' && chars.get(i + 1) == Some(&'[');
                let open = if image { i + 1 } else { i };
                if (image || c == '[')
                    && let Some(close) = closing(&chars, open, '[', ']')
                {
                    let end = match chars.get(close + 1) {
                        Some('(') => closing(&chars, close + 1, '(', ')'),
                        Some('[') => closing(&chars, close + 1, '[', ']'),
                        _ => None,
                    };
                    if let Some(end) = end {
                        let label: String = chars[open + 1..close].iter().collect();
                        if !image || alt {
                            text.push_str(&heading_text(&label, alt));
                        }
                        i = end + 1;
                        continue;
                    }
                }
                text.push(c);
            }
            '<' if chars.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic() || *n == '/' || *n == '!') => {
                if let Some(end) = chars[i..].iter().position(|x| *x == '>').map(|p| i + p) {
                    let inner: String = chars[i + 1..end].iter().collect();
                    if !inner.contains(' ') && (inner.contains("://") || inner.contains('@')) {
                        text.push_str(&inner);
                    }
                    i = end + 1;
                    continue;
                }
                text.push(c);
            }
            '&' => match entity(&chars[i..]) {
                Some((ch, len)) => {
                    text.push(ch);
                    i += len;
                    continue;
                }
                None => text.push(c),
            },
            '*' | '_' | '~' => {
                let n = chars[i..].iter().take_while(|x| **x == c).count();
                let before = i.checked_sub(1).map(|p| chars[p]);
                let after = chars.get(i + n).copied();
                let space = |x: Option<char>| x.is_none_or(char::is_whitespace);
                let word = |x: Option<char>| x.is_some_and(char::is_alphanumeric);
                let inside = c == '_' && word(before) && word(after);
                let open = !space(after) && !inside && !(c == '_' && word(before));
                let close = !space(before) && !inside && !(c == '_' && word(after));
                if !text.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut text)));
                }
                pieces.push(Piece::Mark { ch: c, left: n, open, close });
                i += n;
                continue;
            }
            _ => text.push(c),
        }
        i += 1;
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    for at in 0..pieces.len() {
        let Piece::Mark { ch, left, close: true, .. } = pieces[at] else { continue };
        let mut need = left;
        for back in (0..at).rev() {
            if need == 0 {
                break;
            }
            if let Piece::Mark { ch: c2, left: l2, open: true, .. } = &mut pieces[back]
                && *c2 == ch
                && *l2 > 0
            {
                let used = need.min(*l2);
                *l2 -= used;
                need -= used;
            }
        }
        if let Piece::Mark { left: l, .. } = &mut pieces[at] {
            *l = need;
        }
    }
    let mut out = String::new();
    for p in pieces {
        match p {
            Piece::Text(t) => out.push_str(&t),
            Piece::Mark { ch, left, .. } => out.extend(std::iter::repeat_n(ch, left)),
        }
    }
    out.trim().to_string()
}

/// An id written on the heading itself: `## Title {#custom-id}`.
fn explicit_id(raw: &str) -> Option<String> {
    EXPLICIT_ID.captures(raw.trim()).map(|c| c[1].to_string())
}

/// Headings outside code as `(level, inline Markdown)`: `#` lines, underlined ones and one-line HTML headings, also
/// inside quotes and list items.
pub fn heading_sources(text: &str) -> Vec<(u8, String)> {
    let (_, body) = frontmatter(text);
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    let mut para: Option<String> = None;
    for line in body.lines() {
        let mut t = line.trim_end();
        let indented = t.starts_with("    ") || t.starts_with('\t');
        t = t.trim_start();
        loop {
            let before = t;
            t = t.strip_prefix('>').map(str::trim_start).unwrap_or(t);
            for marker in ["- ", "* ", "+ "] {
                t = t.strip_prefix(marker).map(str::trim_start).unwrap_or(t);
            }
            if t == before {
                break;
            }
        }
        if let Some(f) = fence {
            if t.starts_with(&f.to_string().repeat(3)) {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = t.chars().next();
            para = None;
            continue;
        }
        if t.is_empty() {
            para = None;
            continue;
        }
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && (t.len() == hashes || t[hashes..].starts_with([' ', '\t'])) {
            let h = t[hashes..].trim();
            if !h.is_empty() {
                out.push((hashes as u8, h.to_string()));
            }
            para = None;
            continue;
        }
        let underline = |c: char| t.chars().all(|x| x == c);
        if let Some(p) = para.take_if(|_| underline('=') || t.len() >= 2 && underline('-')) {
            out.push((if underline('=') { 1 } else { 2 }, p));
            continue;
        }
        let mut html = false;
        for cap in HTML_HEADING.captures_iter(t) {
            html = true;
            let level = cap[1].parse().unwrap_or(1);
            if !cap[2].trim().is_empty() {
                out.push((level, cap[2].trim().to_string()));
            }
        }
        let plain_text = !html && !indented && line.trim_start() == t && !t.starts_with(['|', '<', '#']) && !t.chars().all(|c| "-=*_ ".contains(c));
        para = plain_text.then(|| t.to_string());
    }
    out
}

/// GitHub ids for headings given one after another, numbering repeats.
#[derive(Default)]
pub struct GitHubIds(Seen);

impl GitHubIds {
    pub fn next(&mut self, heading: &str) -> String {
        self.0.next(SlugRule::GitHub, &heading_text(heading, false))
    }
}

/// Each heading's id on GitHub, in order, with `-1`, `-2` for repeats: what the Docs screen gives them.
pub fn github_ids(text: &str) -> Vec<String> {
    let mut seen = Seen::default();
    heading_sources(text).iter().map(|(_, h)| seen.next(SlugRule::GitHub, &heading_text(h, false))).collect()
}

/// The ids given so far and how often each base was repeated.
type Given = (HashSet<String>, HashMap<String, u32>);

#[derive(Default)]
struct Seen(HashMap<(SlugRule, bool), Given>);

impl Seen {
    fn next_in(&mut self, rule: SlugRule, alt: bool, text: &str) -> String {
        let (used, counts) = self.0.entry((rule, alt)).or_default();
        let base = slug_with(rule, text);
        let mut id = base.clone();
        let needs_number = base.is_empty() && matches!(rule, SlugRule::MkDocs | SlugRule::MkDocsUnicode);
        while used.contains(&id) || needs_number && id.is_empty() {
            let n = counts.entry(base.clone()).or_insert(0);
            *n += 1;
            id = rule.repeat(&base, *n);
        }
        used.insert(id.clone());
        id
    }

    fn next(&mut self, rule: SlugRule, text: &str) -> String {
        self.next_in(rule, false, text)
    }
}

/// Every id a link to a heading of this doc may use: each heading under each rule with that rule's numbering for repeats,
/// ids written on headings, and `id` / `name` attributes.
pub fn anchors(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut seen = Seen::default();
    for (_, raw) in heading_sources(text) {
        if let Some(id) = explicit_id(&raw) {
            out.insert(id);
        }
        for alt in [false, true] {
            let shown = heading_text(&raw, alt);
            for rule in SlugRule::ALL {
                out.insert(seen.next_in(rule, alt, &shown));
            }
        }
    }
    for (_, h) in crate::docs::headings(text) {
        out.insert(slug_with(SlugRule::GitHub, &h));
    }
    let (_, body) = frontmatter(text);
    let mut fence = false;
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        }
        if fence {
            continue;
        }
        for attr in ["id=\"", "name=\"", "id='", "name='"] {
            let quote = if attr.ends_with('"') { '"' } else { '\'' };
            let mut rest = t;
            while let Some(at) = rest.find(attr) {
                let after = &rest[at + attr.len()..];
                let Some(end) = after.find(quote) else { break };
                out.insert(after[..end].to_string());
                rest = &after[end..];
            }
        }
    }
    out.remove("");
    out
}

/// Whether `anchor`, as written in a link, names something in a doc with these ids.
pub fn resolves(known: &HashSet<String>, anchor: &str) -> bool {
    let a = anchor.trim();
    a.is_empty() || a.eq_ignore_ascii_case("top") || known.contains(a) || known.contains(&a.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `[heading as written, GitHub id]`, shared with the Docs screen's test so both give a heading the same id.
    fn cases() -> Vec<(String, String)> {
        let all: Vec<(String, String)> = serde_json::from_str(include_str!("fixtures/heading_ids.json")).expect("cases");
        assert!(all.len() >= 30);
        all
    }

    #[test]
    fn gives_headings_the_ids_github_does() {
        for (heading, id) in cases() {
            assert_eq!(github_slug(&heading), id, "{heading}");
        }
    }

    #[test]
    fn numbers_repeats_the_way_each_renderer_does() {
        let doc = "# FAQ\n\n## Setup\n\n## Setup\n\n## Setup\n\n## setup-1\n";
        assert_eq!(github_ids(doc), vec!["faq", "setup", "setup-1", "setup-2", "setup-1-1"]);
        let known = anchors(doc);
        for id in ["setup", "setup-1", "setup-2", "setup_1", "setup_2"] {
            assert!(known.contains(id), "{id}");
        }
        assert!(!known.contains("setup-4") && !known.contains("setup_3"));
    }

    #[test]
    fn a_link_is_good_when_any_renderer_would_resolve_it() {
        let doc = "---\ntitle: x\n---\n# Guide\n\n## 1. Error codes\n\n### 1.2 Naming rules\n\n## 3. 에러 코드 규칙\n\n## インストール方法\n\n## Über café\n\n## What's new in v2?\n\n## Install {#setup}\n\n## ![logo](l.png) Brand\n\nUnderlined\n----------\n\n> ## Quoted\n\n<h2 align=\"center\">Centered title</h2>\n<a name=\"legacy\"></a>\n\n```\n## Not a heading\n```\n";
        let known = anchors(doc);
        let good = [
            "1-error-codes", "error-codes", "_1-error-codes", "1.-error-codes", "12-naming-rules", "naming-rules", "1.2-naming-rules", "_1-2-naming-rules", "3-에러-코드-규칙", "에러-코드-규칙", "_3-에러-코드-규칙", "インストール方法", "über-café", "uber-cafe", "ber-caf", "whats-new-in-v2", "what-s-new-in-v2", "what's-new-in-v2?", "setup", "install", "logo-brand", "brand", "underlined", "quoted", "centered-title", "legacy", "guide",
        ];
        for id in good {
            assert!(resolves(&known, id), "{id} should resolve");
        }
        for id in ["not-a-heading", "2-error-codes", "에러", "missing"] {
            assert!(!resolves(&known, id), "{id} should not resolve");
        }
        assert!(resolves(&known, "") && resolves(&known, "top") && resolves(&known, "Guide"));
    }

    #[test]
    fn reads_inline_markdown_as_a_reader_sees_it() {
        assert_eq!(heading_text("The `__init__.py` file ##", false), "The __init__.py file");
        assert_eq!(heading_text("__init__ and snake_case and _private", false), "init and snake_case and _private");
        assert_eq!(heading_text("[**Setup**](setup.md \"t\") for [docs][d] &amp; more", false), "Setup for docs & more");
        assert_eq!(heading_text("2 * 3 = 6 \\*literal\\*", false), "2 * 3 = 6 *literal*");
        assert_eq!(heading_text("<kbd>Ctrl</kbd> + <https://example.com>", false), "Ctrl + https://example.com");
        assert_eq!((heading_text("![logo](l.png) Brand", false), heading_text("![logo](l.png) Brand", true)), ("Brand".to_string(), "logo Brand".to_string()));
    }
}
