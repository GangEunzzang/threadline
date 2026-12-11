//! Azure DevOps Repos through its REST API 7.1 with a personal access token.

use crate::http::{basic, call, encode, parse_time, Http, Request};
use crate::remote::Remote;
use crate::secrets::Fields;
use crate::CONVERSATION;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests};
use tl_core::{t, CheckState, GitHost, MergeStyle, PrCheck, PrComment, PrStatus, PrThreads, Reaction, ReactionCount, ReviewThread, ThreadComment};

const VERSION: &str = "api-version=7.1";
const NOBODY: &str = "00000000-0000-0000-0000-000000000000";

/// Organization, project and repository.
#[derive(Clone, Debug, PartialEq)]
pub struct Repo {
    pub org: String,
    pub project: String,
    pub repo: String,
}

pub fn repo_of(remote: &Remote) -> Option<Repo> {
    let parts: Vec<&str> = remote.path.split('/').collect();
    let make = |o: &str, p: &str, r: &str| Some(Repo { org: o.into(), project: p.into(), repo: r.into() });
    match (remote.host.as_str(), parts.as_slice()) {
        ("ssh.dev.azure.com", ["v3", o, p, r]) => make(o, p, r),
        ("dev.azure.com", [o, p, "_git", r]) => make(o, p, r),
        (h, [p, "_git", r]) if h.ends_with(".visualstudio.com") => make(h.trim_end_matches(".visualstudio.com"), p, r),
        (h, [_, p, "_git", r]) if h.ends_with(".visualstudio.com") => make(h.trim_end_matches(".visualstudio.com"), p, r),
        _ => None,
    }
}

pub fn check(http: &dyn Http, fields: &Fields) -> PortResult<String> {
    let org = fields.get("organization").cloned().unwrap_or_default();
    let v = call(http, Request::new("GET", format!("{org}/_apis/connectionData?api-version=7.1-preview")).header("Authorization", crate::secrets::bearer(fields).unwrap_or_else(|| basic("", fields.get("token").map(String::as_str).unwrap_or_default()))))?;
    v["authenticatedUser"]["providerDisplayName"].as_str().map(String::from).ok_or_else(|| PortError::new(t!("Azure DevOps didn't accept the token.", "Azure DevOps가 토큰을 받지 않았어요.")))
}

pub struct Azure {
    http: Arc<dyn Http>,
    auth: String,
    repo: Option<Repo>,
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn branch(r: &str) -> String {
    r.trim_start_matches("refs/heads/").to_string()
}

fn strategy(style: MergeStyle) -> &'static str {
    match style {
        MergeStyle::Squash => "squash",
        MergeStyle::Merge => "noFastForward",
        MergeStyle::Rebase => "rebase",
    }
}

impl Azure {
    pub fn from_fields(http: Arc<dyn Http>, fields: &Fields, remote: Option<&Remote>) -> Option<Self> {
        let auth = crate::secrets::bearer(fields).unwrap_or(basic("", fields.get("token")?));
        Some(Self { http, auth, repo: remote.and_then(repo_of) })
    }

    fn req(&self, method: &'static str, url: String) -> Request {
        Request::new(method, url).header("Authorization", self.auth.clone())
    }

    fn get(&self, url: String) -> PortResult<Value> {
        call(self.http.as_ref(), self.req("GET", url))
    }

    fn send(&self, method: &'static str, url: String, body: Value) -> PortResult<Value> {
        call(self.http.as_ref(), self.req(method, url).json(body))
    }

    fn base(r: &Repo) -> String {
        format!("https://dev.azure.com/{}/{}/_apis/git/repositories/{}", encode(&r.org), encode(&r.project), encode(&r.repo))
    }

    /// `https://dev.azure.com/org/proj/_git/repo/pullrequest/7` → its API address and the organization.
    fn pr(&self, url: &str) -> PortResult<(String, String)> {
        let (left, id) = url.split_once("/pullrequest/").ok_or_else(|| PortError::new("not an Azure DevOps pull request link"))?;
        let remote = crate::remote::parse(left).ok_or_else(|| PortError::new("not an Azure DevOps pull request link"))?;
        let r = repo_of(&remote).ok_or_else(|| PortError::new("not an Azure DevOps pull request link"))?;
        let id = id.split(['/', '?', '#']).next().unwrap_or_default();
        Ok((format!("{}/pullrequests/{id}", Self::base(&r)), r.org))
    }

    fn me(&self, org: &str) -> String {
        self.get(format!("https://dev.azure.com/{}/_apis/connectionData?api-version=7.1-preview", encode(org))).map(|v| text(&v["authenticatedUser"], "id")).unwrap_or_default()
    }

    fn raw_threads(&self, pr: &str) -> PortResult<Vec<Value>> {
        Ok(self.get(format!("{pr}/threads?{VERSION}"))?["value"].as_array().cloned().unwrap_or_default())
    }
}

