use crate::event::{Event, EventKind};
use crate::ids::FeatureId;
use crate::setup::ScanScope;
use serde::{Deserialize, Serialize};

const MAX_HITS: usize = 60;
const HITS_PER_DOC: usize = 3;
const SNIPPET: usize = 140;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocEntry {
    pub path: String,
    pub title: String,
    /// When the doc last changed: its newest commit, else the file's time outside git. Unknown for docs older than the commits looked at.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub changed_ms: Option<i64>,
    #[serde(default)]
    pub kind: crate::doc_index::DocKind,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub areas: Vec<String>,
    #[serde(default)]
    pub screens: Vec<String>,
    #[serde(default)]
    pub features: Vec<String>,
    /// Repository files the doc points at, as found in the repository.
    #[serde(default)]
    pub refs: Vec<String>,
    #[serde(default)]
    pub stale: Option<crate::doc_index::Stale>,
    #[serde(default)]
    pub dup_of: Option<String>,
    #[serde(default)]
    pub placed: crate::doc_index::Placed,
    /// Someone agreed it no longer describes the project.
    #[serde(default)]
    pub obsolete: bool,
    /// What a reader comes to it for; None for changelogs, agent instructions and repo meta.
    #[serde(default)]
    pub purpose: Option<crate::doc_health::Purpose>,
    /// Why it has that purpose, in a few words.
    #[serde(default)]
    pub purpose_reason: String,
    #[serde(default)]
    pub purpose_placed: crate::doc_index::Placed,
    /// Threadline wrote it from the code and keeps it current; text outside its markers is the person's.
    #[serde(default)]
    pub generated: bool,
    /// Paragraphs pinned to code that changed since they were last checked.
    #[serde(default)]
    pub stale_pins: u32,
    /// A hash of the doc's text, to tell when it changed.
    #[serde(default, skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocHit {
    pub path: String,
    pub title: String,
    /// 1-based line of the match, or 0 when only the title matched.
    pub line: u32,
    pub snippet: String,
}

/// What saving a doc edited by hand did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocSaved {
    /// False when the file changed since it was opened; nothing was written then.
    pub saved: bool,
    /// The hash of the file as it is now, to save against next time.
    pub hash: String,
    /// The file's text when it wasn't the text the edit started from.
    pub theirs: Option<String>,
}

/// A hash of every byte of a doc, to tell whether the file is still the one an edit started from.
pub fn content_hash(text: &str) -> String {
    let h = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
    format!("{h:016x}")
}

