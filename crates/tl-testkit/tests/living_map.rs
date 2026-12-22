use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_app::session::SendOptions;
use tl_app::{App, Ports};
use tl_core::living::{MapChangeKind, RepairState, ScreenMark};
use tl_core::map::{FeatureMap, Journey, MapArea, MapScreen};
use tl_core::ports::{AgentEvent, CommitFiles};
use tl_core::{RepoConfig, RunScope, ShipMethod};
use tl_store::SqliteEventStore;
use tl_testkit::{FakeCaptures, FakeChecks, FakeDesigns, FakeProcesses, FakeProject, FakeSystems, FakeTerminals, FakeVcs, FixedClock, MemoryConfig, MemoryDocs, MemoryMaps, MemoryRuns, MemorySpecs, Prompts, ScriptedAgent, ScriptedPrs};

struct Parts {
    app: App,
    maps: Arc<MemoryMaps>,
    vcs: Arc<FakeVcs>,
    docs: Arc<MemoryDocs>,
    processes: Arc<FakeProcesses>,
    runs: Arc<MemoryRuns>,
    prompts: Prompts,
    prs: Arc<ScriptedPrs>,
}

fn parts(config: RepoConfig) -> Parts {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Text("Updated the journey.".into()), AgentEvent::Finished { ok: true, summary: Some("Updated the journey.".into()), duration_ms: 10, cost_usd: None }];
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() })];
    let clock: Arc<dyn tl_core::ports::Clock> = Arc::new(FixedClock::default());
    let (maps, vcs, docs) = (Arc::new(MemoryMaps::default()), Arc::new(FakeVcs::default()), Arc::new(MemoryDocs::default()));
    let (processes, runs) = (Arc::new(FakeProcesses::default()), Arc::new(MemoryRuns::default()));
    let prs = Arc::new(ScriptedPrs::default());
    let ports = Ports {
        records: tl_core::ports::in_repo(),
        capture: Arc::new(tl_testkit::MemoryCapture::default()),
        providers: Arc::new(Vec::new),
        computer: Arc::new(tl_testkit::MemoryComputerPrefs::default()),
        probes: Arc::new(tl_testkit::FakeProbes::default()),
        agent_env: Vec::new(),
        store: Arc::new(SqliteEventStore::in_memory().expect("store")),
        specs: Arc::new(MemorySpecs::default()),
        vcs: vcs.clone(),
        clock: clock.clone(),
        usage: Arc::new(tl_app::usage::UsageBook::new(agents.clone(), clock)),
        agents: agents.into(),
        checks: Arc::new(FakeChecks { ok: true }),
        prs: prs.clone(),
        project: Arc::new(FakeProject::default()),
        config: Arc::new(MemoryConfig(Mutex::new(Some(config)))),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: processes.clone(),
        issues: Arc::new(tl_testkit::FakeTrackers),
        maps: maps.clone(),
        runs: runs.clone(),
        deployer: Arc::new(tl_testkit::FakeDeployer::default()),
        releases: Arc::new(tl_testkit::MemoryReleases::default()),
        browser: Arc::new(tl_testkit::FakeBrowser::default()),
        vault: Arc::new(tl_testkit::FakeVault::default()),
        redactor: Arc::new(tl_core::Redactor::default()),
        docs: docs.clone(),
        files: Arc::new(tl_testkit::MemoryFiles::default()),
        passages: Arc::new(tl_core::ports::NoPassages),
        terminals: Arc::new(FakeTerminals::default()),
    };
    let app = App::new(Path::new("/repo"), ports, Arc::new(|_: &tl_core::Event| {})).expect("app");
    Parts { app, maps, vcs, docs, processes, runs, prompts, prs }
}

fn screen(id: &str, route: &str, file: &str) -> MapScreen {
    MapScreen { id: id.into(), name: id.to_uppercase(), route: route.into(), files: vec![file.into()], journeys: vec![Journey { name: format!("{id} works"), steps: vec!["by hand".into()], command: Some("node e2e.mjs".into()), ..Journey::default() }], ..MapScreen::default() }
}

