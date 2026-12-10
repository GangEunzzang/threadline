use super::*;
use crate::contract::{suite, Expect, Replay};

const PR: &str = include_str!("../../fixtures/bitbucket/pullrequest.json");

fn replay() -> Arc<Replay> {
    Arc::new(Replay::new(vec![
        ("GET", "/pullrequests/7/statuses", 200, include_str!("../../fixtures/bitbucket/statuses.json")),
        ("GET", "/pullrequests/7/comments", 200, include_str!("../../fixtures/bitbucket/comments.json")),
        ("POST", "/pullrequests/7/comments/502/resolve", 200, r#"{"type": "comment_resolution"}"#),
        ("POST", "/pullrequests/7/comments", 201, r#"{"id": 505}"#),
        ("POST", "/pullrequests/7/merge", 200, PR),
        ("PUT", "/repositories/team/shop/pullrequests/7", 200, PR),
        ("GET", "/repositories/team/shop/pullrequests/7", 200, PR),
        ("POST", "/repositories/team/shop/pullrequests", 201, PR),
    ]))
}

fn host(http: Arc<Replay>) -> Bitbucket {
    let fields: Fields = [("email".to_string(), "you@example.com".to_string()), ("token".into(), "ATATT-x".into())].into();
    Bitbucket::from_fields(http, &fields, Some(&Remote { host: "bitbucket.org".into(), path: "team/shop".into() })).expect("host")
}

#[test]
fn passes_the_contract() {
    let http = replay();
    let h = host(http.clone());
    suite(&h, &Expect { host: GitHost::Bitbucket, url: "https://bitbucket.org/team/shop/pull-requests/7", head: "abc123", auto_merge: false, reactions: false, resolves: true });
    let bodies = http.bodies.lock().expect("bodies").clone();
    assert_eq!(bodies[0]["draft"], true);
    assert!(bodies.iter().any(|b| b["merge_strategy"] == "squash"));
    assert!(bodies.iter().any(|b| b["parent"]["id"] == 502), "a reply goes under the comment that started the thread");
    assert!(h.merge(Path::new("."), "https://bitbucket.org/team/shop/pull-requests/7", MergeStyle::Squash, true).is_err(), "no auto-merge on Bitbucket");
}

#[test]
fn groups_replies_and_drops_deleted_comments() {
    let t = host(replay()).threads(Path::new("."), "https://bitbucket.org/team/shop/pull-requests/7").expect("threads");
    assert_eq!(t.threads.len(), 2);
    assert_eq!(t.threads[0].comments.len(), 1, "only ana's comment; bo's was deleted");
    assert_eq!(t.threads[1].id, "502");
}
