//! Docs out to Notion: a plan first, then pages created or edited in place.

use super::sync::{settled, theirs_path, Shelf};
use super::{md, Client, Fail, Res};
use serde_json::{json, Value};
use tl_core::notion::{text_hash, NotionKind, NotionPlace, NotionPublished, NotionState, NotionSync, PlanAction, PlanItem, PublishKind, PublishPlan, PublishResult};
use tl_core::t;

/// A doc as it is here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalDoc {
    pub path: String,
    pub kind: PublishKind,
    pub text: String,
}

fn title_rich(title: &str) -> Value {
    json!([{ "type": "text", "text": { "content": title.chars().take(md::MAX_TEXT).collect::<String>() } }])
}

/// What one doc's publish would do, without touching Notion's content. With a client the page is looked at once, to see it is still there.
fn item(client: Option<&Client>, state: &NotionState, doc: &LocalDoc) -> Res<Option<PlanItem>> {
    let imported = state.docs.values().find(|d| d.path == doc.path);
    let setting = state.kinds.get(&doc.kind);
    let published = state.published.get(&doc.path);
    let (title, blocks) = md::titled(&doc.path, &doc.text);
    let n = md::count(&blocks);
    let requests = 2 + md::chunks(&blocks).len() as u32;
    let hash = text_hash(&doc.text);
    let mut it = PlanItem { path: doc.path.clone(), title, kind: doc.kind, action: PlanAction::Unchanged, blocks: n, requests, place: String::new(), url: None, note: None };
    if let Some(d) = imported {
        it.place = t!("The page it was read from", "가져온 원래 문서");
        it.url = Some(d.url.clone());
        it.action = if hash == d.hash { PlanAction::Unchanged } else { PlanAction::Update };
        if d.state == NotionSync::ChangedInNotion {
            it.note = Some(t!("Edited in Notion too. Publishing replaces those edits.", "Notion에서도 수정됐어요. 게시하면 그 수정을 덮어써요."));
        }
        return Ok(Some(it));
    }
    let place = setting.and_then(|s| s.place.as_ref());
    it.place = place.map(|p| p.title.clone()).unwrap_or_default();
    match published {
        Some(p) => {
            it.url = Some(p.url.clone());
            it.action = if hash == p.hash { PlanAction::Unchanged } else { PlanAction::Update };
            if p.linked && p.hash.is_empty() {
                it.note = Some(t!("Linked by you. Its content becomes this doc.", "직접 연결한 문서예요. 내용이 이 문서로 바뀌어요."));
            }
            if let Some(c) = client.filter(|_| it.action == PlanAction::Update) {
                match c.page(&p.page) {
                    Ok(page) if page["in_trash"].as_bool().unwrap_or(false) || page["archived"].as_bool().unwrap_or(false) => gone(&mut it, place),
                    Ok(page) => {
                        if !p.edited.is_empty() && page["last_edited_time"].as_str() != Some(p.edited.as_str()) {
                            it.note = Some(t!("Edited in Notion since the last publish. Publishing replaces those edits.", "마지막 게시 뒤 Notion에서 수정됐어요. 게시하면 그 수정을 덮어써요."));
                        }
                    }
                    Err(Fail::NotShared(_)) => gone(&mut it, place),
                    Err(e) => return Err(e),
                }
            }
        }
        None if setting.is_some_and(|s| s.on) => match place {
            Some(_) => it.action = PlanAction::Create,
            None => {
                it.action = PlanAction::Skip;
                it.note = Some(t!("Pick where this kind goes first.", "먼저 이 종류를 보낼 곳을 골라 주세요."));
            }
        },
        None => return Ok(None),
    }
    Ok(Some(it))
}

