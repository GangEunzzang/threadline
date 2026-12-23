//! Notion: the API client, pages as Markdown and back, reading picked pages in as docs and publishing docs out.

pub mod auth;
pub mod md;
pub mod publish;
pub mod sync;
pub mod view;
pub mod write;

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod tests;

use crate::http::{Http, Request};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::notion::{NotionIssue, NotionItem, NotionKind, NotionProblem};
use tl_core::t;

pub const VERSION: &str = "2025-09-03";
pub const API: &str = "https://api.notion.com";
/// Notion allows about three requests a second on most plans.
const PACE: Duration = Duration::from_millis(340);
/// A wait Notion asks for is sat out when it is this short; a longer one goes back to the person.
const PATIENT_SECS: u64 = 5;
const TRIES: u32 = 4;
/// How much of what is shared with the integration is looked through, to count it and to pick everything by default.
pub const SHARED_LIMIT: usize = 1000;

/// Why a request didn't go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    NotConnected,
    /// The token is wrong or was revoked.
    Unauthorized,
    /// Not found or not allowed: the page isn't shared with the integration.
    NotShared(String),
    RateLimited(u32),
    /// The integration may read but wasn't given the capability to change content.
    ReadOnly,
    /// Notion understood the request and won't do it for this page or database (a linked view of a database, a block it doesn't serve). Asking again won't help.
    Invalid(String),
    Other(String),
}

impl Fail {
    pub fn issue(&self, about: Option<&str>) -> NotionIssue {
        let about = about.map(String::from);
        match self {
            Fail::NotConnected => NotionIssue { kind: NotionProblem::NotConnected, message: t!("Notion isn't connected yet.", "아직 Notion에 연결하지 않았어요."), retry_after: None, about },
            Fail::Unauthorized => NotionIssue { kind: NotionProblem::Revoked, message: t!("Notion no longer accepts the saved token.", "Notion이 저장된 토큰을 더 이상 받지 않아요."), retry_after: None, about },
            Fail::NotShared(m) => NotionIssue { kind: NotionProblem::NotShared, message: m.clone(), retry_after: None, about },
            Fail::RateLimited(s) => NotionIssue { kind: NotionProblem::RateLimited, message: t!("Notion asked to slow down. Try again in {s} seconds.", "Notion이 요청을 줄여 달라고 했어요. {s}초 뒤에 다시 시도해 주세요."), retry_after: Some(*s), about },
            Fail::ReadOnly => NotionIssue { kind: NotionProblem::ReadOnly, message: t!("The Notion integration can read pages but not change them.", "Notion 통합이 문서를 읽을 수는 있지만 바꿀 수는 없어요."), retry_after: None, about },
            Fail::Invalid(m) | Fail::Other(m) => NotionIssue { kind: NotionProblem::Other, message: m.clone(), retry_after: None, about },
        }
    }

    pub fn text(&self) -> String {
        self.issue(None).message
    }
}

pub type Res<T> = Result<T, Fail>;

pub struct Client {
    http: Arc<dyn Http>,
    base: String,
    token: String,
    pace: Duration,
    last: Mutex<Option<Instant>>,
}

/// The real API, or a stand-in server named by `THREADLINE_NOTION_BASE`.
pub fn base() -> String {
    std::env::var("THREADLINE_NOTION_BASE").ok().filter(|b| !b.is_empty()).map(|b| b.trim_end_matches('/').to_string()).unwrap_or_else(|| API.to_string())
}

impl Client {
    pub fn new(http: Arc<dyn Http>, base: &str, token: &str) -> Self {
        let pace = if base == API { PACE } else { Duration::ZERO };
        Self { http, base: base.trim_end_matches('/').to_string(), token: token.to_string(), pace, last: Mutex::new(None) }
    }

    fn wait_turn(&self) {
        let Ok(mut last) = self.last.lock() else { return };
        if let Some(at) = *last
            && let Some(left) = self.pace.checked_sub(at.elapsed())
        {
            std::thread::sleep(left);
        }
        *last = Some(Instant::now());
    }

    pub fn call(&self, method: &'static str, path: &str, body: Option<Value>) -> Res<Value> {
        let mut tries = 0;
        loop {
            tries += 1;
            self.wait_turn();
            let mut req = Request::new(method, format!("{}{path}", self.base)).header("Authorization", format!("Bearer {}", self.token)).header("Notion-Version", VERSION);
            if let Some(b) = &body {
                req = req.json(b.clone());
            }
            let resp = self.http.send(&req).map_err(|e| Fail::Other(t!("Couldn't reach Notion: {}", "Notion에 연결하지 못했어요: {}", e.0)))?;
            let message = resp.body["message"].as_str().unwrap_or_default().to_string();
            match resp.status {
                200..300 => return Ok(resp.body),
                401 => return Err(Fail::Unauthorized),
                403 if resp.body["code"] == "restricted_resource" && method != "GET" => return Err(Fail::ReadOnly),
                403 | 404 => return Err(Fail::NotShared(message)),
                429 | 529 => {
                    let wait = resp.body["retry_after"].as_u64().unwrap_or(1).max(1);
                    if wait > PATIENT_SECS || tries >= TRIES {
                        return Err(Fail::RateLimited(wait.min(3600) as u32));
                    }
                    std::thread::sleep(self.backoff(wait, tries));
                }
                500..600 if tries < TRIES => std::thread::sleep(self.backoff(1, tries)),
                status => {
                    let said = if message.is_empty() { t!("Notion answered {status}.", "Notion이 {status}로 답했어요.") } else { message };
                    return Err(if (400..500).contains(&status) { Fail::Invalid(said) } else { Fail::Other(said) });
                }
            }
        }
    }

