//! Gitea and Forgejo through their REST API v1 with an access token.

use crate::http::{call, parse_time, Http, Request};
use crate::remote::Remote;
use crate::secrets::Fields;
use crate::CONVERSATION;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests};
use tl_core::{t, CheckState, GitHost, MergeStyle, PrCheck, PrComment, PrStatus, PrThreads, Reaction, ReactionCount, ReviewThread, ThreadComment};

pub struct Gitea {
    http: Arc<dyn Http>,
    url: String,
    auth: String,
    repo: Option<String>,
}

pub fn check(http: &dyn Http, fields: &Fields) -> PortResult<String> {
    let url = fields.get("url").cloned().unwrap_or_default();
    let me = call(http, Request::new("GET", format!("{url}/api/v1/user")).header("Authorization", crate::secrets::bearer(fields).unwrap_or_else(|| format!("token {}", fields.get("token").cloned().unwrap_or_default()))))?;
    me["login"].as_str().map(String::from).ok_or_else(|| PortError::new(t!("The server didn't accept the token.", "서버가 토큰을 받지 않았어요.")))
}

fn name(r: Reaction) -> &'static str {
    match r {
        Reaction::ThumbsUp => "+1",
        Reaction::ThumbsDown => "-1",
        Reaction::Heart => "heart",
        Reaction::Hooray => "hooray",
        Reaction::Rocket => "rocket",
        Reaction::Eyes => "eyes",
    }
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn id(v: &Value) -> String {
    v["id"].as_u64().map(|n| n.to_string()).unwrap_or_default()
}

fn ready_title(title: &str) -> &str {
    let mut t = title;
    for prefix in ["WIP:", "[WIP]", "Draft:", "[Draft]"] {
        if let Some(rest) = t.strip_prefix(prefix) {
            t = rest.trim_start();
        }
    }
    t
}

/// A line thread's id: the file and line it's on.
fn thread_id(path: &str, line: u32) -> String {
    format!("{path}#{line}")
}

impl Gitea {
    pub fn from_fields(http: Arc<dyn Http>, fields: &Fields, remote: Option<&Remote>) -> Option<Self> {
        let auth = crate::secrets::bearer(fields).unwrap_or(format!("token {}", fields.get("token")?));
        Some(Self { http, url: fields.get("url")?.clone(), auth, repo: remote.map(|r| r.path.clone()) })
    }

    fn req(&self, method: &'static str, path: &str) -> Request {
        Request::new(method, format!("{}/api/v1{path}", self.url)).header("Authorization", self.auth.clone())
    }

    fn get(&self, path: &str) -> PortResult<Value> {
        call(self.http.as_ref(), self.req("GET", path))
    }

    fn send(&self, method: &'static str, path: &str, body: Value) -> PortResult<Value> {
        call(self.http.as_ref(), self.req(method, path).json(body))
    }

    /// `https://git.example.com/o/r/pulls/7` → (`/repos/o/r`, `7`)
    fn pr(&self, url: &str) -> PortResult<(String, String)> {
        let (left, n) = url.rsplit_once("/pulls/").ok_or_else(|| PortError::new("not a Gitea pull request link"))?;
        let path = left.split_once("://").map(|(_, r)| r).unwrap_or(left).split_once('/').map(|(_, p)| p).unwrap_or_default();
        Ok((format!("/repos/{path}"), n.split(['/', '#', '?']).next().unwrap_or_default().to_string()))
    }

    fn line_comments(&self, repo: &str, n: &str) -> PortResult<(Vec<Value>, Vec<Value>)> {
        let reviews = self.get(&format!("{repo}/pulls/{n}/reviews"))?.as_array().cloned().unwrap_or_default();
        let mut lines = Vec::new();
        for r in &reviews {
            if r["comments_count"].as_u64().unwrap_or(1) == 0 {
                continue;
            }
            lines.extend(self.get(&format!("{repo}/pulls/{n}/reviews/{}/comments", id(r)))?.as_array().cloned().unwrap_or_default());
        }
        lines.sort_by_key(|c| c["created_at"].as_str().and_then(parse_time).unwrap_or(0));
        Ok((reviews, lines))
    }
}

fn line_of(c: &Value) -> u32 {
    c["position"].as_u64().filter(|p| *p > 0).or_else(|| c["original_position"].as_u64()).unwrap_or(0) as u32
}

