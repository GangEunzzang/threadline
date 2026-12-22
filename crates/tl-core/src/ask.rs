use serde::{Deserialize, Serialize};

/// Passages handed to the agent, and listed when there is none.
pub const SHOWN: usize = 8;
/// Candidates taken from the index before they are ranked.
pub const CANDIDATES: usize = 80;
const PER_FILE: usize = 3;
const DOC_CHARS: usize = 1_400;
const CODE_LINES: usize = 40;
const SNIPPET: usize = 320;
pub const MAX_FILES: usize = 6_000;
pub const MAX_FILE_BYTES: usize = 200 * 1024;
pub const NOT_FOUND: &str = "NOT_FOUND";

/// Where a passage comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AskSource {
    Doc,
    /// A generated reference page.
    Reference,
    Wiki,
    Rule,
    Decision,
    Code,
}

impl AskSource {
    pub fn key(self) -> &'static str {
        match self {
            AskSource::Doc => "doc",
            AskSource::Reference => "reference",
            AskSource::Wiki => "wiki",
            AskSource::Rule => "rule",
            AskSource::Decision => "decision",
            AskSource::Code => "code",
        }
    }

    pub fn parse(key: &str) -> Self {
        match key {
            "reference" => AskSource::Reference,
            "wiki" => AskSource::Wiki,
            "rule" => AskSource::Rule,
            "decision" => AskSource::Decision,
            "code" => AskSource::Code,
            _ => AskSource::Doc,
        }
    }

    fn weight(self) -> f64 {
        match self {
            AskSource::Doc | AskSource::Rule | AskSource::Decision => 1.0,
            AskSource::Wiki | AskSource::Reference => 0.9,
            AskSource::Code => 0.75,
        }
    }
}

/// A stretch of a doc or a source file, as it is indexed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    /// The doc's title, or the first symbol the code defines.
    pub title: String,
    /// The heading the text sits under, for docs.
    pub heading: Option<String>,
    pub start: u32,
    pub end: u32,
    pub text: String,
}

fn is_heading(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start();
    let level = t.chars().take_while(|c| *c == '#').count();
    ((1..=6).contains(&level) && t[level..].starts_with(' ')).then(|| (level, t[level..].trim()))
}

/// A doc cut at its headings, and at paragraphs where a section runs long. Front matter and generated markers are left out.
pub fn chunk_doc(title: &str, text: &str) -> Vec<Chunk> {
    let (_, body) = crate::docs::frontmatter(text);
    let skipped = (text.lines().count() - body.lines().count()) as u32;
    let mut out: Vec<Chunk> = Vec::new();
    let mut heading: Option<String> = None;
    let mut cur: Vec<&str> = Vec::new();
    let mut start = 0u32;
    let mut fence = false;
    let mut flush = |cur: &mut Vec<&str>, heading: &Option<String>, start: u32, end: u32| {
        let text = cur.join("\n").trim().to_string();
        if text.chars().any(char::is_alphanumeric) {
            out.push(Chunk { title: title.to_string(), heading: heading.clone(), start, end, text });
        }
        cur.clear();
    };
    let mut last = 0u32;
    for (i, line) in body.lines().enumerate() {
        let n = skipped + i as u32 + 1;
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        }
        if !fence && let Some((_, h)) = is_heading(line) {
            flush(&mut cur, &heading, start, last);
            heading = Some(h.to_string());
            start = n;
            cur.push(line);
            last = n;
            continue;
        }
        if t.starts_with("<!-- threadline:") {
            continue;
        }
        if !fence && t.is_empty() && cur.iter().map(|l| l.len() + 1).sum::<usize>() > DOC_CHARS {
            flush(&mut cur, &heading, start, last);
        }
        if cur.is_empty() {
            if t.is_empty() {
                continue;
            }
            start = n;
        }
        cur.push(line);
        if !t.is_empty() {
            last = n;
        }
    }
    flush(&mut cur, &heading, start, last);
    out
}

