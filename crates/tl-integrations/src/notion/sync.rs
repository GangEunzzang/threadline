//! Reading picked pages and databases in as docs, and telling which side changed since.

use super::{md, view, Client, Fail, Res};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use tl_core::notion::{blocks_path, database_path, file_name, mine_path, names_path, text_hash, NotionDbRef, NotionDiff, NotionDoc, NotionKind, NotionPlace, NotionResolve, NotionSharedItem, NotionSkip, NotionSkipped, NotionState, NotionSync, DEPTH, DIR, MAX_PAGES, WALK};
use tl_core::t;

/// Notion's `last_edited_time` is cut to the minute, so a page read this soon after an edit is read once more.
pub const SETTLE_MS: i64 = 120_000;

/// Where a repository keeps the pages it read.
pub trait Shelf {
    fn read(&self, path: &str) -> Option<String>;
    fn write(&self, path: &str, text: &str) -> Result<(), String>;
    fn remove(&self, path: &str);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    pub conflicts: u32,
    /// Pages whose text was read; the rest were known to be unchanged from their edit time alone.
    pub read: u32,
}

/// Where Notion's version waits while the copy here differs.
pub fn theirs_path(path: &str) -> String {
    format!("{path}.theirs")
}

pub fn settled(edited: &str, seen_ms: i64) -> bool {
    crate::http::parse_time(edited).is_some_and(|at| seen_ms - at >= SETTLE_MS)
}

struct Run<'a> {
    client: &'a Client,
    state: &'a mut NotionState,
    shelf: &'a dyn Shelf,
    head: &'a str,
    now: i64,
    seen: HashSet<String>,
    seen_dbs: HashSet<String>,
    report: SyncReport,
    /// Every page is walked again whatever its edit time says, to find what was added below it.
    full: bool,
    /// Pages only linked to, with the page that links: read once everything that sits in a page was, so each keeps its own place.
    linked: Vec<(String, String, u32, String)>,
    /// What sits in pages already read, still to read: level by level, so a deep first sub-page never keeps its siblings waiting.
    queue: VecDeque<(String, String, u32, String)>,
    skipped: Vec<NotionSkipped>,
    /// Titles of sub-pages as the pages that hold them name them.
    titles: HashMap<String, String>,
}

