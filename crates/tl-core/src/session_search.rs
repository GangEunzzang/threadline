use crate::session::TurnRole;
use crate::FeatureId;
use serde::{Deserialize, Serialize};

pub const DEFAULT_LIMIT: u32 = 20;
pub const MAX_LIMIT: u32 = 50;
/// Messages shown under one session; the rest are a count.
pub const SNIPPETS_PER_SESSION: usize = 3;
const SNIPPET_CHARS: usize = 160;
const LEAD_CHARS: usize = 48;

/// What to look for in every indexed agent session.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionSearchQuery {
    pub query: String,
    /// Repositories to search; empty means every repository opened lately.
    #[serde(default)]
    pub repos: Vec<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub agent: Option<String>,
    /// Only what you asked (`user`), what the agent said (`agent`) or its tool calls (`tool`).
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub role: Option<TurnRole>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub from_ms: Option<i64>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub to_ms: Option<i64>,
    /// `next` of the page before.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cursor: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SnippetPart {
    pub text: String,
    /// Part of what was searched for.
    pub hit: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MessageHit {
    /// The message's place in the session, counted from 0 over what was asked, said and called.
    pub n: u32,
    pub role: TurnRole,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub at_ms: Option<i64>,
    pub parts: Vec<SnippetPart>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionHit {
    pub repo: String,
    pub repo_name: String,
    pub agent: String,
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub branch: Option<String>,
    pub origin: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
    /// Messages in the session that match.
    pub matches: u32,
    /// The first few of them, in the order they were said.
    pub messages: Vec<MessageHit>,
    /// The feature whose chat this session is.
    pub feature: Option<FeatureId>,
    pub feature_title: Option<String>,
    /// The collected thread it belongs to (WS-21).
    pub thread: Option<String>,
    /// Set when a tool started the session for its own purposes rather than a person.
    #[serde(default)]
    pub system: Option<crate::system_text::SystemRun>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct IndexProgress {
    pub done: u32,
    pub total: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionSearchPage {
    pub hits: Vec<SessionHit>,
    /// Pass as `cursor` for the next page; none on the last one.
    pub next: Option<String>,
    /// Sessions in the index for the repositories asked.
    pub sessions: u32,
    /// Set while session files are still being read into the index; results may be missing some.
    pub indexing: Option<IndexProgress>,
}

/// Each run of a feature forks its chat into a new session file that repeats what came before, so one conversation would show
/// once per run. Keeps the newest session of each feature, in the place of the first, under the feature's title.
pub fn fold_feature_sessions(hits: Vec<SessionHit>) -> Vec<SessionHit> {
    let mut out: Vec<SessionHit> = Vec::new();
    for mut hit in hits {
        let Some(feature) = hit.feature.clone() else {
            out.push(hit);
            continue;
        };
        if let Some(title) = hit.feature_title.as_ref().filter(|t| !t.trim().is_empty()) {
            hit.title = title.clone();
        }
        match out.iter_mut().find(|h| h.repo == hit.repo && h.feature.as_ref() == Some(&feature)) {
            Some(kept) => {
                if hit.updated_ms > kept.updated_ms {
                    hit.started_ms = hit.started_ms.min(kept.started_ms);
                    *kept = hit;
                } else {
                    kept.started_ms = kept.started_ms.min(hit.started_ms);
                }
            }
            None => out.push(hit),
        }
    }
    out
}

/// A session file as an agent saved it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionFile {
    pub agent: String,
    pub path: String,
    pub size: u64,
    pub mtime_ms: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IndexedTurn {
    pub role: TurnRole,
    pub text: String,
    pub at_ms: Option<i64>,
}

/// What reading a session file from `from` to its end gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionChunk {
    pub id: Option<String>,
    pub title: Option<String>,
    /// The first thing asked, a title when the agent wrote none.
    pub first: Option<String>,
    pub cwd: Option<String>,
    pub origin: Option<String>,
    pub branch: Option<String>,
    pub started_ms: Option<i64>,
    pub updated_ms: Option<i64>,
    pub turns: Vec<IndexedTurn>,
    /// The byte after the last whole line read.
    pub end: u64,
}

/// How far a session file is in the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileState {
    pub size: u64,
    pub mtime_ms: i64,
    pub offset: u64,
}

pub fn role_key(role: TurnRole) -> &'static str {
    match role {
        TurnRole::User => "user",
        TurnRole::Agent => "agent",
        TurnRole::Tool => "tool",
    }
}

