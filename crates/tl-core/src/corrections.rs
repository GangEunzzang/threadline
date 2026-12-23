//! Corrections people keep giving agents, grouped by what they are about, and where a rule for them would go.

use crate::rules::{FindingLine, RuleLayer};
use serde::{Deserialize, Serialize};

const WEEK_MS: i64 = 7 * 86_400_000;
pub const WEEKS: usize = 6;
/// Longer messages are briefs and specs, not corrections.
const MAX_CHARS: usize = 600;
const QUOTES: usize = 3;

/// Something a person said to an agent.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub at_ms: i64,
    pub text: String,
    /// The session or feature it was said in.
    pub session: String,
    pub from: String,
    /// `feature:FEAT-3` or `thread:<id>`.
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Quote {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub text: String,
    pub from: String,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DiffLine {
    pub added: bool,
    pub text: String,
}

/// A rule line to add to a rule file, shown as a diff.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleProposal {
    pub layer: RuleLayer,
    pub file: String,
    /// The file is new.
    pub create: bool,
    pub line: String,
    pub diff: Vec<DiffLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CorrectionCluster {
    pub id: String,
    /// The rule it amounts to, in a few words.
    pub label: String,
    pub count: u32,
    pub sessions: u32,
    /// The newest few, newest first.
    pub quotes: Vec<Quote>,
    /// Corrections per week, oldest first; the last is this week.
    pub weeks: Vec<u32>,
    /// The rule that already says this, when one does.
    pub rule: Option<FindingLine>,
    pub proposal: Option<RuleProposal>,
    /// The label was written by an agent.
    pub named: bool,
}

const STRONG: &[&str] = &[
    "i said", "i told you", "i already told", "i asked you", "how many times", "don't", "dont ", "do not", "never ", "you forgot", "you keep", "why did you", "why do you keep", "not again", "하지 마", "하지마", "하지 말", "말라고", "말랬", "했잖", "왜 또", "몇 번", "몇번", "말했잖", "쓰지 마", "넣지 마", "달지 마", "금지", "절대",
];
const WEAK: &[&str] = &["again", "wrong", "instead", "stop", "still", "already", "shouldn't", "should not", "not what", "undo", "revert", "다시", "또 ", "아니라", "아니고", "제발", "되돌려", "왜 "];

const GENERIC: &[&str] = &[
    "please", "again", "said", "told", "don", "dont", "t", "do", "not", "never", "stop", "you", "i", "me", "my", "we", "it", "its", "this", "that", "these", "those", "the", "a", "an", "to", "of", "in", "on", "for", "and", "or", "is", "are", "be", "with", "as", "at", "by", "from", "all", "any", "every", "your", "when", "before", "after", "add", "added", "adding", "use", "using", "make", "change", "file", "files", "code", "thing", "things", "just", "also", "more", "keep", "why", "did", "still", "already", "time", "times", "how", "many", "anymore", "now", "like", "one", "can", "will", "should", "would", "want", "wrong", "instead", "what", "there", "here", "write", "put", "asked", "forgot", "again", "again.", "anything", "ever", "does", "doing", "done", "make", "everywhere", "no", "yes", "ok", "okay", "but", "so", "if", "was", "were", "have", "has", "had", "get", "got",
    "다시", "제발", "그거", "이거", "저거", "왜", "또", "진짜", "그냥", "하지", "말라고", "했잖아", "몇", "번", "절대", "금지", "말고", "아니라", "아니고", "좀", "하라고", "말했잖아", "말라", "했잖", "말했잖", "하라", "말랬", "몇번", "봐", "봐라",
];
const PARTICLES: &[&str] = &["에서는", "에서", "에는", "으로", "에게", "까지", "부터", "은", "는", "이", "가", "을", "를", "에", "의", "로", "와", "과", "도", "만"];
const ENDINGS: &[&str] = &["하지", "지", "고", "게", "면", "서", "요", "다", "라", "냐", "어", "아"];

/// The words a correction is about: no markers, no filler, Korean particles and endings dropped.
pub fn terms(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()) {
        if GENERIC.contains(&w) {
            continue;
        }
        let mut w = w.to_string();
        if w.is_ascii() {
            for suffix in ["ing", "es", "s"] {
                if w.len() > suffix.len() + 3 && w.ends_with(suffix) && !w.ends_with("ss") {
                    w.truncate(w.len() - suffix.len());
                    break;
                }
            }
            w = undouble(&w);
            if w.len() < 3 {
                continue;
            }
        } else {
            for p in PARTICLES.iter().chain(ENDINGS) {
                if w.chars().count() > p.chars().count() + 1 && w.ends_with(p) {
                    w.truncate(w.len() - p.len());
                    break;
                }
            }
            if w.chars().count() < 2 {
                continue;
            }
        }
        if !GENERIC.contains(&w.as_str()) && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// `committ` → `commit`, `stopp` → `stop`: what is left of a doubled consonant once `-ing` is gone.
fn undouble(w: &str) -> String {
    let b = w.as_bytes();
    if b.len() > 3 && b[b.len() - 1] == b[b.len() - 2] && b"tpnmg".contains(&b[b.len() - 1]) { w[..w.len() - 1].to_string() } else { w.to_string() }
}

fn score(lower: &str) -> (u8, bool) {
    let strong = STRONG.iter().filter(|m| lower.contains(*m)).count() as u8;
    let weak = WEAK.iter().filter(|m| lower.contains(*m)).count() as u8;
    (strong * 2 + weak, strong > 0)
}

fn sentences(text: &str) -> Vec<&str> {
    text.split(['\n', '.', '!', '?', '。']).map(str::trim).filter(|s| !s.is_empty()).collect()
}

/// The sentence that corrects the agent, when the message is a correction.
pub fn correction(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_CHARS || text.starts_with('/') {
        return None;
    }
    let lower = text.to_lowercase();
    if score(&lower).0 < 2 {
        return None;
    }
    let all = sentences(text);
    let pick = all
        .iter()
        .map(|s| (score(&s.to_lowercase()), *s))
        .filter(|((_, _), s)| !terms(s).is_empty())
        .max_by_key(|((n, strong), _)| (*strong, *n))
        .map(|(_, s)| s)
        .or_else(|| all.first().copied())?;
    Some(pick.to_string())
}

fn overlap(a: &[String], b: &[String]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.iter().filter(|w| b.contains(w)).count() as f32;
    shared / a.len().min(b.len()) as f32
}

struct Member<'a> {
    said: &'a Said,
    gist: String,
    terms: Vec<String>,
}

/// A rule line made from what was said.
pub fn rule_line(gist: &str) -> String {
    let mut s = gist.trim().trim_end_matches(['!', '?', '.', '~', ' ']).to_string();
    let lower = s.to_lowercase();
    for lead in ["i said ", "i told you ", "i already told you ", "i asked you ", "please ", "again, ", "again ", "제발 ", "다시 ", "왜 또 ", "또 "] {
        if lower.starts_with(lead) {
            s = s[lead.len()..].trim_start_matches([',', ' ']).to_string();
            break;
        }
    }
    let lower = s.to_lowercase();
    for lead in ["why did you ", "why do you keep ", "why are you "] {
        if let Some(rest) = lower.strip_prefix(lead) {
            s = format!("don't {}", rest.trim());
            break;
        }
    }
    if let Some(rest) = s.to_lowercase().strip_prefix("stop ") {
        let rest = rest.trim();
        let verb = rest.split_whitespace().next().unwrap_or("");
        let base = verb.strip_suffix("ing").map(undouble).unwrap_or_else(|| verb.to_string());
        s = format!("don't {base}{}", &rest[verb.len()..]);
    }
    for tail in [" again", " anymore", " please", " ever again", " 다시", " 제발"] {
        if s.to_lowercase().ends_with(tail) {
            s.truncate(s.len() - tail.len());
        }
    }
    let s = s.trim().trim_end_matches([',', ';']).to_string();
    let mut chars = s.chars();
    let first = chars.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    let body = format!("{first}{}", chars.as_str());
    if body.ends_with(['.', '다', '요']) { body } else { format!("{body}.") }
}

/// The rule line that reads best: one that gives an order, shortest first.
fn best_line<'a>(gists: impl Iterator<Item = &'a str>) -> String {
    let lines: Vec<String> = gists.map(rule_line).collect();
    let orders = ["don't", "do not", "never", "always", "only", "use ", "keep "];
    let ordering = |l: &String| orders.iter().any(|o| l.to_lowercase().starts_with(o)) || l.contains("하지 마") || l.contains("금지");
    lines.iter().filter(|l| ordering(l)).min_by_key(|l| l.chars().count()).or_else(|| lines.iter().min_by_key(|l| l.chars().count())).cloned().unwrap_or_default()
}