impl Run<'_> {
    fn page(&mut self, id: &str, source: &str, depth: u32, known: Option<Value>, parent: Option<&str>) -> Res<()> {
        if self.seen.contains(id) {
            return Ok(());
        }
        if self.state.excluded.iter().any(|x| x == id) {
            self.skip(id, parent, NotionSkip::LeftOut, None);
            return Ok(());
        }
        if self.seen.len() >= MAX_PAGES {
            self.skip(id, parent, NotionSkip::Limit, None);
            return Ok(());
        }
        let page = match known {
            Some(p) => p,
            None => self.client.page(id)?,
        };
        if page["in_trash"].as_bool().unwrap_or(false) || page["archived"].as_bool().unwrap_or(false) {
            self.skip(id, parent, NotionSkip::Trashed, None);
            return Ok(());
        }
        self.seen.insert(id.to_string());
        let edited = page["last_edited_time"].as_str().unwrap_or_default().to_string();
        let old = self.state.docs.get(id).cloned();
        let local = old.as_ref().and_then(|d| self.shelf.read(&d.path));
        let kept = old.as_ref().is_some_and(|d| self.shelf.read(&blocks_path(&d.path)).is_some());
        let same = !self.full && old.as_ref().is_some_and(|d| d.walk == WALK && d.edited == edited && settled(&d.edited, d.synced_ms)) && local.is_some() && kept;
        let (children, links) = match (&old, &local) {
            (Some(d), Some(l)) if same => {
                if let Some(kept) = self.shelf.read(&blocks_path(&d.path)).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
                    name_sub_pages(kept["blocks"].as_array().map(Vec::as_slice).unwrap_or(&[]), &mut self.titles);
                }
                let waiting = d.state == NotionSync::ChangedInNotion && self.shelf.read(&theirs_path(&d.path)).is_some();
                let state = if waiting {
                    NotionSync::ChangedInNotion
                } else if text_hash(l) == d.hash {
                    NotionSync::Current
                } else {
                    NotionSync::ChangedHere
                };
                if let Some(doc) = self.state.docs.get_mut(id) {
                    doc.state = state;
                    doc.source = source.to_string();
                    doc.icon = view::icon_of(&page);
                    doc.parent = parent.map(String::from);
                }
                (d.children.clone(), d.links.clone())
            }
            _ => {
                let blocks = self.client.tree(id)?;
                self.report.read += 1;
                let (inside, links) = edges(&blocks);
                name_sub_pages(&blocks, &mut self.titles);
                let children: Vec<String> = inside.into_iter().chain(links.iter().cloned()).collect();
                let text = md::page_markdown(&page, &blocks);
                let title = super::page_title(&page);
                let path = old.as_ref().map(|d| d.path.clone()).unwrap_or_else(|| format!("{DIR}/{}", file_name(&title, id)));
                let hash = text_hash(&text);
                self.shelf.write(&blocks_path(&path), &json!({ "page": page, "blocks": blocks }).to_string()).map_err(Fail::Other)?;
                let mut doc = NotionDoc {
                    path: path.clone(),
                    page: id.to_string(),
                    title,
                    url: page["url"].as_str().unwrap_or_default().to_string(),
                    source: source.to_string(),
                    edited,
                    synced_ms: self.now,
                    hash: hash.clone(),
                    state: NotionSync::Current,
                    children: children.clone(),
                    head: self.head.to_string(),
                    icon: view::icon_of(&page),
                    parent: parent.map(String::from),
                    pending_ms: old.as_ref().and_then(|d| d.pending_ms),
                    pushed_ms: old.as_ref().and_then(|d| d.pushed_ms),
                    push_note: old.as_ref().and_then(|d| d.push_note.clone()),
                    force: old.as_ref().is_some_and(|d| d.force),
                    links: links.clone(),
                    walk: WALK,
                };
                let mine = local.as_deref().map(text_hash);
                match (&old, &mine) {
                    (Some(d), Some(m)) if *m != d.hash && *m != hash => {
                        doc.hash = d.hash.clone();
                        doc.head = d.head.clone();
                        if hash != d.hash || d.state == NotionSync::ChangedInNotion {
                            self.shelf.write(&theirs_path(&path), &text).map_err(Fail::Other)?;
                            doc.state = NotionSync::ChangedInNotion;
                            if d.state != NotionSync::ChangedInNotion {
                                self.report.conflicts += 1;
                            }
                        } else {
                            doc.state = NotionSync::ChangedHere;
                        }
                    }
                    _ => {
                        if mine.as_deref() != Some(hash.as_str()) {
                            self.shelf.write(&path, &text).map_err(Fail::Other)?;
                            if old.is_some() { self.report.updated += 1 } else { self.report.added += 1 }
                        }
                        self.shelf.remove(&theirs_path(&path));
                    }
                }
                self.state.docs.insert(id.to_string(), doc);
                (children, links)
            }
        };
        for child in children {
            if depth >= DEPTH {
                // A row's own sub-pages and links are left alone, as they always were; a page this far down says so.
                if !links.contains(&child) && parent.is_none_or(|p| !p.starts_with("db:")) {
                    self.skip(&child, Some(id), NotionSkip::TooDeep, None);
                }
            } else if links.contains(&child) {
                self.linked.push((child, source.to_string(), depth + 1, id.to_string()));
            } else {
                self.queue.push_back((child, source.to_string(), depth + 1, id.to_string()));
            }
        }
        Ok(())
    }

    /// Notes a page or database found and not read. `from` is the page that leads to it.
    fn skip(&mut self, id: &str, from: Option<&str>, reason: NotionSkip, detail: Option<String>) {
        let Some(from) = from else { return };
        let from = self.title_of(from);
        self.skipped.push(NotionSkipped { id: id.to_string(), title: self.titles.get(id.trim_start_matches("db:")).cloned(), from, reason, detail });
    }

    /// The title of a page or database (`db:` and its data source's id) read here.
    fn title_of(&self, id: &str) -> String {
        match id.strip_prefix("db:") {
            Some(db) => self.state.databases.get(db).map(|d| d.title.clone()),
            None => self.state.docs.get(id).map(|d| d.title.clone()),
        }
        .unwrap_or_default()
    }

    /// Says what is being read, for the message when a sync has to stop there.
    fn now_at(&mut self, id: &str, parent: Option<&str>) {
        let name = self.titles.get(id.trim_start_matches("db:")).cloned().unwrap_or_else(|| id.to_string());
        self.state.at = Some(match parent.map(|p| self.title_of(p)).filter(|p| !p.is_empty()) {
            Some(from) => t!("{name}, in {from}", "{from} 안의 {name}"),
            None => name,
        });
    }

    /// A page or database (`db:` and its id) below `parent`. One Notion won't give is not a doc here and is noted with the reason;
    /// the rest of what the page leads to is still read.
    fn below(&mut self, child: &str, source: &str, depth: u32, parent: &str) -> Res<()> {
        self.now_at(child, Some(parent));
        let read = match child.strip_prefix("db:") {
            Some(db) => self.client.data_source_of(db).and_then(|ds| self.database(&ds, source, Some(parent))),
            None => self.page(child, source, depth, None, Some(parent)),
        };
        self.soft(child, parent, read)
    }

    /// Only what stops every request (no connection, a refused token, a wait Notion asks for) stops the sync.
    fn soft(&mut self, child: &str, parent: &str, read: Res<()>) -> Res<()> {
        match read {
            Ok(()) => Ok(()),
            Err(Fail::NotShared(message)) => {
                self.skip(child, Some(parent), NotionSkip::NotShared, Some(message).filter(|m| !m.is_empty()));
                Ok(())
            }
            Err(Fail::Invalid(message)) => {
                self.skip(child, Some(parent), NotionSkip::Unreadable, Some(message).filter(|m| !m.is_empty()));
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// Reads what sits in the pages read so far, a level at a time.
    fn drain(&mut self) -> Res<()> {
        while let Some((child, source, depth, parent)) = self.queue.pop_front() {
            self.below(&child, &source, depth, &parent)?;
        }
        Ok(())
    }

    /// A database's columns and rows are kept whole, so it reads as a table; each row is a page of its own too.
    fn database(&mut self, data_source: &str, source: &str, parent: Option<&str>) -> Res<()> {
        if self.state.excluded.iter().any(|x| x == data_source) || !self.seen_dbs.insert(data_source.to_string()) {
            return Ok(());
        }
        let schema = self.client.data_source(data_source)?;
        let rows = self.client.rows(data_source, MAX_PAGES)?;
        self.shelf.write(&database_path(data_source), &json!({ "source": schema, "rows": rows }).to_string()).map_err(Fail::Other)?;
        let title = super::plain(&schema["title"]);
        let entry = NotionDbRef {
            id: data_source.to_string(),
            database: schema["parent"]["database_id"].as_str().unwrap_or_default().to_string(),
            title: if title.trim().is_empty() { t!("Untitled", "제목 없음") } else { title.trim().to_string() },
            icon: view::icon_of(&schema),
            source: source.to_string(),
            parent: parent.map(String::from),
            rows: rows.len() as u32,
        };
        self.state.databases.insert(data_source.to_string(), entry);
        let above = format!("db:{data_source}");
        for row in rows {
            let id = row["id"].as_str().unwrap_or_default().to_string();
            self.titles.insert(id.clone(), super::page_title(&row));
            self.now_at(&id, Some(&above));
            let read = self.page(&id, source, DEPTH, Some(row), Some(&above));
            self.soft(&id, &above, read)?;
        }
        Ok(())
    }
}

/// A page id out of a Notion address: the 32 hex digits its last part ends in.
fn linked_id(href: &str) -> Option<String> {
    let rest = ["https://www.notion.so/", "https://notion.so/", "https://app.notion.com/", "https://www.notion.com/", "/"].iter().find_map(|at| href.strip_prefix(at))?;
    let last = rest.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let hex: String = last.chars().filter(|c| *c != '-').collect();
    let id = hex.get(hex.len().checked_sub(32)?..)?;
    id.chars().all(|c| c.is_ascii_hexdigit()).then(|| format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]).to_lowercase())
}

