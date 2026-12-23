//! A stand-in Notion for tests: pages, blocks, data sources, search, pagination, limits and errors, all in memory.

use crate::http::{Http, Request, Response};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use tl_core::ports::PortResult;

pub const TOKEN: &str = "ntn_test";

#[derive(Default)]
pub struct World {
    pub pages: BTreeMap<String, Value>,
    pub blocks: HashMap<String, Value>,
    pub kids: HashMap<String, Vec<String>>,
    /// Data source id → (title, database id).
    pub sources: BTreeMap<String, (String, String)>,
    pub hidden: Vec<String>,
    /// Databases that are linked views: Notion describes them with no data source, or refuses them.
    pub linked: Vec<String>,
    pub refused: Vec<String>,
    pub seq: u64,
    pub minute: u32,
    /// The next this many requests are answered 429.
    pub limit_next: u32,
    pub retry_after: u64,
    pub revoked: bool,
    /// The integration lacks the capabilities to change content.
    pub read_only: bool,
    /// A refresh token the sign-in endpoint takes once, bringing a revoked token back.
    pub refresh: Option<String>,
    pub page_size: usize,
    pub log: Vec<String>,
}

#[derive(Default)]
pub struct FakeNotion(pub Mutex<World>);

fn text(s: &str) -> Value {
    json!([{ "type": "text", "text": { "content": s }, "plain_text": s, "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" }, "href": null }])
}

fn filled(rich: &Value) -> Value {
    Value::Array(
        rich.as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                let mut r = r.clone();
                let content = r["text"]["content"].as_str().unwrap_or_default().to_string();
                r["plain_text"] = content.into();
                r["href"] = r["text"]["link"]["url"].clone();
                let mut a = json!({ "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" });
                for (k, v) in r["annotations"].as_object().into_iter().flatten() {
                    a[k] = v.clone();
                }
                r["annotations"] = a;
                r
            })
            .collect(),
    )
}

impl World {
    fn id(&mut self, prefix: &str) -> String {
        self.seq += 1;
        format!("{prefix}{:08}-0000-4000-8000-000000000000", self.seq)
    }

    pub fn stamp(&self) -> String {
        format!("2026-01-01T00:{:02}:00.000Z", self.minute)
    }

    /// Time moves on a minute, as it does between a teammate's edits.
    pub fn tick(&mut self) {
        self.minute += 1;
    }

    pub fn add_page(&mut self, title: &str, parent: Value, markdown: &str) -> String {
        let id = self.id("a");
        let page = json!({ "object": "page", "id": id, "url": format!("https://www.notion.so/{}", id.replace('-', "")), "last_edited_time": self.stamp(), "in_trash": false, "parent": parent, "properties": { "title": { "id": "title", "type": "title", "title": text(title) } } });
        self.pages.insert(id.clone(), page);
        for b in super::md::to_blocks(markdown) {
            self.insert(&id, &b, None, 0).expect("valid blocks");
        }
        if let Some(p) = parent_page(&self.pages[&id]) {
            let block = json!({ "object": "block", "id": id, "type": "child_page", "has_children": false, "child_page": { "title": title } });
            self.blocks.insert(format!("ref-{id}"), block);
            self.kids.entry(p).or_default().push(format!("ref-{id}"));
        }
        id
    }

    /// A page that sits inside a block of another page (a column, a toggle) and names that block as its parent, as Notion does.
    pub fn add_page_in(&mut self, title: &str, block: &str, markdown: &str) -> String {
        let id = self.add_page(title, json!({ "type": "block_id", "block_id": block }), markdown);
        self.blocks.insert(format!("ref-{id}"), json!({ "object": "block", "id": id, "type": "child_page", "has_children": true, "child_page": { "title": title } }));
        self.kids.entry(block.to_string()).or_default().push(format!("ref-{id}"));
        if let Some(b) = self.blocks.get_mut(block) {
            b["has_children"] = true.into();
        }
        id
    }

    pub fn add_source(&mut self, title: &str) -> String {
        let (ds, db) = (self.id("d"), self.id("b"));
        self.sources.insert(ds.clone(), (title.to_string(), db));
        ds
    }

    pub fn add_row(&mut self, source: &str, name: &str, props: Value, markdown: &str) -> String {
        let id = self.add_page(name, json!({ "type": "data_source_id", "data_source_id": source }), markdown);
        let page = self.pages.get_mut(&id).expect("row");
        let title = page["properties"]["title"].take();
        page["properties"] = props;
        page["properties"]["Name"] = title;
        id
    }

