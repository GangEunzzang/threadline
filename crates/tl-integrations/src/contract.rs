//! One suite every host passes, run against recorded answers.
//!
//! Every host's fixtures describe the same pull request #7: `feat/coupons` into `main`, head `abc123`,
//! a passing `build` check and a failing `test` check, a line thread on `src/cart.rs:23` started by
//! `mina` with a reply from `you`, and a general comment from `ana`.

use crate::http::{Http, Request, Response};
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests};
use tl_core::{CheckState, GitHost, MergeStyle, Reaction};

/// Answers requests from fixtures, matched by method and a piece of the URL (or the whole path, for recordings), and keeps every request it got.
pub struct Replay {
    routes: Vec<(String, String, u16, Value)>,
    exact: bool,
    pub calls: Mutex<Vec<String>>,
    pub bodies: Mutex<Vec<Value>>,
}

fn path_of(url: &str) -> String {
    url.split_once("://").map(|(_, r)| r.split_once('/').map(|(_, p)| format!("/{p}")).unwrap_or_default()).unwrap_or_default()
}

impl Replay {
    pub fn new(routes: Vec<(&'static str, &'static str, u16, &str)>) -> Self {
        let routes = routes.into_iter().map(|(m, u, s, b)| (m.to_string(), u.to_string(), s, if b.is_empty() { Value::Null } else { serde_json::from_str(b).expect("fixture json") })).collect();
        Self { routes, exact: false, calls: Mutex::new(Vec::new()), bodies: Mutex::new(Vec::new()) }
    }

    /// Answers from a recording a live run wrote; the first answer per method and path wins.
    pub fn recorded(json: &str) -> Self {
        let list: Vec<Value> = serde_json::from_str(json).expect("recording json");
        let routes = list.into_iter().map(|r| (r["method"].as_str().unwrap_or_default().to_string(), r["path"].as_str().unwrap_or_default().to_string(), r["status"].as_u64().unwrap_or(200) as u16, r["body"].clone())).collect();
        Self { routes, exact: true, calls: Mutex::new(Vec::new()), bodies: Mutex::new(Vec::new()) }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("calls").clone()
    }
}

impl Http for Replay {
    fn send(&self, req: &Request) -> PortResult<Response> {
        let path = path_of(&req.url);
        self.calls.lock().expect("calls").push(format!("{} {path}", req.method));
        if let Some(b) = &req.body {
            self.bodies.lock().expect("bodies").push(b.clone());
        }
        assert!(!req.headers.is_empty(), "every request is signed in");
        self.routes
            .iter()
            .find(|(m, u, _, _)| *m == req.method && if self.exact { path == *u } else { path.contains(u.as_str()) })
            .map(|(_, _, s, b)| Response { status: *s, body: b.clone() })
            .ok_or_else(|| PortError::new(format!("no fixture for {} {path}", req.method)))
    }
}

/// Passes requests to a real server and keeps every answer, to save as a fixture.
pub struct Recorder<H: Http> {
    pub inner: H,
    pub log: Mutex<Vec<Value>>,
}

impl<H: Http> Http for Recorder<H> {
    fn send(&self, req: &Request) -> PortResult<Response> {
        let resp = self.inner.send(req)?;
        self.log.lock().expect("log").push(serde_json::json!({"method": req.method, "path": path_of(&req.url), "status": resp.status, "body": resp.body}));
        Ok(resp)
    }
}

pub struct Expect {
    pub host: GitHost,
    pub url: &'static str,
    pub head: &'static str,
    pub auto_merge: bool,
    pub reactions: bool,
    pub resolves: bool,
}

pub fn suite(h: &dyn PullRequests, e: &Expect) {
    let dir = Path::new(".");
    let url = h.open(PullRequest { dir, branch: "feat/coupons", base: "main", title: "Coupons", body: "Body", draft: true }).expect("open");
    assert_eq!(url, e.url);

    let s = h.status(dir, &url).expect("status");
    assert_eq!(s.host, e.host);
    assert!(s.open(), "state {}", s.state);
    assert_eq!(s.head, e.head);
    assert_eq!(s.base, "main");
    let state = |name: &str| s.checks.iter().find(|c| c.name == name).map(|c| c.state);
    assert_eq!(state("build"), Some(CheckState::Pass), "{:?}", s.checks);
    assert_eq!(state("test"), Some(CheckState::Fail), "{:?}", s.checks);
    assert_eq!(s.settled_failures(), Some(vec!["test".to_string()]));
    assert!(!s.methods.is_empty());
    assert_eq!(s.auto_merge_allowed, e.auto_merge);
    assert!(s.comments.iter().any(|c| c.author == "mina" && c.path.as_deref() == Some("src/cart.rs") && c.line == Some(23)), "{:?}", s.comments);

    h.merge(dir, &url, MergeStyle::Squash, false).expect("merge");
    if e.auto_merge {
        h.merge(dir, &url, MergeStyle::Squash, true).expect("auto-merge");
        h.cancel_auto_merge(dir, &url).expect("auto-merge off");
    }
    h.mark_ready(dir, &url).expect("ready");
    h.retarget(dir, &url, "main").expect("retarget");

    let t = h.threads(dir, &url).expect("threads");
    assert_eq!(t.host, e.host);
    let line = t.threads.iter().find(|t| t.path.is_some()).expect("a line thread");
    assert_eq!((line.path.as_deref(), line.line), (Some("src/cart.rs"), Some(23)));
    assert_eq!(line.comments.iter().map(|c| c.author.as_str()).collect::<Vec<_>>(), vec!["mina", "you"]);
    assert!(line.comments[0].body.contains("rounding"));
    assert!(line.comments[0].at_ms.is_some_and(|ms| ms > 0));
    assert_eq!(line.resolvable, e.resolves);
    let general = t.threads.iter().find(|t| t.path.is_none()).expect("the conversation");
    assert!(general.comments.iter().any(|c| c.author == "ana" && c.body.contains("Looks close")));

    h.reply(dir, &url, Some(&line.id), "Done").expect("reply in thread");
    h.reply(dir, &url, None, "Thanks").expect("comment");
    if e.resolves {
        h.resolve(dir, &url, &line.id, true).expect("resolve");
    }
    assert_eq!(!t.reactions.is_empty(), e.reactions);
    if e.reactions {
        let first = &line.comments[0];
        assert!(first.reactions.iter().any(|r| r.reaction == Reaction::ThumbsUp && r.count >= 1), "{:?}", first.reactions);
        h.react(dir, &url, &first.id, Reaction::ThumbsUp, true).expect("react");
    }
}