fn symbol(line: &str) -> Option<String> {
    let t = line.trim_start();
    for p in ["async def ", "def ", "class ", "pub fn ", "pub(crate) fn ", "fn ", "pub struct ", "struct ", "pub enum ", "enum ", "pub trait ", "trait ", "impl ", "export default function ", "export async function ", "export function ", "async function ", "function ", "export const ", "export class ", "interface ", "export interface ", "export type ", "func ", "public class ", "data class "] {
        if let Some(rest) = t.strip_prefix(p) {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    None
}

/// A source file cut into stretches of about forty lines, each starting at a definition where there is one.
pub fn chunk_code(text: &str) -> Vec<Chunk> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<Chunk> = Vec::new();
    let mut start = 0usize;
    while start < lines.len() {
        let mut end = (start + CODE_LINES).min(lines.len());
        if end < lines.len() {
            // Break at the next definition that starts at the margin, so one isn't cut in half when it is near.
            if let Some(at) = (end.saturating_sub(12)..(end + 12).min(lines.len())).find(|i| *i > start && !lines[*i].starts_with([' ', '\t', '}', ')']) && symbol(lines[*i]).is_some()) {
                end = at;
            }
        }
        let body = &lines[start..end];
        if body.iter().any(|l| l.chars().any(char::is_alphanumeric)) {
            out.push(Chunk { title: body.iter().find_map(|l| symbol(l)).unwrap_or_default(), heading: None, start: start as u32 + 1, end: end as u32, text: body.join("\n") });
        }
        start = end;
    }
    out
}

const STOP: &[&str] = &[
    "the", "a", "an", "is", "are", "was", "were", "be", "been", "do", "does", "did", "how", "what", "where", "when", "why", "which", "who", "can", "could", "should", "would", "will", "to", "of", "in", "on", "for", "and", "or", "with", "from", "by", "at", "it", "its", "this", "that", "these", "those", "i", "we", "you", "my", "our", "your", "there",
    "about", "into", "as", "if", "so", "not", "no", "yes", "get", "use", "used", "using", "have", "has", "had", "any", "all", "me", "us",
];

/// The words of a question worth looking for: lowercased, without filler, with the parts of identifiers added.
pub fn terms(question: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let add = |w: String, out: &mut Vec<String>| {
        if w.chars().count() >= 2 && !STOP.contains(&w.as_str()) && !out.contains(&w) {
            out.push(w);
        }
    };
    for raw in question.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-' || c == '/' || c == '.')) {
        let raw = raw.trim_matches(['.', '-', '/', '_']);
        if raw.is_empty() {
            continue;
        }
        add(raw.to_lowercase(), &mut out);
        let mut part = String::new();
        let mut parts: Vec<String> = Vec::new();
        let chars: Vec<char> = raw.chars().collect();
        for (i, c) in chars.iter().enumerate() {
            let boundary = matches!(c, '_' | '-' | '/' | '.') || (c.is_uppercase() && i > 0 && chars[i - 1].is_lowercase());
            if boundary && !part.is_empty() {
                parts.push(std::mem::take(&mut part));
            }
            if c.is_alphanumeric() {
                part.push(*c);
            }
        }
        if !part.is_empty() {
            parts.push(part);
        }
        if parts.len() > 1 {
            for p in parts {
                if p.chars().count() >= 3 {
                    add(p.to_lowercase(), &mut out);
                }
            }
        }
    }
    out.truncate(16);
    out
}

/// A file's passages as they go into the index.
#[derive(Clone, Debug, PartialEq)]
pub struct IndexedFile {
    pub path: String,
    pub hash: String,
    pub source: AskSource,
    pub chunks: Vec<Chunk>,
}

/// A passage the index found, before ranking.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub source: AskSource,
    pub path: String,
    pub chunk: Chunk,
    /// How well the full-text index says it fits; higher is better.
    pub fit: f64,
}

/// A passage shown to the agent and to the person, numbered for citing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AskPassage {
    pub n: u32,
    pub source: AskSource,
    pub path: String,
    pub title: String,
    pub heading: Option<String>,
    /// The heading's anchor on the Docs screen.
    pub anchor: Option<String>,
    pub start: u32,
    pub end: u32,
    /// The start of the passage, for a list.
    pub snippet: String,
    #[serde(skip)]
    pub text: String,
}

impl AskPassage {
    /// `path:start-end`, with the heading for docs.
    pub fn place(&self) -> String {
        match (&self.heading, self.source) {
            (Some(h), s) if s != AskSource::Code => format!("{}:{} · {h}", self.path, self.start),
            _ => format!("{}:{}-{}", self.path, self.start, self.end),
        }
    }
}

fn score(c: &Candidate, terms: &[String], best_fit: f64) -> f64 {
    let text = c.chunk.text.to_lowercase();
    let head = format!("{} {} {}", c.chunk.title, c.chunk.heading.as_deref().unwrap_or(""), c.path).to_lowercase();
    let hit = terms.iter().filter(|t| text.contains(t.as_str()) || head.contains(t.as_str())).count() as f64;
    let in_head = terms.iter().filter(|t| head.contains(t.as_str())).count() as f64;
    if hit == 0.0 {
        return 0.0;
    }
    let n = terms.len().max(1) as f64;
    let fit = if best_fit > 0.0 { c.fit / best_fit } else { 0.0 };
    (6.0 * hit / n + 2.0 * in_head / n + 2.0 * fit) * c.source.weight()
}

