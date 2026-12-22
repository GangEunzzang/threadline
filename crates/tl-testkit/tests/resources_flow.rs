use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_app::session::SendOptions;
use tl_app::{App, Ports};
use tl_core::resources::ResourceKind;
use tl_core::terminal::{PaneKind, PaneNode, SplitDir, TermLayout, TermPane, TermTab};
use tl_core::{Preview, RepoConfig};
use tl_store::SqliteEventStore;
use tl_testkit::{FakeCaptures, FakeChecks, FakeDesigns, FakePrs, FakeProcesses, FakeProject, FakeSystems, FakeTerminals, FakeVcs, FixedClock, HeldAgent, MemoryConfig, MemorySpecs};

struct Parts {
    app: App,
    processes: Arc<FakeProcesses>,
    terminals: Arc<FakeTerminals>,
    agent: Arc<HeldAgent>,
    probes: Arc<tl_testkit::FakeProbes>,
}

fn parts() -> Parts {
    parts_on(Arc::new(SqliteEventStore::in_memory().expect("store")), Arc::new(FakeTerminals::default()))
}

/// An app over an existing store and terminals, as after the background service restarts.
fn parts_on(store: Arc<SqliteEventStore>, terminals: Arc<FakeTerminals>) -> Parts {
    parts_at(Path::new("/repo"), store, terminals)
}

fn parts_at(repo: &Path, store: Arc<SqliteEventStore>, terminals: Arc<FakeTerminals>) -> Parts {
    let processes = Arc::new(FakeProcesses::default());
    let probes = Arc::new(tl_testkit::FakeProbes::default());
    let agent = Arc::new(HeldAgent::new(true));
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![agent.clone()];
    let clock: Arc<dyn tl_core::ports::Clock> = Arc::new(FixedClock::default());
    let config = RepoConfig { preview: Some(Preview { command: "npm run dev".into(), url: "http://127.0.0.1:9".into() }), ..RepoConfig::default() };
    let ports = Ports {
        records: tl_core::ports::in_repo(),
        capture: Arc::new(tl_testkit::MemoryCapture::default()),
        providers: Arc::new(Vec::new),
        computer: Arc::new(tl_testkit::MemoryComputerPrefs::default()),
        probes: probes.clone(),
        agent_env: Vec::new(),
        store,
        specs: Arc::new(MemorySpecs::default()),
        vcs: Arc::new(FakeVcs::default()),
        clock: clock.clone(),
        usage: Arc::new(tl_app::usage::UsageBook::new(agents.clone(), clock)),
        agents: agents.into(),
        checks: Arc::new(FakeChecks { ok: true }),
        prs: Arc::new(FakePrs),
        project: Arc::new(FakeProject::default()),
        config: Arc::new(MemoryConfig(Mutex::new(Some(config)))),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: processes.clone(),
        issues: Arc::new(tl_testkit::FakeTrackers),
        maps: Arc::new(tl_testkit::MemoryMaps::default()),
        runs: Arc::new(tl_testkit::MemoryRuns::default()),
        deployer: Arc::new(tl_testkit::FakeDeployer::default()),
        releases: Arc::new(tl_testkit::MemoryReleases::default()),
        browser: Arc::new(tl_testkit::FakeBrowser::default()),
        vault: Arc::new(tl_testkit::FakeVault::default()),
        redactor: Arc::new(tl_core::Redactor::default()),
        docs: Arc::new(tl_testkit::MemoryDocs::default()),
        files: Arc::new(tl_testkit::MemoryFiles::default()),
        passages: Arc::new(tl_core::ports::NoPassages),
        terminals: terminals.clone(),
    };
    let app = App::new(repo, ports, Arc::new(|_: &tl_core::Event| {})).expect("app");
    Parts { app, processes, terminals, agent, probes }
}