impl PullRequests for Gitea {
    fn unavailable_reason(&self) -> Option<String> {
        None
    }

    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        let repo = self.repo.as_ref().ok_or_else(|| PortError::new(t!("The origin remote isn't on your Gitea server.", "origin 원격이 Gitea 서버에 있지 않아요.")))?;
        let title = if pr.draft { format!("WIP: {}", pr.title) } else { pr.title.to_string() };
        let made = self.send("POST", &format!("/repos/{repo}/pulls"), json!({"head": pr.branch, "base": pr.base, "title": title, "body": pr.body}))?;
        made["html_url"].as_str().map(String::from).ok_or_else(|| PortError::new("Gitea did not return a pull request link"))
    }

    fn status(&self, _dir: &Path, url: &str) -> PortResult<PrStatus> {
        let (repo, n) = self.pr(url)?;
        let pr = self.get(&format!("{repo}/pulls/{n}"))?;
        let head = text(&pr["head"], "sha");
        let checks = if head.is_empty() {
            Vec::new()
        } else {
            self.get(&format!("{repo}/commits/{head}/status"))?["statuses"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| PrCheck {
                    name: text(s, "context"),
                    state: match s["status"].as_str().unwrap_or_default() {
                        "success" => CheckState::Pass,
                        "failure" | "error" => CheckState::Fail,
                        "warning" => CheckState::Skipped,
                        _ => CheckState::Pending,
                    },
                    url: s["target_url"].as_str().filter(|u| !u.is_empty()).map(String::from),
                })
                .collect()
        };
        let settings = self.get(&repo).unwrap_or(Value::Null);
        let on = |k: &str| settings[k].as_bool().unwrap_or(true);
        let methods = [("allow_squash_merge", MergeStyle::Squash), ("allow_merge_commits", MergeStyle::Merge), ("allow_rebase", MergeStyle::Rebase)].into_iter().filter(|(k, _)| on(k)).map(|(_, m)| m).collect();
        let scheduled = self
            .get(&format!("{repo}/issues/{n}/timeline"))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|e| match e["type"].as_str() {
                Some("pull_scheduled_merge") => Some(true),
                Some("pull_cancel_scheduled_merge") => Some(false),
                _ => None,
            })
            .next_back()
            .unwrap_or(false);
        let (_, lines) = self.line_comments(&repo, &n)?;
        let mut comments: Vec<PrComment> =
            lines.iter().filter(|c| c["resolver"].is_null()).map(|c| PrComment { author: text(&c["user"], "login"), body: text(c, "body"), path: c["path"].as_str().map(String::from), line: Some(line_of(c)) }).collect();
        comments.extend(self.get(&format!("{repo}/issues/{n}/comments"))?.as_array().into_iter().flatten().map(|c| PrComment { author: text(&c["user"], "login"), body: text(c, "body"), path: None, line: None }));
        let merged = pr["merged"].as_bool().unwrap_or(false);
        let title = text(&pr, "title");
        Ok(PrStatus {
            url: url.into(),
            state: if merged { "MERGED" } else if pr["state"].as_str() == Some("open") { "OPEN" } else { "CLOSED" }.into(),
            checks,
            comments,
            draft: pr["draft"].as_bool().unwrap_or(false) || ready_title(&title) != title,
            head,
            base: text(&pr["base"], "ref"),
            merge_state: if pr["mergeable"].as_bool() == Some(false) { "DIRTY".into() } else { String::new() },
            auto_merge: (scheduled && !merged).then_some(MergeStyle::Merge),
            methods,
            auto_merge_allowed: true,
            host: GitHost::Gitea,
        })
    }

    fn merge(&self, _dir: &Path, url: &str, style: MergeStyle, auto: bool) -> PortResult<()> {
        let (repo, n) = self.pr(url)?;
        let how = match style {
            MergeStyle::Squash => "squash",
            MergeStyle::Merge => "merge",
            MergeStyle::Rebase => "rebase",
        };
        self.send("POST", &format!("{repo}/pulls/{n}/merge"), json!({"Do": how, "merge_when_checks_succeed": auto})).map(|_| ())
    }

    fn cancel_auto_merge(&self, _dir: &Path, url: &str) -> PortResult<()> {
        let (repo, n) = self.pr(url)?;
        call(self.http.as_ref(), self.req("DELETE", &format!("{repo}/pulls/{n}/merge"))).map(|_| ())
    }

    fn mark_ready(&self, _dir: &Path, url: &str) -> PortResult<()> {
        let (repo, n) = self.pr(url)?;
        let title = text(&self.get(&format!("{repo}/pulls/{n}"))?, "title");
        self.send("PATCH", &format!("{repo}/pulls/{n}"), json!({"title": ready_title(&title)})).map(|_| ())
    }

    fn retarget(&self, _dir: &Path, url: &str, base: &str) -> PortResult<()> {
        let (repo, n) = self.pr(url)?;
        self.send("PATCH", &format!("{repo}/pulls/{n}"), json!({"base": base})).map(|_| ())
    }

    fn edit_body(&self, _dir: &Path, url: &str, body: &str) -> PortResult<()> {
        let (repo, n) = self.pr(url)?;
        self.send("PATCH", &format!("{repo}/pulls/{n}"), json!({"body": body})).map(|_| ())
    }

    fn threads(&self, _dir: &Path, url: &str) -> PortResult<PrThreads> {
        let (repo, n) = self.pr(url)?;
        let me = self.get("/user").map(|v| text(&v, "login")).unwrap_or_default();
        let reactions_of = |cid: &str| -> Vec<ReactionCount> {
            let all = self.get(&format!("{repo}/issues/comments/{cid}/reactions")).unwrap_or(Value::Null);
            Reaction::ALL
                .into_iter()
                .filter_map(|r| {
                    let these: Vec<&Value> = all.as_array().into_iter().flatten().filter(|x| x["content"].as_str() == Some(name(r))).collect();
                    (!these.is_empty()).then(|| ReactionCount { reaction: r, count: these.len() as u32, mine: these.iter().any(|x| x["user"]["login"].as_str() == Some(me.as_str())) })
                })
                .collect()
        };
        let comment = |c: &Value| ThreadComment { id: id(c), author: text(&c["user"], "login"), body: text(c, "body"), at_ms: c["created_at"].as_str().and_then(parse_time), reactions: reactions_of(&id(c)) };
        let (reviews, lines) = self.line_comments(&repo, &n)?;
        let mut threads: Vec<ReviewThread> = Vec::new();
        for c in &lines {
            let path = text(c, "path");
            let line = line_of(c);
            let key = thread_id(&path, line);
            let item = comment(c);
            match threads.iter_mut().find(|t| t.id == key) {
                Some(t) => {
                    t.comments.push(item);
                    t.resolved = t.resolved && !c["resolver"].is_null();
                }
                None => threads.push(ReviewThread { id: key, path: Some(path), line: Some(line), resolved: !c["resolver"].is_null(), resolvable: false, comments: vec![item] }),
            }
        }
        let mut conversation: Vec<ThreadComment> = self.get(&format!("{repo}/issues/{n}/comments"))?.as_array().into_iter().flatten().map(comment).collect();
        conversation.extend(reviews.iter().filter(|r| !text(r, "body").trim().is_empty()).map(|r| ThreadComment {
            id: format!("review-{}", id(r)),
            author: text(&r["user"], "login"),
            body: text(r, "body"),
            at_ms: r["submitted_at"].as_str().and_then(parse_time),
            reactions: Vec::new(),
        }));
        conversation.sort_by_key(|c| c.at_ms.unwrap_or(0));
        if !conversation.is_empty() {
            threads.insert(0, ReviewThread { id: CONVERSATION.into(), path: None, line: None, resolved: false, resolvable: false, comments: conversation });
        }
        Ok(PrThreads { host: GitHost::Gitea, threads, reactions: Reaction::ALL.to_vec() })
    }

    fn reply(&self, _dir: &Path, url: &str, thread: Option<&str>, body: &str) -> PortResult<()> {
        let (repo, n) = self.pr(url)?;
        let line_thread = thread.filter(|t| *t != CONVERSATION).and_then(|t| t.rsplit_once('#')).and_then(|(p, l)| Some((p.to_string(), l.parse::<u32>().ok()?)));
        match line_thread {
            Some((path, line)) => self.send("POST", &format!("{repo}/pulls/{n}/reviews"), json!({"event": "COMMENT", "body": "", "comments": [{"path": path, "new_position": line, "body": body}]})),
            None => self.send("POST", &format!("{repo}/issues/{n}/comments"), json!({"body": body})),
        }
        .map(|_| ())
    }

    fn react(&self, _dir: &Path, url: &str, comment: &str, reaction: Reaction, on: bool) -> PortResult<()> {
        if comment.starts_with("review-") {
            return Err(PortError::new(t!("Gitea takes reactions on comments, not on review summaries.", "Gitea는 리뷰 요약이 아니라 의견에만 반응을 받아요.")));
        }
        let (repo, _) = self.pr(url)?;
        let path = format!("{repo}/issues/comments/{comment}/reactions");
        let body = json!({"content": name(reaction)});
        if on { self.send("POST", &path, body) } else { self.send("DELETE", &path, body) }.map(|_| ())
    }
}

#[cfg(test)]
mod tests;