fn gone(it: &mut PlanItem, place: Option<&NotionPlace>) {
    it.url = None;
    match place {
        Some(_) => {
            it.action = PlanAction::Create;
            it.note = Some(t!("Its page is gone from Notion, so a new one is created.", "Notion에서 문서가 사라져서 새로 만들어요."));
        }
        None => {
            it.action = PlanAction::Skip;
            it.note = Some(t!("Its page is gone from Notion or no longer shared.", "Notion에서 문서가 사라졌거나 더 이상 공유되지 않아요."));
        }
    }
}

/// What publishing would do. `only` limits it to those docs; otherwise every doc of a kind that is switched on, and every doc already published.
pub fn plan(client: Option<&Client>, state: &NotionState, docs: &[LocalDoc], only: Option<&[String]>) -> PublishPlan {
    let mut out = PublishPlan::default();
    for doc in docs.iter().filter(|d| only.is_none_or(|o| o.contains(&d.path))) {
        let imported = state.docs.values().any(|d| d.path == doc.path);
        if imported && only.is_none() {
            continue;
        }
        if !imported && only.is_none() && !state.kinds.get(&doc.kind).is_some_and(|s| s.on) {
            continue;
        }
        match item(client, state, doc) {
            Ok(Some(it)) => {
                match it.action {
                    PlanAction::Create => out.creates += 1,
                    PlanAction::Update => out.updates += 1,
                    PlanAction::Unchanged => out.unchanged += 1,
                    PlanAction::Skip => out.skipped += 1,
                }
                out.items.push(it);
            }
            Ok(None) => {}
            Err(e) => {
                out.issue = Some(e.issue(None));
                break;
            }
        }
    }
    out
}

/// Adds block trees below `parent`, in requests that fit Notion's limits; trees deeper than one request may carry are finished block by block.
pub fn append_tree(client: &Client, parent: &str, blocks: &[Value], after: Option<&str>) -> Res<Option<String>> {
    let mut last = after.map(String::from);
    let placed = after.is_some();
    let shallow: Vec<Value> = blocks
        .iter()
        .map(|b| {
            if md::depth(b) <= md::MAX_NEST {
                return b.clone();
            }
            let kind = b["type"].as_str().unwrap_or_default();
            let mut top = b.clone();
            if let Some(o) = top[kind].as_object_mut() {
                o.remove("children");
            }
            top
        })
        .collect();
    let mut at = 0;
    for chunk in md::chunks(&shallow) {
        let ids = client.append(parent, &chunk, if placed { last.as_deref() } else { None })?;
        for (i, id) in ids.iter().enumerate() {
            let full = &blocks[at + i];
            if md::depth(full) > md::MAX_NEST {
                let kind = full["type"].as_str().unwrap_or_default();
                append_tree(client, id, full[kind]["children"].as_array().map(Vec::as_slice).unwrap_or(&[]), None)?;
            }
        }
        at += chunk.len();
        last = ids.last().cloned().or(last);
    }
    Ok(last)
}

/// How an in-place edit went: blocks left as they were, removed and added.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    pub kept: u32,
    pub removed: u32,
    pub added: u32,
}

fn sig(block: &Value) -> String {
    md::to_markdown(std::slice::from_ref(block)).trim().to_string()
}

/// Makes a page's blocks match `blocks` by replacing only the run that differs. Blocks before and after it are not touched, so comments on them stay;
/// sub-pages, databases and blocks that have no Markdown form are never removed.
pub fn update_in_place(client: &Client, page: &str, blocks: &[Value]) -> Res<Edit> {
    let remote = client.tree(page)?;
    let old: Vec<(String, String)> = remote.iter().filter(|b| !matches!(b["type"].as_str(), Some("child_page" | "child_database"))).map(|b| (b["id"].as_str().unwrap_or_default().to_string(), sig(b))).filter(|(_, s)| !s.is_empty()).collect();
    let new: Vec<String> = blocks.iter().map(sig).collect();
    let mut head = 0;
    while head < old.len() && head < new.len() && old[head].1 == new[head] {
        head += 1;
    }
    let mut tail = 0;
    while tail < old.len() - head && tail < new.len() - head && old[old.len() - 1 - tail].1 == new[new.len() - 1 - tail] {
        tail += 1;
    }
    // New blocks can go after a kept block or at the end, not before the first one.
    if head == 0 && tail > 0 && new.len() > tail {
        tail = 0;
    }
    for (id, _) in &old[head..old.len() - tail] {
        client.delete_block(id)?;
    }
    let fresh = &blocks[head..new.len() - tail];
    if !fresh.is_empty() {
        append_tree(client, page, fresh, head.checked_sub(1).map(|i| old[i].0.as_str()))?;
    }
    Ok(Edit { kept: (head + tail) as u32, removed: (old.len() - head - tail) as u32, added: fresh.len() as u32 })
}

