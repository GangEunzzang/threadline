use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tl_app::{App, Ports};
use tl_core::blocker::{Probe, ProbeState};
use tl_core::map::{FeatureMap, Journey, MapArea, MapScreen};
use tl_core::ports::{AgentEvent, CheckOutcome, Checks};
use tl_core::ready::{ReadyGoal, ReadyPhase, ReadySettings, ReadyStatus};
use tl_core::{BatchOutcome, RepoConfig, RunScope};
use tl_store::SqliteEventStore;
use tl_testkit::{FakeCaptures, FakeDesigns, FakeProbes, FakeProcesses, FakeProject, FakeSystems, FakeTerminals, FakeVcs, FixedClock, MemoryConfig, MemoryDocs, MemoryMaps, MemoryRuns, MemorySpecs, Prompts, ScriptedAgent, ScriptedPrs, wait_until};

/// A harness whose `ready --json` answers with whatever the test put in `report`.
#[derive(Default)]
struct Harness {
    report: Mutex<String>,
    asked: Mutex<Vec<String>>,
}

impl Checks for Harness {
    fn suggest(&self, _dir: &Path) -> Option<String> {
        None
    }
    fn run(&self, dir: &Path, command: &str) -> CheckOutcome {
        self.run_with(dir, command, &[])
    }
    fn run_with(&self, _dir: &Path, command: &str, _env: &[(String, String)]) -> CheckOutcome {
        self.asked.lock().expect("lock").push(command.into());
        CheckOutcome { ok: true, output: self.report.lock().expect("lock").clone(), duration_ms: 1 }
    }
}

struct Parts {
    app: App,
    maps: Arc<MemoryMaps>,
    processes: Arc<FakeProcesses>,
    probes: Arc<FakeProbes>,
    harness: Arc<Harness>,
    project: Arc<FakeProject>,
}

fn parts() -> Parts {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(ScriptedAgent { script: vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }], prompts })];
    let clock: Arc<dyn tl_core::ports::Clock> = Arc::new(FixedClock::default());
    let (maps, processes, probes, harness) = (Arc::new(MemoryMaps::default()), Arc::new(FakeProcesses::default()), Arc::new(FakeProbes::default()), Arc::new(Harness::default()));
    let project = Arc::new(FakeProject::default());
    let ports = Ports {
        records: tl_core::ports::in_repo(),
        capture: Arc::new(tl_testkit::MemoryCapture::default()),
        providers: Arc::new(Vec::new),
        computer: Arc::new(tl_testkit::MemoryComputerPrefs::default()),
        probes: probes.clone(),
        agent_env: Vec::new(),
        store: Arc::new(SqliteEventStore::in_memory().expect("store")),
        specs: Arc::new(MemorySpecs::default()),
        vcs: Arc::new(FakeVcs::default()),
        clock: clock.clone(),
        usage: Arc::new(tl_app::usage::UsageBook::new(agents.clone(), clock)),
        agents: agents.into(),
        checks: harness.clone(),
        prs: Arc::new(ScriptedPrs::default()),
        project: project.clone(),
        config: Arc::new(MemoryConfig(Mutex::new(Some(RepoConfig::default())))),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: processes.clone(),
        issues: Arc::new(tl_testkit::FakeTrackers),
        maps: maps.clone(),
        runs: Arc::new(MemoryRuns::default()),
        deployer: Arc::new(tl_testkit::FakeDeployer::default()),
        releases: Arc::new(tl_testkit::MemoryReleases::default()),
        browser: Arc::new(tl_testkit::FakeBrowser::default()),
        vault: Arc::new(tl_testkit::FakeVault::default()),
        redactor: Arc::new(tl_core::Redactor::default()),
        docs: Arc::new(MemoryDocs::default()),
        files: Arc::new(tl_testkit::MemoryFiles::default()),
        passages: Arc::new(tl_core::ports::NoPassages),
        terminals: Arc::new(FakeTerminals::default()),
    };
    let app = App::new(Path::new("/repo"), ports, Arc::new(|_: &tl_core::Event| {})).expect("app");
    Parts { app, maps, processes, probes, harness, project }
}