/// A doc edit an agent drafted after a feature shipped. `before` is empty for a new doc.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocChange {
    pub path: String,
    pub reason: String,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PendingDocChange {
    pub feature: FeatureId,
    pub feature_title: String,
    pub change: DocChange,
    pub dismissed: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DraftState {
    Drafting,
    Failed,
    Stopped,
    NothingToChange,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocDraft {
    pub feature: FeatureId,
    pub feature_title: String,
    pub state: DraftState,
    pub note: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    /// The doc this round brings up to date; empty for starter docs; None for a shipped feature's round.
    #[serde(default)]
    pub doc: Option<String>,
}

/// A shipped feature doc changes can be drafted from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocSource {
    pub feature: FeatureId,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocsView {
    pub docs: Vec<DocEntry>,
    pub pending: Vec<PendingDocChange>,
    pub drafts: Vec<DocDraft>,
    /// Shipped features, most recently shipped first; docs updates are left out.
    pub sources: Vec<DocSource>,
    #[serde(default)]
    pub health: crate::doc_index::DocsHealth,
    /// The project's own docs-site sidebar, when it has one Threadline can read.
    #[serde(default)]
    pub site: Option<crate::doc_nav::SiteNav>,
    /// An agent is sorting the docs no rule could place.
    #[serde(default)]
    pub sorting: bool,
    /// Docs features holding drafted doc changes, ready to ship.
    #[serde(default)]
    pub ready: Vec<DocsReady>,
    #[serde(default)]
    pub score: crate::doc_health::DocsScore,
    /// Reference pages written from the code.
    #[serde(default)]
    pub generated: Vec<crate::reference::GeneratedPage>,
    /// Docs with paragraphs pinned to code, or that name code they could be pinned to.
    #[serde(default)]
    pub pins: Vec<crate::doc_pins::DocPins>,
    /// The wiki: an overview, a tour and a page per area, written from the code's structure.
    #[serde(default)]
    pub wiki: Vec<crate::wiki::WikiPageView>,
    /// The code is being read for the reference pages.
    #[serde(default)]
    pub reading_code: bool,
}

/// An unshipped feature that carries doc edits, waiting to be shipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocsReady {
    pub feature: FeatureId,
    pub title: String,
    pub paths: Vec<String>,
}

/// What the agent proposes for one doc: edits to existing text, or the whole text of a new doc.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ProposedDoc {
    pub path: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub edits: Vec<ProposedEdit>,
    #[serde(default)]
    pub content: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ProposedEdit {
    #[serde(default)]
    pub find: String,
    #[serde(default)]
    pub replace: String,
}

const SKIP_DIRS: &[&str] = &["node_modules", "target", "dist", "build", "vendor", "coverage", "threadline"];

/// Test folders whose READMEs describe sample apps, not this one. `docs_ignore: ["!e2e"]` keeps one.
pub const TEST_DIRS: &[&str] = &["fixtures", "__fixtures__", "test-fixtures", "testdata", "e2e", "__tests__", "__mocks__", "__snapshots__"];

/// The map's own changelog is the one Markdown file under `threadline/` that reads as a doc.
const MAP_CHANGELOG: &str = "threadline/map-changelog.md";

/// Folders whose Markdown is documentation wherever they sit, such as `apps/docs/content/docs` or `content/guides`.
pub const DOC_DIRS: &[&str] = &["docs", "doc", "documentation", "guides", "adr", "adrs", "decisions", "rfcs", "runbooks", "playbooks", "wiki", "handbook"];

/// Instructions for coding agents, which count as docs anywhere in the app.
pub const AGENT_FILES: &[&str] = &["claude.md", "agents.md", "gemini.md", "copilot-instructions.md"];

/// Which repository files count as docs: Markdown and MDX at the root, in docs folders anywhere, README and agent files anywhere.
/// With an app folder, nested docs come from that folder only; the root's own files and `docs/` always count.
pub fn is_doc(rel: &str, scope: &ScanScope) -> bool {
    let rel = rel.trim_start_matches("./");
    if !is_markdown(rel) || scope.docs_ignores(rel, TEST_DIRS) || !safe_path(rel) {
        return false;
    }
    if rel == MAP_CHANGELOG || crate::reference::is_generated_path(rel) || crate::rules::is_team_rule(rel) {
        return true;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.iter().any(|p| p.starts_with('.') || SKIP_DIRS.contains(p)) {
        return false;
    }
    if parts.len() == 1 {
        return true;
    }
    let inside = match scope.app.as_deref() {
        Some(app) => match rel.strip_prefix(&format!("{app}/")) {
            Some(rest) => rest,
            None => return rel.starts_with("docs/"),
        },
        None => rel,
    };
    let name = inside.rsplit('/').next().unwrap_or(inside).to_ascii_lowercase();
    let dirs: Vec<&str> = inside.split('/').collect();
    let dirs = &dirs[..dirs.len() - 1];
    dirs.is_empty() || name.starts_with("readme.") || AGENT_FILES.contains(&name.as_str()) || dirs.iter().any(|d| DOC_DIRS.contains(&d.to_ascii_lowercase().as_str()))
}

pub fn is_markdown(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".mdx") || lower.ends_with(".mdc")
}

/// A relative path that stays inside the repository.
pub fn safe_path(rel: &str) -> bool {
    !rel.is_empty() && !rel.starts_with('/') && !rel.contains('\\') && !rel.split('/').any(|p| p == ".." || p.is_empty())
}

/// The `key: value` lines of a leading `---` block, and the text after it. Nested values are kept as their first line.
pub fn frontmatter(text: &str) -> (Vec<(String, String)>, &str) {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = body.strip_prefix("---\n").or_else(|| body.strip_prefix("---\r\n")) else { return (Vec::new(), body) };
    let Some(end) = rest.find("\n---").filter(|&i| rest[i + 4..].starts_with('\n') || rest[i + 4..].starts_with("\r\n") || rest[i + 4..].is_empty()) else { return (Vec::new(), body) };
    let mut fields = Vec::new();
    for line in rest[..end].lines() {
        if line.starts_with([' ', '\t', '-', '#']) {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let v = v.trim().trim_matches(|c| c == '"' || c == '\'').trim();
            fields.push((k.trim().to_ascii_lowercase(), v.to_string()));
        }
    }
    let after = &rest[end + 4..];
    (fields, after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n')).unwrap_or(after))
}

pub fn field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields.iter().find(|(k, v)| k == key && !v.is_empty()).map(|(_, v)| v.as_str())
}

/// Text with HTML tags taken out and entities read.
pub fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Headings outside code, as `(level, text)`: Markdown `#` lines and HTML `<h1>`–`<h3>`.
pub fn headings(text: &str) -> Vec<(u8, String)> {
    let (_, body) = frontmatter(text);
    let mut out = Vec::new();
    let mut fence = false;
    let mut html: Option<(u8, String)> = None;
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if let Some((level, buf)) = html.as_mut() {
            buf.push(' ');
            buf.push_str(t);
            if let Some(end) = buf.to_ascii_lowercase().find(&format!("</h{level}")) {
                let h = plain(&strip_tags(&buf[..end]));
                if !h.is_empty() {
                    out.push((*level, h));
                }
                html = None;
            }
            continue;
        }
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            let h = plain(t[hashes..].trim().trim_end_matches('#').trim());
            if !h.is_empty() {
                out.push((hashes as u8, h));
            }
            continue;
        }
        let lower = t.to_ascii_lowercase();
        for level in 1u8..=3 {
            if let Some(at) = lower.find(&format!("<h{level}")) {
                let Some(open_end) = t[at..].find('>').map(|i| at + i + 1) else { continue };
                html = Some((level, t[open_end..].to_string()));
                if let Some((lvl, buf)) = html.as_ref()
                    && let Some(end) = buf.to_ascii_lowercase().find(&format!("</h{lvl}"))
                {
                    let h = plain(&strip_tags(&buf[..end]));
                    if !h.is_empty() {
                        out.push((*lvl, h));
                    }
                    html = None;
                }
                break;
            }
        }
    }
    out
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map(|(n, _)| n).unwrap_or(name)
}

