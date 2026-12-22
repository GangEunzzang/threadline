//! Confluence Cloud: the API client, pages as Markdown, and reading picked spaces and pages in as docs.
//! Data Center and Server are not spoken to: they have no v2 API and don't return a page's document tree.

pub mod adf;
pub mod auth;
pub mod sync;

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod tests;

pub use crate::notion::sync::Shelf;

use crate::http::{encode, Http, Request};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tl_core::confluence::{ConfluenceFile, ConfluenceIssue, ConfluenceItem, ConfluenceProblem, ConfluenceSpace};
use tl_core::t;

/// A wait Confluence asks for is sat out when it is this short; a longer one goes back to the person.
const PATIENT_SECS: u64 = 5;
const TRIES: u32 = 4;

/// Why a request didn't go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    NotConnected,
    /// The token is wrong or was revoked.
    Unauthorized,
    /// Gone, or this account isn't allowed to see it.
    NotFound(String),
    /// The page moved on to a newer version than the one the change was made on.
    Conflict(String),
    RateLimited(u32),
    Other(String),
}

impl Fail {
    pub fn issue(&self, about: Option<&str>) -> ConfluenceIssue {
        let about = about.map(String::from);
        let (kind, message, retry_after) = match self {
            Fail::NotConnected => (ConfluenceProblem::NotConnected, t!("Confluence isn't connected yet.", "아직 Confluence에 연결하지 않았어요."), None),
            Fail::Unauthorized => (ConfluenceProblem::Revoked, t!("Confluence no longer accepts the saved token.", "Confluence가 저장된 토큰을 더 이상 받지 않아요."), None),
            Fail::NotFound(m) => (ConfluenceProblem::NotFound, if m.is_empty() { t!("Confluence couldn't find that, or this account can't see it.", "Confluence에서 찾을 수 없거나 이 계정으로 볼 수 없어요.") } else { m.clone() }, None),
            Fail::Conflict(m) => (ConfluenceProblem::Conflict, if m.is_empty() { t!("Someone saved a newer version of this page first.", "다른 사람이 이 페이지의 새 버전을 먼저 저장했어요.") } else { m.clone() }, None),
            Fail::RateLimited(s) => (ConfluenceProblem::RateLimited, t!("Confluence asked to slow down. Try again in {s} seconds.", "Confluence가 요청을 줄여 달라고 했어요. {s}초 뒤에 다시 시도해 주세요."), Some(*s)),
            Fail::Other(m) => (ConfluenceProblem::Other, m.clone(), None),
        };
        ConfluenceIssue { kind, message, retry_after, about }
    }

    pub fn text(&self) -> String {
        self.issue(None).message
    }
}

pub type Res<T> = Result<T, Fail>;

pub struct Client {
    http: Arc<dyn Http>,
    /// Where the API is reached, ending in `/wiki`.
    root: String,
    /// The site as people open it, for links.
    site: String,
    auth: String,
    /// A stand-in server is never waited on for long.
    quick: bool,
}

/// A stand-in server named by `THREADLINE_CONFLUENCE_BASE`, which then takes every request whatever site was typed.
pub fn stand_in() -> Option<String> {
    std::env::var("THREADLINE_CONFLUENCE_BASE").ok().filter(|b| !b.is_empty()).map(|b| b.trim_end_matches('/').to_string())
}

fn error_text(body: &Value) -> String {
    let first = &body["errors"][0];
    let text = first["detail"].as_str().filter(|s| !s.is_empty()).or_else(|| first["title"].as_str()).or_else(|| body["message"].as_str()).unwrap_or_default();
    text.chars().take(300).collect()
}

/// The part of a `_links.next` address below `/wiki`.
fn below_wiki(next: &str) -> Option<String> {
    let at = next.find("/api/v2/").or_else(|| next.find("/rest/api/"))?;
    Some(next[at..].to_string())
}

