//! The map of a real repository as its code moves: real git, the real readers, commits made the way a person makes them
//! outside Threadline. After every step the map must have changed by exactly what the step did, and must be the map a
//! first reading of the same code gives, with the names and places a person chose kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tl_app::{App, Ports};
use tl_core::RepoConfig;
use tl_core::domains::{DomainChangeKind, DomainEdit, DomainsView, RepoKind};
use tl_core::living::{MapChangeKind, ScreenMark};
use tl_core::map::{FeatureMap, Journey};
use tl_core::ports::{Records, EventStore, FeatureMaps, Vcs};
use tl_store::SqliteEventStore;
use tl_testkit::{FakeCaptures, FakeChecks, FakeDesigns, FakeProject, FakeSystems, FakeTerminals, FixedClock, MemoryConfig, MemorySpecs, ScriptedAgent, ScriptedPrs, wait_until};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct World {
    dir: PathBuf,
    app: App,
    store: Arc<SqliteEventStore>,
    records: Arc<dyn Records>,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
        let _ = fs::remove_dir_all(data_of(&self.dir));
    }
}

fn open(dir: &std::path::Path, records: Arc<dyn Records>) -> (App, Arc<SqliteEventStore>) {
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(ScriptedAgent { script: Vec::new(), prompts: Arc::new(Mutex::new(Vec::new())) })];
    let clock: Arc<dyn tl_core::ports::Clock> = Arc::new(FixedClock::default());
    let store = Arc::new(SqliteEventStore::in_memory().expect("store"));
    let ports = Ports {
        records: records.clone(),
        capture: Arc::new(tl_testkit::MemoryCapture::default()),
        providers: Arc::new(Vec::new),
        computer: Arc::new(tl_testkit::MemoryComputerPrefs::default()),
        probes: Arc::new(tl_testkit::FakeProbes::default()),
        agent_env: Vec::new(),
        store: store.clone(),
        specs: Arc::new(MemorySpecs::default()),
        vcs: Arc::new(tl_git::GitCli),
        clock: clock.clone(),
        usage: Arc::new(tl_app::usage::UsageBook::new(agents.clone(), clock)),
        agents: agents.into(),
        checks: Arc::new(FakeChecks { ok: true }),
        prs: Arc::new(ScriptedPrs::default()),
        project: Arc::new(FakeProject::default()),
        config: Arc::new(MemoryConfig(Mutex::new(Some(RepoConfig { docs_drafts: Some(false), checks: Some("sh e2e/run.sh".into()), ..RepoConfig::default() })))),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: Arc::new(tl_checks::ShellProcesses::default()),
        issues: Arc::new(tl_testkit::FakeTrackers),
        maps: Arc::new(tl_project::LocalMaps::new(records.clone())),
        runs: Arc::new(tl_project::LocalRuns),
        deployer: Arc::new(tl_testkit::FakeDeployer::default()),
        releases: Arc::new(tl_testkit::MemoryReleases::default()),
        browser: Arc::new(tl_testkit::FakeBrowser::default()),
        vault: Arc::new(tl_testkit::FakeVault::default()),
        redactor: Arc::new(tl_core::Redactor::default()),
        docs: Arc::new(tl_project::LocalDocs::new(records)),
        files: Arc::new(tl_project::LocalFiles::default()),
        passages: Arc::new(tl_core::ports::NoPassages),
        terminals: Arc::new(FakeTerminals::default()),
    };
    (App::new(dir, ports, Arc::new(|_: &tl_core::Event| {})).expect("app"), store)
}

/// Where the record goes when it is kept on this Mac.
fn data_of(dir: &std::path::Path) -> PathBuf {
    dir.with_extension("data")
}

impl World {
    fn new(files: &[(&str, &str)]) -> Self {
        Self::with(files, false)
    }

    /// The same with the record kept on this Mac: nothing of Threadline's in the repository, one map for every branch.
    fn private(files: &[(&str, &str)]) -> Self {
        Self::with(files, true)
    }

    fn maps(&self) -> tl_project::LocalMaps {
        tl_project::LocalMaps::new(self.records.clone())
    }

