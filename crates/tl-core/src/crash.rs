use serde::{Deserialize, Serialize};

pub const ISSUES_NEW: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new");
const MAX_URL: usize = 7000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CrashSource {
    Daemon,
    App,
    Shell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CrashKind {
    Panic,
    Error,
    Hang,
}

/// One crash as written to `logs/crashes/*.json` at the moment it happened, before scrubbing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrashRecord {
    pub source: CrashSource,
    pub kind: CrashKind,
    pub at_ms: i64,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub os: String,
    pub message: String,
    #[serde(default)]
    pub details: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CrashPart {
    Message,
    Trace,
    Version,
    System,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Scrubbed {
    pub paths: u32,
    pub repos: u32,
    pub emails: u32,
    pub tokens: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CrashReport {
    pub id: String,
    pub source: CrashSource,
    pub kind: CrashKind,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub title: String,
    /// The first line of the scrubbed message, for a title in the interface language.
    pub summary: String,
    pub contains: Vec<CrashPart>,
    pub removed: Scrubbed,
    /// The scrubbed text exactly as it would be sent.
    pub body: String,
    pub issue_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CrashList {
    pub reports: Vec<CrashReport>,
    pub folder: String,
    pub can_send: bool,
}

/// `DO_NOT_TRACK` set to anything but empty, `0` or `false` turns sending off.
pub fn do_not_track(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|v| !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false"))
}

fn is_local(c: char) -> bool {
    c.is_ascii_alphanumeric() || "._%+-".contains(c)
}

fn is_domain(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '-'
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '.'
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// What scrubbing replaced, so the same email or path seen twice counts once.
#[derive(Default)]
pub struct Found {
    paths: Vec<String>,
    repos: Vec<String>,
    emails: Vec<String>,
    tokens: Vec<String>,
}

impl Found {
    pub fn counts(&self) -> Scrubbed {
        let unique = |v: &Vec<String>| {
            let mut v = v.clone();
            v.sort();
            v.dedup();
            v.len() as u32
        };
        Scrubbed { paths: unique(&self.paths), repos: unique(&self.repos), emails: unique(&self.emails), tokens: unique(&self.tokens) }
    }
}

fn scrub_home(text: &str, home: &str, found: &mut Vec<String>) -> String {
    for (at, _) in text.match_indices(home) {
        let rest = &text[at..];
        let end = rest.find(|c: char| c.is_whitespace() || "\"'`<>()".contains(c)).unwrap_or(rest.len());
        found.push(rest[..end].to_string());
    }
    text.replace(home, "~")
}

fn scrub_emails(text: &str, found: &mut Vec<String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut flushed = 0;
    while i < chars.len() {
        if chars[i] == '@' {
            let mut start = i;
            while start > 0 && is_local(chars[start - 1]) {
                start -= 1;
            }
            let mut end = i + 1;
            while end < chars.len() && is_domain(chars[end]) {
                end += 1;
            }
            while end > i + 1 && matches!(chars[end - 1], '.' | '-') {
                end -= 1;
            }
            let domain: String = chars[i + 1..end].iter().collect();
            let tld_ok = domain.rsplit_once('.').is_some_and(|(host, tld)| !host.is_empty() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()));
            if start < i && start >= flushed && tld_ok {
                out.extend(&chars[flushed..start]);
                out.push_str("<email>");
                found.push(chars[start..end].iter().collect());
                flushed = end;
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out.extend(&chars[flushed..]);
    out
}

const TOKEN_PREFIXES: [&str; 14] = ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_", "glpat-", "sk-", "xoxb-", "xoxp-", "xoxa-", "xoxs-", "AKIA", "eyJ"];
const SECRET_KEYS: [&str; 6] = ["token", "password", "secret", "api_key", "apikey", "authorization"];

fn looks_like_token(word: &str) -> bool {
    if let Some(p) = TOKEN_PREFIXES.iter().find(|p| word.starts_with(*p)) {
        return word.len() >= p.len() + 10;
    }
    if word.chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let letters = word.chars().filter(char::is_ascii_alphabetic).count();
    word.len() >= 32 && digits >= 4 && letters >= 4
}

#[derive(Clone, Copy, PartialEq)]
enum Secret {
    None,
    Key,
    Armed,
}

/// Hides long token-like words, and the value after `token=`, `password: ` or `Bearer `.
fn scrub_tokens(text: &str, found: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let mut state = Secret::None;
    let flush = |word: &mut String, out: &mut String, state: &mut Secret, found: &mut Vec<String>| {
        if word.is_empty() {
            return;
        }
        let lower = word.to_ascii_lowercase();
        if *state == Secret::Armed || looks_like_token(word) {
            out.push_str("<token>");
            found.push(word.clone());
            *state = Secret::None;
        } else {
            out.push_str(word);
            *state = if lower == "bearer" {
                Secret::Armed
            } else if SECRET_KEYS.iter().any(|k| lower.ends_with(k)) {
                Secret::Key
            } else {
                Secret::None
            };
        }
        word.clear();
    };
    for c in text.chars() {
        if is_token_char(c) {
            word.push(c);
            continue;
        }
        flush(&mut word, &mut out, &mut state, found);
        state = match (state, c) {
            (Secret::Key | Secret::Armed, '=' | ':') => Secret::Armed,
            (s, ' ' | '"' | '\'') => s,
            _ => Secret::None,
        };
        out.push(c);
    }
    flush(&mut word, &mut out, &mut state, found);
    out
}

fn scrub_repo(text: &str, name: &str, found: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + name.len()..].chars().next();
        let whole = !before.is_some_and(is_word) && !after.is_some_and(|c| is_word(c) && c != '.');
        out.push_str(&rest[..at]);
        if whole {
            out.push_str("<repo>");
            found.push(name.to_string());
        } else {
            out.push_str(name);
        }
        rest = &rest[at + name.len()..];
    }
    out.push_str(rest);
    out
}

/// Removes the home folder, repository names, emails and tokens, noting each in `found`.
pub fn scrub(text: &str, home: Option<&str>, repos: &[String], found: &mut Found) -> String {
    let mut out = match home.map(|h| h.trim_end_matches('/')).filter(|h| h.len() > 1) {
        Some(home) => scrub_home(text, home, &mut found.paths),
        None => text.to_string(),
    };
    out = scrub_emails(&out, &mut found.emails);
    out = scrub_tokens(&out, &mut found.tokens);
    let mut names: Vec<&String> = repos.iter().filter(|n| n.chars().count() >= 3).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names.dedup();
    for name in names {
        out = scrub_repo(&out, name, &mut found.repos);
    }
    out
}

fn source_label(s: CrashSource) -> &'static str {
    match s {
        CrashSource::Daemon => "background service",
        CrashSource::App => "window",
        CrashSource::Shell => "app shell",
    }
}

fn kind_label(k: CrashKind) -> &'static str {
    match k {
        CrashKind::Panic => "Crash",
        CrashKind::Error => "Error",
        CrashKind::Hang => "Hang",
    }
}

fn body_of(record: &CrashRecord, message: &str, details: &str) -> String {
    let mut body = format!("**{}** in the {}\n\n", kind_label(record.kind), source_label(record.source));
    if !record.version.is_empty() {
        body.push_str(&format!("- Threadline {}\n", record.version));
    }
    if !record.os.is_empty() {
        body.push_str(&format!("- {}\n", record.os));
    }
    body.push_str(&format!("\n### Message\n\n```\n{}\n```\n", message.trim_end()));
    if !details.trim().is_empty() {
        body.push_str(&format!("\n### Trace\n\n```\n{}\n```\n", details.trim_end()));
    }
    body.push_str("\n_Scrubbed by Threadline: home folder, repository names, emails and tokens removed._\n");
    body
}

pub fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn issue_url(title: &str, record: &CrashRecord, message: &str, details: &str) -> String {
    let mut lines: Vec<&str> = details.lines().collect();
    loop {
        let trace = lines.join("\n");
        let cut = if lines.len() < details.lines().count() { format!("{trace}\n…") } else { trace };
        let url = format!("{ISSUES_NEW}?title={}&body={}", percent_encode(title), percent_encode(&body_of(record, message, &cut)));
        if url.len() <= MAX_URL || lines.is_empty() {
            return url;
        }
        lines.truncate(lines.len() * 3 / 4);
    }
}

fn first_line(text: &str, max: usize) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    if line.chars().count() <= max {
        return line.to_string();
    }
    let cut: String = line.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

pub fn report(id: &str, record: &CrashRecord, home: Option<&str>, repos: &[String], can_send: bool) -> CrashReport {
    let mut found = Found::default();
    let message = scrub(&record.message, home, repos, &mut found);
    let details = scrub(&record.details, home, repos, &mut found);
    let removed = found.counts();
    let mut contains = vec![CrashPart::Message];
    if !details.trim().is_empty() {
        contains.push(CrashPart::Trace);
    }
    if !record.version.is_empty() {
        contains.push(CrashPart::Version);
    }
    if !record.os.is_empty() {
        contains.push(CrashPart::System);
    }
    let summary = first_line(&message, 80);
    let title = format!("{}: {summary}", kind_label(record.kind));
    CrashReport {
        id: id.to_string(),
        source: record.source,
        kind: record.kind,
        at_ms: record.at_ms,
        body: body_of(record, &message, &details),
        issue_url: can_send.then(|| issue_url(&title, record, &message, &details)),
        title,
        summary,
        contains,
        removed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrubbed(text: &str) -> (String, Scrubbed) {
        let mut found = Found::default();
        let out = scrub(text, Some("/Users/kim"), &["my-shop".into(), "ab".into()], &mut found);
        (out, found.counts())
    }

    #[test]
    fn removes_home_paths_and_repo_names() {
        let (out, r) = scrubbed("open /Users/kim/code/my-shop/src/a.rs failed; my-shop-api stays; ab stays");
        assert_eq!(out, "open ~/code/<repo>/src/a.rs failed; my-shop-api stays; ab stays");
        assert_eq!((r.paths, r.repos), (1, 1));
    }

    #[test]
    fn removes_emails_and_tokens() {
        let (out, r) = scrubbed("from kim.dev+x@example.co.kr: token=abc123 ghp_ABCDEFGHIJKLMNOP1234 Bearer xyz, again kim.dev+x@example.co.kr");
        assert_eq!(out, "from <email>: token=<token> <token> Bearer <token>, again <email>");
        assert_eq!((r.emails, r.tokens), (1, 3), "the same email counts once");
    }

    #[test]
    fn keeps_ordinary_text() {
        let (out, _) = scrubbed("invalid token for this user");
        assert_eq!(out, "invalid token for this user");
        let (out, r) = scrubbed("panicked at crates/tl-daemon/src/main.rs:12:5 @ step 3");
        assert_eq!(out, "panicked at crates/tl-daemon/src/main.rs:12:5 @ step 3");
        assert_eq!(r, Scrubbed::default());
    }

    #[test]
    fn keeps_commit_and_build_hashes_but_hides_real_token_shapes() {
        let trace = "at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/std/src/rt.rs:12 sha256 9F86D081884C7D659A2FEAA0C55AD015A3BF4F1B2B0B822CD15D6C15B0F00A08";
        let (out, r) = scrubbed(trace);
        assert_eq!(out, trace, "hex hashes are not secrets");
        assert_eq!(r.tokens, 0);
        let (out, r) = scrubbed("ghp_ABCDEFGHIJKLMNOP1234 sk-ant-api03-aB3dE5gH7jK9mN1pQ3 xoxb-1234567890-abcdefghij eyJhbGciOiJIUzI1NiJ9abc sQ8vK2pX9mL4nR7tW1yZ3bC6dF0gH5jA api_key=0123456789abcdef");
        assert_eq!(out, "<token> <token> <token> <token> <token> api_key=<token>");
        assert_eq!(r.tokens, 6);
    }

    #[test]
    fn honours_do_not_track() {
        assert!(do_not_track(Some("1")));
        assert!(do_not_track(Some("true")));
        assert!(!do_not_track(Some("0")));
        assert!(!do_not_track(Some("")));
        assert!(!do_not_track(None));
    }

    #[test]
    fn builds_a_scrubbed_issue_link_that_fits() {
        let record = CrashRecord {
            source: CrashSource::App,
            kind: CrashKind::Error,
            at_ms: 1,
            version: "0.1.0".into(),
            os: "macos aarch64".into(),
            message: "Cannot read /Users/kim/x\nsecond".into(),
            details: "at frame\n".repeat(3000),
        };
        let r = report("1-app", &record, Some("/Users/kim"), &[], true);
        assert_eq!(r.title, "Error: Cannot read ~/x");
        assert_eq!(r.contains, vec![CrashPart::Message, CrashPart::Trace, CrashPart::Version, CrashPart::System]);
        let url = r.issue_url.expect("can send");
        assert!(url.starts_with("https://github.com/GangEunzzang/threadline/issues/new?title=Error%3A%20Cannot"));
        assert!(url.len() <= MAX_URL);
        assert!(!url.contains("kim"));
        assert!(report("1-app", &record, None, &[], false).issue_url.is_none());
    }
}
