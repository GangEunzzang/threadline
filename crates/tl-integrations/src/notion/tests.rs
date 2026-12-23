use super::auth::Notion;
use super::fake::{FakeNotion, TOKEN};
use super::publish::{self, LocalDoc};
use super::sync::{self, Shelf};
use super::{md, view, write, Client, Fail};
use crate::connect::tools::{MemoryVault, Vault};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tl_core::notion::{blocks_path, database_path, text_hash, KindSetting, NotionKind, NotionLink, NotionPlace, NotionProblem, NotionResolve, NotionState, NotionSync, PlanAction, PublishKind};

#[derive(Default)]
struct MemShelf(Mutex<BTreeMap<String, String>>);

impl Shelf for MemShelf {
    fn read(&self, path: &str) -> Option<String> {
        self.0.lock().expect("shelf").get(path).cloned()
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.lock().expect("shelf").insert(path.into(), text.into());
        Ok(())
    }
    fn remove(&self, path: &str) {
        self.0.lock().expect("shelf").remove(path);
    }
}

/// The fake's clock starts here; ten minutes later every page it made has settled.
const T0: i64 = 1_767_225_600_000;
const LATER: i64 = T0 + 30 * 60_000;

fn setup() -> (Arc<FakeNotion>, Client) {
    let fake = Arc::new(FakeNotion::default());
    let client = Client::new(fake.clone(), "http://notion.test", TOKEN);
    (fake, client)
}

const RICH: &str = "Intro with **bold**, *italic*, ~~gone~~, `code` and a [link](https://example.com/a).

## Steps

1. First
2. Second
   - nested bullet
     - deeper
   - [x] done
   - [ ] open
3. Third

- alpha
- beta

```rust
fn main() {
    println!(\"hi\");
}
```

```mermaid
graph TD; A-->B;
```

| Name | Price |
| --- | --- |
| Pen | 2 |
| A \\| B | **3** |

> A quote
> on two lines

> ⚠️ Careful here
>
> - with a list

<details>
<summary>More</summary>

Hidden text

- and a list

</details>

---

