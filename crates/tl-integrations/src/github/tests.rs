use super::*;
use crate::contract::{suite, Expect};
use std::sync::Mutex;

/// Answers `gh` runs from fixtures, matched by a piece of the joined arguments.
struct ReplayGh {
    routes: Vec<(&'static str, &'static str)>,
    calls: Mutex<Vec<String>>,
}

impl Gh for ReplayGh {
    fn run(&self, _dir: &Path, args: &[&str]) -> PortResult<String> {
        let joined = args.join(" ");
        self.calls.lock().expect("calls").push(joined.clone());
        self.routes.iter().find(|(p, _)| joined.contains(p)).map(|(_, out)| out.to_string()).ok_or_else(|| PortError::new(format!("no fixture for gh {joined}")))
    }

    fn unavailable(&self) -> Option<String> {
        None
    }
}

fn replay() -> Arc<ReplayGh> {
    Arc::new(ReplayGh {
        routes: vec![
            ("pr create", "https://github.com/o/shop/pull/7\n"),
            ("pr view", include_str!("../../fixtures/github/pr_view.json")),
            ("pulls/7/comments", include_str!("../../fixtures/github/review_comments.json")),
            ("api repos/o/shop", r#"{"allow_squash_merge": true, "allow_merge_commit": true, "allow_rebase_merge": false, "allow_auto_merge": true}"#),
            ("pr merge", ""),
            ("pr ready", ""),
            ("pr edit", ""),
            ("pr comment", ""),
            ("reviewThreads", include_str!("../../fixtures/github/threads.json")),
            ("addPullRequestReviewThreadReply", r#"{"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "PRRC_x"}}}}"#),
            ("resolveReviewThread", r#"{"data": {"resolveReviewThread": {"thread": {"id": "PRRT_1"}}}}"#),
            ("addReaction", r#"{"data": {"addReaction": {"reaction": {"content": "THUMBS_UP"}}}}"#),
        ],
        calls: Mutex::new(Vec::new()),
    })
}

#[test]
fn passes_the_contract() {
    let gh = replay();
    suite(&Github::new(gh.clone()), &Expect { host: GitHost::Github, url: "https://github.com/o/shop/pull/7", head: "abc123", auto_merge: true, reactions: true, resolves: true });
    let calls = gh.calls.lock().expect("calls").clone();
    assert!(calls.iter().any(|c| c.starts_with("pr create --head feat/coupons --base main") && c.ends_with("--draft")), "{calls:?}");
    assert!(calls.iter().any(|c| c == "pr merge https://github.com/o/shop/pull/7 --squash --auto"));
    assert!(calls.iter().any(|c| c == "pr edit https://github.com/o/shop/pull/7 --base main"));
    assert!(calls.iter().any(|c| c.contains("-F number=7") && c.contains("-f owner=o")));
}

#[test]
fn reads_pr_checks_and_comments() {
    let view = serde_json::json!({
        "state": "OPEN",
        "statusCheckRollup": [
            {"__typename": "CheckRun", "name": "rust", "conclusion": "FAILURE", "detailsUrl": "https://ci/1"},
            {"__typename": "CheckRun", "name": "web", "conclusion": "", "status": "IN_PROGRESS"},
            {"__typename": "StatusContext", "context": "deploy", "state": "SUCCESS", "targetUrl": ""}
        ],
        "reviews": [{"author": {"login": "ana"}, "body": "Looks close", "state": "COMMENTED"}, {"author": {"login": "bo"}, "body": "", "state": "APPROVED"}],
        "comments": []
    });
    let s = parse_status("https://github.com/o/r/pull/7", &view);
    assert_eq!(s.checks.iter().map(|c| c.state).collect::<Vec<_>>(), vec![CheckState::Fail, CheckState::Pending, CheckState::Pass]);
    assert_eq!(s.comments.len(), 1);
    assert_eq!(review_comments_path("https://github.com/o/r/pull/7").as_deref(), Some("repos/o/r/pulls/7/comments"));
    let lines = parse_line_comments(&serde_json::json!([{"user": {"login": "cy"}, "body": "Nit", "path": "a.rs", "line": 4}]));
    assert_eq!(lines[0].line, Some(4));
}

#[test]
fn reads_merge_settings_and_auto_merge() {
    let (methods, auto) = parse_merge_settings(&serde_json::json!({"allow_squash_merge": true, "allow_merge_commit": false, "allow_rebase_merge": true, "allow_auto_merge": true}));
    assert_eq!(methods, vec![MergeStyle::Squash, MergeStyle::Rebase]);
    assert!(auto);
    assert_eq!(repo_path("https://github.com/o/r/pull/7").as_deref(), Some("repos/o/r"));
    let s = parse_status("u", &serde_json::json!({"state": "OPEN", "isDraft": true, "headRefOid": "abc", "autoMergeRequest": {"mergeMethod": "SQUASH"}, "mergeStateStatus": "BLOCKED"}));
    assert!(s.draft && s.head == "abc" && s.auto_merge == Some(MergeStyle::Squash) && s.merge_state == "BLOCKED");
    assert_eq!(parse_status("u", &serde_json::json!({"state": "OPEN", "autoMergeRequest": null})).auto_merge, None);
}

#[test]
fn reads_open_pull_requests() {
    let list = serde_json::json!([{"number": 12, "url": "https://github.com/o/r/pull/12", "title": "Fix", "headRefName": "fix", "baseRefName": "main"}, {"title": "no number"}]);
    let prs = super::parse_open(&list);
    assert_eq!(prs.len(), 1);
    assert_eq!((prs[0].number, prs[0].head.as_str(), prs[0].base.as_str()), (12, "fix", "main"));
}

#[test]
fn lists_recent_pull_requests_in_every_state() {
    use tl_core::capture::PrState;
    let list = serde_json::json!([
        {"number": 11, "title": "Bulk export", "url": "https://github.com/o/r/pull/11", "state": "MERGED", "isDraft": false, "headRefName": "mina/nex-41-bulk-export", "createdAt": "2026-12-01T09:00:00Z", "mergedAt": "2026-12-02T10:00:00Z", "closedAt": "2026-12-02T10:00:00Z", "updatedAt": "2026-12-02T10:00:00Z"},
        {"number": 14, "title": "Retry", "url": "u", "state": "OPEN", "isDraft": true, "headRefName": "mina/nex-41-retry", "createdAt": "2026-12-03T09:00:00Z", "mergedAt": null, "closedAt": null, "updatedAt": "2026-12-03T09:30:00Z"},
        {"number": 9, "title": "Dropped", "url": "u", "state": "CLOSED", "isDraft": false, "headRefName": "x", "createdAt": "2026-11-01T09:00:00Z", "mergedAt": null, "closedAt": "2026-11-02T09:00:00Z", "updatedAt": "2026-11-02T09:00:00Z"}
    ]);
    let since = crate::http::parse_time("2026-12-01T00:00:00Z").expect("a time");
    let prs = super::parse_recent(&list, since);
    assert_eq!(prs.iter().map(|p| (p.number, p.state)).collect::<Vec<_>>(), [(11, PrState::Merged), (14, PrState::Draft)], "one untouched since then is left out");
    assert_eq!(Some(prs[0].at_ms), crate::http::parse_time("2026-12-02T10:00:00Z"), "a merged one is dated by its merge");
    assert_eq!(prs[1].branch, "mina/nex-41-retry");
    assert_eq!(crate::pr_link("git@github.com:o/r.git", GitHost::Github).as_deref(), Some("https://github.com/o/r/pull/{number}"));
    assert_eq!(crate::pr_link("https://gitlab.com/g/sub/r.git", GitHost::Gitlab).as_deref(), Some("https://gitlab.com/g/sub/r/-/merge_requests/{number}"));
}
