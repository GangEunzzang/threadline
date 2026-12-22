//! GitHub through the GitHub CLI (`gh`), which keeps the sign-in.

use crate::CONVERSATION;
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests};
use tl_core::{t, CheckState, GitHost, MergeStyle, PrCheck, PrComment, PrStatus, PrThreads, Reaction, ReactionCount, ReviewThread, ThreadComment};

mod watch;

/// Whether `gh` can be asked anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhState {
    Ready,
    /// Not installed.
    Missing,
    SignedOut,
}

pub trait Gh: Send + Sync {
    /// stdout of `gh <args>` run in `dir`.
    fn run(&self, dir: &Path, args: &[&str]) -> PortResult<String>;
    /// Why gh can't be used; None when it's installed and signed in.
    fn unavailable(&self) -> Option<String>;
    /// stdout and whether gh succeeded, for calls whose failure still carries an answer: `gh api -i` exits 1 on a 304.
    fn fetch(&self, dir: &Path, args: &[&str]) -> PortResult<(bool, String)> {
        self.run(dir, args).map(|out| (true, out))
    }
    fn state(&self) -> GhState {
        if self.unavailable().is_some() { GhState::SignedOut } else { GhState::Ready }
    }
}

pub struct GhCommand;

impl Gh for GhCommand {
    fn run(&self, dir: &Path, args: &[&str]) -> PortResult<String> {
        let out = Command::new("gh").args(args).current_dir(dir).output().map_err(|e| PortError::new(format!("gh: {e}")))?;
        if !out.status.success() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn fetch(&self, dir: &Path, args: &[&str]) -> PortResult<(bool, String)> {
        let out = Command::new("gh").args(args).current_dir(dir).output().map_err(|e| PortError::new(format!("gh: {e}")))?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        if !out.status.success() && text.trim().is_empty() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok((out.status.success(), text))
    }

    fn state(&self) -> GhState {
        match Command::new("gh").args(["auth", "token"]).output() {
            Err(_) => GhState::Missing,
            Ok(out) if !out.status.success() || out.stdout.iter().all(u8::is_ascii_whitespace) => GhState::SignedOut,
            Ok(_) => GhState::Ready,
        }
    }

    fn unavailable(&self) -> Option<String> {
        match Command::new("gh").args(["auth", "status"]).output() {
            Err(_) => Some(t!("Install the GitHub CLI (gh) to open pull requests from here.", "여기서 PR을 열려면 GitHub CLI(gh)를 설치해 주세요.")),
            Ok(out) if !out.status.success() => Some(t!("Sign in to the GitHub CLI first: run gh auth login.", "먼저 GitHub CLI에 로그인해 주세요. gh auth login을 실행하면 돼요.")),
            Ok(_) => None,
        }
    }
}

pub struct Github {
    gh: Arc<dyn Gh>,
    watch: watch::Cache,
}

impl Github {
    pub fn new(gh: Arc<dyn Gh>) -> Self {
        Self { gh, watch: watch::Cache::default() }
    }

    fn json(&self, dir: &Path, args: &[&str]) -> PortResult<Value> {
        let out = self.gh.run(dir, args)?;
        serde_json::from_str(&out).map_err(|e| PortError::new(format!("gh returned something unexpected: {e}")))
    }

    fn graphql(&self, dir: &Path, query: &str, vars: &[(&str, &str)]) -> PortResult<Value> {
        let q = format!("query={query}");
        let mut args = vec!["api".to_string(), "graphql".into(), "-f".into(), q];
        for (k, v) in vars {
            args.push(if *k == "number" { "-F".into() } else { "-f".into() });
            args.push(format!("{k}={v}"));
        }
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let v = self.json(dir, &refs)?;
        if let Some(err) = v["errors"].as_array().and_then(|e| e.first()) {
            return Err(PortError::new(err["message"].as_str().unwrap_or("GitHub refused the request").to_string()));
        }
        Ok(v)
    }

    fn run(&self, dir: &Path, args: &[&str]) -> PortResult<()> {
        self.gh.run(dir, args).map(|_| ())
    }