/// What a page leads to: first what sits in it (sub-pages and databases at the top, inside columns, toggles and synced blocks),
/// then what it only points at (link blocks, page mentions and links to Notion pages in its text). Databases are `db:` and the database's id.
pub fn edges(blocks: &[Value]) -> (Vec<String>, Vec<String>) {
    fn walk(blocks: &[Value], inside: &mut Vec<String>, links: &mut Vec<String>) {
        for b in blocks {
            let kind = b["type"].as_str().unwrap_or_default();
            match kind {
                "child_page" => inside.extend(b["id"].as_str().map(String::from)),
                "child_database" => inside.extend(b["id"].as_str().map(|i| format!("db:{i}"))),
                "link_to_page" => links.extend(b[kind]["page_id"].as_str().map(String::from).or_else(|| b[kind]["database_id"].as_str().map(|i| format!("db:{i}")))),
                _ => {
                    for r in b[kind]["rich_text"].as_array().into_iter().flatten() {
                        let mention = &r["mention"];
                        let to = mention["page"]["id"].as_str().map(String::from).or_else(|| mention["database"]["id"].as_str().map(|i| format!("db:{i}")));
                        links.extend(to.or_else(|| r["href"].as_str().or_else(|| r["text"]["link"]["url"].as_str()).and_then(linked_id)));
                    }
                    walk(b[kind]["children"].as_array().map(Vec::as_slice).unwrap_or(&[]), inside, links);
                }
            }
        }
    }
    let (mut inside, mut links) = (Vec::new(), Vec::new());
    walk(blocks, &mut inside, &mut links);
    let mut seen = HashSet::new();
    inside.retain(|id| seen.insert(id.clone()));
    links.retain(|id| seen.insert(id.clone()));
    (inside, links)
}