/// A doc's title: its front matter's, else its first top-level heading (Markdown or HTML), else the file name.
pub fn title_of(path: &str, text: &str) -> String {
    title_with(path, text, None)
}

/// As `title_of`, with `fallback` (a package or folder name) for README and index pages that have no title of their own.
pub fn title_with(path: &str, text: &str, fallback: Option<&str>) -> String {
    let (fields, _) = frontmatter(text);
    if let Some(t) = field(&fields, "title").map(plain).filter(|t| !t.is_empty()) {
        return t;
    }
    if let Some((_, h)) = headings(text).into_iter().find(|(l, _)| *l == 1) {
        return h;
    }
    let name = stem(path);
    let lower = name.to_ascii_lowercase();
    if lower == "readme" || lower == "index" {
        if let Some(f) = fallback.map(str::trim).filter(|f| !f.is_empty()) {
            return f.to_string();
        }
        if let Some(dir) = path.rsplit('/').nth(1) {
            return dir.to_string();
        }
    }
    name.to_string()
}

/// A Markdown line as it reads: no list or heading markers, links as their text, no emphasis or code marks.
pub fn plain(line: &str) -> String {
    let mut t = line.trim();
    loop {
        let before = t;
        t = t.trim_start_matches('#').trim_start_matches('>').trim_start();
        for marker in ["- [ ] ", "- [x] ", "- ", "* ", "+ "] {
            t = t.strip_prefix(marker).unwrap_or(t);
        }
        if let Some((n, rest)) = t.split_once(". ")
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
        {
            t = rest;
        }
        if t == before {
            break;
        }
    }
    let mut out = String::new();
    let mut rest = t;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find("](").map(|i| open + i) else { break };
        let Some(end) = rest[close..].find(')').map(|i| close + i) else { break };
        let bang = open > 0 && rest[..open].ends_with('!');
        out.push_str(&rest[..if bang { open - 1 } else { open }]);
        out.push_str(&rest[open + 1..close]);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.split('`').enumerate().map(|(i, part)| if i % 2 == 1 { part.to_string() } else { part.replace("**", "").replace("__", "") }).collect()
}