pub fn create(client: &Client, place: &NotionPlace, title: &str) -> Res<Value> {
    match place.kind {
        NotionKind::Page => client.create_page(json!({ "type": "page_id", "page_id": place.id }), json!({ "title": { "title": title_rich(title) } })),
        NotionKind::Database => {
            let source = client.data_source(&place.id)?;
            let name = source["properties"].as_object().into_iter().flatten().find(|(_, p)| p["type"] == "title").map(|(n, _)| n.clone()).unwrap_or_else(|| "Name".into());
            client.create_page(json!({ "type": "data_source_id", "data_source_id": place.id }), json!({ name: { "title": title_rich(title) } }))
        }
    }
}

fn rename(client: &Client, page: &str, title: &str) -> Res<Value> {
    let now = client.page(page)?;
    let name = now["properties"].as_object().into_iter().flatten().find(|(_, p)| p["type"] == "title").map(|(n, _)| n.clone()).unwrap_or_else(|| "title".into());
    if super::page_title(&now) == title {
        return Ok(now);
    }
    client.update_page(page, json!({ "properties": { name: { "title": title_rich(title) } } }))
}

/// Publishes the named docs as the plan said: new pages under their destination, known pages edited in place.
/// A doc whose page can't be reached is listed as failed and the rest go on; a revoked token or a long rate limit stops the run.
pub fn publish(client: &Client, state: &mut NotionState, docs: &[LocalDoc], paths: &[String], shelf: &dyn Shelf, now: i64) -> Res<PublishResult> {
    let mut result = PublishResult { at_ms: now, ..PublishResult::default() };
    for doc in docs.iter().filter(|d| paths.contains(&d.path)) {
        let Some(it) = item(Some(client), state, doc)? else { continue };
        let (title, blocks) = md::titled(&doc.path, &doc.text);
        let imported = state.docs.values().find(|d| d.path == doc.path).map(|d| d.page.clone());
        let known = imported.clone().or_else(|| state.published.get(&doc.path).filter(|_| it.action == PlanAction::Update).map(|p| p.page.clone()));
        let done: Res<(String, String, bool)> = (|| match (&it.action, &known) {
            (PlanAction::Update, Some(page)) => {
                let p = rename(client, page, &title)?;
                update_in_place(client, page, &blocks)?;
                Ok((page.clone(), p["url"].as_str().unwrap_or_default().to_string(), false))
            }
            (PlanAction::Create, _) => {
                let place = state.kinds.get(&doc.kind).and_then(|s| s.place.clone()).ok_or(Fail::Other(t!("Pick where this kind goes first.", "먼저 이 종류를 보낼 곳을 골라 주세요.")))?;
                let p = create(client, &place, &title)?;
                let id = p["id"].as_str().unwrap_or_default().to_string();
                append_tree(client, &id, &blocks, None)?;
                Ok((id, p["url"].as_str().unwrap_or_default().to_string(), true))
            }
            _ => Err(Fail::Other(String::new())),
        })();
        let (page, url, created) = match done {
            Ok(d) => d,
            Err(Fail::Other(m)) if m.is_empty() => continue,
            Err(Fail::NotShared(m)) | Err(Fail::Other(m)) => {
                result.failed.push(format!("{title}: {m}"));
                continue;
            }
            Err(e) => {
                state.last_publish = Some(result);
                return Err(e);
            }
        };
        // What Notion gives back is what a later check compares against, so its own rewording of blocks never reads as a teammate's edit.
        let sent = client.tree(&page).map(|b| text_hash(&md::to_markdown(&b))).unwrap_or_default();
        let edited = client.page(&page).ok().and_then(|p| p["last_edited_time"].as_str().map(String::from)).unwrap_or_default();
        let hash = text_hash(&doc.text);
        shelf.remove(&theirs_path(&doc.path));
        if imported.is_some() {
            if let Some(d) = state.docs.values_mut().find(|d| d.path == doc.path) {
                d.hash = hash;
                d.edited = edited;
                d.synced_ms = now;
                d.state = NotionSync::Current;
            }
        } else {
            let linked = state.published.get(&doc.path).is_some_and(|p| p.linked) && !created;
            state.published.insert(doc.path.clone(), NotionPublished { path: doc.path.clone(), page, url, title, hash, edited, published_ms: now, linked, sent, checked_ms: now, state: NotionSync::Current });
        }
        if created { result.created += 1 } else { result.updated += 1 }
    }
    state.last_publish = Some(result.clone());
    Ok(result)
}

