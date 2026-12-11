//! GitLab (gitlab.com or self-hosted) through its REST API v4 with a personal access token.

use crate::http::{call, encode, parse_time, Http, Request};
use crate::remote::Remote;
use crate::secrets::Fields;
use crate::CONVERSATION;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests};
use tl_core::{t, CheckState, GitHost, MergeStyle, PrCheck, PrComment, PrStatus, PrThreads, Reaction, ReactionCount, ReviewThread, ThreadComment};

pub struct Gitlab {
    http: Arc<dyn Http>,
    api: String,
    auth: (&'static str, String),
    project: Option<String>,
}

pub fn check(http: &dyn Http, fields: &Fields) -> PortResult<String> {
    let api = format!("{}/api/v4", fields.get("url").map(String::as_str).unwrap_or("https://gitlab.com"));
    let (name, value) = auth(fields).unwrap_or(("PRIVATE-TOKEN", String::new()));
    let me = call(http, Request::new("GET", format!("{api}/user")).header(name, value))?;
    me["username"].as_str().map(String::from).ok_or_else(|| PortError::new(t!("GitLab didn't accept the token.", "GitLab이 토큰을 받지 않았어요.")))
}

fn auth(fields: &Fields) -> Option<(&'static str, String)> {
    match crate::secrets::bearer(fields) {
        Some(b) => Some(("Authorization", b)),
        None => Some(("PRIVATE-TOKEN", fields.get("token")?.clone())),
    }
}

fn name(r: Reaction) -> &'static str {
    match r {
        Reaction::ThumbsUp => "thumbsup",
        Reaction::ThumbsDown => "thumbsdown",
        Reaction::Heart => "heart",
        Reaction::Hooray => "tada",
        Reaction::Rocket => "rocket",
        Reaction::Eyes => "eyes",
    }
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn id(v: &Value) -> String {
    match &v["id"] {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

impl Gitlab {
    pub fn from_fields(http: Arc<dyn Http>, fields: &Fields, remote: Option<&Remote>) -> Option<Self> {
        let auth = auth(fields)?;
        let url = fields.get("url").cloned().unwrap_or_else(|| "https://gitlab.com".into());
        Some(Self { http, api: format!("{url}/api/v4"), auth, project: remote.map(|r| r.path.clone()) })
    }

    fn req(&self, method: &'static str, path: &str) -> Request {
        Request::new(method, format!("{}{path}", self.api)).header(self.auth.0, self.auth.1.clone())
    }

    fn get(&self, path: &str) -> PortResult<Value> {
        call(self.http.as_ref(), self.req("GET", path))
    }

    fn send(&self, method: &'static str, path: &str, body: Value) -> PortResult<Value> {
        call(self.http.as_ref(), self.req(method, path).json(body))
    }

    /// `https://host/group/app/-/merge_requests/7` → `/projects/group%2Fapp/merge_requests/7`
    fn mr(&self, url: &str) -> PortResult<String> {
        let (left, right) = url.split_once("/-/merge_requests/").ok_or_else(|| PortError::new("not a GitLab merge request link"))?;
        let path = left.split_once("://").map(|(_, r)| r).unwrap_or(left).split_once('/').map(|(_, p)| p).unwrap_or_default();
        let iid = right.split(['/', '#', '?']).next().unwrap_or_default();
        Ok(format!("/projects/{}/merge_requests/{iid}", encode(path)))
    }

    fn me(&self) -> String {
        self.get("/user").map(|v| text(&v, "username")).unwrap_or_default()
    }

    fn discussions(&self, mr: &str) -> PortResult<Vec<Value>> {
        Ok(self.get(&format!("{mr}/discussions?per_page=100"))?.as_array().cloned().unwrap_or_default())
    }
}

fn notes(d: &Value) -> impl Iterator<Item = &Value> {
    d["notes"].as_array().into_iter().flatten().filter(|n| !n["system"].as_bool().unwrap_or(false))
}

fn position(n: &Value) -> Option<(String, Option<u32>)> {
    let p = n.get("position").filter(|p| !p.is_null())?;
    let path = p["new_path"].as_str().or_else(|| p["old_path"].as_str())?.to_string();
    let line = p["new_line"].as_u64().or_else(|| p["old_line"].as_u64()).map(|l| l as u32);
    Some((path, line))
}

impl PullRequests for Gitlab {
    fn unavailable_reason(&self) -> Option<String> {
        None
    }

    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        let project = self.project.as_ref().ok_or_else(|| PortError::new(t!("The origin remote isn't a GitLab project.", "origin 원격이 GitLab 프로젝트가 아니에요.")))?;
        let title = if pr.draft { format!("Draft: {}", pr.title) } else { pr.title.to_string() };
        let mr = self.send("POST", &format!("/projects/{}/merge_requests", encode(project)), json!({"source_branch": pr.branch, "target_branch": pr.base, "title": title, "description": pr.body}))?;
        mr["web_url"].as_str().map(String::from).ok_or_else(|| PortError::new("GitLab did not return a merge request link"))
    }

    fn status(&self, _dir: &Path, url: &str) -> PortResult<PrStatus> {
        let mr_path = self.mr(url)?;
        let mr = self.get(&mr_path)?;
        let project = mr_path.split("/merge_requests/").next().unwrap_or_default().to_string();
        let checks = match mr["head_pipeline"]["id"].as_u64() {
            Some(pipeline) => self
                .get(&format!("{project}/pipelines/{pipeline}/jobs?per_page=100"))?
                .as_array()
                .into_iter()
                .flatten()
                .map(|j| PrCheck {
                    name: text(j, "name"),
                    state: match j["status"].as_str().unwrap_or_default() {
                        "success" => CheckState::Pass,
                        "failed" | "canceled" => CheckState::Fail,
                        "skipped" | "manual" => CheckState::Skipped,
                        _ => CheckState::Pending,
                    },
                    url: j["web_url"].as_str().map(String::from),
                })
                .collect(),
            None => Vec::new(),
        };
        let settings = self.get(&project).unwrap_or(Value::Null);
        let mut methods = vec![MergeStyle::Merge];
        if settings["squash_option"].as_str() != Some("never") {
            methods.insert(0, MergeStyle::Squash);
        }
        let comments = self
            .discussions(&mr_path)?
            .iter()
            .flat_map(notes)
            .filter(|n| !n["resolved"].as_bool().unwrap_or(false))
            .map(|n| {
                let pos = position(n);
                PrComment { author: text(&n["author"], "username"), body: text(n, "body"), path: pos.as_ref().map(|p| p.0.clone()), line: pos.and_then(|p| p.1) }
            })
            .collect();
        let auto = mr["merge_when_pipeline_succeeds"].as_bool().unwrap_or(false) || mr["auto_merge"].as_bool().unwrap_or(false);
        Ok(PrStatus {
            url: url.into(),
            state: match mr["state"].as_str().unwrap_or_default() {
                "opened" => "OPEN",
                "merged" => "MERGED",
                _ => "CLOSED",
            }
            .into(),
            checks,
            comments,
            draft: mr["draft"].as_bool().or_else(|| mr["work_in_progress"].as_bool()).unwrap_or(false),
            head: text(&mr, "sha"),
            base: text(&mr, "target_branch"),
            merge_state: text(&mr, "detailed_merge_status").to_ascii_uppercase(),
            auto_merge: auto.then(|| if mr["squash"].as_bool().unwrap_or(false) { MergeStyle::Squash } else { MergeStyle::Merge }),
            methods,
            auto_merge_allowed: true,
            host: GitHost::Gitlab,
        })
    }

    fn merge(&self, _dir: &Path, url: &str, style: MergeStyle, auto: bool) -> PortResult<()> {
        let mut body = json!({"squash": style == MergeStyle::Squash});
        if auto {
            body["auto_merge"] = json!(true);
            body["merge_when_pipeline_succeeds"] = json!(true);
        }
        self.send("PUT", &format!("{}/merge", self.mr(url)?), body).map(|_| ())
    }

    fn cancel_auto_merge(&self, _dir: &Path, url: &str) -> PortResult<()> {
        self.send("POST", &format!("{}/cancel_merge_when_pipeline_succeeds", self.mr(url)?), json!({})).map(|_| ())
    }

    fn mark_ready(&self, _dir: &Path, url: &str) -> PortResult<()> {
        let path = self.mr(url)?;
        let title = text(&self.get(&path)?, "title");
        let mut ready = title.as_str();
        for prefix in ["Draft:", "[Draft]", "(Draft)", "WIP:", "[WIP]"] {
            if let Some(rest) = ready.strip_prefix(prefix) {
                ready = rest.trim_start();
            }
        }
        self.send("PUT", &path, json!({"title": ready})).map(|_| ())
    }

    fn retarget(&self, _dir: &Path, url: &str, base: &str) -> PortResult<()> {
        self.send("PUT", &self.mr(url)?, json!({"target_branch": base})).map(|_| ())
    }

    fn edit_body(&self, _dir: &Path, url: &str, body: &str) -> PortResult<()> {
        self.send("PUT", &self.mr(url)?, json!({"description": body})).map(|_| ())
    }

    fn threads(&self, _dir: &Path, url: &str) -> PortResult<PrThreads> {
        let mr = self.mr(url)?;
        let me = self.me();
        let comment = |n: &Value| {
            let awards = self.get(&format!("{mr}/notes/{}/award_emoji", id(n))).unwrap_or(Value::Null);
            let reactions = Reaction::ALL
                .into_iter()
                .filter_map(|r| {
                    let mine: Vec<&Value> = awards.as_array().into_iter().flatten().filter(|a| a["name"].as_str() == Some(name(r))).collect();
                    (!mine.is_empty()).then(|| ReactionCount { reaction: r, count: mine.len() as u32, mine: mine.iter().any(|a| a["user"]["username"].as_str() == Some(me.as_str())) })
                })
                .collect();
            ThreadComment { id: id(n), author: text(&n["author"], "username"), body: text(n, "body"), at_ms: n["created_at"].as_str().and_then(parse_time), reactions }
        };
        let mut conversation = Vec::new();
        let mut threads = Vec::new();
        for d in self.discussions(&mr)? {
            let list: Vec<&Value> = notes(&d).collect();
            let Some(first) = list.first() else { continue };
            if d["individual_note"].as_bool().unwrap_or(false) && position(first).is_none() {
                conversation.extend(list.iter().map(|n| comment(n)));
                continue;
            }
            let pos = position(first);
            threads.push(ReviewThread {
                id: text(&d, "id"),
                path: pos.as_ref().map(|p| p.0.clone()),
                line: pos.and_then(|p| p.1),
                resolved: first["resolved"].as_bool().unwrap_or(false),
                resolvable: first["resolvable"].as_bool().unwrap_or(false),
                comments: list.iter().map(|n| comment(n)).collect(),
            });
        }
        if !conversation.is_empty() {
            threads.insert(0, ReviewThread { id: CONVERSATION.into(), path: None, line: None, resolved: false, resolvable: false, comments: conversation });
        }
        Ok(PrThreads { host: GitHost::Gitlab, threads, reactions: Reaction::ALL.to_vec() })
    }

    fn reply(&self, _dir: &Path, url: &str, thread: Option<&str>, body: &str) -> PortResult<()> {
        let mr = self.mr(url)?;
        let path = match thread.filter(|t| *t != CONVERSATION) {
            Some(d) => format!("{mr}/discussions/{d}/notes"),
            None => format!("{mr}/notes"),
        };
        self.send("POST", &path, json!({"body": body})).map(|_| ())
    }

    fn resolve(&self, _dir: &Path, url: &str, thread: &str, resolved: bool) -> PortResult<()> {
        self.send("PUT", &format!("{}/discussions/{thread}?resolved={resolved}", self.mr(url)?), json!({})).map(|_| ())
    }

    fn react(&self, _dir: &Path, url: &str, comment: &str, reaction: Reaction, on: bool) -> PortResult<()> {
        let base = format!("{}/notes/{comment}/award_emoji", self.mr(url)?);
        if on {
            return self.send("POST", &base, json!({"name": name(reaction)})).map(|_| ());
        }
        let me = self.me();
        let awards = self.get(&base)?;
        let award = awards
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| a["name"].as_str() == Some(name(reaction)) && a["user"]["username"].as_str() == Some(me.as_str()))
            .ok_or_else(|| PortError::new("no reaction of yours to take back"))?;
        call(self.http.as_ref(), self.req("DELETE", &format!("{base}/{}", id(award)))).map(|_| ())
    }
}

#[cfg(test)]
mod tests;
