use super::*;
use crate::contract::{suite, Expect, Replay};

const MR: &str = include_str!("../../fixtures/gitlab/merge_request.json");

fn replay() -> Arc<Replay> {
    Arc::new(Replay::new(vec![
        ("POST", "/projects/group%2Fshop/merge_requests/7/notes/302/award_emoji", 201, r#"{"id": 4003, "name": "thumbsup"}"#),
        ("GET", "/award_emoji", 200, include_str!("../../fixtures/gitlab/award_emoji.json")),
        ("GET", "/discussions", 200, include_str!("../../fixtures/gitlab/discussions.json")),
        ("POST", "/discussions/3107030ebe9a9d4e16ea1b0d9c9e95d1b8f53ef4/notes", 201, r#"{"id": 304}"#),
        ("PUT", "/discussions/3107030ebe9a9d4e16ea1b0d9c9e95d1b8f53ef4?resolved=true", 200, "{}"),
        ("POST", "/merge_requests/7/notes", 201, r#"{"id": 305}"#),
        ("GET", "/pipelines/55/jobs", 200, include_str!("../../fixtures/gitlab/jobs.json")),
        ("PUT", "/merge_requests/7/merge", 200, MR),
        ("POST", "/cancel_merge_when_pipeline_succeeds", 201, MR),
        ("PUT", "/projects/group%2Fshop/merge_requests/7", 200, MR),
        ("GET", "/projects/group%2Fshop/merge_requests/7", 200, MR),
        ("POST", "/projects/group%2Fshop/merge_requests", 201, MR),
        ("GET", "/projects/group%2Fshop", 200, include_str!("../../fixtures/gitlab/project.json")),
        ("GET", "/user", 200, r#"{"id": 3, "username": "you"}"#),
    ]))
}

fn host(http: Arc<Replay>) -> Gitlab {
    let fields: Fields = [("token".to_string(), "glpat-x".to_string())].into();
    Gitlab::from_fields(http, &fields, Some(&Remote { host: "gitlab.com".into(), path: "group/shop".into() })).expect("host")
}

#[test]
fn passes_the_contract() {
    let http = replay();
    suite(&host(http.clone()), &Expect { host: GitHost::Gitlab, url: "https://gitlab.com/group/shop/-/merge_requests/7", head: "abc123", auto_merge: true, reactions: true, resolves: true });
    let calls = http.calls();
    assert!(calls.contains(&"POST /api/v4/projects/group%2Fshop/merge_requests".to_string()), "{calls:?}");
    assert!(calls.contains(&"PUT /api/v4/projects/group%2Fshop/merge_requests/7/merge".to_string()));
    let bodies = http.bodies.lock().expect("bodies").clone();
    assert_eq!(bodies[0]["title"], "Draft: Coupons", "a draft is opened with the Draft: prefix");
    assert!(bodies.iter().any(|b| b["auto_merge"] == true && b["squash"] == true));
    assert!(bodies.iter().any(|b| b["title"] == "Coupons"), "ready drops the prefix");
    assert!(bodies.iter().any(|b| b["target_branch"] == "main"));
}

#[test]
fn reads_the_threads_and_who_reacted() {
    let t = host(replay()).threads(Path::new("."), "https://gitlab.com/group/shop/-/merge_requests/7").expect("threads");
    assert_eq!(t.threads.len(), 2, "the system note is left out");
    assert_eq!(t.threads[0].id, CONVERSATION);
    let first = &t.threads[1].comments[0];
    assert!(first.reactions.iter().any(|r| r.reaction == Reaction::Heart && r.mine));
    assert!(first.reactions.iter().any(|r| r.reaction == Reaction::ThumbsUp && !r.mine));
}

#[test]
fn checks_the_token_before_saving_it() {
    let http = Replay::new(vec![("GET", "/api/v4/user", 401, r#"{"message": "401 Unauthorized"}"#)]);
    let fields: Fields = [("url".to_string(), "https://gitlab.example.com".to_string()), ("token".into(), "bad".into())].into();
    let err = check(&http, &fields).expect_err("refused");
    assert!(err.to_string().contains("401"), "{err}");
}