fn layout(panes: Vec<TermPane>) -> TermLayout {
    let mut nodes = panes.into_iter().map(|pane| PaneNode::Pane { pane });
    let first = nodes.next().expect("a pane");
    let root = nodes.fold(first, |a, b| PaneNode::Split { dir: SplitDir::Right, ratio: 0.5, a: Box::new(a), b: Box::new(b) });
    TermLayout { tabs: vec![TermTab { id: "t1".into(), root, focus: "a".into(), zoom: None }], active: Some("t1".into()) }
}

const HOUR: u64 = 3_600_000;

#[test]
fn idle_previews_and_agent_terminals_sleep_and_wake_where_they_left_off() {
    let p = parts();
    let f = p.app.create_feature("Coupons in cart").expect("creates");
    p.app.start_preview(&f.id).expect("starts the preview");
    let claude = TermPane::new("p-claude", PaneKind::Agent { agent: "claude_code".into(), session: Some("5d1c-aa".into()), started: false });
    let shell = TermPane::new("p-shell", PaneKind::Shell);
    p.app.save_term_layout(&f.id, layout(vec![claude, shell])).expect("saves");
    p.app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("opens claude");
    p.app.attach_pane(&f.id, "p-shell", 100, 30, false).expect("opens a shell");

    let owners = p.app.resource_owners();
    let kinds: Vec<ResourceKind> = owners.iter().map(|o| o.kind).collect();
    assert!(kinds.contains(&ResourceKind::Preview) && kinds.contains(&ResourceKind::AgentPane) && kinds.contains(&ResourceKind::Terminal), "{kinds:?}");
    assert!(owners.iter().all(|o| o.title.as_deref() == Some("Coupons in cart")));

    *p.terminals.idle_ms.lock().expect("lock") = 10 * 60_000;
    assert_eq!(p.app.sleep_idle(HOUR), 0, "nothing has been idle for an hour yet");

    *p.terminals.idle_ms.lock().expect("lock") = 2 * HOUR;
    assert_eq!(p.app.sleep_idle(1), 2, "the preview and the agent terminal sleep; the shell keeps running");
    assert_eq!(*p.terminals.slept.lock().expect("lock"), vec!["p-claude".to_string()]);
    assert!(p.app.preview(&f.id).expect("preview").asleep);
    let asleep: Vec<ResourceKind> = p.app.asleep_parts().iter().map(|a| a.kind).collect();
    assert_eq!(asleep.len(), 2, "{asleep:?}");

    p.app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("opening the tab wakes it");
    assert_eq!(p.terminals.opened.lock().expect("lock").last().and_then(|o| o.2.clone()).as_deref(), Some("claude --resume 5d1c-aa"));
    p.app.wake(&p.app.asleep_parts()[0].id).expect("wakes the preview");
    assert!(p.app.asleep_parts().is_empty());
    assert!(!p.app.preview(&f.id).expect("preview").asleep);
    assert_eq!(p.processes.started.lock().expect("lock").iter().filter(|s| s.2 == "npm run dev").count(), 1);
}

#[test]
fn a_message_to_a_sleeping_agent_terminal_wakes_it_and_arrives() {
    let p = parts();
    let f = p.app.create_feature("Saved carts").expect("creates");
    let claude = TermPane::new("p-claude", PaneKind::Agent { agent: "claude_code".into(), session: Some("77ab".into()), started: true });
    p.app.save_term_layout(&f.id, layout(vec![claude])).expect("saves");
    p.app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("opens");
    *p.terminals.idle_ms.lock().expect("lock") = 2 * HOUR;
    assert_eq!(p.app.sleep_idle(1), 1);

    p.app.write_pane("p-claude", "Run the tests again\r").expect("the message wakes it");
    assert!(p.app.asleep_parts().is_empty());
    assert_eq!(p.terminals.opened.lock().expect("lock").last().and_then(|o| o.2.clone()).as_deref(), Some("claude --resume 77ab"));
    assert_eq!(p.terminals.written.lock().expect("lock").last().map(|w| w.1.clone()), Some(b"Run the tests again\r".to_vec()));
}

