use super::fake::{FakeLinear, KEY};
use super::{operation, Fail, Linear, SLOT};
use crate::connect::tools::{MemoryVault, Vault};
use serde_json::json;
use std::sync::Arc;
use tl_core::linear::{LinearCache, LinearDraft, LinearField, LinearPatch, LinearStateKind};

fn setup() -> (Arc<FakeLinear>, Arc<MemoryVault>, Linear) {
    let fake = Arc::new(FakeLinear::acme());
    let vault = Arc::new(MemoryVault::default());
    let link = Linear::new(fake.clone(), vault.clone(), "http://linear.test/graphql");
    (fake, vault, link)
}

fn connected() -> (Arc<FakeLinear>, Linear) {
    let (fake, _, link) = setup();
    link.connect(KEY).expect("connect");
    (fake, link)
}

#[test]
fn every_operation_is_sent_with_the_fragments_it_spreads_and_no_others() {
    let issues = operation("Issues");
    assert!(issues.starts_with("query Issues(") && issues.contains("fragment IssueRow on Issue") && !issues.contains("fragment Person") && !issues.contains("query Issue("));
    let page = operation("Issue");
    assert!(page.starts_with("query Issue(") && page.contains("fragment Remark on Comment") && page.contains("fragment IssueRow on Issue"));
    assert_eq!(page.matches("fragment IssueRow").count(), 1);
    assert!(operation("CommentDelete").starts_with("mutation CommentDelete(") && !operation("CommentDelete").contains("fragment"));
    assert_eq!(operation("Nope"), "");
}

#[test]
fn a_key_is_kept_only_when_linear_takes_it() {
    let (_, vault, link) = setup();
    assert_eq!(link.workspace().expect_err("no key yet"), Fail::NotConnected);
    assert!(matches!(link.connect("lin_api_wrong"), Err(Fail::Other(_))));
    assert_eq!(vault.get(SLOT), None);
    let ws = link.connect(&format!("  {KEY}\n")).expect("connect");
    assert_eq!((ws.name.as_str(), ws.url_key.as_str(), ws.me.as_str()), ("Acme", "acme", "u1"));
    assert_eq!(vault.get(SLOT).as_deref(), Some(KEY));
    link.disconnect().expect("disconnect");
    assert!(!link.has_key());
}