/// The best passages for the question's terms: those naming more of the terms first, then titles and headings that name them,
/// then the index's own fit; docs before code when they tie, and at most a few from one file.
pub fn rank(mut found: Vec<Candidate>, terms: &[String], limit: usize) -> Vec<AskPassage> {
    let best = found.iter().map(|c| c.fit).fold(0.0, f64::max);
    let mut scored: Vec<(f64, Candidate)> = found.drain(..).map(|c| (score(&c, terms, best), c)).filter(|(s, _)| *s > 0.0).collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.1.path.cmp(&b.1.path)).then_with(|| a.1.chunk.start.cmp(&b.1.chunk.start)));
    let mut per: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut out: Vec<AskPassage> = Vec::new();
    for (_, c) in scored {
        let n = per.entry(c.path.clone()).or_default();
        if *n >= PER_FILE || out.len() >= limit {
            continue;
        }
        *n += 1;
        let prose = c.source != AskSource::Code;
        let snippet: String = c
            .chunk
            .text
            .lines()
            .filter(|l| !l.trim().is_empty() && is_heading(l).is_none() && !(prose && (l.trim_start().starts_with("```") || l.trim_start().starts_with("|-") || l.trim_start().starts_with("|:"))))
            .map(|l| if prose { l.replace(['|', '`', '*'], " ") } else { l.to_string() })
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let snippet = if snippet.chars().count() > SNIPPET { format!("{}…", snippet.chars().take(SNIPPET).collect::<String>().trim_end()) } else { snippet };
        out.push(AskPassage {
            n: out.len() as u32 + 1,
            source: c.source,
            anchor: c.chunk.heading.as_deref().filter(|_| c.source != AskSource::Code).map(crate::doc_health::slug),
            path: c.path,
            title: c.chunk.title,
            heading: c.chunk.heading,
            start: c.chunk.start,
            end: c.chunk.end,
            snippet,
            text: c.chunk.text,
        });
    }
    out
}

/// What the agent is asked: answer from the numbered passages only, cite them, or say it isn't there.
pub fn prompt(question: &str, passages: &[AskPassage]) -> String {
    let mut list = String::new();
    for p in passages {
        list.push_str(&format!("[{}] {} ({})\n~~~\n{}\n~~~\n\n", p.n, p.place(), p.source.key(), p.text.trim()));
    }
    format!(
        "Answer this question about the repository, using only the numbered passages below. They were found in its docs, rules, decisions and code.\n\n\
         Question: {question}\n\n\
         Passages:\n\n{list}\
         Rules:\n\
         - Use only what the passages say. Do not read files, run commands or use what you know from elsewhere.\n\
         - After each statement, cite the passages it comes from as [n], for example [2] or [1][3].\n\
         - Keep it short: a direct answer first, then steps or details if the passages give them. Plain Markdown, no headings.\n\
         - If the passages don't answer the question, reply with exactly {NOT_FOUND} and nothing else. Never guess.\n\
         - Answer in the language of the question.",
        question = question.trim(),
    )
}