    /// The wait Notion named, doubled on each further try; a stand-in server is never waited on for long.
    fn backoff(&self, secs: u64, tries: u32) -> Duration {
        let wait = Duration::from_secs(secs) * 2u32.pow(tries.saturating_sub(1).min(3));
        if self.pace.is_zero() { Duration::from_millis(20) } else { wait.min(Duration::from_secs(30)) }
    }

    /// The integration's own name and its workspace's.
    pub fn me(&self) -> Res<(Option<String>, Option<String>)> {
        let v = self.call("GET", "/v1/users/me", None)?;
        let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
        Ok((text(&v["name"]), text(&v["bot"]["workspace_name"])))
    }

    /// One page of what the integration can see, newest edit first.
    pub fn search(&self, query: &str, cursor: Option<&str>, size: u32) -> Res<(Vec<NotionItem>, Option<String>)> {
        let mut body = json!({ "page_size": size.clamp(1, 100), "sort": { "direction": "descending", "timestamp": "last_edited_time" } });
        if !query.trim().is_empty() {
            body["query"] = query.trim().into();
        }
        if let Some(c) = cursor {
            body["start_cursor"] = c.into();
        }
        let (found, next) = self.found(body)?;
        Ok((found.iter().filter_map(item).collect(), next))
    }

    /// One page of search results as Notion gives them, without what is in the trash.
    fn found(&self, body: Value) -> Res<(Vec<Value>, Option<String>)> {
        let v = self.call("POST", "/v1/search", Some(body))?;
        let found = v["results"].as_array().into_iter().flatten().filter(|o| !o["in_trash"].as_bool().unwrap_or(false) && !o["archived"].as_bool().unwrap_or(false)).cloned().collect();
        Ok((found, v["next_cursor"].as_str().filter(|_| v["has_more"].as_bool().unwrap_or(false)).map(String::from)))
    }