impl Client {
    pub fn new(http: Arc<dyn Http>, root: &str, site: &str, auth: &str, quick: bool) -> Self {
        Self { http, root: root.trim_end_matches('/').to_string(), site: site.trim_end_matches('/').to_string(), auth: auth.to_string(), quick }
    }

    pub fn call(&self, method: &'static str, path: &str, body: Option<Value>) -> Res<Value> {
        let mut tries = 0;
        loop {
            tries += 1;
            let mut req = Request::new(method, format!("{}{path}", self.root)).header("Authorization", self.auth.clone()).header("Accept", "application/json");
            if let Some(b) = &body {
                req = req.json(b.clone());
            }
            let resp = self.http.send(&req).map_err(|e| Fail::Other(t!("Couldn't reach Confluence: {}", "Confluence에 연결하지 못했어요: {}", e.0)))?;
            let message = error_text(&resp.body);
            match resp.status {
                200..300 => return Ok(resp.body),
                401 => return Err(Fail::Unauthorized),
                403 | 404 => return Err(Fail::NotFound(message)),
                409 => return Err(Fail::Conflict(message)),
                429 => {
                    let wait = resp.body["retry_after"].as_u64().unwrap_or(1).max(1);
                    if wait > PATIENT_SECS || tries >= TRIES {
                        return Err(Fail::RateLimited(wait.min(3600) as u32));
                    }
                    std::thread::sleep(self.backoff(wait, tries));
                }
                500..600 if tries < TRIES => std::thread::sleep(self.backoff(1, tries)),
                status => return Err(Fail::Other(if message.is_empty() { t!("Confluence answered {status}.", "Confluence가 {status}로 답했어요.") } else { message })),
            }
        }
    }

    fn backoff(&self, secs: u64, tries: u32) -> Duration {
        if self.quick { Duration::from_millis(20) } else { (Duration::from_secs(secs) * 2u32.pow(tries.saturating_sub(1).min(3))).min(Duration::from_secs(30)) }
    }

    /// Every result of a list, following the next link until `limit` are in hand.
    pub fn list(&self, path: &str, limit: usize) -> Res<Vec<Value>> {
        let mut out = Vec::new();
        let mut at = Some(path.to_string());
        while let Some(p) = at.take() {
            let v = self.call("GET", &p, None)?;
            out.extend(v["results"].as_array().cloned().unwrap_or_default());
            if out.len() >= limit {
                out.truncate(limit);
                break;
            }
            at = v["_links"]["next"].as_str().and_then(below_wiki);
        }
        Ok(out)
    }

    pub fn web(&self, links: &Value) -> String {
        match links["webui"].as_str() {
            Some(w) if w.starts_with("http") => w.to_string(),
            Some(w) => format!("{}/wiki{w}", self.site),
            None => String::new(),
        }
    }

    /// Whose token this is: display name and email.
    pub fn me(&self) -> Res<(Option<String>, Option<String>)> {
        let v = self.call("GET", "/rest/api/user/current", None)?;
        let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
        Ok((text(&v["displayName"]).or_else(|| text(&v["publicName"])), text(&v["email"])))
    }

    pub fn spaces(&self, limit: usize) -> Res<Vec<ConfluenceSpace>> {
        let all = self.list("/api/v2/spaces?limit=250&status=current", limit)?;
        Ok(all.iter().map(|s| self.space_of(s)).collect())
    }

    fn space_of(&self, s: &Value) -> ConfluenceSpace {
        let text = |k: &str| s[k].as_str().unwrap_or_default().to_string();
        ConfluenceSpace { id: text("id"), key: text("key"), name: text("name"), url: self.web(&s["_links"]), kind: text("type") }
    }

    pub fn space(&self, id: &str) -> Res<ConfluenceSpace> {
        self.call("GET", &format!("/api/v2/spaces/{}", encode(id)), None).map(|s| self.space_of(&s))
    }