fn shop(screens: Vec<MapScreen>) -> FeatureMap {
    FeatureMap { areas: vec![MapArea { name: "Shop".into(), screens }] }
}

fn commit(id: &str, subject: &str, files: &[&str]) -> CommitFiles {
    CommitFiles { id: id.into(), subject: subject.into(), files: files.iter().map(|f| f.to_string()).collect() }
}

fn moved(p: &Parts, head: &str, log: Vec<CommitFiles>) {
    *p.vcs.head.lock().expect("lock") = Some(head.into());
    *p.vcs.log.lock().expect("lock") = log;
}

fn finish(p: &Parts, manifest: &str, code: i32) -> String {
    let (key, _, _) = p.processes.started.lock().expect("lock").last().cloned().expect("started");
    let env = p.processes.envs.lock().expect("lock").last().cloned().expect("env");
    let dir = env.iter().find(|e| e.0 == "THREADLINE_RUN_DIR").map(|e| e.1.clone()).expect("run dir");
    let id = dir.rsplit('/').next().expect("id").to_string();
    p.runs.files.lock().expect("lock").push(((id.clone(), "manifest.json".into()), manifest.into()));
    p.processes.finished.lock().expect("lock").push((key, code));
    id
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..250 {
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}");
}

const FAILED: &str = r#"{"steps":[{"journey":"cart works","name":"Press Checkout","status":"fail","detail":"No Checkout button"}]}"#;
const PASSED: &str = r#"{"steps":[{"journey":"cart works","name":"Press Pay","status":"pass"}]}"#;

#[test]
fn a_checkout_behind_its_remote_is_reported_and_updated_only_when_clean() {
    let p = parts(RepoConfig::default());
    let fine = p.app.checkout_status().expect("status");
    assert_eq!((fine.branch.as_deref(), fine.against.as_deref(), fine.behind), (Some("main"), Some("origin/main"), 0));
    p.vcs.behind.store(20, std::sync::atomic::Ordering::SeqCst);
    p.vcs.dirty.store(true, std::sync::atomic::Ordering::SeqCst);
    let stale = p.app.checkout_status().expect("status");
    assert_eq!((stale.behind, stale.dirty), (20, true));
    assert!(p.app.update_checkout().is_err(), "a dirty tree is never touched");
    assert!(p.vcs.updates.lock().expect("lock").is_empty());
    p.vcs.dirty.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(p.app.update_checkout().expect("updates").behind, 0);
    assert_eq!(*p.vcs.updates.lock().expect("lock"), vec!["origin/main fast-forward".to_string()]);
    assert_eq!(p.vcs.fetches.lock().expect("lock").len(), 1, "one quiet fetch a minute is enough");
}

#[test]
fn before_runs_a_clean_checkout_catches_up_by_itself_only_with_the_setting_on() {
    tl_core::i18n::set_korean(false);
    let p = parts(RepoConfig::default());
    p.vcs.behind.store(3, std::sync::atomic::Ordering::SeqCst);
    p.app.set_ready_settings(tl_core::ready::ReadySettings { fix_without_asking: false, install_without_asking: false }).expect("saves");
    assert_eq!(p.app.catch_up_checkout().expect("checks").behind, 3, "asks with the setting off");
    assert!(p.vcs.updates.lock().expect("lock").is_empty());

    p.app.set_ready_settings(tl_core::ready::ReadySettings::default()).expect("saves");
    p.vcs.dirty.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(p.app.catch_up_checkout().expect("checks").behind, 3, "uncommitted changes are never touched");
    assert!(p.vcs.updates.lock().expect("lock").is_empty());

    p.vcs.dirty.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(p.app.catch_up_checkout().expect("updates").behind, 0);
    assert_eq!(*p.vcs.updates.lock().expect("lock"), vec!["origin/main fast-forward".to_string()]);
    let fixed = p.app.queue_view().fixed;
    assert_eq!((fixed[0].fix.as_str(), fixed[0].item.as_str(), fixed[0].auto), ("Updated to latest", "The code was 3 commits behind origin/main", true));
}