#[test]
fn nothing_sleeps_while_the_feature_agent_works() {
    let p = parts();
    let f = p.app.create_feature("Low-stock alerts").expect("creates");
    p.app.approve_spec(&f.id).expect("approves");
    p.app.start_preview(&f.id).expect("starts the preview");
    p.app.send_message(&f.id, "Build it", SendOptions::default()).expect("starts a run");
    assert_eq!(p.app.sleep_idle(1), 0, "a running run keeps its preview");
    p.agent.finish("Done");
    assert_eq!(p.app.sleep_idle(1), 1);
}

#[test]
fn stopping_parts_from_the_resources_list() {
    let p = parts();
    let f = p.app.create_feature("Order export").expect("creates");
    p.app.run_command(&f.id, "pytest -q").expect("runs");
    let command = p.app.resource_owners().into_iter().find(|o| o.kind == ResourceKind::Command).expect("listed");
    assert_eq!(command.label, "pytest -q");
    p.app.stop_resource(&command.id).expect("stops");
    assert!(p.app.resource_owners().iter().all(|o| o.kind != ResourceKind::Command));
    assert!(p.app.stop_resource("pane:gone").is_err());
    assert!(p.app.wake("proc:/repo#FEAT-1#Terminal").is_err(), "commands don't sleep");
    let shell = TermPane::new("p-sh", PaneKind::Shell);
    p.app.save_term_layout(&f.id, layout(vec![shell])).expect("saves");
    p.app.attach_pane(&f.id, "p-sh", 80, 24, false).expect("opens");
    p.app.stop_resource("pane:p-sh").expect("closes the shell");
    assert!(p.terminals.slept.lock().expect("lock").is_empty(), "a shell closes instead of sleeping");
    assert!(p.app.asleep_parts().is_empty());
}

#[test]
fn hibernated_parts_and_their_sessions_survive_a_restart() {
    let store = Arc::new(SqliteEventStore::in_memory().expect("store"));
    let p = parts_on(store.clone(), Arc::new(FakeTerminals::default()));
    let f = p.app.create_feature("Coupons in cart").expect("creates");
    p.app.start_preview(&f.id).expect("starts the preview");
    let claude = TermPane::new("p-claude", PaneKind::Agent { agent: "claude_code".into(), session: Some("5d1c-aa".into()), started: false });
    p.app.save_term_layout(&f.id, layout(vec![claude])).expect("saves");
    p.app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("opens claude");
    *p.terminals.idle_ms.lock().expect("lock") = 2 * HOUR;
    assert_eq!(p.app.sleep_idle(1), 2);

    let fresh = Arc::new(FakeTerminals::default());
    let after = parts_on(store.clone(), fresh.clone());
    let asleep = after.app.asleep_parts();
    assert_eq!(asleep.len(), 2, "both are still hibernated after the restart");
    let pane = asleep.iter().find(|a| a.kind == ResourceKind::AgentPane).expect("the agent terminal");
    assert_eq!(pane.session.as_deref(), Some("5d1c-aa"));
    assert!(after.app.preview(&f.id).expect("preview").asleep, "opening the preview starts it again");
    after.app.wake(&pane.id).expect("wakes the terminal");
    assert_eq!(fresh.opened.lock().expect("lock").last().and_then(|o| o.2.clone()).as_deref(), Some("claude --resume 5d1c-aa"));
    assert_eq!(after.app.asleep_parts().len(), 1);
    assert_eq!(parts_on(store, Arc::new(FakeTerminals::default())).app.asleep_parts().len(), 1, "waking is kept too");
}

