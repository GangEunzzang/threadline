use super::auth::{site_of, Confluence};
use super::fake::{doc, para, FakeConfluence, BASE, EMAIL, SITE, TOKEN};
use super::sync::sync;
use super::{adf, cql_for, Fail, Shelf};
use crate::connect::tools::Vault;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tl_core::confluence::{adf_path, ConfluenceKind, ConfluencePlace, ConfluenceProblem, ConfluenceState};
use tl_core::notion::NotionLink;
use tl_core::ports::PortResult;

#[derive(Default)]
struct MemVault(Mutex<HashMap<String, String>>);

impl Vault for MemVault {
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().expect("vault").get(name).cloned()
    }
    fn set(&self, name: &str, value: Option<&str>) -> PortResult<()> {
        let mut all = self.0.lock().expect("vault");
        match value {
            Some(v) => all.insert(name.to_string(), v.to_string()),
            None => all.remove(name),
        };
        Ok(())
    }
}

#[derive(Default)]
struct MemShelf(Mutex<HashMap<String, String>>);

impl Shelf for MemShelf {
    fn read(&self, path: &str) -> Option<String> {
        self.0.lock().expect("shelf").get(path).cloned()
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.lock().expect("shelf").insert(path.to_string(), text.to_string());
        Ok(())
    }
    fn remove(&self, path: &str) {
        self.0.lock().expect("shelf").remove(path);
    }
}

fn connected() -> (Arc<FakeConfluence>, Confluence) {
    let fake = Arc::new(FakeConfluence::default());
    let link = Confluence::new(fake.clone(), Arc::new(MemVault::default()), Some(BASE.to_string()), 0);
    (fake, link)
}

#[test]
fn reads_a_site_out_of_what_was_typed() {
    assert_eq!(site_of("acme").as_deref(), Some("https://acme.atlassian.net"));
    assert_eq!(site_of(" https://Acme.atlassian.net/wiki/spaces/ENG/overview ").as_deref(), Some(SITE));
    assert_eq!(site_of("not a site"), None);
    assert!(cql_for("order flow").contains("title ~ \"order flow\""));
    assert_eq!(cql_for("space = ENG"), "space = ENG");
}

#[test]
fn connects_with_a_token_and_says_why_when_it_is_wrong() {
    let (fake, link) = connected();
    fake.0.lock().expect("world").add_space("ENG", "Engineering");
    let wrong = link.connect_token("acme", EMAIL, "nope").expect_err("fails");
    assert!(wrong.contains("didn't accept"), "{wrong}");
    assert_eq!(link.connection().state, NotionLink::Off);
    let c = link.connect_token("acme.atlassian.net", EMAIL, TOKEN).expect("works");
    assert_eq!((c.state, c.site.as_deref(), c.user.as_deref(), c.spaces), (NotionLink::Connected, Some(SITE), Some("Dana Kim"), 1));
    fake.0.lock().expect("world").revoked = true;
    assert_eq!(link.with(|c| c.me()).expect_err("fails"), Fail::Unauthorized);
    assert_eq!(link.connection().state, NotionLink::Revoked);
    assert!(link.disconnect().expect("works").site.is_none());
}