fn screen(id: &str, command: &str) -> MapScreen {
    MapScreen { id: id.into(), name: id.to_uppercase(), route: format!("/{id}"), files: vec![format!("src/{id}.js")], journeys: vec![Journey { name: format!("{id} works"), steps: vec!["open it".into()], command: Some(command.into()), ..Journey::default() }], ..MapScreen::default() }
}

fn map(p: &Parts, screens: Vec<MapScreen>) {
    p.maps.0.lock().expect("lock").replace(FeatureMap { areas: vec![MapArea { name: "App".into(), screens }] });
}

fn started(p: &Parts) -> Vec<(String, String)> {
    p.processes.started.lock().expect("lock").iter().map(|s| (s.0.clone(), s.2.clone())).collect()
}

fn running(p: &Parts, part: &str) -> bool {
    let finished = p.processes.finished.lock().expect("lock");
    started(p).iter().any(|s| s.0.contains(part) && !finished.iter().any(|f| f.0 == s.0))
}

fn finish_last(p: &Parts, part: &str, code: i32, output: &str) {
    let key = started(p).into_iter().rev().find(|s| s.0.contains(part)).map(|s| s.0).expect("started");
    p.processes.outputs.lock().expect("lock").push((key.clone(), output.into()));
    p.processes.finished.lock().expect("lock").push((key, code));
}

fn status(p: &Parts, id: &str) -> Option<ReadyStatus> {
    p.app.queue_view().ready.and_then(|r| r.items.into_iter().find(|i| i.id == id)).map(|i| i.status)
}

const JOURNEY: &str = "cd qa && node ctl.mjs app run home";

fn ask_first(p: &Parts) {
    p.app.set_ready_settings(ReadySettings { fix_without_asking: false, install_without_asking: false }).expect("saves");
}