#[test]
fn a_folder_made_before_the_first_run_is_listed_with_its_size_and_can_be_removed() {
    let repo = std::env::temp_dir().join(format!("tl-res-folders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    let p = parts_at(&repo, Arc::new(SqliteEventStore::in_memory().expect("store")), Arc::new(FakeTerminals::default()));
    let f = p.app.create_feature("Order export").expect("creates");
    assert!(p.app.worktrees().expect("lists").is_empty());
    std::fs::create_dir_all(repo.join(".threadline/worktrees").join(f.id.as_str())).expect("test folder");
    let list = p.app.worktrees().expect("lists");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].branch, "thread/feat-1-order-export");
    assert!(list[0].exists && !list[0].running);
    p.app.remove_worktree(&f.id).expect("removes");
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn ports_are_listed_by_feature_with_the_port_two_features_want_and_stop_goes_through_the_owner() {
    use tl_core::listening::{PortClaim, PortStarter, Proc, Reading, Socket};
    let p = parts();
    let own = 10;
    let apps = [p.app.clone()];
    assert!(!tl_app::resources::ports_view(&apps, own).available, "without lsof nothing can be listed");

    let one = p.app.create_feature("Cart count").expect("creates");
    let two = p.app.create_feature("Dark mode").expect("creates");
    p.app.start_preview(&one.id).expect("starts");
    p.app.start_preview(&two.id).expect("starts");
    let key = |id: &tl_core::FeatureId| format!("/repo#{id}#Preview");
    p.processes.finished.lock().expect("lock").push((key(&two.id), 1));
    p.processes.outputs.lock().expect("lock").push((key(&two.id), "Error: listen EADDRINUSE: address already in use :::9\n".into()));
    let proc = |pid, ppid, command: &str| Proc { pid, ppid, uptime_s: 5, command: command.into() };
    let sock = |pid, port| Socket { pid, process: "node".into(), host: "*".into(), port };
    *p.probes.listening.lock().expect("lock") = Some(Reading {
        procs: vec![proc(own, 1, "threadline-daemon"), proc(1000, own, "sh -c npm run dev"), proc(2000, 1000, "node server.mjs"), proc(3000, 1, "node /elsewhere/server.js"), proc(4000, 1, "python3 -m http.server 8000")],
        sockets: vec![sock(2000, 9), sock(3000, 5000), sock(4000, 8000)],
    });
    p.probes.dirs.lock().expect("lock").insert(3000, "/elsewhere".into());

    let view = tl_app::resources::ports_view(&apps, own);
    assert!(view.available);
    let rows: Vec<_> = view.items.iter().map(|i| (i.port, i.pid, i.feature.clone(), i.started_by, i.starter.as_str(), i.title.as_deref())).collect();
    assert_eq!(rows, vec![(9, 2000, Some(one.id.clone()), PortStarter::Preview, "npm run dev", Some(one.title.as_str()))], "another program's port is not listed");
    let conflict = &view.conflicts[0];
    assert_eq!(conflict.port, 9);
    assert_eq!(conflict.parties.iter().map(|x| (x.feature.clone(), x.claim)).collect::<Vec<_>>(), vec![(Some(one.id.clone()), PortClaim::Listening), (Some(two.id.clone()), PortClaim::Refused)]);
    assert_eq!(view.clone().only(Some("/repo"), Some(&two.id)).conflicts.len(), 1);

    assert!(tl_app::resources::stop_port(&apps, own, "/repo", Some(&one.id), 2000, 8).is_err(), "a port that isn't listed is never stopped");
    assert!(tl_app::resources::stop_port(&apps, own, "/repo", Some(&one.id), 4000, 8000).is_err(), "nor another program's process");
    tl_app::resources::stop_port(&apps, own, "/repo", Some(&one.id), 2000, 9).expect("stops");
    assert!(p.app.process(&one.id, tl_core::workspace::ProcessKind::Preview).is_none(), "the preview itself was stopped, so its pane says so");
    assert!(p.processes.terminated.lock().expect("lock").is_empty());
}