    /// Every current page of a space, without bodies: id, title, parent, position and version.
    pub fn space_pages(&self, space: &str, limit: usize) -> Res<Vec<Value>> {
        self.list(&format!("/api/v2/spaces/{}/pages?limit=250&status=current", encode(space)), limit)
    }

    /// The pages below a page, down five levels, as ids.
    pub fn descendants(&self, page: &str, limit: usize) -> Res<Vec<String>> {
        let all = self.list(&format!("/api/v2/pages/{}/descendants?depth=5&limit=250", encode(page)), limit)?;
        Ok(all.iter().filter(|d| d["type"].as_str().is_none_or(|t| t == "page")).filter_map(|d| d["id"].as_str().map(String::from)).collect())
    }

    /// Pages by id without bodies, a hundred to a request.
    pub fn pages(&self, ids: &[String]) -> Res<Vec<Value>> {
        let mut out = Vec::new();
        for chunk in ids.chunks(100) {
            out.extend(self.list(&format!("/api/v2/pages?id={}&limit=250&status=current", chunk.iter().map(|i| encode(i)).collect::<Vec<_>>().join(",")), chunk.len())?);
        }
        Ok(out)
    }

    /// A page with its document and labels.
    pub fn page(&self, id: &str) -> Res<Value> {
        self.call("GET", &format!("/api/v2/pages/{}?body-format=atlas_doc_format&include-labels=true", encode(id)), None)
    }

    /// Saves a page as its next version. Confluence turns it down when `version` isn't one more than the version it has.
    pub fn update_page(&self, id: &str, title: &str, adf: &Value, version: u32, message: &str) -> Res<Value> {
        let body = json!({ "id": id, "status": "current", "title": title, "body": { "representation": "atlas_doc_format", "value": adf.to_string() }, "version": { "number": version, "message": message } });
        self.call("PUT", &format!("/api/v2/pages/{}", encode(id)), Some(body))
    }

    /// Makes a page in a space, below `parent` when one is named.
    pub fn create_page(&self, space: &str, parent: Option<&str>, title: &str, adf: &Value) -> Res<Value> {
        let mut body = json!({ "spaceId": space, "status": "current", "title": title, "body": { "representation": "atlas_doc_format", "value": adf.to_string() } });
        if let Some(p) = parent {
            body["parentId"] = p.into();
        }
        self.call("POST", "/api/v2/pages", Some(body))
    }

    /// A page's comments of one kind (`footer` or `inline`) with their bodies.
    pub fn comments(&self, page: &str, kind: &str) -> Res<Vec<Value>> {
        self.list(&format!("/api/v2/pages/{}/{kind}-comments?body-format=atlas_doc_format&limit=100", encode(page)), 300)
    }

    pub fn replies(&self, comment: &str, kind: &str) -> Res<Vec<Value>> {
        self.list(&format!("/api/v2/{kind}-comments/{}/children?body-format=atlas_doc_format&limit=100", encode(comment)), 200)
    }

    /// Adds a comment below a page, or a reply to a comment of either kind.
    pub fn comment(&self, page: &str, reply_to: Option<(&str, &str)>, body: &Value) -> Res<Value> {
        let text = json!({ "representation": "atlas_doc_format", "value": body.to_string() });
        match reply_to {
            Some((id, kind)) => self.call("POST", &format!("/api/v2/{kind}-comments"), Some(json!({ "parentCommentId": id, "body": text }))),
            None => self.call("POST", "/api/v2/footer-comments", Some(json!({ "pageId": page, "body": text }))),
        }
    }

    /// Resolves or reopens a comment on a piece of text. Its body goes back as it is, as the next version.
    pub fn resolve(&self, comment: &str, resolved: bool) -> Res<Value> {
        let now = self.call("GET", &format!("/api/v2/inline-comments/{}?body-format=atlas_doc_format", encode(comment)), None)?;
        let body = json!({ "version": { "number": now["version"]["number"].as_u64().unwrap_or(1) + 1 }, "body": { "representation": "atlas_doc_format", "value": now["body"]["atlas_doc_format"]["value"] }, "resolved": resolved });
        self.call("PUT", &format!("/api/v2/inline-comments/{}", encode(comment)), Some(body))
    }