    /// The repository's allowed merge methods change rarely, so they're asked for at most every 10 minutes.
    fn merge_settings(&self, dir: &Path, url: &str) -> Option<MergeSettings> {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        use std::time::{Duration, Instant};
        static CACHE: OnceLock<Mutex<HashMap<String, (Instant, MergeSettings)>>> = OnceLock::new();
        let repo = repo_path(url)?;
        let cache = CACHE.get_or_init(Default::default);
        if let Some((at, s)) = cache.lock().ok()?.get(&repo)
            && at.elapsed() < Duration::from_secs(600)
        {
            return Some(s.clone());
        }
        let v = self.json(dir, &["api", &repo]).ok()?;
        let settings = parse_merge_settings(&v);
        cache.lock().ok()?.insert(repo, (Instant::now(), settings.clone()));
        Some(settings)
    }
}

const THREADS: &str = "query($owner:String!,$repo:String!,$number:Int!){repository(owner:$owner,name:$repo){pullRequest(number:$number){\
reviewThreads(first:100){nodes{id isResolved path line originalLine comments(first:50){nodes{id author{login} body createdAt reactionGroups{content viewerHasReacted reactors{totalCount}}}}}}\
reviews(first:50){nodes{id author{login} body createdAt reactionGroups{content viewerHasReacted reactors{totalCount}}}}\
comments(first:100){nodes{id author{login} body createdAt reactionGroups{content viewerHasReacted reactors{totalCount}}}}}}}";

impl PullRequests for Github {
    fn unavailable_reason(&self) -> Option<String> {
        self.gh.unavailable()
    }

    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        let mut args = vec!["pr", "create", "--head", pr.branch, "--base", pr.base, "--title", pr.title, "--body", pr.body];
        if pr.draft {
            args.push("--draft");
        }
        let text = self.gh.run(pr.dir, &args)?;
        text.lines()
            .rev()
            .find(|l| l.starts_with("http"))
            .map(str::to_string)
            .ok_or_else(|| PortError::new("gh did not return a pull request link"))
    }

    fn publish(&self, dir: &Path, name: &str) -> PortResult<String> {
        let source = dir.to_string_lossy();
        let text = self.gh.run(dir, &["repo", "create", name, "--private", "--source", &source, "--remote", "origin", "--push"])?;
        Ok(text.lines().rev().find(|l| l.trim_start().starts_with("http")).map(|l| l.trim().to_string()).unwrap_or_default())
    }

    fn status(&self, dir: &Path, url: &str) -> PortResult<PrStatus> {
        let view = self.json(dir, &["pr", "view", url, "--json", "state,statusCheckRollup,reviews,comments,isDraft,headRefOid,baseRefName,mergeStateStatus,autoMergeRequest"])?;
        let mut status = parse_status(url, &view);
        if let Some(api) = review_comments_path(url)
            && let Ok(lines) = self.json(dir, &["api", &api])
        {
            status.comments.extend(parse_line_comments(&lines));
        }
        if let Some((methods, auto)) = self.merge_settings(dir, url) {
            status.methods = methods;
            status.auto_merge_allowed = auto;
        }
        Ok(status)
    }

    fn details(&self, dir: &Path, url: &str) -> PortResult<tl_core::links::PrDetails> {
        let v = self.json(dir, &["pr", "view", url, "--json", "number,title,body,url,headRefName,baseRefName,state,isCrossRepository"])?;
        Ok(parse_details(&v))
    }

    fn merge(&self, dir: &Path, url: &str, style: MergeStyle, auto: bool) -> PortResult<()> {
        let mut args = vec!["pr", "merge", url, style.flag()];
        if auto {
            args.push("--auto");
        }
        self.run(dir, &args)
    }

    fn cancel_auto_merge(&self, dir: &Path, url: &str) -> PortResult<()> {
        self.run(dir, &["pr", "merge", url, "--disable-auto"])
    }

