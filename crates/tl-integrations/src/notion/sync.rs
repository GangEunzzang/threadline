//! Reading picked pages and databases in as docs, and telling which side changed since.

use super::{md, Client, Fail, Res};
use serde_json::Value;
use std::collections::HashSet;
use tl_core::notion::{file_name, text_hash, NotionDiff, NotionDoc, NotionKind, NotionResolve, NotionState, NotionSync, DEPTH, DIR, MAX_PAGES};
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

pub(crate) fn settled(edited: &str, seen_ms: i64) -> bool {
    crate::http::parse_time(edited).is_some_and(|at| seen_ms - at >= SETTLE_MS)
}

struct Run<'a> {
    client: &'a Client,
    state: &'a mut NotionState,
    shelf: &'a dyn Shelf,
    head: &'a str,
    now: i64,
    seen: HashSet<String>,
    report: SyncReport,
}

impl Run<'_> {
    fn page(&mut self, id: &str, source: &str, depth: u32, known: Option<Value>) -> Res<()> {
        if self.seen.contains(id) || self.seen.len() >= MAX_PAGES {
            return Ok(());
        }
        let page = match known {
            Some(p) => p,
            None => self.client.page(id)?,
        };
        if page["in_trash"].as_bool().unwrap_or(false) || page["archived"].as_bool().unwrap_or(false) {
            return Ok(());
        }
        self.seen.insert(id.to_string());
        let edited = page["last_edited_time"].as_str().unwrap_or_default().to_string();
        let old = self.state.docs.get(id).cloned();
        let local = old.as_ref().and_then(|d| self.shelf.read(&d.path));
        let same = old.as_ref().is_some_and(|d| d.edited == edited && settled(&d.edited, d.synced_ms)) && local.is_some();
        let children = match (&old, &local) {
            (Some(d), Some(l)) if same => {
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
                }
                d.children.clone()
            }
            _ => {
                let blocks = self.client.tree(id)?;
                self.report.read += 1;
                let children: Vec<String> = blocks
                    .iter()
                    .filter_map(|b| match b["type"].as_str() {
                        Some("child_page") => b["id"].as_str().map(String::from),
                        Some("child_database") => b["id"].as_str().map(|i| format!("db:{i}")),
                        _ => None,
                    })
                    .collect();
                let text = md::page_markdown(&page, &blocks);
                let title = super::page_title(&page);
                let path = old.as_ref().map(|d| d.path.clone()).unwrap_or_else(|| format!("{DIR}/{}", file_name(&title, id)));
                let hash = text_hash(&text);
                let mut doc = NotionDoc { path: path.clone(), page: id.to_string(), title, url: page["url"].as_str().unwrap_or_default().to_string(), source: source.to_string(), edited, synced_ms: self.now, hash: hash.clone(), state: NotionSync::Current, children: children.clone(), head: self.head.to_string() };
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
                children
            }
        };
        if depth >= DEPTH {
            return Ok(());
        }
        for child in children {
            let read = match child.strip_prefix("db:") {
                Some(db) => self.client.data_source_of(db).and_then(|ds| self.database(&ds, source)),
                None => self.page(&child, source, depth + 1, None),
            };
            match read {
                // A page below that isn't shared, or was deleted, is simply not a doc here.
                Ok(()) | Err(Fail::NotShared(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn database(&mut self, data_source: &str, source: &str) -> Res<()> {
        for row in self.client.rows(data_source, MAX_PAGES)? {
            let id = row["id"].as_str().unwrap_or_default().to_string();
            self.page(&id, source, DEPTH, Some(row))?;
        }
        Ok(())
    }
}

/// Reads every picked source: new pages come in, pages edited in Notion are read again, and the rest cost one request each.
/// A copy changed here is never replaced; Notion's version waits beside it until someone picks one.
pub fn sync(client: &Client, state: &mut NotionState, shelf: &dyn Shelf, head: &str, now: i64) -> Res<SyncReport> {
    state.issue = None;
    let sources = state.sources.clone();
    let mut run = Run { client, state, shelf, head, now, seen: HashSet::new(), report: SyncReport::default() };
    let mut finished: Vec<String> = Vec::new();
    for s in &sources {
        let read = match s.kind {
            NotionKind::Page => run.page(&s.id, &s.id, 0, None),
            NotionKind::Database => run.database(&s.id, &s.id),
        };
        match read {
            Ok(()) => finished.push(s.id.clone()),
            Err(Fail::NotShared(_)) => {
                let issue = Fail::NotShared(t!("“{}” isn't shared with the integration any more, or was deleted.", "“{}”이(가) 더 이상 통합과 공유되지 않거나 삭제됐어요.", s.title)).issue(Some(&s.title));
                run.state.issue = Some(issue);
            }
            Err(e) => return Err(e),
        }
    }
    let (seen, mut report) = (run.seen, run.report);
    for (id, doc) in state.docs.clone() {
        let picked = sources.iter().any(|s| s.id == doc.source);
        if picked && (!finished.contains(&doc.source) || seen.contains(&id)) {
            continue;
        }
        let untouched = shelf.read(&doc.path).is_none_or(|t| text_hash(&t) == doc.hash);
        if !picked || untouched {
            shelf.remove(&doc.path);
            shelf.remove(&theirs_path(&doc.path));
            state.docs.remove(&id);
            report.removed += 1;
        } else if let Some(d) = state.docs.get_mut(&id) {
            d.state = NotionSync::Gone;
        }
    }
    state.synced_ms = Some(now);
    Ok(report)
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