pub fn role_from(key: &str) -> Option<TurnRole> {
    match key {
        "user" | "me" | "asked" => Some(TurnRole::User),
        "agent" | "assistant" | "said" => Some(TurnRole::Agent),
        "tool" | "tools" => Some(TurnRole::Tool),
        _ => None,
    }
}

/// The words and "quoted phrases" of a query, lowercased, each of which a message must contain.
pub fn terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = query.trim();
    while !rest.is_empty() {
        let term = if let Some(after) = rest.strip_prefix('"') {
            let end = after.find('"').unwrap_or(after.len());
            let t = &after[..end];
            rest = after.get(end + 1..).unwrap_or("").trim_start();
            t
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let t = &rest[..end];
            rest = rest[end..].trim_start();
            t
        };
        let term = term.trim().to_lowercase();
        if !term.is_empty() && !out.contains(&term) {
            out.push(term);
        }
    }
    out
}

/// The trigram index answers terms of three characters or more; shorter ones are checked against the text itself.
pub fn indexable(term: &str) -> bool {
    term.chars().count() >= 3
}

/// The full-text query for the terms the index can answer; none when every term is too short for it.
pub fn fts_query(terms: &[String]) -> Option<String> {
    let parts: Vec<String> = terms.iter().filter(|t| indexable(t)).map(|t| format!("\"{}\"", t.replace('"', "\"\""))).collect();
    (!parts.is_empty()).then(|| parts.join(" AND "))
}

fn find_ci(lower: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || lower.len() < needle.len() {
        return None;
    }
    (from..=lower.len() - needle.len()).find(|&i| lower[i..i + needle.len()] == *needle)
}