#[test]
fn reads_a_space_in_as_docs_and_only_rereads_pages_whose_version_moved() {
    let (fake, link) = connected();
    let (space, home, child) = {
        let mut w = fake.0.lock().expect("world");
        let space = w.add_space("ENG", "Engineering");
        let home = w.add_page(&space, None, "Engineering home", doc(json!([para("Welcome.")])));
        let child = w.add_page(&space, Some(&home), "Order flow", doc(json!([para("Orders are paid, then shipped.")])));
        w.pages.get_mut(&child).expect("works")["labels"] = json!(["runbook"]);
        w.page_size = 1;
        (space, home, child)
    };
    link.connect_token("acme", EMAIL, TOKEN).expect("works");
    let shelf = MemShelf::default();
    let mut state = ConfluenceState { sources: vec![ConfluencePlace { id: space, kind: ConfluenceKind::Space, title: "Engineering".into(), url: String::new() }], ..ConfluenceState::default() };
    let first = link.with(|c| sync(c, &mut state, &shelf, "abc", 1)).expect("works");
    assert_eq!((first.added, first.read), (2, 2));
    let d = state.docs[&child].clone();
    assert_eq!((d.title.as_str(), d.parent.as_deref(), d.version, d.editor.as_str(), d.space.as_str()), ("Order flow", Some(home.as_str()), 1, "Dana Kim", "Engineering"));
    assert_eq!(d.labels, vec!["runbook"]);
    assert!(d.url.starts_with("https://acme.atlassian.net/wiki/spaces/ENG/pages/"));
    assert_eq!(shelf.read(&d.path).expect("works"), "# Order flow\n\nOrders are paid, then shipped.\n");
    assert!(shelf.read(&adf_path(&d.path)).expect("works").contains("\"paragraph\""));

    let again = link.with(|c| sync(c, &mut state, &shelf, "abc", 2)).expect("works");
    assert_eq!((again.read, again.updated), (0, 0));

    fake.0.lock().expect("world").edit(&child, doc(json!([para("Orders are paid, packed, then shipped.")])));
    let third = link.with(|c| sync(c, &mut state, &shelf, "abc", 3)).expect("works");
    assert_eq!((third.read, third.updated), (1, 1));
    assert_eq!((state.docs[&child].version, state.docs[&child].editor.as_str()), (2, "Lee Park"));
    assert!(shelf.read(&d.path).expect("works").contains("packed"));

    fake.0.lock().expect("world").pages.remove(&child);
    let fourth = link.with(|c| sync(c, &mut state, &shelf, "abc", 4)).expect("works");
    assert_eq!(fourth.removed, 1);
    assert!(shelf.read(&d.path).is_none() && !state.docs.contains_key(&child));
}

#[test]
fn reads_one_page_with_the_pages_below_it_and_waits_out_a_short_limit() {
    let (fake, link) = connected();
    let (root, leaf) = {
        let mut w = fake.0.lock().expect("world");
        let space = w.add_space("OPS", "Operations");
        w.add_page(&space, None, "Elsewhere", doc(json!([])));
        let root = w.add_page(&space, None, "Runbooks", doc(json!([para("Start here.")])));
        let mid = w.add_page(&space, Some(&root), "Deploys", doc(json!([])));
        let leaf = w.add_page(&space, Some(&mid), "Rollback", doc(json!([para("Roll back with one command.")])));
        (root, leaf)
    };
    link.connect_token("acme", EMAIL, TOKEN).expect("works");
    let shelf = MemShelf::default();
    let mut state = ConfluenceState { sources: vec![ConfluencePlace { id: root.clone(), kind: ConfluenceKind::Page, title: "Runbooks".into(), url: String::new() }], ..ConfluenceState::default() };
    {
        let mut w = fake.0.lock().expect("world");
        w.limit_next = 2;
        w.retry_after = 1;
    }
    let report = link.with(|c| sync(c, &mut state, &shelf, "", 1)).expect("works");
    assert_eq!(report.added, 3);
    assert_eq!(state.docs[&leaf].space, "Operations");
    assert!(!state.docs.values().any(|d| d.title == "Elsewhere"));

    {
        let mut w = fake.0.lock().expect("world");
        w.limit_next = 1;
        w.retry_after = 90;
    }
    let slow = link.with(|c| sync(c, &mut state, &shelf, "", 2)).expect_err("fails");
    assert_eq!(slow, Fail::RateLimited(90));
    assert_eq!(slow.issue(None).kind, ConfluenceProblem::RateLimited);

    state.sources[0].id = "404404".into();
    link.with(|c| sync(c, &mut state, &shelf, "", 3)).expect("works");
    assert_eq!(state.issue.as_ref().map(|i| i.kind), Some(ConfluenceProblem::NotFound));
}