/// The titles of the sub-pages and databases in a page, by id, as their blocks carry them.
fn name_sub_pages(blocks: &[Value], titles: &mut HashMap<String, String>) {
    for b in blocks {
        let kind = b["type"].as_str().unwrap_or_default();
        if let (Some(id), Some(title)) = (b["id"].as_str(), b[kind]["title"].as_str().filter(|t| !t.is_empty())) {
            titles.insert(id.to_string(), title.to_string());
        }
        name_sub_pages(b[kind]["children"].as_array().map(Vec::as_slice).unwrap_or(&[]), titles);
    }
}

/// Everything a page leads to, what sits in it first.
pub fn below(blocks: &[Value]) -> Vec<String> {
    let (inside, links) = edges(blocks);
    inside.into_iter().chain(links).collect()
}

/// What is shared, by id, with the page or database each object sits in when that is shared too.
struct Shared<'a> {
    by_id: HashMap<String, &'a Value>,
    source_of: HashMap<&'a str, String>,
}

fn id_of(o: &Value) -> String {
    o["id"].as_str().unwrap_or_default().to_string()
}

fn is_page(o: &Value) -> bool {
    o["object"] == "page"
}

impl<'a> Shared<'a> {
    fn new(shared: &'a [Value]) -> Self {
        Self { by_id: shared.iter().map(|o| (id_of(o), o)).collect(), source_of: shared.iter().filter(|o| !is_page(o)).filter_map(|o| Some((o["parent"]["database_id"].as_str()?, id_of(o)))).collect() }
    }