    fn with(files: &[(&str, &str)], private: bool) -> Self {
        tl_core::i18n::set_korean(false);
        let dir = std::env::temp_dir().join(format!("tl-follows-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        let dir = dir.canonicalize().expect("folder");
        assert!(Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&dir).status().expect("git runs").success());
        let records: Arc<dyn Records> = if private { Arc::new(tl_store::LocalRecords::new(&data_of(&dir))) } else { tl_core::ports::in_repo() };
        if private {
            records.set_mode(&dir, tl_core::record::RecordMode::Private).expect("kept here");
        }
        let (app, store) = open(&dir, records.clone());
        let w = Self { dir, app, store, records };
        w.git(&["config", "user.email", "dev@example.com"]);
        w.git(&["config", "user.name", "Dev"]);
        for (path, text) in files {
            w.write(path, text);
        }
        w.commit("Start");
        w.follow();
        w
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git").args(args).current_dir(&self.dir).output().expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn write(&self, path: &str, text: &str) {
        let at = self.dir.join(path);
        fs::create_dir_all(at.parent().expect("a folder")).expect("folder");
        fs::write(at, text).expect("file");
    }

    fn edit(&self, path: &str, from: &str, to: &str) {
        let text = fs::read_to_string(self.dir.join(path)).expect("file");
        assert!(text.contains(from), "{path} has no {from}");
        self.write(path, &text.replace(from, to));
    }

    fn rename(&self, from: &str, to: &str) {
        fs::create_dir_all(self.dir.join(to).parent().expect("a folder")).expect("folder");
        self.git(&["mv", from, to]);
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--no-verify", "-m", message]);
    }

    /// Looks the way the app does, again and again, until the map stands at the commit checked out and nothing is read.
    fn follow(&self) {
        self.app.follow_code().expect("follows");
        wait_until("the map to stand at the commit checked out", || {
            self.app.follow_domains();
            let head = tl_git::GitCli.head(&self.dir).ok();
            !self.app.reading_domains() && self.store.domain_scan().expect("reads").is_some_and(|s| s.head == head) && self.store.domain_living().expect("reads").head == head
        });
        self.app.follow_code().expect("follows");
    }

    fn view(&self) -> DomainsView {
        self.app.domains_view().expect("the domains")
    }

    /// `METHOD /path @ domain`, `table name @ domain`.
    fn held(&self) -> BTreeSet<String> {
        let found = self.app.domain_details().expect("read");
        found.details.iter().flat_map(|d| d.endpoints.iter().map(|e| format!("{} @ {}", e.key(), d.id)).chain(d.tables.iter().map(|t| format!("table {} @ {}", t.name, d.id))).collect::<Vec<_>>()).collect()
    }

    fn map(&self) -> FeatureMap {
        self.maps().read(&self.dir).expect("reads").unwrap_or_default()
    }

    /// route → files
    fn screens(&self) -> BTreeMap<String, Vec<String>> {
        self.map().areas.iter().flat_map(|a| &a.screens).map(|s| (s.route.clone(), s.files.clone())).collect()
    }

    /// What changed between `before` and now, `+` for what came and `-` for what went.
    fn since(&self, before: &BTreeSet<String>) -> Vec<String> {
        let now = self.held();
        now.difference(before).map(|x| format!("+ {x}")).chain(before.difference(&now).map(|x| format!("- {x}"))).collect()
    }

    /// The newest update as the note lists it.
    fn noted(&self) -> Vec<String> {
        let changes = self.view().updates.first().map(|u| u.changes.clone()).unwrap_or_default();
        let mut out: Vec<String> = changes.iter().map(|c| format!("{} {} @ {}", match c.kind { DomainChangeKind::Added => "+", DomainChangeKind::Removed => "-", DomainChangeKind::Changed => "~" }, c.label, c.domain)).collect();
        out.sort();
        out
    }

    /// The map someone gets who opens the same commit for the first time, with the saved names and places.
    fn check_against_a_first_reading(&self) {
        let maps = self.maps();
        let scan = maps.scan_domains(&self.dir, &tl_core::ScanScope::default());
        let saved = maps.read_domains(&self.dir).expect("reads");
        let fresh = tl_core::domains::assemble(saved.as_ref(), &scan);
        let followed = self.app.domain_details().expect("read");
        assert_eq!(*followed, fresh);
        assert_eq!(saved.unwrap_or_default(), fresh.map, "the saved map is the one shown");
        let view = self.view();
        let cards: Vec<_> = view.areas.iter().flat_map(|a| &a.domains).collect();
        assert_eq!(view.endpoints, cards.iter().map(|c| c.endpoints).sum::<u32>());
        assert_eq!(view.tables, cards.iter().map(|c| c.tables).sum::<u32>());
        for c in cards {
            let page = self.app.domain_page(&c.id, "", None, 0).expect("opens");
            assert_eq!((page.endpoints.total, page.tables.len() as u32, page.jobs.len() as u32, page.docs.len() as u32), (c.endpoints, c.tables, c.jobs, c.docs), "{}", c.name);
            assert_eq!((page.card.commits, page.card.fresh), (c.commits, c.fresh), "{}", c.name);
        }
        for d in &followed.details {
            for e in &d.endpoints {
                let opened = self.app.endpoint_detail(&e.method, &e.path, Some(&d.id), Some(&e.file)).expect("opens");
                assert_eq!((opened.domain.as_str(), &opened.endpoint), (d.id.as_str(), e), "what the palette lists is what opens");
            }
        }
        assert_eq!(self.git(&["status", "--porcelain"]), "", "following leaves nothing uncommitted");
    }
}

const BACKEND: &[(&str, &str)] = &[
    ("requirements.txt", "fastapi\nsqlalchemy\n"),
    ("app/__init__.py", ""),
    ("app/main.py", "from fastapi import FastAPI\n\nfrom app.customers.router import router as customers\nfrom app.orders.router import router as orders\n\napp = FastAPI()\napp.include_router(orders, prefix=\"/orders\")\napp.include_router(customers, prefix=\"/customers\")\n"),
    ("app/orders/router.py", "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"\")\ndef list_orders():\n    \"\"\"주문 목록.\"\"\"\n    return []\n\n\n@router.get(\"/{order_id}\")\ndef read_order(order_id: int):\n    return {}\n"),
    ("app/orders/models.py", "from sqlalchemy import Column, Integer\nfrom app.db import Base\n\n\nclass Order(Base):\n    __tablename__ = \"orders\"\n    id = Column(Integer, primary_key=True)\n"),
    ("app/customers/router.py", "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"\")\ndef list_customers():\n    return []\n"),
    ("app/db.py", "class Base: ...\n"),
    ("docs/orders.md", "# Orders\n\n`GET /orders/{order_id}` reads one order.\n"),
];

#[test]
fn the_domain_map_changes_by_exactly_what_each_commit_did() {
    let w = World::new(BACKEND);
    assert_eq!(w.view().kind, RepoKind::Backend);
    w.check_against_a_first_reading();

    // A person names and places a domain; it has to survive everything below.
    w.app.edit_domains(&DomainEdit::Rename { domain: "customers".into(), name: "고객 (VIP 포함)".into() }).expect("renames");
    w.app.edit_domains(&DomainEdit::Move { domain: "customers".into(), area: "사람".into() }).expect("moves");
    let kept = |w: &World| {
        let view = w.view();
        let c = view.areas.iter().flat_map(|a| &a.domains).find(|d| d.id == "customers").expect("customers").clone();
        assert_eq!((c.name.as_str(), c.area.as_str(), c.locked), ("고객 (VIP 포함)", "사람", true));
    };
    w.follow();
    kept(&w);

    let step = |what: &str, change: &dyn Fn(&World), expected: &[&str]| {
        let before = w.held();
        change(&w);
        w.commit(what);
        w.follow();
        assert_eq!(w.since(&before), expected, "{what}");
        let noted = w.noted();
        // A domain that came or went is one line, not one for each thing in it.
        let whole = |line: &&&str| line.ends_with("@ refunds");
        let mut lines: Vec<String> = expected.iter().filter(|l| !whole(l)).map(|l| l.to_string()).collect();
        lines.extend(expected.iter().find(whole).map(|l| format!("{} Refunds @ refunds", &l[..1])));
        lines.sort();
        assert_eq!(noted, lines, "{what}: what the note says");
        assert!(w.view().updates[0].causes.iter().any(|c| c.title == what), "{what}: named as the cause");
        kept(&w);
        w.check_against_a_first_reading();
    };

    step("Add refunds", &|w| w.edit("app/orders/router.py", "@router.get(\"/{order_id}\")", "@router.post(\"/{order_id}/refund\")\ndef refund(order_id: int): ...\n\n\n@router.get(\"/{order_id}\")"), &["+ POST /orders/{order_id}/refund @ orders"]);
    step("Rename the refund path", &|w| w.edit("app/orders/router.py", "/refund\"", "/refunds\""), &["+ POST /orders/{order_id}/refunds @ orders", "- POST /orders/{order_id}/refund @ orders"]);
    step("Move customers' prefix", &|w| w.edit("app/main.py", "\"/customers\"", "\"/v2/customers\""), &["+ GET /v2/customers @ customers", "- GET /customers @ customers"]);
    step(
        "환불을 따로 뺌",
        &|w| {
            w.edit("app/orders/router.py", "@router.post(\"/{order_id}/refunds\")\ndef refund(order_id: int): ...\n\n\n", "");
            w.write("app/refunds/환불_router.py", "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.post(\"/orders/{order_id}/refunds\")\ndef refund(order_id: int): ...\n");
            w.write("app/refunds/router.py", "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"/refunds\")\ndef list_refunds(): ...\n");
            w.edit("app/main.py", "app = FastAPI()\n", "from app.refunds.환불_router import router as refund_actions\nfrom app.refunds.router import router as refunds\n\napp = FastAPI()\napp.include_router(refunds)\napp.include_router(refund_actions)\n");
        },
        &["+ GET /refunds @ refunds", "+ POST /orders/{order_id}/refunds @ refunds", "- POST /orders/{order_id}/refunds @ orders"],
    );
    step("Drop one order", &|w| w.edit("app/orders/router.py", "@router.get(\"/{order_id}\")\ndef read_order(order_id: int):\n    return {}\n", ""), &["- GET /orders/{order_id} @ orders"]);
    step("Unmount refunds", &|w| { w.edit("app/main.py", "app.include_router(refunds)\napp.include_router(refund_actions)\n", ""); }, &["- GET /refunds @ refunds", "- POST /orders/{order_id}/refunds @ refunds"]);
}

#[test]
fn a_moved_file_and_an_edit_inside_a_handler_change_no_endpoint() {
    let w = World::new(BACKEND);
    let (before, updates) = (w.held(), w.view().updates.len());
    w.edit("app/orders/router.py", "return []", "return [1]  # 임시");
    w.commit("Return one order");
    w.follow();
    w.rename("app/orders/router.py", "app/orders/http.py");
    w.edit("app/main.py", "app.orders.router", "app.orders.http");
    w.commit("Rename the file");
    w.follow();
    assert_eq!(w.since(&before), Vec::<String>::new());
    assert_eq!(w.view().updates.len(), updates, "nothing to review");
    let e = w.app.endpoint_detail("GET", "/orders", None, None).expect("opens").endpoint;
    assert_eq!(e.file, "app/orders/http.py", "and it opens where it is now");
    assert!(w.app.endpoint_detail("GET", "/orders/{id}", None, None).expect("opens").docs.iter().any(|d| d.path == "docs/orders.md"), "its doc still points at it");
    w.check_against_a_first_reading();
}

#[test]
fn two_services_that_answer_the_same_path_each_open_their_own() {
    let service = |file: &str| format!("from fastapi import FastAPI\n\napp = FastAPI()\n\n\n@app.get(\"/status\")\ndef {file}_status(): ...\n\n\n@app.get(\"/items/{{{file}_id}}\")\ndef {file}_item(): ...\n");
    let (billing, stock) = (service("billing"), service("stock"));
    let w = World::new(&[("requirements.txt", "fastapi\n"), ("services/billing/app/main.py", &billing), ("services/stock/app/main.py", &stock), ("services/billing/app/invoices/router.py", "x = 1\n"), ("services/stock/app/shelves/router.py", "x = 1\n")]);
    assert_eq!(w.view().endpoints, 4, "{:?}", w.held());
    w.check_against_a_first_reading();
}

#[test]
fn looking_again_at_code_that_did_not_move_writes_nothing() {
    let w = World::new(BACKEND);
    let (head, held, view) = (w.git(&["rev-parse", "HEAD"]), w.held(), w.view());
    for _ in 0..3 {
        w.follow();
        w.app.rescan_domains().expect("reads again");
        w.follow();
    }
    w.write("docs/orders.md", "# Orders\n\nOnly words changed.\n");
    w.commit("Words");
    let words = w.git(&["rev-parse", "HEAD"]);
    w.follow();
    assert_eq!((w.held(), w.view().updates.len()), (held, view.updates.len()));
    assert_eq!(w.git(&["rev-parse", "HEAD~1"]), head, "no commit of Threadline's between");
    assert!(w.git(&["log", "--format=%s", &format!("{words}..HEAD")]).lines().all(|s| !s.contains("domain map")), "and no domain map commit after");
}

#[test]
fn another_branch_shows_its_own_map_and_coming_back_restores_this_one() {
    let w = World::new(BACKEND);
    let main = w.held();
    w.git(&["checkout", "-q", "-b", "carts"]);
    w.write("app/carts/router.py", "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"/carts\")\ndef carts(): ...\n");
    w.edit("app/main.py", "app = FastAPI()\n", "from app.carts.router import router as carts\n\napp = FastAPI()\napp.include_router(carts)\n");
    w.commit("Carts");
    w.follow();
    assert_eq!(w.since(&main), ["+ GET /carts @ carts"]);
    w.check_against_a_first_reading();
    w.git(&["checkout", "-q", "main"]);
    w.edit("app/customers/router.py", "list_customers", "all_customers");
    w.commit("Meanwhile on main");
    w.follow();
    assert_eq!(w.since(&main), Vec::<String>::new());
    w.check_against_a_first_reading();
    let updates = w.view().updates.len();
    w.git(&["merge", "-q", "--no-edit", "-X", "theirs", "carts"]);
    w.follow();
    assert_eq!(w.since(&main), ["+ GET /carts @ carts"]);
    assert_eq!(w.view().updates.len(), updates + 1);
    w.check_against_a_first_reading();
}

const SCREENS: &[(&str, &str)] = &[
    ("package.json", "{ \"name\": \"web\", \"dependencies\": { \"next\": \"15\", \"react\": \"19\" } }"),
    ("app/page.tsx", "export default function Home() { return <h1>홈</h1>; }\n"),
    ("app/orders/page.tsx", "export default function Orders() { return <ul>주문</ul>; }\n"),
    ("app/orders/[id]/page.tsx", "export default function Order() { return <p />; }\n"),
    ("app/help/page.tsx", "export default function Help() { return <p>도움말</p>; }\n"),
];

fn kinds(w: &World) -> Vec<(MapChangeKind, String)> {
    let view = w.app.feature_map().expect("map");
    view.living.updates.first().map(|u| u.changes.iter().map(|c| (c.kind, c.route.clone())).collect()).unwrap_or_default()
}

fn marks(w: &World) -> BTreeMap<String, (Option<ScreenMark>, usize)> {
    let view = w.app.feature_map().expect("map");
    view.screens.iter().map(|s| (s.id.clone(), (s.mark, s.out_of_date.len()))).collect()
}

#[test]
fn the_screen_map_changes_by_exactly_what_each_commit_did() {
    let w = World::new(SCREENS);
    assert_eq!(w.screens().keys().collect::<Vec<_>>(), ["/", "/help", "/orders", "/orders/[id]"], "the first look drafts the map");

    // A person names a screen, writes a journey for it and puts it elsewhere.
    let mut map = w.map();
    let mut help = None;
    for a in map.areas.iter_mut() {
        if let Some(i) = a.screens.iter().position(|s| s.route == "/help") {
            help = Some(a.screens.remove(i));
        }
    }
    let mut help = help.expect("help");
    help.name = "도움말 센터".into();
    help.locked = true;
    help.journeys = vec![Journey { name: "답을 찾는다".into(), steps: vec!["검색한다".into()], command: Some("node e2e.mjs help".into()), ..Journey::default() }];
    map.areas.push(tl_core::map::MapArea { name: "고객 지원".into(), screens: vec![help] });
    map.areas.retain(|a| !a.screens.is_empty());
    w.app.save_map(&map).expect("saves");
    w.commit("Name the help screen");
    w.follow();
    let kept = |w: &World| {
        let map = w.map();
        let (area, help) = map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a, s))).find(|(_, s)| s.route == "/help").expect("help");
        assert_eq!((area.name.as_str(), help.name.as_str(), help.journeys[0].steps.len()), ("고객 지원", "도움말 센터", 1));
    };
    kept(&w);

    w.write("app/orders/new/page.tsx", "export default function NewOrder() { return <form />; }\n");
    w.commit("New order");
    w.follow();
    assert_eq!(kinds(&w), [(MapChangeKind::Added, "/orders/new".to_string())]);
    assert_eq!(marks(&w)["orders-new"].0, Some(ScreenMark::New));
    let map = w.map();
    assert!(map.areas.iter().find(|a| a.screens.iter().any(|s| s.route == "/orders")).expect("area").screens.iter().any(|s| s.route == "/orders/new"), "beside the other order screens");

    w.edit("app/orders/page.tsx", "주문", "주문 목록");
    w.commit("Say it is a list");
    w.follow();
    assert_eq!(kinds(&w), [(MapChangeKind::OutOfDate, "/orders".to_string())], "and no other screen");

    w.rename("app/help/page.tsx", "app/(support)/help/page.tsx");
    w.commit("Group support");
    w.follow();
    assert_eq!(w.screens()["/help"], ["app/(support)/help/page.tsx"], "a screen follows its file");
    assert_eq!(kinds(&w), [(MapChangeKind::OutOfDate, "/help".to_string())]);
    kept(&w);
    w.edit("app/(support)/help/page.tsx", "도움말", "자주 묻는 질문");
    w.commit("Reword help");
    w.follow();
    assert_eq!(marks(&w)["help"].1, 2, "a change to the moved file still marks it");

    w.rename("app/orders/new/page.tsx", "app/orders/create/page.tsx");
    w.commit("Create, not new");
    w.follow();
    assert_eq!(kinds(&w), [(MapChangeKind::Added, "/orders/create".to_string()), (MapChangeKind::Removed, "/orders/new".to_string())]);

    w.rename("app/orders/create/page.tsx", "app/orders/new/page.tsx");
    w.commit("New after all");
    w.follow();
    assert_ne!(marks(&w)["orders-new"].0, Some(ScreenMark::Removed), "a route that came back is not gone");
    assert_eq!(marks(&w)["orders-create"].0, Some(ScreenMark::Removed));
    kept(&w);
    assert_eq!(w.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_screen_whose_file_has_a_korean_name_goes_out_of_date() {
    let w = World::new(&[
        ("package.json", "{ \"name\": \"web\", \"dependencies\": { \"vue\": \"3\", \"vue-router\": \"4\" } }"),
        ("src/router.js", "import { createRouter } from 'vue-router';\nimport Stock from './views/재고.vue';\nimport Home from './views/Home.vue';\nexport default createRouter({ routes: [{ path: '/', component: Home }, { path: '/stock', component: Stock }] });\n"),
        ("src/views/재고.vue", "<template><ul /></template>\n"),
        ("src/views/Home.vue", "<template><main /></template>\n"),
    ]);
    assert_eq!(w.screens()["/stock"], ["src/views/재고.vue"]);
    w.edit("src/views/재고.vue", "<ul />", "<ol />");
    w.commit("재고 화면을 번호 목록으로");
    w.follow();
    assert_eq!(kinds(&w), [(MapChangeKind::OutOfDate, "/stock".to_string())]);
}

#[test]
fn a_screen_that_arrives_with_rewritten_history_joins_the_map() {
    let w = World::new(SCREENS);
    w.write("app/about/page.tsx", "export default function About() { return <p />; }\n");
    w.git(&["reset", "-q", "--soft", "HEAD~1"]);
    w.commit("Start, amended with an about page");
    w.follow();
    assert!(w.screens().contains_key("/about"), "{:?}", w.screens().keys());
    assert!(marks(&w).values().all(|(m, _)| *m != Some(ScreenMark::Removed)));

    // A branch without some screens isn't told they are gone, and they are all there on the way back.
    let here = w.screens();
    w.git(&["checkout", "-q", "--orphan", "old"]);
    w.git(&["rm", "-rqf", "app/orders", "app/about"]);
    w.commit("An older app");
    w.follow();
    assert!(marks(&w).values().all(|(m, _)| *m != Some(ScreenMark::Removed)));
    w.git(&["checkout", "-q", "main"]);
    w.follow();
    assert_eq!(w.screens(), here);
    assert!(marks(&w).values().all(|(m, _)| *m != Some(ScreenMark::Removed)));
}

/// Stands in for an end-to-end runner: opens the page's file and looks for what the journey presses.
const RUNNER: &str = r#"#!/bin/sh
case "$THREADLINE_SCREEN" in
  home) page=index.html; press="장바구니" ;;
  cart) page=cart.html; press="결제하기" ;;