    /// Display names by account id.
    pub fn people(&self, ids: &[String]) -> Res<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        for chunk in ids.chunks(200) {
            let v = self.call("POST", "/api/v2/users-bulk", Some(json!({ "accountIds": chunk })))?;
            for u in v["results"].as_array().into_iter().flatten() {
                if let (Some(id), Some(name)) = (u["accountId"].as_str(), u["displayName"].as_str().or_else(|| u["publicName"].as_str())) {
                    out.insert(id.to_string(), name.to_string());
                }
            }
        }
        Ok(out)
    }

    pub fn files(&self, page: &str) -> Res<Vec<ConfluenceFile>> {
        let all = self.list(&format!("/api/v2/pages/{}/attachments?limit=100", encode(page)), 500)?;
        Ok(all
            .iter()
            .map(|a| {
                let text = |k: &str| a[k].as_str().unwrap_or_default().to_string();
                ConfluenceFile { id: text("fileId"), title: text("title"), media_type: text("mediaType"), size: a["fileSize"].as_i64().unwrap_or(0), url: format!("{}/rest/api/content/{}/child/attachment/{}/download", self.root, encode(page), encode(&text("id"))) }
            })
            .collect())
    }

    /// Pages matching a CQL query. Search is only in the v1 API.
    pub fn search(&self, cql: &str, limit: u32) -> Res<Vec<ConfluenceItem>> {
        let v = self.call("GET", &format!("/rest/api/search?cql={}&limit={}", encode(cql), limit.clamp(1, 50)), None)?;
        let clean = |s: &str| s.replace("@@@hl@@@", "").replace("@@@endhl@@@", "");
        Ok(v["results"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["content"]["type"] == "page")
            .map(|r| ConfluenceItem {
                id: r["content"]["id"].as_str().unwrap_or_default().to_string(),
                title: clean(r["content"]["title"].as_str().or_else(|| r["title"].as_str()).unwrap_or_default()),
                space: r["resultGlobalContainer"]["title"].as_str().unwrap_or_default().to_string(),
                url: r["url"].as_str().map(|u| if u.starts_with("http") { u.to_string() } else { format!("{}/wiki{u}", self.site) }).unwrap_or_default(),
                excerpt: clean(r["excerpt"].as_str().unwrap_or_default()).chars().take(200).collect(),
            })
            .collect())
    }

    /// Saves a file to `dest` with the saved credentials, following Confluence's redirect to where the bytes are.
    pub fn download(&self, url: &str, dest: &std::path::Path) -> Result<(), String> {
        use std::io::Write;
        if !url.starts_with(&self.root) {
            return Err(t!("That file isn't on the connected site.", "연결한 사이트의 파일이 아니에요."));
        }
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let config = format!("url = {}\nheader = {}\noutput = {}\n", quoted(url), quoted(&format!("Authorization: {}", self.auth)), quoted(&dest.to_string_lossy()));
        let mut child = std::process::Command::new("curl").args(["-sS", "-L", "-f", "--max-time", "60", "--max-filesize", "26214400", "-K", "-"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(config.as_bytes());
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
    }
}

/// A CQL query for what was typed: pages whose title or text has it, newest first; bare CQL passes through.
pub fn cql_for(query: &str) -> String {
    let q = query.trim();
    if q.is_empty() {
        return "type = page order by lastmodified desc".into();
    }
    if q.contains('=') || q.contains('~') {
        return q.to_string();
    }
    let quoted = q.replace('\\', "\\\\").replace('"', "\\\"");
    format!("type = page and (title ~ \"{quoted}\" or text ~ \"{quoted}\") order by lastmodified desc")
}