    /// The page a shared object sits in, or (with `true`) the database a row belongs to.
    fn above(&self, o: &Value) -> Option<(String, bool)> {
        let parent = if is_page(o) { &o["parent"] } else { &o["database_parent"] };
        let page = parent["page_id"].as_str().filter(|p| self.by_id.get(*p).is_some_and(|x| is_page(x))).map(|p| (p.to_string(), false));
        let row_of = || parent["data_source_id"].as_str().filter(|s| self.by_id.contains_key(*s)).map(String::from).or_else(|| parent["database_id"].as_str().and_then(|d| self.source_of.get(d).cloned()));
        page.or_else(|| row_of().filter(|_| is_page(o)).map(|s| (s, true)))
    }

    fn is_row(&self, o: &Value) -> bool {
        self.above(o).is_some_and(|(_, row)| row)
    }

    /// The nearest thing above that a tree shows: rows are folded into their database.
    fn shown_above(&self, o: &Value) -> Option<String> {
        let (up, row) = self.above(o)?;
        if row {
            return Some(up);
        }
        let page = self.by_id.get(&up)?;
        if self.is_row(page) { self.above(page).map(|(db, _)| db) } else { Some(up) }
    }
}

/// Everything shared as the tree a person chooses from: pages under the page they sit in, databases with their rows counted and not listed.
/// `picked` says which of them are read now.
pub fn shared_tree(shared: &[Value], state: &NotionState) -> Vec<NotionSharedItem> {
    let all = Shared::new(shared);
    let mut items: Vec<NotionSharedItem> = Vec::new();
    for o in shared.iter().filter(|o| !all.is_row(o)) {
        let Some(i) = super::item(o) else { continue };
        let rows = if is_page(o) { 0 } else { shared.iter().filter(|r| all.above(r) == Some((i.id.clone(), true))).count() as u32 };
        items.push(NotionSharedItem { id: i.id, kind: i.kind, title: i.title, icon: view::icon_of(o), url: i.url, parent: all.shown_above(o), rows, picked: false });
    }
    items.sort_by_key(|i| i.title.to_lowercase());
    // Nothing picked yet: everything is offered. Otherwise a page is read when it sits under a picked one and wasn't left out.
    let parents: HashMap<String, Option<String>> = items.iter().map(|i| (i.id.clone(), i.parent.clone())).collect();
    for item in items.iter_mut() {
        let mut at = Some(item.id.clone());
        let mut hops = 0;
        item.picked = state.sources.is_empty();
        while let Some(id) = at.take().filter(|_| hops < 32 && !state.sources.is_empty()) {
            if state.excluded.contains(&id) {
                break;
            }
            if state.sources.iter().any(|s| s.id == id) {
                item.picked = true;
                break;
            }
            at = parents.get(&id).cloned().flatten();
            hops += 1;
        }
    }
    items
}

/// What to read for the ticked pages and databases of that tree: the sources to pick, and everything else shared, which is then never read.
/// A database's rows go with it.
pub fn pick(shared: &[Value], ticked: &[String]) -> (Vec<NotionPlace>, Vec<String>) {
    let all = Shared::new(shared);
    let wanted = |o: &Value| match all.above(o) {
        Some((db, true)) => ticked.contains(&db),
        _ => ticked.contains(&id_of(o)),
    };
    let (taken, left): (Vec<Value>, Vec<Value>) = shared.iter().cloned().partition(wanted);
    (roots(&taken), left.iter().map(id_of).collect())
}