esac
out="$THREADLINE_RUN_DIR/manifest.json"
open='{"journey":"pays","name":"Open '$page'","status":"pass"}'
if grep -q "<button>$press</button>" "$page"; then
  echo '{"steps":['$open',{"journey":"pays","name":"Press '$press'","status":"pass"}]}' > "$out"
else
  echo '{"steps":['$open',{"journey":"pays","name":"Press '$press'","status":"fail","detail":"No '$press' button on '$page'"}]}' > "$out"
  echo "1 of 2 steps failed"
  exit 1
fi
"#;

fn ran(w: &World, screen: &str) -> tl_core::MapRun {
    w.app.run_screen(screen).expect("runs");
    let newest = || w.app.screen_runs(screen, None).expect("runs").into_iter().next().expect("a run");
    wait_until("the run to end", || !newest().running());
    newest()
}

fn health(w: &World, screen: &str) -> tl_core::map::Health {
    w.app.feature_map().expect("map").screens.iter().find(|s| s.id == screen).expect("screen").health
}

#[test]
fn drafted_journeys_run_and_a_broken_screen_fails_its_own_at_the_step_that_broke() {
    use tl_core::map::Health;
    let w = World::new(&[
        ("index.html", "<h1>가게</h1><button>장바구니</button>\n"),
        ("cart.html", "<h1>장바구니</h1><button>결제하기</button>\n"),
        ("help.html", "<h1>도움말</h1>\n"),
        ("e2e/cart.spec.js", "test('손님이 결제한다', async ({ page }) => { await page.goto('/cart.html'); });\n"),
        ("index.test.js", "test(\"opens the cart\", async ({ page }) => { await page.goto('/index.html'); });\n"),
        ("e2e/run.sh", RUNNER),
    ]);
    let map = w.map();
    let journeys = |id: &str| map.areas.iter().flat_map(|a| &a.screens).find(|s| s.id == id).map(|s| s.journeys.iter().map(|j| (j.name.clone(), j.command.clone())).collect::<Vec<_>>()).unwrap_or_default();
    let command = || Some("sh e2e/run.sh".to_string());
    assert_eq!(journeys("cart"), [("손님이 결제한다".to_string(), command())]);
    assert_eq!(journeys("home"), [("opens the cart".to_string(), command())]);
    assert!(journeys("help").is_empty(), "a screen no test visits gets no journey");
    assert!(w.app.run_screen("help").is_err(), "and nothing to run");

    let (home, cart) = (ran(&w, "home"), ran(&w, "cart"));
    assert!(home.passed() && cart.passed(), "{home:?} {cart:?}");
    assert_eq!((health(&w, "home"), health(&w, "cart")), (Health::Passing, Health::Passing));
    assert_eq!(cart.steps.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Open cart.html", "Press 결제하기"]);

    w.edit("cart.html", "<button>결제하기</button>", "");
    w.commit("Lose the pay button");
    w.follow();
    let broken = ran(&w, "cart");
    assert!(!broken.passed());
    let failed: Vec<(&str, &str)> = broken.steps.iter().filter(|s| s.status == tl_core::evidence::StepStatus::Fail).map(|s| (s.name.as_str(), s.detail.as_str())).collect();
    assert_eq!((failed, broken.exit_code, broken.output.trim()), (vec![("Press 결제하기", "No 결제하기 button on cart.html")], Some(1), "1 of 2 steps failed"));
    w.write("e2e/run.sh", &RUNNER.replace("  exit 1\n", ""));
    let lenient = ran(&w, "cart");
    assert_eq!((lenient.exit_code, lenient.passed()), (Some(0), false), "a failed step fails the run, whatever the command exits with");
    w.write("e2e/run.sh", RUNNER);
    assert!(ran(&w, "home").passed(), "the other screen isn't touched by it");
    assert_eq!((health(&w, "home"), health(&w, "cart")), (Health::Passing, Health::Failing));
    assert_eq!(marks(&w)["cart"].1, 1, "a failing run doesn't clear what changed the screen");

    w.git(&["revert", "--no-edit", "HEAD"]);
    w.follow();
    assert!(ran(&w, "cart").passed());
    assert_eq!((health(&w, "cart"), marks(&w)["cart"].1), (Health::Passing, 0), "a pass after the change does");

    fs::remove_file(w.dir.join("e2e/run.sh")).expect("removes");
    let lost = ran(&w, "cart");
    assert!(!lost.passed() && lost.steps.is_empty());
    assert_eq!(health(&w, "cart"), Health::NoJourney, "a missing journey isn't a broken screen: {}", lost.output);
}

/// Every screen with its name, area, parent, journeys and place, as the person sees the map.
fn whole(w: &World) -> Vec<(String, tl_core::map::MapScreen)> {
    w.map().areas.iter().flat_map(|a| a.screens.iter().map(|s| (a.name.clone(), s.clone()))).collect()
}

fn out_of_date(w: &World) -> Vec<String> {
    marks(w).into_iter().filter(|(_, (_, n))| *n > 0).map(|(id, _)| id).collect()
}

#[test]
fn a_map_kept_on_this_mac_follows_the_branch_and_keeps_what_a_person_did_on_each() {
    let w = World::private(SCREENS);
    let find = |w: &World, route: &str| whole(w).into_iter().find(|(_, s)| s.route == route);
    let edit = |route: &str, change: &dyn Fn(&mut tl_core::map::MapScreen)| {
        let mut map = w.map();
        change(map.areas.iter_mut().flat_map(|a| a.screens.iter_mut()).find(|s| s.route == route).expect("on the map"));
        w.app.save_map(&map).expect("saves");
    };
    edit("/orders", &|s| (s.name, s.locked) = ("주문 (전체)".into(), true));
    let main = whole(&w);

    w.git(&["checkout", "-q", "-b", "gifts"]);
    w.write("app/gifts/page.tsx", "export default function Gifts() { return <ul />; }\n");
    w.write("app/gifts/[id]/page.tsx", "export default function Gift() { return <p />; }\n");
    w.edit("app/orders/page.tsx", "주문", "주문과 선물");
    w.git(&["rm", "-q", "app/help/page.tsx"]);
    w.commit("Gifts");
    w.follow();
    edit("/gifts", &|s| {
        (s.name, s.locked) = ("선물함".into(), true);
        s.journeys = vec![Journey { name: "선물을 고른다".into(), steps: vec!["연다".into()], ..Journey::default() }];
    });
    assert_eq!(find(&w, "/gifts/[id]").and_then(|(_, s)| s.parent), Some("gifts".into()));
    assert_eq!((marks(&w)["help"].0, out_of_date(&w)), (Some(ScreenMark::Removed), vec!["orders".to_string()]));
    w.app.resolve_removed("help", true).expect("off this branch's map");
    let gifts = whole(&w);
    let notes = w.app.feature_map().expect("map").living.updates.len();
    assert_eq!(notes, 1);

    for _ in 0..2 {
        w.git(&["checkout", "-q", "main"]);
        w.follow();
        assert_eq!(whole(&w), main, "main's own screens, names and places, help among them");
        assert!(marks(&w).values().all(|(mark, stale)| *mark != Some(ScreenMark::Removed) && *stale == 0), "{:?}", marks(&w));
        assert!(w.app.feature_map().expect("map").living.updates.is_empty(), "no note about code that isn't here");
        w.git(&["checkout", "-q", "gifts"]);
        w.follow();
        let (now, before): (BTreeMap<_, _>, BTreeMap<_, _>) = (whole(&w).into_iter().map(|(a, s)| (s.id.clone(), (a, s))).collect(), gifts.iter().cloned().map(|(a, s)| (s.id.clone(), (a, s))).collect());
        assert_eq!(now.iter().filter(|(id, _)| *id != "help").collect::<Vec<_>>(), before.iter().collect::<Vec<_>>());
        assert_eq!(w.app.feature_map().expect("map").living.updates.len(), notes, "walking the same commits again is no news");
        assert_eq!(out_of_date(&w), ["orders"]);
    }

    // Merged, it is main's too, with the name it was given on the branch.
    w.git(&["checkout", "-q", "main"]);
    w.follow();
    w.git(&["merge", "-q", "--squash", "gifts"]);
    w.commit("Gifts (#12)");
    w.follow();
    let (_, landed) = find(&w, "/gifts").expect("on main");
    assert_eq!((landed.name.as_str(), landed.journeys.len()), ("선물함", 1));
    assert!(kinds(&w).contains(&(MapChangeKind::Added, "/gifts".to_string())), "{:?}", kinds(&w));
    assert_eq!(w.git(&["status", "--porcelain"]), "", "and nothing of it in the repository");
    assert!(!w.dir.join("threadline").exists());
}

#[test]
fn a_domain_named_on_a_branch_waits_for_it_when_the_record_is_kept_on_this_mac() {
    let w = World::private(BACKEND);
    let named = |w: &World| -> BTreeMap<String, (String, String)> { w.view().areas.iter().flat_map(|a| a.domains.iter().map(move |d| (d.id.clone(), (d.name.clone(), a.name.clone())))).collect() };
    w.app.edit_domains(&DomainEdit::Rename { domain: "customers".into(), name: "고객".into() }).expect("renames");
    let main = named(&w);
    w.git(&["checkout", "-q", "-b", "carts"]);
    w.write("app/carts/router.py", "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"/carts\")\ndef carts(): ...\n");
    w.edit("app/main.py", "app = FastAPI()\n", "from app.carts.router import router as carts\n\napp = FastAPI()\napp.include_router(carts)\n");
    w.commit("Carts");
    w.follow();
    w.app.edit_domains(&DomainEdit::Rename { domain: "carts".into(), name: "장바구니".into() }).expect("renames");
    w.app.edit_domains(&DomainEdit::Move { domain: "carts".into(), area: "구매".into() }).expect("moves");
    let carts = named(&w);
    for _ in 0..2 {
        w.git(&["checkout", "-q", "main"]);
        w.follow();
        assert_eq!(named(&w), main);
        assert!(w.view().updates.is_empty() && w.view().areas.iter().flat_map(|a| &a.domains).all(|d| d.fresh == 0 && d.mark.is_none()), "nothing new here");
        w.check_against_a_first_reading();
        w.git(&["checkout", "-q", "carts"]);
        w.follow();
        assert_eq!(named(&w), carts);
        assert_eq!(w.view().updates.len(), 1, "the note of the branch, once");
        w.check_against_a_first_reading();
    }
}

#[test]
fn a_record_written_before_branches_were_told_apart_opens_as_it_was() {
    let w = World::private(SCREENS);
    let mut map = w.map();
    // A screen left over from another branch, and one written by hand for something the code doesn't show.
    map.areas.push(tl_core::map::MapArea { name: "손으로".into(), screens: vec![tl_core::map::MapScreen { id: "tv".into(), name: "매장 TV".into(), route: "/tv".into(), files: vec!["tv/index.html".into()], ..Default::default() }] });
    w.maps().write(&w.dir, &map).expect("writes");
    let old = serde_json::json!({ "head": w.git(&["rev-parse", "HEAD"]), "routes": ["/", "/help", "/orders", "/orders/[id]"], "updates": [], "stale": {}, "added": [], "removed": [], "repairs": [] });
    w.store.set_map_living(&serde_json::from_value(old).expect("an old record")).expect("saves");
    let before = whole(&w);
    w.follow();
    assert_eq!(whole(&w), before);
    w.git(&["checkout", "-q", "-b", "side"]);
    w.edit("app/page.tsx", "홈", "첫 화면");
    w.commit("Side");
    w.follow();
    w.git(&["checkout", "-q", "main"]);
    w.follow();
    assert_eq!(whole(&w), before, "what no reading ever found in the code is never set aside");
}

#[test]
fn two_files_that_answer_one_path_are_both_on_the_map() {
    let w = World::new(BACKEND);
    let before = w.view().endpoints;
    w.write("app/orders/legacy.py", "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"\")\ndef old_list(): ...\n");
    w.edit("app/main.py", "app = FastAPI()\n", "from app.orders.legacy import router as legacy\n\napp = FastAPI()\napp.include_router(legacy, prefix=\"/orders\")\n");
    w.commit("Keep the old list");
    w.follow();
    assert_eq!((w.view().endpoints, w.noted()), (before + 1, vec!["+ GET /orders @ orders".to_string()]));
    let files: Vec<String> = w.app.search_domains("GET /orders", 10).into_iter().filter(|h| h.path.as_deref() == Some("/orders")).filter_map(|h| h.file).collect();
    assert_eq!(files, ["app/orders/legacy.py", "app/orders/router.py"]);
    w.check_against_a_first_reading();
    w.git(&["rm", "-q", "app/orders/legacy.py"]);
    w.edit("app/main.py", "from app.orders.legacy import router as legacy\n\napp = FastAPI()\napp.include_router(legacy, prefix=\"/orders\")\n", "app = FastAPI()\n");
    w.commit("Drop the old list");
    w.follow();
    assert_eq!((w.view().endpoints, w.noted()), (before, vec!["- GET /orders @ orders".to_string()]));
    w.check_against_a_first_reading();
}