    fn request_review(&self, dir: &Path, url: &str, reviewer: &str) -> PortResult<()> {
        self.run(dir, &["pr", "edit", url, &format!("--add-reviewer={reviewer}")])
    }

    fn mark_ready(&self, dir: &Path, url: &str) -> PortResult<()> {
        self.run(dir, &["pr", "ready", url])
    }

    fn open_list(&self, dir: &Path) -> PortResult<Vec<tl_core::automation::OpenPr>> {
        Ok(parse_open(&self.json(dir, &["pr", "list", "--state", "open", "--limit", "50", "--json", "number,url,title,headRefName,baseRefName"])?))
    }

    fn recent(&self, dir: &Path, days: u32) -> PortResult<Vec<tl_core::capture::PrInfo>> {
        let list = self.json(dir, &["pr", "list", "--state", "all", "--limit", "300", "--json", "number,title,url,state,isDraft,headRefName,createdAt,mergedAt,closedAt,updatedAt,body"])?;
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) - i64::from(days) * 86_400_000;
        Ok(parse_recent(&list, since))
    }

    fn retarget(&self, dir: &Path, url: &str, base: &str) -> PortResult<()> {
        self.run(dir, &["pr", "edit", url, "--base", base])
    }

    fn edit_body(&self, dir: &Path, url: &str, body: &str) -> PortResult<()> {
        self.run(dir, &["pr", "edit", url, "--body", body])
    }

    fn threads(&self, dir: &Path, url: &str) -> PortResult<PrThreads> {
        let (owner, repo, number) = pull_parts(url).ok_or_else(|| PortError::new("not a GitHub pull request link"))?;
        let v = self.graphql(dir, THREADS, &[("owner", owner), ("repo", repo), ("number", number)])?;
        Ok(PrThreads { host: GitHost::Github, threads: parse_threads(&v), reactions: Reaction::ALL.to_vec() })
    }

    fn reply(&self, dir: &Path, url: &str, thread: Option<&str>, body: &str) -> PortResult<()> {
        match thread.filter(|t| *t != CONVERSATION) {
            None => self.run(dir, &["pr", "comment", url, "--body", body]),
            Some(id) => self
                .graphql(dir, "mutation($id:ID!,$body:String!){addPullRequestReviewThreadReply(input:{pullRequestReviewThreadId:$id,body:$body}){comment{id}}}", &[("id", id), ("body", body)])
                .map(|_| ()),
        }
    }

    fn resolve(&self, dir: &Path, _url: &str, thread: &str, resolved: bool) -> PortResult<()> {
        let q = if resolved {
            "mutation($id:ID!){resolveReviewThread(input:{threadId:$id}){thread{id}}}"
        } else {
            "mutation($id:ID!){unresolveReviewThread(input:{threadId:$id}){thread{id}}}"
        };
        self.graphql(dir, q, &[("id", thread)]).map(|_| ())
    }

    fn react(&self, dir: &Path, _url: &str, comment: &str, reaction: Reaction, on: bool) -> PortResult<()> {
        let q = if on {
            "mutation($id:ID!,$content:ReactionContent!){addReaction(input:{subjectId:$id,content:$content}){reaction{content}}}"
        } else {
            "mutation($id:ID!,$content:ReactionContent!){removeReaction(input:{subjectId:$id,content:$content}){reaction{content}}}"
        };
        self.graphql(dir, q, &[("id", comment), ("content", reaction_name(reaction))]).map(|_| ())
    }
}

type MergeSettings = (Vec<MergeStyle>, bool);

/// How much of a pull request's description is kept with collected work.
const BODY_CHARS: usize = 800;

pub(crate) fn parse_open(list: &Value) -> Vec<tl_core::automation::OpenPr> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some(tl_core::automation::OpenPr { number: p.get("number")?.as_u64()?, url: text(p, "url"), title: text(p, "title"), head: text(p, "headRefName"), base: text(p, "baseRefName") })
        })
        .collect()
}