fn hash(text: &str) -> String {
    let h = crate::doc_index::text_hash(text);
    format!("c{}", &h[..h.floor_char_boundary(10)])
}

/// Corrections said more than once about the same thing, most repeated first.
pub fn clusters(said: &[Said], now_ms: i64, rules: &[FindingLine], names: &std::collections::BTreeMap<String, String>) -> Vec<CorrectionCluster> {
    let mut members: Vec<Member> = said
        .iter()
        .filter_map(|s| {
            let gist = correction(&s.text)?;
            let terms = terms(&gist);
            (!terms.is_empty()).then_some(Member { said: s, gist, terms })
        })
        .collect();
    members.sort_by_key(|m| m.said.at_ms);
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, m) in members.iter().enumerate() {
        let best = groups
            .iter()
            .enumerate()
            .map(|(g, idx)| (g, idx.iter().map(|j| overlap(&m.terms, &members[*j].terms)).fold(0.0f32, f32::max)))
            .filter(|(_, s)| *s >= 0.5)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((g, _)) => groups[g].push(i),
            None => groups.push(vec![i]),
        }
    }
    let rule_terms: Vec<(Vec<String>, &FindingLine)> = rules.iter().map(|r| (terms(&r.text), r)).collect();
    let mut out: Vec<CorrectionCluster> = groups
        .into_iter()
        .filter(|g| g.len() >= 2)
        .map(|g| {
            let first = &members[g[0]];
            let id = hash(&format!("{}\n{}", first.said.session, first.gist));
            let mut sessions: Vec<&str> = g.iter().map(|i| members[*i].said.session.as_str()).collect();
            sessions.sort();
            sessions.dedup();
            let mut weeks = vec![0u32; WEEKS];
            for i in &g {
                let age = (now_ms - members[*i].said.at_ms).max(0) / WEEK_MS;
                if (age as usize) < WEEKS {
                    weeks[WEEKS - 1 - age as usize] += 1;
                }
            }
            let quotes: Vec<Quote> = g.iter().rev().take(QUOTES).map(|i| {
                let m = &members[*i];
                Quote { at_ms: m.said.at_ms, text: m.gist.clone(), from: m.said.from.clone(), link: m.said.link.clone() }
            }).collect();
            let rule = rule_terms
                .iter()
                .filter_map(|(t, r)| {
                    let s = g.iter().map(|i| overlap(&members[*i].terms, t)).fold(0.0f32, f32::max);
                    (s >= 0.5).then_some((s, *r))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, r)| r.clone());
            let named = names.get(&id).cloned();
            CorrectionCluster { id: id.clone(), label: named.clone().unwrap_or_else(|| best_line(g.iter().map(|i| members[*i].gist.as_str()))), count: g.len() as u32, sessions: sessions.len() as u32, quotes, weeks, rule, proposal: None, named: named.is_some() }
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| b.quotes.first().map(|q| q.at_ms).cmp(&a.quotes.first().map(|q| q.at_ms))));
    out
}