#[test]
fn the_workspace_is_read_with_states_in_workflow_order() {
    let (fake, link) = connected();
    fake.with(|w| w.github = true);
    let meta = link.meta(&[]).expect("meta");
    let team = &meta.teams[0];
    assert_eq!((team.key.as_str(), team.estimates, team.active_cycle.as_deref()), ("ABC", true, Some("c1")));
    assert_eq!(team.states.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Backlog", "Todo", "In Progress", "Done"]);
    assert_eq!(team.states[2].kind, LinearStateKind::Started);
    assert_eq!(team.cycles[0].number, 7);
    assert_eq!(meta.shared.people.iter().map(|p| p.handle.as_str()).collect::<Vec<_>>(), ["ada"]);
    assert_eq!(meta.shared.projects[0].status, "started");
    assert!(meta.shared.github);
}

#[test]
fn only_what_changed_since_the_cursor_is_read_again() {
    let (fake, link) = connected();
    let ids: Vec<String> = fake.with(|w| (0..230).map(|n| w.add("t1", &format!("Issue {n}"), "s-todo")).collect());
    let mut cache = LinearCache::default();
    let first = link.changes("t1", None).expect("first read");
    assert_eq!(first.len(), 230);
    assert_eq!(fake.asked("Issues"), 3);
    assert_eq!(cache.merge("t1", first), 230);
    let cursor = cache.cursors["t1"].clone();

    let again = link.changes("t1", Some(&cursor)).expect("nothing new");
    assert_eq!(cache.merge("t1", again), 0);
    assert_eq!(cache.cursors["t1"], cursor);

    fake.with(|w| {
        w.touch(&ids[3], |i| i["title"] = "Renamed".into());
        w.touch(&ids[5], |i| i["trashed"] = true.into());
        w.add("t1", "Brand new", "s-back");
    });
    let before = fake.asked("Issues");
    let changed = link.changes("t1", Some(&cursor)).expect("changes");
    assert_eq!(fake.asked("Issues") - before, 1);
    assert_eq!(cache.merge("t1", changed), 3);
    assert_eq!(cache.issues.len(), 230);
    assert_eq!(cache.issues[&ids[3]].title, "Renamed");
    assert!(!cache.issues.contains_key(&ids[5]));
    assert!(cache.cursors["t1"] > cursor);
    let asked = fake.with(|w| w.log.last().cloned().unwrap_or_default());
    assert!(asked.contains(&format!("\"gte\":\"{cursor}\"")) && asked.contains("\"first\":25") && asked.contains("\"archived\":true"), "{asked}");
}

#[test]
fn a_read_that_fails_half_way_leaves_the_cursor_where_it_was() {
    let (fake, link) = connected();
    fake.with(|w| (0..150).for_each(|n| drop(w.add("t1", &format!("Issue {n}"), "s-todo"))));
    let mut cache = LinearCache::default();
    cache.merge("t1", link.changes("t1", None).expect("first"));
    let cursor = cache.cursors["t1"].clone();
    fake.with(|w| (0..40).for_each(|n| drop(w.add("t1", &format!("Later {n}"), "s-todo"))));
    // The first page comes, the second is refused: nothing is merged, so nothing is skipped next time.
    let asked_before = fake.asked("Issues");
    fake.with(|w| w.limit_after = Some(1));
    assert_eq!(link.changes("t1", Some(&cursor)).expect_err("refused"), Fail::RateLimited(Some(30)));
    assert_eq!(fake.asked("Issues") - asked_before, 2);
    assert_eq!(cache.cursors["t1"], cursor);
    assert_eq!(cache.merge("t1", link.changes("t1", Some(&cursor)).expect("retry")), 40);
}

#[test]
fn writes_go_straight_to_linear_and_come_back_as_linear_has_them() {
    let (fake, link) = connected();
    let id = fake.with(|w| w.add("t1", "Bulk export of orders", "s-todo"));
    let patch = LinearPatch { state: Some("s-prog".into()), priority: Some(2), assignee: Some("u1".into()), labels: Some(vec!["l-bug".into()]), ..Default::default() };
    let (issue, _) = link.update(&id, &patch).expect("update");
    assert_eq!((issue.state.as_str(), issue.priority, issue.assignee.as_deref(), issue.labels.len()), ("s-prog", 2, Some("u1"), 1));
    let (issue, _) = link.update(&id, &LinearPatch { clear: Some(vec![LinearField::Assignee]), description: Some("## Why\n\nBecause.".into()), ..Default::default() }).expect("clear");
    assert_eq!(issue.assignee, None);
    assert_eq!(link.issue(&id).expect("page").description, "## Why\n\nBecause.");

    let (made, _) = link.create(&LinearDraft { team: "t1".into(), title: "Retry failed exports".into(), template: None, fields: LinearPatch { state: Some("s-todo".into()), ..Default::default() } }).expect("create");
    assert_eq!((made.key.as_str(), made.state.as_str(), made.team.as_str()), ("ABC-2", "s-todo", "t1"));

    let first = link.comment(&id, "Looks good", None).expect("comment");
    let reply = link.comment(&id, "Thanks", Some(&first.id)).expect("reply");
    assert_eq!(reply.parent.as_deref(), Some(first.id.as_str()));
    assert!(link.edit_comment(&first.id, "Looks great").expect("edit").edited_ms.is_some());
    let page = link.issue("ABC-1").expect("by key");
    assert_eq!(page.comments.iter().map(|c| c.body.as_str()).collect::<Vec<_>>(), ["Looks great", "Thanks"]);
    link.delete_comment(&reply.id).expect("delete");
    assert_eq!(link.issue(&id).expect("page").comments.len(), 1);
    assert!(matches!(link.issue("ABC-999"), Err(Fail::Other(_))));
}

#[test]
fn a_refused_key_and_a_limit_are_told_apart() {
    let (fake, link) = connected();
    fake.with(|w| w.limit_next = 1);
    let limited = link.teams().expect_err("limited");
    assert_eq!(limited, Fail::RateLimited(Some(30)));
    assert_eq!(limited.problem().retry_after, Some(30));
    assert!(link.teams().is_ok());
    fake.with(|w| w.revoked = true);
    assert_eq!(link.teams().expect_err("revoked"), Fail::Revoked);
}

#[test]
fn only_issue_templates_are_offered() {
    let (_, link) = connected();
    let list = link.templates().expect("templates");
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].name.as_str(), list[0].title.as_str(), list[0].priority, list[0].labels.as_slice()), ("Bug report", "Bug: ", Some(2), &["l-bug".to_string()][..]));
    assert_eq!(json!(list[0].team), json!("t1"));
}