/// Links a doc to a page that already exists; the next publish makes that page's content the doc's.
pub fn link(client: &Client, state: &mut NotionState, path: &str, page: &str) -> Res<()> {
    let p = client.page(page)?;
    state.published.insert(path.to_string(), NotionPublished { path: path.to_string(), page: p["id"].as_str().unwrap_or(page).to_string(), url: p["url"].as_str().unwrap_or_default().to_string(), title: super::page_title(&p), linked: true, ..NotionPublished::default() });
    Ok(())
}

/// Looks at every published page: one a teammate edited since is kept beside the doc as Notion's version, one that is gone is marked.
pub fn check_published(client: &Client, state: &mut NotionState, shelf: &dyn Shelf, now: i64) -> Res<u32> {
    let mut changed = 0;
    for (path, p) in state.published.clone() {
        if p.hash.is_empty() && p.sent.is_empty() {
            continue;
        }
        let page = match client.page(&p.page) {
            Ok(page) if !page["in_trash"].as_bool().unwrap_or(false) && !page["archived"].as_bool().unwrap_or(false) => page,
            Ok(_) | Err(Fail::NotShared(_)) => {
                if let Some(e) = state.published.get_mut(&path) {
                    e.state = NotionSync::Gone;
                }
                continue;
            }
            Err(e) => return Err(e),
        };
        let edited = page["last_edited_time"].as_str().unwrap_or_default().to_string();
        if edited == p.edited && settled(&p.edited, p.checked_ms) {
            continue;
        }
        let body = md::to_markdown(&client.tree(&p.page)?);
        let Some(e) = state.published.get_mut(&path) else { continue };
        e.edited = edited;
        e.checked_ms = now;
        if text_hash(&body) != p.sent {
            let title = super::page_title(&page);
            shelf.write(&theirs_path(&path), &format!("# {title}\n\n{body}")).map_err(Fail::Other)?;
            if e.state != NotionSync::ChangedInNotion {
                changed += 1;
            }
            e.state = NotionSync::ChangedInNotion;
            e.sent = text_hash(&body);
        }
    }
    Ok(changed)
}

/// Where each published doc stands, from the text it has now.
pub fn settle(state: &mut NotionState, read: &dyn Fn(&str) -> Option<String>) {
    for p in state.published.values_mut() {
        if matches!(p.state, NotionSync::ChangedInNotion | NotionSync::Gone) {
            continue;
        }
        p.state = match read(&p.path) {
            Some(t) if text_hash(&t) == p.hash => NotionSync::Current,
            _ => NotionSync::ChangedHere,
        };
    }
}