/// The numbers the answer cites, in the order they first appear, as `[n]`, `[n, m]` or `[n][m]`.
pub fn cited(answer: &str, passages: usize) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    let mut rest = answer;
    while let Some(at) = rest.find('[') {
        let after = &rest[at + 1..];
        let Some(end) = after.find(']') else { break };
        let inside = &after[..end];
        if !inside.is_empty() && inside.chars().all(|c| c.is_ascii_digit() || c == ',' || c == ' ') && !after[end + 1..].starts_with('(') {
            for n in inside.split(',').filter_map(|n| n.trim().parse::<u32>().ok()) {
                if n >= 1 && n as usize <= passages && !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        rest = &after[end + 1..];
    }
    out
}

/// An agent's reply read as an answer: its text, the passages it cites, and whether it found nothing.
/// A reply that cites no passage isn't grounded in the repository, so it counts as not found.
pub fn read_answer(reply: &str, passages: usize) -> (String, Vec<u32>, bool) {
    let text = crate::spec::without_blocks(reply).trim().to_string();
    let cites = cited(&text, passages);
    if text.is_empty() || text.contains(NOT_FOUND) || cites.is_empty() {
        return (String::new(), Vec::new(), true);
    }
    (text, cites, false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AskState {
    Answering,
    Done,
    Failed,
}

/// A question asked of the docs and code, with what was found and what the agent answered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AskView {
    pub id: String,
    pub question: String,
    pub state: AskState,
    /// The agent's answer with `[n]` citations; empty when nothing was found or no agent answered.
    pub answer: String,
    /// The passages the answer cites, by number.
    pub cited: Vec<u32>,
    /// The ranked passages the answer was written from.
    pub passages: Vec<AskPassage>,
    /// Nothing in the docs or code answers it.
    pub not_found: bool,
    /// The agent that answered, when one did.
    pub agent: Option<String>,
    /// No agent is set up, so the passages are the answer.
    pub no_agent: bool,
    /// Why it failed.
    pub note: Option<String>,
    /// The docs round drafting a how-to from this answer.
    pub saved_as: Option<crate::FeatureId>,
}

/// The answer as plain text for a terminal or an agent: the answer, then its sources.
pub fn compact(view: &AskView) -> String {
    let mut out = String::new();
    if view.not_found {
        out.push_str(&crate::t!("Not found in the docs or code.", "문서와 코드에서 찾지 못했어요."));
        out.push('\n');
    } else if !view.answer.is_empty() {
        out.push_str(view.answer.trim());
        out.push('\n');
    } else if let Some(note) = &view.note {
        out.push_str(note);
        out.push('\n');
    }
    let shown: Vec<&AskPassage> = if view.answer.is_empty() { view.passages.iter().collect() } else { view.passages.iter().filter(|p| view.cited.contains(&p.n)).collect() };
    if !shown.is_empty() {
        out.push_str(&format!("\n{}\n", if view.answer.is_empty() { crate::t!("Closest passages:", "가장 가까운 내용:") } else { crate::t!("Sources:", "출처:") }));
        for p in shown {
            out.push_str(&format!("[{}] {}\n", p.n, p.place()));
            if view.answer.is_empty() {
                out.push_str(&format!("    {}\n", p.snippet));
            }
        }
    }
    out
}

/// What the agent is asked when an answer is kept as a how-to.
pub fn how_to_prompt(view: &AskView, docs: &[String]) -> String {
    let sources: Vec<String> = view.passages.iter().filter(|p| view.cited.contains(&p.n)).map(|p| format!("- [{}] {}", p.n, p.place())).collect();
    let slug = crate::wiki::slug(&view.question.chars().take(60).collect::<String>());
    format!(
        "Turn this answered question into a how-to page for the repository's docs.\n\n\
         Question: {q}\n\n\
         Answer (already checked against the sources):\n{a}\n\n\
         Sources:\n{sources}\n\n\
         Docs in this repository:\n{docs}\n\n\
         Read the sources in this checkout and base every step on them. Do not change any files: only reply with the proposed doc.\n\n\
         Rules:\n\
         - A goal in the title (\"How to …\"), prerequisites if any, then numbered steps, then where to look next.\n\
         - Suggested path: docs/how-to/{slug}.md, or next to the how-tos already there. Keep the voice and language of the other docs.\n\
         - Don't invent behavior; say only what the sources say.\n\n\
         Reply with one or two sentences, then end with:\n\
         ```docs\n\
         [{{\"path\": \"docs/how-to/{slug}.md\", \"reason\": \"<one short line>\", \"content\": \"<the whole doc>\"}}]\n\
         ```",
        q = view.question.trim(),
        a = view.answer.trim(),
        sources = if sources.is_empty() { "-".to_string() } else { sources.join("\n") },
        docs = if docs.is_empty() { "-".to_string() } else { docs.iter().take(80).map(|d| format!("- {d}")).collect::<Vec<_>>().join("\n") },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(source: AskSource, path: &str, heading: Option<&str>, text: &str, fit: f64) -> Candidate {
        Candidate { source, path: path.into(), chunk: Chunk { title: "T".into(), heading: heading.map(String::from), start: 3, end: 9, text: text.into() }, fit }
    }

    #[test]
    fn docs_are_cut_at_headings_and_code_at_definitions() {
        let doc = "---\ntitle: Orders\n---\n# Orders\n\nIntro line.\n\n## Refunds\n\nRefunds go back to the card.\n\n```sh\n# not a heading\nrefund 12\n```\n\n<!-- threadline:generated:end -->\n## Limits\n\nUp to 50.\n";
        let chunks = chunk_doc("Orders", doc);
        assert_eq!(chunks.iter().map(|c| (c.heading.as_deref(), c.start, c.end)).collect::<Vec<_>>(), [(Some("Orders"), 4, 6), (Some("Refunds"), 8, 15), (Some("Limits"), 18, 20)]);
        assert!(chunks[1].text.contains("# not a heading") && !chunks.iter().any(|c| c.text.contains("threadline:")));
        let code: String = (0..60).map(|i| if i == 35 { "def refund(order):\n".to_string() } else { format!("    line_{i} = {i}\n") }).collect();
        let parts = chunk_code(&code);
        assert_eq!(parts.iter().map(|c| (c.start, c.end, c.title.as_str())).collect::<Vec<_>>(), [(1, 35, ""), (36, 60, "refund")]);
    }

    #[test]
    fn questions_become_search_terms() {
        assert_eq!(terms("How do I refund an order?"), ["refund", "order"]);
        assert_eq!(terms("where is findOrders in app/orders/service.py"), ["findorders", "find", "orders", "app/orders/service.py", "app", "service"]);
        assert_eq!(terms("환불은 어떻게 하나요"), ["환불은", "어떻게", "하나요"]);
    }

    #[test]
    fn ranks_by_terms_named_then_headings_then_source() {
        let terms = terms("how are refunds limited");
        let found = vec![
            cand(AskSource::Code, "app/refunds.py", None, "def refund(order):\n    if order.total > LIMIT: raise Limited", 9.0),
            cand(AskSource::Doc, "docs/refunds.md", Some("Refunds are limited"), "Refunds are limited to 30 days.", 5.0),
            cand(AskSource::Doc, "docs/orders.md", Some("Orders"), "Orders can be cancelled.", 4.0),
            cand(AskSource::Doc, "docs/refunds.md", Some("A"), "refunds a", 1.0),
            cand(AskSource::Doc, "docs/refunds.md", Some("B"), "refunds b", 1.0),
            cand(AskSource::Doc, "docs/refunds.md", Some("C"), "refunds c", 1.0),
        ];
        let ranked = rank(found, &terms, 8);
        assert_eq!(ranked[0].path, "docs/refunds.md");
        assert_eq!((ranked[0].n, ranked[0].anchor.as_deref(), ranked[0].place().as_str()), (1, Some("refunds-are-limited"), "docs/refunds.md:3 · Refunds are limited"));
        assert_eq!(ranked.iter().find(|p| p.source == AskSource::Code).map(|p| p.place()), Some("app/refunds.py:3-9".to_string()));
        assert_eq!(ranked.iter().filter(|p| p.path == "docs/refunds.md").count(), 3, "a few from one file");
        assert!(!ranked.iter().any(|p| p.path == "docs/orders.md"), "a passage naming none of the terms is left out");
    }

    #[test]
    fn citations_map_to_passages_and_an_ungrounded_reply_is_not_found() {
        assert_eq!(cited("Refunds take 30 days [2]. Limits apply [1, 3][2]. See [docs](x.md) and [9] and [a].", 3), [2, 1, 3]);
        assert_eq!(read_answer("Refunds take 30 days [2].", 3), ("Refunds take 30 days [2].".to_string(), vec![2], false));
        assert!(read_answer("NOT_FOUND", 3).2);
        assert!(read_answer("Probably 30 days.", 3).2, "no citation, no answer");
        assert!(read_answer("It says so in [7].", 3).2, "a citation of a passage that wasn't given");
    }

    #[test]
    fn the_prompt_holds_the_passages_and_the_text_output_lists_sources() {
        let passages = rank(vec![cand(AskSource::Doc, "docs/refunds.md", Some("Refunds"), "Refunds are limited to 30 days.", 5.0), cand(AskSource::Code, "app/refunds.py", None, "def refund(): pass", 2.0)], &terms("refund limits"), 8);
        let p = prompt("How are refunds limited?", &passages);
        assert!(p.contains("[1] docs/refunds.md:3 · Refunds (doc)") && p.contains("[2] app/refunds.py:3-9 (code)") && p.contains("reply with exactly NOT_FOUND"));
        let mut view = AskView { id: "1".into(), question: "How are refunds limited?".into(), state: AskState::Done, answer: "To 30 days [1].".into(), cited: vec![1], passages, not_found: false, agent: Some("claude_code".into()), no_agent: false, note: None, saved_as: None };
        assert_eq!(compact(&view), "To 30 days [1].\n\nSources:\n[1] docs/refunds.md:3 · Refunds\n");
        view.answer.clear();
        view.cited.clear();
        view.no_agent = true;
        assert!(compact(&view).starts_with("\nClosest passages:\n[1] docs/refunds.md:3 · Refunds\n    Refunds are limited to 30 days.\n[2] app/refunds.py:3-9\n"));
        view.not_found = true;
        view.passages.clear();
        assert_eq!(compact(&view), "Not found in the docs or code.\n");
    }
}