fn snippet(line: &str, query: &str) -> String {
    let chars: Vec<char> = line.trim().chars().collect();
    if chars.len() <= SNIPPET {
        return chars.into_iter().collect();
    }
    let lower: Vec<char> = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let q: Vec<char> = query.chars().collect();
    let at = lower.windows(q.len().max(1)).position(|w| w == q.as_slice()).unwrap_or(0);
    let start = at.saturating_sub(SNIPPET / 3).min(chars.len() - SNIPPET);
    let mut s: String = chars[start..start + SNIPPET].iter().collect();
    if start > 0 {
        s = format!("…{s}");
    }
    if start + SNIPPET < chars.len() {
        s.push('…');
    }
    s
}

/// Case-insensitive search over titles and text. Title matches come first.
pub fn search(docs: &[(DocEntry, String)], query: &str) -> Vec<DocHit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut titled = Vec::new();
    let mut texted = Vec::new();
    for (doc, text) in docs {
        let in_title = doc.title.to_lowercase().contains(&q) || doc.path.to_lowercase().contains(&q);
        let mut lines = Vec::new();
        for (i, line) in text.lines().enumerate() {
            if lines.len() == HITS_PER_DOC {
                break;
            }
            let line = plain(line);
            if line.to_lowercase().contains(&q) {
                lines.push(DocHit { path: doc.path.clone(), title: doc.title.clone(), line: i as u32 + 1, snippet: snippet(&line, &q) });
            }
        }
        if in_title {
            if lines.is_empty() {
                titled.push(DocHit { path: doc.path.clone(), title: doc.title.clone(), line: 0, snippet: String::new() });
            } else {
                titled.extend(lines);
            }
        } else {
            texted.extend(lines);
        }
    }
    titled.extend(texted);
    titled.truncate(MAX_HITS);
    titled
}

/// The agent ends its reply with a ```docs block holding a JSON array. Doc text often has code fences of its own, so the JSON is read up to where it ends rather than up to the next fence.
pub fn docs_block(text: &str) -> Option<Vec<ProposedDoc>> {
    let open = "```docs";
    let start = text.rfind(open)? + open.len();
    let mut values = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Vec<ProposedDoc>>();
    let mut list = values.next()?.ok()?;
    list.retain(|d| safe_path(d.path.trim()) && is_markdown(d.path.trim()));
    for d in &mut list {
        d.path = d.path.trim().to_string();
    }
    Some(list)
}

/// The doc after the proposal, or None when nothing in it applies. A `find` that isn't in the text is skipped; an empty `find` appends.
pub fn apply(before: Option<&str>, proposal: &ProposedDoc) -> Option<String> {
    let Some(before) = before else {
        return proposal.content.clone().filter(|c| !c.trim().is_empty());
    };
    if proposal.edits.is_empty() {
        return proposal.content.clone().filter(|c| c != before && !c.trim().is_empty());
    }
    let mut text = before.to_string();
    for edit in &proposal.edits {
        if edit.find.is_empty() {
            if !text.ends_with('\n') && !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&edit.replace);
        } else if let Some(at) = text.find(&edit.find) {
            text.replace_range(at..at + edit.find.len(), &edit.replace);
        }
    }
    (text != before).then_some(text)
}