fn list_item(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
        return Some(rest);
    }
    let (n, rest) = t.split_once(". ")?;
    (!n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit())).then_some(rest)
}

fn heading(line: &str) -> Option<&str> {
    let t = line.trim_start();
    t.starts_with('#').then(|| t.trim_start_matches('#').trim())
}

fn rules_heading(h: &str) -> bool {
    let l = h.to_lowercase();
    ["rule", "convention", "guideline", "don't", "do not", "never", "always", "규칙", "금지", "원칙", "컨벤션", "룰"].iter().any(|w| l.contains(w))
}

/// The file with `line` added as a list item: under a rules heading when there is one, else after the last list, else in a new section. Also the diff to show.
pub fn place_rule(text: Option<&str>, line: &str) -> (String, Vec<DiffLine>) {
    let Some(text) = text.filter(|t| !t.trim().is_empty()) else {
        let body = format!("# Agent rules\n\n- {line}\n");
        return (body.clone(), body.lines().map(|l| DiffLine { added: true, text: l.to_string() }).collect());
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut fence = false;
    let mut blocks: Vec<(usize, usize, bool)> = Vec::new();
    let mut under_rules = false;
    for (i, l) in lines.iter().enumerate() {
        if l.trim_start().starts_with("```") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if let Some(h) = heading(l) {
            under_rules = rules_heading(h);
            continue;
        }
        if list_item(l).is_some() && !l.starts_with([' ', '\t']) {
            match blocks.last_mut() {
                Some((_, end, _)) if lines[*end + 1..i].iter().all(|x| x.starts_with([' ', '\t']) && !x.trim().is_empty()) => *end = i,
                _ => blocks.push((i, i, under_rules)),
            }
        }
    }
    let pick = blocks.iter().find(|b| b.2).or_else(|| blocks.last()).copied();
    let (at, item) = match pick {
        Some((_, last, _)) => {
            let mut end = last;
            while end + 1 < lines.len() && lines[end + 1].starts_with([' ', '\t']) && !lines[end + 1].trim().is_empty() {
                end += 1;
            }
            let marker = lines[last].trim_start();
            let item = match marker.split_once(". ") {
                Some((n, _)) if n.chars().all(|c| c.is_ascii_digit()) => format!("{}. {line}", n.parse::<u32>().unwrap_or(0) + 1),
                _ => format!("{} {line}", &marker[..1]),
            };
            (end + 1, vec![item])
        }
        None => {
            let mut add = Vec::new();
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                add.push(String::new());
            }
            add.push("## Rules".into());
            add.push(String::new());
            add.push(format!("- {line}"));
            (lines.len(), add)
        }
    };
    let mut out: Vec<String> = lines[..at].iter().map(|l| l.to_string()).collect();
    out.extend(item.iter().cloned());
    out.extend(lines[at..].iter().map(|l| l.to_string()));
    let mut body = out.join("\n");
    if text.ends_with('\n') || at == lines.len() {
        body.push('\n');
    }
    let mut diff: Vec<DiffLine> = lines[at.saturating_sub(2)..at].iter().map(|l| DiffLine { added: false, text: l.to_string() }).collect();
    diff.extend(item.into_iter().map(|text| DiffLine { added: true, text }));
    diff.extend(lines.get(at).filter(|l| !l.trim().is_empty()).map(|l| DiffLine { added: false, text: l.to_string() }));
    (body, diff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const DAY: i64 = 86_400_000;
    const NOW: i64 = 100 * DAY;

    fn said(session: &str, days_ago: i64, text: &str) -> Said {
        Said { at_ms: NOW - days_ago * DAY, text: text.into(), session: session.into(), from: format!("session {session}"), link: None }
    }

    #[test]
    fn tells_corrections_from_requests() {
        assert!(correction("Don't add comments that explain what the code does.").is_some());
        assert!(correction("I said no comments. Again.").is_some());
        assert!(correction("주석 달지 마").is_some());
        assert!(correction("왜 또 main에 커밋했어?").is_some());
        assert!(correction("Add a bulk export of orders as CSV").is_none());
        assert!(correction("run the tests again").is_none(), "one weak word isn't a correction");
        assert!(correction(&format!("Don't {}", "spec text ".repeat(80))).is_none(), "long briefs aren't corrections");
        assert_eq!(correction("Looks good. But don't add comments to the router.").as_deref(), Some("But don't add comments to the router"));
    }

    #[test]
    fn groups_the_same_correction_in_other_words_and_languages() {
        let all = [
            said("s1", 20, "Don't add comments that explain what the code does."),
            said("s2", 9, "I said no comments again!"),
            said("s3", 2, "why did you add comments again?"),
            said("s3", 1, "Stop committing to main again."),
            said("s4", 0, "I told you never commit on main, use a branch"),
            said("s5", 0, "Add a CSV export"),
            said("k1", 3, "주석 달지 마"),
            said("k2", 1, "왜 또 주석을 달았어? 하지 말라고 했잖아"),
        ];
        let c = clusters(&all, NOW, &[], &BTreeMap::new());
        let comments = c.iter().find(|c| c.quotes.iter().any(|q| q.text.contains("comments"))).expect("comments group");
        assert_eq!((comments.count, comments.sessions), (3, 3));
        assert_eq!(comments.weeks, [0, 0, 0, 1, 1, 1]);
        assert_eq!(comments.label, "Don't add comments.");
        let main = c.iter().find(|c| c.label.to_lowercase().contains("main")).expect("main group");
        assert_eq!(main.count, 2);
        let korean = c.iter().find(|c| c.quotes.iter().any(|q| q.text.contains("주석"))).expect("korean group");
        assert_eq!(korean.count, 2);
        assert!(c.iter().all(|c| c.count >= 2), "a correction said once isn't a pattern yet");
    }

    #[test]
    fn links_a_group_to_the_rule_that_already_says_it() {
        let rules = [FindingLine { file: "AGENTS.md".into(), line: 4, text: "Keep code comments minimal".into() }, FindingLine { file: "AGENTS.md".into(), line: 5, text: "Run uv run pytest before a pull request".into() }];
        let all = [said("s1", 3, "Don't add comments everywhere"), said("s2", 1, "I said no comments!")];
        let c = clusters(&all, NOW, &rules, &BTreeMap::new());
        assert_eq!(c[0].rule.as_ref().map(|r| r.line), Some(4));
    }

    #[test]
    fn a_name_an_agent_wrote_replaces_the_label() {
        let all = [said("s1", 3, "Don't add comments everywhere"), said("s2", 1, "I said no comments!")];
        let id = clusters(&all, NOW, &[], &BTreeMap::new())[0].id.clone();
        let names = BTreeMap::from([(id, "Keep comments to why, never what".to_string())]);
        let c = clusters(&all, NOW, &[], &names);
        assert!(c[0].named && c[0].label == "Keep comments to why, never what");
    }

    #[test]
    fn rule_lines_read_as_instructions() {
        assert_eq!(rule_line("why did you add comments again?"), "Don't add comments.");
        assert_eq!(rule_line("Stop committing to main"), "Don't commit to main.");
        assert_eq!(rule_line("I said never use print in handlers!"), "Never use print in handlers.");
        assert_eq!(rule_line("주석 달지 마"), "주석 달지 마.");
    }

    #[test]
    fn a_rule_goes_under_the_rules_heading() {
        let text = "# Agent rules\n\nIntro.\n\n## Rules\n\n- Never write commit messages in Korean.\n- Run `uv run pytest` first.\n\n## Layout\n\n- app/ holds the code\n";
        let (out, diff) = place_rule(Some(text), "Don't add comments.");
        assert!(out.contains("- Run `uv run pytest` first.\n- Don't add comments.\n\n## Layout"), "{out}");
        assert_eq!(diff.iter().filter(|d| d.added).map(|d| d.text.as_str()).collect::<Vec<_>>(), ["- Don't add comments."]);
        assert_eq!(diff[0].text, "- Never write commit messages in Korean.");
    }

    #[test]
    fn numbered_lists_continue_their_numbers() {
        let (out, _) = place_rule(Some("## Rules\n\n1. **Layers** - router first\n2. Lookups\n"), "Don't add comments.");
        assert!(out.ends_with("2. Lookups\n3. Don't add comments.\n"), "{out}");
    }

    #[test]
    fn a_file_without_a_list_gets_a_section_and_a_missing_file_is_made() {
        let (out, _) = place_rule(Some("# Notes\n\nJust prose."), "Don't add comments.");
        assert_eq!(out, "# Notes\n\nJust prose.\n\n## Rules\n\n- Don't add comments.\n");
        let (made, diff) = place_rule(None, "Don't add comments.");
        assert_eq!(made, "# Agent rules\n\n- Don't add comments.\n");
        assert!(diff.iter().all(|d| d.added));
    }
}