fn human(c: &Value) -> bool {
    c["commentType"].as_str() != Some("system") && !c["isDeleted"].as_bool().unwrap_or(false)
}

fn location(t: &Value) -> Option<(String, Option<u32>)> {
    let ctx = t.get("threadContext").filter(|c| !c.is_null())?;
    let path = ctx["filePath"].as_str()?.trim_start_matches('/').to_string();
    Some((path, ctx["rightFileStart"]["line"].as_u64().or_else(|| ctx["leftFileStart"]["line"].as_u64()).map(|l| l as u32)))
}

fn resolved(t: &Value) -> bool {
    matches!(t["status"].as_str(), Some("fixed" | "closed" | "wontFix" | "byDesign"))
}

impl PullRequests for Azure {
    fn unavailable_reason(&self) -> Option<String> {
        None
    }

    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        let r = self.repo.as_ref().ok_or_else(|| PortError::new(t!("The origin remote isn't an Azure DevOps repository.", "origin 원격이 Azure DevOps 저장소가 아니에요.")))?;
        let made = self.send(
            "POST",
            format!("{}/pullrequests?{VERSION}", Self::base(r)),
            json!({"sourceRefName": format!("refs/heads/{}", pr.branch), "targetRefName": format!("refs/heads/{}", pr.base), "title": pr.title, "description": pr.body, "isDraft": pr.draft}),
        )?;
        let id = made["pullRequestId"].as_u64().ok_or_else(|| PortError::new("Azure DevOps did not return a pull request number"))?;
        Ok(format!("https://dev.azure.com/{}/{}/_git/{}/pullrequest/{id}", r.org, r.project, r.repo))
    }

    fn status(&self, _dir: &Path, url: &str) -> PortResult<PrStatus> {
        let (path, _) = self.pr(url)?;
        let pr = self.get(format!("{path}?{VERSION}"))?;
        let mut checks: Vec<PrCheck> = Vec::new();
        for s in self.get(format!("{path}/statuses?{VERSION}"))?["value"].as_array().into_iter().flatten() {
            let genre = text(&s["context"], "genre");
            let name = text(&s["context"], "name");
            let check = PrCheck {
                name: if genre.is_empty() { name } else { format!("{genre}/{name}") }.trim_start_matches('/').to_string(),
                state: match s["state"].as_str().unwrap_or_default() {
                    "succeeded" => CheckState::Pass,
                    "failed" | "error" => CheckState::Fail,
                    "notApplicable" => CheckState::Skipped,
                    _ => CheckState::Pending,
                },
                url: s["targetUrl"].as_str().map(String::from),
            };
            match checks.iter_mut().find(|c| c.name == check.name) {
                Some(old) => *old = check,
                None => checks.push(check),
            }
        }
        let comments = self
            .raw_threads(&path)?
            .iter()
            .filter(|t| !resolved(t))
            .flat_map(|t| {
                let at = location(t);
                t["comments"].as_array().into_iter().flatten().filter(|c| human(c)).map(move |c| PrComment {
                    author: text(&c["author"], "displayName"),
                    body: text(c, "content"),
                    path: at.as_ref().map(|a| a.0.clone()),
                    line: at.as_ref().and_then(|a| a.1),
                })
            })
            .collect();
        let auto = pr.get("autoCompleteSetBy").is_some_and(|a| !a.is_null());
        let state = match pr["status"].as_str().unwrap_or_default() {
            "active" => "OPEN",
            "completed" => "MERGED",
            _ => "CLOSED",
        };
        Ok(PrStatus {
            url: url.into(),
            state: state.into(),
            checks,
            comments,
            draft: pr["isDraft"].as_bool().unwrap_or(false),
            head: text(&pr["lastMergeSourceCommit"], "commitId"),
            base: branch(&text(&pr, "targetRefName")),
            merge_state: text(&pr, "mergeStatus").to_ascii_uppercase(),
            auto_merge: auto.then(|| match pr["completionOptions"]["mergeStrategy"].as_str() {
                Some("squash") => MergeStyle::Squash,
                Some("rebase" | "rebaseMerge") => MergeStyle::Rebase,
                _ => MergeStyle::Merge,
            }),
            methods: vec![MergeStyle::Squash, MergeStyle::Merge, MergeStyle::Rebase],
            auto_merge_allowed: true,
            host: GitHost::Azure,
        })
    }

    fn merge(&self, _dir: &Path, url: &str, style: MergeStyle, auto: bool) -> PortResult<()> {
        let (path, org) = self.pr(url)?;
        let options = json!({"mergeStrategy": strategy(style)});
        let body = if auto {
            json!({"autoCompleteSetBy": {"id": self.me(&org)}, "completionOptions": options})
        } else {
            let pr = self.get(format!("{path}?{VERSION}"))?;
            json!({"status": "completed", "lastMergeSourceCommit": {"commitId": text(&pr["lastMergeSourceCommit"], "commitId")}, "completionOptions": options})
        };
        self.send("PATCH", format!("{path}?{VERSION}"), body).map(|_| ())
    }

    fn cancel_auto_merge(&self, _dir: &Path, url: &str) -> PortResult<()> {
        let (path, _) = self.pr(url)?;
        self.send("PATCH", format!("{path}?{VERSION}"), json!({"autoCompleteSetBy": {"id": NOBODY}})).map(|_| ())
    }

    fn mark_ready(&self, _dir: &Path, url: &str) -> PortResult<()> {
        let (path, _) = self.pr(url)?;
        self.send("PATCH", format!("{path}?{VERSION}"), json!({"isDraft": false})).map(|_| ())
    }

    fn retarget(&self, _dir: &Path, url: &str, base: &str) -> PortResult<()> {
        let (path, _) = self.pr(url)?;
        self.send("PATCH", format!("{path}?{VERSION}"), json!({"targetRefName": format!("refs/heads/{base}")})).map(|_| ())
    }

    fn edit_body(&self, _dir: &Path, url: &str, body: &str) -> PortResult<()> {
        let (path, _) = self.pr(url)?;
        self.send("PATCH", format!("{path}?{VERSION}"), json!({"description": body})).map(|_| ())
    }

    fn threads(&self, _dir: &Path, url: &str) -> PortResult<PrThreads> {
        let (path, org) = self.pr(url)?;
        let me = self.me(&org);
        let mut conversation = Vec::new();
        let mut threads = Vec::new();
        for t in self.raw_threads(&path)? {
            let tid = t["id"].as_u64().unwrap_or_default();
            let comments: Vec<ThreadComment> = t["comments"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| human(c))
                .map(|c| {
                    let liked = c["usersLiked"].as_array().cloned().unwrap_or_default();
                    ThreadComment {
                        id: format!("{tid}:{}", c["id"].as_u64().unwrap_or_default()),
                        author: text(&c["author"], "displayName"),
                        body: text(c, "content"),
                        at_ms: c["publishedDate"].as_str().and_then(parse_time),
                        reactions: if liked.is_empty() { Vec::new() } else { vec![ReactionCount { reaction: Reaction::ThumbsUp, count: liked.len() as u32, mine: liked.iter().any(|u| u["id"].as_str() == Some(me.as_str())) }] },
                    }
                })
                .collect();
            if comments.is_empty() || t["isDeleted"].as_bool().unwrap_or(false) {
                continue;
            }
            let at = location(&t);
            if at.is_none() && comments.len() == 1 && !resolved(&t) {
                conversation.extend(comments);
                continue;
            }
            threads.push(ReviewThread { id: tid.to_string(), path: at.as_ref().map(|a| a.0.clone()), line: at.and_then(|a| a.1), resolved: resolved(&t), resolvable: true, comments });
        }
        conversation.sort_by_key(|c| c.at_ms.unwrap_or(0));
        if !conversation.is_empty() {
            threads.insert(0, ReviewThread { id: CONVERSATION.into(), path: None, line: None, resolved: false, resolvable: false, comments: conversation });
        }
        Ok(PrThreads { host: GitHost::Azure, threads, reactions: vec![Reaction::ThumbsUp] })
    }

    fn reply(&self, _dir: &Path, url: &str, thread: Option<&str>, body: &str) -> PortResult<()> {
        let (path, _) = self.pr(url)?;
        match thread.filter(|t| *t != CONVERSATION) {
            Some(tid) => self.send("POST", format!("{path}/threads/{tid}/comments?{VERSION}"), json!({"content": body, "parentCommentId": 1, "commentType": 1})),
            None => self.send("POST", format!("{path}/threads?{VERSION}"), json!({"comments": [{"parentCommentId": 0, "content": body, "commentType": 1}], "status": "active"})),
        }
        .map(|_| ())
    }

    fn resolve(&self, _dir: &Path, url: &str, thread: &str, resolved: bool) -> PortResult<()> {
        let (path, _) = self.pr(url)?;
        self.send("PATCH", format!("{path}/threads/{thread}?{VERSION}"), json!({"status": if resolved { "fixed" } else { "active" }})).map(|_| ())
    }

    fn react(&self, _dir: &Path, url: &str, comment: &str, reaction: Reaction, on: bool) -> PortResult<()> {
        if reaction != Reaction::ThumbsUp {
            return Err(PortError::new(t!("Azure DevOps only takes likes.", "Azure DevOps는 좋아요만 받아요.")));
        }
        let (path, _) = self.pr(url)?;
        let (tid, cid) = comment.split_once(':').ok_or_else(|| PortError::new("not an Azure DevOps comment"))?;
        let likes = format!("{path}/threads/{tid}/comments/{cid}/likes?api-version=7.1-preview");
        if on { self.send("POST", likes, json!({})) } else { call(self.http.as_ref(), self.req("DELETE", likes)) }.map(|_| ())
    }
}

#[cfg(test)]
mod tests;