#[test]
fn writes_a_page_document_as_markdown() {
    let page = doc(json!([
        { "type": "heading", "attrs": { "level": 2 }, "content": [{ "type": "text", "text": "Rollout" }] },
        { "type": "paragraph", "content": [
            { "type": "text", "text": "Ask " }, { "type": "mention", "attrs": { "id": "acc-lee", "text": "@Lee Park" } },
            { "type": "text", "text": " by " }, { "type": "date", "attrs": { "timestamp": "1767225600000" } }, { "type": "text", "text": " " },
            { "type": "status", "attrs": { "text": "In progress", "color": "blue" } }, { "type": "text", "text": " see " },
            { "type": "text", "text": "the plan", "marks": [{ "type": "link", "attrs": { "href": "https://example.com/plan" } }, { "type": "strong" }] },
        ] },
        { "type": "panel", "attrs": { "panelType": "warning" }, "content": [para("Freeze starts Friday.")] },
        { "type": "expand", "attrs": { "title": "Details" }, "content": [para("Hidden until opened.")] },
        { "type": "taskList", "attrs": { "localId": "t" }, "content": [
            { "type": "taskItem", "attrs": { "localId": "1", "state": "DONE" }, "content": [{ "type": "text", "text": "Write the plan" }] },
            { "type": "taskItem", "attrs": { "localId": "2", "state": "TODO" }, "content": [{ "type": "text", "text": "Ship it" }] },
        ] },
        { "type": "bulletList", "content": [{ "type": "listItem", "content": [para("One"), { "type": "orderedList", "content": [{ "type": "listItem", "content": [para("Inner")] }] }] }] },
        { "type": "table", "content": [
            { "type": "tableRow", "content": [{ "type": "tableHeader", "attrs": { "colspan": 2 }, "content": [para("Owner")] }, { "type": "tableHeader", "content": [para("State")] }] },
            { "type": "tableRow", "content": [{ "type": "tableCell", "content": [para("Dana")] }, { "type": "tableCell", "content": [para("a|b")] }, { "type": "tableCell", "content": [para("Done")] }] },
        ] },
        { "type": "codeBlock", "attrs": { "language": "bash" }, "content": [{ "type": "text", "text": "make deploy" }] },
        { "type": "extension", "attrs": { "extensionType": "com.atlassian.confluence.macro.core", "extensionKey": "toc" } },
        { "type": "extension", "attrs": { "extensionType": "com.atlassian.confluence.macro.core", "extensionKey": "roadmap" } },
        { "type": "layoutSection", "content": [{ "type": "layoutColumn", "attrs": { "width": 50 }, "content": [para("Left")] }, { "type": "layoutColumn", "attrs": { "width": 50 }, "content": [para("Right")] }] },
    ]));
    let md = adf::page_markdown("Release plan", &page);
    let expected = "# Release plan\n\n## Rollout\n\nAsk @Lee Park by 2026-01-01 [IN PROGRESS] see [**the plan**](https://example.com/plan)\n\n> **Warning**\n>\n> Freeze starts Friday.\n\n**Details**\n\nHidden until opened.\n\n- [x] Write the plan\n- [ ] Ship it\n\n- One\n  1. Inner\n\n| Owner |  | State |\n| --- | --- | --- |\n| Dana | a\\|b | Done |\n\n```bash\nmake deploy\n```\n\n[Confluence macro: roadmap]\n\nLeft\n\nRight\n";
    assert_eq!(md, expected);
    assert_eq!(adf::day(0), "1970-01-01");
    assert_eq!(adf::day(1_709_164_800_000), "2024-02-29");
}

