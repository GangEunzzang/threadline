//! Reading picked spaces and pages in as docs. A page whose version number hasn't moved costs nothing beyond the listing.

use super::{adf, Client, Fail, Res, Shelf};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use tl_core::confluence::{adf_path, ConfluenceDoc, ConfluenceKind, ConfluenceState, DIR, MAX_PAGES};
use tl_core::notion::file_name;
use tl_core::t;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    /// Pages whose document was read; the rest were known to be unchanged from their version number.
    pub read: u32,
}

pub fn labels_of(page: &Value) -> Vec<String> {
    page["labels"]["results"].as_array().into_iter().flatten().filter_map(|l| l["name"].as_str().map(String::from)).collect()
}

/// Writes a page's document and its Markdown, and returns the doc entry for it.
/// Where a page being kept came in from, and when.
#[derive(Clone, Copy)]
pub struct From<'a> {
    pub source: &'a str,
    pub space: &'a str,
    pub head: &'a str,
    pub now: i64,
}

pub fn keep(client: &Client, state: &ConfluenceState, shelf: &dyn Shelf, page: &Value, from: From) -> Res<ConfluenceDoc> {
    let From { source, space, head, now } = from;
    let id = page["id"].as_str().unwrap_or_default().to_string();
    let title = page["title"].as_str().unwrap_or_default().trim().to_string();
    let title = if title.is_empty() { t!("Untitled", "제목 없음") } else { title };
    let old = state.docs.get(&id);
    let path = old.map(|d| d.path.clone()).unwrap_or_else(|| format!("{DIR}/{}", file_name(&title, &id)));
    let doc = adf::of_page(page);
    shelf.write(&adf_path(&path), &doc.to_string()).map_err(Fail::Other)?;
    shelf.write(&path, &adf::page_markdown(&title, &doc)).map_err(Fail::Other)?;
    let mut entry = entry(client, state, page, &path, source, space, now);
    entry.title = title;
    entry.labels = labels_of(page);
    entry.head = head.to_string();
    Ok(entry)
}

/// What a listing says about a page: where it sits and which version it is at.
fn entry(client: &Client, state: &ConfluenceState, page: &Value, path: &str, source: &str, space: &str, now: i64) -> ConfluenceDoc {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let author = text(&page["version"]["authorId"]);
    let old = state.docs.get(page["id"].as_str().unwrap_or_default());
    ConfluenceDoc {
        path: path.to_string(),
        page: text(&page["id"]),
        title: text(&page["title"]),
        url: client.web(&page["_links"]),
        source: source.to_string(),
        space: space.to_string(),
        parent: page["parentId"].as_str().filter(|p| !p.is_empty()).map(String::from),
        position: page["position"].as_i64().unwrap_or(0),
        version: page["version"]["number"].as_u64().unwrap_or(0) as u32,
        edited: text(&page["version"]["createdAt"]),
        editor: state.people.get(&author).cloned().unwrap_or(author),
        labels: old.map(|d| d.labels.clone()).unwrap_or_default(),
        synced_ms: now,
        head: old.map(|d| d.head.clone()).unwrap_or_default(),
    }
}

/// Reads every picked source: new pages come in, pages saved again in Confluence are read again, pages that are gone leave.
pub fn sync(client: &Client, state: &mut ConfluenceState, shelf: &dyn Shelf, head: &str, now: i64) -> Res<SyncReport> {
    state.issue = None;
    let mut report = SyncReport::default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut finished: Vec<String> = Vec::new();
    let mut spaces: BTreeMap<String, String> = BTreeMap::new();
    let mut authors: HashSet<String> = HashSet::new();
    for s in state.sources.clone() {
        let listed = match s.kind {
            ConfluenceKind::Space => client.space_pages(&s.id, MAX_PAGES),
            ConfluenceKind::Page => client.descendants(&s.id, MAX_PAGES).and_then(|mut ids| {
                ids.insert(0, s.id.clone());
                ids.truncate(MAX_PAGES);
                client.pages(&ids)
            }),
        };
        let pages = match listed {
            Ok(p) if !(p.is_empty() && s.kind == ConfluenceKind::Page) => p,
            Ok(_) | Err(Fail::NotFound(_)) => {
                state.issue = Some(Fail::NotFound(t!("“{}” is gone from Confluence, or this account can't see it any more.", "“{}”이(가) Confluence에서 사라졌거나 이 계정으로 더 이상 볼 수 없어요.", s.title)).issue(Some(&s.title)));
                continue;
            }
            Err(e) => return Err(e),
        };
        for meta in &pages {
            let id = meta["id"].as_str().unwrap_or_default().to_string();
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }
            let space_id = meta["spaceId"].as_str().unwrap_or_default().to_string();
            let space = match s.kind {
                ConfluenceKind::Space => s.title.clone(),
                ConfluenceKind::Page => match spaces.get(&space_id) {
                    Some(name) => name.clone(),
                    None => {
                        let name = client.space(&space_id).map(|sp| sp.name).unwrap_or_default();
                        spaces.insert(space_id, name.clone());
                        name
                    }
                },
            };
            let version = meta["version"]["number"].as_u64().unwrap_or(0) as u32;
            let old = state.docs.get(&id).cloned();
            let same = old.as_ref().is_some_and(|d| d.version == version && shelf.read(&d.path).is_some() && shelf.read(&adf_path(&d.path)).is_some());
            let doc = match (&old, same) {
                (Some(d), true) => entry(client, state, meta, &d.path, &s.id, &space, d.synced_ms),
                _ => {
                    let full = match client.page(&id) {
                        Ok(p) => p,
                        Err(Fail::NotFound(_)) => {
                            seen.remove(&id);
                            continue;
                        }
                        Err(e) => return Err(e),
                    };
                    report.read += 1;
                    if old.is_some() { report.updated += 1 } else { report.added += 1 }
                    keep(client, state, shelf, &full, From { source: &s.id, space: &space, head, now })?
                }
            };
            if let Some(a) = meta["version"]["authorId"].as_str().filter(|a| !a.is_empty() && !state.people.contains_key(*a)) {
                authors.insert(a.to_string());
            }
            state.docs.insert(id, doc);
        }
        finished.push(s.id.clone());
    }
    if !authors.is_empty()
        && let Ok(found) = client.people(&authors.into_iter().collect::<Vec<_>>())
    {
        for d in state.docs.values_mut() {
            if let Some(name) = found.get(&d.editor) {
                d.editor = name.clone();
            }
        }
        state.people.extend(found);
    }
    for (id, doc) in state.docs.clone() {
        let picked = state.sources.iter().any(|s| s.id == doc.source);
        if picked && (!finished.contains(&doc.source) || seen.contains(&id)) {
            continue;
        }
        shelf.remove(&doc.path);
        shelf.remove(&adf_path(&doc.path));
        state.docs.remove(&id);
        report.removed += 1;
    }
    state.synced_ms = Some(now);
    Ok(report)
}
