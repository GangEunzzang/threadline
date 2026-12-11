//! Bitbucket Cloud through its REST API 2.0, signed in with an Atlassian account email and API token.

use crate::http::{basic, call, parse_time, Http, Request};
use crate::remote::Remote;
use crate::secrets::Fields;
use crate::CONVERSATION;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests};
use tl_core::{t, CheckState, GitHost, MergeStyle, PrCheck, PrComment, PrStatus, PrThreads, ReviewThread, ThreadComment};

const API: &str = "https://api.bitbucket.org/2.0";

pub struct Bitbucket {
    http: Arc<dyn Http>,
    auth: String,
    repo: Option<String>,
}

pub fn check(http: &dyn Http, fields: &Fields) -> PortResult<String> {
    let auth = crate::secrets::bearer(fields).unwrap_or_else(|| basic(fields.get("email").map(String::as_str).unwrap_or_default(), fields.get("token").map(String::as_str).unwrap_or_default()));
    let me = call(http, Request::new("GET", format!("{API}/user")).header("Authorization", auth))?;
    me["display_name"].as_str().map(String::from).ok_or_else(|| PortError::new(t!("Bitbucket didn't accept the token.", "Bitbucket이 토큰을 받지 않았어요.")))
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn strategy(style: MergeStyle) -> &'static str {
    match style {
        MergeStyle::Squash => "squash",
        MergeStyle::Merge => "merge_commit",
        MergeStyle::Rebase => "fast_forward",
    }
}

impl Bitbucket {
    pub fn from_fields(http: Arc<dyn Http>, fields: &Fields, remote: Option<&Remote>) -> Option<Self> {
        let auth = match crate::secrets::bearer(fields) {
            Some(b) => b,
            None => basic(fields.get("email")?, fields.get("token")?),
        };
        Some(Self { http, auth, repo: remote.map(|r| r.path.clone()) })
    }

    fn req(&self, method: &'static str, path: &str) -> Request {
        let url = if path.starts_with("http") { path.to_string() } else { format!("{API}{path}") };
        Request::new(method, url).header("Authorization", self.auth.clone())
    }

    fn get(&self, path: &str) -> PortResult<Value> {
        call(self.http.as_ref(), self.req("GET", path))
    }

    fn send(&self, method: &'static str, path: &str, body: Value) -> PortResult<Value> {
        call(self.http.as_ref(), self.req(method, path).json(body))
    }

    /// `https://bitbucket.org/ws/repo/pull-requests/7` → `/repositories/ws/repo/pullrequests/7`
    fn pr(&self, url: &str) -> PortResult<String> {
        let rest = url.split("bitbucket.org/").nth(1).ok_or_else(|| PortError::new("not a Bitbucket pull request link"))?;
        let parts: Vec<&str> = rest.split('/').collect();
        match parts.as_slice() {
            [ws, repo, "pull-requests", n, ..] => Ok(format!("/repositories/{ws}/{repo}/pullrequests/{}", n.split(['#', '?']).next().unwrap_or_default())),
            _ => Err(PortError::new("not a Bitbucket pull request link")),
        }
    }

    /// Every comment, following Bitbucket's pages.
    fn comments(&self, pr: &str) -> PortResult<Vec<Value>> {
        let mut out = Vec::new();
        let mut next = Some(format!("{pr}/comments?pagelen=100"));
        while let Some(page) = next.take() {
            let v = self.get(&page)?;
            out.extend(v["values"].as_array().cloned().unwrap_or_default());
            next = v["next"].as_str().map(String::from);
        }
        out.retain(|c| !c["deleted"].as_bool().unwrap_or(false));
        out.sort_by_key(|c| c["created_on"].as_str().and_then(parse_time).unwrap_or(0));
        Ok(out)
    }

    fn title(&self, pr: &str) -> PortResult<String> {
        Ok(text(&self.get(pr)?, "title"))
    }
}

fn inline(c: &Value) -> Option<(String, Option<u32>)> {
    let i = c.get("inline").filter(|i| !i.is_null())?;
    Some((i["path"].as_str()?.to_string(), i["to"].as_u64().or_else(|| i["from"].as_u64()).map(|l| l as u32)))
}

fn id(v: &Value) -> String {
    v["id"].as_u64().map(|n| n.to_string()).unwrap_or_else(|| text(v, "id"))
}

/// Groups replies under the comment that started them.
fn group(comments: &[Value]) -> Vec<ReviewThread> {
    let parent: BTreeMap<String, String> = comments.iter().filter_map(|c| c["parent"]["id"].as_u64().map(|p| (id(c), p.to_string()))).collect();
    let root = |mut c: String| {
        while let Some(p) = parent.get(&c) {
            c = p.clone();
        }
        c
    };
    let mut conversation = Vec::new();
    let mut threads: Vec<ReviewThread> = Vec::new();
    for c in comments {
        let comment = ThreadComment {
            id: id(c),
            author: c["user"]["nickname"].as_str().or_else(|| c["user"]["display_name"].as_str()).unwrap_or_default().to_string(),
            body: text(&c["content"], "raw"),
            at_ms: c["created_on"].as_str().and_then(parse_time),
            reactions: Vec::new(),
        };
        let top = root(id(c));
        if let Some(t) = threads.iter_mut().find(|t| t.id == top) {
            t.comments.push(comment);
            continue;
        }
        match inline(c) {
            Some((path, line)) if top == id(c) => threads.push(ReviewThread { id: top, path: Some(path), line, resolved: !c["resolution"].is_null(), resolvable: true, comments: vec![comment] }),
            _ if top == id(c) && !parent.values().any(|p| *p == top) => conversation.push(comment),
            _ => threads.push(ReviewThread { id: top, path: None, line: None, resolved: false, resolvable: false, comments: vec![comment] }),
        }
    }
    if !conversation.is_empty() {
        threads.insert(0, ReviewThread { id: CONVERSATION.into(), path: None, line: None, resolved: false, resolvable: false, comments: conversation });
    }
    threads
}