![Diagram](https://example.com/d.png)
";

#[test]
fn markdown_survives_the_trip_to_blocks_and_back() {
    let blocks = md::to_blocks(RICH);
    let kinds: Vec<&str> = blocks.iter().map(|b| b["type"].as_str().unwrap_or_default()).collect();
    assert_eq!(kinds, vec!["paragraph", "heading_2", "numbered_list_item", "numbered_list_item", "numbered_list_item", "bulleted_list_item", "bulleted_list_item", "code", "code", "table", "quote", "callout", "toggle", "divider", "image"]);
    assert_eq!(md::to_markdown(&blocks), RICH);
    let again = md::to_blocks(&md::to_markdown(&blocks));
    assert_eq!(again, blocks, "blocks → Markdown → blocks is the same tree");

    let second = &blocks[3]["numbered_list_item"]["children"];
    assert_eq!(second[0]["bulleted_list_item"]["children"][0]["bulleted_list_item"]["rich_text"][0]["text"]["content"], "deeper");
    assert_eq!(second[1]["to_do"]["checked"], true);
    assert_eq!(second[2]["to_do"]["checked"], false);
    assert_eq!(blocks[7]["code"]["language"], "rust");
    assert_eq!(blocks[8]["code"]["language"], "mermaid", "Mermaid stays a code block Notion draws");
    assert_eq!(blocks[9]["table"]["table_width"], 2);
    assert_eq!(blocks[9]["table"]["children"][2]["table_row"]["cells"][0][0]["text"]["content"], "A | B");
    assert_eq!(blocks[9]["table"]["children"][2]["table_row"]["cells"][1][0]["annotations"]["bold"], true);
    assert_eq!(blocks[11]["callout"]["icon"]["emoji"], "⚠️");
    assert_eq!(blocks[11]["callout"]["children"][0]["type"], "bulleted_list_item");
    assert_eq!(blocks[12]["toggle"]["children"].as_array().map(Vec::len), Some(2));
    assert_eq!(blocks[14]["image"]["external"]["url"], "https://example.com/d.png");
    let intro = blocks[0]["paragraph"]["rich_text"].as_array().expect("rich");
    assert!(intro.iter().any(|r| r["annotations"]["italic"] == true && r["text"]["content"] == "italic"));
    assert!(intro.iter().any(|r| r["text"]["link"]["url"] == "https://example.com/a"));
}

#[test]
fn odd_markdown_still_becomes_blocks() {
    let blocks = md::to_blocks("---\ntitle: T\n---\n# T\n\n<!-- threadline:generated:start -->\n```ts\nlet a = 1\n```\n![local](./a.png)\nSee [the guide](../guide.md) and ***both***.\n#### Deep heading\n```unknownlang\nx\n```\n");
    assert_eq!(blocks.iter().map(|b| b["type"].as_str().unwrap_or_default()).collect::<Vec<_>>(), vec!["heading_1", "code", "paragraph", "paragraph", "heading_3", "code"]);
    assert_eq!(blocks[1]["code"]["language"], "typescript");
    assert_eq!(blocks[2]["paragraph"]["rich_text"][0]["text"]["content"], "local", "an image that isn't on the web stays text");
    let para = blocks[3]["paragraph"]["rich_text"].as_array().expect("rich");
    assert!(para.iter().all(|r| r["text"]["link"].is_null()), "a link to a file here is not a link in Notion");
    assert!(para.iter().any(|r| r["annotations"]["bold"] == true && r["annotations"]["italic"] == true));
    assert_eq!(blocks[5]["code"]["language"], "plain text");
    let alert = md::to_blocks("> [!NOTE]\n> As GitHub writes it\n\n> 🚀 As Notion shows it\n\n> Plain → quote\n");
    assert_eq!(alert.iter().map(|b| b["type"].as_str().unwrap_or_default()).collect::<Vec<_>>(), vec!["callout", "callout", "quote"]);
    assert_eq!((alert[0]["callout"]["icon"]["emoji"].as_str(), alert[1]["callout"]["icon"]["emoji"].as_str()), (Some("ℹ️"), Some("🚀")));
    assert_eq!(md::to_markdown(&alert), "> ℹ️ As GitHub writes it\n\n> 🚀 As Notion shows it\n\n> Plain → quote\n");
    let (title, body) = md::titled("docs/t.md", "---\ntitle: T\n---\n# T\n\nText\n");
    assert_eq!((title.as_str(), body.len()), ("T", 1), "the title heading becomes the page title");
}

#[test]
fn long_docs_are_cut_to_notions_limits() {
    let long = "x".repeat(4500);
    let rich = md::rich(&long);
    assert_eq!(rich.as_array().map(|a| a.iter().map(|r| r["text"]["content"].as_str().unwrap_or_default().len()).collect::<Vec<_>>()), Some(vec![2000, 2000, 500]));
    let many: String = (0..250).map(|i| format!("Paragraph {i}\n\n")).collect();
    let blocks = md::to_blocks(&many);
    assert_eq!(md::chunks(&blocks).iter().map(Vec::len).collect::<Vec<_>>(), vec![100, 100, 50]);
    let nested: String = (0..12).map(|i| format!("- item {i}\n{}", (0..99).map(|k| format!("  - child {k}\n")).collect::<String>())).collect();
    let blocks = md::to_blocks(&nested);
    assert_eq!(md::count(&blocks), 1200);
    assert!(md::chunks(&blocks).iter().all(|c| md::count(c) <= 1000), "no request carries more than 1000 blocks");
    let big = md::to_blocks(&(0..300).map(|_| format!("{}\n\n", "y".repeat(1900))).collect::<String>());
    assert!(md::chunks(&big).iter().all(|c| serde_json::to_string(c).map(|s| s.len()).unwrap_or(0) <= 500 * 1024));
}

#[test]
fn deep_trees_are_published_level_by_level() {
    let (fake, client) = setup();
    let page = fake.0.lock().expect("w").add_page("Deep", json!({ "type": "workspace", "workspace": true }), "");
    let text = "- one\n  - two\n    - three\n      - four\n        - five\n- flat\n";
    publish::append_tree(&client, &page, &md::to_blocks(text), None).expect("append");
    assert_eq!(fake.0.lock().expect("w").markdown(&page), text, "the fake refuses more than two levels in one request");
}

fn workspace(fake: &FakeNotion) -> (String, String, String, String) {
    let mut w = fake.0.lock().expect("w");
    let root = w.add_page("Team handbook", json!({ "type": "workspace", "workspace": true }), "Welcome to the team.\n\n- Read `src/orders/export.ts` first\n");
    let child = w.add_page("Release checklist", json!({ "type": "page_id", "page_id": root }), "1. Tag\n2. Ship\n");
    let ds = w.add_source("Runbooks");
    let row = w.add_row(&ds, "Restart the worker", json!({ "Owner": { "type": "rich_text", "rich_text": [{ "plain_text": "Ada" }] }, "Status": { "type": "status", "status": { "name": "Live" } }, "Tags": { "type": "multi_select", "multi_select": [{ "name": "ops" }, { "name": "db" }] }, "Runs": { "type": "number", "number": 3 } }), "Run `make restart`.\n");
    (root, child, ds, row)
}

fn picked(root: &str, ds: &str) -> NotionState {
    NotionState { sources: vec![NotionPlace { id: root.into(), kind: NotionKind::Page, title: "Team handbook".into(), url: String::new() }, NotionPlace { id: ds.into(), kind: NotionKind::Database, title: "Runbooks".into(), url: String::new() }], ..NotionState::default() }
}

#[test]
fn imports_pages_child_pages_and_database_rows_then_reads_only_what_changed() {
    let (fake, client) = setup();
    let (root, child, ds, row) = workspace(&fake);
    let shelf = MemShelf::default();
    let mut state = picked(&root, &ds);
    let report = sync::sync(&client, &mut state, &shelf, "abc", LATER).expect("sync");
    assert_eq!((report.added, report.read), (3, 3));
    let first = state.clone();
    let doc = |id: &str| first.docs[id].clone();
    assert_eq!(doc(&root).path, "threadline/notion/team-handbook-a0000000.md");
    let text = shelf.read(&doc(&root).path).expect("root");
    assert!(text.starts_with("---\ntitle: Team handbook\nsource: notion\nnotion_id: "), "{text}");
    assert!(text.contains("\n# Team handbook\n\nWelcome to the team.\n\n- Read `src/orders/export.ts` first\n\n[Release checklist](https://www.notion.so/"), "{text}");
    assert_eq!(doc(&root).children, vec![child.clone()]);
    assert!(shelf.read(&doc(&child).path).expect("child").ends_with("# Release checklist\n\n1. Tag\n2. Ship\n"));
    let runbook = shelf.read(&doc(&row).path).expect("row");
    assert!(runbook.contains("\nowner: Ada\nruns: 3\nstatus: Live\ntags: ops, db\n---\n\n# Restart the worker\n\nRun `make restart`.\n"), "a row's properties are front matter: {runbook}");
    assert_eq!(tl_core::docs::title_with(&doc(&row).path, &runbook, None), "Restart the worker");
    assert_eq!(doc(&row).head, "abc");

    let before = fake.0.lock().expect("w").log.len();
    let again = sync::sync(&client, &mut state, &shelf, "abc", LATER + 60_000).expect("sync");
    assert_eq!((again.added, again.updated, again.read), (0, 0, 0), "nothing changed, so no page is read again");
    assert_eq!(fake.0.lock().expect("w").log.len() - before, 4, "one request per page, one for the database's columns and one for its rows");

    fake.0.lock().expect("w").edit(&child, "1. Tag\n2. Ship\n3. Announce\n");
    let third = sync::sync(&client, &mut state, &shelf, "def", LATER + 120_000).expect("sync");
    assert_eq!((third.updated, third.read), (1, 1));
    assert!(shelf.read(&state.docs[&child].path).expect("child").ends_with("3. Announce\n"));
    assert_eq!(state.docs[&child].head, "def");

    fake.0.lock().expect("w").pages.get_mut(&row).expect("row")["in_trash"] = true.into();
    let fourth = sync::sync(&client, &mut state, &shelf, "def", LATER + 180_000).expect("sync");
    assert_eq!(fourth.removed, 1);
    assert!(shelf.read("threadline/notion/restart-the-worker-a0000003.md").is_none() && !state.docs.contains_key(&row));
}

#[test]
fn a_page_keeps_its_block_tree_and_a_database_its_columns_and_rows() {
    let (fake, client) = setup();
    let (root, child, ds, row) = workspace(&fake);
    {
        let mut w = fake.0.lock().expect("w");
        w.pages.get_mut(&root).expect("root")["icon"] = json!({ "type": "emoji", "emoji": "📘" });
        w.pages.get_mut(&root).expect("root")["cover"] = json!({ "type": "external", "external": { "url": "https://example.com/cover.png" } });
        w.edit(&root, "> 💡 Orders are exported every night.\n\n<details>\n<summary>More</summary>\n\nInside the toggle.\n\n</details>\n\n- [x] done\n");
    }
    let shelf = MemShelf::default();
    let mut state = picked(&root, &ds);
    sync::sync(&client, &mut state, &shelf, "", LATER).expect("sync");

    let kept: Value = serde_json::from_str(&shelf.read(&blocks_path(&state.docs[&root].path)).expect("blocks")).expect("json");
    let kinds: Vec<&str> = kept["blocks"].as_array().expect("blocks").iter().filter_map(|b| b["type"].as_str()).collect();
    assert_eq!(kinds, ["child_page", "callout", "toggle", "to_do"], "the types Markdown flattens are kept");
    assert_eq!(kept["blocks"][1]["callout"]["icon"]["emoji"], "💡");
    assert_eq!(kept["blocks"][2]["toggle"]["children"][0]["paragraph"]["rich_text"][0]["plain_text"], "Inside the toggle.");
    assert_eq!(kept["blocks"][3]["to_do"]["checked"], true);
    assert_eq!((view::icon_of(&kept["page"]).as_deref(), view::cover_of(&kept["page"]).as_deref()), (Some("📘"), Some("https://example.com/cover.png")));
    assert_eq!((state.docs[&root].icon.as_deref(), state.docs[&root].parent.as_deref()), (Some("📘"), None));
    assert_eq!(state.docs[&child].parent.as_deref(), Some(root.as_str()));
    assert_eq!(state.docs[&row].parent, Some(format!("db:{ds}")));

    let db = &state.databases[&ds];
    assert_eq!((db.title.as_str(), db.rows, db.parent.as_deref()), ("Runbooks", 1, None));
    let table: Value = serde_json::from_str(&shelf.read(&database_path(&ds)).expect("database")).expect("json");
    let rows = table["rows"].as_array().expect("rows");
    let columns = view::columns(&table["source"], rows);
    assert_eq!(columns.iter().map(|c| (c.name.as_str(), c.kind.as_str())).collect::<Vec<_>>(), [("Name", "title"), ("Owner", "rich_text"), ("Runs", "number"), ("Status", "status"), ("Tags", "multi_select")], "the title leads, the rest by name");
    let r = view::row(&rows[0], Some(state.docs[&row].path.clone()));
    assert_eq!((r.title.as_str(), r.path.as_deref()), ("Restart the worker", Some(state.docs[&row].path.as_str())));
    assert_eq!((r.cells["Runs"].number, r.cells["Runs"].text.as_str()), (Some(3.0), "3"));
    assert_eq!(r.cells["Tags"].tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["ops", "db"]);
    assert_eq!(r.cells["Status"].text, "Live");
    let props = view::props(&rows[0]);
    assert_eq!(props.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Owner", "Runs", "Status", "Tags"]);
    assert!(view::props(&kept["page"]).is_empty(), "a plain page has no properties to show");

    assert!(view::expired(&json!([{ "image": { "file": { "url": "u", "expiry_time": "2026-01-01T00:00:00.000Z" } } }]), LATER));
    assert!(!view::expired(&kept["blocks"], LATER));

    fake.0.lock().expect("w").hidden.push(ds.clone());
    state.sources.retain(|s| s.id != ds);
    sync::sync(&client, &mut state, &shelf, "", LATER + 60_000).expect("sync");
    assert!(state.databases.is_empty() && shelf.read(&database_path(&ds)).is_none(), "a source no longer picked takes its table along");
    assert!(shelf.read(&blocks_path("threadline/notion/restart-the-worker-a0000003.md")).is_none());
}

#[test]
fn a_page_read_right_after_an_edit_is_read_once_more() {
    let (fake, client) = setup();
    let (root, _, ds, _) = workspace(&fake);
    let shelf = MemShelf::default();
    let mut state = picked(&root, &ds);
    sync::sync(&client, &mut state, &shelf, "", T0 + 20_000).expect("sync");
    {
        let mut w = fake.0.lock().expect("w");
        let keep: Vec<String> = w.kids[&root].iter().filter(|k| k.starts_with("ref-")).cloned().collect();
        w.kids.insert(root.clone(), keep);
    }
    let again = sync::sync(&client, &mut state, &shelf, "", T0 + 30 * 60_000).expect("sync");
    assert_eq!(again.read, 3, "the edit time is cut to the minute, so the first read may have missed an edit");
    assert_eq!(again.updated, 1);
    assert_eq!(sync::sync(&client, &mut state, &shelf, "", T0 + 31 * 60_000).expect("sync").read, 0);
}

#[test]
fn a_copy_changed_here_and_in_notion_waits_for_a_choice() {
    let (fake, client) = setup();
    let (root, child, ds, _) = workspace(&fake);
    let shelf = MemShelf::default();
    let mut state = picked(&root, &ds);
    sync::sync(&client, &mut state, &shelf, "", LATER).expect("sync");
    let path = state.docs[&child].path.clone();
    let mine = shelf.read(&path).expect("child").replace("2. Ship", "2. Ship it");
    shelf.write(&path, &mine).expect("write");
    sync::sync(&client, &mut state, &shelf, "", LATER + 1).expect("sync");
    assert_eq!(state.docs[&child].state, NotionSync::ChangedHere);

    fake.0.lock().expect("w").edit(&child, "1. Tag\n2. Ship\n3. Announce\n");
    let report = sync::sync(&client, &mut state, &shelf, "", LATER + 2).expect("sync");
    assert_eq!(report.conflicts, 1);
    assert_eq!(state.docs[&child].state, NotionSync::ChangedInNotion);
    assert_eq!(shelf.read(&path).expect("mine"), mine, "the copy here is never replaced silently");
    let diff = sync::diff(&state, &shelf, &path).expect("diff");
    assert!(diff.mine.contains("Ship it") && diff.theirs.contains("3. Announce") && diff.url.starts_with("https://www.notion.so/"));
    assert_eq!(sync::sync(&client, &mut state, &shelf, "", LATER + 3).expect("sync").conflicts, 0, "the same change isn't counted twice");
    assert_eq!(state.docs[&child].state, NotionSync::ChangedInNotion);

    let mut keep = state.clone();
    sync::resolve(&mut keep, &shelf, &path, NotionResolve::Mine, "h").expect("mine");
    assert_eq!(keep.docs[&child].state, NotionSync::ChangedHere);
    assert!(shelf.read(&sync::theirs_path(&path)).is_none());

    shelf.write(&sync::theirs_path(&path), &diff.theirs).expect("write");
    sync::resolve(&mut state, &shelf, &path, NotionResolve::Theirs, "h").expect("theirs");
    assert_eq!(state.docs[&child].state, NotionSync::Current);
    assert_eq!(shelf.read(&path).expect("now"), diff.theirs);
    assert_eq!(state.docs[&child].hash, text_hash(&diff.theirs));
}

#[test]
fn problems_come_back_as_what_to_fix() {
    let (fake, client) = setup();
    let (root, _, ds, _) = workspace(&fake);
    let shelf = MemShelf::default();
    let mut state = picked(&root, &ds);
    sync::sync(&client, &mut state, &shelf, "", LATER).expect("sync");

    fake.0.lock().expect("w").hidden.push(ds.clone());
    let report = sync::sync(&client, &mut state, &shelf, "", LATER + 1).expect("the other source still syncs");
    assert_eq!(report.removed, 0, "docs of a source that can't be read are kept");
    let issue = state.issue.clone().expect("issue");
    assert_eq!((issue.kind, issue.about.as_deref()), (NotionProblem::NotShared, Some("Runbooks")));
    fake.0.lock().expect("w").hidden.clear();

    {
        let mut w = fake.0.lock().expect("w");
        w.limit_next = 2;
        w.retry_after = 1;
    }
    assert!(sync::sync(&client, &mut state, &shelf, "", LATER + 2).is_ok(), "a short wait is sat out");
    {
        let mut w = fake.0.lock().expect("w");
        w.limit_next = 1;
        w.retry_after = 90;
    }
    assert_eq!(sync::sync(&client, &mut state, &shelf, "", LATER + 3), Err(Fail::RateLimited(90)));
    assert_eq!(Fail::RateLimited(90).issue(None).retry_after, Some(90));

    fake.0.lock().expect("w").revoked = true;
    assert_eq!(sync::sync(&client, &mut state, &shelf, "", LATER + 4), Err(Fail::Unauthorized));
    assert_eq!(state.docs.len(), 3, "what was read before stays");
}

#[test]
fn search_pages_through_what_the_integration_sees() {
    let (fake, client) = setup();
    let (_, _, ds, _) = workspace(&fake);
    fake.0.lock().expect("w").page_size = 2;
    let (first, next) = client.search("", None, 2).expect("search");
    assert_eq!(first.len(), 2);
    let (rest, end) = client.search("", next.as_deref(), 2).expect("search");
    assert_eq!((rest.len(), end), (2, None));
    let (found, _) = client.search("runbook", None, 10).expect("search");
    assert_eq!(found.iter().map(|i| (i.id.as_str(), i.kind, i.title.as_str())).collect::<Vec<_>>(), vec![(ds.as_str(), NotionKind::Database, "Runbooks")]);
    assert_eq!(client.rows(&ds, 10).expect("rows").len(), 1);
    let root = fake.0.lock().expect("w").add_page("Long", json!({ "type": "workspace", "workspace": true }), "a\n\nb\n\nc\n\nd\n\ne\n");
    assert_eq!(client.children(&root).expect("children").len(), 5, "children are read page by page");
}

#[test]
fn everything_shared_is_picked_by_what_sits_on_top() {
    let (fake, client) = setup();
    let (root, child, ds, row) = workspace(&fake);
    let top = json!({ "type": "workspace", "workspace": true });
    let (deep, under_row, inside) = {
        let mut w = fake.0.lock().expect("w");
        let mut at = child.clone();
        for title in ["Level two", "Level three", "Level four"] {
            at = w.add_page(title, json!({ "type": "page_id", "page_id": at }), "Text.\n");
        }
        let under_row = w.add_page("Notes on the restart", json!({ "type": "page_id", "page_id": row }), "Text.\n");
        let inside = w.add_page("In a column", json!({ "type": "block_id", "block_id": "c-1" }), "Text.\n");
        w.add_page("Thrown away", top.clone(), "");
        (at, under_row, inside)
    };
    let gone = fake.0.lock().expect("w").pages.keys().last().cloned().expect("page");
    fake.0.lock().expect("w").pages.get_mut(&gone).expect("page")["in_trash"] = true.into();

    let (shared, more) = client.shared(300).expect("shared");
    assert_eq!((shared.len(), more), (9, false), "what is in the trash isn't shared");
    let picked = sync::roots(&shared);
    assert_eq!(
        picked.iter().map(|p| (p.title.as_str(), p.kind, p.id.as_str())).collect::<Vec<_>>(),
        vec![("Runbooks", NotionKind::Database, ds.as_str()), ("Team handbook", NotionKind::Page, root.as_str()), ("In a column", NotionKind::Page, inside.as_str()), ("Level four", NotionKind::Page, deep.as_str()), ("Notes on the restart", NotionKind::Page, under_row.as_str())],
        "the workspace's tops first, then pages whose place isn't known, then the pages too far below one for a sync to get to"
    );

    let mut state = NotionState { sources: picked, ..NotionState::default() };
    let shelf = MemShelf::default();
    sync::sync(&client, &mut state, &shelf, "abc1234", T0).expect("sync");
    assert_eq!(state.docs.len(), 8, "every shared page is a doc: {:?}", state.docs.values().map(|d| d.title.as_str()).collect::<Vec<_>>());
    assert_eq!(state.databases.len(), 1);
}

#[test]
fn a_database_inside_a_shared_page_comes_with_that_page() {
    let page = |id: &str, parent: Value| json!({ "object": "page", "id": id, "url": "", "parent": parent, "properties": { "title": { "type": "title", "title": [{ "plain_text": id }] } } });
    let source = |id: &str, db: &str, above: Value| json!({ "object": "data_source", "id": id, "title": [{ "plain_text": id }], "parent": { "type": "database_id", "database_id": db }, "database_parent": above });
    let shared = vec![
        page("guide", json!({ "type": "workspace", "workspace": true })),
        source("tasks", "tasks-db", json!({ "type": "page_id", "page_id": "guide" })),
        page("row", json!({ "type": "data_source_id", "data_source_id": "tasks", "database_id": "tasks-db" })),
        page("old row", json!({ "type": "database_id", "database_id": "tasks-db" })),
        source("log", "log-db", json!({ "type": "page_id", "page_id": "not shared" })),
        page("orphan", json!({ "type": "page_id", "page_id": "not shared" })),
        page("loop a", json!({ "type": "page_id", "page_id": "loop b" })),
        page("loop b", json!({ "type": "page_id", "page_id": "loop a" })),
    ];
    let picked: Vec<String> = sync::roots(&shared).into_iter().map(|p| p.id).collect();
    assert!(["guide", "log", "orphan"].iter().all(|id| picked.iter().any(|p| p == id)), "{picked:?}");
    assert!(!picked.iter().any(|p| ["tasks", "row", "old row"].contains(&p.as_str())), "{picked:?}");
    assert_eq!(picked.iter().filter(|p| p.starts_with("loop")).count(), 1, "pages that name each other as parent still get read: {picked:?}");
    assert!(sync::roots(&[]).is_empty());
}

#[test]
fn only_what_was_ticked_is_read_and_the_rest_is_left_out() {
    let (fake, client) = setup();
    let (root, child, ds, row) = workspace(&fake);
    let secrets = fake.0.lock().expect("w").add_page("Server accounts", json!({ "type": "page_id", "page_id": root }), "Not for agents.\n");
    let (shared, _) = client.shared(300).expect("shared");

    let tree = sync::shared_tree(&shared, &NotionState::default());
    assert_eq!(tree.iter().map(|i| (i.title.as_str(), i.parent.as_deref(), i.rows, i.picked)).collect::<Vec<_>>(), vec![("Release checklist", Some(root.as_str()), 0, true), ("Runbooks", None, 1, true), ("Server accounts", Some(root.as_str()), 0, true), ("Team handbook", None, 0, true)], "rows are counted under their database, and with nothing picked yet everything is offered");

    let (sources, excluded) = sync::pick(&shared, &[root.clone(), child.clone()]);
    assert_eq!(sources.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec![root.as_str()]);
    assert!([&secrets, &ds, &row].iter().all(|id| excluded.contains(id)) && !excluded.contains(&child), "{excluded:?}");
    let mut state = NotionState { sources, excluded, ..NotionState::default() };
    let shelf = MemShelf::default();
    sync::sync(&client, &mut state, &shelf, "abc1234", T0).expect("sync");
    assert_eq!(state.docs.values().map(|d| d.title.as_str()).collect::<Vec<_>>(), vec!["Team handbook", "Release checklist"], "a page left out is not read, though it sits under a picked one");
    assert!(!shelf.0.lock().expect("shelf").values().any(|text| text.contains("Not for agents")));
    let again = sync::shared_tree(&shared, &state);
    assert_eq!(again.iter().filter(|i| i.picked).map(|i| i.title.as_str()).collect::<Vec<_>>(), vec!["Release checklist", "Team handbook"]);

    let (sources, excluded) = sync::pick(&shared, &[ds.clone(), secrets.clone()]);
    assert_eq!(sources.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), vec!["Runbooks", "Server accounts"], "a ticked page under an unticked one is read on its own, and a database brings its rows");
    assert!(!excluded.contains(&row) && excluded.contains(&root));
}

#[test]
fn pages_inside_columns_and_toggles_and_linked_pages_are_found() {
    let blocks = json!([
        { "type": "paragraph", "paragraph": { "rich_text": [] } },
        { "type": "child_page", "id": "top", "child_page": { "title": "Top" } },
        { "type": "column_list", "column_list": { "children": [
            { "type": "column", "column": { "children": [{ "type": "child_page", "id": "in-column", "child_page": { "title": "In a column" } }, { "type": "link_to_page", "link_to_page": { "type": "page_id", "page_id": "linked" } }] } },
            { "type": "column", "column": { "children": [{ "type": "toggle", "toggle": { "rich_text": [], "children": [{ "type": "child_database", "id": "db-1", "child_database": { "title": "Tasks" } }] } }] } }
        ] } },
        { "type": "synced_block", "synced_block": { "children": [{ "type": "link_to_page", "link_to_page": { "type": "database_id", "database_id": "db-2" } }, { "type": "link_to_page", "link_to_page": { "type": "page_id", "page_id": "top" } }] } }
    ]);
    assert_eq!(sync::below(blocks.as_array().expect("blocks")), vec!["top", "in-column", "db:db-1", "linked", "db:db-2"], "what sits in the page first, then what it points at");
}

#[test]
fn every_sub_page_in_every_column_is_read_also_when_the_first_has_pages_of_its_own() {
    let (fake, client) = setup();
    let top = json!({ "type": "workspace", "workspace": true });
    let (wiki, all) = {
        let mut w = fake.0.lock().expect("w");
        let wiki = w.add_page("Product wiki", top, "Start here.\n");
        let empty = || json!({ "type": "column", "column": { "children": [{ "type": "paragraph", "paragraph": { "rich_text": [] } }] } });
        let list = w.insert(&wiki, &json!({ "type": "column_list", "column_list": { "children": [empty(), empty()] } }), None, 0).expect("columns");
        let columns = w.top_ids(&list);
        let mut all = Vec::new();
        for title in ["Billing", "Search", "Exports"] {
            all.push(w.add_page_in(title, &columns[0], "Text.\n"));
        }
        for title in ["Accounts", "Reports"] {
            all.push(w.add_page_in(title, &columns[1], "Text.\n"));
        }
        for title in ["Invoices", "Refunds"] {
            all.push(w.add_page(title, json!({ "type": "page_id", "page_id": all[0] }), "Text.\n"));
        }
        for title in ["Glossary", "Changelog"] {
            all.push(w.add_page(title, json!({ "type": "page_id", "page_id": wiki }), "Text.\n"));
        }
        (wiki, all)
    };
    let mut state = NotionState { sources: vec![NotionPlace { id: wiki.clone(), kind: NotionKind::Page, title: "Product wiki".into(), url: String::new() }], ..NotionState::default() };
    let shelf = MemShelf::default();
    sync::sync(&client, &mut state, &shelf, "abc1234", T0).expect("sync");
    let missing: Vec<&String> = all.iter().filter(|id| !state.docs.contains_key(*id)).collect();
    assert!(missing.is_empty() && state.docs.len() == 10, "not read: {missing:?} of {:?}", state.docs.values().map(|d| d.title.as_str()).collect::<Vec<_>>());
    assert!(state.skipped.is_empty(), "{:?}", state.skipped);
    let asked = |id: &String| fake.0.lock().expect("w").log.iter().position(|l| l.contains(&format!("pages/{id}"))).expect("asked for");
    assert!(asked(&all[4]) < asked(&all[5]), "the second column's pages are read before the first sub-page's own pages");

    // One sub-page left out by choice and one Notion stops sharing: each is named with its reason, and the others still come in.
    state.excluded = vec![all[3].clone()];
    fake.0.lock().expect("w").hidden.push(all[4].clone());
    sync::sync_all(&client, &mut state, &shelf, "abc1234", LATER).expect("sync");
    assert_eq!(state.docs.len(), 8);
    let noted: Vec<(Option<&str>, &str, tl_core::notion::NotionSkip)> = state.skipped.iter().map(|s| (s.title.as_deref(), s.from.as_str(), s.reason)).collect();
    assert_eq!(noted, vec![(Some("Accounts"), "Product wiki", tl_core::notion::NotionSkip::LeftOut), (Some("Reports"), "Product wiki", tl_core::notion::NotionSkip::NotShared)]);
    assert!(state.skipped[1].line().starts_with("Reports (under Product wiki) · Notion says it isn't shared with the integration"), "{}", state.skipped[1].line());
    sync::sync(&client, &mut state, &shelf, "abc1234", LATER + 60 * 60_000).expect("sync");
    assert_eq!(state.skipped.len(), 2, "a quick sync over unchanged pages still says what isn't read, by title");
    assert!(state.skipped.iter().all(|s| s.title.is_some()));
}

#[test]
fn a_database_notion_wont_give_is_named_and_the_pages_after_it_are_still_read() {
    let (fake, client) = setup();
    let top = json!({ "type": "workspace", "workspace": true });
    let (wiki, after, other) = {
        let mut w = fake.0.lock().expect("w");
        let wiki = w.add_page("Product wiki", top.clone(), "Start here.\n");
        let empty = || json!({ "type": "column", "column": { "children": [{ "type": "paragraph", "paragraph": { "rich_text": [] } }] } });
        let list = w.insert(&wiki, &json!({ "type": "column_list", "column_list": { "children": [empty(), empty()] } }), None, 0).expect("columns");
        let columns = w.top_ids(&list);
        w.add_page_in("Billing", &columns[0], "Text.\n");
        w.insert(&columns[1], &json!({ "type": "child_database", "child_database": { "title": "Open tasks" } }), None, 0).expect("database");
        w.insert(&columns[1], &json!({ "type": "child_database", "child_database": { "title": "Roadmap view" } }), None, 0).expect("database");
        let linked = w.top_ids(&columns[1])[1..].to_vec();
        w.linked.push(linked[0].clone());
        w.refused.push(linked[1].clone());
        let after = vec![w.add_page_in("Accounts", &columns[1], "Text.\n"), w.add_page_in("Reports", &columns[1], "Text.\n")];
        let other = w.add_page("Handbook", top, "Text.\n");
        (wiki, after, other)
    };
    let place = |id: &String, title: &str| NotionPlace { id: id.clone(), kind: NotionKind::Page, title: title.into(), url: String::new() };
    let mut state = NotionState { sources: vec![place(&wiki, "Product wiki"), place(&other, "Handbook")], ..NotionState::default() };
    let shelf = MemShelf::default();
    sync::sync(&client, &mut state, &shelf, "abc1234", T0).expect("one database Notion won't give doesn't stop the sync");
    assert!(after.iter().all(|id| state.docs.contains_key(id)) && state.docs.len() == 5, "{:?}", state.docs.values().map(|d| d.title.as_str()).collect::<Vec<_>>());
    assert_eq!(state.issue, None);
    let noted: Vec<(Option<&str>, &str, tl_core::notion::NotionSkip)> = state.skipped.iter().map(|s| (s.title.as_deref(), s.from.as_str(), s.reason)).collect();
    assert_eq!(noted, vec![(Some("Open tasks"), "Product wiki", tl_core::notion::NotionSkip::Unreadable), (Some("Roadmap view"), "Product wiki", tl_core::notion::NotionSkip::Unreadable)]);
    assert!(state.skipped[0].line().contains("no data source an integration can read") && state.skipped[1].line().contains("Linked databases are not supported"), "{:?}", state.skipped);

    // What does stop a sync says where it was.
    {
        let mut w = fake.0.lock().expect("w");
        (w.limit_next, w.retry_after) = (1000, 30);
    }
    let stopped = sync::sync_all(&client, &mut state, &shelf, "abc1234", LATER).expect_err("rate limited");
    assert_eq!(stopped, Fail::RateLimited(30));
    assert_eq!(state.at.as_deref(), Some("Product wiki"));
}

#[test]
fn walking_untouched_pages_again_never_marks_them_as_changed_here() {
    let (fake, client) = setup();
    let (root, child, ds, row) = workspace(&fake);
    let mut state = picked(&root, &ds);
    let shelf = MemShelf::default();
    sync::sync(&client, &mut state, &shelf, "abc1234", T0).expect("sync");
    // As an older build left them: read by an older reader, and one page's text written the way that build wrote it.
    let path = state.docs[&child].path.clone();
    let older = format!("{}\nA line the older build added.\n", shelf.read(&path).expect("text"));
    shelf.write(&path, &older).expect("write");
    for d in state.docs.values_mut() {
        d.walk = 0;
    }
    state.docs.get_mut(&child).expect("child").hash = text_hash(&older);
    let before = state.clone();

    sync::sync(&client, &mut state, &shelf, "abc1234", LATER).expect("sync");
    for (id, d) in &state.docs {
        let text = shelf.read(&d.path);
        assert_eq!((d.state, sync::shown(d, text.as_deref(), false)), (NotionSync::Current, NotionSync::Current), "{} shows as changed here though nobody touched it", d.title);
        assert!(shelf.read(&sync::theirs_path(&d.path)).is_none(), "{id} waits for a choice nobody has to make");
    }
    assert!(!shelf.read(&path).expect("text").contains("older build"), "the text is as Notion has it now");

    // Half way through that sync the new text is written and the old hash still saved: nothing is called changed until the sync ends.
    let half = &before.docs[&child];
    let now = shelf.read(&path);
    assert_eq!(sync::shown(half, now.as_deref(), true), NotionSync::Current);
    assert_eq!(sync::shown(half, now.as_deref(), false), NotionSync::ChangedHere, "which is what the list showed while the sync ran");

    // A page someone did change here is still said to be changed, and a full walk leaves their text alone.
    let mine = format!("{}\nMy own note.\n", shelf.read(&state.docs[&row].path).expect("text"));
    shelf.write(&state.docs[&row].path, &mine).expect("write");
    sync::sync_all(&client, &mut state, &shelf, "abc1234", LATER + 60 * 60_000).expect("sync");
    let d = &state.docs[&row];
    assert_eq!((d.state, sync::shown(d, shelf.read(&d.path).as_deref(), false)), (NotionSync::ChangedHere, NotionSync::ChangedHere));
    assert_eq!(shelf.read(&d.path).as_deref(), Some(mine.as_str()));
    assert_eq!(state.docs.values().filter(|d| d.state != NotionSync::Current).count(), 1);
}

#[test]
fn a_page_more_levels_down_than_a_sync_follows_is_named() {
    let (fake, client) = setup();
    let (root, deep) = {
        let mut w = fake.0.lock().expect("w");
        let root = w.add_page("Handbook", json!({ "type": "workspace", "workspace": true }), "Text.\n");
        let mut at = root.clone();
        for title in ["One", "Two", "Three", "Four"] {
            at = w.add_page(title, json!({ "type": "page_id", "page_id": at }), "Text.\n");
        }
        (root, at)
    };
    let mut state = NotionState { sources: vec![NotionPlace { id: root, kind: NotionKind::Page, title: "Handbook".into(), url: String::new() }], ..NotionState::default() };
    let shelf = MemShelf::default();
    sync::sync(&client, &mut state, &shelf, "abc1234", T0).expect("sync");
    assert_eq!(state.docs.len(), 4);
    assert_eq!(state.skipped.iter().map(|s| (s.id.as_str(), s.title.as_deref(), s.from.as_str(), s.reason)).collect::<Vec<_>>(), vec![(deep.as_str(), Some("Four"), "Three", tl_core::notion::NotionSkip::TooDeep)]);
}

#[test]
fn mentions_and_links_to_notion_pages_in_the_text_lead_to_those_pages() {
    let id = "1f2e3d4c-5b6a-7988-1f2e-3d4c5b6a7988";
    let blocks = json!([
        { "type": "column_list", "column_list": { "children": [{ "type": "column", "column": { "children": [
            { "type": "paragraph", "paragraph": { "rich_text": [{ "type": "mention", "mention": { "type": "page", "page": { "id": "mentioned" } }, "plain_text": "Billing", "href": "https://www.notion.so/abc" }] } },
            { "type": "bulleted_list_item", "bulleted_list_item": { "rich_text": [{ "type": "text", "text": { "content": "Search", "link": { "url": "https://www.notion.so/acme/Search-1f2e3d4c5b6a79881f2e3d4c5b6a7988?pvs=4" } }, "href": "https://www.notion.so/acme/Search-1f2e3d4c5b6a79881f2e3d4c5b6a7988?pvs=4" }] } },
            { "type": "paragraph", "paragraph": { "rich_text": [{ "type": "text", "text": { "content": "Elsewhere" }, "href": "https://example.com/1f2e3d4c5b6a79881f2e3d4c5b6a7988" }, { "type": "text", "text": { "content": "Relative" }, "href": "/1f2e3d4c5b6a79881f2e3d4c5b6a7988" }, { "type": "text", "text": { "content": "App" }, "href": "https://app.notion.com/p/Search-1F2E3D4C5B6A79881F2E3D4C5B6A7988" }, { "type": "mention", "mention": { "type": "database", "database": { "id": "db-9" } } }] } }
        ] } }] } }
    ]);
    let (inside, links) = sync::edges(blocks.as_array().expect("blocks"));
    assert!(inside.is_empty());
    assert_eq!(links, vec!["mentioned", id, "db:db-9"], "a link to another site is not a page, and the same page named twice is one");
}

#[test]
fn pages_read_by_an_older_reader_are_walked_again_and_sync_now_finds_what_was_added() {
    let (fake, client) = setup();
    let top = json!({ "type": "workspace", "workspace": true });
    let (wiki, billing, search) = {
        let mut w = fake.0.lock().expect("w");
        let wiki = w.add_page("Product wiki", top.clone(), "Start here.\n");
        let billing = w.add_page("Billing", top.clone(), "How invoices are made.\n");
        let search = w.add_page("Search", top.clone(), "How search ranks.\n");
        let column = json!({ "type": "column", "column": { "children": [
            { "type": "link_to_page", "link_to_page": { "type": "page_id", "page_id": billing } },
            { "type": "paragraph", "paragraph": { "rich_text": [{ "type": "mention", "mention": { "type": "page", "page": { "id": search } }, "plain_text": "Search" }] } }
        ] } });
        w.insert(&wiki, &json!({ "type": "column_list", "column_list": { "children": [column] } }), None, 0).expect("columns");
        (wiki, billing, search)
    };
    let mut state = NotionState { sources: vec![NotionPlace { id: wiki.clone(), kind: NotionKind::Page, title: "Product wiki".into(), url: String::new() }], ..NotionState::default() };
    let shelf = MemShelf::default();
    sync::sync(&client, &mut state, &shelf, "abc1234", T0).expect("sync");
    assert_eq!(state.docs.len(), 3, "the pages linked and mentioned inside a column are read");
    assert!([&billing, &search].iter().all(|id| state.docs[*id].parent.as_deref() == Some(wiki.as_str())));

    // As an older build left it: only the wiki, walked without looking inside its columns, its edit time unchanged since.
    for id in [&billing, &search] {
        let gone = state.docs.remove(id).expect("doc");
        shelf.remove(&gone.path);
        shelf.remove(&blocks_path(&gone.path));
    }
    let old = state.docs.get_mut(&wiki).expect("wiki");
    (old.children, old.links, old.walk) = (Vec::new(), Vec::new(), 0);
    let before = fake.0.lock().expect("w").log.len();
    sync::sync(&client, &mut state, &shelf, "abc1234", LATER).expect("sync");
    assert_eq!(state.docs.len(), 3, "an unchanged page read by an older reader is walked again once");
    assert!(fake.0.lock().expect("w").log.len() - before > 3);
    let before = fake.0.lock().expect("w").log.len();
    sync::sync(&client, &mut state, &shelf, "abc1234", LATER).expect("sync");
    assert_eq!(fake.0.lock().expect("w").log.len() - before, 3, "after that, one request per unchanged page again");

    // A page added inside the column without the wiki's edit time moving: only a full walk finds it.
    let added = {
        let mut w = fake.0.lock().expect("w");
        let added = w.add_page("Pricing", top, "Plans.\n");
        let column = w.top_ids(&w.top_ids(&wiki)[1])[0].clone();
        w.insert(&column, &json!({ "type": "link_to_page", "link_to_page": { "type": "page_id", "page_id": added } }), None, 0).expect("link");
        added
    };
    sync::sync(&client, &mut state, &shelf, "abc1234", LATER).expect("sync");
    assert!(!state.docs.contains_key(&added));
    sync::sync_all(&client, &mut state, &shelf, "abc1234", LATER).expect("sync");
    assert_eq!(state.docs.get(&added).map(|d| d.title.as_str()), Some("Pricing"), "Sync now walks every page again");
}

#[test]
fn notions_own_icons_get_their_full_address() {
    assert_eq!(view::icon_of(&json!({ "icon": { "type": "external", "external": { "url": "/icons/gear_pink.svg" } } })).as_deref(), Some("https://www.notion.so/icons/gear_pink.svg"));
    assert_eq!(view::icon_of(&json!({ "icon": { "type": "custom_emoji", "custom_emoji": { "url": "https://example.com/e.png" } } })).as_deref(), Some("https://example.com/e.png"));
    assert_eq!(view::icon_of(&json!({ "icon": { "type": "emoji", "emoji": "📘" } })).as_deref(), Some("📘"));
    assert_eq!(view::icon_of(&json!({ "icon": null })), None);
}

#[test]
fn everything_shared_is_asked_for_page_by_page() {
    let (fake, client) = setup();
    {
        let mut w = fake.0.lock().expect("w");
        for i in 0..130 {
            w.add_page(&format!("Page {i}"), json!({ "type": "workspace", "workspace": true }), "");
        }
    }
    let before = fake.0.lock().expect("w").log.len();
    let (all, more) = client.shared(300).expect("shared");
    assert_eq!((all.len(), more), (130, false));
    assert_eq!(fake.0.lock().expect("w").log.len() - before, 2, "a hundred at a time");
    let (some, more) = client.shared(100).expect("shared");
    assert_eq!((some.len(), more), (100, true));
}

fn docs() -> Vec<LocalDoc> {
    vec![
        LocalDoc { path: "docs/guide.md".into(), kind: PublishKind::Docs, text: "# Guide\n\nIntro\n\n## Setup\n\nRun it.\n\n## Usage\n\nUse it.\n".into() },
        LocalDoc { path: "docs/decisions/0001-queue.md".into(), kind: PublishKind::Decisions, text: "# Use a queue\n\nBecause.\n".into() },
        LocalDoc { path: "threadline/reference/api.md".into(), kind: PublishKind::Reference, text: "# API\n\n| Route | Does |\n| --- | --- |\n| GET /orders | Lists |\n".into() },
    ]
}

#[test]
fn publishing_is_planned_then_creates_pages_and_edits_them_in_place() {
    let (fake, client) = setup();
    let (root, child, ds, row) = workspace(&fake);
    let shelf = MemShelf::default();
    let mut state = NotionState::default();
    assert!(publish::plan(None, &state, &docs(), None).items.is_empty(), "every kind is off until switched on");
    state.kinds.insert(PublishKind::Docs, KindSetting { on: true, place: Some(NotionPlace { id: root.clone(), kind: NotionKind::Page, title: "Team handbook".into(), url: String::new() }) });
    state.kinds.insert(PublishKind::Decisions, KindSetting { on: true, place: Some(NotionPlace { id: ds.clone(), kind: NotionKind::Database, title: "Runbooks".into(), url: String::new() }) });
    state.kinds.insert(PublishKind::Reference, KindSetting { on: true, place: None });
    let plan = publish::plan(Some(&client), &state, &docs(), None);
    assert_eq!((plan.creates, plan.updates, plan.skipped), (2, 0, 1));
    assert_eq!(plan.items.iter().map(|i| (i.path.as_str(), i.action, i.blocks, i.place.as_str())).collect::<Vec<_>>(), vec![("docs/guide.md", PlanAction::Create, 5, "Team handbook"), ("docs/decisions/0001-queue.md", PlanAction::Create, 1, "Runbooks"), ("threadline/reference/api.md", PlanAction::Skip, 3, "")]);
    let writes = {
        let w = fake.0.lock().expect("w");
        w.count("PATCH") + w.count("POST pages")
    };
    assert_eq!(writes, 0, "a plan writes nothing");

    let all: Vec<String> = docs().iter().map(|d| d.path.clone()).collect();
    let before: Vec<String> = [&root, &child, &row].iter().map(|p| fake.0.lock().expect("w").markdown(p)).collect();
    let result = publish::publish(&client, &mut state, &docs(), &all, &shelf, LATER).expect("publish");
    assert_eq!((result.created, result.updated, result.failed.len()), (2, 0, 0));
    let guide = state.published["docs/guide.md"].clone();
    assert_eq!((guide.title.as_str(), guide.hash.as_str(), guide.linked), ("Guide", text_hash(&docs()[0].text).as_str(), false));
    assert_eq!(fake.0.lock().expect("w").markdown(&guide.page), "Intro\n\n## Setup\n\nRun it.\n\n## Usage\n\nUse it.\n");
    let decision = state.published["docs/decisions/0001-queue.md"].clone();
    assert_eq!(fake.0.lock().expect("w").pages[&decision.page]["parent"]["data_source_id"], ds.as_str(), "a database destination gets a row");
    assert_eq!(super::page_title(&fake.0.lock().expect("w").pages[&decision.page]), "Use a queue");
    let after: Vec<String> = [&child, &row].iter().map(|p| fake.0.lock().expect("w").markdown(p)).collect();
    assert_eq!(after, before[1..], "pages Threadline didn't create are not touched");
    assert!(fake.0.lock().expect("w").markdown(&root).starts_with(&before[0]), "the destination only gains a sub-page");

    let plan = publish::plan(Some(&client), &state, &docs(), None);
    assert_eq!((plan.creates, plan.updates, plan.unchanged), (0, 0, 2));

    let ids = fake.0.lock().expect("w").top_ids(&guide.page);
    let mut changed = docs();
    changed[0].text = "# Guide\n\nIntro\n\n## Setup\n\nRun it twice.\n\nThen check.\n\n## Usage\n\nUse it.\n".into();
    let plan = publish::plan(Some(&client), &state, &changed, None);
    assert_eq!(plan.items[0].action, PlanAction::Update);
    let result = publish::publish(&client, &mut state, &changed, &["docs/guide.md".to_string()], &shelf, LATER + 1).expect("publish");
    assert_eq!((result.created, result.updated), (0, 1));
    assert_eq!(state.published["docs/guide.md"].page, guide.page, "the same page, edited in place");
    let now = fake.0.lock().expect("w").top_ids(&guide.page);
    assert_eq!(now.len(), 6);
    assert_eq!((&now[..2], &now[4..]), (&ids[..2], &ids[3..]), "blocks around the change keep their ids, and so their comments");
    assert_eq!(fake.0.lock().expect("w").markdown(&guide.page), "Intro\n\n## Setup\n\nRun it twice.\n\nThen check.\n\n## Usage\n\nUse it.\n");
    assert_eq!(fake.0.lock().expect("w").count("DELETE"), 1);
}

#[test]
fn a_published_page_edited_by_a_teammate_is_flagged_and_a_linked_page_is_only_touched_when_linked() {
    let (fake, client) = setup();
    let (root, child, _, _) = workspace(&fake);
    let shelf = MemShelf::default();
    let mut state = NotionState::default();
    state.kinds.insert(PublishKind::Docs, KindSetting { on: true, place: Some(NotionPlace { id: root.clone(), kind: NotionKind::Page, title: "Team handbook".into(), url: String::new() }) });
    let docs = docs();
    publish::publish(&client, &mut state, &docs, &["docs/guide.md".to_string()], &shelf, LATER).expect("publish");
    let page = state.published["docs/guide.md"].page.clone();
    assert_eq!(publish::check_published(&client, &mut state, &shelf, LATER + 1).expect("check"), 0, "our own publish is not a teammate's edit");

    fake.0.lock().expect("w").edit(&page, "Intro\n\nA teammate added this.\n");
    assert_eq!(publish::check_published(&client, &mut state, &shelf, LATER + 2).expect("check"), 1);
    assert_eq!(state.published["docs/guide.md"].state, NotionSync::ChangedInNotion);
    let diff = sync::diff(&state, &shelf, "docs/guide.md").expect("diff");
    assert_eq!(diff.theirs, "# Guide\n\nIntro\n\nA teammate added this.\n");
    let plan = publish::plan(Some(&client), &state, &docs, Some(&["docs/guide.md".to_string()]));
    assert_eq!(plan.items[0].action, PlanAction::Unchanged, "nothing changed here, so nothing overwrites the teammate");
    sync::resolve(&mut state, &shelf, "docs/guide.md", NotionResolve::Mine, "").expect("mine");
    let plan = publish::plan(Some(&client), &state, &docs, Some(&["docs/guide.md".to_string()]));
    assert_eq!(plan.items[0].action, PlanAction::Update, "keeping mine queues an update that replaces theirs");

    publish::link(&client, &mut state, "docs/decisions/0001-queue.md", &child).expect("link");
    let plan = publish::plan(Some(&client), &state, &docs, Some(&["docs/decisions/0001-queue.md".to_string()]));
    assert_eq!((plan.items[0].action, plan.items[0].note.is_some()), (PlanAction::Update, true));
    publish::publish(&client, &mut state, &docs, &["docs/decisions/0001-queue.md".to_string()], &shelf, LATER + 3).expect("publish");
    assert_eq!(fake.0.lock().expect("w").markdown(&child), "Because.\n");
    assert!(state.published["docs/decisions/0001-queue.md"].linked);

    fake.0.lock().expect("w").hidden.push(page.clone());
    publish::check_published(&client, &mut state, &shelf, LATER + 4).expect("check");
    assert_eq!(state.published["docs/guide.md"].state, NotionSync::Gone);
    let mut edited = docs.clone();
    edited[0].text.push_str("\nMore.\n");
    let plan = publish::plan(Some(&client), &state, &edited, Some(&["docs/guide.md".to_string()]));
    assert_eq!(plan.items[0].action, PlanAction::Create, "a page that is gone is created again");
}

#[test]
fn an_imported_page_goes_back_only_when_named() {
    let (fake, client) = setup();
    let (root, child, ds, _) = workspace(&fake);
    let shelf = MemShelf::default();
    let mut state = picked(&root, &ds);
    sync::sync(&client, &mut state, &shelf, "", LATER).expect("sync");
    let path = state.docs[&child].path.clone();
    let text = shelf.read(&path).expect("child").replace("2. Ship", "2. Ship it");
    shelf.write(&path, &text).expect("write");
    let doc = vec![LocalDoc { path: path.clone(), kind: PublishKind::Docs, text: text.clone() }];
    state.kinds.insert(PublishKind::Docs, KindSetting { on: true, place: Some(NotionPlace { id: root.clone(), kind: NotionKind::Page, title: "Team handbook".into(), url: String::new() }) });
    assert!(publish::plan(Some(&client), &state, &doc, None).items.is_empty(), "a page a teammate wrote is never part of a general publish");
    let plan = publish::plan(Some(&client), &state, &doc, Some(std::slice::from_ref(&path)));
    assert_eq!(plan.items[0].action, PlanAction::Update);
    publish::publish(&client, &mut state, &doc, std::slice::from_ref(&path), &shelf, LATER + 1).expect("publish");
    assert_eq!(fake.0.lock().expect("w").markdown(&child), "1. Tag\n2. Ship it\n");
    assert_eq!((state.docs[&child].state, state.docs[&child].hash.as_str()), (NotionSync::Current, text_hash(&text).as_str()));
    assert!(state.published.is_empty());
}

#[test]
fn a_token_is_checked_saved_in_the_vault_and_removed_on_disconnect() {
    let fake = Arc::new(FakeNotion::default());
    workspace(&fake);
    let vault = Arc::new(MemoryVault::default());
    let notion = Notion::new(fake.clone(), vault.clone(), "http://notion.test", 0);
    assert_eq!(notion.connection().state, NotionLink::Off);
    assert!(matches!(notion.client(), Err(Fail::NotConnected)));
    assert!(notion.connect_token("ntn_wrong").expect_err("rejected").contains("didn't accept"));
    assert!(vault.get("notion").is_none(), "a token Notion turned down is not saved");
    let c = notion.connect_token(&format!("  {TOKEN}\n")).expect("connect");
    assert_eq!((c.state, c.workspace.as_deref(), c.integration.as_deref(), c.pages, c.databases), (NotionLink::Connected, Some("Acme"), Some("Threadline docs"), 3, 1));
    assert!(!c.browser_ready, "no client secret ships with the app");
    assert!(notion.register("id-1", "").is_err());
    assert!(notion.register("id-1", "secret-1").expect("register").browser_ready);

    fake.0.lock().expect("w").revoked = true;
    let fail = notion.search("", None).expect_err("revoked");
    assert_eq!(fail, Fail::Unauthorized);
    assert_eq!(notion.connection().state, NotionLink::Revoked);
    assert_eq!(notion.connection().issue.map(|i| i.kind), Some(NotionProblem::Revoked));

    assert_eq!(notion.disconnect().expect("disconnect").state, NotionLink::Off);
    assert!(vault.get("notion").is_none() && vault.get("notion.client").is_none(), "disconnecting removes every secret");
    let _: Value = json!(null);
}

#[test]
fn a_browser_sign_in_that_ran_out_is_renewed_once() {
    let fake = Arc::new(FakeNotion::default());
    workspace(&fake);
    let vault = Arc::new(MemoryVault::default());
    vault.set("notion", Some(&json!({ "token": TOKEN, "via": "browser", "refresh": "rt-1" }).to_string())).expect("vault");
    let notion = Notion::new(fake.clone(), vault.clone(), "http://notion.test", 0);
    notion.register("id-1", "secret-1").expect("register");
    {
        let mut w = fake.0.lock().expect("w");
        w.revoked = true;
        w.refresh = Some("rt-1".into());
    }
    let (found, _) = notion.search("handbook", None).expect("renewed and asked again");
    assert_eq!(found.len(), 1);
    assert_eq!(notion.connection().state, NotionLink::Connected);
    let saved: Value = serde_json::from_str(&vault.get("notion").expect("saved")).expect("json");
    assert_eq!(saved["refresh"], "rt-next", "the new refresh token replaces the used one");

    fake.0.lock().expect("w").revoked = true;
    fake.0.lock().expect("w").refresh = None;
    assert_eq!(notion.search("", None).expect_err("can't renew"), Fail::Unauthorized);
    assert_eq!(notion.connection().state, NotionLink::Revoked);
    let token_only = Notion::new(fake.clone(), Arc::new(MemoryVault::default()), "http://notion.test", 0);
    assert!(!token_only.renew(), "a pasted token has nothing to renew with");
}

/// What the editor sends back: Notion's blocks as it read them, with `edit` applied.
fn edited(client: &Client, page: &str, edit: impl FnOnce(&mut Vec<Value>)) -> (Vec<Value>, Vec<Value>) {
    let base = client.tree(page).expect("tree");
    let mut mine = base.clone();
    edit(&mut mine);
    (base, mine)
}

fn writes(fake: &FakeNotion, from: usize) -> Vec<String> {
    let w = fake.0.lock().expect("w");
    w.log[from..].iter().filter(|l| !l.starts_with("GET")).map(|l| l.split_once(' ').map(|(m, p)| format!("{m} {}", if p.ends_with("/children") { "children" } else { "block" })).unwrap_or_default()).collect()
}

fn paragraph(text: &str) -> Value {
    json!({ "type": "paragraph", "paragraph": { "rich_text": [{ "type": "text", "text": { "content": text } }] } })
}

const PAGE: &str = "One\n\nTwo\n\n- [ ] box\n\n<details>\n<summary>More</summary>\n\nInside\n\n</details>\n\nFive\n";

#[test]
fn an_edit_sends_only_the_blocks_that_changed() {
    let (fake, client) = setup();
    let page = fake.0.lock().expect("w").add_page("Notes", json!({ "type": "workspace", "workspace": true }), PAGE);
    let sub = fake.0.lock().expect("w").add_page("Sub", json!({ "type": "page_id", "page_id": page }), "");
    let run = |edit: &dyn Fn(&mut Vec<Value>)| {
        let (base, mine) = edited(&client, &page, |m| edit(m));
        let from = fake.0.lock().expect("w").log.len();
        let ops = write::plan(&page, &base, &mine);
        let (done, names) = write::apply(&client, &ops).expect("apply");
        (writes(&fake, from), done, names)
    };
    let text = |fake: &FakeNotion| fake.0.lock().expect("w").markdown(&page);

    let (sent, done, _) = run(&|m| m[1]["paragraph"]["rich_text"] = json!([{ "type": "text", "text": { "content": "Two, edited" } }]));
    assert_eq!((sent, done.updated), (vec!["PATCH block".to_string()], 1), "one changed paragraph is one request");
    assert!(text(&fake).contains("One\n\nTwo, edited\n\n- [ ] box"));

    let (sent, _, _) = run(&|m| m[2]["to_do"]["checked"] = true.into());
    assert_eq!(sent, ["PATCH block"]);
    assert!(text(&fake).contains("- [x] box"));

    let (sent, _, _) = run(&|m| m[3]["toggle"]["children"][0]["paragraph"]["rich_text"] = json!([{ "type": "text", "text": { "content": "Inside, edited" } }]));
    assert_eq!(sent, ["PATCH block"], "a block inside a toggle is updated where it is");
    assert!(text(&fake).contains("Inside, edited"));

    let (sent, done, names) = run(&|m| {
        let mut new = paragraph("Between");
        new["id"] = "new:1".into();
        m.insert(2, new);
    });
    assert_eq!((sent, done.appended), (vec!["PATCH children".to_string()], 1));
    assert!(text(&fake).contains("Two, edited\n\nBetween\n\n- [x] box"), "{}", text(&fake));
    assert_eq!(names[0].0, "new:1");

    let (sent, done, _) = run(&|m| {
        m.remove(2);
    });
    assert_eq!((sent, done.deleted), (vec!["DELETE block".to_string()], 1));

    let (sent, _, _) = run(&|m| {
        let five = m.remove(4);
        m.insert(1, five);
    });
    assert_eq!(sent, ["DELETE block", "PATCH children"], "Notion can't move a block, so a moved one is removed and added where it went");
    assert!(text(&fake).starts_with("One\n\nFive\n\nTwo, edited"), "{}", text(&fake));

    let (sent, _, _) = run(&|m| m.clear());
    assert!(sent.iter().all(|s| s == "DELETE block") && sent.len() == 5, "{sent:?}");
    assert!(fake.0.lock().expect("w").pages.contains_key(&sub) && client.tree(&page).expect("tree").iter().any(|b| b["type"] == "child_page"), "a sub-page is never removed with the text around it");

    let (base, _) = edited(&client, &page, |_| {});
    assert!(write::plan(&page, &base, &base).is_empty(), "nothing changed, nothing sent");
}

#[test]
fn signatures_ignore_how_text_is_cut_and_ids_made_here_get_notions() {
    let a = json!({ "type": "paragraph", "paragraph": { "rich_text": [{ "type": "text", "plain_text": "ab", "text": { "content": "ab" }, "annotations": { "bold": false, "color": "default" }, "href": null }] } });
    let b = json!({ "type": "paragraph", "paragraph": { "rich_text": [{ "type": "text", "text": { "content": "a" } }, { "type": "text", "text": { "content": "b" } }] } });
    let bold = json!({ "type": "paragraph", "paragraph": { "rich_text": [{ "type": "text", "text": { "content": "ab" }, "annotations": { "bold": true } }] } });
    assert_eq!(write::sig(&a), write::sig(&b));
    assert_ne!(write::sig(&a), write::sig(&bold));
    assert_ne!(write::sig(&a), write::sig(&json!({ "type": "quote", "quote": { "rich_text": a["paragraph"]["rich_text"].clone() } })));

    let (fake, client) = setup();
    let page = fake.0.lock().expect("w").add_page("Notes", json!({ "type": "workspace", "workspace": true }), "One\n");
    let base = client.tree(&page).expect("tree");
    let mut first = paragraph("Lead");
    first["id"] = "new:lead".into();
    let mine = vec![first, base[0].clone()];
    let (_, made) = write::apply(&client, &write::plan(&page, &base, &mine)).expect("apply");
    let now = client.tree(&page).expect("tree");
    assert_eq!(md::to_markdown(&now), "Lead\n\nOne\n", "a block that has to lead is written with what follows it");
    let mut names: BTreeMap<String, String> = made.into_iter().collect();
    write::learn(&mine, &now, &mut names);
    assert_eq!(names["new:lead"], now[0]["id"].as_str().expect("id"));
    let again = write::renamed(&mine, &names);
    assert!(write::plan(&page, &now, &again).is_empty(), "the same edit sent again changes nothing once its blocks are known");
    names.insert("new:gone".into(), "no-such-block".into());
    write::prune(&mut names, &now);
    assert!(!names.contains_key("new:gone"));
    assert_eq!(write::tree_sig(&now), write::tree_sig(&client.tree(&page).expect("tree")));

    fake.0.lock().expect("w").read_only = true;
    let edit = vec![now[0].clone(), paragraph("More")];
    assert_eq!(write::apply(&client, &write::plan(&page, &now[..1], &edit)).expect_err("read only"), Fail::ReadOnly);
}