#[test]
fn a_run_and_run_all_keep_the_commit_they_tested() {
    let p = parts(RepoConfig::default());
    *p.vcs.head.lock().expect("lock") = Some("4e6671ca23f2b14d00696b386a42f48b59cce456".into());
    p.vcs.commits.lock().expect("lock").push("Merge pull request #215 from me/feat/214-category-keywords".into());
    p.maps.0.lock().expect("lock").replace(shop(vec![screen("cart", "/cart", "src/cart.js")]));
    p.app.run_screen("cart").expect("runs");
    let run = p.app.screen_runs("cart", None).expect("runs").into_iter().next().expect("run");
    let tested = run.tested.expect("tested");
    assert_eq!((tested.short(), tested.title.as_str(), tested.dirty), ("4e6671c", "#215 214-category-keywords", false));
    finish(&p, PASSED, 0);
    wait_until("the run to end", || p.app.queue_view().current.is_none());
    let batch = p.app.run_all(RunScope::All).expect("runs all").batch.expect("batch");
    assert_eq!(batch.tested.map(|t| t.commit), Some("4e6671ca23f2b14d00696b386a42f48b59cce456".to_string()));
}

#[test]
fn a_screen_whose_journey_file_is_missing_shows_no_journey_and_run_all_skips_it() {
    let p = parts(RepoConfig::default());
    p.maps.0.lock().expect("lock").replace(shop(vec![screen("extra", "/extra", "src/extra.js")]));
    p.app.run_all(RunScope::All).expect("starts");
    wait_until("the run to start", || !p.processes.started.lock().expect("lock").is_empty());
    let (key, _, _) = p.processes.started.lock().expect("lock").last().cloned().expect("started");
    p.processes.outputs.lock().expect("lock").push((key.clone(), "Error: Cannot find module '/repo/e2e.mjs'\n".into()));
    p.processes.finished.lock().expect("lock").push((key, 1));
    wait_until("Run all to end", || p.app.queue_view().batch.is_some_and(|b| b.finished_ms.is_some()));
    let batch = p.app.queue_view().batch.expect("batch");
    assert_eq!(batch.items[0].outcome, Some(tl_core::BatchOutcome::Skipped));
    assert_eq!(p.app.feature_map().expect("map").screens[0].health, tl_core::map::Health::NoJourney);
    assert!(p.app.run_all(RunScope::Failing).is_err(), "a missing journey isn't a failing screen");
}

#[test]
fn the_map_follows_commits_without_losing_hand_written_journeys_and_can_undo() {
    let p = parts(RepoConfig::default());
    let saved = shop(vec![screen("home", "/", "index.html"), screen("help", "/help", "help.html"), screen("cart", "/cart", "src/cart.js")]);
    p.maps.0.lock().expect("lock").replace(saved.clone());
    *p.maps.1.lock().expect("lock") = Some(saved.clone());
    let first = p.app.follow_code().expect("follows");
    assert!(first.follows && first.updates.is_empty(), "the first look only takes note of where the code is");

    *p.maps.1.lock().expect("lock") = Some(shop(vec![screen("home", "/", "index.html"), screen("cart", "/cart", "src/cart.js"), screen("about", "/about", "about.html")]));
    moved(&p, "beef", vec![commit("a1b2c3d", "FEAT-3: Coupons", &["src/cart.js"]), commit("e4f5a6b", "Add about", &["about.html"])]);
    let life = p.app.follow_code().expect("follows");
    let update = life.updates.first().expect("an update");
    let kinds: Vec<(MapChangeKind, &str)> = update.changes.iter().map(|c| (c.kind, c.screen.as_str())).collect();
    assert_eq!(kinds, vec![(MapChangeKind::Added, "about"), (MapChangeKind::Removed, "help"), (MapChangeKind::OutOfDate, "cart")]);
    assert_eq!(update.causes.len(), 2);
    assert!(p.app.follow_code().expect("again").updates.len() == 1, "nothing moved since");

    let view = p.app.feature_map().expect("map");
    let ids: Vec<&str> = view.map.areas[0].screens.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, vec!["home", "help", "cart", "about"]);
    assert_eq!(view.map.areas[0].screens[0].journeys[0].steps, vec!["by hand"], "hand-written journeys stay");
    let of = |id: &str| view.screens.iter().find(|s| s.id == id).expect("screen").clone();
    assert_eq!(of("about").mark, Some(ScreenMark::New));
    assert_eq!(of("help").mark, Some(ScreenMark::Removed));
    let cart = of("cart");
    assert_eq!(cart.out_of_date.iter().map(|c| (c.commit.as_deref(), c.feature.as_ref().map(|f| f.to_string()))).collect::<Vec<_>>(), vec![(Some("a1b2c3d"), Some("FEAT-3".to_string()))]);
    let log = p.docs.files.lock().expect("lock").get("threadline/map-changelog.md").cloned().expect("changelog");
    assert!(log.starts_with("# Map changelog") && log.contains("New screen: ABOUT (`/about`)") && log.contains("Route gone: HELP"), "{log}");

    let undone = p.app.undo_map_update(update.id).expect("undoes");
    assert!(undone.map.areas[0].screens.iter().all(|s| s.id != "about"), "the new screen leaves");
    assert!(undone.screens.iter().all(|s| s.mark.is_none() && s.out_of_date.is_empty()));
    assert!(undone.living.updates.is_empty());
    assert!(p.app.undo_map_update(update.id).is_err());
    assert!(p.docs.files.lock().expect("lock")["threadline/map-changelog.md"].contains("Undone"));
}

