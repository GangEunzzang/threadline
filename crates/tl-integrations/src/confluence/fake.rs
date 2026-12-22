//! A stand-in Confluence for tests: spaces, pages with versions, documents, labels, search, pagination, limits and conflicts, all in memory.

use crate::http::{Http, Request, Response};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;
use tl_core::ports::PortResult;

pub const BASE: &str = "http://confluence.test";
pub const SITE: &str = "https://acme.atlassian.net";
pub const EMAIL: &str = "dana@acme.test";
pub const TOKEN: &str = "atl_test";

#[derive(Default)]
pub struct World {
    /// Space id → (key, name).
    pub spaces: BTreeMap<String, (String, String)>,
    pub pages: BTreeMap<String, Value>,
    pub seq: u64,
    /// The next this many requests are answered 429.
    pub limit_next: u32,
    pub retry_after: u64,
    pub revoked: bool,
    pub page_size: usize,
    pub log: Vec<String>,
}

#[derive(Default)]
pub struct FakeConfluence(pub Mutex<World>);

pub fn doc(content: Value) -> Value {
    json!({ "version": 1, "type": "doc", "content": content })
}

pub fn para(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

impl World {
    pub fn add_space(&mut self, key: &str, name: &str) -> String {
        self.seq += 1;
        let id = format!("{}", 9000 + self.seq);
        self.spaces.insert(id.clone(), (key.to_string(), name.to_string()));
        id
    }

    pub fn add_page(&mut self, space: &str, parent: Option<&str>, title: &str, adf: Value) -> String {
        self.seq += 1;
        let id = format!("{}", 1000 + self.seq);
        let key = self.spaces.get(space).map(|s| s.0.clone()).unwrap_or_default();
        self.pages.insert(
            id.clone(),
            json!({ "id": id, "status": "current", "title": title, "spaceId": space, "parentId": parent, "parentType": parent.map(|_| "page"), "position": self.seq * 100,
                "version": { "number": 1, "createdAt": "2026-01-01T00:00:00.000Z", "authorId": "acc-dana", "message": "" },
                "adf": adf, "labels": [], "_links": { "webui": format!("/spaces/{key}/pages/{id}/{}", title.replace(' ', "+")) } }),
        );
        id
    }

    /// A teammate saves a page again in Confluence.
    pub fn edit(&mut self, id: &str, adf: Value) {
        let p = self.pages.get_mut(id).expect("page");
        p["adf"] = adf;
        p["version"]["number"] = (p["version"]["number"].as_u64().unwrap_or(1) + 1).into();
        p["version"]["authorId"] = "acc-lee".into();
    }

    fn shown(&self, p: &Value, body: bool) -> Value {
        let mut out = p.clone();
        let o = out.as_object_mut().expect("page");
        let adf = o.remove("adf").unwrap_or_default();
        let labels = o.remove("labels").unwrap_or_default();
        if body {
            out["body"] = json!({ "atlas_doc_format": { "representation": "atlas_doc_format", "value": adf.to_string() } });
            out["labels"] = json!({ "results": labels.as_array().into_iter().flatten().map(|l| json!({ "id": l, "name": l, "prefix": "global" })).collect::<Vec<_>>() });
        }
        out
    }

    fn paged(&self, all: Vec<Value>, path: &str, query: &BTreeMap<String, String>) -> Value {
        let size = if self.page_size == 0 { 250 } else { self.page_size };
        let from: usize = query.get("cursor").and_then(|c| c.parse().ok()).unwrap_or(0);
        let results: Vec<Value> = all.iter().skip(from).take(size).cloned().collect();
        let mut links = json!({});
        if from + size < all.len() {
            links["next"] = format!("/wiki{path}?cursor={}", from + size).into();
        }
        json!({ "results": results, "_links": links })
    }

    fn below(&self, id: &str, out: &mut Vec<Value>, depth: u32) {
        let mut kids: Vec<&Value> = self.pages.values().filter(|p| p["parentId"] == id).collect();
        kids.sort_by_key(|p| p["position"].as_u64());
        for k in kids {
            out.push(json!({ "id": k["id"], "title": k["title"], "type": "page", "parentId": id, "depth": depth, "childPosition": k["position"] }));
            self.below(k["id"].as_str().unwrap_or_default(), out, depth + 1);
        }
    }

    fn answer(&mut self, req: &Request) -> (u16, Value) {
        let rest = req.url.strip_prefix(BASE).unwrap_or(&req.url);
        let (path, raw_query) = rest.split_once('?').unwrap_or((rest, ""));
        let query: BTreeMap<String, String> = crate::connect::oauth::query(&format!("/?{raw_query}")).into_iter().collect();
        self.log.push(format!("{} {path}", req.method));
        if self.limit_next > 0 {
            self.limit_next -= 1;
            return (429, json!({ "retry_after": self.retry_after }));
        }
        let auth = req.headers.iter().find(|(k, _)| k == "Authorization").map(|(_, v)| v.clone()).unwrap_or_default();
        if self.revoked || (auth != crate::http::basic(EMAIL, TOKEN) && auth != "Bearer atl_access") {
            return (401, json!({ "message": "Unauthorized" }));
        }
        let missing = (404, json!({ "errors": [{ "status": 404, "code": "NOT_FOUND", "title": "Not Found" }] }));
        let parts: Vec<&str> = path.trim_start_matches("/wiki").trim_start_matches('/').split('/').collect();
        match (req.method, parts.as_slice()) {
            ("GET", ["rest", "api", "user", "current"]) => (200, json!({ "accountId": "acc-dana", "displayName": "Dana Kim", "email": EMAIL })),
            ("GET", ["api", "v2", "spaces"]) => {
                let all = self.spaces.iter().map(|(id, (key, name))| json!({ "id": id, "key": key, "name": name, "type": "global", "_links": { "webui": format!("/spaces/{key}") } })).collect();
                (200, self.paged(all, path, &query))
            }
            ("GET", ["api", "v2", "spaces", id]) => match self.spaces.get(*id) {
                Some((key, name)) => (200, json!({ "id": id, "key": key, "name": name, "type": "global", "_links": { "webui": format!("/spaces/{key}") } })),
                None => missing,
            },
            ("GET", ["api", "v2", "spaces", id, "pages"]) => {
                if !self.spaces.contains_key(*id) {
                    return missing;
                }
                let all = self.pages.values().filter(|p| p["spaceId"] == *id).map(|p| self.shown(p, false)).collect();
                (200, self.paged(all, path, &query))
            }
            ("GET", ["api", "v2", "pages"]) => {
                let ids: Vec<&str> = query.get("id").map(|i| i.split(',').collect()).unwrap_or_default();
                let all = ids.iter().filter_map(|i| self.pages.get(*i)).map(|p| self.shown(p, false)).collect();
                (200, self.paged(all, path, &query))
            }
            ("GET", ["api", "v2", "pages", id]) => match self.pages.get(*id) {
                Some(p) => (200, self.shown(p, true)),
                None => missing,
            },
            ("GET", ["api", "v2", "pages", id, "descendants"]) => {
                if !self.pages.contains_key(*id) {
                    return missing;
                }
                let mut all = Vec::new();
                self.below(id, &mut all, 1);
                (200, self.paged(all, path, &query))
            }
            ("GET", ["api", "v2", "pages", _, "attachments"]) => (200, json!({ "results": [], "_links": {} })),
            ("POST", ["api", "v2", "users-bulk"]) => {
                let names = [("acc-dana", "Dana Kim"), ("acc-lee", "Lee Park")];
                let asked: Vec<&str> = req.body.as_ref().and_then(|b| b["accountIds"].as_array()).into_iter().flatten().filter_map(|v| v.as_str()).collect();
                (200, json!({ "results": names.iter().filter(|(id, _)| asked.contains(id)).map(|(id, name)| json!({ "accountId": id, "displayName": name })).collect::<Vec<_>>() }))
            }
            ("POST", ["api", "v2", "pages"]) => {
                let b = req.body.clone().unwrap_or_default();
                let space = b["spaceId"].as_str().unwrap_or_default().to_string();
                if !self.spaces.contains_key(&space) {
                    return (400, json!({ "errors": [{ "status": 400, "title": "spaceId is required" }] }));
                }
                let adf = serde_json::from_str(b["body"]["value"].as_str().unwrap_or("null")).unwrap_or(Value::Null);
                let id = self.add_page(&space, b["parentId"].as_str(), b["title"].as_str().unwrap_or_default(), adf);
                (200, self.shown(&self.pages[&id], true))
            }
            ("PUT", ["api", "v2", "pages", id]) => {
                let b = req.body.clone().unwrap_or_default();
                let Some(p) = self.pages.get_mut(*id) else { return missing };
                let now = p["version"]["number"].as_u64().unwrap_or(1);
                if b["version"]["number"].as_u64() != Some(now + 1) {
                    return (409, json!({ "errors": [{ "status": 409, "code": "CONFLICT", "title": format!("Version must be incremented on update. Current version is: {now}") }] }));
                }
                p["title"] = b["title"].clone();
                p["adf"] = serde_json::from_str(b["body"]["value"].as_str().unwrap_or("null")).unwrap_or(Value::Null);
                p["version"]["number"] = (now + 1).into();
                p["version"]["message"] = b["version"]["message"].clone();
                let p = p.clone();
                (200, self.shown(&p, true))
            }
            ("GET", ["rest", "api", "search"]) => {
                let cql = query.get("cql").cloned().unwrap_or_default();
                let word = cql.split('"').nth(1).unwrap_or_default().to_lowercase();
                let results: Vec<Value> = self
                    .pages
                    .values()
                    .filter(|p| word.is_empty() || p["title"].as_str().unwrap_or_default().to_lowercase().contains(&word) || p["adf"].to_string().to_lowercase().contains(&word))
                    .map(|p| json!({ "content": { "id": p["id"], "type": "page", "title": p["title"] }, "title": p["title"], "excerpt": "", "url": p["_links"]["webui"], "resultGlobalContainer": { "title": self.spaces.get(p["spaceId"].as_str().unwrap_or_default()).map(|s| s.1.clone()) } }))
                    .collect();
                (200, json!({ "results": results }))
            }
            _ => missing,
        }
    }
}

impl Http for FakeConfluence {
    fn send(&self, req: &Request) -> PortResult<Response> {
        let (status, body) = self.0.lock().expect("world").answer(req);
        Ok(Response { status, body })
    }
}