/// Of everything shared with the integration, the pages and databases to pick so that a sync reads all of it:
/// what sits at the top, and what sits too far below a picked page for the reader to get to on its way down.
pub fn roots(shared: &[Value]) -> Vec<NotionPlace> {
    let all = Shared::new(shared);
    let (by_id, above) = (&all.by_id, |o: &Value| all.above(o));
    // How many pages down from a picked one the reader is when it gets to this page; 0 is a page to pick.
    let mut depths: HashMap<String, u32> = HashMap::new();
    for o in shared.iter().filter(|o| is_page(o)) {
        let mut chain = vec![id_of(o)];
        let mut base = None;
        while base.is_none() {
            let at = &chain[chain.len() - 1];
            base = match depths.get(at).copied() {
                Some(d) => Some(d),
                None => match above(by_id[at]) {
                    Some((_, true)) => Some(DEPTH),
                    Some((up, false)) if !chain.contains(&up) => {
                        chain.push(up);
                        None
                    }
                    _ => Some(0),
                },
            };
        }
        let mut depth = base.unwrap_or(0);
        depths.insert(chain.pop().unwrap_or_default(), depth);
        while let Some(id) = chain.pop() {
            depth = if depth < DEPTH { depth + 1 } else { 0 };
            depths.insert(id, depth);
        }
    }
    let mut picked: Vec<(u8, NotionPlace)> = Vec::new();
    for o in shared {
        let up = above(o);
        let pick = if is_page(o) { depths.get(&id_of(o)) == Some(&0) } else { up.as_ref().is_none_or(|(page, _)| depths.get(page).copied().unwrap_or(0) >= DEPTH) };
        // What sits at the top of the workspace is read first, so a page reached from it nests under it before it is read on its own.
        let parent = if is_page(o) { &o["parent"] } else { &o["database_parent"] };
        let tier = if up.is_some() { 2 } else if parent["type"] == "workspace" { 0 } else { 1 };
        if let Some(i) = super::item(o).filter(|_| pick) {
            picked.push((tier, NotionPlace { id: i.id, kind: i.kind, title: i.title, url: i.url }));
        }
    }
    picked.sort_by_key(|(tier, p)| (*tier, p.title.to_lowercase()));
    picked.into_iter().map(|(_, p)| p).collect()
}

/// Reads every picked source: new pages come in, pages edited in Notion are read again, and the rest cost one request each.
/// A copy changed here is never replaced; Notion's version waits beside it until someone picks one.
pub fn sync(client: &Client, state: &mut NotionState, shelf: &dyn Shelf, head: &str, now: i64) -> Res<SyncReport> {
    read(client, state, shelf, head, now, false)
}

/// The same, but every page is walked again even when its edit time didn't move: a page added below one may not move that time.
pub fn sync_all(client: &Client, state: &mut NotionState, shelf: &dyn Shelf, head: &str, now: i64) -> Res<SyncReport> {
    read(client, state, shelf, head, now, true)
}

fn read(client: &Client, state: &mut NotionState, shelf: &dyn Shelf, head: &str, now: i64, full: bool) -> Res<SyncReport> {
    state.issue = None;
    let sources = state.sources.clone();
    let titles = state.skipped.iter().filter_map(|s| Some((s.id.trim_start_matches("db:").to_string(), s.title.clone()?))).collect();
    let mut run = Run { client, state, shelf, head, now, seen: HashSet::new(), seen_dbs: HashSet::new(), report: SyncReport::default(), full, linked: Vec::new(), queue: VecDeque::new(), skipped: Vec::new(), titles };
    let mut finished: Vec<String> = Vec::new();
    for s in &sources {
        run.titles.insert(s.id.clone(), s.title.clone());
        run.now_at(&s.id, None);
        let read = match s.kind {
            NotionKind::Page => run.page(&s.id, &s.id, 0, None, None),
            NotionKind::Database => run.database(&s.id, &s.id, None),
        };
        run.drain()?;
        match read {
            Ok(()) => finished.push(s.id.clone()),
            Err(Fail::NotShared(_)) => {
                let issue = Fail::NotShared(t!("“{}” isn't shared with the integration any more, or was deleted.", "“{}”이(가) 더 이상 통합과 공유되지 않거나 삭제됐어요.", s.title)).issue(Some(&s.title));
                run.state.issue = Some(issue);
            }
            // One picked page or database Notion won't give doesn't keep the others from being read.
            Err(Fail::Invalid(message)) => run.state.issue = Some(Fail::Invalid(message).issue(Some(&s.title))),
            Err(e) => return Err(e),
        }
    }
    while !run.linked.is_empty() {
        let (child, source, depth, parent) = run.linked.remove(0);
        run.below(&child, &source, depth, &parent)?;
        run.drain()?;
    }
    // A page noted on one way down and read on another was read.
    let mut noted = HashSet::new();
    let skipped: Vec<NotionSkipped> = std::mem::take(&mut run.skipped).into_iter().filter(|s| !run.seen.contains(&s.id) && noted.insert(s.id.clone())).collect();
    let (seen, seen_dbs, mut report) = (run.seen, run.seen_dbs, run.report);
    for (id, db) in state.databases.clone() {
        let picked = sources.iter().any(|s| s.id == db.source);
        if !picked || (finished.contains(&db.source) && !seen_dbs.contains(&id)) {
            shelf.remove(&database_path(&id));
            state.databases.remove(&id);
        }
    }
    for (id, doc) in state.docs.clone() {
        let picked = sources.iter().any(|s| s.id == doc.source);
        if picked && (!finished.contains(&doc.source) || seen.contains(&id)) {
            continue;
        }
        let untouched = shelf.read(&doc.path).is_none_or(|t| text_hash(&t) == doc.hash);
        if !picked || untouched {
            shelf.remove(&doc.path);
            shelf.remove(&theirs_path(&doc.path));
            shelf.remove(&blocks_path(&doc.path));
            shelf.remove(&mine_path(&doc.path));
            shelf.remove(&names_path(&doc.path));
            state.docs.remove(&id);
            report.removed += 1;
        } else if let Some(d) = state.docs.get_mut(&id) {
            d.state = NotionSync::Gone;
        }
    }
    state.skipped = skipped;
    state.at = None;
    state.synced_ms = Some(now);
    Ok(report)
}