#[test]
fn a_save_on_a_stale_version_is_turned_down_and_a_page_can_be_made() {
    let (fake, link) = connected();
    let (space, page) = {
        let mut w = fake.0.lock().expect("world");
        let space = w.add_space("ENG", "Engineering");
        let page = w.add_page(&space, None, "Order flow", doc(json!([para("Paid, then shipped.")])));
        (space, page)
    };
    link.connect_token("acme", EMAIL, TOKEN).expect("works");
    let mine = doc(json!([para("Paid, packed, then shipped.")]));
    fake.0.lock().expect("world").edit(&page, doc(json!([para("Paid, then delivered.")])));
    let stale = link.with(|c| c.update_page(&page, "Order flow", &mine, 2, "")).expect_err("fails");
    assert!(matches!(stale, Fail::Conflict(_)), "{stale:?}");
    assert_eq!(stale.issue(None).kind, ConfluenceProblem::Conflict);
    assert!(adf::to_markdown(&adf::of_page(&link.with(|c| c.page(&page)).expect("works"))).contains("delivered"));
    let saved = link.with(|c| c.update_page(&page, "Order flow", &mine, 3, "")).expect("works");
    assert_eq!(saved["version"]["number"], 3);
    assert!(adf::to_markdown(&adf::of_page(&link.with(|c| c.page(&page)).expect("works"))).contains("packed"));
    let made = link.with(|c| c.create_page(&space, Some(&page), "Refunds", &doc(json!([para("Within 14 days.")])))).expect("works");
    assert_eq!((made["parentId"].as_str(), made["title"].as_str(), made["version"]["number"].as_u64()), (Some(page.as_str()), Some("Refunds"), Some(1)));
}

#[test]
fn turns_markdown_into_a_page_document_and_back() {
    let md = "---\ntitle: x\n---\n# Order flow\n\nPaid, then **shipped** with `total.ts`, see [the plan](https://example.com/p) and ~~cash~~ *soon*.\n\n## Steps\n\n- [x] Take payment\n- [ ] Pack\n\n- One\n  1. Inner\n- Two\n\n1. First\n2. Second\n\n> [!WARNING]\n> Freeze on Friday.\n\n> Ship small.\n\n| Step | Owner |\n| --- | --- |\n| Pay | Dana |\n\n```bash\nmake deploy\n```\n\n---\n";
    let (title, page) = adf::from_markdown(md);
    assert_eq!(title.as_deref(), Some("Order flow"));
    let kinds: Vec<&str> = page["content"].as_array().expect("blocks").iter().map(|n| n["type"].as_str().unwrap_or_default()).collect();
    assert_eq!(kinds, ["paragraph", "heading", "taskList", "bulletList", "orderedList", "panel", "blockquote", "table", "codeBlock", "rule"]);
    assert_eq!(page["content"][0]["content"][1], json!({ "type": "text", "text": "shipped", "marks": [{ "type": "strong" }] }));
    assert_eq!(page["content"][0]["content"][5]["marks"][0]["attrs"]["href"], "https://example.com/p");
    assert_eq!(page["content"][2]["content"][0]["attrs"]["state"], "DONE");
    assert_eq!(page["content"][3]["content"][0]["content"][1]["type"], "orderedList");
    assert_eq!(page["content"][5]["attrs"]["panelType"], "warning");
    assert_eq!(page["content"][7]["content"][0]["content"][0]["type"], "tableHeader");
    let back = adf::page_markdown("Order flow", &page);
    let expected = "# Order flow\n\nPaid, then **shipped** with `total.ts`, see [the plan](https://example.com/p) and ~~cash~~ *soon*.\n\n## Steps\n\n- [x] Take payment\n- [ ] Pack\n\n- One\n  1. Inner\n- Two\n\n1. First\n2. Second\n\n> **Warning**\n>\n> Freeze on Friday.\n\n> Ship small.\n\n| Step | Owner |\n| --- | --- |\n| Pay | Dana |\n\n```bash\nmake deploy\n```\n\n---\n";
    assert_eq!(back, expected);
}

#[test]
fn list_lines_indented_with_wide_spaces_are_cut_between_characters() {
    for text in ["- 첫 항목\n \u{3000}이어지는 줄 😀\n", "1. 하나\n  \u{3000}e\u{301} 둘\n", "- [ ] 할 일\n\u{3000}\u{3000}메모\n", "- a\n \u{a0}\u{a0}b\n", "  \u{3000}- 들여쓴 항목\n"] {
        let (_, doc) = adf::from_markdown(text);
        assert!(!adf::to_markdown(&doc).is_empty(), "{text:?}");
    }
}