    /// A teammate rewrites a page in Notion.
    pub fn edit(&mut self, page: &str, markdown: &str) {
        self.tick();
        for k in self.kids.remove(page).unwrap_or_default() {
            if self.blocks.get(&k).is_some_and(|b| b["type"] == "child_page") {
                self.kids.entry(page.to_string()).or_default().push(k);
            }
        }
        for b in super::md::to_blocks(markdown) {
            self.insert(page, &b, None, 0).expect("valid blocks");
        }
        self.touch(page);
    }

    fn touch(&mut self, block: &str) {
        let mut at = block.to_string();
        for _ in 0..20 {
            if let Some(p) = self.pages.get_mut(&at) {
                p["last_edited_time"] = format!("2026-01-01T00:{:02}:00.000Z", self.minute).into();
                return;
            }
            match self.blocks.get(&at).and_then(|b| b["parent"].as_str().map(String::from)) {
                Some(p) => at = p,
                None => return,
            }
        }
    }

    pub fn insert(&mut self, parent: &str, block: &Value, after: Option<&str>, depth: u32) -> Result<String, String> {
        if depth > 2 {
            return Err("children nested more than two levels deep in one request".into());
        }
        let kind = block["type"].as_str().ok_or("block without a type")?.to_string();
        let mut body = block[kind.as_str()].clone();
        let children = body.as_object_mut().and_then(|o| o.remove("children")).and_then(|c| c.as_array().cloned()).unwrap_or_default();
        if children.len() > 100 {
            return Err("children should be ≤ 100".into());
        }
        for key in ["rich_text", "caption"] {
            if let Some(rich) = body.get(key).filter(|r| r.is_array()).cloned() {
                if rich.as_array().is_some_and(|a| a.len() > 100 || a.iter().any(|r| r["text"]["content"].as_str().is_some_and(|c| c.chars().count() > 2000))) {
                    return Err("rich text is over the limit".into());
                }
                body[key] = filled(&rich);
            }
        }
        if let Some(cells) = body.get("cells").and_then(Value::as_array).cloned() {
            body["cells"] = Value::Array(cells.iter().map(filled).collect());
        }
        let id = self.id("c");
        self.blocks.insert(id.clone(), json!({ "object": "block", "id": id, "type": kind, "parent": parent, "has_children": !children.is_empty(), kind: body }));
        let list = self.kids.entry(parent.to_string()).or_default();
        match after.and_then(|a| list.iter().position(|k| k == a)) {
            Some(i) => list.insert(i + 1, id.clone()),
            None => list.push(id.clone()),
        }
        for c in &children {
            self.insert(&id, c, None, depth + 1)?;
        }
        Ok(id)
    }

    pub fn markdown(&self, page: &str) -> String {
        super::md::to_markdown(&self.tree(page))
    }

    fn tree(&self, id: &str) -> Vec<Value> {
        self.kids.get(id).into_iter().flatten().filter_map(|k| self.blocks.get(k)).map(|b| {
            let mut b = b.clone();
            let kind = b["type"].as_str().unwrap_or_default().to_string();
            let inner = self.tree(b["id"].as_str().unwrap_or_default());
            if !inner.is_empty() && kind != "child_page" {
                b[kind.as_str()]["children"] = Value::Array(inner);
            }
            b
        }).collect()
    }

    pub fn top_ids(&self, page: &str) -> Vec<String> {
        self.kids.get(page).cloned().unwrap_or_default()
    }

    pub fn count(&self, what: &str) -> usize {
        self.log.iter().filter(|l| l.contains(what)).count()
    }
}

fn parent_page(page: &Value) -> Option<String> {
    page["parent"]["page_id"].as_str().map(String::from)
}

fn list(results: Vec<Value>, start: Option<&str>, size: usize) -> Value {
    let from = start.and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let end = (from + size).min(results.len());
    let more = end < results.len();
    json!({ "object": "list", "results": results[from.min(end)..end], "has_more": more, "next_cursor": if more { json!(end.to_string()) } else { Value::Null } })
}

fn fail(status: u16, code: &str, message: &str) -> Response {
    Response { status, body: json!({ "object": "error", "status": status, "code": code, "message": message }) }
}