/// Doc changes still waiting on someone, and the latest draft of each feature that didn't produce any.
/// `running` says whether the feature's draft round is still alive in this process.
pub fn project(features: &[(FeatureId, String, Vec<Event>)], running: &dyn Fn(&FeatureId) -> bool) -> (Vec<PendingDocChange>, Vec<DocDraft>) {
    let mut pending = Vec::new();
    let mut drafts = Vec::new();
    for (id, title, events) in features {
        let mut mine: Vec<PendingDocChange> = Vec::new();
        let mut draft: Option<DocDraft> = None;
        let doc = update_for(events);
        for e in events {
            match &e.kind {
                EventKind::DocsDraftStarted { .. } => {
                    draft = Some(DocDraft { feature: id.clone(), feature_title: title.clone(), state: DraftState::Drafting, note: None, at_ms: e.at_ms, doc: doc.clone() });
                }
                EventKind::DocsDrafted { ok, changes, note, .. } => {
                    mine = changes
                        .iter()
                        .map(|c| PendingDocChange { feature: id.clone(), feature_title: title.clone(), change: c.clone(), dismissed: false, at_ms: e.at_ms })
                        .collect();
                    let state = match (ok, changes.is_empty()) {
                        (false, _) => Some(DraftState::Failed),
                        (true, true) => Some(DraftState::NothingToChange),
                        (true, false) => None,
                    };
                    draft = state.map(|state| DocDraft { feature: id.clone(), feature_title: title.clone(), state, note: note.clone(), at_ms: e.at_ms, doc: doc.clone() });
                }
                EventKind::DocChangeAccepted { path, .. } => mine.retain(|p| p.change.path != *path),
                EventKind::DocChangeDismissed { path } | EventKind::DocChangeRestored { path } => {
                    let dismissed = matches!(e.kind, EventKind::DocChangeDismissed { .. });
                    if let Some(p) = mine.iter_mut().find(|p| p.change.path == *path) {
                        p.dismissed = dismissed;
                    }
                }
                _ => {}
            }
        }
        if let Some(d) = draft.as_mut().filter(|d| d.state == DraftState::Drafting && !running(id)) {
            d.state = DraftState::Stopped;
        }
        pending.extend(mine);
        drafts.extend(draft);
    }
    pending.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| a.change.path.cmp(&b.change.path)));
    drafts.sort_by_key(|d| std::cmp::Reverse(d.at_ms));
    (pending, drafts)
}

pub fn sources(features: &[(FeatureId, String, Vec<Event>)]) -> Vec<DocSource> {
    let mut list: Vec<(i64, DocSource)> = features
        .iter()
        .filter(|(_, _, events)| applied_for(events).is_none() && update_for(events).is_none())
        .filter_map(|(id, title, events)| {
            let at = events.iter().rev().find(|e| matches!(e.kind, EventKind::Shipped { .. }))?.at_ms;
            Some((at, DocSource { feature: id.clone(), title: title.clone() }))
        })
        .collect();
    list.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    list.into_iter().map(|(_, s)| s).collect()
}

/// The feature that collects doc edits for `source`, if one was started and hasn't shipped.
pub fn applied_for(events: &[Event]) -> Option<FeatureId> {
    events.iter().find_map(|e| match &e.kind {
        EventKind::DocsApplied { source, .. } => Some(source.clone()),
        _ => None,
    })
}

/// Unshipped features carrying doc edits, newest first. `shipped` says whether a feature has shipped.
pub fn ready(features: &[(FeatureId, String, Vec<Event>)], shipped: &dyn Fn(&FeatureId) -> bool) -> Vec<DocsReady> {
    let mut out: Vec<(i64, DocsReady)> = features
        .iter()
        .filter(|(id, _, events)| (applied_for(events).is_some() || update_for(events).is_some()) && !shipped(id))
        .filter_map(|(id, title, events)| {
            let mut paths: Vec<String> = Vec::new();
            for e in events {
                if let EventKind::DocsApplied { path, .. } = &e.kind
                    && !paths.contains(path)
                {
                    paths.push(path.clone());
                }
            }
            let at = events.last()?.at_ms;
            (!paths.is_empty()).then(|| (at, DocsReady { feature: id.clone(), title: title.clone(), paths }))
        })
        .collect();
    out.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    out.into_iter().map(|(_, r)| r).collect()
}

/// The doc a feature was made to update from the Docs screen; empty for starter docs.
pub fn update_for(events: &[Event]) -> Option<String> {
    events.iter().find_map(|e| match &e.kind {
        EventKind::DocsUpdateFor { path } => Some(path.clone()),
        _ => None,
    })
}