#[test]
fn a_map_update_commits_the_docs_index_with_its_changelog_already_in_it() {
    let p = parts(RepoConfig::default());
    p.docs.files.lock().expect("lock").insert("README.md".into(), "# Shop\n\nA tiny shop.\n".into());
    let saved = shop(vec![screen("home", "/", "index.html")]);
    p.maps.0.lock().expect("lock").replace(saved.clone());
    *p.maps.1.lock().expect("lock") = Some(saved);
    p.app.follow_code().expect("follows");
    p.app.docs_view().expect("docs");
    let indexed = |docs: &MemoryDocs| docs.index.lock().expect("lock").as_ref().map(|i| i.docs.iter().map(|d| d.path.clone()).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!(indexed(&p.docs), vec!["README.md"], "the index is kept before the map moves");

    let (docs, at_commit) = (p.docs.clone(), Arc::new(Mutex::new(Vec::new())));
    let seen = at_commit.clone();
    *p.vcs.on_commit_paths.lock().expect("lock") = Some(Box::new(move || *seen.lock().expect("lock") = indexed(&docs)));
    *p.maps.1.lock().expect("lock") = Some(shop(vec![screen("home", "/", "index.html"), screen("about", "/about", "about.html")]));
    moved(&p, "beef", vec![commit("e4f5a6b", "Add about", &["about.html"])]);
    p.app.follow_code().expect("follows");
    assert_eq!(p.vcs.path_commits.lock().expect("lock").last().map(String::as_str), Some("Update the map: threadline/map.json threadline/map-changelog.md threadline/docs.json"));
    assert!(at_commit.lock().expect("lock").iter().any(|d| d == "threadline/map-changelog.md"), "the changelog is indexed before the commit, not left for after it");
}

#[test]
fn a_removed_route_is_kept_or_taken_off_and_a_passing_run_clears_out_of_date() {
    let p = parts(RepoConfig::default());
    let saved = shop(vec![screen("help", "/help", "help.html"), screen("cart", "/cart", "src/cart.js")]);
    p.maps.0.lock().expect("lock").replace(saved.clone());
    *p.maps.1.lock().expect("lock") = Some(saved);
    p.app.follow_code().expect("baseline");
    *p.maps.1.lock().expect("lock") = Some(shop(vec![screen("cart", "/cart", "src/cart.js")]));
    moved(&p, "beef", vec![commit("a1b2c3d", "Drop help, change cart", &["help.html", "src/cart.js"])]);
    let id = p.app.follow_code().expect("follows").updates[0].id;

    let kept = p.app.resolve_removed("help", false).expect("keeps");
    assert!(kept.screens.iter().any(|s| s.id == "help" && s.mark.is_none()));
    let stale = p.app.run_all(RunScope::Stale).expect("runs the out-of-date screens");
    assert_eq!(stale.batch.map(|b| b.items.iter().map(|i| i.screen.clone()).collect::<Vec<_>>()), Some(vec!["help".to_string(), "cart".to_string()]), "never run, or changed since");
    p.app.stop_run_all();
    wait_until("the queue to stop", || p.app.queue_view().current.is_none());

    p.app.run_screen("cart").expect("runs");
    finish(&p, PASSED, 0);
    let view = p.app.feature_map().expect("map");
    assert!(view.screens.iter().find(|s| s.id == "cart").expect("cart").out_of_date.is_empty(), "a pass after the change clears it");
    let gone = p.app.resolve_removed("help", true).expect("removes");
    assert!(gone.map.areas[0].screens.iter().all(|s| s.id != "help"));
    let seen = p.app.seen_map_update(id).expect("seen");
    assert!(seen.living.updates[0].seen);
}

#[test]
fn a_journey_that_broke_after_a_change_is_updated_by_an_agent_and_kept_only_if_it_passes() {
    let p = parts(RepoConfig::default());
    let saved = shop(vec![screen("cart", "/cart", "src/cart.js")]);
    p.maps.0.lock().expect("lock").replace(saved.clone());
    *p.maps.1.lock().expect("lock") = Some(saved);
    p.app.follow_code().expect("baseline");
    moved(&p, "beef", vec![commit("a1b2c3d", "Rename Checkout to Pay", &["src/cart.js"])]);
    p.app.follow_code().expect("follows");

    assert!(p.app.update_journey("cart").is_err(), "nothing failed yet");
    p.app.run_screen("cart").expect("runs");
    let failed = finish(&p, FAILED, 1);
    let view = p.app.update_journey("cart").expect("starts the agent");
    let repair = view.screens[0].repair.clone().expect("repair");
    assert_eq!((repair.failed_run.as_str(), repair.auto), (failed.as_str(), false));
    let prompt = p.prompts.lock().expect("lock").last().map(|x| x.0.clone()).expect("prompt");
    assert!(prompt.contains("No Checkout button") && prompt.contains("commit a1b2c3d: Rename Checkout to Pay") && prompt.contains("threadline/map.json"), "{prompt}");
    assert!(p.app.update_journey("cart").is_err(), "one repair at a time");

    wait_until("the journey to run again in the repair's folder", || p.processes.started.lock().expect("lock").last().is_some_and(|s| s.0.ends_with(&format!("#{}", repair.feature))));
    assert_eq!(p.app.feature_map().expect("map").screens[0].repair.as_ref().map(|r| r.state), Some(RepairState::Checking));
    let run = finish(&p, PASSED, 0);
    wait_until("the queue to empty", || p.app.queue_view().current.is_none());
    p.app.feature_map().expect("settles");
    let done = p.app.feature_map().expect("map").screens[0].repair.clone().expect("repair");
    assert_eq!((done.state, done.run.as_deref()), (RepairState::Passed, Some(run.as_str())));
}

#[test]
fn with_auto_repair_a_failing_out_of_date_screen_starts_the_agent_and_a_failure_is_left_for_review() {
    let p = parts(RepoConfig { auto_repair: true, ..RepoConfig::default() });
    let saved = shop(vec![screen("cart", "/cart", "src/cart.js")]);
    p.maps.0.lock().expect("lock").replace(saved.clone());
    *p.maps.1.lock().expect("lock") = Some(saved);
    p.app.follow_code().expect("baseline");
    p.app.run_screen("cart").expect("runs");
    finish(&p, FAILED, 1);
    assert!(p.app.feature_map().expect("map").screens[0].repair.is_none(), "a screen that isn't out of date isn't repaired");

    moved(&p, "beef", vec![commit("a1b2c3d", "Rename Checkout to Pay", &["src/cart.js"])]);
    p.app.follow_code().expect("follows");
    p.app.run_screen("cart").expect("runs");
    finish(&p, FAILED, 1);
    let repair = p.app.feature_map().expect("map").screens[0].repair.clone().expect("started by itself");
    assert!(repair.auto);
    wait_until("the journey to run again", || p.processes.started.lock().expect("lock").last().is_some_and(|s| s.0.ends_with(&format!("#{}", repair.feature))));
    finish(&p, FAILED, 1);
    wait_until("the queue to empty", || p.app.queue_view().current.is_none());
    p.app.feature_map().expect("settles");
    assert_eq!(p.app.feature_map().expect("map").screens[0].repair.as_ref().map(|r| r.state), Some(RepairState::Failed));
    assert_eq!(p.app.feature_map().expect("map").living.repairs.len(), 1, "the same failure doesn't start another repair");
}

#[test]
fn a_merged_pull_request_brings_its_routes_and_shipping_writes_the_feature_doc() {
    let p = parts(RepoConfig::default());
    let saved = shop(vec![screen("cart", "/cart", "src/cart.js")]);
    p.maps.0.lock().expect("lock").replace(saved.clone());
    *p.maps.1.lock().expect("lock") = Some(saved);
    p.app.follow_code().expect("baseline");

    let f = p.app.create_feature("Coupons in cart\nTake a coupon code at checkout.\n\n## Decisions\n- One coupon per order").expect("creates");
    p.app.approve_spec(&f.id).expect("approves");
    p.app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    p.app.ship(&f.id, ShipMethod::PullRequest).expect("ships");
    let doc = p.docs.files.lock().expect("lock").get("docs/features/FEAT-1.md").cloned().expect("feature doc");
    assert!(doc.contains("# Coupons in cart (FEAT-1)") && doc.contains("One coupon per order") && doc.contains("Updated the journey."), "{doc}");

    *p.maps.1.lock().expect("lock") = Some(shop(vec![screen("cart", "/cart", "src/cart.js"), screen("coupons", "/coupons", "src/coupons.js")]));
    p.prs.set(|s| s.state = "MERGED".into());
    p.app.pr_status(&f.id).expect("merged on the host");
    let view = p.app.feature_map().expect("map");
    let update = &view.living.updates[0];
    assert_eq!(update.causes[0].feature.as_ref(), Some(&f.id));
    assert!(update.changes.iter().any(|c| c.kind == MapChangeKind::Added && c.screen == "coupons"));

    p.app.save_config(&RepoConfig { no_feature_docs: true, manual_map: true, ..RepoConfig::default() }).expect("turns both off");
    moved(&p, "beef", vec![commit("a1b2c3d", "x", &["src/cart.js"])]);
    assert!(!p.app.follow_code().expect("looks").follows);
    assert_eq!(p.app.feature_map().expect("map").living.updates.len(), 1, "a map changed only by hand doesn't follow");
}

#[test]
fn a_repository_without_a_map_gets_one_drafted_unless_the_map_is_manual() {
    let drafted = shop(vec![screen("home", "/", "index.html"), screen("cart", "/cart", "src/cart.js")]);
    let p = parts(RepoConfig::default());
    *p.maps.1.lock().expect("lock") = Some(drafted.clone());
    p.app.follow_code().expect("follows");
    assert_eq!(p.maps.0.lock().expect("lock").clone(), Some(drafted.clone()), "the first look drafts and saves the map");
    *p.maps.1.lock().expect("lock") = Some(shop(vec![screen("home", "/", "index.html"), screen("cart", "/cart", "src/cart.js"), screen("about", "/about", "about.html")]));
    moved(&p, "beef", vec![commit("e4f5a6b", "Add about", &["about.html"])]);
    let life = p.app.follow_code().expect("follows");
    assert_eq!(life.updates[0].changes.iter().map(|c| (c.kind, c.screen.as_str())).collect::<Vec<_>>(), vec![(MapChangeKind::Added, "about")], "then it follows commits from there");

    let manual = parts(RepoConfig { manual_map: true, ..RepoConfig::default() });
    *manual.maps.1.lock().expect("lock") = Some(drafted);
    manual.app.follow_code().expect("follows");
    assert_eq!(manual.maps.0.lock().expect("lock").clone(), None, "a manual map waits for a person");
}
