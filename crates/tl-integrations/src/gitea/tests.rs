use super::*;
use crate::contract::{suite, Expect, Recorder, Replay};
use crate::http::Curl;

/// Recorded from Gitea 1.22.6 by `live_server_end_to_end`.
const RECORDED: &str = include_str!("../../fixtures/gitea/recorded.json");
const HEAD: &str = include_str!("../../fixtures/gitea/head.txt");
const URL: &str = "http://localhost:3999/you/shop/pulls/1";

fn fields(url: &str, token: &str) -> Fields {
    [("url".to_string(), url.to_string()), ("token".to_string(), token.to_string())].into()
}

fn remote() -> Remote {
    Remote { host: "localhost".into(), path: "you/shop".into() }
}

#[test]
fn passes_the_contract_on_a_recording() {
    let http = Arc::new(Replay::recorded(RECORDED));
    let h = Gitea::from_fields(http.clone(), &fields("http://localhost:3999", "t"), Some(&remote())).expect("host");
    suite(&h, &Expect { host: GitHost::Gitea, url: URL, head: HEAD.trim(), auto_merge: true, reactions: true, resolves: false });
    let bodies = http.bodies.lock().expect("bodies").clone();
    assert_eq!(bodies[0]["title"], "WIP: Coupons", "a draft is opened with the WIP: prefix");
    assert!(bodies.iter().any(|b| b["Do"] == "squash" && b["merge_when_checks_succeed"] == true));
    assert!(bodies.iter().any(|b| b["comments"][0]["new_position"] == 23), "a reply in a line thread is a comment on the same line");
}

#[test]
fn drops_the_draft_prefix() {
    assert_eq!(ready_title("WIP: Coupons"), "Coupons");
    assert_eq!(ready_title("[WIP] Draft: Coupons"), "Coupons");
    assert_eq!(ready_title("Coupons"), "Coupons");
}

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| panic!("{key} is needed"))
}

fn seed(url: &str, token: &str, path: &str, body: Value) -> Value {
    call(&Curl, Request::new("POST", format!("{url}/api/v1{path}")).header("Authorization", format!("token {token}")).json(body)).expect("seed")
}

/// Runs every call against a real Gitea and writes what it answered to fixtures/gitea.
/// TL_FORGE_URL, TL_FORGE_YOU, TL_FORGE_MINA and TL_FORGE_ANA: the server and three users' tokens; `you/shop` has `feat/coupons`
/// with 30 lines in src/cart.rs and a passing `build` and failing `test` status.
#[test]
#[ignore = "needs a live Gitea server"]
fn live_server_end_to_end() {
    let url = env("TL_FORGE_URL");
    let you = fields(&url, &env("TL_FORGE_YOU"));
    let rec = Arc::new(Recorder { inner: Curl, log: Default::default() });
    let h = Gitea::from_fields(rec.clone(), &you, Some(&remote())).expect("host");
    let plain = Gitea::from_fields(Arc::new(Curl), &you, Some(&remote())).expect("host");
    let dir = Path::new(".");

    let pr = h.open(PullRequest { dir, branch: "feat/coupons", base: "main", title: "Coupons", body: "Body", draft: true }).expect("open");
    let n = pr.rsplit('/').next().expect("number").to_string();
    seed(&url, &env("TL_FORGE_MINA"), &format!("/repos/you/shop/pulls/{n}/reviews"), json!({"event": "COMMENT", "body": "", "comments": [{"path": "src/cart.rs", "new_position": 23, "body": "Should rounding happen per code?"}]}));
    seed(&url, &env("TL_FORGE_ANA"), &format!("/repos/you/shop/issues/{n}/comments"), json!({"body": "Looks close"}));
    let line = plain.threads(dir, &pr).expect("threads").threads.into_iter().find(|t| t.path.is_some()).expect("line thread");
    seed(&url, &env("TL_FORGE_ANA"), &format!("/repos/you/shop/issues/comments/{}/reactions", line.comments[0].id), json!({"content": "+1"}));
    plain.reply(dir, &pr, Some(&line.id), "Once at the end, like the receipt.").expect("reply");

    let s = h.status(dir, &pr).expect("status");
    assert!(s.open() && s.draft && s.settled_failures() == Some(vec!["test".to_string()]), "{s:?}");
    let t = h.threads(dir, &pr).expect("threads");
    let line = t.threads.iter().find(|t| t.path.is_some()).expect("line thread");
    assert_eq!(line.comments.len(), 2, "the reply joined mina's thread: {t:?}");
    assert!(line.comments[0].reactions.iter().any(|r| r.reaction == Reaction::ThumbsUp && r.count == 1));
    h.reply(dir, &pr, Some(&line.id), "Done").expect("reply");
    h.reply(dir, &pr, None, "Thanks").expect("comment");
    h.react(dir, &pr, &line.comments[0].id, Reaction::ThumbsUp, true).expect("react");
    h.mark_ready(dir, &pr).expect("ready");
    h.retarget(dir, &pr, "main").expect("retarget");
    h.merge(dir, &pr, MergeStyle::Squash, true).expect("auto-merge");
    h.cancel_auto_merge(dir, &pr).expect("auto-merge off");
    h.merge(dir, &pr, MergeStyle::Squash, false).expect("merge");
    let after = plain.status(dir, &pr).expect("status");
    assert!(after.merged() && !after.draft, "{after:?}");
    assert_eq!(plain.threads(dir, &pr).expect("threads").threads.iter().find(|t| t.path.is_some()).map(|t| t.comments.len()), Some(3));

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/gitea");
    let log = rec.log.lock().expect("log").clone();
    std::fs::write(dir.join("recorded.json"), serde_json::to_string_pretty(&log).expect("json") + "\n").expect("write");
    std::fs::write(dir.join("head.txt"), format!("{}\n", s.head)).expect("write");
}