impl PullRequests for Bitbucket {
    fn unavailable_reason(&self) -> Option<String> {
        None
    }

    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        let repo = self.repo.as_ref().ok_or_else(|| PortError::new(t!("The origin remote isn't a Bitbucket repository.", "origin 원격이 Bitbucket 저장소가 아니에요.")))?;
        let made = self.send(
            "POST",
            &format!("/repositories/{repo}/pullrequests"),
            json!({"title": pr.title, "description": pr.body, "source": {"branch": {"name": pr.branch}}, "destination": {"branch": {"name": pr.base}}, "draft": pr.draft}),
        )?;
        made["links"]["html"]["href"].as_str().map(String::from).ok_or_else(|| PortError::new("Bitbucket did not return a pull request link"))
    }

    fn status(&self, _dir: &Path, url: &str) -> PortResult<PrStatus> {
        let path = self.pr(url)?;
        let pr = self.get(&path)?;
        let checks = self
            .get(&format!("{path}/statuses?pagelen=100"))?
            .get("values")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|s| PrCheck {
                name: s["name"].as_str().filter(|n| !n.is_empty()).or_else(|| s["key"].as_str()).unwrap_or_default().to_string(),
                state: match s["state"].as_str().unwrap_or_default() {
                    "SUCCESSFUL" => CheckState::Pass,
                    "FAILED" | "STOPPED" => CheckState::Fail,
                    _ => CheckState::Pending,
                },
                url: s["url"].as_str().map(String::from),
            })
            .collect();
        let comments = self
            .comments(&path)?
            .iter()
            .filter(|c| c.get("resolution").is_none_or(Value::is_null))
            .map(|c| {
                let at = inline(c);
                PrComment { author: c["user"]["nickname"].as_str().unwrap_or_default().into(), body: text(&c["content"], "raw"), path: at.as_ref().map(|a| a.0.clone()), line: at.and_then(|a| a.1) }
            })
            .collect();
        Ok(PrStatus {
            url: url.into(),
            state: match pr["state"].as_str().unwrap_or_default() {
                "OPEN" => "OPEN",
                "MERGED" => "MERGED",
                _ => "CLOSED",
            }
            .into(),
            checks,
            comments,
            draft: pr["draft"].as_bool().unwrap_or(false),
            head: text(&pr["source"]["commit"], "hash"),
            base: text(&pr["destination"]["branch"], "name"),
            merge_state: String::new(),
            auto_merge: None,
            methods: vec![MergeStyle::Squash, MergeStyle::Merge, MergeStyle::Rebase],
            auto_merge_allowed: false,
            host: GitHost::Bitbucket,
        })
    }

    fn merge(&self, _dir: &Path, url: &str, style: MergeStyle, auto: bool) -> PortResult<()> {
        if auto {
            return Err(PortError::new(t!("Bitbucket can't merge by itself when checks pass. Merge once they do.", "Bitbucket은 점검이 통과할 때 스스로 병합하지 못해요. 통과하면 병합해 주세요.")));
        }
        self.send("POST", &format!("{}/merge", self.pr(url)?), json!({"merge_strategy": strategy(style), "close_source_branch": false})).map(|_| ())
    }

    fn mark_ready(&self, _dir: &Path, url: &str) -> PortResult<()> {
        let path = self.pr(url)?;
        let title = self.title(&path)?;
        self.send("PUT", &path, json!({"title": title, "draft": false})).map(|_| ())
    }

    fn retarget(&self, _dir: &Path, url: &str, base: &str) -> PortResult<()> {
        let path = self.pr(url)?;
        let title = self.title(&path)?;
        self.send("PUT", &path, json!({"title": title, "destination": {"branch": {"name": base}}})).map(|_| ())
    }

    fn edit_body(&self, _dir: &Path, url: &str, body: &str) -> PortResult<()> {
        let path = self.pr(url)?;
        let title = self.title(&path)?;
        self.send("PUT", &path, json!({"title": title, "description": body})).map(|_| ())
    }

    fn threads(&self, _dir: &Path, url: &str) -> PortResult<PrThreads> {
        Ok(PrThreads { host: GitHost::Bitbucket, threads: group(&self.comments(&self.pr(url)?)?), reactions: Vec::new() })
    }

    fn reply(&self, _dir: &Path, url: &str, thread: Option<&str>, body: &str) -> PortResult<()> {
        let mut payload = json!({"content": {"raw": body}});
        if let Some(parent) = thread.filter(|t| *t != CONVERSATION).and_then(|t| t.parse::<u64>().ok()) {
            payload["parent"] = json!({"id": parent});
        }
        self.send("POST", &format!("{}/comments", self.pr(url)?), payload).map(|_| ())
    }

    fn resolve(&self, _dir: &Path, url: &str, thread: &str, resolved: bool) -> PortResult<()> {
        let path = format!("{}/comments/{thread}/resolve", self.pr(url)?);
        if resolved {
            self.send("POST", &path, json!({})).map(|_| ())
        } else {
            call(self.http.as_ref(), self.req("DELETE", &path)).map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests;