/// Pull requests of any state, dated by when they were merged, closed or opened; ones untouched since `since_ms` are left out.
pub(crate) fn parse_recent(list: &Value, since_ms: i64) -> Vec<tl_core::capture::PrInfo> {
    use tl_core::capture::{PrInfo, PrState};
    let when = |p: &Value, k: &str| p.get(k).and_then(Value::as_str).and_then(crate::http::parse_time);
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let state = match (text(p, "state").as_str(), p.get("isDraft").and_then(Value::as_bool).unwrap_or(false)) {
                ("MERGED", _) => PrState::Merged,
                ("CLOSED", _) => PrState::Closed,
                (_, true) => PrState::Draft,
                _ => PrState::Open,
            };
            let at_ms = match state {
                PrState::Merged => when(p, "mergedAt"),
                PrState::Closed => when(p, "closedAt"),
                _ => None,
            }
            .or_else(|| when(p, "createdAt"))?;
            if when(p, "updatedAt").unwrap_or(at_ms) < since_ms {
                return None;
            }
            Some(PrInfo { number: p.get("number")?.as_u64()?, title: text(p, "title"), url: text(p, "url"), state, branch: text(p, "headRefName"), at_ms, body: Some(text(p, "body").chars().take(BODY_CHARS).collect::<String>()).filter(|b| !b.trim().is_empty()) })
        })
        .collect()
}

pub(crate) fn parse_merge_settings(v: &Value) -> MergeSettings {
    let on = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(true);
    let methods = [("allow_squash_merge", MergeStyle::Squash), ("allow_merge_commit", MergeStyle::Merge), ("allow_rebase_merge", MergeStyle::Rebase)]
        .into_iter()
        .filter(|(k, _)| on(k))
        .map(|(_, m)| m)
        .collect();
    (methods, v.get("allow_auto_merge").and_then(|x| x.as_bool()).unwrap_or(false))
}

/// `https://github.com/o/r/pull/7` → (`o`, `r`, `7`)
fn pull_parts(url: &str) -> Option<(&str, &str, &str)> {
    let rest = url.split("github.com/").nth(1)?;
    let mut parts = rest.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(o), Some(r), Some("pull"), Some(n)) if !o.is_empty() && !r.is_empty() => Some((o, r, n.split(['#', '?']).next()?)),
        _ => None,
    }
}

/// `https://github.com/o/r/pull/7` → `repos/o/r`
fn repo_path(url: &str) -> Option<String> {
    let rest = url.split("github.com/").nth(1)?;
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [owner, repo, ..] if !owner.is_empty() && !repo.is_empty() => Some(format!("repos/{owner}/{repo}")),
        _ => None,
    }
}

/// `https://github.com/o/r/pull/7` → `repos/o/r/pulls/7/comments`
fn review_comments_path(url: &str) -> Option<String> {
    let (o, r, n) = pull_parts(url)?;
    Some(format!("repos/{o}/{r}/pulls/{n}/comments"))
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

pub(crate) fn parse_details(v: &Value) -> tl_core::links::PrDetails {
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    tl_core::links::PrDetails {
        number: v["number"].as_u64().unwrap_or_default(),
        title: text("title"),
        body: text("body"),
        url: text("url"),
        head: text("headRefName"),
        base: text("baseRefName"),
        state: text("state"),
        fork: v["isCrossRepository"].as_bool().unwrap_or(false),
    }
}

pub(crate) fn parse_status(url: &str, v: &Value) -> PrStatus {
    let checks = v["statusCheckRollup"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|c| {
                    let name = if c.get("name").is_some() { text(c, "name") } else { text(c, "context") };
                    let verdict = if c.get("conclusion").is_some() { text(c, "conclusion") } else { text(c, "state") };
                    let state = match verdict.to_ascii_uppercase().as_str() {
                        "SUCCESS" | "NEUTRAL" => CheckState::Pass,
                        "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => CheckState::Fail,
                        "SKIPPED" => CheckState::Skipped,
                        _ => CheckState::Pending,
                    };
                    let link = if c.get("detailsUrl").is_some() { text(c, "detailsUrl") } else { text(c, "targetUrl") };
                    PrCheck { name, state, url: (!link.is_empty()).then_some(link) }
                })
                .collect()
        })
        .unwrap_or_default();
    let mut comments = Vec::new();
    for key in ["reviews", "comments"] {
        for c in v[key].as_array().into_iter().flatten() {
            let body = text(c, "body");
            if body.trim().is_empty() {
                continue;
            }
            comments.push(PrComment { author: text(&c["author"], "login"), body, path: None, line: None });
        }
    }
    let auto_merge = match v["autoMergeRequest"]["mergeMethod"].as_str().map(str::to_ascii_uppercase).as_deref() {
        Some("SQUASH") => Some(MergeStyle::Squash),
        Some("REBASE") => Some(MergeStyle::Rebase),
        Some(_) => Some(MergeStyle::Merge),
        None => None,
    };
    PrStatus {
        url: url.into(),
        state: text(v, "state"),
        checks,
        comments,
        draft: v["isDraft"].as_bool().unwrap_or(false),
        head: text(v, "headRefOid"),
        base: text(v, "baseRefName"),
        merge_state: text(v, "mergeStateStatus"),
        auto_merge,
        methods: Vec::new(),
        auto_merge_allowed: false,
        host: GitHost::Github,
    }
}