    /// Every page and database shared with the integration, up to `limit`; true when Notion has more.
    pub fn shared(&self, limit: usize) -> Res<(Vec<Value>, bool)> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut body = json!({ "page_size": 100 });
            if let Some(c) = &cursor {
                body["start_cursor"] = c.as_str().into();
            }
            let (found, next) = self.found(body)?;
            out.extend(found);
            cursor = next;
            if cursor.is_none() || out.len() >= limit {
                out.truncate(limit);
                return Ok((out, cursor.is_some()));
            }
        }
    }

    /// A page inside a column or a toggle names that block as its parent. Each such page is given the page the block is in, so it can be placed.
    pub fn settle_parents(&self, shared: &mut [Value]) {
        let mut known: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
        for o in shared.iter_mut().filter(|o| o["parent"]["type"] == "block_id") {
            let mut parent = o["parent"].clone();
            for _ in 0..6 {
                let Some(block) = parent["block_id"].as_str().map(String::from) else { break };
                parent = match known.get(&block) {
                    Some(p) => p.clone(),
                    None => {
                        let Ok(b) = self.call("GET", &format!("/v1/blocks/{block}"), None) else { break };
                        known.insert(block, b["parent"].clone());
                        b["parent"].clone()
                    }
                };
            }
            if parent["type"] != "block_id" && parent.is_object() {
                o["parent"] = parent;
            }
        }
    }

    pub fn page(&self, id: &str) -> Res<Value> {
        self.call("GET", &format!("/v1/pages/{id}"), None)
    }

    /// A block's direct children, every page of them.
    pub fn children(&self, id: &str) -> Res<Vec<Value>> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let path = match &cursor {
                Some(c) => format!("/v1/blocks/{id}/children?page_size=100&start_cursor={}", crate::http::encode(c)),
                None => format!("/v1/blocks/{id}/children?page_size=100"),
            };
            let v = self.call("GET", &path, None)?;
            out.extend(v["results"].as_array().cloned().unwrap_or_default());
            cursor = v["next_cursor"].as_str().filter(|_| v["has_more"].as_bool().unwrap_or(false)).map(String::from);
            if cursor.is_none() {
                return Ok(out);
            }
        }
    }

    /// The blocks below `id` with their own children filled in under each block's type, as Notion takes them back. Child pages and databases stay closed.
    pub fn tree(&self, id: &str) -> Res<Vec<Value>> {
        self.tree_at(id, 0)
    }

    fn tree_at(&self, id: &str, depth: u32) -> Res<Vec<Value>> {
        let mut blocks = self.children(id)?;
        for b in blocks.iter_mut() {
            let kind = b["type"].as_str().unwrap_or_default().to_string();
            if b["has_children"].as_bool().unwrap_or(false) && !matches!(kind.as_str(), "child_page" | "child_database") && depth < 8 {
                // A block whose inside Notion won't give (a synced block whose original isn't shared) costs that block's inside, not the page.
                match self.tree_at(b["id"].as_str().unwrap_or_default(), depth + 1) {
                    Ok(inner) => b[kind.as_str()]["children"] = Value::Array(inner),
                    Err(Fail::NotShared(_) | Fail::Invalid(_)) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(blocks)
    }

    /// The first data source of a database, which is what its rows are read from.
    pub fn data_source_of(&self, database: &str) -> Res<String> {
        let v = self.call("GET", &format!("/v1/databases/{database}"), None)?;
        v["data_sources"][0]["id"].as_str().map(String::from).ok_or_else(|| Fail::Invalid(t!("It has no data source an integration can read; a linked view of a database is like that.", "통합이 읽을 수 있는 데이터 소스가 없어요. 데이터베이스의 링크된 보기가 그래요.")))
    }

    pub fn data_source(&self, id: &str) -> Res<Value> {
        self.call("GET", &format!("/v1/data_sources/{id}"), None)
    }

    /// Every row of a data source, as page objects, up to `limit`.
    pub fn rows(&self, id: &str, limit: usize) -> Res<Vec<Value>> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut body = json!({ "page_size": 100 });
            if let Some(c) = &cursor {
                body["start_cursor"] = c.as_str().into();
            }
            let v = self.call("POST", &format!("/v1/data_sources/{id}/query"), Some(body))?;
            out.extend(v["results"].as_array().into_iter().flatten().filter(|p| p["object"] == "page" && !p["in_trash"].as_bool().unwrap_or(false)).cloned());
            cursor = v["next_cursor"].as_str().filter(|_| v["has_more"].as_bool().unwrap_or(false)).map(String::from);
            if cursor.is_none() || out.len() >= limit {
                out.truncate(limit);
                return Ok(out);
            }
        }
    }

    pub fn create_page(&self, parent: Value, properties: Value) -> Res<Value> {
        self.call("POST", "/v1/pages", Some(json!({ "parent": parent, "properties": properties })))
    }

    pub fn update_page(&self, id: &str, body: Value) -> Res<Value> {
        self.call("PATCH", &format!("/v1/pages/{id}"), Some(body))
    }

    /// Adds blocks below `parent`, after one of its children when named. Returns the new first-level block ids in order.
    pub fn append(&self, parent: &str, children: &[Value], after: Option<&str>) -> Res<Vec<String>> {
        let mut body = json!({ "children": children });
        if let Some(a) = after {
            body["after"] = a.into();
        }
        let v = self.call("PATCH", &format!("/v1/blocks/{parent}/children"), Some(body))?;
        Ok(v["results"].as_array().into_iter().flatten().filter_map(|b| b["id"].as_str().map(String::from)).collect())
    }

    /// Changes one block in place; `body` holds the block's type with its new fields.
    pub fn update_block(&self, id: &str, body: Value) -> Res<Value> {
        self.call("PATCH", &format!("/v1/blocks/{id}"), Some(body))
    }

    pub fn delete_block(&self, id: &str) -> Res<()> {
        self.call("DELETE", &format!("/v1/blocks/{id}"), None).map(|_| ())
    }
}

/// The plain text of a rich text array.
pub fn plain(rich: &Value) -> String {
    rich.as_array().into_iter().flatten().map(|r| r["plain_text"].as_str().or_else(|| r["text"]["content"].as_str()).unwrap_or_default()).collect()
}

/// A page's title: the one property of type `title`.
pub fn page_title(page: &Value) -> String {
    let title = page["properties"].as_object().into_iter().flatten().find(|(_, p)| p["type"] == "title").map(|(_, p)| plain(&p["title"])).unwrap_or_default();
    if title.trim().is_empty() { t!("Untitled", "제목 없음") } else { title.trim().to_string() }
}

pub(crate) fn item(o: &Value) -> Option<NotionItem> {
    let id = o["id"].as_str()?.to_string();
    let (kind, title) = match o["object"].as_str()? {
        "page" => (NotionKind::Page, page_title(o)),
        "data_source" | "database" => {
            let t = plain(&o["title"]);
            (NotionKind::Database, if t.trim().is_empty() { o["name"].as_str().map(String::from).filter(|n| !n.is_empty()).unwrap_or_else(|| t!("Untitled", "제목 없음")) } else { t.trim().to_string() })
        }
        _ => return None,
    };
    let within = match o["parent"]["type"].as_str() {
        Some("workspace") => None,
        Some("data_source_id" | "database_id") if kind == NotionKind::Page => Some(t!("Database row", "데이터베이스 행")),
        _ => None,
    };
    Some(NotionItem { id, kind, title, url: o["url"].as_str().unwrap_or_default().to_string(), within, edited: o["last_edited_time"].as_str().unwrap_or_default().to_string() })
}