/// How a doc read from Notion stands, for showing: changed here when its text is no longer what was read.
/// While a sync runs it writes a page's text before it saves that page's hash, so the comparison waits for the sync to end;
/// otherwise every page the sync just read again would show as changed here until it was done.
pub fn shown(doc: &NotionDoc, local: Option<&str>, syncing: bool) -> NotionSync {
    if syncing || matches!(doc.state, NotionSync::ChangedInNotion | NotionSync::Gone) {
        return doc.state;
    }
    match local {
        Some(text) if text_hash(text) == doc.hash => NotionSync::Current,
        _ => NotionSync::ChangedHere,
    }
}

/// Both versions of a doc whose page changed in Notion.
pub fn diff(state: &NotionState, shelf: &dyn Shelf, path: &str) -> Option<NotionDiff> {
    let (title, url) = match state.docs.values().find(|d| d.path == path) {
        Some(d) => (d.title.clone(), d.url.clone()),
        None => state.published.get(path).map(|p| (p.title.clone(), p.url.clone()))?,
    };
    Some(NotionDiff { path: path.to_string(), title, url, mine: shelf.read(path).unwrap_or_default(), theirs: shelf.read(&theirs_path(path))? })
}

/// Settles a doc that changed in Notion: their version replaces the copy here, or the copy here stays and goes out with the next publish.
pub fn resolve(state: &mut NotionState, shelf: &dyn Shelf, path: &str, how: NotionResolve, head: &str) -> Result<(), String> {
    let theirs = shelf.read(&theirs_path(path));
    if how == NotionResolve::Theirs {
        let text = theirs.ok_or_else(|| t!("Notion's version of {path} isn't here any more. Sync again.", "{path}의 Notion 버전이 더 이상 없어요. 다시 동기화해 주세요."))?;
        shelf.write(path, &text)?;
        let hash = text_hash(&text);
        if let Some(d) = state.docs.values_mut().find(|d| d.path == path) {
            d.hash = hash.clone();
            d.state = NotionSync::Current;
            d.head = head.to_string();
        }
        if let Some(p) = state.published.get_mut(path) {
            p.hash = hash;
            p.sent = text_hash(&md::to_markdown(&md::titled(path, &text).1));
            p.state = NotionSync::Current;
        }
    } else {
        if let Some(d) = state.docs.values_mut().find(|d| d.path == path) {
            d.state = NotionSync::ChangedHere;
        }
        if let Some(p) = state.published.get_mut(path) {
            p.state = NotionSync::ChangedHere;
            p.hash.clear();
        }
    }
    shelf.remove(&theirs_path(path));
    Ok(())
}
