use super::*;
use crate::contract::{suite, Expect, Replay};

const PR: &str = include_str!("../../fixtures/azure/pullrequest.json");
const ME: &str = r#"{"authenticatedUser": {"id": "d6245f20-2af8-44f4-9451-8107cb2767db", "providerDisplayName": "you"}}"#;

fn replay() -> Arc<Replay> {
    Arc::new(Replay::new(vec![
        ("GET", "/_apis/connectionData", 200, ME),
        ("GET", "/pullrequests/7/statuses", 200, include_str!("../../fixtures/azure/statuses.json")),
        ("GET", "/pullrequests/7/threads", 200, include_str!("../../fixtures/azure/threads.json")),
        ("POST", "/threads/12/comments/1/likes", 204, ""),
        ("POST", "/threads/12/comments", 200, r#"{"id": 3}"#),
        ("PATCH", "/threads/12", 200, r#"{"id": 12, "status": "fixed"}"#),
        ("POST", "/pullrequests/7/threads", 200, r#"{"id": 13}"#),
        ("PATCH", "/pullrequests/7", 200, PR),
        ("GET", "/pullrequests/7", 200, PR),
        ("POST", "/repositories/shop/pullrequests", 201, PR),
    ]))
}

fn host(http: Arc<Replay>) -> Azure {
    let fields: Fields = [("organization".to_string(), "https://dev.azure.com/acme".to_string()), ("token".into(), "pat".into())].into();
    Azure::from_fields(http, &fields, Some(&Remote { host: "dev.azure.com".into(), path: "acme/web/_git/shop".into() })).expect("host")
}

#[test]
fn passes_the_contract() {
    let http = replay();
    suite(&host(http.clone()), &Expect { host: GitHost::Azure, url: "https://dev.azure.com/acme/web/_git/shop/pullrequest/7", head: "abc123", auto_merge: true, reactions: true, resolves: true });
    let bodies = http.bodies.lock().expect("bodies").clone();
    assert_eq!(bodies[0]["sourceRefName"], "refs/heads/feat/coupons");
    assert_eq!(bodies[0]["isDraft"], true);
    assert!(bodies.iter().any(|b| b["status"] == "completed" && b["lastMergeSourceCommit"]["commitId"] == "abc123" && b["completionOptions"]["mergeStrategy"] == "squash"));
    assert!(bodies.iter().any(|b| b["autoCompleteSetBy"]["id"] == "d6245f20-2af8-44f4-9451-8107cb2767db"), "auto-complete is set by you");
    assert!(bodies.iter().any(|b| b["autoCompleteSetBy"]["id"] == NOBODY));
    assert!(bodies.iter().any(|b| b["targetRefName"] == "refs/heads/main"));
}

#[test]
fn reads_every_remote_form() {
    let r = |host: &str, path: &str| repo_of(&Remote { host: host.into(), path: path.into() }).map(|r| (r.org, r.project, r.repo));
    let want = Some(("acme".to_string(), "web".to_string(), "shop".to_string()));
    assert_eq!(r("dev.azure.com", "acme/web/_git/shop"), want);
    assert_eq!(r("ssh.dev.azure.com", "v3/acme/web/shop"), want);
    assert_eq!(r("acme.visualstudio.com", "web/_git/shop"), want);
    assert_eq!(r("acme.visualstudio.com", "DefaultCollection/web/_git/shop"), want);
}

#[test]
fn keeps_the_latest_status_per_check_and_skips_system_threads() {
    let h = host(replay());
    let url = "https://dev.azure.com/acme/web/_git/shop/pullrequest/7";
    let s = h.status(Path::new("."), url).expect("status");
    assert_eq!(s.checks.len(), 2);
    let t = h.threads(Path::new("."), url).expect("threads");
    assert_eq!(t.threads.len(), 2);
    assert_eq!(t.threads[1].comments[0].id, "12:1");
    assert!(!t.threads[1].comments[0].reactions[0].mine);
    assert!(h.react(Path::new("."), url, "12:1", Reaction::Heart, true).is_err(), "only likes");
}