impl Http for FakeNotion {
    fn send(&self, req: &Request) -> PortResult<Response> {
        let mut w = self.0.lock().expect("world");
        let (path, query) = req.url.split_once("/v1/").map(|(_, p)| p).unwrap_or_default().split_once('?').map(|(p, q)| (p.to_string(), q.to_string())).unwrap_or_else(|| (req.url.split_once("/v1/").map(|(_, p)| p.to_string()).unwrap_or_default(), String::new()));
        w.log.push(format!("{} {path}", req.method));
        let auth = req.headers.iter().find(|(k, _)| k == "Authorization").map(|(_, v)| v.as_str()).unwrap_or_default();
        if path == "oauth/token" {
            let sent = req.body.as_ref().and_then(|b| b["refresh_token"].as_str()).map(String::from);
            if !auth.starts_with("Basic ") || sent.is_none() || sent != w.refresh {
                return Ok(fail(400, "invalid_grant", "Invalid refresh token."));
            }
            w.refresh = Some("rt-next".into());
            w.revoked = false;
            return Ok(Response { status: 200, body: json!({ "access_token": TOKEN, "refresh_token": "rt-next", "workspace_name": "Acme" }) });
        }
        if w.revoked || auth != format!("Bearer {TOKEN}") {
            return Ok(fail(401, "unauthorized", "API token is invalid."));
        }
        if w.limit_next > 0 {
            w.limit_next -= 1;
            let mut r = fail(429, "rate_limited", "You have been rate limited.");
            r.body["retry_after"] = w.retry_after.into();
            return Ok(r);
        }
        if w.read_only && req.method != "GET" && path != "search" && !path.ends_with("/query") {
            return Ok(fail(403, "restricted_resource", "Insufficient permissions for this endpoint."));
        }
        let size = if w.page_size == 0 { 100 } else { w.page_size };
        let param = |k: &str| query.split('&').find_map(|p| p.strip_prefix(&format!("{k}=")).map(String::from));
        let body = req.body.clone().unwrap_or(Value::Null);
        let parts: Vec<&str> = path.split('/').collect();
        let missing = |id: &str| fail(404, "object_not_found", &format!("Could not find object with ID: {id}. Make sure the relevant pages and databases are shared with your integration."));
        let hidden = |w: &World, id: &str| w.hidden.iter().any(|h| h == id);
        Ok(match (req.method, parts.as_slice()) {
            ("GET", ["users", "me"]) => Response { status: 200, body: json!({ "object": "user", "type": "bot", "name": "Threadline docs", "bot": { "workspace_name": "Acme" } }) },
            ("POST", ["search"]) => {
                let q = body["query"].as_str().unwrap_or_default().to_lowercase();
                let mut all: Vec<Value> = w.pages.values().filter(|p| !hidden(&w, p["id"].as_str().unwrap_or_default()) && !p["in_trash"].as_bool().unwrap_or(false)).cloned().collect();
                all.extend(w.sources.iter().filter(|(id, _)| !hidden(&w, id)).map(|(id, (title, db))| json!({ "object": "data_source", "id": id, "title": text(title), "url": format!("https://www.notion.so/{}", db.replace('-', "")), "last_edited_time": w.stamp(), "parent": { "type": "database_id", "database_id": db }, "database_parent": { "type": "workspace", "workspace": true } })));
                all.retain(|o| q.is_empty() || crate::notion::plain(&o["title"]).to_lowercase().contains(&q) || crate::notion::page_title(o).to_lowercase().contains(&q));
                Response { status: 200, body: list(all, body["start_cursor"].as_str(), body["page_size"].as_u64().unwrap_or(100) as usize) }
            }
            ("GET", ["pages", id]) => match w.pages.get(*id).filter(|_| !hidden(&w, id)) {
                Some(p) => Response { status: 200, body: p.clone() },
                None => missing(id),
            },
            ("PATCH", ["pages", id]) => {
                if !w.pages.contains_key(*id) || hidden(&w, id) {
                    return Ok(missing(id));
                }
                w.tick();
                let stamp = w.stamp();
                let page = w.pages.get_mut(*id).expect("page");
                for (k, v) in body["properties"].as_object().into_iter().flatten() {
                    page["properties"][k]["title"] = filled(&v["title"]);
                }
                page["last_edited_time"] = stamp.into();
                Response { status: 200, body: page.clone() }
            }
            ("POST", ["pages"]) => {
                let parent = body["parent"].clone();
                let target = parent["page_id"].as_str().or_else(|| parent["data_source_id"].as_str()).unwrap_or_default().to_string();
                if hidden(&w, &target) || !(w.pages.contains_key(&target) || w.sources.contains_key(&target)) {
                    return Ok(missing(&target));
                }
                let (name, prop) = body["properties"].as_object().and_then(|o| o.iter().next()).map(|(k, v)| (k.clone(), v.clone())).unwrap_or_default();
                let title = prop["title"][0]["text"]["content"].as_str().unwrap_or_default().to_string();
                let id = w.add_page(&title, parent, "");
                if name != "title" {
                    let page = w.pages.get_mut(&id).expect("page");
                    let t = page["properties"]["title"].take();
                    page["properties"] = json!({ name: t });
                }
                Response { status: 200, body: w.pages[&id].clone() }
            }
            ("GET", ["blocks", id, "children"]) => {
                if hidden(&w, id) || !(w.pages.contains_key(*id) || w.blocks.contains_key(*id)) {
                    return Ok(missing(id));
                }
                let all: Vec<Value> = w.kids.get(*id).into_iter().flatten().filter_map(|k| w.blocks.get(k)).cloned().collect();
                Response { status: 200, body: list(all, param("start_cursor").as_deref(), size) }
            }
            ("PATCH", ["blocks", id, "children"]) => {
                if hidden(&w, id) || !(w.pages.contains_key(*id) || w.blocks.contains_key(*id)) {
                    return Ok(missing(id));
                }
                let children = body["children"].as_array().cloned().unwrap_or_default();
                if children.len() > 100 {
                    return Ok(fail(400, "validation_error", "body.children.length should be ≤ `100`"));
                }
                if req.body.as_ref().is_some_and(|b| b.to_string().len() > 500 * 1024) {
                    return Ok(fail(400, "validation_error", "payload over 500KB"));
                }
                w.tick();
                let mut after = body["after"].as_str().map(String::from);
                let mut made = Vec::new();
                for c in &children {
                    match w.insert(id, c, after.as_deref(), 0) {
                        Ok(new) => {
                            after = after.is_some().then(|| new.clone());
                            made.push(w.blocks[&new].clone());
                        }
                        Err(m) => return Ok(fail(400, "validation_error", &m)),
                    }
                }
                w.touch(id);
                Response { status: 200, body: json!({ "object": "list", "results": made, "has_more": false, "next_cursor": null }) }
            }
            ("PATCH", ["blocks", id]) => {
                let Some(kind) = w.blocks.get(*id).and_then(|b| b["type"].as_str().map(String::from)) else { return Ok(missing(id)) };
                if body[kind.as_str()].is_null() {
                    return Ok(fail(400, "validation_error", "a block's type can't be changed"));
                }
                w.tick();
                let block = w.blocks.get_mut(*id).expect("block");
                for (k, v) in body[kind.as_str()].as_object().into_iter().flatten() {
                    block[kind.as_str()][k] = match k.as_str() {
                        "rich_text" | "caption" => filled(v),
                        "cells" => Value::Array(v.as_array().into_iter().flatten().map(filled).collect()),
                        _ => v.clone(),
                    };
                }
                let out = block.clone();
                w.touch(id);
                Response { status: 200, body: out }
            }
            ("DELETE", ["blocks", id]) => {
                let Some(parent) = w.blocks.get(*id).and_then(|b| b["parent"].as_str().map(String::from)) else { return Ok(missing(id)) };
                w.tick();
                if let Some(list) = w.kids.get_mut(&parent) {
                    list.retain(|k| k != id);
                }
                w.blocks.remove(*id);
                w.touch(&parent);
                Response { status: 200, body: json!({ "object": "block", "id": id, "in_trash": true }) }
            }
            ("GET", ["databases", id]) if w.linked.iter().any(|l| l == id) => Response { status: 200, body: json!({ "object": "database", "id": id, "data_sources": [] }) },
            ("GET", ["databases", id]) if w.refused.iter().any(|l| l == id) => fail(400, "validation_error", "Database with ID is a linked database. Linked databases are not supported."),
            ("GET", ["databases", id]) => match w.sources.iter().find(|(_, (_, db))| db == id) {
                Some((ds, (title, _))) => Response { status: 200, body: json!({ "object": "database", "id": id, "data_sources": [{ "id": ds, "name": title }] }) },
                None => missing(id),
            },
            ("GET", ["data_sources", id]) => match w.sources.get(*id).filter(|_| !hidden(&w, id)) {
                Some((title, db)) => Response { status: 200, body: json!({ "object": "data_source", "id": id, "title": text(title), "parent": { "type": "database_id", "database_id": db }, "properties": { "Name": { "id": "title", "name": "Name", "type": "title", "title": {} } } }) },
                None => missing(id),
            },
            ("POST", ["data_sources", id, "query"]) => {
                if hidden(&w, id) || !w.sources.contains_key(*id) {
                    return Ok(missing(id));
                }
                let rows: Vec<Value> = w.pages.values().filter(|p| p["parent"]["data_source_id"] == **id).cloned().collect();
                Response { status: 200, body: list(rows, body["start_cursor"].as_str(), size) }
            }
            _ => fail(400, "invalid_request_url", "no such route"),
        })
    }
}