/// A shipped feature gets a docs draft unless it is itself a docs update, or its shipped code already had one.
pub fn wants_draft(events: &[Event]) -> bool {
    if applied_for(events).is_some() || update_for(events).is_some() {
        return false;
    }
    let last_change = events.iter().rposition(|e| matches!(e.kind, EventKind::FilesChanged { .. })).unwrap_or(0);
    !events[last_change..].iter().any(|e| matches!(e.kind, EventKind::DocsDraftStarted { .. }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn hashes_every_byte_of_a_doc_the_way_the_editor_does() {
        assert_eq!(super::content_hash("a"), "af63dc4c8601ec8c");
        assert_ne!(super::content_hash("a\n"), super::content_hash("a"), "a trailing newline is part of the file");
    }

    use super::*;
    use crate::event::FileChange;
    use crate::ids::RunId;

    fn scope(app: Option<&str>, ignore: &[&str]) -> ScanScope {
        ScanScope { app: app.map(String::from), ignore: ignore.iter().map(|s| s.to_string()).collect(), docs_ignore: Vec::new() }
    }

    #[test]
    fn test_fixture_folders_stay_out_unless_brought_back() {
        let s = scope(None, &[]);
        assert!(!is_doc("apps/desktop/e2e/fixtures/shop/README.md", &s));
        assert!(!is_doc("e2e/README.md", &s));
        assert!(!is_doc("src/__tests__/README.md", &s));
        assert!(!is_doc("pkg/testdata/README.md", &s));
        assert!(is_doc("packages/fixtures-kit-docs/README.md", &s), "only whole folder names");
        let custom = ScanScope { docs_ignore: vec!["!e2e".into(), "notes".into()], ..ScanScope::default() };
        assert!(is_doc("e2e/README.md", &custom));
        assert!(!is_doc("e2e/fixtures/README.md", &custom));
        assert!(!is_doc("notes/README.md", &custom));
        assert!(is_doc("README.md", &custom));
    }

    #[test]
    fn picks_docs_and_respects_the_app_folder_and_ignored_paths() {
        let s = scope(None, &["docs/old/**"]);
        assert!(is_doc("README.md", &s));
        assert!(is_doc("docs/guide/setup.md", &s));
        assert!(is_doc("packages/ui/README.md", &s));
        assert!(!is_doc("packages/ui/notes.md", &s));
        assert!(!is_doc("docs/old/a.md", &s));
        assert!(!is_doc("node_modules/x/README.md", &s));
        assert!(is_doc("threadline/map-changelog.md", &s) && !is_doc("threadline/specs/FEAT-1.md", &s));
        assert!(!is_doc(".github/README.md", &s));
        assert!(!is_doc("src/main.rs", &s));
        let app = scope(Some("mobile"), &[]);
        assert!(is_doc("README.md", &app));
        assert!(is_doc("docs/a.md", &app));
        assert!(is_doc("mobile/CHANGES.md", &app));
        assert!(is_doc("mobile/docs/screens.md", &app));
        assert!(is_doc("mobile/src/README.md", &app));
        assert!(!is_doc("web/README.md", &app));
        assert!(!is_doc("../x.md", &app));
    }

    #[test]
    fn titles_come_from_the_first_heading_outside_code() {
        assert_eq!(title_of("docs/a.md", "```\n# not this\n```\n\n# Setup guide\n"), "Setup guide");
        assert_eq!(title_of("docs/install-notes.md", "no heading"), "install-notes");
        assert_eq!(title_of("docs/src/content/docs/faq.md", "---\ntitle: Frequently asked questions\nhead:\n  - tag: title\n---\n# Other"), "Frequently asked questions");
        assert_eq!(title_of("README.md", "<p align=\"center\">\n  <img src=\"x.png\" />\n</p>\n\n<h1 align=\"center\">\n  React Native Template Obytes\n</h1>\n"), "React Native Template Obytes");
        assert_eq!(title_of("README.md", "<a href=\"x\"><h1 align=\"center\">Inbox Zero - your AI email assistant</h1></a>"), "Inbox Zero - your AI email assistant");
        assert_eq!(title_with("README.md", "<img src=\"logo.png\">\n\n## About Documenso", Some("documenso")), "documenso");
        assert_eq!(title_of("apps/docs/content/docs/users/index.mdx", "Body"), "users");
        assert_eq!(title_of("packages/tsconfig/README.md", "# `tsconfig`"), "tsconfig");
        assert_eq!(headings("# A\n```\n## not\n```\n## B **bold**\n<h2>C</h2>"), vec![(1, "A".to_string()), (2, "B bold".to_string()), (2, "C".to_string())]);
    }

    #[test]
    fn mdx_and_docs_folders_anywhere_count() {
        let s = scope(None, &[]);
        assert!(is_doc("apps/docs/content/docs/users/getting-started.mdx", &s));
        assert!(is_doc("docs/src/content/docs/guides/navigation.md", &s));
        assert!(is_doc("content/guides/using-next-auth.mdx", &s));
        assert!(is_doc("mobile/CLAUDE.md", &s));
        assert!(!is_doc("content/blog/deploying.mdx", &s));
        assert!(is_doc(".agents/skills/x/SKILL.md", &s) && is_doc(".claude/CLAUDE.md", &s) && is_doc(".cursor/rules/api.mdc", &s), "team rule files in dot-folders");
        assert!(!is_doc(".claude/CLAUDE.local.md", &s) && !is_doc(".claude/worktrees/a/README.md", &s) && !is_doc(".github/workflows/README.md", &s));
        assert!(!is_doc("apps/web/__tests__/eval/README.md", &s));
    }

    #[test]
    fn search_finds_titles_first_then_text() {
        let docs = vec![
            (DocEntry { path: "docs/a.md".into(), title: "Install".into(), changed_ms: None, ..DocEntry::default() }, "Run the installer.\nThen sign in.".into()),
            (DocEntry { path: "docs/sign-in.md".into(), title: "Sign in".into(), changed_ms: None, ..DocEntry::default() }, "Use your account.".into()),
        ];
        let hits = search(&docs, "SIGN IN");
        assert_eq!(hits[0].path, "docs/sign-in.md");
        assert_eq!(hits[0].line, 0);
        assert_eq!((hits[1].path.as_str(), hits[1].line), ("docs/a.md", 2));
        assert!(search(&docs, "  ").is_empty());
        assert_eq!(plain("- See [Install](a.md#x) and ![shot](i.png) **now** `run`"), "See Install and shot now run");
        assert_eq!(plain("## 2. Steps"), "Steps");
        let linked = vec![(DocEntry { path: "x.md".into(), title: "X".into(), changed_ms: None, ..DocEntry::default() }, "See [setup](setup/install.md).".to_string())];
        assert!(search(&linked, "install.md").is_empty(), "link targets aren't matched");
        assert_eq!(search(&linked, "setup")[0].snippet, "See setup.");
        let long = format!("{} needle {}", "a".repeat(300), "b".repeat(300));
        let one = vec![(DocEntry { path: "x.md".into(), title: "X".into(), changed_ms: None, ..DocEntry::default() }, long)];
        let s = &search(&one, "needle")[0].snippet;
        assert!(s.starts_with('…') && s.ends_with('…') && s.contains("needle"));
    }

    #[test]
    fn reads_the_docs_block_even_with_code_fences_inside() {
        let reply = "Updated the guide.\n```docs\n[{\"path\": \"docs/guide.md\", \"reason\": \"New flag\", \"edits\": [{\"find\": \"Run it.\", \"replace\": \"Run it:\\n```sh\\napp --fast\\n```\"}]}, {\"path\": \"../etc/x.md\"}]\n```";
        let list = docs_block(reply).expect("parses");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].edits[0].replace, "Run it:\n```sh\napp --fast\n```");
        assert!(docs_block("no block").is_none());
    }

    #[test]
    fn applies_edits_appends_and_creates() {
        let p = ProposedDoc { path: "a.md".into(), edits: vec![ProposedEdit { find: "old".into(), replace: "new".into() }, ProposedEdit { find: "missing".into(), replace: "x".into() }, ProposedEdit { find: String::new(), replace: "## More".into() }], ..ProposedDoc::default() };
        assert_eq!(apply(Some("the old text"), &p).as_deref(), Some("the new text\n## More"));
        let none = ProposedDoc { path: "a.md".into(), edits: vec![ProposedEdit { find: "missing".into(), replace: "x".into() }], ..ProposedDoc::default() };
        assert_eq!(apply(Some("text"), &none), None);
        let new = ProposedDoc { path: "b.md".into(), content: Some("# B".into()), ..ProposedDoc::default() };
        assert_eq!(apply(None, &new).as_deref(), Some("# B"));
    }

    fn ev(seq: i64, kind: EventKind) -> Event {
        Event { seq, feature_id: FeatureId::from_number(1), at_ms: seq, v: 1, kind }
    }

    fn change(path: &str) -> DocChange {
        DocChange { path: path.into(), reason: "r".into(), before: "a".into(), after: "b".into() }
    }

    #[test]
    fn projects_pending_changes_and_draft_states() {
        let id = FeatureId::from_number(1);
        let events = vec![
            ev(1, EventKind::DocsDraftStarted { agent: "claude_code".into(), auto: false }),
            ev(2, EventKind::DocsDrafted { ok: true, changes: vec![change("a.md"), change("b.md"), change("c.md")], note: None, duration_ms: 0, cost_usd: None }),
            ev(3, EventKind::DocChangeAccepted { path: "a.md".into(), into: FeatureId::from_number(2) }),
            ev(4, EventKind::DocChangeDismissed { path: "b.md".into() }),
            ev(5, EventKind::DocChangeDismissed { path: "c.md".into() }),
            ev(6, EventKind::DocChangeRestored { path: "c.md".into() }),
        ];
        let (pending, drafts) = project(&[(id.clone(), "T".into(), events.clone())], &|_| false);
        assert_eq!(pending.iter().map(|p| (p.change.path.as_str(), p.dismissed)).collect::<Vec<_>>(), vec![("b.md", true), ("c.md", false)]);
        assert!(drafts.is_empty());

        let (_, drafts) = project(&[(id.clone(), "T".into(), events[..1].to_vec())], &|_| true);
        assert_eq!(drafts[0].state, DraftState::Drafting);
        let (_, drafts) = project(&[(id.clone(), "T".into(), events[..1].to_vec())], &|_| false);
        assert_eq!(drafts[0].state, DraftState::Stopped);
        let empty = vec![ev(1, EventKind::DocsDraftStarted { agent: "a".into(), auto: false }), ev(2, EventKind::DocsDrafted { ok: true, changes: vec![], note: None, duration_ms: 0, cost_usd: None })];
        assert_eq!(project(&[(id, "T".into(), empty)], &|_| false).1[0].state, DraftState::NothingToChange);
    }

    #[test]
    fn sources_are_shipped_features_newest_first_without_docs_updates() {
        let shipped = |seq| ev(seq, EventKind::Shipped { method: crate::event::ShipMethod::Merge, commit: "c".into(), target: "main".into(), url: None });
        let list = sources(&[
            (FeatureId::from_number(1), "A".into(), vec![shipped(1)]),
            (FeatureId::from_number(2), "B".into(), vec![]),
            (FeatureId::from_number(3), "C".into(), vec![shipped(5)]),
            (FeatureId::from_number(4), "Docs".into(), vec![ev(1, EventKind::DocsApplied { source: FeatureId::from_number(1), path: "a.md".into() }), shipped(9)]),
        ]);
        assert_eq!(list.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), vec!["C", "A"]);
    }

    #[test]
    fn drafts_once_per_shipped_change_and_never_for_docs_updates() {
        let files = |seq| ev(seq, EventKind::FilesChanged { run_id: RunId::new(&FeatureId::from_number(1), 1), files: vec![FileChange { path: "a".into(), added: 1, removed: 0 }] });
        assert!(wants_draft(&[files(1)]));
        assert!(!wants_draft(&[files(1), ev(2, EventKind::DocsDraftStarted { agent: "a".into(), auto: false })]));
        assert!(wants_draft(&[files(1), ev(2, EventKind::DocsDraftStarted { agent: "a".into(), auto: false }), files(3)]));
        assert!(!wants_draft(&[ev(1, EventKind::DocsApplied { source: FeatureId::from_number(9), path: "a.md".into() })]));
    }
}