pub(crate) fn parse_line_comments(v: &Value) -> Vec<PrComment> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|c| PrComment {
            author: text(&c["user"], "login"),
            body: text(c, "body"),
            path: c.get("path").and_then(|p| p.as_str()).map(String::from),
            line: c.get("line").and_then(|l| l.as_u64()).map(|l| l as u32),
        })
        .collect()
}

fn reaction_name(r: Reaction) -> &'static str {
    match r {
        Reaction::ThumbsUp => "THUMBS_UP",
        Reaction::ThumbsDown => "THUMBS_DOWN",
        Reaction::Heart => "HEART",
        Reaction::Hooray => "HOORAY",
        Reaction::Rocket => "ROCKET",
        Reaction::Eyes => "EYES",
    }
}

fn comment(c: &Value) -> ThreadComment {
    let reactions = c["reactionGroups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let reaction = Reaction::ALL.into_iter().find(|r| Some(reaction_name(*r)) == g["content"].as_str())?;
            let count = g["reactors"]["totalCount"].as_u64().unwrap_or(0) as u32;
            (count > 0).then(|| ReactionCount { reaction, count, mine: g["viewerHasReacted"].as_bool().unwrap_or(false) })
        })
        .collect();
    ThreadComment {
        id: text(c, "id"),
        author: text(&c["author"], "login"),
        body: text(c, "body"),
        at_ms: c["createdAt"].as_str().and_then(crate::http::parse_time),
        reactions,
    }
}

pub(crate) fn parse_threads(v: &Value) -> Vec<ReviewThread> {
    let pr = &v["data"]["repository"]["pullRequest"];
    let mut conversation: Vec<ThreadComment> = ["reviews", "comments"]
        .iter()
        .flat_map(|k| pr[*k]["nodes"].as_array().into_iter().flatten())
        .filter(|c| !text(c, "body").trim().is_empty())
        .map(comment)
        .collect();
    conversation.sort_by_key(|c| c.at_ms.unwrap_or(0));
    let mut out: Vec<ReviewThread> = pr["reviewThreads"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| ReviewThread {
            id: text(t, "id"),
            path: t["path"].as_str().map(String::from),
            line: t["line"].as_u64().or_else(|| t["originalLine"].as_u64()).map(|l| l as u32),
            resolved: t["isResolved"].as_bool().unwrap_or(false),
            resolvable: true,
            comments: t["comments"]["nodes"].as_array().into_iter().flatten().map(comment).collect(),
        })
        .collect();
    if !conversation.is_empty() {
        out.insert(0, ReviewThread { id: CONVERSATION.into(), path: None, line: None, resolved: false, resolvable: false, comments: conversation });
    }
    out
}

#[cfg(test)]
mod tests;