#[test]
fn docker_off_is_asked_once_then_everything_starts_and_run_all_goes() {
    let p = parts();
    ask_first(&p);
    p.probes.facts.lock().expect("lock").docker_app = true;
    map(&p, vec![screen("home", JOURNEY), screen("cart", "cd qa && node ctl.mjs app run cart")]);
    let report = |docker: bool, server: bool| format!(r#"{{"items":[{{"id":"docker","title":"Docker","ready":{docker}}},{{"id":"backend","title":"Local server","ready":{server},"wait":60}}]}}"#);
    *p.harness.report.lock().expect("lock") = report(false, false);
    p.probes.set(Probe::Docker, ProbeState::Stopped);

    let answer = p.app.get_ready(ReadyGoal::All { scope: RunScope::All }, false).expect("checks");
    assert!(!answer.go);
    assert!(p.harness.asked.lock().expect("lock")[0].ends_with("cd qa && node ctl.mjs app ready --json"), "{:?}", p.harness.asked.lock());
    wait_until("it to ask", || p.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    assert_eq!(status(&p, "docker"), Some(ReadyStatus::NeedsYou));
    assert_eq!(status(&p, "backend"), Some(ReadyStatus::Waiting), "the server waits for Docker");
    assert!(started(&p).is_empty(), "nothing starts before the person says yes");
    assert!(p.app.queue_view().batch.is_none());

    p.app.get_ready(ReadyGoal::All { scope: RunScope::All }, true).expect("says yes");
    wait_until("Docker to start", || started(&p).iter().any(|s| s.1 == "open -a 'Docker'"));
    assert_eq!(status(&p, "docker"), Some(ReadyStatus::Starting));
    assert!(!started(&p).iter().any(|s| s.1.ends_with("prepare")), "services wait until Docker is up");

    *p.harness.report.lock().expect("lock") = report(true, false);
    p.probes.set(Probe::Docker, ProbeState::Ready);
    wait_until("the harness to start its services", || started(&p).iter().any(|s| s.1 == "cd qa && node ctl.mjs app prepare"));
    assert_eq!(status(&p, "backend"), Some(ReadyStatus::Starting));
    assert!(p.app.queue_view().batch.is_none(), "runs wait until everything is ready");

    *p.harness.report.lock().expect("lock") = report(true, true);
    finish_last(&p, "#ready#", 0, "준비됨  로컬 서버(18080) (12초)");
    wait_until("Run all to start", || p.app.queue_view().batch.is_some());
    wait_until("the panel to go once the runs start", || p.app.queue_view().ready.is_none());
    assert_eq!(started(&p).iter().filter(|s| s.1 == "open -a 'Docker'").count(), 1, "asked once, started once");
}

#[test]
fn everything_ready_says_go_without_starting_anything() {
    let p = parts();
    map(&p, vec![screen("home", JOURNEY)]);
    *p.harness.report.lock().expect("lock") = r#"{"items":[{"id":"backend","title":"Local server","ready":true}]}"#.into();
    let answer = p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks");
    assert!(answer.go && answer.queue.ready.is_none());
    assert!(started(&p).is_empty());
    assert!(p.app.get_ready(ReadyGoal::All { scope: RunScope::Failing }, false).is_err(), "nothing is failing: said before getting ready");
}

#[test]
fn a_missing_tool_is_offered_for_install_and_the_run_starts_after() {
    let p = parts();
    map(&p, vec![screen("home", "maestro test flows/home.yaml")]);
    p.probes.set(Probe::Cli { name: "maestro".into() }, ProbeState::Missing);
    assert!(!p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks").go);
    wait_until("it to ask", || p.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    let item = p.app.queue_view().ready.expect("ready").items.into_iter().find(|i| i.id == "cli:maestro").expect("maestro");
    assert!(item.consent && item.command.as_deref().is_some_and(|c| c.contains("get.maestro.mobile.dev")), "{item:?}");
    p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, true).expect("install");
    wait_until("the install to start", || started(&p).iter().any(|s| s.1.contains("get.maestro.mobile.dev")));
    p.probes.set(Probe::Cli { name: "maestro".into() }, ProbeState::Ready);
    finish_last(&p, "#ready#", 0, "Installed");
    wait_until("the run to start", || started(&p).iter().any(|s| s.0.ends_with("#map#home")));
}

#[test]
fn a_helper_that_dies_mid_batch_pauses_it_heals_and_goes_on() {
    let p = parts();
    map(&p, vec![screen("a", "run a"), screen("b", "run b"), screen("c", "run c")]);
    p.app.run_all(RunScope::All).expect("starts");
    wait_until("a to start", || started(&p).iter().any(|s| s.0.ends_with("#map#a")));
    finish_last(&p, "#map#a", 0, "a passed");
    wait_until("b to start", || started(&p).iter().any(|s| s.0.ends_with("#map#b")));
    p.probes.set(Probe::IdbCompanion { udid: Some("2FAD0000-1111-2222-3333-444455556666".into()) }, ProbeState::Stopped);
    finish_last(&p, "#map#b", 1, "앱을 띄우지 못함: Command failed: idb ui describe-all --udid 2FAD0000-1111-2222-3333-444455556666 --json");

    wait_until("Run all to pause and start the helper", || started(&p).iter().any(|s| s.1.contains("idb_companion --udid 2FAD0000-1111-2222-3333-444455556666")));
    let q = p.app.queue_view();
    assert!(matches!(q.ready.as_ref().map(|r| &r.goal), Some(ReadyGoal::Resume { screen, .. }) if screen == "b"), "{:?}", q.ready);
    assert_eq!(q.waiting.iter().map(|w| w.screen.as_str()).collect::<Vec<_>>(), ["b", "c"], "c waits; nothing is marked failed");
    assert!(q.batch.as_ref().is_some_and(|b| b.items[2].outcome.is_none()));

    p.probes.set(Probe::IdbCompanion { udid: Some("2FAD0000-1111-2222-3333-444455556666".into()) }, ProbeState::Ready);
    wait_until("b to run again", || running(&p, "#map#b") && p.app.queue_view().current.is_some_and(|c| c.screen == "b"));
    finish_last(&p, "#map#b", 0, "b passed");
    wait_until("c to start", || started(&p).iter().any(|s| s.0.ends_with("#map#c")));
    finish_last(&p, "#map#c", 0, "c passed");
    wait_until("Run all to end", || p.app.queue_view().batch.is_some_and(|b| b.finished_ms.is_some()));
    let b = p.app.queue_view().batch.expect("batch");
    assert_eq!(b.items.iter().map(|i| i.outcome).collect::<Vec<_>>(), [Some(BatchOutcome::Passed); 3]);
    assert!(b.items[1].env.as_deref().is_some_and(|e| e.contains("control helper")), "{:?}", b.items[1].env);
}

#[test]
fn a_mac_that_stays_broken_marks_that_screen_blocked_not_the_rest_failed() {
    let p = parts();
    map(&p, vec![screen("a", "run a"), screen("b", "run b")]);
    p.app.run_all(RunScope::All).expect("starts");
    for _ in 0..3 {
        wait_until("a to start", || p.app.queue_view().current.is_some_and(|c| c.screen == "a") && started(&p).iter().any(|s| s.0.ends_with("#map#a")));
        finish_last(&p, "#map#a", 1, "Error: connect ECONNREFUSED 127.0.0.1:18080");
        wait_until("a to settle", || !p.app.queue_view().current.is_some_and(|c| c.screen == "a") || p.app.queue_view().ready.is_some());
        p.processes.started.lock().expect("lock").retain(|s| !s.0.ends_with("#map#a"));
    }
    wait_until("b to start", || started(&p).iter().any(|s| s.0.ends_with("#map#b")));
    finish_last(&p, "#map#b", 1, "expected 3, got 0");
    wait_until("Run all to end", || p.app.queue_view().batch.is_some_and(|b| b.finished_ms.is_some()));
    let b = p.app.queue_view().batch.expect("batch");
    assert_eq!(b.items.iter().map(|i| i.outcome).collect::<Vec<_>>(), [Some(BatchOutcome::Blocked), Some(BatchOutcome::Failed)], "the app's own failure stays a failure");
}

#[test]
fn stopping_while_it_waits_on_the_person_stops_run_all() {
    let p = parts();
    ask_first(&p);
    map(&p, vec![screen("a", "run a"), screen("b", "run b")]);
    p.app.run_all(RunScope::All).expect("starts");
    wait_until("a to start", || started(&p).iter().any(|s| s.0.ends_with("#map#a")));
    p.probes.set(Probe::Docker, ProbeState::Stopped);
    finish_last(&p, "#map#a", 1, "Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?");
    wait_until("it to ask about Docker", || p.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    p.app.cancel_ready();
    wait_until("Run all to end", || p.app.queue_view().batch.is_some_and(|b| b.finished_ms.is_some()));
    let b = p.app.queue_view().batch.expect("batch");
    assert!(b.stopped);
    assert_eq!(b.items.iter().map(|i| i.outcome).collect::<Vec<_>>(), [Some(BatchOutcome::Stopped), Some(BatchOutcome::Stopped)]);
    wait_until("the panel to go", || p.app.queue_view().ready.is_none());
}

#[test]
fn a_port_held_by_another_checkout_is_named_and_stopped_only_when_asked() {
    let p = parts();
    ask_first(&p);
    map(&p, vec![screen("home", JOURNEY)]);
    let report = |ready: bool| format!(r#"{{"items":[{{"id":"metro","title":"Metro(8081)","ready":{ready},"consent":true,"fixable":false,"port":8081}}]}}"#);
    *p.harness.report.lock().expect("lock") = report(false);
    let holder = tl_core::ready::PortHolder { pid: 77, process: "node".into(), command: "node node_modules/.bin/expo start --port 8081".into(), dir: Some("/work/app-other".into()) };
    p.probes.holders.lock().expect("lock").push((8081, holder.clone()));
    p.probes.same.lock().expect("lock").push("/work/app-other".into());

    p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks");
    wait_until("it to ask", || p.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    let item = p.app.queue_view().ready.expect("ready").items.remove(0);
    assert_eq!(item.title, "Metro from /work/app-other holds 8081");
    assert_eq!((item.fix.as_deref(), item.command.as_deref(), item.consent), (Some("Stop it and use this checkout"), Some("kill 77"), true));
    assert!(started(&p).is_empty(), "nothing is stopped without a yes");

    p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, true).expect("says yes");
    wait_until("it to stop the other Metro", || started(&p).iter().any(|s| s.1 == "kill 77"));
    p.probes.holders.lock().expect("lock").clear();
    *p.harness.report.lock().expect("lock") = report(true);
    finish_last(&p, "#ready#", 0, "");
    wait_until("the run to start", || started(&p).iter().any(|s| s.0.ends_with("#map#home")));
    p.app.cancel_ready();

    let q = parts();
    map(&q, vec![screen("home", JOURNEY)]);
    *q.harness.report.lock().expect("lock") = report(false);
    q.probes.holders.lock().expect("lock").push((8081, tl_core::ready::PortHolder { dir: Some("/work/someone-else".into()), ..holder }));
    q.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks");
    wait_until("it to ask", || q.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    let item = q.app.queue_view().ready.expect("ready").items.remove(0);
    assert_eq!(item.title, "Metro from /work/someone-else holds 8081");
    assert_eq!(item.command, None, "another project's server is never stopped from here");
}

#[test]
fn with_the_setting_on_docker_starts_without_asking_and_run_all_goes() {
    let p = parts();
    assert!(p.app.ready_settings().fix_without_asking, "on by default");
    p.probes.facts.lock().expect("lock").docker_app = true;
    map(&p, vec![screen("home", JOURNEY)]);
    let report = |docker: bool, server: bool| format!(r#"{{"items":[{{"id":"docker","title":"Docker","ready":{docker}}},{{"id":"backend","title":"Local server","ready":{server},"wait":60}}]}}"#);
    *p.harness.report.lock().expect("lock") = report(false, false);
    p.probes.set(Probe::Docker, ProbeState::Stopped);

    assert!(!p.app.get_ready(ReadyGoal::All { scope: RunScope::All }, false).expect("checks").go);
    wait_until("Docker to start without a yes", || started(&p).iter().any(|s| s.1 == "open -a 'Docker'"));
    let view = p.app.queue_view().ready.expect("panel");
    assert_ne!(view.phase, ReadyPhase::Asking, "nothing to answer");
    let docker = view.items.iter().find(|i| i.id == "docker").expect("docker");
    assert!(docker.consent && docker.auto && docker.status == ReadyStatus::Starting, "{docker:?}");
    assert!(view.log.first().is_some_and(|n| n.auto && n.ok.is_none()), "{:?}", view.log);

    *p.harness.report.lock().expect("lock") = report(true, false);
    p.probes.set(Probe::Docker, ProbeState::Ready);
    wait_until("the services to start", || started(&p).iter().any(|s| s.1 == "cd qa && node ctl.mjs app prepare"));
    *p.harness.report.lock().expect("lock") = report(true, true);
    finish_last(&p, "#ready#", 0, "ready");
    wait_until("Run all to start", || p.app.queue_view().batch.is_some());
    wait_until("the panel to go", || p.app.queue_view().ready.is_none());
    let fixed = p.app.queue_view().fixed;
    assert_eq!(fixed.len(), 2, "{fixed:?}");
    assert!(fixed[0].auto && fixed[0].ok == Some(true) && fixed[0].fix.contains("Docker"), "{fixed:?}");
    assert!(!fixed[1].auto, "the harness's services never asked");
}

#[test]
fn installing_still_asks_unless_its_own_setting_is_on() {
    let p = parts();
    map(&p, vec![screen("home", "maestro test flows/home.yaml")]);
    p.probes.set(Probe::Cli { name: "maestro".into() }, ProbeState::Missing);
    p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks");
    wait_until("it to ask", || p.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    let item = p.app.queue_view().ready.expect("ready").items.remove(0);
    assert_eq!((item.ask, item.auto), (tl_core::ready::ReadyAsk::Install, false));
    assert!(started(&p).is_empty());

    p.app.set_ready_settings(ReadySettings { fix_without_asking: true, install_without_asking: true }).expect("saves");
    wait_until("the install to start without a yes", || started(&p).iter().any(|s| s.1.contains("get.maestro.mobile.dev")));
    p.probes.set(Probe::Cli { name: "maestro".into() }, ProbeState::Ready);
    finish_last(&p, "#ready#", 0, "Installed");
    wait_until("the run to start", || started(&p).iter().any(|s| s.0.ends_with("#map#home")));
}

#[test]
fn with_the_setting_on_this_projects_server_elsewhere_is_stopped_but_another_projects_never() {
    let p = parts();
    p.app.set_ready_settings(ReadySettings { fix_without_asking: true, install_without_asking: true }).expect("saves");
    map(&p, vec![screen("home", JOURNEY)]);
    let report = |ready: bool| format!(r#"{{"items":[{{"id":"metro","title":"Metro(8081)","ready":{ready},"consent":true,"fixable":false,"port":8081}}]}}"#);
    *p.harness.report.lock().expect("lock") = report(false);
    let holder = tl_core::ready::PortHolder { pid: 77, process: "node".into(), command: "node node_modules/.bin/expo start --port 8081".into(), dir: Some("/work/app-other".into()) };
    p.probes.holders.lock().expect("lock").push((8081, holder.clone()));
    p.probes.same.lock().expect("lock").push("/work/app-other".into());
    p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks");
    wait_until("it to stop the other Metro by itself", || started(&p).iter().any(|s| s.1 == "kill 77"));
    p.probes.holders.lock().expect("lock").clear();
    *p.harness.report.lock().expect("lock") = report(true);
    finish_last(&p, "#ready#", 0, "");
    wait_until("the run to start", || started(&p).iter().any(|s| s.0.ends_with("#map#home")));

    let q = parts();
    q.app.set_ready_settings(ReadySettings { fix_without_asking: true, install_without_asking: true }).expect("saves");
    map(&q, vec![screen("home", JOURNEY)]);
    *q.harness.report.lock().expect("lock") = report(false);
    q.probes.holders.lock().expect("lock").push((8081, tl_core::ready::PortHolder { dir: Some("/work/someone-else".into()), ..holder }));
    q.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks");
    wait_until("it to ask", || q.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    let item = q.app.queue_view().ready.expect("ready").items.remove(0);
    assert_eq!((item.ask, item.auto, item.command), (tl_core::ready::ReadyAsk::Always, false, None));
    std::thread::sleep(Duration::from_millis(500));
    assert!(started(&q).is_empty(), "another project's server is never stopped");
}

#[test]
fn a_helper_that_dies_in_a_single_run_is_restarted_and_the_run_goes_again() {
    let p = parts();
    map(&p, vec![screen("home", "run home")]);
    p.app.run_screen_recovering("home").expect("runs");
    wait_until("home to start", || running(&p, "#map#home"));
    p.probes.set(Probe::IdbCompanion { udid: Some("2FAD0000-1111-2222-3333-444455556666".into()) }, ProbeState::Stopped);
    finish_last(&p, "#map#home", 1, "앱을 띄우지 못함: Command failed: idb ui describe-all --udid 2FAD0000-1111-2222-3333-444455556666 --json");
    wait_until("the helper to start again", || started(&p).iter().any(|s| s.1.contains("idb_companion --udid 2FAD0000-1111-2222-3333-444455556666")));
    assert!(matches!(p.app.queue_view().ready.map(|r| r.goal), Some(ReadyGoal::Again { screen, .. }) if screen == "home"));
    p.probes.set(Probe::IdbCompanion { udid: Some("2FAD0000-1111-2222-3333-444455556666".into()) }, ProbeState::Ready);
    wait_until("home to run again", || started(&p).iter().filter(|s| s.0.ends_with("#map#home")).count() == 2 && running(&p, "#map#home"));
    finish_last(&p, "#map#home", 0, "passed");
    wait_until("the panel to go", || p.app.queue_view().ready.is_none());
    assert!(p.app.queue_view().fixed.iter().any(|n| n.ok == Some(true)), "{:?}", p.app.queue_view().fixed);

    let q = parts();
    ask_first(&q);
    map(&q, vec![screen("home", "run home")]);
    q.app.run_screen_recovering("home").expect("runs");
    wait_until("home to start", || running(&q, "#map#home"));
    q.probes.set(Probe::IdbCompanion { udid: Some("2FAD0000-1111-2222-3333-444455556666".into()) }, ProbeState::Stopped);
    finish_last(&q, "#map#home", 1, "앱을 띄우지 못함: Command failed: idb ui describe-all --udid 2FAD0000-1111-2222-3333-444455556666 --json");
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(started(&q).len(), 1, "with the setting off a single run isn't run again");
    assert!(q.app.queue_view().ready.is_none());
}

#[test]
fn ffmpeg_for_clean_simulator_video_is_installed_only_when_installs_are_allowed() {
    let p = parts();
    map(&p, vec![screen("home", "idb ui tap 10 10")]);
    p.probes.set(Probe::Cli { name: "ffmpeg".into() }, ProbeState::Missing);
    let answer = p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks");
    assert!(answer.go, "without ffmpeg the video falls back to idb's own H.264, so nothing waits for it");

    let q = parts();
    map(&q, vec![screen("home", "idb ui tap 10 10")]);
    q.probes.set(Probe::Cli { name: "ffmpeg".into() }, ProbeState::Missing);
    q.probes.facts.lock().expect("lock").brew = true;
    q.app.set_ready_settings(ReadySettings { fix_without_asking: true, install_without_asking: true }).expect("saves");
    assert!(!q.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks").go);
    wait_until("ffmpeg to install without a yes", || started(&q).iter().any(|s| s.1.contains("brew install ffmpeg")));
    q.probes.set(Probe::Cli { name: "ffmpeg".into() }, ProbeState::Ready);
    finish_last(&q, "#ready#", 0, "Installed");
    wait_until("the run to start", || started(&q).iter().any(|s| s.0.ends_with("#map#home")));
}

#[test]
fn services_on_old_code_restart_and_a_stale_dev_build_rebuilds_without_asking() {
    let p = parts();
    tl_core::i18n::set_korean(false);
    map(&p, vec![screen("home", JOURNEY)]);
    let report = |stale: bool| {
        let backend = if stale { r#""ready":false,"consent":true,"stale":{"kind":"service","from":"4417007","to":"4e6671c","files":["backend/A.java"],"changed":17},"fix":{"label":"최신 코드로 다시 켜기","command":"ctl.mjs … prepare"}"# } else { r#""ready":true"# };
        let build = if stale { r#""ready":false,"consent":true,"wait":1500,"stale":{"kind":"build","from":"8f2a49f","to":"4e6671c","files":["mobile/app.json"],"changed":1},"fix":{"label":"개발 빌드 만들어 설치","command":"ctl.mjs … build"}"# } else { r#""ready":true"# };
        format!(r#"{{"items":[{{"id":"backend","title":"Local server",{backend}}},{{"id":"dev-client","title":"Dev build",{build}}}]}}"#)
    };
    *p.harness.report.lock().expect("lock") = report(true);

    assert!(!p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks").go);
    wait_until("the restart and the rebuild to start", || started(&p).iter().any(|s| s.1.ends_with("ctl.mjs app prepare")) && started(&p).iter().any(|s| s.1.ends_with("ctl.mjs app build")));
    let items = p.app.queue_view().ready.expect("ready").items;
    let backend = items.iter().find(|i| i.id == "backend").expect("backend");
    assert_eq!(backend.detail, "Started from 4417007; the code is now 4e6671c, 17 files changed.");
    assert_eq!((backend.fix.as_deref(), backend.auto, backend.status), (Some("Restart on the latest code"), true, ReadyStatus::Starting));
    let build = items.iter().find(|i| i.id == "dev-client").expect("dev build");
    assert_eq!((build.fix.as_deref(), build.auto, build.command.as_deref()), (Some("Rebuild and install"), true, Some("cd qa && node ctl.mjs app build")));
    assert!(build.detail.contains("8f2a49f") && build.detail.contains("app.json"), "{}", build.detail);

    *p.harness.report.lock().expect("lock") = report(false);
    finish_last(&p, "ready#1", 0, "준비됨");
    finish_last(&p, "ready#2", 0, "개발 빌드 설치 끝");
    wait_until("the run to start", || started(&p).iter().any(|s| s.0.ends_with("#map#home")));
    wait_until("the panel to go", || p.app.queue_view().ready.is_none());
    assert_eq!(p.app.queue_view().fixed.len(), 2, "both show under what was fixed");
}

#[test]
fn with_the_setting_off_a_service_on_old_code_asks_before_restarting() {
    let p = parts();
    ask_first(&p);
    map(&p, vec![screen("home", JOURNEY)]);
    *p.harness.report.lock().expect("lock") = r#"{"items":[{"id":"metro","title":"Metro","ready":false,"consent":true,"stale":{"kind":"service","from":"a","to":"b"},"fix":{"label":"x","command":"ctl.mjs … prepare"}}]}"#.into();
    assert!(!p.app.get_ready(ReadyGoal::Screen { screen: "home".into() }, false).expect("checks").go);
    wait_until("it to ask", || p.app.queue_view().ready.is_some_and(|r| r.phase == ReadyPhase::Asking));
    assert_eq!(status(&p, "metro"), Some(ReadyStatus::NeedsYou));
    assert!(started(&p).is_empty());
}

#[test]
fn a_run_waits_for_the_whole_install_and_a_missing_package_is_never_a_mac_program() {
    let p = parts();
    let write = |path: &str, body: &str| p.project.written.lock().expect("lock").push((path.into(), body.into()));
    let installs = || started(&p).iter().filter(|s| s.1 == "yarn install").count();
    write("package.json", r#"{"devDependencies":{"vitest":"4"}}"#);
    write("yarn.lock", "");
    map(&p, vec![screen("login", "yarn test")]);
    p.probes.set(Probe::Cli { name: "vitest".into() }, ProbeState::Missing);

    assert!(!p.app.get_ready(ReadyGoal::All { scope: RunScope::All }, false).expect("checks").go);
    wait_until("the install to start", || installs() == 1);
    write("node_modules", "");
    wait_until("it to see the install still going", || p.app.queue_view().ready.is_some_and(|r| r.items.iter().any(|i| i.detail.contains("still being installed"))));
    assert!(!started(&p).iter().any(|s| s.0.ends_with("#map#login")), "the folder is there, the install isn't done");

    p.app.ready_anyway();
    wait_until("the run to start", || running(&p, "#map#login"));
    finish_last(&p, "#map#login", 127, "$ vitest\n/bin/sh: vitest: command not found");
    wait_until("Run all to wait for the packages", || status(&p, "deps") == Some(ReadyStatus::Starting));
    assert_eq!(status(&p, "cli:vitest"), None);
    assert_eq!(installs(), 1, "the install going on is waited for, not started over");

    write("node_modules/.bin/vitest", "");
    finish_last(&p, "#ready#deps", 0, "Done");
    wait_until("the run to go again", || running(&p, "#map#login"));
    finish_last(&p, "#map#login", 0, "passed");
    wait_until("Run all to end", || p.app.queue_view().batch.is_some_and(|b| b.finished_ms.is_some()));
}

#[test]
fn an_install_that_failed_is_not_ready_because_its_folder_exists() {
    let p = parts();
    let write = |path: &str, body: &str| p.project.written.lock().expect("lock").push((path.into(), body.into()));
    write("package.json", "{}");
    write("yarn.lock", "");
    map(&p, vec![screen("login", "yarn test")]);
    p.app.get_ready(ReadyGoal::All { scope: RunScope::All }, false).expect("checks");
    wait_until("the install to start", || running(&p, "#ready#deps"));
    write("node_modules", "");
    finish_last(&p, "#ready#deps", 1, "network");
    wait_until("the install to be tried again", || running(&p, "#ready#deps"));
    assert!(!started(&p).iter().any(|s| s.0.ends_with("#map#login")));
}