/// The stretch of `text` around the first match, cut at about 160 characters, with every match marked.
pub fn snippet(text: &str, terms: &[String]) -> Vec<SnippetPart> {
    let flat: Vec<char> = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
    let lower: Vec<char> = flat.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let needles: Vec<Vec<char>> = terms.iter().map(|t| t.chars().collect()).collect();
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for n in &needles {
        let mut from = 0;
        while let Some(at) = find_ci(&lower, n, from) {
            marks.push((at, at + n.len()));
            from = at + n.len();
        }
    }
    marks.sort();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (a, b) in marks {
        match merged.last_mut() {
            Some(last) if a <= last.1 || (a == last.1 + 1 && flat[last.1] == ' ') => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    let first = merged.first().map_or(0, |m| m.0);
    let mut start = first.saturating_sub(LEAD_CHARS);
    if start > 0 {
        start = (start..first).find(|&i| flat[i] == ' ').map_or(start, |i| i + 1);
    }
    let end = (start + SNIPPET_CHARS).min(flat.len());
    let mut parts: Vec<SnippetPart> = Vec::new();
    let mut push = |text: String, hit: bool| {
        if !text.is_empty() {
            parts.push(SnippetPart { text, hit });
        }
    };
    let mut at = start;
    let lead = if start > 0 { "…" } else { "" };
    let mut pending = String::from(lead);
    for (a, b) in merged.into_iter().filter(|m| m.0 < end && m.1 > start) {
        let (a, b) = (a.max(start), b.min(end));
        pending.extend(&flat[at..a]);
        push(std::mem::take(&mut pending), false);
        push(flat[a..b].iter().collect(), true);
        at = b;
    }
    pending.extend(&flat[at..end]);
    if end < flat.len() {
        pending.push('…');
    }
    push(pending, false);
    parts
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// A point in time as people type it: `7d`, `12h`, `2w` back from now, or a `YYYY-MM-DD` day (UTC).
pub fn parse_when(text: &str, now_ms: i64) -> Option<i64> {
    let text = text.trim();
    if let Some((n, unit)) = text.char_indices().last().map(|(i, c)| (&text[..i], c)).filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
        let n: i64 = n.parse().ok()?;
        let each = match unit {
            'h' => 3_600_000,
            'd' => 86_400_000,
            'w' => 7 * 86_400_000,
            _ => return None,
        };
        return Some(now_ms - n * each);
    }
    let mut parts = text.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    (parts.next().is_none() && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days_from_civil(y, m, d) * 86_400_000)
}

/// The agent as the index names it, from what people type.
pub fn agent_key(name: &str) -> String {
    match name.trim().to_lowercase().as_str() {
        "claude" | "claude-code" | "claude_code" => "claude_code".into(),
        other => other.to_string(),
    }
}

pub fn encode_cursor(offset: u32) -> String {
    format!("o{offset}")
}

pub fn decode_cursor(cursor: Option<&str>) -> u32 {
    cursor.and_then(|c| c.strip_prefix('o')).and_then(|n| n.parse().ok()).unwrap_or(0)
}

pub fn page_limit(limit: Option<u32>) -> u32 {
    limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
}

fn day(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn agent_name(agent: &str) -> &str {
    match agent {
        "claude_code" => "Claude Code",
        "codex" => "Codex",
        other => other,
    }
}

/// The page as a few lines per session: enough for a person in a terminal or an agent to pick one.
pub fn compact(page: &SessionSearchPage) -> String {
    let mut out = String::new();
    for h in &page.hits {
        let title = if h.title.trim().is_empty() { "Untitled session" } else { h.title.trim() };
        let mut head = format!("{} · {} · {} · {}", h.repo_name, agent_name(&h.agent), day(h.updated_ms), title);
        if let Some(f) = &h.feature {
            head.push_str(&format!(" · {f}"));
        } else if let Some(t) = &h.thread {
            head.push_str(&format!(" · {t}"));
        }
        out.push_str(&format!("{head}\n  session {}:{} · {} matching\n", h.agent, h.id, h.matches));
        for m in &h.messages {
            let who = match m.role {
                TurnRole::User => "you",
                TurnRole::Agent => "agent",
                TurnRole::Tool => "tool",
            };
            let text: String = m.parts.iter().map(|p| if p.hit { format!("[{}]", p.text) } else { p.text.clone() }).collect();
            out.push_str(&format!("  #{} {who}: {text}\n", m.n));
        }
    }
    if page.hits.is_empty() {
        out.push_str("No session mentions that.\n");
    }
    if let Some(p) = page.indexing {
        out.push_str(&format!("Still reading sessions into the index ({} of {}); search again for the rest.\n", p.done, p.total));
    }
    if let Some(next) = &page.next {
        out.push_str(&format!("More: cursor {next}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn splits_words_and_quoted_phrases() {
        assert_eq!(terms("  Free  shipping "), words(&["free", "shipping"]));
        assert_eq!(terms("\"free shipping\" coupon"), words(&["free shipping", "coupon"]));
        assert_eq!(terms("coupon Coupon"), words(&["coupon"]));
        assert_eq!(terms("\"unclosed phrase"), words(&["unclosed phrase"]));
        assert!(terms("   ").is_empty());
    }

    #[test]
    fn short_terms_stay_out_of_the_full_text_query() {
        assert_eq!(fts_query(&words(&["free shipping", "pr", "say \"hi\""])).as_deref(), Some("\"free shipping\" AND \"say \"\"hi\"\"\""));
        assert_eq!(fts_query(&words(&["pr", "ok"])), None);
        assert!(indexable("쿠폰함"));
        assert!(!indexable("쿠폰"));
    }

    #[test]
    fn marks_every_match_and_trims_around_the_first() {
        let long = format!("{} The coupon stacks with Free Shipping now. {}", "intro ".repeat(30), "tail ".repeat(60));
        let parts = snippet(&long, &words(&["free shipping", "coupon"]));
        let hits: Vec<&str> = parts.iter().filter(|p| p.hit).map(|p| p.text.as_str()).collect();
        assert_eq!(hits, ["coupon", "Free Shipping"]);
        assert!(parts.first().is_some_and(|p| p.text.starts_with('…')));
        assert!(parts.last().is_some_and(|p| p.text.ends_with('…')));
        let shown: usize = parts.iter().map(|p| p.text.chars().count()).sum();
        assert!(shown <= SNIPPET_CHARS + 2, "{shown}");
    }

    #[test]
    fn a_snippet_with_no_match_is_the_start_of_the_text() {
        let parts = snippet("line one\nline two", &words(&["absent"]));
        assert_eq!(parts, vec![SnippetPart { text: "line one line two".into(), hit: false }]);
    }

    #[test]
    fn overlapping_matches_merge() {
        let parts = snippet("checkout", &words(&["check", "eckout"]));
        assert_eq!(parts, vec![SnippetPart { text: "checkout".into(), hit: true }]);
    }

    #[test]
    fn reads_times_as_people_type_them() {
        let now = 1_797_000_000_000;
        assert_eq!(parse_when("7d", now), Some(now - 7 * 86_400_000));
        assert_eq!(parse_when("12h", now), Some(now - 12 * 3_600_000));
        assert_eq!(parse_when("2w", now), Some(now - 14 * 86_400_000));
        assert_eq!(parse_when("1970-01-02", now), Some(86_400_000));
        assert_eq!(parse_when("2026-12-11", now).map(day).as_deref(), Some("2026-12-11"));
        assert_eq!(parse_when("yesterday", now), None);
        assert_eq!(parse_when("2026-13-01", now), None);
        assert_eq!(agent_key("Claude"), "claude_code");
        assert_eq!(agent_key("codex"), "codex");
    }

    #[test]
    fn cursors_round_trip_and_bad_ones_start_over() {
        assert_eq!(decode_cursor(Some(&encode_cursor(40))), 40);
        assert_eq!(decode_cursor(Some("nonsense")), 0);
        assert_eq!(decode_cursor(None), 0);
        assert_eq!(page_limit(Some(500)), MAX_LIMIT);
        assert_eq!(page_limit(None), DEFAULT_LIMIT);
    }

    #[test]
    fn a_feature_chat_forked_by_each_run_is_one_result() {
        let hit = |id: &str, feature: Option<u32>, updated_ms: i64, repo: &str| SessionHit {
            repo: repo.into(),
            repo_name: "shop".into(),
            agent: "claude_code".into(),
            id: id.into(),
            title: format!("Draft the spec for {id}"),
            cwd: repo.into(),
            branch: None,
            origin: "cli".into(),
            started_ms: updated_ms - 10,
            updated_ms,
            matches: 1,
            messages: Vec::new(),
            feature: feature.map(FeatureId::from_number),
            feature_title: feature.map(|_| "Split the dependency module".to_string()),
            thread: None,
            system: None,
        };
        let folded = fold_feature_sessions(vec![hit("spec", Some(1), 100, "/r/shop"), hit("loose", None, 90, "/r/shop"), hit("build", Some(1), 300, "/r/shop"), hit("checks", Some(1), 200, "/r/shop"), hit("other", Some(1), 50, "/r/api")]);
        assert_eq!(folded.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["build", "loose", "other"], "the newest run stands for the feature, where the first was");
        assert_eq!(folded[0].title, "Split the dependency module", "named for the feature, not the prompt Threadline sent");
        assert_eq!((folded[0].started_ms, folded[0].updated_ms), (90, 300));
        assert_eq!(folded[1].title, "Draft the spec for loose");
    }

    #[test]
    fn compact_output_is_a_few_lines_per_session() {
        let page = SessionSearchPage {
            hits: vec![SessionHit {
                repo: "/r/shop".into(),
                repo_name: "shop".into(),
                agent: "claude_code".into(),
                id: "abc".into(),
                title: "Stack coupons".into(),
                cwd: "/r/shop".into(),
                branch: None,
                origin: "cli".into(),
                started_ms: 0,
                updated_ms: 1_797_000_000_000,
                matches: 4,
                messages: vec![MessageHit { n: 2, role: TurnRole::Agent, at_ms: None, parts: snippet("Free shipping now stacks.", &words(&["free shipping"])) }],
                feature: Some(FeatureId::from_number(3)),
                feature_title: None,
                thread: None,
            system: None,
                system: None,
            }],
            next: Some(encode_cursor(20)),
            sessions: 9,
            indexing: None,
        };
        let text = compact(&page);
        assert_eq!(text, "shop · Claude Code · 2026-12-11 · Stack coupons · FEAT-3\n  session claude_code:abc · 4 matching\n  #2 agent: [Free shipping] now stacks.\nMore: cursor o20\n");
    }
}
