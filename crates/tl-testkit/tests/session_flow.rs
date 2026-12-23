use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_app::session::SendOptions;
use tl_app::{App, Ports};
use tl_core::ports::AgentEvent;
use tl_core::{EnvSource, EventKind, FeatureGroup, ShipMethod, StageStatus};
use tl_store::SqliteEventStore;
use tl_testkit::{HeldAgent, FakeSystems, FakeCaptures, FakeChecks, FakeDesigns, FakePrs, FakeProject, FakeVcs, FixedClock, MemoryConfig, MemorySpecs, Prompts, ScriptedAgent};

fn app(script: Vec<AgentEvent>) -> (App, Prompts, Arc<Mutex<usize>>) {
    let (app, prompts, published, _, _) = app_parts(script);
    (app, prompts, published)
}

thread_local! {
    static TERMINALS: Arc<tl_testkit::FakeTerminals> = Arc::new(tl_testkit::FakeTerminals::default());
    static PROVIDER: Arc<tl_testkit::FakeProvider> = Arc::new(tl_testkit::FakeProvider::default());
    static VAULT: Arc<tl_testkit::FakeVault> = Arc::new(tl_testkit::FakeVault::default());
    static PROBES: Arc<tl_testkit::FakeProbes> = Arc::new(tl_testkit::FakeProbes::default());
    static SCAN: std::cell::RefCell<Option<tl_core::domains::DomainScan>> = const { std::cell::RefCell::new(None) };
    static HOOKS: std::cell::RefCell<Option<Arc<Hooks>>> = const { std::cell::RefCell::new(None) };
}

/// Lets a test write to a feature at a chosen moment of another write: as an event is published, or the next time the clock is read.
#[derive(Default)]
struct Hooks {
    on_event: Mutex<Option<tl_app::Publish>>,
    at_next_tick: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    clock: FixedClock,
}

impl tl_core::ports::Clock for Hooks {
    fn now_ms(&self) -> i64 {
        let due = self.at_next_tick.lock().expect("lock").take();
        if let Some(run) = due {
            run();
        }
        self.clock.now_ms()
    }
}

fn hooked_app(script: Vec<AgentEvent>) -> (App, Arc<Hooks>) {
    let hooks = Arc::new(Hooks::default());
    HOOKS.with(|h| *h.borrow_mut() = Some(hooks.clone()));
    (app(script).0, hooks)
}

type Parts = (App, Prompts, Arc<Mutex<usize>>, Arc<tl_testkit::FakeProcesses>, Arc<tl_testkit::MemoryRuns>);

fn app_parts(script: Vec<AgentEvent>) -> Parts {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    app_with(Arc::new(ScriptedAgent { script, prompts: prompts.clone() }), prompts)
}

fn app_parts_with(script: Vec<AgentEvent>, docs: Arc<tl_testkit::MemoryDocs>) -> Parts {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() }), Arc::new(Silent)];
    app_from(agents, prompts, Arc::new(tl_testkit::FakeDeployer::default()), docs, Arc::default(), None)
}

fn app_with(agent: Arc<dyn tl_core::ports::AgentDriver>, prompts: Prompts) -> Parts {
    app_with_deployer(agent, prompts, Arc::new(tl_testkit::FakeDeployer::default()))
}

fn app_with_deployer(agent: Arc<dyn tl_core::ports::AgentDriver>, prompts: Prompts, deployer: Arc<tl_testkit::FakeDeployer>) -> Parts {
    app_from(vec![agent], prompts, deployer, Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), None)
}

fn app_from(agents: Vec<Arc<dyn tl_core::ports::AgentDriver>>, prompts: Prompts, deployer: Arc<tl_testkit::FakeDeployer>, docs: Arc<tl_testkit::MemoryDocs>, files: Arc<tl_testkit::MemoryFiles>, accounts: Option<Arc<tl_testkit::MemoryAccounts>>) -> Parts {
    app_at(Path::new("/repo"), agents, prompts, deployer, docs, files, accounts, Arc::new(FakeVcs::default()), Arc::new(MemoryConfig::default()))
}

#[allow(clippy::too_many_arguments)]
fn app_at(repo: &Path, agents: Vec<Arc<dyn tl_core::ports::AgentDriver>>, prompts: Prompts, deployer: Arc<tl_testkit::FakeDeployer>, docs: Arc<tl_testkit::MemoryDocs>, files: Arc<tl_testkit::MemoryFiles>, accounts: Option<Arc<tl_testkit::MemoryAccounts>>, vcs: Arc<FakeVcs>, config: Arc<MemoryConfig>) -> Parts {
    let processes = Arc::new(tl_testkit::FakeProcesses::default());
    let runs = Arc::new(tl_testkit::MemoryRuns::default());
    let published = Arc::new(Mutex::new(0usize));
    let counter = published.clone();
    let hooks = HOOKS.with(|h| h.borrow_mut().take());
    let clock: Arc<dyn tl_core::ports::Clock> = match &hooks {
        Some(hooks) => hooks.clone(),
        None => Arc::new(FixedClock::default()),
    };
    let store = Arc::new(SqliteEventStore::in_memory().expect("store"));
    if let Some(scan) = SCAN.with(|s| s.borrow_mut().take()) {
        tl_core::ports::EventStore::set_domain_scan(store.as_ref(), &scan).expect("scan");
    }
    let ports = Ports {
        passages: Arc::new(tl_core::ports::NoPassages),
        records: tl_core::ports::in_repo(),
        capture: Arc::new(tl_testkit::MemoryCapture::default()),
        store,
        specs: Arc::new(MemorySpecs::default()),
        vcs,
        clock: clock.clone(),
        usage: Arc::new(match accounts {
            Some(files) => tl_app::usage::UsageBook::with_accounts(agents.clone(), clock, files),
            None => tl_app::usage::UsageBook::new(agents.clone(), clock),
        }),
        agents: agents.into(),
        checks: Arc::new(FakeChecks { ok: true }),
        prs: Arc::new(FakePrs),
        project: Arc::new(FakeProject::default()),
        config,
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: processes.clone(),
        issues: Arc::new(tl_testkit::FakeTrackers),
        maps: Arc::new(tl_testkit::MemoryMaps::default()),
        runs: runs.clone(),
        deployer,
        releases: Arc::new(tl_testkit::MemoryReleases::default()),
        browser: Arc::new(tl_testkit::FakeBrowser::default()),
        vault: VAULT.with(|v| v.clone()),
        redactor: Arc::new(tl_core::Redactor::default()),
        docs,
        files,
        terminals: TERMINALS.with(|t| t.clone()),
        providers: {
            let provider: Arc<dyn tl_core::ports::WorkspaceProvider> = PROVIDER.with(|p| p.clone());
            Arc::new(move || vec![provider.clone()])
        },
        computer: Arc::new(tl_testkit::MemoryComputerPrefs::default()),
        probes: PROBES.with(|p| p.clone()),
        agent_env: vec![("THREADLINE_SOCKET".into(), "/data/daemon.sock".into())],
    };
    let publish = Arc::new(move |event: &tl_core::Event| {
        if let Ok(mut n) = counter.lock() {
            *n += 1;
        }
        let hook = hooks.as_ref().and_then(|h| h.on_event.lock().expect("lock").clone());
        if let Some(hook) = hook {
            hook(event);
        }
    });
    (App::new(repo, ports, publish).expect("app"), prompts, published, processes, runs)
}

#[test]
fn building_requires_an_approved_spec() {
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Let customers pick a cancel reason").expect("creates");
    assert_eq!(f.id.as_str(), "FEAT-1");
    assert_eq!(f.group, FeatureGroup::NeedsYou);
    assert!(app.send_message(&f.id, "start", SendOptions::default()).is_err());
}

#[test]
fn a_full_run_records_the_thread_and_resumes_the_session() {
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Tool { name: "Edit".into(), target: "src/lib.rs".into() },
        AgentEvent::Text("Added the dialog.".into()),
        AgentEvent::Finished { ok: true, summary: Some("done".into()), duration_ms: 900, cost_usd: Some(0.02) },
    ];
    let (app, prompts, published) = app(script);
    let f = app.create_feature("Cancel reasons\nAsk why customers cancel").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    app.send_message(&f.id, "Now add a test", SendOptions::default()).expect("runs again");

    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.stages[2].status, StageStatus::Done);
    assert_eq!(view.stages[2].note, "1 file changed");
    assert_eq!(view.files.len(), 1);
    let prompts = prompts.lock().expect("lock");
    assert!(prompts[0].0.contains("Approved spec:"));
    assert_eq!(prompts[1], ("Now add a test".into(), Some("s-1".into())));
    let kinds: Vec<_> = app.thread(&f.id).expect("thread").into_iter().map(|e| e.kind).collect();
    assert!(kinds.iter().any(|k| matches!(k, EventKind::AgentText { text, .. } if text == "Added the dialog.")));
    assert_eq!(*published.lock().expect("lock"), kinds.len());
    assert!(app.file_diff(&f.id, "src/lib.rs").expect("diff").contains("+new"));
    assert!(app.file_diff(&f.id, "../etc/passwd").is_err());
}

#[test]
fn feature_numbers_increase() {
    let (app, _, _) = app(vec![]);
    app.create_feature("one").expect("one");
    let second = app.create_feature("two").expect("two");
    assert_eq!(second.id.as_str(), "FEAT-2");
    assert!(app.create_feature("   ").is_err());
}

fn built_app() -> (App, tl_core::FeatureId) {
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None },
    ];
    let (app, _, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    (app, f.id)
}

fn wait_for_checks(app: &App, id: &tl_core::FeatureId) -> tl_core::FeatureView {
    for _ in 0..100 {
        let view = app.feature(id).expect("loads");
        if view.checks.as_ref().is_some_and(|c| !c.running) {
            return view;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("checks never finished");
}

#[test]
fn a_new_feature_suggests_the_checks_command_last_run_here() {
    let (app, id) = built_app();
    app.run_checks(&id, "make check").expect("starts");
    wait_for_checks(&app, &id);
    let next = app.create_feature("Another").expect("creates");
    assert_eq!(app.suggest_checks(&next.id).expect("suggests").as_deref(), Some("make check"), "the command typed last time beats a guess");
}

#[test]
fn checks_then_merge_ships_the_feature() {
    let (app, id) = built_app();
    assert_eq!(app.suggest_checks(&id).expect("suggests").as_deref(), Some("cargo test"));
    app.run_checks(&id, "cargo test").expect("starts");
    let view = wait_for_checks(&app, &id);
    assert_eq!(view.checks.expect("checks").output, "ran cargo test");
    assert_eq!(view.stages[3].status, StageStatus::Done);
    assert_eq!(view.stages[4].status, StageStatus::NeedsYou);

    let options = app.ship_options(&id).expect("options");
    assert_eq!(options.target, "main");
    assert!(options.merge_blocked.is_none());
    let shipped = app.ship(&id, ShipMethod::Merge).expect("ships");
    assert_eq!(shipped.group, FeatureGroup::Shipped);
    assert_eq!(shipped.shipped.expect("record").commit, "m3rg3");
}

#[test]
fn checks_get_the_environment_and_secrets_stay_masked() {
    let (app, id) = built_app();
    let vault = VAULT.with(|v| v.clone());
    vault.files.lock().expect("files").push((".env.local".into(), "API_BASE_URL=http://localhost:8000\nSENTRY_DSN=https://dsn-FAKE-9f3a@sentry.test/1\n".into()));
    vault.op.lock().expect("op").insert("op://Dev/Stripe/key".into(), "sk_test_FROM_OP_42".into());
    app.env_set("STRIPE_SECRET_KEY", EnvSource::OnePassword, "op://Dev/Stripe/key").expect("links 1Password");
    app.env_set("DB_PASSWORD", EnvSource::Keychain, "hunter2-FAKE").expect("keeps the secret");
    app.env_set("MODE", EnvSource::Plain, "test").expect("sets a value");
    assert!(app.env_set("bad name", EnvSource::Plain, "x").is_err());
    let view = app.env_files(Some(&id), Some(vec![".env.local".into()])).expect("picks files");
    assert!(view.own_files);
    let shown: Vec<(&str, Option<&str>)> = view.rows.iter().map(|r| (r.name.as_str(), r.shown.as_deref())).collect();
    assert_eq!(
        shown,
        vec![
            ("API_BASE_URL", Some("http://localhost:8000")),
            ("SENTRY_DSN", None),
            ("STRIPE_SECRET_KEY", Some("op://Dev/Stripe/key")),
            ("DB_PASSWORD", None),
            ("MODE", Some("test")),
        ]
    );
    assert!(!serde_json::to_string(&view).expect("json").contains("hunter2-FAKE"));

    app.run_checks(&id, "npm test").expect("starts");
    let output = wait_for_checks(&app, &id).checks.expect("checks").output;
    assert!(output.contains("API_BASE_URL=http://localhost:8000") && output.contains("MODE=test"), "{output}");
    for secret in ["sk_test_FROM_OP_42", "hunter2-FAKE", "dsn-FAKE-9f3a"] {
        assert!(!output.contains(secret), "{secret} leaked: {output}");
    }
    assert!(output.contains("STRIPE_SECRET_KEY=••••••••"));

    app.send_message(&id, "the key is sk_test_FROM_OP_42", SendOptions::default()).expect("sends");
    let thread = serde_json::to_string(&app.thread(&id).expect("thread")).expect("json");
    assert!(!thread.contains("sk_test_FROM_OP_42") && !thread.contains("hunter2-FAKE"));

    app.env_remove("DB_PASSWORD").expect("removes");
    assert!(vault.secrets.lock().expect("secrets").is_empty());
}

#[test]
fn agents_get_only_the_variables_given_to_them_and_their_output_is_masked() {
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Text("Used dp_FAKE_DOPPLER_77 and hunter2-FAKE to call the API.".into()),
        AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None },
    ];
    let (app, _, _) = app(script);
    let vault = VAULT.with(|v| v.clone());
    vault.files.lock().expect("files").push((".env".into(), "API_BASE_URL=http://localhost:8000\nSESSION_SECRET=sess-FAKE-123\n".into()));
    vault.op.lock().expect("op").insert("op://Dev/Stripe/key".into(), "sk_test_FROM_OP_42".into());
    vault.op.lock().expect("op").insert("doppler://shop/dev/PAY_KEY".into(), "dp_FAKE_DOPPLER_77".into());
    app.env_files(None, Some(vec![".env".into()])).expect("files");
    app.env_set("STRIPE_SECRET_KEY", EnvSource::OnePassword, "op://Dev/Stripe/key").expect("1Password");
    app.env_set("PAY_KEY", EnvSource::Doppler, "doppler://shop/dev/PAY_KEY").expect("Doppler");
    app.env_set("DB_PASSWORD", EnvSource::Keychain, "hunter2-FAKE").expect("keychain");
    assert!(app.env_set("BAD", EnvSource::Doppler, "doppler://shop/PAY_KEY").is_err());
    let view = app.env_agents(None, "PAY_KEY", true).expect("gives one secret to agents");
    let agents: Vec<(&str, bool)> = view.rows.iter().map(|r| (r.name.as_str(), r.agents)).collect();
    assert_eq!(agents, vec![("API_BASE_URL", true), ("SESSION_SECRET", false), ("STRIPE_SECRET_KEY", false), ("PAY_KEY", true), ("DB_PASSWORD", false)]);

    let f = app.create_feature("Pay with a saved card").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    let env: Vec<(String, String)> = tl_testkit::AGENT_ENV.with(|e| e.borrow().clone()).into_iter().filter(|(k, _)| !k.starts_with("THREADLINE_") && k != "PATH").collect();
    let names: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names, vec!["API_BASE_URL", "PAY_KEY"]);
    assert_eq!(env[1].1, "dp_FAKE_DOPPLER_77");

    app.env_set("STRIPE_SECRET_KEY", EnvSource::Plain, "pk_test_public").expect("now plain");
    let thread = serde_json::to_string(&app.thread(&f.id).expect("thread")).expect("json");
    assert!(!thread.contains("dp_FAKE_DOPPLER_77") && !thread.contains("hunter2-FAKE"), "{thread}");
    assert!(thread.contains("Used •••••••• and •••••••• to call the API."));
}

#[test]
fn a_repository_on_an_ssh_host_gets_its_secrets_from_this_mac() {
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Text("Connected with hunter2-FAKE and sk_test_FROM_MAC_42.".into()),
        AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None },
    ];
    let (host, _, _) = app(script);
    let host_vault = VAULT.with(|v| v.clone());
    host.env_set("DB_PASSWORD", EnvSource::Keychain, "hunter2-FAKE").expect("keychain");
    host.env_set("STRIPE_SECRET_KEY", EnvSource::OnePassword, "op://Dev/Stripe/key").expect("1Password");
    host.env_agents(None, "DB_PASSWORD", true).expect("to agents");
    host.env_agents(None, "STRIPE_SECRET_KEY", true).expect("to agents");
    host_vault.secrets.lock().expect("secrets").clear();
    assert!(host.env_view(None).expect("view").rows.iter().find(|r| r.name == "DB_PASSWORD").expect("row").missing, "the host has no keychain value of its own");

    let mac = tl_testkit::FakeVault::default();
    mac.secrets.lock().expect("secrets").insert("DB_PASSWORD".into(), "hunter2-FAKE".into());
    mac.op.lock().expect("op").insert("op://Dev/Stripe/key".into(), "sk_test_FROM_MAC_42".into());
    let needs = host.env_needs();
    assert_eq!(needs, tl_core::EnvNeeds { keychain: vec!["DB_PASSWORD".into()], refs: vec!["op://Dev/Stripe/key".into()] });
    let (keychain, refs) = tl_app::workspace::secrets_to_lend(&mac, Path::new("ssh://box/repo"), &needs);
    host.env_lend(&keychain, &refs).expect("lends");
    assert!(!host.env_view(None).expect("view").rows.iter().any(|r| r.missing));

    let f = host.create_feature("Charge saved cards").expect("creates");
    host.approve_spec(&f.id).expect("approves");
    host.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    let env: Vec<(String, String)> = tl_testkit::AGENT_ENV.with(|e| e.borrow().clone()).into_iter().filter(|(k, _)| !k.starts_with("THREADLINE_") && k != "PATH").collect();
    assert_eq!(env, vec![("DB_PASSWORD".to_string(), "hunter2-FAKE".to_string()), ("STRIPE_SECRET_KEY".to_string(), "sk_test_FROM_MAC_42".to_string())]);
    let thread = serde_json::to_string(&host.thread(&f.id).expect("thread")).expect("json");
    assert!(thread.contains("Connected with •••••••• and ••••••••."), "{thread}");
}

#[test]
fn pull_requests_record_their_link() {
    let (app, id) = built_app();
    app.verify_qa(&id).expect("verifies");
    let shipped = app.ship(&id, ShipMethod::PullRequest).expect("ships");
    let record = shipped.shipped.expect("record");
    assert!(record.url.expect("url").contains("/pull/1"));
    assert_eq!(shipped.stages[4].note, "Pull request open");
}

#[test]
fn setup_detects_then_saves_the_team_config() {
    let (app, _, _) = app(vec![]);
    let report = app.setup_report().expect("report");
    assert!(!report.configured);
    assert_eq!(report.config.checks.as_deref(), Some("cargo test"));
    assert_eq!(report.config.preview.as_ref().expect("preview").url, "http://localhost:5173");
    assert_eq!(report.design.components.as_deref(), Some("src/ui"));

    let mut config = report.config.clone();
    config.checks = Some("  npm test ".into());
    let saved = app.save_config(&config).expect("saves");
    assert!(saved.configured);
    assert_eq!(saved.config.checks.as_deref(), Some("npm test"));
    let f = app.create_feature("Anything").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    assert_eq!(app.suggest_checks(&f.id).expect("suggests").as_deref(), Some("npm test"));

    let mut missing = saved.config.clone();
    missing.app = Some("no-such-folder".into());
    assert!(app.save_config(&missing).is_err(), "an app folder that isn't there is refused");
    let mut tidy = saved.config.clone();
    tidy.app = Some(" . ".into());
    tidy.ignore = vec![" frontend/** ".into(), String::new()];
    let saved = app.save_config(&tidy).expect("saves");
    assert_eq!(saved.config.app, None);
    assert_eq!(saved.config.ignore, vec!["frontend/**".to_string()]);
}

fn backend_scan(screens: u32) -> tl_core::domains::DomainScan {
    let endpoint = |method: &str, path: &str, file: &str| tl_core::domains::Endpoint { method: method.into(), path: path.into(), file: file.into(), line: 4, ..Default::default() };
    tl_core::domains::DomainScan {
        head: Some("abc".into()),
        endpoints: vec![endpoint("GET", "/orders", "app/orders/router.py"), endpoint("POST", "/orders", "app/orders/router.py"), endpoint("GET", "/customers", "app/customers/router.py")],
        folders: [("app/orders".to_string(), 4), ("app/customers".to_string(), 2)].into(),
        screens,
        scanned_ms: 1,
        ..Default::default()
    }
}

#[test]
fn a_backend_only_repository_skips_design_when_the_spec_names_no_screens() {
    use tl_core::domains::RepoKind;
    SCAN.with(|s| *s.borrow_mut() = Some(backend_scan(0)));
    let (app, _, _) = app(vec![]);
    assert_eq!(app.repo_kind(), RepoKind::Backend);
    assert_eq!(app.domains_view().expect("domains").kind, RepoKind::Backend, "the map and the rest ask the same function");

    let f = app.create_feature("Split the orders module\n\n## Screens\n- None\n\n## Done when\n- Tests pass\n").expect("creates");
    let approved = app.approve_spec(&f.id).expect("approves");
    assert_eq!(approved.stages[1].status, StageStatus::Skipped, "design is skipped on its own");
    assert_ne!(approved.stages[2].status, StageStatus::Waiting, "build doesn't wait for a design");

    let named = app.create_feature("Order receipt\n\n## Screens\n- New: Receipt\n\n## Done when\n- Shows the total\n").expect("creates");
    assert_eq!(app.approve_spec(&named.id).expect("approves").stages[1].status, StageStatus::NeedsYou, "a spec that names a screen still gets the design step");

    let screens = app.feature_screens(&f.id).expect("screens");
    assert_eq!(screens.kind, RepoKind::Backend);
    assert!(!screens.map_exists);

    SCAN.with(|s| *s.borrow_mut() = Some(backend_scan(3)));
    let (both, _, _) = self::app(vec![]);
    assert_eq!(both.repo_kind(), RepoKind::Both);
    let f = both.create_feature("Split the orders module\n\n## Done when\n- Tests pass\n").expect("creates");
    assert_eq!(both.approve_spec(&f.id).expect("approves").stages[1].status, StageStatus::NeedsYou, "a repository with screens keeps the design step");
}

#[test]
fn a_design_round_records_the_set_it_was_drawn_with() {
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    assert!(app.pick_design_set(&f.id, "nope").is_err(), "a set that isn't there can't be picked");
    assert_eq!(app.design_sets(Some(&f.id)).for_feature.as_deref(), Some("test"), "without a pick a feature uses the repository's default");
    let view = app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    assert_eq!(view.design.expect("design").rounds[0].set.as_deref(), Some("test"));
    let picked = app.pick_design_set(&f.id, "test").expect("picks");
    assert_eq!(picked.design_set.as_deref(), Some("test"));
    let asked = app.request_design(&f.id, "", SendOptions { design_set: Some("gone".into()), ..SendOptions::default() });
    assert_eq!(asked.expect("designs").design.expect("design").rounds[1].set.as_deref(), Some("test"), "a set that no longer exists falls back to the feature's");
}

#[test]
fn design_rounds_then_approval_hand_the_design_to_build() {
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None },
    ];
    let (app, prompts, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let view = app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    let design = view.design.expect("design");
    assert_eq!(design.screen, "cancel-reasons");
    assert_eq!(design.rounds[0].variants.len(), 2);
    assert_eq!(design.rounds[0].variants[0].path, "threadline/designs/cancel-reasons/v1/A.html");
    assert_eq!(view.stages[1].note, "Pick a design");

    app.send_message(&f.id, "Make B calmer", SendOptions::default()).expect("revises");
    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.design.as_ref().expect("design").rounds.len(), 2, "messages during design start a new round");
    assert!(prompts.lock().expect("lock")[1].0.contains("previous options are in threadline/designs/cancel-reasons/v1"));

    app.approve_design(&f.id, 2, "B").expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    let last = prompts.lock().expect("lock").last().cloned().expect("prompt");
    assert!(last.0.contains("Approved design: threadline/designs/cancel-reasons/v2/B.html"));
    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.stages[1].status, StageStatus::Done);
    assert_eq!(view.stages[2].status, StageStatus::Done);
    assert!(app.design_file(&f.id, "../secrets").is_err());

    let library = app.design_library().expect("library");
    assert_eq!(library.len(), 1);
    assert_eq!(library[0].versions.len(), 2);
    assert!(app.capture_screen("cancel-reasons", "http://localhost:5173").is_ok());
    assert!(app.capture_screen("nope", "http://localhost:5173").is_err());
}

#[test]
fn building_without_designing_skips_design() {
    let (app, _, _) = app(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Quick fix").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Just build it", SendOptions::default()).expect("builds");
    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.stages[1].status, StageStatus::Skipped);
}

#[test]
fn design_system_edits_need_a_managed_system_and_fixes_start_a_feature() {
    let (app, _, _) = app(vec![]);
    let token = tl_core::TokenValue { name: "--brand".into(), value: "#E8590C".into() };
    assert!(app.save_design_tokens(std::slice::from_ref(&token)).is_err(), "your own token files are never rewritten");
    app.fork_design_system("carbon", "Acme").expect("forks");
    let saved = app.save_design_tokens(&[token]).expect("saves");
    assert_eq!(saved.tokens[0].value, "#E8590C");
    let fix = app.fix_off_system().expect("starts a feature");
    assert!(fix.spec.contains("#222222 in src/App.tsx:3 (closest token: --ink)"));
}

#[test]
fn spec_review_questions_block_approval_until_answered() {
    let reply = "One gap.\n```questions\n[{\"id\":\"q1\",\"question\":\"Should the reason be required?\",\"options\":[\"Yes\",\"No\"]}]\n```";
    let (app, prompts, _) = app(vec![AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Cancel reasons").expect("creates");
    assert!(f.spec.contains("## Done when"));
    let view = app.review_spec(&f.id).expect("reviews");
    assert!(prompts.lock().expect("lock")[0].0.contains("Do not change any files"));
    assert_eq!(view.questions.len(), 1);
    assert!(app.approve_spec(&f.id).is_err(), "open questions block approval");
    let view = app.answer_question(&f.id, "q1", "Yes").expect("answers");
    assert!(view.spec.contains("## Decisions\n- Should the reason be required? → Yes"));
    app.approve_spec(&f.id).expect("approves once answered");
    assert_eq!(view.stages[2].status, StageStatus::Waiting);
}

const TWO_QUESTIONS: &str = "Two gaps.\n```questions\n[{\"id\":\"q1\",\"question\":\"Ask before removing the last item?\",\"options\":[\"No\",\"Yes\"]},{\"id\":\"q2\",\"question\":\"Can it be undone?\",\"options\":[\"Yes\",\"No\"]}]\n```";

#[test]
fn two_answers_written_at_once_both_reach_the_spec() {
    let (app, hooks) = hooked_app(vec![AgentEvent::Finished { ok: true, summary: Some(TWO_QUESTIONS.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Remove an item").expect("creates");
    app.review_spec(&f.id).expect("reviews");
    let (other, id) = (app.clone(), f.id.clone());
    *hooks.on_event.lock().expect("lock") = Some(Arc::new(move |event: &tl_core::Event| {
        if matches!(&event.kind, EventKind::SpecAnswered { id: q, .. } if q == "q1") {
            other.answer_question(&id, "q2", "Yes").expect("the second answer, in the middle of the first");
        }
    }));
    app.answer_question(&f.id, "q1", "No").expect("answers");
    let spec = app.feature(&f.id).expect("loads").spec;
    assert!(spec.contains("- Ask before removing the last item? → No"), "{spec}");
    assert!(spec.contains("- Can it be undone? → Yes"), "{spec}");
    assert_eq!(spec.matches("## Decisions").count(), 1, "{spec}");
}

#[test]
fn an_answer_landing_as_an_edit_is_written_is_kept() {
    let (app, hooks) = hooked_app(vec![AgentEvent::Finished { ok: true, summary: Some(TWO_QUESTIONS.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Remove an item").expect("creates");
    let base = app.review_spec(&f.id).expect("reviews").spec;
    let (other, id) = (app.clone(), f.id.clone());
    *hooks.at_next_tick.lock().expect("lock") = Some(Box::new(move || {
        other.answer_question(&id, "q1", "No").expect("an answer, between the edit's read and its write");
    }));
    let typed = base.replace("## Done when\n- ", "## Done when\n- The line is gone");
    let spec = app.edit_spec(&f.id, &typed, Some(&base)).expect("edits").spec;
    assert!(spec.contains("- The line is gone"), "{spec}");
    assert!(spec.contains("- Ask before removing the last item? → No"), "{spec}");
}

#[test]
fn text_typed_over_an_older_spec_keeps_what_was_added_since() {
    let (app, _, _) = app(vec![AgentEvent::Finished { ok: true, summary: Some(TWO_QUESTIONS.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Remove an item").expect("creates");
    let base = app.review_spec(&f.id).expect("reviews").spec;
    app.answer_question(&f.id, "q1", "No").expect("answers");
    let typed = base.replace("## Done when\n- ", "## Done when\n- The line is gone");
    let spec = app.edit_spec(&f.id, &typed, Some(&base)).expect("edits").spec;
    assert!(spec.contains("- The line is gone") && spec.contains("- Ask before removing the last item? → No"), "{spec}");
    let plain = app.edit_spec(&f.id, "Remove an item\n", None).expect("edits").spec;
    assert_eq!(plain, "Remove an item\n", "without a base the text is taken as written");
}

#[test]
fn a_one_line_request_becomes_a_drafted_spec_with_questions() {
    let reply = "Drafted.\n```spec\nLow-stock alerts\n\n## Problem\nPeople find out late.\n\n## Done when\n- Says how many are left\n\n## Screens\n- Product\n```\n```questions\n[{\"id\":\"q1\",\"question\":\"Per size?\",\"options\":[\"Yes\",\"No\"]}]\n```";
    let (app, prompts, _) = app(vec![AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Low-stock alerts").expect("creates");
    let view = app.draft_spec(&f.id).expect("drafts");
    let prompt = &prompts.lock().expect("lock")[0].0;
    assert!(prompt.contains("```spec") && prompt.contains("Do not change any files"));
    assert!(view.spec.starts_with("Low-stock alerts\n\n## Problem"), "{}", view.spec);
    assert_eq!(view.criteria, vec!["Says how many are left"]);
    assert_eq!(view.questions.len(), 1);
    assert!(app.draft_spec(&f.id).is_err(), "a written spec is reviewed, not drafted again");
}

#[test]
fn a_failed_spec_draft_asks_nothing_and_says_it_failed() {
    let (app, _, _) = app(vec![AgentEvent::Finished { ok: false, summary: Some("Not signed in".into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Low-stock alerts").expect("creates");
    let view = app.draft_spec(&f.id).expect("starts");
    assert!(!kinds(&app, &f.id).iter().any(|k| matches!(k, EventKind::SpecQuestions { .. })), "a failed run found nothing, so it can't say it found no gaps");
    assert_eq!(view.last_run.expect("run").ok, Some(false));
    assert!(view.spec.starts_with("Low-stock alerts"));
}

#[test]
fn build_replies_report_progress_per_criterion() {
    let reply = "Done.\n```criteria\n[{\"criterion\":\"People pick a reason\",\"status\":\"done\",\"note\":\"\"}]\n```";
    let (app, prompts, _) = app(vec![AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Cancel reasons\n\n## Done when\n- People pick a reason\n").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let view = app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    assert!(prompts.lock().expect("lock")[0].0.contains("```criteria"));
    let progress = view.progress.expect("progress");
    assert_eq!(progress.items[0].status, tl_core::CriterionState::Done);
    app.verify_spec(&f.id).expect("verifies");
}

#[test]
fn a_report_on_a_nested_done_when_is_recorded_one_line_per_item() {
    let reply = "Done.\n```criteria\n[{\"criterion\":\"The export respects the active filters\",\"status\":\"todo\",\"note\":\"date range is ignored\"},{\"criterion\":\"Orders export as CSV\",\"status\":\"done\",\"note\":\"text/csv\"}]\n```";
    let (app, prompts, _) = app(vec![AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Export orders\n\n## Done when\n- Orders export as CSV\n  - One row per order\n  - Dates are ISO 8601\n- The export respects the active filters\n  - Status filter\n").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let view = app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    let prompt = prompts.lock().expect("lock")[0].0.clone();
    assert!(prompt.contains("each of these 2 \"Done when\" items") && prompt.contains(&format!("- [{}] Orders export as CSV\n    One row per order", view.done_when.items[0].id)), "{prompt}");
    assert_eq!((view.done_when.met, view.done_when.total), (1, 2));
    assert_eq!(view.done_when.items[1].note, "date range is ignored");
    let recorded = kinds(&app, &f.id).into_iter().find_map(|k| match k {
        EventKind::CriteriaReport { items, .. } => Some(items),
        _ => None,
    });
    let recorded = recorded.expect("a report");
    assert_eq!(recorded.iter().map(|i| i.criterion.as_str()).collect::<Vec<_>>(), vec!["Orders export as CSV", "The export respects the active filters"]);
    assert_eq!(recorded[0].id, view.done_when.items[0].id);
    let draft = app.pr_draft(&f.id).expect("drafts");
    assert!(draft.body.contains("- [x] Orders export as CSV\n- [ ] The export respects the active filters"), "{}", draft.body);
}

#[test]
fn terminal_preview_and_attachments() {
    let (app, prompts, _) = app(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Cancel reasons").expect("creates");
    assert!(app.run_command(&f.id, "  ").is_err());
    let view = app.run_command(&f.id, "npm test").expect("runs");
    assert_eq!(view.command, "npm test");
    assert!(app.start_preview(&f.id).is_err(), "needs a preview command first");
    assert!(app.open_terminal(&f.id, true).is_err(), "nothing to resume before the agent starts");
    app.open_terminal(&f.id, false).expect("opens a plain terminal");
    app.approve_spec(&f.id).expect("approves");
    let options = SendOptions { attachments: vec!["/tmp/shots/login.png".into()], ..SendOptions::default() };
    app.send_message(&f.id, "Match this screenshot", options).expect("sends");
    let prompt = prompts.lock().expect("lock")[0].0.clone();
    assert!(prompt.contains("Attached files") && prompt.contains("/tmp/shots/login.png"));
}

/// Answers each run with the next reply, last one first.
struct Replies(Mutex<Vec<String>>);

impl tl_core::ports::AgentDriver for Replies {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Replies"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        tl_core::ports::Detection { agent: "claude_code".into(), label: "Replies".into(), installed: true, version: None, live_input: false }
    }
    fn start(&self, _req: tl_core::ports::RunRequest, sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        let summary = self.0.lock().expect("lock").pop();
        sink(AgentEvent::Finished { ok: true, summary, duration_ms: 10, cost_usd: None });
        Ok(Box::new(Never))
    }
}

#[test]
fn drafts_describe_the_change_not_the_last_reply() {
    let repo = std::env::temp_dir().join(format!("tl-draft-words-{}", std::process::id()));
    std::fs::create_dir_all(repo.join(".threadline/worktrees/FEAT-1")).expect("folder");
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let table = "Every test passed, and no code was changed.\n\n| Run | Result |\n|---|---|\n| unit | 42 passed |";
    let agent: Arc<dyn tl_core::ports::AgentDriver> = Arc::new(Replies(Mutex::new(vec![table.to_string(), "Moved the order helpers into totals and tax modules.".to_string()])));
    let vcs = Arc::new(FakeVcs::default());
    *vcs.subjects.lock().expect("lock") = ["feat: export orders", "fix: round totals", "refactor: move the tax table"].map(String::from).to_vec();
    let (app, ..) = app_at(&repo, vec![agent], prompts, Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), None, vcs.clone(), Arc::new(MemoryConfig::default()));
    let f = app.create_feature("Split the order helpers into modules\nThe order helpers sit in one long file.\n\n## Done when\n- Totals and tax each have a module\n").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    app.send_message(&f.id, "Run every test and show me a table", SendOptions::default()).expect("runs the tests");

    let draft = app.commit_draft(&f.id).expect("draft");
    assert_eq!(draft, "refactor: split the order helpers into modules\n\nThe order helpers sit in one long file.\n\n1 file changed (1 modified) in src, +4 -1.");
    let pr = app.pr_draft(&f.id).expect("pull request text");
    assert!(pr.body.contains("## What changed\n\nMoved the order helpers into totals and tax modules."), "{}", pr.body);
    assert!(!pr.body.contains("no code was changed") && !pr.body.contains('|'), "{}", pr.body);

    let report = app.report(tl_core::report::Period::ThisWeek);
    let item = report.done.iter().chain(&report.doing).find(|i| i.key == f.id.to_string()).expect("the feature is in the report");
    assert_eq!(item.summary, "Moved the order helpers into totals and tax modules. 1 file in src.");
    assert!(!report.markdown.contains("no code was changed"), "{}", report.markdown);
}

#[test]
fn pull_request_text_status_feedback_and_repush() {
    let reply = "Added reasons.\n```criteria\n[{\"criterion\":\"People pick a reason\",\"status\":\"done\"}]\n```";
    let (app, prompts, _) = app(vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 1, cost_usd: None },
    ]);
    let f = app.create_feature("Cancel reasons\n\n## Done when\n- People pick a reason\n").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    let draft = app.pr_draft(&f.id).expect("drafts");
    assert!(draft.body.contains("## What changed\n\nAdded reasons.") && draft.body.contains("- [x] People pick a reason"), "{}", draft.body);
    assert!(!draft.body.contains("```criteria"));
    assert!(app.pr_status(&f.id).is_err(), "no pull request yet");
    let custom = tl_core::PrDraft { title: "Reasons for cancelling".into(), body: "Short body".into() };
    let shipped = app.ship_with(&f.id, ShipMethod::PullRequest, Some(custom)).expect("opens");
    let url = shipped.shipped.and_then(|s| s.url).expect("url");
    let status = app.pr_status(&f.id).expect("status");
    assert_eq!(status.url, url);
    app.pr_feedback(&f.id).expect("sends feedback");
    let last = prompts.lock().expect("lock").last().expect("prompt").0.clone();
    assert!(last.contains("Failing checks") && last.contains("style.css:4"));
    let again = app.ship(&f.id, ShipMethod::PullRequest).expect("pushes again");
    assert_eq!(again.shipped.and_then(|s| s.url), Some(url), "reuses the open pull request");
}

#[test]
fn finished_work_lists_the_build_and_the_merge_newest_first() {
    let (app, _, _, id) = shipped_with("Done.", false);
    let done = app.finished().expect("lists");
    let kinds: Vec<_> = done.iter().map(|f| (f.kind, f.ok, f.feature.clone())).collect();
    assert_eq!(kinds, vec![(tl_core::housekeeping::FinishedKind::Merged, true, Some(id.clone())), (tl_core::housekeeping::FinishedKind::Build, true, Some(id))]);
    assert_eq!(done[0].title, "Fast mode");
    assert_eq!(done[0].detail, "main");
    assert_ne!(done[0].key, done[1].key);
}

#[test]
fn worktrees_can_be_kept_removed_and_come_back() {
    let (app, id) = built_app();
    let list = app.worktrees().expect("lists");
    assert_eq!(list.len(), 1);
    app.keep_worktree(&id, true).expect("keeps");
    assert!(app.worktrees().expect("lists")[0].kept);
    assert!(app.remove_worktree(&id).is_err(), "kept folders stay");
    app.keep_worktree(&id, false).expect("unkeeps");
    app.remove_worktree(&id).expect("removes");
    let runs = app.runs(None, &tl_core::cost::PriceTable::standard()).expect("runs");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].ok, Some(true));
}

#[test]
fn features_start_from_issues_and_close_them() {
    let (app, _, _) = app(vec![AgentEvent::Session("s".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let issue = app.issues(tl_core::IssueSource::Github, "").expect("lists").remove(0);
    let f = app.feature_from_issue(issue).expect("creates");
    assert_eq!(f.title, "Cancel reasons");
    assert!(f.spec.contains("From GitHub #7"));
    assert_eq!(f.issue.as_ref().map(|i| i.key.as_str()), Some("#7"));
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    assert!(app.pr_draft(&f.id).expect("drafts").body.ends_with("Closes #7"));
}

#[test]
fn the_map_drafts_saves_runs_and_shows_what_changed_a_screen() {
    let (app, id) = built_app();
    let empty = app.feature_map().expect("map");
    assert!(!empty.exists);
    let draft = app.draft_map().expect("drafts");
    assert_eq!(draft.areas[0].screens[0].journeys[0].command.as_deref(), Some("cargo test"));
    let view = app.save_map(&draft).expect("saves");
    assert!(view.exists);
    let screen = &view.screens[0];
    assert!(screen.changed_by.iter().any(|c| c.feature == id), "the built feature touched src/");
    assert_eq!(screen.health, tl_core::map::Health::Changing);
    let ran = app.run_screen("home").expect("runs");
    assert_eq!(ran.screens[0].health, tl_core::map::Health::Running);
    let mut twice = draft.clone();
    twice.areas[0].screens.push(draft.areas[0].screens[0].clone());
    assert!(app.save_map(&twice).is_err(), "ids must be unique");
}

#[test]
fn an_imported_image_becomes_a_design_to_approve() {
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Login screen").expect("creates");
    assert!(app.import_design(&f.id, "/tmp/Login.png").is_err(), "the spec comes first");
    app.approve_spec(&f.id).expect("approves");
    let view = app.import_design(&f.id, "/tmp/Login.png").expect("imports");
    let round = &view.design.as_ref().expect("design").rounds[0];
    assert_eq!(round.variants[0].title, "A · Login");
    let approved = app.approve_design(&f.id, round.round, "A").expect("approves the image");
    assert!(approved.design.expect("design").approved.is_some());
}

#[test]
fn a_design_starts_from_an_image_and_keeps_it_to_compare() {
    let (app, prompts, _) = app(vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Checkout").expect("creates");
    assert!(app.design_from_image(&f.id, "/tmp/Checkout.png", "", SendOptions::default()).is_err(), "the spec comes first");
    app.approve_spec(&f.id).expect("approves");
    assert!(app.design_from_image(&f.id, "/tmp/notes.pdf", "", SendOptions::default()).is_err(), "only images");
    assert!(app.design_image_ready(&f.id).expect("ready").ready());
    let view = app.design_from_image(&f.id, "/tmp/Checkout.png", "", SendOptions::default()).expect("starts");
    let round = &view.design.as_ref().expect("design").rounds[0];
    assert_eq!(round.source.as_deref(), Some("/tmp/Checkout.png"));
    assert_eq!(round.brief, "From Checkout");
    assert!(!round.variants.is_empty());
    let prompt = prompts.lock().expect("lock").last().expect("prompt").0.clone();
    assert!(prompt.contains("Start from this image: /tmp/Checkout.png"), "{prompt}");
    assert!(prompt.contains("threadline/designs/checkout/v1/A.html"), "{prompt}");
    assert!(app.design_image(&f.id, "/etc/hosts.png").is_err(), "only the feature's own images");

    app.approve_design(&f.id, 1, "A").expect("approves");
    let again = app.design_from_image(&f.id, "/tmp/Sketch.jpg", "Dense table", SendOptions::default()).expect("opens design again for a new image");
    let design = again.design.expect("design");
    assert_eq!(design.rounds.len(), 2);
    assert_eq!(design.rounds[1].brief, "Dense table");
    assert!(design.approved.is_none() || design.rounds[1].source.is_some());
    assert!(prompts.lock().expect("lock").last().expect("prompt").0.contains("My direction:\nDense table"));
}

#[test]
fn design_can_reopen_after_building_and_the_next_build_follows_it() {
    let (app, prompts, _) = app(vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Tutor screen").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    assert_eq!(app.feature(&f.id).expect("loads").stages[1].status, StageStatus::Skipped);
    let reopened = app.reopen_design(&f.id).expect("reopens");
    assert_eq!(reopened.stages[1].status, StageStatus::NeedsYou);
    assert!(app.reopen_design(&f.id).is_err(), "already open");
    let view = app.import_design(&f.id, "/tmp/Tutor.png").expect("adds a design");
    let round = view.design.as_ref().expect("design").rounds.last().expect("round").round;
    let approved = app.approve_design(&f.id, round, "A").expect("approves");
    assert!(approved.design_to_build);
    app.send_message(&f.id, "Update the screen", SendOptions::default()).expect("builds again");
    let last = prompts.lock().expect("lock").last().expect("prompt").0.clone();
    assert!(last.starts_with("(The design for this feature changed."), "{last}");
    assert!(!app.feature(&f.id).expect("loads").design_to_build);
}

#[test]
fn design_prompt_points_at_existing_screens_ui_kit_and_reference_shots() {
    let (app, prompts, _) = app(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Tutor screen").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let options = SendOptions { attachments: vec!["/tmp/shots/self-leader.png".into()], ..SendOptions::default() };
    app.request_design(&f.id, "", options).expect("designs");
    let prompt = prompts.lock().expect("lock").last().expect("prompt").0.clone();
    assert!(prompt.contains("closest to this feature"), "{prompt}");
    assert!(prompt.contains("UI kit: @acme/ui"), "{prompt}");
    assert!(prompt.contains("- /tmp/shots/self-leader.png"), "{prompt}");
    assert!(prompt.contains("threadline:reference"), "{prompt}");
}

#[test]
fn a_map_run_keeps_its_evidence_and_sends_a_failed_step_back() {
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, prompts, _, processes, runs) = app_parts(script);
    app.save_config(&tl_core::RepoConfig { auto_runs: Some(false), ..tl_core::RepoConfig::default() }).expect("saves");
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");

    app.run_screen("home").expect("runs");
    let env = processes.envs.lock().expect("lock").last().cloned().expect("env");
    let var = |k: &str| env.iter().find(|e| e.0 == k).map(|e| e.1.clone());
    let dir = var("THREADLINE_RUN_DIR").expect("run dir");
    assert!(dir.starts_with("/repo/.threadline/runs/"));
    assert_eq!(var("THREADLINE_SCREEN").as_deref(), Some("home"));
    app.run_screen("home").expect("asking again while it runs is no error");
    assert_eq!(processes.started.lock().expect("lock").len(), 1, "one run of a screen at a time");
    assert_eq!(app.running_map_runs(), 1, "a journey run counts as work in progress");
    let id = dir.rsplit('/').next().expect("id").to_string();
    assert!(app.screen_runs("home", None).expect("runs")[0].running());

    runs.files.lock().expect("lock").extend([
        ((id.clone(), "manifest.json".into()), r#"{"target":"iPhone","steps":[{"journey":"home","name":"Opens","status":"pass","screenshot":"1.jpg"},{"journey":"home","name":"Shows the total","status":"fail","detail":"Total not found","screenshot":"2.jpg"}]}"#.into()),
        ((id.clone(), "2.jpg".into()), "data:image/jpeg;base64,AA==".into()),
    ]);
    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 0));
    assert_eq!(app.running_map_runs(), 0, "a finished run no longer holds updates back");
    let view = app.feature_map().expect("map");
    let latest = view.screens[0].latest.as_ref().expect("latest run");
    assert_eq!((latest.steps, latest.steps_passed, latest.passed), (2, 1, false), "a failed step fails the run even with exit 0");
    assert_eq!(latest.cover.as_deref(), Some("2.jpg"));
    assert_eq!(view.screens[0].health, tl_core::map::Health::Failing);
    let recorded = app.screen_runs("home", None).expect("runs");
    assert_eq!(recorded[0].target, "iPhone");
    assert!(app.run_file(&id, "2.jpg").expect("file").starts_with("data:image/jpeg"));

    assert!(app.send_back_step("home", &id, 0).is_err(), "only failed steps go back");
    app.send_back_step("home", &id, 1).expect("sends");
    let sent = prompts.lock().expect("lock").last().map(|p| p.0.clone()).expect("prompt");
    assert!(sent.contains("Shows the total") && sent.contains("Total not found"), "{sent}");
    assert!(sent.contains(&format!("{dir}/2.jpg")), "the screenshot goes with it: {sent}");
}

#[test]
fn a_map_read_while_a_run_starts_does_not_take_it_for_one_left_over() {
    let (app, _, _, processes, _) = app_parts(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    let reader = app.clone();
    let read = Arc::new(Mutex::new(None::<std::thread::JoinHandle<()>>));
    let slot = read.clone();
    *processes.before_start.lock().expect("lock") = Some(Box::new(move || {
        let reader = reader.clone();
        let handle = std::thread::spawn(move || {
            let _ = reader.screen_runs("home", None);
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        *slot.lock().expect("lock") = Some(handle);
    }));
    app.run_screen("home").expect("runs");
    *processes.before_start.lock().expect("lock") = None;
    if let Some(h) = read.lock().expect("lock").take() {
        h.join().expect("read");
    }
    let run = app.screen_runs("home", None).expect("runs").remove(0);
    assert!(!run.interrupted && run.running(), "the run is still going: {run:?}");
}

#[test]
fn a_running_map_run_shows_its_progress_then_keeps_the_recording() {
    let (app, _, _, processes, runs) = app_parts(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    app.run_screen("home").expect("runs");
    let dir = processes.envs.lock().expect("lock").last().cloned().expect("env").into_iter().find(|e| e.0 == "THREADLINE_RUN_DIR").expect("dir").1;
    let id = dir.rsplit('/').next().expect("id").to_string();

    let write = |json: &str| {
        let mut files = runs.files.lock().expect("lock");
        files.retain(|f| f.0 .1 != "manifest.json");
        files.push(((id.clone(), "manifest.json".into()), json.into()));
    };
    write(
        r#"{"steps":[{"name":"Opens","status":"pass"}],"current":{"name":"Shows the total"},"pending":[{"name":"Saves"}],"live":"live.jpg"}"#,
    );
    let run = app.screen_runs("home", None).expect("runs").remove(0);
    assert!(run.running());
    assert_eq!(run.steps.len(), 1);
    assert_eq!(run.current.as_ref().map(|s| s.name.as_str()), Some("Shows the total"));
    assert_eq!((run.pending.len(), run.live.as_deref()), (1, Some("live.jpg")));

    write(
        r#"{"steps":[{"name":"Opens","status":"pass"},{"name":"Shows the total","status":"pass"},{"name":"Saves","status":"pass"}],"video":"run.mp4"}"#,
    );
    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 0));
    let done = app.screen_runs("home", None).expect("runs").remove(0);
    assert!(done.passed());
    assert_eq!((done.current, done.pending.len(), done.live), (None, 0, None), "progress goes away when the run ends");
    assert_eq!(done.video.as_deref(), Some("run.mp4"));
}

#[test]
fn finished_runs_keep_recordings_only_where_useful_and_pinned_runs_stay() {
    let (app, _, _, processes, runs) = app_parts(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    let mb = |n: usize| "x".repeat(n * 1024 * 1024);
    let mut ids = Vec::new();
    for i in 0..5 {
        app.run_screen("home").expect("runs");
        let dir = processes.envs.lock().expect("lock").last().cloned().expect("env").into_iter().find(|e| e.0 == "THREADLINE_RUN_DIR").expect("dir").1;
        let id = dir.rsplit('/').next().expect("id").to_string();
        let status = if i == 1 { "fail" } else { "pass" };
        {
            let mut files = runs.files.lock().expect("lock");
            files.push(((id.clone(), "manifest.json".into()), format!(r#"{{"steps":[{{"name":"Opens","status":"{status}","screenshot":"1.jpg"}}],"video":"run.mp4"}}"#)));
            files.push(((id.clone(), "1.jpg".into()), "jpg".into()));
            files.push(((id.clone(), "run.mp4".into()), mb(30)));
            files.push(((id.clone(), "raw.mp4".into()), mb(60)));
        }
        let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
        processes.finished.lock().expect("lock").push((key, if i == 1 { 1 } else { 0 }));
        let listed = app.screen_runs("home", None).expect("runs");
        assert!(listed.iter().all(|r| !r.running()));
        ids.push(id);
        if i == 0 {
            app.pin_run(&ids[0], true).expect("pins");
        }
    }
    let has = |id: &str, name: &str| runs.files.lock().expect("lock").iter().any(|f| f.0 .0 == id && f.0 .1 == name);
    assert!(ids.iter().all(|id| !has(id, "raw.mp4")), "leftover recordings go when the run ends");
    let with_video: Vec<bool> = ids.iter().map(|id| has(id, "run.mp4")).collect();
    assert_eq!(with_video, vec![true, true, false, true, true], "pinned, newest failure and newest two");
    let listed = app.screen_runs("home", None).expect("runs");
    let third = listed.iter().find(|r| r.id == ids[2]).expect("kept");
    assert_eq!((third.video.as_deref(), third.video_cleared, has(&ids[2], "1.jpg")), (None, true, true), "screenshots stay");

    let view = app.storage();
    assert_eq!((view.runs, view.pinned, view.settings.keep_videos, view.settings.cap_mb), (5, 1, 2, 1024));
    assert_eq!(view.video_bytes, 4 * 30 * 1024 * 1024);

    let view = app.set_storage_settings(tl_core::storage::StorageSettings { keep_videos: 1, cap_mb: 100 }).expect("saves");
    assert!(view.total_bytes <= 100 * 1024 * 1024, "under the cap: {view:?}");
    assert!(has(&ids[0], "run.mp4"), "a pinned run keeps its recording");
    assert_eq!(ids.iter().map(|id| has(id, "run.mp4")).collect::<Vec<_>>(), vec![true, true, false, false, true], "keep one: the newest, plus the newest failure");
    let left: Vec<String> = app.screen_runs("home", None).expect("runs").into_iter().map(|r| r.id).collect();
    assert!(left.contains(&ids[0]) && left.contains(&ids[1]) && left.contains(&ids[4]), "pinned, newest failure and newest pass stay: {left:?}");

    app.pin_run(&ids[0], false).expect("unpins");
    let view = app.set_storage_settings(tl_core::storage::StorageSettings { keep_videos: 0, cap_mb: 0 }).expect("saves");
    assert_eq!(view.settings.cap_mb, 100, "kept in range");
    assert!(app.pin_run("nope", true).is_err());
}

#[test]
fn a_run_that_names_a_simulator_shows_it_as_video_until_it_ends() {
    const UDID: &str = "2FAD9002-0EAB-4645-A2C9-7E8761629074";
    let (app, _, _, processes, runs) = app_parts(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    runs.devices.lock().expect("lock").push(UDID.into());
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    app.run_screen("home").expect("runs");
    let dir = processes.envs.lock().expect("lock").last().cloned().expect("env").into_iter().find(|e| e.0 == "THREADLINE_RUN_DIR").expect("dir").1;
    let id = dir.rsplit('/').next().expect("id").to_string();
    let write = |json: String| {
        let mut files = runs.files.lock().expect("lock");
        files.retain(|f| f.0 .1 != "manifest.json");
        files.push(((id.clone(), "manifest.json".into()), json));
    };

    write(r#"{"steps":[],"target":"iPhone 17 Pro","live":"live.jpg","device":"0000AAAA-0000-0000-0000-000000000000"}"#.into());
    let run = app.screen_runs("home", None).expect("runs").remove(0);
    assert_eq!(run.stream, None, "a device this Mac can't see keeps the screenshots");

    write(format!(r#"{{"steps":[],"live":"live.jpg","device":"{UDID}"}}"#));
    let run = app.screen_runs("home", None).expect("runs").remove(0);
    let stream = run.stream.expect("video");
    assert_eq!((stream.kind.as_str(), run.live.as_deref()), ("h264", Some("live.jpg")), "the screenshot stays for when video can't play");

    write(format!(r#"{{"steps":[],"stream":{{"kind":"mjpeg","url":"http://127.0.0.1:81/s"}},"device":"{UDID}"}}"#));
    assert_eq!(app.screen_runs("home", None).expect("runs").remove(0).stream.map(|s| s.kind).as_deref(), Some("mjpeg"), "the command's own stream comes first");

    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 0));
    assert_eq!(app.screen_runs("home", None).expect("runs").remove(0).stream, None);
}

#[test]
fn a_map_run_another_service_started_is_left_to_it_not_finished_with_this_ones_result() {
    let (app, _, _, processes, runs) = app_parts(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    app.run_screen("home").expect("runs");
    let (key, _, command) = processes.started.lock().expect("lock").last().cloned().expect("started");
    let own = app.screen_runs("home", None).expect("runs").remove(0);
    assert_eq!(own.service, Some(std::process::id()), "the run names the service that started it");
    processes.finished.lock().expect("lock").push((key, 1));
    assert_eq!(app.screen_runs("home", None).expect("runs")[0].exit_code, Some(1));

    let other = tl_core::evidence::MapRun { id: "9999999-home".into(), screen: "home".into(), command, started_ms: own.started_ms + 1, service: Some(4242), ..Default::default() };
    tl_core::ports::MapRuns::save(runs.as_ref(), Path::new("/repo"), &other).expect("saves");
    processes.services.lock().expect("lock").push(4242);
    let seen = app.screen_runs("home", None).expect("runs").into_iter().find(|r| r.id == other.id).expect("listed");
    assert!(seen.running() && !seen.interrupted, "left for the service that started it, not finished with this one's exit code");

    processes.services.lock().expect("lock").clear();
    let gone = app.screen_runs("home", None).expect("runs").into_iter().find(|r| r.id == other.id).expect("listed");
    assert!(gone.interrupted && gone.exit_code.is_none(), "once that service is gone, the run ended unseen: {gone:?}");
}

#[test]
fn a_map_run_that_found_no_journey_file_is_not_finished_work() {
    let (app, _, _, _, runs) = app_parts(vec![]);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock").as_millis() as i64;
    let ran = |id: &str, output: &str| tl_core::evidence::MapRun { id: id.into(), screen: "home".into(), command: "node j.mjs".into(), started_ms: now - 10, finished_ms: Some(now), exit_code: Some(1), output: output.into(), ..Default::default() };
    tl_core::ports::MapRuns::save(runs.as_ref(), Path::new("/repo"), &ran("1-home", "Error: Cannot find module '/repo/j.mjs'")).expect("saves");
    tl_core::ports::MapRuns::save(runs.as_ref(), Path::new("/repo"), &ran("2-home", "AssertionError: total is 0")).expect("saves");
    let keys: Vec<_> = app.finished().expect("lists").into_iter().map(|f| f.key).collect();
    assert_eq!(keys, vec!["map#2-home".to_string()], "only the run that reached its journey: {keys:?}");
}

const DOCS_REPLY: &str = "Updated the guide.\n```docs\n[{\"path\": \"docs/guide.md\", \"reason\": \"Mention the fast flag\", \"edits\": [{\"find\": \"Run it.\", \"replace\": \"Run it with --fast.\"}]}]\n```";

/// Shipped with automatic doc drafts off, then a draft started by hand.
fn shipped_with_docs(reply: &str) -> (App, Prompts, Arc<tl_testkit::MemoryDocs>, tl_core::FeatureId) {
    let (app, prompts, docs, id) = shipped_with(reply, false);
    app.draft_docs(&id).expect("drafts by hand");
    (app, prompts, docs, id)
}

fn shipped_with(reply: &str, auto: bool) -> (App, Prompts, Arc<tl_testkit::MemoryDocs>, tl_core::FeatureId) {
    let docs = Arc::new(tl_testkit::MemoryDocs::with(&[("README.md", "# Shop\n"), ("docs/guide.md", "# Guide\n\nRun it.\nSee `src/lib.rs`.\n"), ("src/notes.md", "not a doc")]));
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 5, cost_usd: Some(0.03) }];
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() }), Arc::new(Silent)];
    let files = Arc::new(tl_testkit::MemoryFiles::with(&[("src/lib.rs", "pub fn run() {}"), ("README.md", "# Shop\n"), ("docs/guide.md", "")]));
    let (app, prompts, _, _, _) = app_from(agents, prompts, Arc::new(tl_testkit::FakeDeployer::default()), docs.clone(), files, None);
    app.save_config(&tl_core::RepoConfig { docs_drafts: (!auto).then_some(false), no_feature_docs: true, ..tl_core::RepoConfig::default() }).expect("saves");
    let f = app.create_feature("Fast mode").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    app.ship(&f.id, ShipMethod::Merge).expect("ships");
    (app, prompts, docs, f.id)
}

#[test]
fn shipping_drafts_doc_changes_that_can_be_dismissed_restored_and_accepted_into_a_docs_feature() {
    let (app, prompts, docs, id) = shipped_with_docs(DOCS_REPLY);
    let view = app.docs_view().expect("docs");
    assert_eq!(view.docs.iter().map(|d| d.path.as_str()).collect::<Vec<_>>(), vec!["README.md", "docs/guide.md"]);
    assert_eq!(view.pending.len(), 1);
    let change = &view.pending[0].change;
    assert_eq!((change.path.as_str(), change.reason.as_str()), ("docs/guide.md", "Mention the fast flag"));
    assert_eq!(change.after, "# Guide\n\nRun it with --fast.\nSee `src/lib.rs`.\n");
    let draft_prompt = prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(draft_prompt.contains("has shipped") && draft_prompt.contains("- docs/guide.md · Guide") && !draft_prompt.contains("src/notes.md"));

    assert!(app.dismiss_doc_change(&id, "docs/guide.md").expect("dismisses").pending[0].dismissed);
    assert!(!app.restore_doc_change(&id, "docs/guide.md").expect("restores").pending[0].dismissed);

    let target = app.accept_doc_change(&id, "docs/guide.md", Some("# Guide\n\nRun it fast.\n".into())).expect("accepts");
    assert_ne!(target.id, id);
    assert_eq!(target.stages.iter().map(|s| s.status).collect::<Vec<_>>()[..4], [StageStatus::Done, StageStatus::Skipped, StageStatus::Done, StageStatus::Done]);
    assert_eq!(docs.files.lock().expect("lock").get("docs/guide.md").map(String::as_str), Some("# Guide\n\nRun it fast.\n"));
    assert!(docs.writes.lock().expect("lock")[0].0.ends_with(target.id.as_str()), "written in the docs feature's folder");
    assert!(app.docs_view().expect("docs").pending.is_empty());
    assert!(app.accept_doc_change(&id, "docs/guide.md", None).is_err(), "accepted changes are gone");

    let before = prompts.lock().expect("lock").len();
    app.ship(&target.id, ShipMethod::Merge).expect("ships the docs");
    assert_eq!(prompts.lock().expect("lock").len(), before, "a docs update doesn't draft more doc changes");
    assert!(app.draft_docs(&target.id).is_err());
}

#[test]
fn a_doc_that_changed_since_the_draft_is_not_overwritten() {
    let (app, _, docs, id) = shipped_with_docs(DOCS_REPLY);
    docs.files.lock().expect("lock").insert("docs/guide.md".into(), "# Guide\n\nRewritten.\n".into());
    assert!(app.accept_doc_change(&id, "docs/guide.md", None).is_err());
    let again = app.draft_docs(&id).expect("drafts again");
    assert!(again.pending.is_empty(), "the new draft's edit doesn't match the rewritten doc");
    assert_eq!(again.drafts[0].state, tl_core::DraftState::NothingToChange);
}

#[test]
fn a_reply_without_doc_changes_shows_as_a_failed_draft() {
    let (app, _, _, id) = shipped_with_docs("I looked around.");
    let view = app.docs_view().expect("docs");
    assert!(view.pending.is_empty());
    assert_eq!((view.drafts[0].feature.clone(), view.drafts[0].state), (id, tl_core::DraftState::Failed));
    assert!(view.drafts[0].note.as_deref().is_some_and(|n| n.contains("I looked around.")));
}

#[test]
fn after_a_ship_the_docs_it_touches_are_drafted_into_a_docs_feature_ready_to_ship() {
    let (app, prompts, docs, id) = shipped_with(DOCS_REPLY, true);
    let all: Vec<_> = prompts.lock().expect("lock").iter().filter(|p| !p.0.starts_with("Tidy this project")).cloned().collect();
    assert_eq!(all.len(), 2, "the build and one doc draft");
    let draft = &all[1].0;
    assert!(draft.contains("- docs/guide.md · Guide") && !draft.contains("- README.md"), "only the doc that names src/lib.rs");
    let view = app.docs_view().expect("docs");
    assert!(view.pending.is_empty(), "collected without a review per doc");
    assert_eq!(view.ready.len(), 1);
    assert_eq!(view.ready[0].paths, vec!["docs/guide.md".to_string()]);
    assert_ne!(view.ready[0].feature, id);
    assert_eq!(docs.files.lock().expect("lock").get("docs/guide.md").map(String::as_str), Some("# Guide\n\nRun it with --fast.\nSee `src/lib.rs`.\n"));
    assert!(docs.writes.lock().expect("lock")[0].0.ends_with(view.ready[0].feature.as_str()), "written in the docs feature's folder, not the checkout");
}

fn docs_app(files: &[(&str, &str)], reply: &str) -> (App, Prompts, Arc<tl_testkit::MemoryDocs>) {
    let docs = Arc::new(tl_testkit::MemoryDocs::with(files));
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 5, cost_usd: None }];
    let (app, prompts, _, _, _) = app_parts_with(script, docs.clone());
    app.save_config(&tl_core::RepoConfig::default()).expect("saves");
    (app, prompts, docs)
}

#[test]
fn an_agent_sorts_the_docs_no_rule_places_once_per_text() {
    let reply = "Sorted.\n```sort\n[{\"path\": \"notes.md\", \"kind\": \"runbook\", \"area\": null, \"summary\": \"How to restore last night's backup.\"}]\n```";
    let (app, prompts, docs) = docs_app(&[("README.md", "# Shop\n"), ("notes.md", "Some notes.\n")], reply);
    let view = app.docs_view().expect("docs");
    assert_eq!(view.health.unsorted, 1);
    let sorted = app.sort_docs().expect("sorts");
    let notes = sorted.docs.iter().find(|d| d.path == "notes.md").expect("notes");
    assert_eq!((notes.kind, notes.placed, notes.summary.as_str()), (tl_core::doc_index::DocKind::Runbook, tl_core::doc_index::Placed::Agent, "How to restore last night's backup."));
    let sort = prompts.lock().expect("lock").iter().find(|p| p.0.contains("Sort these project docs")).expect("sort prompt").0.clone();
    assert!(sort.contains("### notes.md") && !sort.contains("### README.md"));
    let saved = docs.index.lock().expect("lock").clone().expect("index saved");
    assert!(saved.docs.iter().any(|e| e.path == "notes.md" && e.sorted_hash.is_some()));
    assert!(app.sort_docs().is_err(), "nothing left to sort");
}

#[test]
fn a_repository_with_a_map_and_no_docs_gets_starter_docs_ready_to_ship() {
    let reply = "Drafted.\n```docs\n[{\"path\": \"README.md\", \"reason\": \"A first README\", \"content\": \"# Shop\\n\"}, {\"path\": \"docs/areas/checkout.md\", \"reason\": \"Checkout\", \"content\": \"# Checkout\\n\"}]\n```";
    let (app, prompts, _) = docs_app(&[], reply);
    let map = tl_core::map::FeatureMap { areas: vec![tl_core::map::MapArea { name: "Checkout".into(), screens: vec![tl_core::map::MapScreen { id: "cart".into(), name: "Cart".into(), route: "/cart".into(), ..Default::default() }] }] };
    app.save_map(&map).expect("saves");
    let view = app.docs_view().expect("docs");
    assert!(prompts.lock().expect("lock").iter().any(|p| p.0.contains("almost no docs") && p.0.contains("Checkout · Cart")));
    let view = if view.ready.is_empty() { app.docs_view().expect("docs") } else { view };
    assert_eq!(view.ready.len(), 1);
    assert_eq!(view.ready[0].paths, vec!["README.md".to_string(), "docs/areas/checkout.md".to_string()]);
    app.forget_docs_for_tests();
    assert_eq!(app.docs_view().expect("docs").ready.len(), 1, "started once");
    assert_eq!(prompts.lock().expect("lock").iter().filter(|p| p.0.contains("almost no docs")).count(), 1);
}

#[test]
fn doc_drafts_after_ship_can_be_turned_off_but_started_by_hand() {
    let (app, prompts, _, id) = shipped_with(DOCS_REPLY, false);
    assert_eq!(prompts.lock().expect("lock").len(), 1, "only the build ran");
    let view = app.docs_view().expect("docs");
    assert!(view.pending.is_empty());
    assert_eq!(view.sources.iter().map(|s| s.feature.clone()).collect::<Vec<_>>(), vec![id.clone()]);
    let drafted = app.draft_docs(&id).expect("drafts by hand");
    assert_eq!(drafted.pending.len(), 1);
}

#[test]
fn doc_drafts_are_listed_with_agent_runs_but_accepted_edits_are_not() {
    let (app, _, _, id) = shipped_with_docs(DOCS_REPLY);
    app.accept_doc_change(&id, "docs/guide.md", None).expect("accepts");
    let runs = app.runs(None, &tl_core::cost::PriceTable::standard()).expect("runs");
    let docs: Vec<_> = runs.iter().filter(|r| r.purpose == tl_core::RunPurpose::Docs).collect();
    assert_eq!(docs.len(), 1);
    assert_eq!((docs[0].feature.clone(), docs[0].ok, docs[0].duration_ms, docs[0].cost_usd), (Some(id), Some(true), Some(5), Some(0.03)));
    assert!(runs.iter().all(|r| r.agent != "threadline"));
    assert_eq!(runs.len(), 2, "the build and the doc draft");
}

/// An agent that starts and never answers, like a run that gets stopped.
struct Silent;

struct Never;
impl tl_core::ports::RunHandle for Never {
    fn cancel(&self) {}
}

impl tl_core::ports::AgentDriver for Silent {
    fn id(&self) -> &'static str {
        "silent"
    }
    fn label(&self) -> &'static str {
        "Silent"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        tl_core::ports::Detection { agent: "silent".into(), label: "Silent".into(), installed: true, version: None, live_input: false }
    }
    fn start(&self, _req: tl_core::ports::RunRequest, _sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        Ok(Box::new(Never))
    }
}

#[test]
fn a_stopped_doc_draft_is_not_left_running_in_the_run_list() {
    let (app, _, _, id) = shipped_with(DOCS_REPLY, false);
    let config = |agent: &str| tl_core::RepoConfig { agent: Some(agent.into()), ..tl_core::RepoConfig::default() };
    app.save_config(&config("silent")).expect("saves");
    app.draft_docs(&id).expect("starts");
    let docs = |app: &App| app.runs(None, &tl_core::cost::PriceTable::standard()).expect("runs").into_iter().filter(|r| r.purpose == tl_core::RunPurpose::Docs).map(|r| r.ok).collect::<Vec<_>>();
    assert_eq!(docs(&app), vec![None]);
    app.stop_run(&id).expect("stops");
    assert_eq!(docs(&app), vec![Some(false)]);
    app.save_config(&config("claude_code")).expect("saves");
    app.draft_docs(&id).expect("drafts again");
    assert_eq!(docs(&app), vec![Some(true), Some(false)]);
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

fn put_files(runs: &tl_testkit::MemoryRuns, id: &str, files: &[(&str, &str)]) {
    runs.files.lock().expect("lock").extend(files.iter().map(|(n, body)| ((id.to_string(), n.to_string()), body.to_string())));
}

#[test]
fn after_a_build_changed_screens_run_in_the_feature_folder_and_compare_with_the_last_pass() {
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _, processes, runs) = app_parts(script);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");

    app.run_screen("home").expect("runs on the repository");
    let base = app.screen_runs("home", None).expect("runs")[0].id.clone();
    put_files(&runs, &base, &[
        ("manifest.json", r#"{"steps":[{"journey":"home","name":"Opens","status":"pass","screenshot":"1.png"},{"journey":"home","name":"Shows the total","status":"pass","screenshot":"2.png"},{"journey":"home","name":"Saves","status":"pass"}]}"#),
        ("1.png", "gray:10"),
        ("2.png", "gray:10"),
    ]);
    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 0));
    assert!(app.screen_runs("home", None).expect("runs")[0].passed());

    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    wait_until("the auto-run to start", || processes.started.lock().expect("lock").iter().any(|s| s.0.ends_with("#FEAT-1")));
    let (key, dir, _) = processes.started.lock().expect("lock").last().cloned().expect("started");
    assert!(dir.ends_with(".threadline/worktrees/FEAT-1"), "runs in the feature folder: {}", dir.display());
    let queue = app.queue_view();
    assert!(queue.current.as_ref().is_some_and(|q| q.auto && q.screen == "home"));
    assert!(app.run_feature_screens(&f.id).expect("asks again").queue.waiting.is_empty(), "a screen already queued isn't queued twice");

    let run = app.screen_runs("home", Some(&f.id)).expect("runs").remove(0);
    assert!(run.auto && run.running());
    put_files(&runs, &run.id, &[
        ("manifest.json", r#"{"steps":[{"journey":"home","name":"Opens","status":"pass","screenshot":"1.png"},{"journey":"home","name":"Shows the total","status":"pass","screenshot":"2.png"},{"journey":"home","name":"Pays","status":"fail"}]}"#),
        ("1.png", "gray:12"),
        ("2.png", "gray:200"),
    ]);
    processes.finished.lock().expect("lock").push((key, 0));
    wait_until("the queue to empty", || app.queue_view().current.is_none());

    let view = app.feature(&f.id).expect("loads");
    let check = view.screen_checks.first().expect("screen check recorded");
    assert_eq!((check.screen.as_str(), check.passed, check.auto, check.steps, check.steps_passed), ("home", false, true, 3, 2));
    let screens = app.feature_screens(&f.id).expect("screens");
    assert_eq!(screens.screens[0].runs.len(), 1, "only this feature's runs");
    let (before, after) = (screens.screens[0].before.as_ref().expect("before"), screens.screens[0].after.as_ref().expect("after"));
    assert_eq!((before.id.as_str(), after.id.as_str()), (base.as_str(), run.id.as_str()), "before is the repository's run, after the feature's");
    assert_eq!((after.steps, after.steps_passed, after.cover.as_deref()), (3, 2, Some("2.png")), "the cover is the last screenshot");
    assert!(screens.screens[0].journeys.is_empty() && !screens.screens[0].added);
    assert!(screens.auto_runs);
    let map = app.feature_map().expect("map");
    assert_eq!(map.screens[0].latest.as_ref().map(|l| l.id.as_str()), Some(base.as_str()), "the map shows the repository's own runs");

    let compared = app.compare_run("home", &run.id).expect("compares");
    assert_eq!(compared.baseline.as_ref().map(|b| b.id.as_str()), Some(base.as_str()));
    let changes: Vec<_> = compared.pairs.iter().map(|p| p.change).collect();
    use tl_core::StepChange::*;
    assert_eq!(changes, vec![Same, Screen, New, Gone]);
    assert_eq!(compared.pairs[0].screen_change, Some(0.0), "a small shift in gray is noise");
    assert!(app.compare_run("home", &base).expect("compares").baseline.is_none(), "nothing passed before the first run");

    let visual = screens.screens[0].visual.as_ref().expect("compared with the repository");
    assert_eq!((visual.kind, visual.base.as_deref()), (tl_core::visual::VisualKind::Changed, Some(base.as_str())));
    assert_eq!(visual.lead().map(|s| (s.step.as_str(), s.after.as_deref())), Some(("Shows the total", Some("2.png"))), "the most changed step leads");
    assert_eq!(app.screen_runs("home", Some(&f.id)).expect("runs")[0].visual.as_ref(), Some(visual), "kept with the feature's run");
    let badge = map.screens[0].changed_by.iter().find(|c| c.feature == f.id).and_then(|c| c.visual.as_ref()).expect("the map card's badge");
    assert_eq!((badge.kind, badge.run.as_str()), (tl_core::visual::VisualKind::Changed, run.id.as_str()));
    let shown = app.screen_visual("home", &f.id).expect("reads").expect("captured");
    assert_eq!((shown.run.as_str(), shown.name.as_str()), (run.id.as_str(), "Home"));

    app.run_screen("home").expect("runs on the repository again");
    let newer = app.screen_runs("home", None).expect("runs")[0].id.clone();
    put_files(&runs, &newer, &[("manifest.json", r#"{"steps":[{"journey":"home","name":"Opens","status":"pass","screenshot":"1.png"},{"journey":"home","name":"Shows the total","status":"pass","screenshot":"2.png"}]}"#), ("1.png", "gray:12"), ("2.png", "gray:200")]);
    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 0));
    let again = app.screen_visual("home", &f.id).expect("reads").expect("captured");
    assert_eq!(again.visual.base.as_deref(), Some(newer.as_str()), "compared again with the newer capture on the repository");
    assert_eq!(again.visual.kind, tl_core::visual::VisualKind::Same, "the repository now looks like the feature");

    let pack = app.review_pack(&f.id).expect("packs");
    assert_eq!((pack.feature.id.clone(), pack.asked.as_str()), (f.id.clone(), "Cancel reasons"));
    assert_eq!(pack.replay.as_ref().map(|r| r.id.as_str()), Some(run.id.as_str()), "the feature's newest run with screenshots");
    assert_eq!(pack.screens.screens[0].visual.as_ref().map(|v| v.kind), Some(tl_core::visual::VisualKind::Same));
}

#[test]
fn queued_and_running_screen_checks_can_be_cancelled() {
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _, processes, _) = app_parts(script);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    app.save_config(&tl_core::RepoConfig { auto_runs: Some(false), ..tl_core::RepoConfig::default() }).expect("turns auto-runs off");
    let mut ids = Vec::new();
    for title in ["Cancel reasons", "Coupons"] {
        let f = app.create_feature(title).expect("creates");
        app.approve_spec(&f.id).expect("approves");
        app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
        ids.push(f.id);
    }
    app.run_feature_screens(&ids[0]).expect("queues");
    app.run_feature_screens(&ids[1]).expect("queues");
    wait_until("the first run to start", || !processes.started.lock().expect("lock").is_empty());
    let queue = app.queue_view();
    assert_eq!(queue.waiting.len(), 1);

    let queue = app.cancel_screen_run(Some(&ids[1]), "home");
    assert!(queue.waiting.is_empty(), "a waiting run is taken off");
    app.cancel_screen_run(Some(&ids[0]), "home");
    wait_until("the queue to empty", || app.queue_view().current.is_none());
    assert_eq!(processes.started.lock().expect("lock").len(), 0, "the running command was stopped");
    let run = app.screen_runs("home", Some(&ids[0])).expect("runs").remove(0);
    assert!(run.interrupted, "kept as stopped");
    assert!(app.feature(&ids[0]).expect("loads").screen_checks.is_empty(), "a stopped run is no failure to warn about");
    assert!(app.screen_runs("home", Some(&ids[1])).expect("runs").is_empty(), "the cancelled one never ran");
}

#[test]
fn run_all_goes_screen_by_screen_and_keeps_how_each_went() {
    use tl_core::map::{FeatureMap, Journey, MapArea, MapScreen};
    use tl_core::{BatchOutcome as O, RunScope};
    let (app, _, _, processes, _) = app_parts(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let screen = |id: &str, command: Option<&str>| MapScreen {
        id: id.into(),
        name: id.to_uppercase(),
        route: format!("/{id}"),
        files: vec![format!("src/{id}.js")],
        journeys: vec![Journey { name: "Opens".into(), command: command.map(String::from), ..Journey::default() }],
        ..MapScreen::default()
    };
    let map = FeatureMap { areas: vec![MapArea { name: "App".into(), screens: vec![screen("a", Some("run a")), screen("b", Some("run b")), screen("c", Some("run c")), screen("d", None)] }] };
    app.save_map(&map).expect("saves");
    assert!(app.run_all(RunScope::Failing).is_err(), "nothing is failing yet");

    let queue = app.run_all(RunScope::All).expect("starts");
    let batch = queue.batch.expect("batch");
    assert_eq!(batch.items.iter().map(|i| i.screen.as_str()).collect::<Vec<_>>(), ["a", "b", "c"], "a screen without a command is left out");
    assert!(app.run_all(RunScope::All).is_err(), "one Run all at a time");
    let started = |n: usize| { let p = processes.clone(); move || p.started.lock().expect("lock").len() >= n };
    let finish = |code: i32| {
        let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
        processes.finished.lock().expect("lock").push((key, code));
    };
    wait_until("a to start", started(1));
    assert_eq!(app.queue_view().current.map(|c| c.screen).as_deref(), Some("a"));
    let view = app.feature_map().expect("map");
    assert!(view.screens.iter().find(|s| s.id == "a").and_then(|s| s.running.as_ref()).is_some(), "the running screen says so");
    app.run_screen("a").expect("asking for a running screen is no error");
    assert_eq!(processes.started.lock().expect("lock").len(), 1, "and starts nothing more");
    finish(0);
    wait_until("b to start", started(2));
    finish(1);
    wait_until("c to start", started(3));
    let queue = app.stop_run_all();
    assert!(queue.batch.as_ref().is_some_and(|b| b.stopped));
    wait_until("Run all to end", || app.queue_view().batch.is_some_and(|b| b.finished_ms.is_some()));
    let b = app.queue_view().batch.expect("kept");
    assert_eq!(b.items.iter().map(|i| i.outcome).collect::<Vec<_>>(), [Some(O::Passed), Some(O::Failed), Some(O::Stopped)]);
    assert!(b.items[1].run.is_some(), "a failing screen links to its run");

    let again = app.run_all(RunScope::Failing).expect("failing only");
    assert_eq!(again.batch.expect("batch").items.iter().map(|i| i.screen.as_str()).collect::<Vec<_>>(), ["b"]);
    wait_until("b to start again", || {
        let last = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).unwrap_or_default();
        last.ends_with("#map#b") && !processes.finished.lock().expect("lock").iter().any(|f| f.0 == last)
    });
    finish(0);
    wait_until("it to end", || app.queue_view().batch.is_some_and(|b| b.finished_ms.is_some()));
    assert_eq!(app.queue_view().batch.expect("kept").count(O::Passed), 1);
    assert!(app.clear_batch().batch.is_none());
}

#[test]
fn auto_runs_stay_off_when_the_repository_turns_them_off() {
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _, processes, _) = app_parts(script);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    app.save_config(&tl_core::RepoConfig { auto_runs: Some(false), ..tl_core::RepoConfig::default() }).expect("turns auto-runs off");
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(processes.started.lock().expect("lock").is_empty());
    assert!(!app.feature_screens(&f.id).expect("screens").auto_runs);
    app.run_feature_screens(&f.id).expect("runs on request");
    wait_until("the run to start", || !processes.started.lock().expect("lock").is_empty());
}

#[test]
fn auto_runs_are_on_until_turned_off_and_never_pile_up() {
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _, processes, _) = app_parts(script);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    let f = app.create_feature("Cancel reasons").expect("creates");
    assert!(app.feature_screens(&f.id).expect("screens").auto_runs, "on without a setting");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    wait_until("the auto-run to start", || processes.started.lock().expect("lock").iter().any(|s| s.0.ends_with("#FEAT-1")));
    wait_until("the build to end", || app.feature(&f.id).expect("loads").last_run.is_some_and(|r| !r.running));
    app.send_message(&f.id, "Build it again", SendOptions::default()).expect("builds again");
    wait_until("the second build to end", || app.feature(&f.id).expect("loads").last_run.is_some_and(|r| !r.running));
    std::thread::sleep(std::time::Duration::from_millis(100));
    let queue = app.queue_view();
    assert!(queue.current.as_ref().is_some_and(|q| q.auto) && queue.waiting.is_empty(), "one run per feature: {queue:?}");
    assert_eq!(processes.started.lock().expect("lock").iter().filter(|s| s.0.ends_with("#FEAT-1")).count(), 1);
}

#[test]
fn auto_runs_wait_while_the_mac_is_short_on_memory() {
    PROBES.with(|p| p.strained.store(true, std::sync::atomic::Ordering::SeqCst));
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _, processes, _) = app_parts(script);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    std::thread::sleep(std::time::Duration::from_millis(150));
    assert!(processes.started.lock().expect("lock").is_empty());
    assert!(app.queue_view().current.is_none());
}

#[test]
fn a_missing_tool_asks_to_be_fixed_instead_of_failing_the_auto_run() {
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _, processes, _) = app_parts(script);
    let map = app.draft_map().expect("drafts");
    let command = map.areas.iter().flat_map(|a| &a.screens).find(|s| s.id == "home").and_then(|s| s.command()).expect("home has a journey command");
    let program = command.split_whitespace().next().expect("program").to_string();
    app.save_map(&map).expect("saves");
    PROBES.with(|p| p.set(tl_core::blocker::Probe::Cli { name: program.clone() }, tl_core::blocker::ProbeState::Missing));
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    wait_until("it to ask for the tool", || {
        app.queue_view().ready.is_some_and(|r| matches!(&r.goal, tl_core::ready::ReadyGoal::Feature { feature, .. } if *feature == f.id) && r.items.iter().any(|i| i.id == format!("cli:{program}")))
    });
    assert!(processes.started.lock().expect("lock").iter().all(|s| !s.0.ends_with("#FEAT-1")), "no run fails on a missing {program}");
}

fn deploy_waits(app: &App, config: &mut tl_core::RepoConfig) {
    if let Some(d) = config.deploy.as_mut() {
        d.environments[0].deploy = "deploy staging and wait".into();
    }
    app.save_config(config).expect("saves");
}

fn wait_release(app: &App, id: u32, state: tl_core::ReleaseState) -> tl_core::Release {
    for _ in 0..300 {
        if let Some(r) = app.releases().expect("releases").releases.into_iter().find(|r| r.id == id && r.state == state) {
            return r;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("release {id} never reached {state:?}: {:?}", app.releases().expect("releases").releases.iter().find(|r| r.id == id));
}

#[test]
fn a_release_deploys_smoke_runs_waits_for_approval_and_rolls_back() {
    use tl_core::release::{DeployConfig, EnvKind, Environment};
    use tl_core::{ReleaseKind, ReleaseState, StepState};
    let deployer = Arc::new(tl_testkit::FakeDeployer::default());
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let script = vec![AgentEvent::Session("s".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }];
    let (app, _, _, _, runs) = app_with_deployer(Arc::new(ScriptedAgent { script, prompts: prompts.clone() }), prompts, deployer.clone());
    let f = app.create_feature("Cancel reasons\nAsk why people cancel.\n\n## Done when\n- A reason is required\n\n## Decisions\n- A fixed list").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    app.ship(&f.id, ShipMethod::Merge).expect("ships");

    assert!(app.start_release("x").is_err(), "no environments yet");
    let env = |name: &str, kind, deploy: &str, url: &str| Environment { name: name.into(), kind, deploy: deploy.into(), url: url.into(), health: (kind == EnvKind::Staging).then(|| "curl -fsS \"$THREADLINE_BASE_URL\"".into()) };
    let mut deploy = DeployConfig {
        build: Some("make build".into()),
        environments: vec![
            env("staging", EnvKind::Staging, "deploy staging", "http://localhost:8401"),
            env("production", EnvKind::Production, "deploy prod", "http://localhost:8402"),
            env("preview", EnvKind::Preview, "deploy preview", "http://localhost:8500/{branch}"),
        ],
    };
    let mut config = app.setup_report().expect("report").config;
    config.deploy = Some(deploy.clone());
    app.save_config(&config).expect("saves");
    app.env_set("DEPLOY_TOKEN", tl_core::EnvSource::Keychain, "dtok-FAKE-991").expect("keeps the deploy secret");
    let mut map = app.draft_map().expect("drafts");
    map.areas[0].screens[0].journeys[0].command = Some("sh smoke.sh".into());
    app.save_map(&map).expect("saves map");

    let draft = app.release_draft().expect("drafts");
    assert_eq!(draft.features, vec![f.id.clone()]);
    assert!(draft.note.contains("## Cancel reasons (FEAT-1)") && draft.note.contains("- A fixed list"));
    let view = app.start_release(&draft.note).expect("starts");
    assert_eq!(view.smoke_screens, 1);
    let r1 = wait_release(&app, 1, ReleaseState::WaitingForUser);
    let states: Vec<_> = r1.steps.iter().map(|s| (s.kind, s.environment.clone().unwrap_or_default(), s.state)).collect();
    assert_eq!(states.iter().filter(|s| s.2 == StepState::Passed).count(), 4, "build, then staging deploy, health and smoke: {states:?}");
    assert!(r1.steps.iter().filter(|s| s.production).all(|s| s.state == StepState::Waiting));
    let ran = deployer.ran.lock().expect("lock").clone();
    let smoke = ran.iter().find(|r| r.1 == "sh smoke.sh").expect("smoke ran");
    assert_eq!(smoke.0, Path::new("/repo"), "journeys run from the repository, like map runs");
    assert!(smoke.2.contains(&("THREADLINE_BASE_URL".into(), "http://localhost:8401".into())));
    assert!(smoke.2.iter().any(|(k, _)| k == "THREADLINE_RUN_DIR"));
    let deploy_env = &ran.iter().find(|r| r.1 == "deploy staging").expect("deployed").2;
    assert!(deploy_env.contains(&("THREADLINE_REF".into(), r1.commit.clone())));
    assert!(deploy_env.contains(&("DEPLOY_TOKEN".into(), "dtok-FAKE-991".into())), "deploy commands get the repository's variables");
    let kept: Vec<(Option<tl_core::FeatureId>, String)> = runs.runs.lock().expect("lock").iter().map(|r| (r.feature.clone(), r.target.clone())).collect();
    assert_eq!(kept, [(None, "staging".to_string())], "the smoke run is kept as a map run, and the build's own check doesn't start once the feature has shipped");
    assert_eq!(r1.steps[3].smoke.len(), 1);

    app.promote_release(1).expect("promotes");
    let r1 = wait_release(&app, 1, ReleaseState::Done);
    assert!(r1.approved_ms.is_some());
    assert_eq!(r1.deployed_to(), vec!["staging", "production"]);
    assert!(app.thread(&f.id).expect("thread").iter().any(|e| matches!(&e.kind, EventKind::Released { release: 1, environment, .. } if environment == "production")));
    assert!(app.release_draft().expect("drafts").features.is_empty(), "already released");
    assert!(app.promote_release(1).is_err());

    app.start_release("second").expect("starts");
    wait_release(&app, 2, ReleaseState::WaitingForUser);
    app.promote_release(2).expect("promotes");
    wait_release(&app, 2, ReleaseState::Done);
    let live = |app: &App, env: &str| app.releases().expect("view").environments.into_iter().find(|e| e.environment.name == env).and_then(|e| e.live);
    assert_eq!(live(&app, "production"), Some(2));

    assert!(app.roll_back(2).is_err(), "already live");
    app.roll_back(1).expect("rolls back");
    let back = wait_release(&app, 3, ReleaseState::Done);
    assert_eq!((back.kind, back.rollback_to, back.commit.clone()), (ReleaseKind::Rollback, Some(1), r1.commit.clone()));
    assert_eq!(live(&app, "production"), Some(3));
    assert_eq!(live(&app, "staging"), Some(2));

    app.preview_branch("feat/Cancel").expect("previews");
    wait_release(&app, 4, ReleaseState::Done);
    let ran = deployer.ran.lock().expect("lock").clone();
    assert!(ran.iter().find(|r| r.1 == "deploy preview").expect("preview").2.contains(&("THREADLINE_BASE_URL".into(), "http://localhost:8500/feat-cancel".into())));
    assert_eq!(app.releases().expect("view").environments[2].url, "http://localhost:8500/feat-cancel");

    deploy.environments[0].deploy = "deploy staging but fail".into();
    config.deploy = Some(deploy);
    app.save_config(&config).expect("saves");
    app.start_release("broken").expect("starts");
    let failed = wait_release(&app, 5, ReleaseState::Failed);
    assert!(failed.error.as_deref().is_some_and(|e| e.contains("code 1")));
    assert!(failed.steps.iter().filter(|s| s.production).all(|s| s.state == StepState::Skipped));
    assert!(deployer.removed.lock().expect("lock").contains(&5), "the release folder is cleaned up");
    assert!(app.cancel_release(5).is_err());

    deploy_waits(&app, &mut config);
    app.start_release("slow").expect("starts");
    wait_until("the slow deploy to start", || app.releases().expect("view").releases[0].steps.iter().any(|s| s.state == StepState::Running && s.command.contains("wait")));
    app.cancel_release(6).expect("cancels");
    let cancelled = wait_release(&app, 6, ReleaseState::Cancelled);
    assert_eq!(cancelled.steps.iter().map(|s| s.state).collect::<Vec<_>>()[..3], [StepState::Passed, StepState::Cancelled, StepState::Skipped]);
    app.edit_release_note(5, "Edited").expect("edits");
    assert_eq!(app.releases().expect("view").releases[1].note, "Edited");
}

#[test]
fn a_release_that_ends_while_the_list_is_read_is_not_taken_for_a_closed_daemon() {
    use tl_core::release::{DeployConfig, EnvKind, Environment};
    use tl_core::ReleaseState;
    let (app, ..) = app_parts(vec![]);
    let mut config = app.setup_report().expect("report").config;
    let staging = Environment { name: "staging".into(), kind: EnvKind::Staging, deploy: "deploy staging".into(), url: "http://localhost:8401".into(), health: None };
    config.deploy = Some(DeployConfig { build: Some("make build".into()), environments: vec![staging] });
    app.save_config(&config).expect("saves");

    app.start_release("slow listing").expect("starts");
    let done = wait_release(&app, 1, ReleaseState::Done);
    assert_eq!(done.error, None);
    assert!(app.cancel_release(1).is_err(), "an ended release can't be cancelled");
}

fn held(live: bool) -> (App, Arc<HeldAgent>, tl_core::FeatureId) {
    let agent = Arc::new(HeldAgent::new(live));
    let (app, ..) = app_with(agent.clone(), agent.prompts.clone());
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    (app, agent, f.id)
}

#[test]
fn a_message_sent_while_working_reaches_a_live_session() {
    let (app, agent, id) = held(true);
    let view = app.send_message(&id, "Use a dropdown", SendOptions::default()).expect("sends mid-run");
    assert!(view.queued.is_empty());
    assert_eq!(*agent.received.lock().expect("lock"), vec!["Use a dropdown".to_string()]);
    assert_eq!(agent.prompts.lock().expect("lock").len(), 1, "no new run");
    let with_file = SendOptions { attachments: vec!["/tmp/shot.png".into()], ..SendOptions::default() };
    let view = app.send_message(&id, "Like this", with_file).expect("queues");
    assert_eq!(view.queued.len(), 1, "files need a new turn, so they wait");
    agent.finish("done");
    assert!(app.feature(&id).expect("loads").queued.is_empty());
    let prompts = agent.prompts.lock().expect("lock");
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].0.starts_with("Like this") && prompts[1].0.contains("/tmp/shot.png"));
}

#[test]
fn queued_messages_go_out_together_when_the_run_ends_unless_cancelled() {
    let (app, agent, id) = held(false);
    app.send_message(&id, "Add a test", SendOptions::default()).expect("queues");
    app.send_message(&id, "Never mind", SendOptions::default()).expect("queues");
    let view = app.send_message(&id, "And a docs line", SendOptions::default()).expect("queues");
    assert_eq!(view.queued.iter().map(|q| q.text.as_str()).collect::<Vec<_>>(), ["Add a test", "Never mind", "And a docs line"]);
    let view = app.cancel_queued(&id, view.queued[1].seq).expect("cancels");
    assert_eq!(view.queued.len(), 2);
    assert!(app.cancel_queued(&id, 999).is_err());
    agent.finish("done");
    let view = app.feature(&id).expect("loads");
    assert!(view.queued.is_empty());
    assert!(view.last_run.as_ref().is_some_and(|r| r.running), "the queue became the next run");
    let prompts = agent.prompts.lock().expect("lock");
    assert_eq!(prompts[1], ("Add a test\n\nAnd a docs line".into(), Some("held-1".into())));
}

#[test]
fn asking_about_the_spec_answers_read_only_and_suggestions_go_into_the_spec() {
    let reply = "Yes, the reason is required.\n```suggestions\n[{\"kind\":\"criterion\",\"text\":\"Saving without a reason shows an error\"},{\"kind\":\"decision\",\"text\":\"The reason list is fixed\"}]\n```";
    let (app, prompts, _) = app(vec![AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 1, cost_usd: None }]);
    let f = app.create_feature("Cancel reasons").expect("creates");
    assert!(app.ask_spec(&f.id, "  ").is_err());
    app.ask_spec(&f.id, "Is the reason required?").expect("asks");
    let prompt = prompts.lock().expect("lock")[0].0.clone();
    assert!(prompt.contains("Is the reason required?") && prompt.contains("Do not change any files") && prompt.contains("```suggestions"));
    let thread = app.thread(&f.id).expect("thread");
    let items = thread
        .iter()
        .find_map(|e| match &e.kind {
            EventKind::SpecSuggestions { items, .. } => Some(items.clone()),
            _ => None,
        })
        .expect("suggestions");
    assert_eq!(items.len(), 2);
    assert!(thread.iter().any(|e| matches!(&e.kind, EventKind::RunStarted { purpose: tl_core::RunPurpose::SpecAsk, .. })));
    let view = app.add_to_spec(&f.id, &items[0]).expect("adds a criterion");
    assert_eq!(view.criteria, vec!["Saving without a reason shows an error"]);
    let view = app.add_to_spec(&f.id, &items[1]).expect("adds a decision");
    assert!(view.spec.contains("## Decisions\n- The reason list is fixed"));
    app.approve_spec(&f.id).expect("approves");
    assert!(app.ask_spec(&f.id, "Anything else?").is_err(), "after approval, questions go to the chat");
    assert!(app.add_to_spec(&f.id, &items[0]).is_err());
}

#[test]
fn stopping_keeps_queued_messages_until_sent_by_hand() {
    let (app, agent, id) = held(false);
    app.send_message(&id, "Add a test", SendOptions::default()).expect("queues");
    app.stop_run(&id).expect("stops");
    agent.finish("stopped");
    let view = app.feature(&id).expect("loads");
    assert_eq!(view.queued.len(), 1, "a stopped run does not send what waited");
    assert!(!view.last_run.as_ref().is_some_and(|r| r.running));
    let view = app.send_queued(&id).expect("sends now");
    assert!(view.queued.is_empty());
    assert!(view.last_run.as_ref().is_some_and(|r| r.running));
    assert_eq!(agent.prompts.lock().expect("lock")[1].0, "Add a test");
    agent.finish("done");
    assert!(app.send_queued(&id).is_err(), "nothing left to send");
}

#[test]
fn a_message_aimed_at_one_option_revises_only_it_and_keeps_its_history() {
    let reply = "Made the header sticky.\n```pins\n[{\"x\": 640, \"y\": 30, \"text\": \"Sticky on scroll only?\"}]\n```";
    let script = vec![AgentEvent::Text(reply.into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, prompts, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    assert!(prompts.lock().expect("lock")[0].0.contains("```pins"), "the design round asks for pins");
    assert!(app.feature(&f.id).expect("loads").design.expect("design").pins.is_empty(), "round pins without a key are dropped when several options came back");

    let view = app.send_message(&f.id, "Make option B's header sticky", SendOptions::default()).expect("revises");
    let design = view.design.expect("design");
    assert_eq!(design.rounds.len(), 1, "an aimed message doesn't start a new round");
    let round = &design.rounds[0];
    assert_eq!(round.variants[1].path, "threadline/designs/cancel-reasons/v1/B.r2.html");
    assert_eq!(round.variants[0].path, "threadline/designs/cancel-reasons/v1/A.html", "other options stay");
    assert_eq!(round.versions.iter().map(|v| (v.key.as_str(), v.revision)).collect::<Vec<_>>(), vec![("B", 1), ("B", 2)]);
    assert_eq!(round.versions[1].brief, "Make option B's header sticky");
    assert!(round.revising.is_none());
    let prompt = prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(prompt.contains("Change only option B") && prompt.contains("to threadline/designs/cancel-reasons/v1/B.r2.html"), "{prompt}");
    let agent_pin = design.pins.iter().find(|p| p.key == "B").expect("the agent's pin lands on the revised option");
    assert_eq!((agent_pin.x, agent_pin.y, agent_pin.by), (640, 30, tl_core::PinAuthor::Agent));

    let target = tl_core::VariantTarget { round: 1, key: "A".into() };
    app.send_message(&f.id, "Calmer colors", SendOptions { target: Some(target), ..SendOptions::default() }).expect("revises A from the composer chip");
    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.design.as_ref().expect("design").rounds[0].variants[0].path, "threadline/designs/cancel-reasons/v1/A.r2.html");
    app.send_message(&f.id, "Make option B even calmer", SendOptions::default()).expect("revises B again");
    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.design.as_ref().expect("design").rounds[0].variants[1].path, "threadline/designs/cancel-reasons/v1/B.r3.html");
    app.approve_design(&f.id, 1, "B").expect("approves the revised option");
    assert_eq!(app.feature(&f.id).expect("loads").design.expect("design").approved.expect("approved").path, "threadline/designs/cancel-reasons/v1/B.r3.html");
}

#[test]
fn pinned_comments_resolve_and_go_to_the_agent_as_one_batch() {
    let script = vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, prompts, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let a = tl_core::VariantTarget { round: 1, key: "A".into() };
    assert!(app.add_pin(&f.id, &a, 1, 1, "x").is_err(), "no designs yet");
    app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    assert!(app.send_pins(&f.id, SendOptions::default()).is_err(), "nothing to send");
    assert!(app.add_pin(&f.id, &a, 10, 10, "  ").is_err(), "a pin needs words");
    assert!(app.add_pin(&f.id, &tl_core::VariantTarget { round: 1, key: "Z".into() }, 10, 10, "x").is_err());
    app.add_pin(&f.id, &a, 120, 5000, "Too tall").expect("pins");
    let view = app.add_pin(&f.id, &a, 300, 200, "Bigger button").expect("pins");
    let pins = view.design.expect("design").pins;
    assert_eq!(pins.len(), 2);
    assert_eq!(pins[0].y, 3200, "pins stay near the option");
    let view = app.resolve_pin(&f.id, &pins[0].id).expect("resolves");
    assert!(view.design.expect("design").pins[0].resolved);
    assert!(app.resolve_pin(&f.id, "pin-99").is_err());

    let view = app.send_pins(&f.id, SendOptions::default()).expect("sends");
    let design = view.design.expect("design");
    assert_eq!(design.rounds.len(), 1, "pins on one option revise that option");
    assert_eq!(design.rounds[0].variants[0].path, "threadline/designs/cancel-reasons/v1/A.r2.html");
    assert!(design.pins[1].sent && !design.pins[0].sent);
    let prompt = prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(prompt.contains("1. at (300, 200): Bigger button") && !prompt.contains("Too tall"), "{prompt}");

    app.add_pin(&f.id, &a, 1, 1, "One").expect("pins");
    app.add_pin(&f.id, &tl_core::VariantTarget { round: 1, key: "B".into() }, 2, 2, "Two").expect("pins");
    let view = app.send_pins(&f.id, SendOptions::default()).expect("sends");
    assert_eq!(view.design.expect("design").rounds.len(), 2, "pins on several options start a new round");
}

#[test]
fn hand_edits_save_a_revision_and_go_to_the_agent_once() {
    let script = vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, prompts, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let a = tl_core::VariantTarget { round: 1, key: "A".into() };
    let edit = |summary: &str, after: &str| tl_core::DesignEdit { summary: summary.into(), selector: "body > button".into(), before: "Pay".into(), after: after.into(), token: None };
    assert!(app.save_design_edit(&f.id, &a, None, "<p>x</p>", vec![], None).is_err(), "no designs yet");
    app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    assert!(app.send_design_edits(&f.id, &a, SendOptions::default()).is_err(), "nothing to send");
    assert!(app.save_design_edit(&f.id, &a, None, "  ", vec![], None).is_err(), "an empty design isn't saved");
    assert!(app.save_design_edit(&f.id, &tl_core::VariantTarget { round: 1, key: "Z".into() }, None, "<p>x</p>", vec![], None).is_err());

    let view = app.save_design_edit(&f.id, &a, None, "<p>x</p>", vec![edit("Button text “Pay” → “Pay now”", "Pay now")], None).expect("saves a new revision");
    let design = view.design.expect("design");
    assert_eq!(design.rounds[0].variants[0].path, "threadline/designs/cancel-reasons/v1/A.r2.html");
    let versions: Vec<_> = design.rounds[0].versions.iter().map(|v| (v.revision, v.by)).collect();
    assert_eq!(versions, vec![(1, tl_core::PinAuthor::Agent), (2, tl_core::PinAuthor::Person)], "the agent's version is kept");
    assert_eq!(design.rounds[0].versions[0].variant.path, "threadline/designs/cancel-reasons/v1/A.html");

    let view = app.save_design_edit(&f.id, &a, Some(2), "<p>y</p>", vec![edit("Button text “Pay” → “Pay now”", "Pay now"), edit("Button text “Pay” → “Go”", "Go")], None).expect("saves the same revision again");
    let design = view.design.expect("design");
    assert_eq!(design.rounds[0].versions.len(), 2);
    assert_eq!(design.edits.len(), 2);
    assert!(design.edits.iter().all(|e| !e.sent && !e.after_build && e.revision == 2));
    assert!(app.save_design_edit(&f.id, &a, Some(1), "<p>z</p>", vec![], None).is_err(), "the agent's version is never overwritten");
    assert!(app.save_design_edit(&f.id, &a, Some(7), "<p>z</p>", vec![], None).is_err());

    app.approve_design(&f.id, 1, "A").expect("approves the edited option");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("builds");
    let view = app.save_design_edit(&f.id, &a, Some(2), "<p>y</p>", vec![edit("Button text “Pay” → “Pay now”", "Pay now"), edit("Button text “Pay” → “Go”", "Go"), edit("Button text “Pay” → “Later”", "Later")], None).expect("edits after the build");
    let design = view.design.expect("design");
    assert_eq!(design.approved.as_ref().expect("approved").path, "threadline/designs/cancel-reasons/v1/A.r2.html");
    assert_eq!(design.edits.iter().map(|e| e.after_build).collect::<Vec<_>>(), vec![false, false, true], "only edits made after building are not in the code yet");

    let view = app.send_design_edits(&f.id, &a, SendOptions::default()).expect("sends");
    assert!(view.design.expect("design").edits.iter().all(|e| e.sent));
    let prompt = prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(prompt.contains("Hand edits to design option A") && prompt.contains("Apply exactly these 3 changes to the code") && prompt.contains("3. Button text “Pay” → “Later”"), "{prompt}");
    assert!(prompt.contains("the version before my edits is `threadline/designs/cancel-reasons/v1/A.html`"), "{prompt}");
    assert!(app.send_design_edits(&f.id, &a, SendOptions::default()).is_err(), "sent edits don't go twice");

    let view = app.save_design_edit(&f.id, &a, None, "<p>w</p>", vec![edit("Button text “Pay” → “Buy”", "Buy")], None).expect("a later editing makes revision 3");
    let design = view.design.expect("design");
    assert_eq!(design.rounds[0].variants[0].path, "threadline/designs/cancel-reasons/v1/A.r3.html");
    assert_eq!(design.edits.iter().filter(|e| !e.sent).count(), 1);
}

#[test]
fn hand_edits_while_design_is_open_revise_that_option() {
    let script = vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, prompts, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    let b = tl_core::VariantTarget { round: 1, key: "B".into() };
    let edit = tl_core::DesignEdit { summary: "Card padding 16px → 24px (space-5)".into(), selector: "main > .card".into(), before: "padding: 16px".into(), after: "padding: var(--space-5, 24px)".into(), token: Some("--space-5".into()) };
    app.save_design_edit(&f.id, &b, None, "<p>x</p>", vec![edit], None).expect("saves");
    let view = app.send_design_edits(&f.id, &b, SendOptions::default()).expect("sends");
    let design = view.design.expect("design");
    assert_eq!(design.rounds.len(), 1, "one option is revised, not a new round");
    assert_eq!(design.rounds[0].variants[1].path, "threadline/designs/cancel-reasons/v1/B.r3.html");
    assert!(design.edits[0].sent);
    let prompt = prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(prompt.contains("Keep exactly this change in the next version of this option") && prompt.contains("Token: `--space-5`"), "{prompt}");
}

#[test]
fn notes_on_the_running_app_are_kept_and_go_to_the_agent_as_one_message() {
    use tl_core::app_notes::{AppNoteDraft, NoteAnchor, NoteSurface};
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, prompts, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    let draft = |text: &str, selector: &str, source: Option<&str>| AppNoteDraft {
        text: text.into(),
        anchor: NoteAnchor { selector: selector.into(), tag: "button".into(), text: "Pay now".into(), url: "http://localhost:5173/cart".into(), viewport_width: 1280, viewport_height: 800, source: source.map(str::to_string), ..NoteAnchor::default() },
        surface: NoteSurface::Browser,
        png_base64: Some("iVBORw0KGgo=".into()),
    };
    let view = app.add_app_note(&f.id, draft("Make it the primary button", "main > button.pay", Some("http://localhost:5173/src/nowhere.tsx:3"))).expect("adds");
    assert_eq!(view.unsent, 1);
    let shot = view.notes[0].shot.clone().expect("a picture");
    assert!(shot.starts_with("/repo/.threadline/picks/FEAT-1/note-1-") && shot.ends_with(".png"), "{shot}");
    assert_eq!(view.notes[0].anchor.source, None, "a hint that names no file of the folder is dropped");
    assert!(app.add_app_note(&f.id, draft("  ", "#x", None)).is_err());
    app.add_app_note(&f.id, draft("Align with the total", "#total", None)).expect("adds");
    assert!(app.resolve_app_note(&f.id, 9, true).is_err());
    assert!(app.send_app_notes(&f.id, None).is_err(), "the spec isn't approved yet");
    assert_eq!(app.app_notes(&f.id).expect("reads").unsent, 2, "a failed send keeps the notes waiting");

    app.approve_spec(&f.id).expect("approves");
    assert_eq!(app.resolve_app_note(&f.id, 2, true).expect("resolves").unsent, 1);
    let view = app.send_app_notes(&f.id, None).expect("sends");
    assert_eq!(view.unsent, 0);
    assert!(view.notes[0].sent_ms.is_some() && view.notes[1].sent_ms.is_none());
    let prompt = prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(prompt.contains("1 note on the running app") && prompt.contains("`main > button.pay` \"Pay now\"") && prompt.contains(&shot), "{prompt}");
    assert!(!prompt.contains("Align with the total"));
    assert!(app.send_app_notes(&f.id, None).is_err(), "nothing left to send");
    assert_eq!(app.open_app_notes(&f.id).len(), 1);
    assert_eq!(app.remove_app_note(&f.id, 1).expect("removes").notes.len(), 1);
}

#[test]
fn picked_elements_need_a_running_preview_and_are_saved_for_the_agent() {
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Cancel reasons").expect("creates");
    assert!(app.pick_shot(&f.id, "http://localhost:5173/", 800, 600).is_err(), "no preview running");
    let saved = app.save_pick(&f.id, "iVBORw0KGgo=").expect("saves");
    assert!(saved.starts_with("/repo/.threadline/picks/FEAT-1/pick-") && saved.ends_with(".png"), "{saved}");
    assert!(app.save_pick(&f.id, "").is_err());
}

#[test]
fn a_failed_revision_keeps_the_option_as_it_was() {
    let (app, _, _) = app(vec![AgentEvent::Finished { ok: false, summary: None, duration_ms: 0, cost_usd: None }]);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    let view = app.send_message(&f.id, "Make option B calmer", SendOptions::default()).expect("starts");
    let round = &view.design.expect("design").rounds[0];
    assert_eq!(round.variants[1].path, "threadline/designs/cancel-reasons/v1/B.html");
    assert!(round.versions.is_empty() && round.revising.is_none());
}

#[test]
fn stopping_a_run_that_no_daemon_owns_closes_it() {
    let (app, _, _) = app(vec![AgentEvent::Session("s-1".into())]);
    let f = app.create_feature("Screen").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("starts");
    app.stop_run(&f.id).expect("cancels the live handle");
    assert!(app.feature(&f.id).expect("loads").last_run.expect("run").running, "the agent never reported back");
    app.stop_run(&f.id).expect("closes the leftover run");
    let run = app.feature(&f.id).expect("loads").last_run.expect("run");
    assert!(!run.running);
    assert_eq!(run.end, Some(tl_core::RunEnd::Stopped));
}

#[test]
fn a_passing_run_becomes_a_click_through_prototype_and_exports_as_one_page() {
    let (app, _, _, processes, runs) = app_parts(vec![]);
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    assert_eq!(app.prototype().expect("prototype").screens.len(), 0);
    assert!(app.export_prototype("/tmp/p.html").is_err(), "nothing passed yet");

    app.run_screen("home").expect("runs");
    let dir = processes.envs.lock().expect("lock").last().cloned().expect("env").into_iter().find(|e| e.0 == "THREADLINE_RUN_DIR").expect("dir").1;
    let id = dir.rsplit('/').next().expect("id").to_string();
    runs.files.lock().expect("lock").extend([
        (
            (id.clone(), "manifest.json".into()),
            r#"{"steps":[{"name":"Opens","status":"pass","screenshot":"1.png","hotspot":{"x":0.1,"y":0.2,"w":0.3,"h":0.1}},{"name":"Adds","status":"pass","screenshot":"2.png"}]}"#.into(),
        ),
        ((id.clone(), "1.png".into()), "data:image/png;base64,ONE".into()),
        ((id.clone(), "2.png".into()), "data:image/png;base64,TWO".into()),
    ]);
    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 0));

    let proto = app.prototype().expect("prototype");
    assert_eq!(proto.frames(), 2);
    let frames = &proto.screens[0].journeys[0].frames;
    assert_eq!(proto.screens[0].journeys[0].name, "adds a todo", "steps without a journey go to the screen's only one");
    assert!(frames[0].hotspot.is_some());
    assert!(app.export_prototype("relative.html").is_err());
    let path = app.export_prototype("/tmp/shop.html").expect("exports");
    assert_eq!(path, "/tmp/shop.html");
    let page = runs.exported.lock().expect("lock").last().cloned().expect("written").1;
    assert!(page.contains("data:image/png;base64,ONE") && page.contains("data:image/png;base64,TWO"), "screenshots inside the page");
}

#[test]
fn a_starter_journey_command_is_written_once_and_used_on_the_map() {
    let (app, _, _, _, _) = app_parts(vec![]);
    let all = app.starters().expect("starters");
    assert_eq!(all[0].kind, tl_core::StarterKind::Playwright, "the stack found comes first");
    assert!(all[0].body.contains("http://localhost:5173"), "the preview address is filled in");
    assert!(all.iter().all(|s| !s.exists));

    let mut map = app.draft_map().expect("drafts");
    map.areas[0].screens[0].journeys[0].command = None;
    app.save_map(&map).expect("saves");
    let written = app.write_starter(tl_core::StarterKind::Playwright, true).expect("writes");
    assert_eq!((written.path.as_str(), written.journeys), ("threadline/journeys/web.mjs", 1));
    let view = app.feature_map().expect("map");
    assert_eq!(view.map.areas[0].screens[0].journeys[0].command.as_deref(), Some("node threadline/journeys/web.mjs"));
    assert!(app.starters().expect("starters")[0].exists);
    assert!(app.write_starter(tl_core::StarterKind::Playwright, true).is_err(), "an existing file is never replaced");
}

#[test]
fn pinned_features_keep_their_order_and_drop_unknown_ids() {
    let (app, _, _) = app(vec![]);
    let a = app.create_feature("Coupons in cart").expect("creates").id;
    let b = app.create_feature("Low-stock alerts").expect("creates").id;
    assert!(app.pins().expect("pins").is_empty());
    let ghost = tl_core::FeatureId::from_number(99);
    let saved = app.set_pins(&[b.clone(), ghost, a.clone(), b.clone()]).expect("pins");
    assert_eq!(saved, vec![b.clone(), a.clone()]);
    assert_eq!(app.pins().expect("pins"), vec![b.clone(), a]);
    app.set_pins(std::slice::from_ref(&b)).expect("unpins");
    assert_eq!(app.pins().expect("pins"), vec![b]);
}

#[test]
fn saved_prompts_are_kept_per_repository_once_each() {
    let (app, _, _) = app(vec![]);
    assert!(app.prompts().expect("lists").is_empty());
    let list = app.save_prompt("Write one test per done-when item\nthen run them", None).expect("saves");
    assert_eq!(list[0].name, "Write one test per done-when item");
    assert_eq!(app.save_prompt("Write one test per done-when item\nthen run them", None).expect("same").len(), 1);
    assert!(app.save_prompt("   ", None).is_err());
    let list = app.save_prompt("Update the changelog", Some("Changelog")).expect("saves");
    assert_eq!(list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Write one test per done-when item", "Changelog"]);
    let first = list[0].id.clone();
    assert_eq!(app.remove_prompt(&first).expect("removes").len(), 1);
    assert_eq!(app.prompts().expect("lists")[0].name, "Changelog");
}

#[test]
fn a_queued_message_keeps_its_option_and_picked_element_until_it_goes_out() {
    let agent = Arc::new(HeldAgent::new(true));
    let (app, ..) = app_with(agent.clone(), agent.prompts.clone());
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    agent.finish("A and B");
    let a = tl_core::VariantTarget { round: 1, key: "A".into() };
    app.send_message(&f.id, "Calmer colors", SendOptions { target: Some(a), ..SendOptions::default() }).expect("revises A");

    let b = tl_core::VariantTarget { round: 1, key: "B".into() };
    let picked = "Bigger, please\n\nAbout this element in the running app (http://localhost:5173/):\n- selector: `#save`";
    let view = app
        .send_message(&f.id, picked, SendOptions { target: Some(b.clone()), attachments: vec!["/repo/.threadline/picks/FEAT-1/pick-1.png".into()], ..SendOptions::default() })
        .expect("queues");
    assert_eq!(view.queued.len(), 1);
    assert_eq!(view.queued[0].target, Some(b.clone()));
    let view = app.send_message(&f.id, "Make option B's header sticky too", SendOptions { target: Some(b), ..SendOptions::default() }).expect("queues");
    assert_eq!(view.queued.len(), 2, "a message about one option never goes into the running session");
    assert!(agent.received.lock().expect("lock").is_empty());

    agent.finish("A revised");
    let view = app.feature(&f.id).expect("loads");
    assert!(view.queued.is_empty());
    let round = &view.design.as_ref().expect("design").rounds[0];
    assert_eq!(round.revising.as_deref(), Some("B"), "the queue revises option B, not a new round");
    assert_eq!(view.design.as_ref().expect("design").rounds.len(), 1);
    let prompt = agent.prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(prompt.contains("Change only option B") && prompt.contains("selector: `#save`") && prompt.contains("pick-1.png"), "{prompt}");

    agent.finish("B revised");
    let a = tl_core::VariantTarget { round: 1, key: "A".into() };
    app.send_message(&f.id, "Even calmer", SendOptions { target: Some(a.clone()), ..SendOptions::default() }).expect("revises A");
    app.send_message(&f.id, "Undo that", SendOptions { target: Some(a), ..SendOptions::default() }).expect("queues");
    app.stop_run(&f.id).expect("stops");
    agent.finish("stopped");
    assert_eq!(app.feature(&f.id).expect("loads").queued.len(), 1, "a stopped run keeps the queue");
    let view = app.send_queued(&f.id).expect("sends now");
    assert_eq!(view.design.as_ref().expect("design").rounds[0].revising.as_deref(), Some("A"), "Send now keeps the option too");
}

#[test]
fn a_queued_option_message_that_cant_go_out_stays_queued_with_its_option() {
    let agent = Arc::new(HeldAgent::new(true));
    let (app, ..) = app_with(agent.clone(), agent.prompts.clone());
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.request_design(&f.id, "", SendOptions::default()).expect("designs");
    agent.finish("A and B");
    let a = tl_core::VariantTarget { round: 1, key: "A".into() };
    let b = tl_core::VariantTarget { round: 1, key: "B".into() };
    app.send_message(&f.id, "Calmer colors", SendOptions { target: Some(a), ..SendOptions::default() }).expect("revises A");
    let shot = vec!["/repo/.threadline/picks/FEAT-1/pick-1.png".to_string()];
    app.send_message(&f.id, "Sticky header", SendOptions { target: Some(b.clone()), attachments: shot.clone(), ..SendOptions::default() }).expect("queues");
    agent.refuse_next.store(true, std::sync::atomic::Ordering::SeqCst);

    agent.finish("A revised");
    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.queued.len(), 1, "the agent couldn't start, so the message waits again");
    assert_eq!(view.queued[0].text, "Sticky header");
    assert_eq!(view.queued[0].target, Some(b.clone()), "it still points at option B");
    assert_eq!(view.queued[0].attachments, shot);
    assert!(view.design.as_ref().expect("design").rounds[0].revising.is_none());
    assert!(!view.last_run.as_ref().expect("run").running, "a run that couldn't start isn't left working");

    let view = app.send_queued(&f.id).expect("sends now");
    assert!(view.queued.is_empty());
    assert_eq!(view.design.as_ref().expect("design").rounds[0].revising.as_deref(), Some("B"), "the retry still revises option B");
    let prompt = agent.prompts.lock().expect("lock").last().cloned().expect("prompt").0;
    assert!(prompt.contains("Change only option B") && prompt.contains("pick-1.png"), "{prompt}");
}

#[test]
fn a_run_you_stop_is_not_a_failure_and_one_that_crashes_is() {
    use tl_core::{RunEnd, StageId};
    let build = |v: &tl_core::FeatureView| v.stages.iter().find(|s| s.id == StageId::Build).map(|s| (s.status, s.say.code.clone())).expect("build stage");
    let ended = |app: &App, id: &tl_core::FeatureId| kinds(app, id).into_iter().rev().find_map(|k| if let EventKind::RunFinished { ok, end, .. } = k { Some((ok, end)) } else { None });

    let (stopped, agent, id) = held(false);
    stopped.stop_run(&id).expect("stops");
    agent.report(AgentEvent::Finished { ok: false, summary: Some("Killed.".into()), duration_ms: 40, cost_usd: None });
    let view = stopped.feature(&id).expect("loads");
    assert_eq!(ended(&stopped, &id), Some((false, Some(RunEnd::Stopped))), "the event says who ended it");
    assert_eq!(view.last_run.as_ref().and_then(|r| r.end), Some(RunEnd::Stopped));
    assert_eq!(build(&view), (StageStatus::NeedsYou, "build_stopped".to_string()), "it waits on you, and not because it failed");
    assert!(!view.stages.iter().any(|s| s.status == StageStatus::Failed));
    assert!(stopped.finished().expect("finished").iter().all(|d| d.feature.as_ref() != Some(&id)), "a build you stopped is not listed as finished work");
    assert_eq!(tl_core::ping::waiting_on_you(&view), None, "and it never pings you");

    let (app, _, _) = app(vec![AgentEvent::Finished { ok: false, summary: Some("Segmentation fault".into()), duration_ms: 7, cost_usd: None }]);
    let f = app.create_feature("Screen").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let view = app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    assert_eq!(ended(&app, &f.id), Some((false, Some(RunEnd::Failed))));
    assert_eq!(build(&view), (StageStatus::Failed, "build_failed".to_string()));
    let done = app.finished().expect("finished");
    assert!(done.iter().any(|d| d.feature.as_ref() == Some(&f.id) && !d.ok && d.end == Some(RunEnd::Failed)), "{done:?}");
}

#[test]
fn opening_a_repo_closes_runs_no_daemon_owns() {
    let (app, _, _) = app(vec![AgentEvent::Session("s-1".into())]);
    let f = app.create_feature("Screen").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("starts");
    assert_eq!(app.close_unowned_runs().expect("checks"), 0, "a run this daemon owns stays open");
    app.stop_run(&f.id).expect("cancels the live handle");
    assert!(app.feature(&f.id).expect("loads").last_run.expect("run").running, "the agent never reported back");
    assert_eq!(app.close_unowned_runs().expect("closes"), 1);
    let view = app.feature(&f.id).expect("loads");
    let run = view.last_run.clone().expect("run");
    assert!(!run.running, "the repo no longer shows as working");
    assert_eq!(run.end, Some(tl_core::RunEnd::Interrupted), "Threadline ended it, not the agent and not you");
    assert_eq!(view.stages.iter().find(|s| s.id == tl_core::StageId::Build).map(|s| (s.status, s.say.code.as_str())), Some((StageStatus::NeedsYou, "build_interrupted")));
    assert_eq!(app.close_unowned_runs().expect("checks again"), 0, "closing twice changes nothing");
}

fn opus() -> tl_core::ModelChoice {
    tl_core::ModelChoice { model: Some("opus".into()), effort: Some("high".into()), fast: false }
}

#[test]
fn the_picked_model_reaches_the_agent_and_is_remembered_per_feature_then_per_repo() {
    let agent = Arc::new(HeldAgent::new(true));
    let (app, ..) = app_with(agent.clone(), agent.prompts.clone());
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let view = app.send_message(&f.id, "Build it", SendOptions { model: Some(opus()), ..SendOptions::default() }).expect("runs");
    assert_eq!(view.last_run.as_ref().and_then(|r| r.model.clone()), Some(opus()));
    agent.finish("done");
    app.send_message(&f.id, "Now the tests", SendOptions::default()).expect("runs again");
    agent.finish("done");
    assert_eq!(*agent.models.lock().expect("lock"), vec![opus(), opus()], "the feature keeps its pick");

    let sonnet = tl_core::ModelChoice { model: Some("sonnet".into()), ..Default::default() };
    let models = app.set_default_model("claude_code", &sonnet).expect("saves the default");
    assert_eq!(models.defaults.get("claude_code"), Some(&sonnet));
    assert!(app.set_default_model("gemini", &sonnet).is_err());
    let g = app.create_feature("Coupons").expect("creates");
    app.approve_spec(&g.id).expect("approves");
    app.send_message(&g.id, "Build it", SendOptions::default()).expect("runs");
    agent.finish("done");
    assert_eq!(agent.models.lock().expect("lock").last(), Some(&sonnet), "a new feature starts with the repository default");
    let models = app.set_default_model("claude_code", &tl_core::ModelChoice::default()).expect("clears");
    assert!(models.defaults.is_empty());
}

#[test]
fn the_context_gauge_follows_the_latest_reply() {
    let (app, agent, id) = held(true);
    assert!(app.feature(&id).expect("loads").context.is_none());
    agent.report(AgentEvent::Context { used: 42_000, window: None, model: Some("claude-opus-4-6".into()) });
    let context = app.feature(&id).expect("loads").context.expect("gauge");
    assert_eq!((context.used, context.window), (42_000, None), "the window comes with the end of the turn");
    agent.report(AgentEvent::Context { used: 50_000, window: Some(1_000_000), model: Some("claude-opus-4-6".into()) });
    agent.report(AgentEvent::Context { used: 51_000, window: None, model: Some("claude-opus-4-6".into()) });
    let context = app.feature(&id).expect("loads").context.expect("gauge");
    assert_eq!((context.used, context.window), (51_000, Some(1_000_000)), "the reported window sticks");
}

#[test]
fn queued_messages_can_be_edited_reordered_and_sent_now() {
    let (app, agent, id) = held(false);
    app.send_message(&id, "Add a test", SendOptions::default()).expect("queues");
    let view = app.send_message(&id, "And a docs line", SendOptions::default()).expect("queues");
    let (a, b) = (view.queued[0].seq, view.queued[1].seq);
    let view = app.edit_queued(&id, a, "Add two tests").expect("edits");
    assert_eq!(view.queued[0].text, "Add two tests");
    assert!(app.edit_queued(&id, a, "  ").is_err());
    assert!(app.edit_queued(&id, 999, "x").is_err());
    let view = app.reorder_queued(&id, &[b, a]).expect("reorders");
    assert_eq!(view.queued.iter().map(|q| q.text.as_str()).collect::<Vec<_>>(), ["And a docs line", "Add two tests"]);
    assert!(app.reorder_queued(&id, &[b]).is_err(), "the order must name every waiting message");

    let view = app.send_queued(&id).expect("stops the run to send now");
    assert!(agent.cancelled.load(std::sync::atomic::Ordering::SeqCst), "an agent without live input is stopped");
    assert_eq!(view.queued.len(), 2, "they wait for the run to end");
    agent.finish("stopped");
    let view = app.feature(&id).expect("loads");
    assert!(view.queued.is_empty(), "the queue went out as the next turn even though the run was stopped");
    assert_eq!(agent.prompts.lock().expect("lock")[1].0, "And a docs line\n\nAdd two tests");
}

#[test]
fn send_now_stops_a_live_session_when_its_queue_needs_a_new_turn() {
    let (app, agent, id) = held(true);
    let with_file = SendOptions { attachments: vec!["/tmp/shot.png".into()], ..SendOptions::default() };
    app.send_message(&id, "Like this", with_file).expect("queues");
    let view = app.send_queued(&id).expect("sends now");
    assert!(agent.cancelled.load(std::sync::atomic::Ordering::SeqCst), "files need a new turn, so the run stops first");
    assert_eq!(view.queued.len(), 1);
    agent.finish("stopped");
    assert!(app.feature(&id).expect("loads").queued.is_empty());
}

#[test]
fn pasted_images_are_saved_where_the_agent_can_read_them() {
    let (app, _, id) = held(true);
    let path = app.save_paste(&id, "iVBORw0KGgo=").expect("saves");
    assert!(path.starts_with("/repo/.threadline/attachments/FEAT-1/paste-") && path.ends_with(".png"), "{path}");
    assert!(app.save_paste(&id, "").is_err());
}

#[test]
fn rewinding_the_chat_resumes_the_session_at_the_turn_before_in_a_copy() {
    let (app, agent, id) = held(true);
    agent.finish("built");
    let second = app.send_message(&id, "Also allow two codes", SendOptions::default()).expect("runs");
    let seq = second.session.turns.last().expect("turn").seq;
    agent.finish("two codes");
    let preview = app.rewind_preview(&id, seq).expect("previews");
    assert!(preview.files.as_ref().is_some_and(|f| f.len() == 1), "files were saved before the run");
    assert!(!preview.fresh);
    let view = app.rewind(&id, seq, true, true).expect("rewinds");
    assert!(view.session.undo.is_some_and(|u| u.chat && u.files));
    assert_eq!(view.session.turns.len(), 1, "the rewound message is out of the chat");
    let next = view.session.next.expect("session");
    assert_eq!((next.id.as_str(), next.at.as_deref(), next.fork), ("held-1", Some("m1"), true));

    app.send_message(&id, "Only one code after all", SendOptions::default()).expect("runs");
    let resumes = agent.resumes.lock().expect("lock").clone();
    assert_eq!(resumes.last(), Some(&(Some("held-1".to_string()), Some("m1".to_string()), true)));
    assert!(app.undo_rewind(&id).is_err(), "busy agent");
    agent.finish("one code");
    assert!(app.feature(&id).expect("loads").session.undo.is_none(), "a new run ends the undo");
}

#[test]
fn a_rewind_can_be_undone_and_files_only_keeps_the_chat() {
    let (app, agent, id) = held(true);
    agent.finish("built");
    let first = app.feature(&id).expect("loads").session.turns[0].seq;
    let view = app.rewind(&id, first, false, true).expect("rewinds files");
    assert_eq!(view.session.turns.len(), 1, "files only keeps the chat");
    assert_eq!(view.session.next.as_ref().map(|p| p.id.as_str()), Some("held-1"));
    let view = app.rewind(&id, first, true, false).expect("rewinds chat");
    assert!(view.session.next.is_none(), "back to before the first message starts fresh");
    let view = app.undo_rewind(&id).expect("undoes");
    assert_eq!(view.session.turns.len(), 1);
    assert_eq!(view.session.next.map(|p| p.id), Some("held-1".into()));
    assert!(app.rewind(&id, 9999, true, false).is_err());
}

#[test]
fn forking_a_reply_starts_a_feature_that_continues_from_it() {
    let (app, agent, id) = held(true);
    agent.finish("built");
    let seq = app.feature(&id).expect("loads").session.turns[0].seq;
    let fork = app.fork(&id, seq).expect("forks");
    assert!(fork.title.ends_with("· fork 1"));
    assert!(fork.spec_approved);
    assert_eq!(fork.session.forked_from.as_ref().map(|f| f.feature.clone()), Some(id.clone()));
    assert_eq!(fork.session.next.as_ref().and_then(|p| p.at.as_deref()), Some("m1"));
    assert_eq!(app.feature(&id).expect("loads").session.forks.len(), 1);
    app.send_message(&fork.id, "Try percent codes", SendOptions::default()).expect("runs in the fork");
    let prompts = agent.prompts.lock().expect("lock").clone();
    assert!(prompts.last().is_some_and(|p| p.0.contains("continuing our conversation") && p.0.contains(fork.id.as_str())));
    assert_eq!(agent.resumes.lock().expect("lock").last(), Some(&(Some("held-1".to_string()), Some("m1".to_string()), true)));
}

#[test]
fn clear_and_compact_act_on_the_session() {
    let (app, agent, id) = held(true);
    agent.finish("built");
    let view = app.send_message(&id, "/compact", SendOptions::default()).expect("compacts");
    assert_eq!(view.last_run.as_ref().map(|r| r.purpose), Some(tl_core::RunPurpose::Compact));
    assert_eq!(agent.prompts.lock().expect("lock").last().map(|p| p.0.clone()), Some("/compact".into()));
    agent.finish("compacted");
    let view = app.send_message(&id, "/clear", SendOptions::default()).expect("clears");
    assert!(view.session.next.is_none());
    app.send_message(&id, "Start again", SendOptions::default()).expect("runs");
    let prompts = agent.prompts.lock().expect("lock").clone();
    assert!(prompts.last().is_some_and(|p| p.1.is_none() && p.0.contains("Approved spec")), "a fresh session gets the spec again");
}

#[test]
fn helpers_are_recorded_and_the_main_chat_keeps_only_its_own_steps() {
    use tl_core::session::{TaskKind, TaskStatus};
    let agent = Arc::new(HeldAgent::new(true));
    *agent.opening.lock().expect("lock") = vec![
        AgentEvent::TaskStarted { id: "t1".into(), handle: "h1".into(), kind: TaskKind::Agent, name: "Explore".into(), description: "Find cart sums".into(), prompt: "Find every place".into() },
        AgentEvent::TaskStep { id: "t1".into(), tool: "Read".into(), target: "cart.py".into() },
        AgentEvent::TaskFinished { id: "t1".into(), status: TaskStatus::Done, summary: Some("14 files".into()), duration_ms: 38_000 },
    ];
    let (app, ..) = app_with(agent.clone(), agent.prompts.clone());
    let f = app.create_feature("Coupons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    let thread = app.thread(&f.id).expect("thread");
    assert!(thread.iter().any(|e| matches!(&e.kind, EventKind::TaskStarted { handle, .. } if handle == "h1")));
    assert!(thread.iter().any(|e| matches!(&e.kind, EventKind::TaskFinished { status: TaskStatus::Done, .. })));
    assert!(!thread.iter().any(|e| matches!(&e.kind, EventKind::AgentTool { .. })));
    assert!(app.stop_task(&f.id, "nope").is_err());
}

#[test]
fn terminal_panes_restore_their_agent_session_and_close_with_the_layout() {
    use tl_core::ports::Terminals;
    use tl_core::terminal::{PaneKind, PaneNode, SplitDir, TermLayout, TermPane, TermTab};
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Coupons in cart").expect("creates");
    assert_eq!(app.term_layout(&f.id).expect("layout"), TermLayout::default());
    let claude = TermPane::new("p-claude", PaneKind::Agent { agent: "claude_code".into(), session: Some("5d1c-aa".into()), started: false });
    let shell = TermPane::new("p-shell", PaneKind::Shell);
    let split = PaneNode::Split { dir: SplitDir::Right, ratio: 0.5, a: Box::new(PaneNode::Pane { pane: claude.clone() }), b: Box::new(PaneNode::Pane { pane: shell }) };
    let layout = TermLayout { tabs: vec![TermTab { id: "t1".into(), root: split, focus: "p-claude".into(), zoom: None }], active: Some("t1".into()) };
    app.save_term_layout(&f.id, layout.clone()).expect("saves");

    let attached = app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("attaches");
    assert!(attached.running);
    app.attach_pane(&f.id, "p-shell", 100, 30, false).expect("attaches");
    app.write_pane("p-shell", "ls\r").expect("types");
    assert_eq!(app.attach_pane(&f.id, "p-shell", 100, 30, false).expect("attaches again").data, "bHMN");
    let terminals = TERMINALS.with(|t| t.clone());
    let opened = terminals.opened.lock().expect("lock").clone();
    assert_eq!(opened.len(), 2, "attaching twice doesn't start a second shell");
    assert_eq!(opened[0].2.as_deref(), Some("claude --session-id 5d1c-aa"));
    assert_eq!(opened[1].2, None);

    app.save_term_layout(&f.id, layout.clone()).expect("the app saves its own copy again");
    terminals.close("p-claude");
    app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("restores after a restart");
    assert_eq!(terminals.opened.lock().expect("lock").last().and_then(|o| o.2.clone()).as_deref(), Some("claude --resume 5d1c-aa"));

    let only_agent = TermLayout { tabs: vec![TermTab { id: "t1".into(), root: PaneNode::Pane { pane: claude }, focus: "p-claude".into(), zoom: None }], active: Some("t1".into()) };
    app.save_term_layout(&f.id, only_agent).expect("closes the shell pane");
    assert!(app.write_pane("p-shell", "x").is_err());
    assert!(app.attach_pane(&f.id, "p-shell", 100, 30, false).is_err());

    assert_eq!(app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("attaches").restored, None);
    *terminals.before.lock().expect("lock") = b"\x1b[32m12 passed\x1b[0m\r\n".to_vec();
    assert_eq!(app.attach_pane(&f.id, "p-claude", 100, 30, false).expect("attaches").restored.as_deref(), Some("12 passed"));
}

#[test]
fn the_command_line_opens_a_terminal_without_a_window() {
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Coupons in cart").expect("creates");
    let pane = app.new_pane(&f.id, None, Some("tests")).expect("opens");
    let layout = app.term_layout(&f.id).expect("layout");
    assert_eq!(layout.tabs.len(), 1);
    assert_eq!(layout.active.as_deref(), Some(layout.tabs[0].id.as_str()));
    assert_eq!(layout.tabs[0].focus, pane);
    assert_eq!(layout.pane(&pane).and_then(|p| p.title.as_deref()), Some("tests"));
    app.write_pane(&pane, "ls\r").expect("types");
    let (text, running, _, _) = app.read_pane(&pane, None).expect("reads");
    assert!(running && text.contains("ls"));
    let agent = app.new_pane(&f.id, Some("codex".into()), None).expect("opens an agent");
    assert_ne!(agent, pane);
    assert_eq!(app.term_layout(&f.id).expect("layout").tabs.len(), 2);
    assert!(app.read_pane("nope", None).is_err());
}

#[test]
fn an_agent_splits_names_reads_and_closes_terminals() {
    use tl_core::terminal::SplitDir;
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Coupons in cart").expect("creates");
    let first = app.split_pane(&f.id, None, SplitDir::Right, None).expect("opens the first pane");
    let second = app.split_pane(&f.id, None, SplitDir::Down, None).expect("splits the focused pane");
    let layout = app.term_layout(&f.id).expect("layout");
    assert_eq!((layout.tabs.len(), layout.panes().len()), (1, 2));
    assert_eq!(layout.tabs[0].focus, second);
    assert!(app.split_pane(&f.id, Some("nope"), SplitDir::Right, None).is_err());
    let named = app.rename_pane(&f.id, &first, Some("dev server")).expect("names");
    assert_eq!(named.pane(&first).and_then(|p| p.title.as_deref()), Some("dev server"));

    app.write_pane(&second, "echo one\r").expect("types");
    let (_, _, _, end) = app.read_pane(&second, None).expect("reads");
    app.write_pane(&second, "echo two\r").expect("types");
    let (text, ..) = app.read_pane(&second, Some(end)).expect("reads what came after");
    assert!(text.contains("two") && !text.contains("one"), "{text}");
    assert_eq!(app.read_pane(&second, Some(end + 9999)).expect("reads past the end").0, "");

    let left = app.close_pane(&f.id, &second).expect("closes");
    assert_eq!(left.panes().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [first.as_str()]);
    assert!(app.read_pane(&second, None).is_err());
    assert!(app.close_pane(&f.id, &second).is_err());
    for _ in 0..23 {
        app.split_pane(&f.id, Some(&first), SplitDir::Right, None).expect("splits");
    }
    assert!(app.split_pane(&f.id, Some(&first), SplitDir::Right, None).is_err(), "a feature stops at 24 terminals");
}

#[test]
fn terminal_commands_are_saved_per_repository_with_the_features_variables() {
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Coupons in cart").expect("creates");
    assert!(app.quick_commands(Some(&f.id)).expect("lists").items.is_empty());
    let list = app.save_quick_command(Some("Feature id"), "echo {feature} in {repo}").expect("saves");
    assert_eq!(app.save_quick_command(None, "echo {feature} in {repo}").expect("same").len(), 1);
    assert!(app.save_quick_command(None, "  ").is_err());
    let view = app.quick_commands(Some(&f.id)).expect("lists");
    assert_eq!(view.vars.feature, f.id.as_str());
    assert_eq!(view.items[0].name, "Feature id");
    assert!(view.items[0].run.starts_with(&format!("echo {} in ", f.id)), "{}", view.items[0].run);
    assert_eq!(app.quick_commands(None).expect("lists").items[0].run.split(' ').nth(1), Some("''"));
    assert!(app.remove_quick_command(&list[0].id).expect("removes").is_empty());
}

/// Replays `script` on every run and keeps the extra tool rules each run was given.
struct RuleWatcher {
    script: Vec<AgentEvent>,
    rules: Arc<Mutex<Vec<Vec<String>>>>,
}

impl tl_core::ports::AgentDriver for RuleWatcher {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Rules"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        tl_core::ports::Detection { agent: "claude_code".into(), label: "Rules".into(), installed: true, version: None, live_input: false }
    }
    fn start(&self, req: tl_core::ports::RunRequest, sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        self.rules.lock().expect("lock").push(req.allowed_tools);
        for e in &self.script {
            sink(e.clone());
        }
        Ok(Box::new(Never))
    }
}

#[test]
fn a_refused_tool_shows_in_the_thread_and_can_be_allowed_once_or_always() {
    let rules = Arc::new(Mutex::new(Vec::new()));
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Refused { name: "mcp__pencil__get_guidelines".into(), target: String::new(), rule: "mcp__pencil__get_guidelines".into() },
        AgentEvent::Finished { ok: true, summary: Some("I couldn't read the guidelines.".into()), duration_ms: 1, cost_usd: None },
    ];
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let (app, ..) = app_with(Arc::new(RuleWatcher { script, rules: rules.clone() }), prompts);
    let f = app.create_feature("Draw the settings screen").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    let refused = app.thread(&f.id).expect("thread").into_iter().filter(|e| matches!(&e.kind, EventKind::ToolRefused { rule, .. } if rule == "mcp__pencil__get_guidelines")).count();
    assert_eq!(refused, 1);

    app.allow_tool(&f.id, "mcp__pencil__get_guidelines", false, true).expect("allows once");
    app.send_message(&f.id, "And the footer", SendOptions::default()).expect("runs again");
    {
        let rules = rules.lock().expect("lock");
        assert_eq!(rules[0], Vec::<String>::new());
        assert_eq!(rules[1], ["mcp__pencil__get_guidelines"], "the retry may use it");
        assert_eq!(rules[2], Vec::<String>::new(), "once means the next run only");
    }

    app.allow_tool(&f.id, "WebFetch(domain:docs.rs)", true, true).expect("allows always");
    app.send_message(&f.id, "One more", SendOptions::default()).expect("runs");
    assert_eq!(app.always_allowed(), ["WebFetch(domain:docs.rs)"]);
    assert_eq!(rules.lock().expect("lock").last().expect("run"), &["WebFetch(domain:docs.rs)"]);
    let kinds: Vec<_> = app.thread(&f.id).expect("thread").into_iter().map(|e| e.kind).collect();
    assert!(kinds.iter().any(|k| matches!(k, EventKind::ToolAllowed { always: true, .. })));
    assert!(kinds.iter().any(|k| matches!(k, EventKind::MessageSent { text } if text.contains("WebFetch(domain:docs.rs)"))));

    assert_eq!(app.remember_tool("mcp__pencil__*").expect("remembers"), ["WebFetch(domain:docs.rs)", "mcp__pencil__*"]);
    assert_eq!(app.forget_tool("WebFetch(domain:docs.rs)").expect("forgets"), ["mcp__pencil__*"]);
    assert!(app.allow_tool(&f.id, "  ", true, true).is_err());
}

#[test]
fn files_open_from_the_feature_folder_and_saves_never_overwrite_the_agent() {
    let files = Arc::new(tl_testkit::MemoryFiles::with(&[("src/lib.rs", "old\n"), ("web/CartSummary.tsx", "x")]));
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() })];
    let (app, ..) = app_from(agents, prompts, Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), files.clone(), None);
    let f = app.create_feature("Coupons in cart").expect("creates");

    let before = app.read_file(&f.id, "src/lib.rs").expect("reads the repository");
    assert!(before.read_only);
    assert!(app.write_file(&f.id, "src/lib.rs", "mine", &before.version).is_err());
    assert!(app.create_file(&f.id, "new.ts", false).is_err(), "nothing changes before the feature has a folder");
    assert!(app.delete_file(&f.id, "src/lib.rs").is_err());
    assert_eq!(files.roots.lock().expect("lock").last().map(|p| p.as_path()), Some(Path::new("/repo")));

    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    let folder = Path::new("/repo/.threadline/worktrees/FEAT-1");
    files.folders.lock().expect("lock").push(folder.into());
    let open = app.read_file(&f.id, "src/lib.rs").expect("reads the feature folder");
    assert!(!open.read_only);
    assert_eq!(files.roots.lock().expect("lock").last().map(|p| p.as_path()), Some(folder));
    assert_eq!(app.search_files(Some(&f.id), "cart sum", None).expect("searches")[0].path, "web/CartSummary.tsx");
    assert_eq!(app.list_files(&f.id, "").expect("lists").entries.len(), 2);

    files.files.lock().expect("lock").insert("src/lib.rs".into(), "agent\n".into());
    let clash = app.write_file(&f.id, "src/lib.rs", "mine\n", &open.version).expect("answers");
    assert!(matches!(clash, tl_core::FileWrite::Conflict { ref body, .. } if body == "agent\n"));
    let fresh = app.read_file(&f.id, "src/lib.rs").expect("rereads");
    assert!(matches!(app.write_file(&f.id, "src/lib.rs", "mine\n", &fresh.version).expect("saves"), tl_core::FileWrite::Saved { .. }));
    assert_eq!(files.files.lock().expect("lock").get("src/lib.rs").map(String::as_str), Some("mine\n"));

    app.create_file(&f.id, "web/Coupon.tsx", false).expect("creates");
    app.rename_file(&f.id, "web/Coupon.tsx", "web/CouponField.tsx").expect("renames");
    let gone = app.delete_file(&f.id, "web/CouponField.tsx").expect("deletes");
    assert!(!files.files.lock().expect("lock").contains_key("web/CouponField.tsx"));
    assert_eq!(app.trashed_files(&f.id).expect("lists").into_iter().map(|t| t.path).collect::<Vec<_>>(), ["web/CouponField.tsx"]);
    assert_eq!(app.restore_file(&f.id, &gone.token).expect("undoes"), "web/CouponField.tsx");
    assert!(app.trashed_files(&f.id).expect("lists").is_empty());
    assert_eq!(app.import_files(&f.id, &["/Users/me/Desktop/logo.png".into(), "relative.png".into()], "web").expect("imports"), ["web/logo.png"]);
    assert!(files.files.lock().expect("lock").contains_key("web/CouponField.tsx"));
}

struct AsCodex(ScriptedAgent);

impl tl_core::ports::AgentDriver for AsCodex {
    fn id(&self) -> &'static str {
        "codex"
    }
    fn label(&self) -> &'static str {
        "Codex"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        self.0.detect()
    }
    fn start(&self, req: tl_core::ports::RunRequest, sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        self.0.start(req, sink)
    }
}

#[test]
fn switching_agents_hands_over_the_thread_and_each_agent_resumes_its_own_session() {
    let claude_prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let codex_prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let claude = ScriptedAgent {
        script: vec![
            AgentEvent::Session("s-1".into()),
            AgentEvent::Text("Added the dialog.".into()),
            AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: Some(0.02) },
        ],
        prompts: claude_prompts.clone(),
    };
    let usage = tl_core::ports::TokenUsage { input_tokens: 1200, cached_input_tokens: 800, output_tokens: 40 };
    let limits = vec![tl_core::usage::LimitWindow::new(300, 12.0, Some(1_000))];
    let codex = AsCodex(ScriptedAgent {
        script: vec![
            AgentEvent::Session("t-1".into()),
            AgentEvent::Tool { name: "Bash".into(), target: "npm test".into() },
            AgentEvent::Usage(usage),
            AgentEvent::Limits { windows: limits, hit: false, resets_ms: None },
            AgentEvent::Finished { ok: true, summary: Some("Tests added.".into()), duration_ms: 1, cost_usd: None },
        ],
        prompts: codex_prompts.clone(),
    });
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(claude), Arc::new(codex)];
    let (app, _, _, _, _) = app_from(agents, Arc::new(Mutex::new(Vec::new())), Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), None);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let with = |agent: &str| SendOptions { agent: Some(agent.into()), ..SendOptions::default() };
    app.send_message(&f.id, "Build the dialog", with("claude_code")).expect("claude runs");
    app.send_message(&f.id, "Now add tests", with("codex")).expect("codex runs");
    app.send_message(&f.id, "Make them faster", with("codex")).expect("codex resumes");
    app.send_message(&f.id, "Polish the copy", with("claude_code")).expect("claude takes it back");

    let codex_prompts = codex_prompts.lock().expect("lock");
    let (handover, resume) = &codex_prompts[0];
    assert_eq!(resume, &None, "Claude Code's session can't be resumed by Codex");
    assert!(handover.contains("taking over this thread from Scripted"));
    assert!(handover.contains("- Build the dialog"));
    assert!(handover.contains("The last reply:\nAdded the dialog."));
    assert!(handover.contains("Approved spec:"), "a new session gets the whole brief");
    assert!(handover.contains("My message:\nNow add tests"));
    assert!(!handover.contains("- Now add tests"), "the message being sent is not repeated as history");
    assert_eq!(codex_prompts[1].1.as_deref(), Some("t-1"), "Codex resumes its own thread");
    assert!(!codex_prompts[1].0.contains("taking over"));

    let claude_prompts = claude_prompts.lock().expect("lock");
    assert_eq!(claude_prompts[1].1, None, "switching back starts a new Claude Code session");
    assert!(claude_prompts[1].0.contains("taking over this thread from Codex"));
    assert!(claude_prompts[1].0.contains("The last reply:\nTests added."));

    let kinds: Vec<_> = app.thread(&f.id).expect("thread").into_iter().map(|e| e.kind).collect();
    assert_eq!(kinds.iter().filter(|k| matches!(k, EventKind::AgentUsage { input_tokens: 1200, output_tokens: 40, .. })).count(), 2);
    assert_eq!(app.feature(&f.id).expect("loads").last_run.and_then(|r| r.session_id), Some("s-1".into()));
}

#[test]
fn a_codex_command_refused_the_network_asks_for_permission_like_claude() {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let codex = AsCodex(ScriptedAgent {
        script: vec![
            AgentEvent::Session("t-1".into()),
            AgentEvent::Refused { name: "Bash".into(), target: "curl https://example.com".into(), rule: "codex:network".into() },
            AgentEvent::Finished { ok: true, summary: Some("6".into()), duration_ms: 1, cost_usd: None },
        ],
        prompts: prompts.clone(),
    });
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(codex)];
    let (app, _, _, _, _) = app_from(agents, prompts.clone(), Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), None);
    let f = app.create_feature("Fetch rates").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Get today's rates", SendOptions { agent: Some("codex".into()), allow_commands: false, ..SendOptions::default() }).expect("runs");
    let asked = app.feature(&f.id).expect("loads").asked.expect("needs permission");
    assert_eq!(asked.kind, tl_core::feature::AskKind::Permission);
    assert_eq!(asked.text, "curl https://example.com");
    app.allow_tool(&f.id, "codex:network", false, false).expect("allows");
    let kinds: Vec<_> = app.thread(&f.id).expect("thread").into_iter().map(|e| e.kind).collect();
    assert!(kinds.iter().any(|k| matches!(k, EventKind::ToolAllowed { rule, always: false } if rule == "codex:network")));
    assert_eq!(prompts.lock().expect("lock").len(), 2, "allowing asks Codex to try again");
}

/// Stops at the plan limit on its first run, then works normally.
struct LimitedOnce {
    resets_ms: Option<i64>,
    stream: bool,
    runs: std::sync::atomic::AtomicUsize,
    prompts: Prompts,
}

impl tl_core::ports::AgentDriver for LimitedOnce {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Limited"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        tl_core::ports::Detection { agent: "claude_code".into(), label: "Limited".into(), installed: true, version: None, live_input: false }
    }
    fn start(&self, req: tl_core::ports::RunRequest, sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        if let Ok(mut p) = self.prompts.lock() {
            p.push((req.prompt, req.resume_session));
        }
        sink(AgentEvent::Session("s-1".into()));
        if self.runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            if self.stream {
                let window = tl_core::LimitWindow::new(300, 100.0, self.resets_ms);
                sink(AgentEvent::Limits { windows: vec![window], hit: true, resets_ms: self.resets_ms });
            }
            sink(AgentEvent::Finished { ok: false, summary: Some("You've hit your limit".into()), duration_ms: 1, cost_usd: None });
        } else {
            sink(AgentEvent::Finished { ok: true, summary: Some("done".into()), duration_ms: 1, cost_usd: None });
        }
        Ok(Box::new(Never))
    }
}

fn limited(resets_ms: Option<i64>, stream: bool) -> (App, Prompts) {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let agent = Arc::new(LimitedOnce { resets_ms, stream, runs: Default::default(), prompts: prompts.clone() });
    let (app, prompts, ..) = app_with(agent, prompts);
    (app, prompts)
}

fn kinds(app: &App, id: &tl_core::FeatureId) -> Vec<EventKind> {
    app.thread(id).expect("thread").into_iter().map(|e| e.kind).collect()
}

#[test]
fn a_run_stopped_by_the_limit_goes_on_after_the_reset() {
    let (app, prompts) = limited(Some(1), true);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("starts");
    let started = std::time::Instant::now();
    while prompts.lock().expect("prompts").len() < 2 && started.elapsed() < std::time::Duration::from_secs(5) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
    let events = kinds(&app, &f.id);
    assert!(events.iter().any(|k| matches!(k, EventKind::RunPaused { resets_ms: Some(1), resumes: true, .. })), "{events:?}");
    assert!(events.iter().any(|k| matches!(k, EventKind::PauseEnded { resumed: true, .. })));
    assert_eq!(prompts.lock().expect("prompts").len(), 2, "the run went on by itself");
    assert!(app.feature(&f.id).expect("loads").paused.is_none());
}

#[test]
fn a_paused_run_waits_and_can_be_called_off() {
    let later = 9_000_000_000_000;
    let (app, prompts) = limited(Some(later), true);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let view = app.send_message(&f.id, "Build it", SendOptions::default()).expect("starts");
    let paused = view.paused.clone().expect("paused");
    assert_eq!((paused.resets_ms, paused.resumes), (Some(later), true));
    let build = |v: &tl_core::FeatureView| v.stages.iter().find(|s| s.id == tl_core::StageId::Build).map(|s| s.status);
    assert_eq!(build(&view), Some(StageStatus::Waiting), "a run that goes on by itself doesn't need you");
    assert_ne!(view.group, FeatureGroup::NeedsYou);
    let view = app.cancel_resume(&f.id).expect("calls off");
    assert!(view.paused.is_none());
    assert_eq!(build(&view), Some(StageStatus::NeedsYou), "a plan limit is not a failed run");
    assert_eq!(view.last_run.as_ref().and_then(|r| r.end), Some(tl_core::RunEnd::Interrupted));
    assert!(kinds(&app, &f.id).iter().any(|k| matches!(k, EventKind::PauseEnded { resumed: false, .. })));
    assert_eq!(prompts.lock().expect("prompts").len(), 1);
}

#[test]
fn a_limit_named_only_in_the_agents_words_pauses_without_a_time() {
    let (app, prompts) = limited(None, false);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let view = app.send_message(&f.id, "Build it", SendOptions::default()).expect("starts");
    let paused = view.paused.expect("paused");
    assert_eq!((paused.resets_ms, paused.resumes), (None, false), "with no reset time it can't go on by itself");
    assert_eq!(prompts.lock().expect("prompts").len(), 1);
}

fn wait_for_runs(prompts: &Prompts, n: usize) {
    let started = std::time::Instant::now();
    while prompts.lock().expect("prompts").len() < n && started.elapsed() < std::time::Duration::from_secs(5) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
}

#[test]
fn a_spec_review_stopped_by_the_limit_runs_again_after_the_reset() {
    let (app, prompts) = limited(Some(1), true);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.review_spec(&f.id).expect("starts");
    wait_for_runs(&prompts, 2);
    assert_eq!(prompts.lock().expect("prompts").len(), 2, "the review ran again by itself");
    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.last_run.expect("run").purpose, tl_core::RunPurpose::SpecReview);
    assert!(view.paused.is_none());
}

#[test]
fn a_design_round_stopped_by_the_limit_is_drawn_again_with_the_same_brief() {
    let (app, prompts) = limited(Some(1), true);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.request_design(&f.id, "Calm and roomy", SendOptions::default()).expect("starts");
    wait_for_runs(&prompts, 2);
    let briefs: Vec<String> = kinds(&app, &f.id).into_iter().filter_map(|k| if let EventKind::DesignRequested { brief, .. } = k { Some(brief) } else { None }).collect();
    assert_eq!(briefs, ["Calm and roomy", "Calm and roomy"]);
    assert_eq!(app.feature(&f.id).expect("loads").last_run.expect("run").purpose, tl_core::RunPurpose::Design);
}

fn until(mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("timed out");
}

#[test]
fn a_lead_starts_a_worker_that_asks_and_gets_its_answer() {
    use tl_app::orchestration::{CliSetup, WorkerRequest};
    use tl_core::orchestration::{LogKind, WorkState};
    let (app, agent, lead) = held(true);
    app.set_cli(CliSetup { env: vec![("THREADLINE_SOCKET".into(), "/data/daemon.sock".into())], guide: Some("/data/cli/threadline-guide.md".into()) });
    assert!(app.start_worker(&lead, WorkerRequest { task: "  ".into(), ..WorkerRequest::default() }).is_err());
    let w = app.start_worker(&lead, WorkerRequest { title: Some("API".into()), task: "Add the redeem endpoint".into(), ..WorkerRequest::default() }).expect("starts");
    assert_eq!((w.title.as_str(), w.parent.as_ref()), ("API", Some(&lead)));
    assert!(w.spec_approved && w.last_run.as_ref().is_some_and(|r| r.running));
    assert_eq!(w.branch_from, app.feature(&lead).expect("lead").last_run.map(|r| r.branch), "starts from the lead's branch");
    assert_eq!(app.feature(&lead).expect("lead").workers, vec![w.id.clone()]);
    {
        let prompts = agent.prompts.lock().expect("lock");
        let first = &prompts.last().expect("prompt").0;
        assert!(first.contains("You are a worker for FEAT-1") && first.contains("Add the redeem endpoint"));
        assert!(first.contains("/data/cli/threadline-guide.md"));
        let env = agent.envs.lock().expect("lock").last().cloned().expect("env");
        assert!(env.contains(&("THREADLINE_FEATURE".into(), w.id.to_string())));
        assert!(env.contains(&("THREADLINE_SOCKET".into(), "/data/daemon.sock".into())));
    }

    let asker = {
        let (app, id) = (app.clone(), w.id.clone());
        std::thread::spawn(move || app.ask(&id, "Same field as coupons?", std::time::Duration::from_secs(5)))
    };
    until(|| app.feature(&w.id).is_ok_and(|f| f.asked.is_some()));
    assert_eq!(WorkState::of(&app.feature(&w.id).expect("loads")), WorkState::NeedsYou);
    app.reply(&w.id, "Yes, the same field").expect("answers");
    assert_eq!(asker.join().expect("joins").expect("asks").as_deref(), Some("Yes, the same field"));
    assert_eq!(WorkState::of(&app.feature(&w.id).expect("loads")), WorkState::Working);

    app.reply(&w.id, "Also handle expired cards").expect("goes in as a message");
    assert!(agent.received.lock().expect("lock").contains(&"Also handle expired cards".to_string()));
    assert_eq!(app.ask(&w.id, "Anything else?", std::time::Duration::from_millis(20)).expect("asks"), None);

    app.lead_note(&lead, "API first, then UI").expect("notes");
    let view = app.workers(&lead).expect("view");
    assert_eq!(view.workers.len(), 1);
    let kinds: Vec<LogKind> = view.log.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, [LogKind::Started, LogKind::Asked, LogKind::Answered, LogKind::Asked, LogKind::Note]);
    assert_eq!(app.stop_all(&lead).expect("stops"), 2);
}

#[test]
fn the_lead_and_its_workers_message_each_other_and_wait_on_the_persons_decision() {
    use std::time::Duration;
    use tl_app::orchestration::WorkerRequest;
    use tl_core::mailbox::{Delivery, MailKind};
    use tl_core::orchestration::{LogKind, WorkState};
    let (app, agent, lead) = held(true);
    let w = app.start_worker(&lead, WorkerRequest { task: "Add the refunds API".into(), ..WorkerRequest::default() }).expect("starts").id;
    let received = |needle: &str| agent.received.lock().expect("lock").iter().any(|m| m.contains(needle));

    let report = app.send_mail(Some(&w), &lead, MailKind::Report, "Half done", None).expect("reports");
    assert_eq!(report.delivery, Delivery::Live, "the running lead gets it in its session");
    assert!(received("Progress from FEAT-2 (worker, Claude Code):\nHalf done"));
    assert_eq!(app.send_mail(None, &w, MailKind::Send, "Keep it small", None).expect("sends").delivery, Delivery::Live);
    assert!(received("Message from the person:\nKeep it small"));
    assert!(app.send_mail(Some(&w), &w, MailKind::Send, "me", None).is_err(), "not to itself");
    let stranger = app.create_feature("Something else").expect("creates").id;
    assert!(app.send_mail(Some(&w), &stranger, MailKind::Send, "hi", None).is_err(), "only within the team");

    let asker = {
        let (app, w) = (app.clone(), w.clone());
        std::thread::spawn(move || app.ask_agent(&w, None, "Which table holds refunds?", Duration::from_secs(5)))
    };
    until(|| app.inbox(&lead, false).is_ok_and(|i| i.mail.iter().any(|m| m.kind == MailKind::Ask)));
    assert!(received("Question from FEAT-2") && received("threadline orchestration reply FEAT-2"));
    assert_eq!(WorkState::of(&app.feature(&w).expect("loads")), WorkState::Working, "asking the lead doesn't wait on you");
    let reply = app.send_mail(Some(&lead), &w, MailKind::Reply, "The refunds table", None).expect("replies");
    assert_eq!(reply.delivery, Delivery::Answered);
    let (asked, answer) = asker.join().expect("joins").expect("asks");
    assert_eq!((asked.to, answer.as_deref()), (lead.clone(), Some("The refunds table")));

    let inbox = app.inbox(&lead, true).expect("inbox");
    assert_eq!((inbox.mail.len(), inbox.unread), (3, 0));
    assert_eq!(app.inbox(&lead, false).expect("again").unread, 0, "read once listed");
    assert_eq!(app.inbox(&w, false).expect("worker").unread, 2);

    agent.finish("API done");
    let woke = app.send_mail(Some(&lead), &w, MailKind::Send, "Also handle partial refunds", None).expect("wakes");
    assert_eq!(woke.delivery, Delivery::Started);
    assert!(agent.prompts.lock().expect("lock").last().expect("prompt").0.contains("Also handle partial refunds"));

    let gate = {
        let (app, w) = (app.clone(), w.clone());
        std::thread::spawn(move || app.open_gate(&w, "Refund to the card or store credit?", &["Card".into(), "Store credit".into()], Duration::from_secs(5)))
    };
    until(|| app.feature(&w).is_ok_and(|f| f.gate.is_some()));
    let waiting = app.feature(&w).expect("loads");
    assert_eq!(WorkState::of(&waiting), WorkState::NeedsYou);
    assert!(waiting.stages.iter().any(|s| s.say.code == "build_gate"));
    assert!(app.open_gate(&w, "Another?", &[], Duration::ZERO).is_err(), "one decision at a time");
    app.resolve_gate(&w, "Card", Some("Only for orders under 30 days")).expect("decides");
    let (_, choice) = gate.join().expect("joins").expect("gates");
    assert_eq!(choice.as_deref(), Some("The person decided \"Refund to the card or store credit?\": Card\nOnly for orders under 30 days"));
    assert_eq!(WorkState::of(&app.feature(&w).expect("loads")), WorkState::Working);
    assert!(app.resolve_gate(&w, "Card", None).is_err(), "already decided");

    let (_, none) = app.open_gate(&w, "Ship today?", &["Yes".into(), "No".into()], Duration::ZERO).expect("opens without waiting");
    assert_eq!(none, None);
    app.resolve_gate(&w, "No", None).expect("decides later");
    assert!(received("The person decided \"Ship today?\": No"), "a decision after the wait goes into the session");

    let view = app.workers(&lead).expect("view");
    assert_eq!(view.mail.len(), 5);
    let kinds: Vec<LogKind> = view.log.iter().map(|l| l.kind).filter(|k| matches!(k, LogKind::Gate | LogKind::Decided)).collect();
    assert_eq!(kinds, [LogKind::Gate, LogKind::Decided, LogKind::Gate, LogKind::Decided]);
}

#[test]
fn workers_wait_for_their_dependencies_and_a_free_slot_and_nest_three_deep() {
    use tl_app::orchestration::WorkerRequest;
    use tl_core::orchestration::{DropReason, LogKind, WorkState};
    use tl_core::FeatureId;
    let (app, agent, lead) = held(true);
    let task = |t: &str| WorkerRequest { task: t.into(), ..WorkerRequest::default() };
    let state = |id: &FeatureId| WorkState::of(&app.feature(id).expect("loads"));
    assert_eq!(app.parallel_agents(), 3);

    let a = app.start_worker(&lead, task("API")).expect("starts").id;
    let b = app.start_worker(&lead, WorkerRequest { after: vec![a.clone()], ..task("UI") }).expect("waits").id;
    assert_eq!(state(&b), WorkState::Waiting);
    assert!(app.start_worker(&lead, WorkerRequest { after: vec![lead.clone()], ..task("Loop") }).is_err());
    agent.finish("API done");
    assert_eq!(state(&a), WorkState::Done);
    assert_eq!(state(&b), WorkState::Working, "starts once API is done");
    assert!(agent.prompts.lock().expect("lock").last().expect("prompt").0.contains("You are a worker for FEAT-1"));

    let c = app.start_worker(&lead, task("Docs")).expect("starts").id;
    let d = app.start_worker(&lead, task("Tests")).expect("waits for a slot").id;
    assert_eq!((state(&c), state(&d)), (WorkState::Working, WorkState::Waiting));
    assert_eq!(app.feature(&d).expect("loads").waiting_for, Some(vec![]));
    agent.finish("Docs done");
    assert_eq!(state(&d), WorkState::Working, "takes the freed slot");

    let e = app.start_worker(&b, task("UI copy")).expect("nests").id;
    let f = app.start_worker(&e, task("Korean copy")).expect("nests again").id;
    assert!(app.start_worker(&f, task("Too deep")).is_err());
    let view = app.workers(&lead).expect("view");
    let tree: Vec<(String, u32)> = view.workers.iter().map(|w| (w.id.to_string(), w.depth)).collect();
    let expect = |id: &FeatureId, depth: u32| (id.to_string(), depth);
    assert_eq!(tree, [expect(&a, 1), expect(&b, 1), expect(&e, 2), expect(&f, 3), expect(&c, 1), expect(&d, 1)]);
    assert_eq!(view.workers[2].parent.as_ref(), Some(&b));

    app.stop_all(&lead).expect("stops");
    assert_eq!((state(&e), state(&f)), (WorkState::Queued, WorkState::Queued), "waiting workers are called off");
    assert!(app.workers(&lead).expect("view").log.iter().any(|l| l.kind == LogKind::Dropped && l.worker.as_ref() == Some(&f) && l.reason == Some(DropReason::Stopped)));

    app.set_parallel_agents(1);
    let g = app.start_worker(&lead, task("Changelog")).expect("starts");
    let g2 = app.start_worker(&lead, task("Release note")).expect("waits");
    assert_eq!((WorkState::of(&g), WorkState::of(&g2)), (WorkState::Working, WorkState::Waiting), "one agent at once");
    let h = app.start_worker(&lead, WorkerRequest { after: vec![FeatureId::from_number(99)], ..task("Ghost") }).is_err();
    assert!(h, "dependencies must exist");
}

#[test]
fn a_worker_starts_from_another_workers_saved_result() {
    use tl_app::orchestration::WorkerRequest;
    use tl_core::orchestration::WorkState;
    let (app, agent, lead) = held(true);
    let task = |t: &str| WorkerRequest { task: t.into(), ..WorkerRequest::default() };
    let a = app.start_worker(&lead, task("Coupon")).expect("starts").id;
    let b = app.start_worker(&lead, WorkerRequest { input_from: Some(a.clone()), ..task("Test the coupon") }).expect("waits").id;
    let tester = app.feature(&b).expect("loads");
    assert_eq!((WorkState::of(&tester), tester.worker_input_from.as_ref(), tester.worker_input.as_ref()), (WorkState::Waiting, Some(&a), None));
    assert!(app.start_worker(&lead, WorkerRequest { input_from: Some(lead.clone()), ..task("Self") }).is_err(), "only a worker of the same lead");
    assert!(app.start_worker(&lead, WorkerRequest { input_from: Some(a.clone()), from: Some("main".into()), ..task("Both") }).is_err());

    agent.finish("Coupon done");
    let saved = app.feature(&a).expect("loads").worker_output.expect("the coupon worker's result is saved");
    assert_eq!(saved.worker, a);
    let tester = app.feature(&b).expect("loads");
    assert_eq!(WorkState::of(&tester), WorkState::Working, "starts once its source is done");
    assert_eq!(tester.worker_input.as_ref(), Some(&saved));
    assert_eq!(tester.last_run.as_ref().map(|r| r.base.as_str()), Some(saved.commit.as_str()), "its folder starts at the saved commit");
    assert!(agent.prompts.lock().expect("lock").last().expect("prompt").0.contains(&format!("starts at the saved result of {a}")));
    let view = app.workers(&lead).expect("view");
    let row = view.workers.iter().find(|w| w.id == b).expect("tester row");
    assert_eq!((row.input_from.as_ref(), row.input.as_ref()), (Some(&a), Some(&saved)));

    let c = app.start_worker(&lead, WorkerRequest { input_from: Some(a.clone()), ..task("Review the coupon") }).expect("starts at once");
    assert_eq!(c.worker_input.as_ref(), Some(&saved), "a done source hands over its result right away");
}

const FAR: i64 = 9_000_000_000_000;
const WORK: &str = "/accounts/claude_code/work";

type Started = Arc<Mutex<Vec<(String, Option<String>, Option<std::path::PathBuf>)>>>;

/// Claude Code with two sign-ins. Each folder's plan use is set by the test; a run on an account
/// that ran out stops at its limit, even when its last reading didn't show it yet.
struct TwoAccounts {
    used: Mutex<std::collections::HashMap<Option<std::path::PathBuf>, (f64, i64)>>,
    out: Mutex<std::collections::HashSet<Option<std::path::PathBuf>>>,
    carries: bool,
    /// The service turns down a session moved to the work account, as it may for another account's history.
    refuses_moved: std::sync::atomic::AtomicBool,
    started: Started,
}

impl TwoAccounts {
    fn use_up(&self, home: Option<&str>, resets: i64) {
        self.used.lock().expect("lock").insert(home.map(std::path::PathBuf::from), (100.0, resets));
        self.runs_out(home);
    }

    fn runs_out(&self, home: Option<&str>) {
        self.out.lock().expect("lock").insert(home.map(std::path::PathBuf::from));
    }
}

impl tl_core::ports::AgentDriver for TwoAccounts {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Claude Code"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        tl_core::ports::Detection { agent: "claude_code".into(), label: "Claude Code".into(), installed: true, version: None, live_input: false }
    }
    fn start(&self, req: tl_core::ports::RunRequest, sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        let n = {
            let mut s = self.started.lock().expect("lock");
            s.push((req.prompt.clone(), req.resume_session.clone(), req.home.clone()));
            s.len()
        };
        sink(AgentEvent::Session(req.resume_session.clone().unwrap_or_else(|| format!("s-{n}"))));
        let resets = self.used.lock().expect("lock").get(&req.home).map(|u| u.1).unwrap_or(FAR);
        if req.resume_session.is_some() && req.home.as_deref() == Some(std::path::Path::new(WORK)) && self.refuses_moved.load(std::sync::atomic::Ordering::SeqCst) {
            sink(AgentEvent::Finished { ok: false, summary: Some("invalid_encrypted_content".into()), duration_ms: 1, cost_usd: None });
            return Ok(Box::new(Never));
        }
        if self.out.lock().expect("lock").contains(&req.home) {
            self.used.lock().expect("lock").insert(req.home.clone(), (100.0, resets));
            sink(AgentEvent::Limits { windows: vec![tl_core::LimitWindow::new(300, 100.0, Some(resets))], hit: true, resets_ms: Some(resets) });
            sink(AgentEvent::Finished { ok: false, summary: Some("You've hit your limit".into()), duration_ms: 1, cost_usd: None });
        } else {
            sink(AgentEvent::Text("Added the banner.".into()));
            sink(AgentEvent::Checkpoint(format!("m-{n}")));
            sink(AgentEvent::Finished { ok: true, summary: Some("done".into()), duration_ms: 1, cost_usd: None });
        }
        Ok(Box::new(Never))
    }
    fn usage(&self, home: Option<&std::path::Path>) -> Option<tl_core::ports::UsageReading> {
        let (used, resets) = self.used.lock().expect("lock").get(&home.map(std::path::Path::to_path_buf)).copied().unwrap_or((10.0, FAR));
        let report = tl_core::UsageReport::ok("claude_code", vec![tl_core::LimitWindow::new(300, used, Some(resets))], Some("Max".into()), tl_core::UsageSource::Account, 0);
        Some(tl_core::ports::UsageReading { report, retry_after_ms: None })
    }
    fn identity(&self, home: Option<&std::path::Path>) -> tl_core::account::AccountIdentity {
        let email = match home {
            None => "me@own.dev".to_string(),
            Some(h) => format!("{}@work.dev", h.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        };
        tl_core::account::AccountIdentity { email: Some(email), ..Default::default() }
    }
    fn sign_in(&self) -> Option<tl_core::ports::SignIn> {
        Some(tl_core::ports::SignIn { env: "CLAUDE_CONFIG_DIR", command: "claude auth login" })
    }
    fn carry_session(&self, _session: &str, _from: Option<&std::path::Path>, _to: Option<&std::path::Path>) -> bool {
        self.carries
    }
    fn can_resume(&self) -> bool {
        true
    }
    fn can_rewind(&self) -> bool {
        true
    }
}

fn two_accounts(carries: bool, prefs: tl_core::AccountPrefs) -> (App, Arc<TwoAccounts>) {
    let agent = Arc::new(TwoAccounts { used: Default::default(), out: Default::default(), carries, refuses_moved: Default::default(), started: Default::default() });
    let files = Arc::new(tl_testkit::MemoryAccounts::default());
    *files.book.lock().expect("lock") = tl_core::account::AccountBook {
        accounts: vec![tl_core::account::Account { id: "work".into(), agent: "claude_code".into(), dir: Some(WORK.into()), added_ms: 1 }],
        prefs,
        ..Default::default()
    };
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let (app, ..) = app_from(vec![agent.clone()], prompts, Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), Some(files));
    (app, agent)
}

fn started_feature(app: &App) -> tl_core::FeatureId {
    let f = app.create_feature("Low-stock alerts").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    f.id
}

#[test]
fn a_run_that_hits_its_limit_goes_on_with_the_next_ready_account() {
    let (app, agent) = two_accounts(true, tl_core::AccountPrefs::default());
    let id = started_feature(&app);
    app.send_message(&id, "Add the banner", SendOptions::default()).expect("first run");
    agent.runs_out(None);
    app.send_message(&id, "Now the count", SendOptions::default()).expect("second run");

    let started = agent.started.lock().expect("lock").clone();
    assert_eq!(started.len(), 3, "the run that hit the limit went on right away");
    assert_eq!((started[1].1.as_deref(), started[1].2.as_deref()), (Some("s-1"), None));
    assert_eq!(started[2].2.as_deref(), Some(std::path::Path::new(WORK)), "with the next account's folder");
    assert_eq!(started[2].1.as_deref(), Some("s-1"), "the session moved with it");
    let events = kinds(&app, &id);
    assert!(
        events.iter().any(|k| matches!(k, EventKind::AccountSwitched { from, to, from_label, to_label, back_ms: Some(FAR), .. }
            if from == "system" && to == "work" && from_label == "me@own.dev" && to_label == "work@work.dev")),
        "{events:?}"
    );
    assert!(!events.iter().any(|k| matches!(k, EventKind::RunPaused { .. })));
    let view = app.feature(&id).expect("loads");
    assert_eq!(view.last_run.and_then(|r| r.account).as_deref(), Some("work"));
    assert!(view.paused.is_none());

    app.send_message(&id, "And the color", SendOptions::default()).expect("third run");
    let started = agent.started.lock().expect("lock").clone();
    assert_eq!(started[3].2.as_deref(), Some(std::path::Path::new(WORK)), "while the own sign-in is used up, new messages stay on the next account");
    assert_eq!(kinds(&app, &id).iter().filter(|k| matches!(k, EventKind::AccountSwitched { .. })).count(), 1, "noted once");
}

#[test]
fn a_session_that_cant_follow_the_account_is_handed_over() {
    let (app, agent) = two_accounts(false, tl_core::AccountPrefs::default());
    let id = started_feature(&app);
    app.send_message(&id, "Add the banner", SendOptions::default()).expect("first run");
    agent.runs_out(None);
    app.send_message(&id, "Now the count", SendOptions::default()).expect("second run");
    let started = agent.started.lock().expect("lock").clone();
    let (prompt, resume, home) = &started[2];
    assert_eq!((resume.as_deref(), home.as_deref()), (None, Some(std::path::Path::new(WORK))));
    assert!(prompt.contains("can't be resumed here") && prompt.contains("- Now the count") && prompt.contains("Approved spec"), "{prompt}");
}

#[test]
fn a_moved_session_the_service_refuses_starts_over_with_a_handoff() {
    let (app, agent) = two_accounts(true, tl_core::AccountPrefs::default());
    agent.refuses_moved.store(true, std::sync::atomic::Ordering::SeqCst);
    let id = started_feature(&app);
    app.send_message(&id, "Add the banner", SendOptions::default()).expect("first run");
    agent.runs_out(None);
    app.send_message(&id, "Now the count", SendOptions::default()).expect("second run");
    let started = agent.started.lock().expect("lock").clone();
    assert_eq!(started.len(), 4, "limit, moved session refused, then a fresh start");
    assert_eq!((started[2].1.as_deref(), started[2].2.as_deref()), (Some("s-1"), Some(std::path::Path::new(WORK))));
    let (prompt, resume, home) = &started[3];
    assert_eq!((resume.as_deref(), home.as_deref()), (None, Some(std::path::Path::new(WORK))));
    assert!(prompt.contains("can't be resumed here") && prompt.contains("Added the banner."), "{prompt}");
    assert!(app.feature(&id).expect("loads").last_run.is_some_and(|r| !r.running));
}

#[test]
fn a_fork_picks_up_its_session_on_whichever_account_is_ready() {
    let (app, agent) = two_accounts(true, tl_core::AccountPrefs::default());
    let id = started_feature(&app);
    let view = app.send_message(&id, "Add the banner", SendOptions::default()).expect("runs on the own sign-in");
    let first = view.session.turns.first().expect("turn").seq;
    agent.use_up(None, FAR);
    let fork = app.fork(&id, first).expect("forks");
    app.send_message(&fork.id, "Try a toast instead", SendOptions::default()).expect("runs in the fork");
    let started = agent.started.lock().expect("lock").clone();
    let (_, resume, home) = started.last().expect("run");
    assert_eq!((resume.as_deref(), home.as_deref()), (Some("s-1"), Some(std::path::Path::new(WORK))), "the fork's session moved to the ready account");
}

#[test]
fn with_no_account_ready_the_run_waits_for_the_first_reset() {
    let (app, agent) = two_accounts(true, tl_core::AccountPrefs::default());
    agent.use_up(Some(WORK), FAR - 5_000);
    let id = started_feature(&app);
    agent.runs_out(None);
    let view = app.send_message(&id, "Add the banner", SendOptions::default()).expect("runs");
    let paused = view.paused.expect("paused");
    assert_eq!((paused.resets_ms, paused.resumes), (Some(FAR - 5_000), true), "goes on when the first account resets");
    assert_eq!(agent.started.lock().expect("lock").len(), 1);

    let (app, agent) = two_accounts(true, tl_core::AccountPrefs { auto_continue: false, ..Default::default() });
    let id = started_feature(&app);
    agent.runs_out(None);
    agent.use_up(Some(WORK), FAR);
    let paused = app.send_message(&id, "Add the banner", SendOptions::default()).expect("runs").paused.expect("paused");
    assert!(!paused.resumes, "continuing by itself is off");
}

#[test]
fn switching_off_keeps_the_account_and_a_feature_can_pick_one() {
    let (app, agent) = two_accounts(true, tl_core::AccountPrefs { auto_switch: false, ..Default::default() });
    let id = started_feature(&app);
    agent.runs_out(None);
    let view = app.send_message(&id, "Add the banner", SendOptions::default()).expect("runs");
    assert_eq!(view.paused.expect("paused").resets_ms, Some(FAR));
    assert_eq!(agent.started.lock().expect("lock").len(), 1);
    assert!(!kinds(&app, &id).iter().any(|k| matches!(k, EventKind::AccountSwitched { .. })));

    let other = started_feature(&app);
    assert!(app.pick_account(&other, "claude_code", "gone").is_err());
    let view = app.pick_account(&other, "claude_code", "work").expect("picks");
    assert_eq!(view.accounts, vec![tl_core::AccountPick { agent: "claude_code".into(), account: "work".into() }]);
    app.send_message(&other, "Add the banner", SendOptions::default()).expect("runs");
    assert_eq!(agent.started.lock().expect("lock")[1].2.as_deref(), Some(std::path::Path::new(WORK)));
}

#[test]
fn compact_and_clear_typed_while_the_agent_works_wait_for_the_run_and_go_out_in_order() {
    let (app, agent, id) = held(true);
    let view = app.send_message(&id, "/compact", SendOptions::default()).expect("queues");
    assert_eq!(view.queued.len(), 1, "a session command never goes into the running turn");
    app.send_message(&id, "/clear", SendOptions::default()).expect("queues");
    app.send_message(&id, "Then add tests", SendOptions::default()).expect("goes in live");
    assert_eq!(*agent.received.lock().expect("lock"), vec!["Then add tests".to_string()]);
    agent.finish("built");
    let view = app.feature(&id).expect("loads");
    assert_eq!(view.last_run.as_ref().map(|r| (r.purpose, r.running)), Some((tl_core::RunPurpose::Compact, true)), "/compact runs first");
    assert_eq!(view.queued.len(), 1, "/clear waits for the compaction");
    agent.finish("compacted");
    let view = app.feature(&id).expect("loads");
    assert!(view.queued.is_empty());
    assert!(view.session.next.is_none(), "/clear went out after it");
}

#[test]
fn a_message_sent_mid_run_is_a_point_to_rewind_to_with_its_files() {
    let (app, agent, id) = held(true);
    let view = app.send_message(&id, "Use a dropdown", SendOptions::default()).expect("goes in live");
    let mid = view.session.turns.last().expect("turn");
    assert!(mid.files, "the folder was saved before the message went in");
    agent.finish("done");
    let view = app.rewind(&id, mid.seq, true, true).expect("rewinds to before the mid-run message");
    assert_eq!(view.session.turns.len(), 1);
}

/// Codex as #71 runs it: resumes its own thread by id, can't resume part-way.
struct CodexLike(ScriptedAgent);

impl tl_core::ports::AgentDriver for CodexLike {
    fn id(&self) -> &'static str {
        "codex"
    }
    fn label(&self) -> &'static str {
        "Codex"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        self.0.detect()
    }
    fn start(&self, req: tl_core::ports::RunRequest, sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        self.0.start(req, sink)
    }
    fn can_resume(&self) -> bool {
        true
    }
    fn transcript(&self, id: &str) -> Option<tl_core::Transcript> {
        let summary = tl_core::SessionSummary {
            agent: "codex".into(),
            id: id.into(),
            title: "Why is stock cached 60 s?".into(),
            cwd: "/r".into(),
            origin: "codex_cli_rs".into(),
            branch: None,
            model: None,
            messages: 2,
            started_ms: 0,
            updated_ms: 0,
            system: None,
        };
        Some(tl_core::Transcript { summary, turns: vec![tl_core::SessionTurn::new(tl_core::TurnRole::User, "Why is stock cached 60 s?".into())], omitted: 0, later: 0 })
    }
}

fn codex_app() -> (App, Prompts) {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let script = vec![
        AgentEvent::Session("t-1".into()),
        AgentEvent::Text("Done.".into()),
        AgentEvent::Finished { ok: true, summary: Some("Done.".into()), duration_ms: 1, cost_usd: None },
    ];
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(CodexLike(ScriptedAgent { script, prompts: prompts.clone() }))];
    let (app, ..) = app_from(agents, prompts.clone(), Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), None);
    (app, prompts)
}

#[test]
fn a_codex_session_from_history_continues_in_a_new_feature() {
    let (app, prompts) = codex_app();
    let f = app.adopt_session("codex", "t-9", None).expect("adopts");
    assert!(f.spec_approved);
    app.send_message(&f.id, "Make it 30 s", SendOptions::default()).expect("runs");
    let prompts = prompts.lock().expect("lock");
    assert_eq!(prompts[0].1.as_deref(), Some("t-9"), "Codex resumes the thread it was in");
    assert!(prompts[0].0.contains("continuing our conversation"));
}

#[test]
fn rewinding_a_codex_session_from_history_to_its_first_message_here_tells_the_earlier_conversation() {
    let (app, prompts) = codex_app();
    let f = app.adopt_session("codex", "t-9", None).expect("adopts");
    let first = app.send_message(&f.id, "Make it 30 s", SendOptions::default()).expect("runs");
    let seq = first.session.turns[0].seq;
    assert!(app.rewind_preview(&f.id, seq).expect("previews").fresh, "the resumed thread now holds the later turn too");
    app.rewind(&f.id, seq, true, false).expect("rewinds");
    app.send_message(&f.id, "Make it 10 s", SendOptions::default()).expect("runs");
    let prompts = prompts.lock().expect("lock");
    let (text, resume) = prompts.last().expect("prompt");
    assert_eq!(resume, &None);
    assert!(text.contains("- Me: Why is stock cached 60 s?"), "{text}");
    assert!(!text.contains("30 s"), "what was rewound isn't told");
}

#[test]
fn rewinding_a_codex_chat_starts_a_new_thread_told_what_came_before() {
    let (app, prompts) = codex_app();
    let f = app.create_feature("Stock cache").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let codex = SendOptions { agent: Some("codex".into()), ..SendOptions::default() };
    app.send_message(&f.id, "Explain the stock cache", codex).expect("runs");
    let second = app.send_message(&f.id, "Now drop it to 5 s", SendOptions::default()).expect("runs");
    let seq = second.session.turns.last().expect("turn").seq;
    assert!(app.rewind_preview(&f.id, seq).expect("previews").fresh, "Codex can't go back part-way, so a new thread starts");
    app.rewind(&f.id, seq, true, true).expect("rewinds");
    app.send_message(&f.id, "Drop it to 30 s instead", SendOptions::default()).expect("runs");
    let fork = app.fork(&f.id, app.feature(&f.id).expect("loads").session.turns[0].seq).expect("forks");
    app.send_message(&fork.id, "Try 10 s", SendOptions::default()).expect("runs in the fork");
    let prompts = prompts.lock().expect("lock");
    let (after, resume) = &prompts[2];
    assert_eq!(resume, &None);
    assert!(after.contains("This is a new session"), "{after}");
    assert!(after.contains("- Explain the stock cache"));
    assert!(!after.contains("5 s"), "what was rewound isn't told");
    let (forked, resume) = &prompts[3];
    assert_eq!(resume, &None);
    assert!(forked.contains("This is a new session") && forked.contains("- Explain the stock cache"), "{forked}");
    assert!(!forked.contains("30 s"), "a fork is told only what came before the reply it starts from");
}

fn wait_for(app: &App, id: &tl_core::FeatureId, done: impl Fn(&tl_core::FeatureView) -> bool) -> tl_core::FeatureView {
    for _ in 0..300 {
        let view = app.feature(id).expect("loads");
        if done(&view) {
            return view;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("timed out: {:?}", app.feature(id).expect("loads").cloud);
}

fn built_in_cloud(app: &App) -> tl_core::FeatureId {
    let f = app.create_feature("Coupons in cart").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.start_cloud(&f.id, "fake", 10).expect("starts");
    wait_for(app, &f.id, |v| v.cloud.as_ref().is_some_and(|c| c.state == tl_core::cloud::CloudState::Ready));
    f.id
}

#[test]
fn a_feature_runs_its_agent_on_a_cloud_machine_and_gets_the_changes_back() {
    let script = vec![AgentEvent::Text("Edited the cart.".into()), AgentEvent::Finished { ok: true, summary: Some("done".into()), duration_ms: 5, cost_usd: None }];
    let (app, _, _) = app(script);
    let provider = PROVIDER.with(|p| p.clone());
    *provider.changes.lock().expect("lock") = "diff a/src/cart.ts b/src/cart.ts\n--- a/src/cart.ts\n+++ b/src/cart.ts\n".into();
    let id = built_in_cloud(&app);
    let view = app.feature(&id).expect("loads");
    let cloud = view.cloud.expect("in the cloud");
    assert_eq!(cloud.idle_min, 10);
    assert_eq!(cloud.cost_per_hour, Some(0.36));
    assert_eq!(cloud.dir.as_deref(), Some("/home/me/threadline/FEAT-1"));
    assert_eq!(cloud.shell.as_deref(), Some("fake-ssh tl-repo-feat-1"));

    app.send_message(&id, "Add the coupon field", SendOptions::default()).expect("runs there");
    let calls = provider.calls.lock().expect("lock").clone();
    assert!(calls.contains(&"create tl-repo-feat-1 10".to_string()), "{calls:?}");
    assert!(calls.contains(&"remote tl-repo-feat-1".to_string()), "{calls:?}");
    let scripts = provider.scripts.lock().expect("lock").clone();
    assert!(scripts.iter().any(|s| s == "command -v claude"));
    assert!(scripts.iter().any(|s| s.contains("checkout -q -f --detach snap-")));
    let events = app.thread(&id).expect("thread");
    assert!(events.iter().any(|e| matches!(e.kind, EventKind::CloudPulled { files: 1 })));
    assert!(events.iter().any(|e| matches!(e.kind, EventKind::SessionCleared)));
}

#[test]
fn a_stopped_machine_starts_again_for_the_next_message_and_comes_back_on_request() {
    let (app, _, _) = app(vec![AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }]);
    let provider = PROVIDER.with(|p| p.clone());
    let id = built_in_cloud(&app);
    app.stop_cloud(&id).expect("stops");
    let stopped = wait_for(&app, &id, |v| v.cloud.as_ref().is_some_and(|c| c.state == tl_core::cloud::CloudState::Stopped));
    assert_eq!(stopped.cloud.and_then(|c| c.stopped_by), Some(tl_core::cloud::CloudStop::You));

    app.send_message(&id, "Keep going", SendOptions::default()).expect("starts it again");
    assert!(provider.calls.lock().expect("lock").contains(&"start tl-repo-feat-1".to_string()));

    app.bring_back(&id).expect("brings it back");
    let back = wait_for(&app, &id, |v| v.cloud.is_none());
    assert!(back.cloud.is_none());
    assert!(provider.calls.lock().expect("lock").contains(&"destroy tl-repo-feat-1".to_string()));
}

#[test]
fn a_machine_without_the_agent_or_a_provider_not_signed_in_says_what_to_do() {
    let (app, _, _) = app(vec![]);
    let provider = PROVIDER.with(|p| p.clone());
    provider.not_ready.store(true, std::sync::atomic::Ordering::SeqCst);
    let f = app.create_feature("Coupons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let err = app.start_cloud(&f.id, "fake", 20).expect_err("not ready");
    assert_eq!(err.to_string(), "Sign in first.");

    provider.not_ready.store(false, std::sync::atomic::Ordering::SeqCst);
    provider.no_agent.store(true, std::sync::atomic::Ordering::SeqCst);
    app.start_cloud(&f.id, "fake", 20).expect("starts");
    wait_for(&app, &f.id, |v| v.cloud.as_ref().is_some_and(|c| c.state == tl_core::cloud::CloudState::Ready));
    let err = app.send_message(&f.id, "Build", SendOptions::default()).expect_err("no agent there");
    assert!(err.to_string().contains("claude"), "{err}");
}

#[test]
fn the_agent_waits_for_the_person_before_driving_an_app_and_each_action_is_kept() {
    use tl_core::computer::{ComputerAnswer, ComputerGate};
    let (app, _, _, _, runs) = app_parts(vec![]);
    let f = app.create_feature("Admin app message").expect("creates");
    assert_eq!(app.computer_gate(&f.id, "TextEdit").expect("asks"), ComputerGate::Waiting);
    let asked = app.feature(&f.id).expect("loads");
    assert_eq!(asked.computer.asking.as_deref(), Some("TextEdit"));
    assert_eq!(asked.asked.map(|a| a.kind), Some(tl_core::AskKind::Computer));
    assert_eq!(app.computer_gate(&f.id, "TextEdit").expect("still waits"), ComputerGate::Waiting);
    assert_eq!(app.thread(&f.id).expect("thread").iter().filter(|e| matches!(e.kind, EventKind::ComputerAsked { .. })).count(), 1);

    app.computer_answer(&f.id, "TextEdit", ComputerAnswer::Once).expect("allows");
    let ComputerGate::Allowed { run, .. } = app.computer_gate(&f.id, "textedit").expect("allowed") else { panic!("not allowed") };
    let step = tl_app::computer::ComputerStep { app: "TextEdit".into(), action: "type".into(), name: "Typed hello".into(), ok: true, detail: String::new(), shot: Some("cu-1.png".into()), ms: 40 };
    app.computer_record(&f.id, &run, step).expect("keeps the step");
    let kept = tl_core::ports::MapRuns::list(runs.as_ref(), Path::new("/repo"), tl_core::computer::EVIDENCE_SCREEN);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].steps[0].screenshot.as_deref(), Some("cu-1.png"));
    assert!(app.thread(&f.id).expect("thread").iter().any(|e| matches!(&e.kind, EventKind::ComputerUsed { name, .. } if name == "Typed hello")));

    assert_eq!(app.computer_gate(&f.id, "Mail").expect("asks"), ComputerGate::Waiting);
    app.computer_answer(&f.id, "Mail", ComputerAnswer::Deny).expect("refuses");
    assert_eq!(app.computer_gate(&f.id, "Mail").expect("refused"), ComputerGate::Denied);

    app.computer_answer(&f.id, "Notes", ComputerAnswer::Always).expect("always");
    assert_eq!(app.computer_always(), vec!["Notes".to_string()]);
    let other = app.create_feature("Another").expect("creates");
    assert!(matches!(app.computer_gate(&other.id, "Notes").expect("allowed"), ComputerGate::Allowed { .. }));
}

#[test]
fn a_feature_spans_another_repository_of_the_project() {
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Finished { ok: true, summary: Some("Edited both.".into()), duration_ms: 10, cost_usd: None },
    ];
    let (app, prompts, _) = app(script);
    let web = std::env::temp_dir().join(format!("tl-linked-{}", std::process::id())).join("web");
    std::fs::create_dir_all(&web).expect("test dir");
    let web_key = web.to_string_lossy().into_owned();
    let f = app.create_feature("Checkout redesign").expect("creates");
    assert!(app.link_repo(&f.id, "/repo").is_err(), "its own repository");
    assert!(app.link_repo(&f.id, "ssh://box/c/web").is_err(), "another machine");

    let view = app.link_repo(&f.id, &web_key).expect("links");
    let link = view.linked[0].clone();
    assert_eq!(link.name, "web");
    assert!(link.folder.ends_with(".threadline/worktrees/repo-FEAT-1"), "{}", link.folder);
    assert!(link.branch.starts_with("thread/feat-1-"));
    assert_eq!(app.link_repo(&f.id, &web_key).expect("again").linked.len(), 1, "linking twice keeps one");
    std::fs::create_dir_all(&link.folder).expect("feature folder");

    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    let prompt = prompts.lock().expect("lock")[0].0.clone();
    assert!(prompt.contains("spans 2 repositories") && prompt.contains(&link.folder), "{prompt}");

    let status = app.linked_status(&f.id).expect("status");
    assert_eq!(status[0].files.len(), 1);
    assert!(status[0].error.is_none());
    let checked = app.run_linked_checks(&f.id, &web_key, Some("make test")).expect("checks");
    assert_eq!(checked.linked[0].checks.as_ref().map(|c| (c.command.as_str(), c.ok)), Some(("make test", true)));

    let shipped = app.ship(&f.id, ShipMethod::PullRequest).expect("ships");
    let pr = shipped.linked[0].shipped.as_ref().and_then(|s| s.url.clone()).expect("linked pull request");
    assert!(pr.contains(&link.branch));
    assert!(shipped.shipped.as_ref().and_then(|s| s.url.as_ref()).is_some());

    let after = app.unlink_repo(&f.id, &web_key).expect("unlinks");
    assert!(after.linked.is_empty());
    let _ = std::fs::remove_dir_all(web.parent().expect("parent"));
}

/// An agent whose sessions can't be picked up again, like one the generic driver runs without resume arguments.
struct NoResume(ScriptedAgent);

impl tl_core::ports::AgentDriver for NoResume {
    fn id(&self) -> &str {
        "crush"
    }
    fn label(&self) -> &str {
        "Crush"
    }
    fn detect(&self) -> tl_core::ports::Detection {
        tl_core::ports::Detection { agent: "crush".into(), label: "Crush".into(), installed: true, version: None, live_input: false }
    }
    fn start(&self, req: tl_core::ports::RunRequest, sink: tl_core::ports::AgentSink) -> tl_core::ports::PortResult<Box<dyn tl_core::ports::RunHandle>> {
        self.0.start(req, sink)
    }
    fn resumes(&self, _session: &str) -> bool {
        false
    }
}

#[test]
fn an_agent_that_cant_continue_its_session_gets_a_recap_on_the_next_turn() {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let script = vec![
        AgentEvent::Session("local-19a".into()),
        AgentEvent::Text("Added the toggle.".into()),
        AgentEvent::Finished { ok: true, summary: Some("Added the toggle.".into()), duration_ms: 1, cost_usd: None },
    ];
    let (app, ..) = app_with(Arc::new(NoResume(ScriptedAgent { script, prompts: prompts.clone() })), prompts.clone());
    let f = app.create_feature("Mark todos done").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    let crush = || SendOptions { agent: Some("crush".into()), ..SendOptions::default() };
    app.send_message(&f.id, "Build the toggle", crush()).expect("first turn");
    app.send_message(&f.id, "Now count what's left", crush()).expect("second turn");
    let prompts = prompts.lock().expect("lock");
    let (second, resume) = &prompts[1];
    assert_eq!(resume, &None, "nothing to resume");
    assert!(second.contains("- Build the toggle") && second.contains("Added the toggle."), "{second}");
    assert!(second.contains("Now count what's left"));
}

#[test]
fn hand_commits_stage_parts_amend_and_rename_the_branch() {
    let repo = std::env::temp_dir().join(format!("tl-commit-flow-{}", std::process::id()));
    std::fs::create_dir_all(repo.join(".threadline/worktrees/FEAT-1")).expect("folder");
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let script = vec![AgentEvent::Finished { ok: true, summary: Some("Percent codes multiply.".into()), duration_ms: 10, cost_usd: None }];
    let agent: Arc<dyn tl_core::ports::AgentDriver> = Arc::new(ScriptedAgent { script, prompts: prompts.clone() });
    let vcs = Arc::new(FakeVcs::default());
    let config = Arc::new(MemoryConfig::default());
    let (app, ..) = app_at(&repo, vec![agent], prompts, Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), None, vcs.clone(), config);
    let f = app.create_feature("Coupons 적용").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    assert_eq!(app.feature(&f.id).expect("loads").last_run.expect("run").branch, "thread/feat-1-coupons");

    let status = app.commit_status(&f.id).expect("status");
    assert_eq!(status.files.len(), 1);
    assert!(status.files[0].staged.is_none());
    assert!(app.commit(&f.id, "Too early", false).is_err(), "nothing staged");
    assert!(app.stage(&f.id, &["../etc/passwd".into()]).is_err());
    let patch = app.commit_diff(&f.id, "src/lib.rs", false).expect("diff");
    let status = app.stage_part(&f.id, &patch, false).expect("stages the part");
    assert!(status.files[0].staged.is_some());

    let draft = app.commit_draft(&f.id).expect("draft");
    assert_eq!(draft, "Coupons 적용\n\n1 file changed (1 modified) in src, +4 -1.");
    app.save_config(&tl_core::RepoConfig { commit_message: Some("{id}: {title}\n\n{files}".into()), plain_branches: true, ..tl_core::RepoConfig::default() }).expect("saves");
    assert_eq!(app.commit_draft(&f.id).expect("draft"), "FEAT-1: Coupons 적용\n\n- src/lib.rs");

    let status = app.commit(&f.id, "FEAT-1: coupons", false).expect("commits");
    assert!(status.files.is_empty());
    assert_eq!(status.branch, "thread/feat-1", "plain branch names rename the branch before the commit");
    assert_eq!(vcs.renames.lock().expect("lock").as_slice(), ["thread/feat-1-coupons -> thread/feat-1"]);
    assert_eq!(status.head.expect("own commit").subject, "FEAT-1: coupons");
    app.commit(&f.id, "FEAT-1: coupons, fixed", true).expect("amends");
    let kinds: Vec<_> = app.thread(&f.id).expect("thread").into_iter().map(|e| e.kind).collect();
    assert!(kinds.iter().any(|k| matches!(k, EventKind::Committed { amend: true, .. })));
    assert!(kinds.iter().any(|k| matches!(k, EventKind::BranchRenamed { .. })));
    app.verify_qa(&f.id).expect("verifies");
    app.ship(&f.id, ShipMethod::Merge).expect("ships what was committed and what is left");
    assert!(app.commit(&f.id, "too late", true).is_err(), "shipped commits stay as they are");
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn agent_line_notes_and_review_points() {
    let summary = "Done.\n```notes\n[{\"path\": \"src/lib.rs\", \"line\": 2, \"text\": \"Rounds once at the end\"}]\n```";
    let script = vec![AgentEvent::Finished { ok: true, summary: Some(summary.into()), duration_ms: 10, cost_usd: None }];
    let (app, prompts, _) = app(script);
    let f = app.create_feature("Cancel reasons").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    assert!(prompts.lock().expect("lock")[0].0.contains("```notes"), "the build prompt asks for line notes");
    let kinds: Vec<_> = app.thread(&f.id).expect("thread").into_iter().map(|e| e.kind).collect();
    let notes = kinds.iter().find_map(|k| match k {
        EventKind::LineNotes { notes, .. } => Some(notes.clone()),
        _ => None,
    });
    assert_eq!(notes.expect("notes")[0].text, "Rounds once at the end");

    assert!(app.review_point(&f.id).expect("point").is_none());
    let point = app.mark_reviewed(&f.id).expect("marks");
    assert_eq!(point.commit, "point-FEAT-1");
    assert_eq!(app.review_point(&f.id).expect("point"), Some(point.clone()));
    assert_eq!(app.changes_since_review(&f.id, &point.commit).expect("files").len(), 2);
    assert!(app.changes_since_review(&f.id, "someone-else").is_err(), "only the latest point");
    let diff = app.diff_since_review(&f.id, "src/lib.rs", &point.commit, tl_core::ports::DiffOptions::default()).expect("diff");
    assert!(diff.contains("+newer"));
    assert_eq!(app.file_image(&f.id, "logo.png", true, Some(&point.commit)).expect("old").as_deref(), Some("data:image/png;base64,b2xk"));
    assert!(app.file_image(&f.id, "src/lib.rs", false, None).is_err(), "not an image");
}

#[test]
fn a_run_blocked_by_docker_asks_then_starts_it_and_clears() {
    use tl_core::blocker::{FixAction, Probe, ProbeState};
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 10, cost_usd: None }];
    let (app, _, _, processes, runs) = app_parts(script);
    let probes = PROBES.with(|p| p.clone());
    probes.set(Probe::Docker, ProbeState::Stopped);
    probes.facts.lock().expect("lock").docker_app = true;
    app.save_map(&app.draft_map().expect("drafts")).expect("saves");
    app.run_screen("home").expect("runs");
    let env = processes.envs.lock().expect("lock").last().cloned().expect("env");
    let id = env.iter().find(|e| e.0 == "THREADLINE_RUN_DIR").map(|e| e.1.rsplit('/').next().unwrap_or_default().to_string()).expect("run dir");
    runs.files.lock().expect("lock").push(((id.clone(), "manifest.json".into()), r#"{"steps":[{"name":"MySQL","status":"fail","detail":"Docker가 꺼져 있음"}],"needs":[{"id":"docker","title":"Docker Desktop이 꺼져 있음","detail":"MySQL(3306)에 필요","fix":{"label":"Docker 켜기","open_app":"Docker","confirm":true}}]}"#.into()));
    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 1));
    let run = app.screen_runs("home", None).expect("runs").remove(0);
    assert_eq!(run.needs.len(), 1, "the manifest's needs are kept with the run");

    let cards = app.find_blockers("Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?", run.needs.clone(), Vec::new());
    assert_eq!(cards.len(), 1, "the manifest and the output name the same blocker once");
    let card = &cards[0];
    assert_eq!(card.blocker.title, "Docker Desktop이 꺼져 있음", "the manifest's words win");
    assert!(!card.cleared && card.fixing.is_none(), "nothing starts on its own");
    assert_eq!(processes.started.lock().expect("lock").len(), 1, "only the run itself has started");

    let fixing = app.fix_blocker(card.blocker.clone(), 0).expect("fixes");
    let (fix_key, _, command) = processes.started.lock().expect("lock").last().cloned().expect("fix started");
    assert!(fix_key.ends_with("#fix#docker"));
    assert_eq!(command, "open -a 'Docker'");
    assert!(fixing.fixing.as_ref().is_some_and(|f| f.running && f.command == "open -a \"Docker\""));
    processes.finished.lock().expect("lock").push((fix_key, 0));
    assert!(!app.find_blockers("", run.needs.clone(), Vec::new())[0].cleared, "open returns at once; Docker is up only when the probe says so");
    probes.set(Probe::Docker, ProbeState::Ready);
    assert!(app.find_blockers("", run.needs.clone(), Vec::new())[0].cleared);

    probes.set(Probe::Docker, ProbeState::Missing);
    let missing = app.find_blockers("zsh: command not found: docker", Vec::new(), Vec::new());
    assert_eq!(missing[0].blocker.title, "Docker isn’t installed");
    assert!(missing[0].blocker.fixes.iter().all(|f| !matches!(f.action, FixAction::Command { .. })), "no Homebrew here, so no brew command");
    assert_eq!(app.set_blocker_auto("docker", true).expect("saves"), vec!["docker".to_string()]);
    assert!(app.find_blockers("", Vec::new(), vec![Probe::Docker])[0].auto);
}

#[test]
fn clean_ups_wait_for_review_apply_once_and_rejected_ones_stay_away() {
    use tl_core::map::{FeatureMap, MapArea, MapScreen};
    use tl_core::tidy::TidyChange;
    let reply = "Tidied.\n```tidy\n[\
        {\"op\": \"nest_screen\", \"screen\": \"doc-id\", \"parent\": \"docs\", \"reason\": \"Opens from Documents\"},\
        {\"op\": \"rename_screen\", \"screen\": \"login\", \"name\": \"Sign in\", \"reason\": \"Locked\"},\
        {\"op\": \"rename_screen\", \"screen\": \"ghost\", \"name\": \"Boo\", \"reason\": \"Not on the map\"},\
        {\"op\": \"retype_doc\", \"path\": \"notes.md\", \"kind\": \"runbook\", \"reason\": \"Steps to restore a backup\"},\
        {\"op\": \"obsolete_doc\", \"path\": \"old.md\", \"reason\": \"Describes the old checkout\"}\
    ]\n```";
    let (app, prompts, docs) = docs_app(&[("README.md", "# Shop\n"), ("notes.md", "Some notes.\n"), ("old.md", "# Old\n\nThe old checkout.\n")], reply);
    let screen = |id: &str, name: &str, locked: bool| MapScreen { id: id.into(), name: name.into(), route: format!("/{id}"), locked, ..Default::default() };
    let map = FeatureMap { areas: vec![MapArea { name: "Documents".into(), screens: vec![screen("docs", "Documents", false), screen("doc-id", "Id", false)] }, MapArea { name: "Auth".into(), screens: vec![screen("login", "Login", true)] }] };
    app.save_map(&map).expect("saves");
    app.after_map_drafted();
    assert!(app.tidy_view().expect("view").proposals.is_empty() && !prompts.lock().expect("lock").iter().any(|p| p.0.contains("doc-id · \"Id\" · /doc-id")), "no clean-up run starts by itself unless setup asks for it");
    app.save_config(&tl_core::RepoConfig { tidy_auto: true, ..tl_core::RepoConfig::default() }).expect("saves");
    app.after_map_drafted();
    let view = app.tidy_view().expect("view");
    assert_eq!(view.proposals.iter().map(|p| p.reason.as_str()).collect::<Vec<_>>(), vec!["Opens from Documents", "Steps to restore a backup", "Describes the old checkout"]);
    assert!(!view.running && view.has_map && view.has_docs);
    let runs = prompts.lock().expect("lock").len();
    assert!(prompts.lock().expect("lock")[runs - 1].0.contains("doc-id · \"Id\" · /doc-id"));
    app.after_map_drafted();
    assert_eq!(prompts.lock().expect("lock").len(), runs, "nothing changed, so no new run");

    let obsolete = view.proposals.iter().find(|p| matches!(p.change, TidyChange::ObsoleteDoc { .. })).expect("obsolete").id.clone();
    app.reject_tidy(std::slice::from_ref(&obsolete)).expect("rejects");
    let rest: Vec<String> = view.proposals.iter().map(|p| p.id.clone()).filter(|id| *id != obsolete).collect();
    let done = app.accept_tidy(&rest).expect("accepts");
    assert_eq!((done.applied, done.skipped, done.view.proposals.len()), (2, 0, 0));
    let saved = app.feature_map().expect("map").map;
    let id = saved.areas[0].screens.iter().find(|s| s.id == "doc-id").expect("doc-id");
    assert_eq!((id.parent.as_deref(), id.kind, id.locked), (Some("docs"), tl_core::map::ScreenKind::Detail, true));
    let index = docs.index.lock().expect("lock").clone().expect("index");
    let notes = index.docs.iter().find(|e| e.path == "notes.md").expect("notes");
    assert_eq!((notes.kind, notes.placed), (tl_core::doc_index::DocKind::Runbook, tl_core::doc_index::Placed::Hand));

    let again = app.tidy().expect("runs again");
    assert!(again.proposals.is_empty(), "applied ones are already so and the rejected one stays away");
    assert!(app.accept_tidy(&[obsolete]).expect("accepts").applied == 0);

    use tl_core::housekeeping::SideKind;
    let ledger = app.runs(None, &tl_core::cost::PriceTable::standard()).expect("runs");
    let tidies: Vec<_> = ledger.iter().filter(|r| r.side == Some(SideKind::Tidy)).map(|r| (r.auto, r.ok, r.feature.clone())).collect();
    assert_eq!(tidies.len(), 2, "every run Threadline starts is on the ledger: {ledger:?}");
    assert!(tidies.contains(&(true, Some(true), None)), "the one it started by itself says so");
    assert!(tidies.contains(&(false, Some(true), None)));
}

fn two_agents(vcs: Arc<FakeVcs>) -> (App, Prompts, Prompts) {
    two_agents_at(Path::new("/repo"), vcs)
}

fn two_agents_at(repo: &Path, vcs: Arc<FakeVcs>) -> (App, Prompts, Prompts) {
    let claude_prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let codex_prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let script = |said: &str| vec![AgentEvent::Text(said.into()), AgentEvent::Finished { ok: true, summary: None, duration_ms: 1, cost_usd: None }];
    let claude = ScriptedAgent { script: script("Claude built it."), prompts: claude_prompts.clone() };
    let codex = AsCodex(ScriptedAgent { script: script("Codex built it."), prompts: codex_prompts.clone() });
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(claude), Arc::new(codex)];
    let (app, ..) = app_at(repo, agents, Arc::new(Mutex::new(Vec::new())), Arc::new(tl_testkit::FakeDeployer::default()), Arc::new(tl_testkit::MemoryDocs::default()), Arc::default(), None, vcs, Arc::new(MemoryConfig::default()));
    (app, claude_prompts, codex_prompts)
}

/// A repository folder whose feature folders exist, so cleaning them up reaches git.
fn attempts_repo(name: &str, features: u32) -> std::path::PathBuf {
    let repo = std::env::temp_dir().join(format!("tl-attempts-{name}-{}", std::process::id()));
    for n in 1..=features {
        std::fs::create_dir_all(repo.join(".threadline/worktrees").join(format!("FEAT-{n}"))).expect("folder");
    }
    repo
}

#[test]
fn best_of_n_runs_each_attempt_alone_and_keeps_the_winner() {
    use tl_core::attempts::AttemptAgent;
    use tl_core::orchestration::WorkState;
    let vcs = Arc::new(FakeVcs::default());
    let repo = attempts_repo("keep", 9);
    let (app, claude, codex) = two_agents_at(&repo, vcs.clone());
    let folder = |n: u32| repo.join(".threadline/worktrees").join(format!("FEAT-{n}")).to_string_lossy().into_owned();
    let lead = app.create_feature("Coupons\n\nLet shoppers apply one coupon code.").expect("creates").id;
    let pick = |agent: &str, model: Option<&str>| AttemptAgent { agent: Some(agent.into()), model: model.map(String::from) };
    assert!(app.start_attempts(&lead, None, &[pick("claude_code", None), pick("codex", None)]).is_err(), "the spec comes first");
    app.approve_spec(&lead).expect("approves");
    assert!(app.start_attempts(&lead, None, &[pick("codex", None)]).is_err(), "at least two");
    assert!(app.start_attempts(&lead, None, &[pick("ghost", None), pick("codex", None)]).is_err(), "known agents only");

    let view = app.start_attempts(&lead, None, &[pick("claude_code", Some("opus")), pick("codex", None), pick("codex", Some("o3"))]).expect("starts");
    let group = &view.groups[0];
    assert_eq!(group.attempts.len(), 3);
    assert!(group.attempts.iter().all(|a| a.state == WorkState::Done), "scripted agents finish at once");
    assert_eq!(group.attempts.iter().map(|a| (a.agent.as_str(), a.model.as_deref())).collect::<Vec<_>>(), [("claude_code", Some("opus")), ("codex", None), ("codex", Some("o3"))]);
    assert_eq!(group.task, "Let shoppers apply one coupon code.\n\n## Done when\n- \n\n## Out of scope\n-");
    assert!(group.attempts.iter().all(|a| a.files.len() == 1 && a.added == 4));
    assert!(claude.lock().expect("lock")[0].0.contains("Let shoppers apply one coupon code."));
    assert_eq!(codex.lock().expect("lock").len(), 2);
    let ids: Vec<_> = group.attempts.iter().map(|a| a.id.clone()).collect();
    let attempt = app.feature(&ids[1]).expect("loads");
    assert_eq!(attempt.parent.as_ref(), Some(&lead));
    assert!(attempt.title.starts_with("Attempt 2 of 3: Coupons"));
    assert!(app.workers(&lead).expect("workers").workers.is_empty(), "attempts show on their own, not as workers");
    assert!(app.start_attempts(&lead, None, &[pick("codex", None), pick("codex", None)]).is_err(), "one open group at a time");
    assert!(app.attempt_diff(&lead, &ids[0]).expect("diff").contains(&format!("patch of {}", folder(2))));
    assert!(app.attempt_diff(&lead, &lead).is_err());

    until(|| ids.iter().all(|id| app.feature(id).is_ok_and(|f| f.checks.is_some_and(|c| !c.running))));
    assert!(app.attempts(&lead).expect("view").groups[0].attempts.iter().all(|a| a.checks.as_ref().is_some_and(|c| c.ok == Some(true))), "checks ran in each attempt");
    let compared = app.compare_attempts(&lead, Some("codex")).expect("compares");
    let review = compared.groups[0].review.as_ref().expect("a reviewer");
    let brief = codex.lock().expect("lock").last().expect("prompt").0.clone();
    assert!(brief.contains(&format!("- {} by Scripted (opus): done", ids[0])) && brief.contains("```recommend"));
    assert!(app.feature(&review.id).expect("loads").worker_read_only);

    assert!(app.pick_attempt(&lead, Some(&lead), &[]).is_err(), "only an attempt wins");
    let picked = app.pick_attempt(&lead, Some(&ids[1]), &[ids[2].clone()]).expect("picks");
    let group = &picked.groups[0];
    assert!(group.closed && group.winner.as_ref() == Some(&ids[1]));
    assert!(group.attempts.iter().find(|a| a.id == ids[2]).is_some_and(|a| a.kept));
    let f = app.feature(&lead).expect("loads");
    let run = f.last_run.as_ref().expect("the lead now has the winner's build");
    assert_eq!((run.agent.as_str(), run.ok, run.worktree.clone()), ("codex", Some(true), folder(1)));
    assert_eq!(f.files.len(), 1);
    let patches = vcs.patches.lock().expect("lock").clone();
    assert!(patches.iter().any(|p| p.starts_with(&format!("{} <- patch of {}", folder(1), folder(3)))), "{patches:?}");
    until(|| vcs.removed.lock().expect("lock").len() == 3);
    let removed = vcs.removed.lock().expect("lock").clone();
    assert!(removed.contains(&folder(2)) && removed.contains(&folder(3)) && removed.contains(&folder(5)), "the losers, the winner's copy and the reviewer: {removed:?}");
    assert!(!removed.contains(&folder(4)), "kept");
    assert!(app.pick_attempt(&lead, Some(&ids[0]), &[]).is_err(), "settled already");

    let again = app.start_attempts(&lead, Some("Make the field optional"), &[pick("claude_code", None), pick("codex", None)]).expect("a second round");
    assert_eq!((again.groups.len(), again.groups[0].group, again.groups[0].task.as_str()), (2, 2, "Make the field optional"));
    let second: Vec<_> = again.groups[0].attempts.iter().map(|a| a.id.clone()).collect();
    app.pick_attempt(&lead, Some(&second[0]), &[]).expect("picks into the lead's folder");
    assert!(app.workers(&lead).expect("workers").log.iter().any(|l| l.text.contains(&format!("Took {}", second[0]))));
}

#[test]
fn dropping_attempts_keeps_nothing_in_the_lead() {
    use tl_core::attempts::AttemptAgent;
    let vcs = Arc::new(FakeVcs::default());
    let repo = attempts_repo("drop", 3);
    let (app, ..) = two_agents_at(&repo, vcs.clone());
    let lead = app.create_feature("Dark mode").expect("creates").id;
    app.approve_spec(&lead).expect("approves");
    let view = app.start_attempts(&lead, Some("Add a dark theme"), &[AttemptAgent::default(), AttemptAgent { agent: Some("codex".into()), model: None }]).expect("starts");
    assert_eq!(view.groups[0].attempts[0].agent, "claude_code", "the repository's agent when none is named");
    let picked = app.pick_attempt(&lead, None, &[]).expect("drops");
    assert!(picked.groups[0].closed && picked.groups[0].winner.is_none());
    assert!(app.feature(&lead).expect("loads").last_run.is_none());
    until(|| vcs.removed.lock().expect("lock").len() == 2);
}

#[test]
fn a_handoff_starts_the_next_agent_with_the_written_note_only() {
    let vcs = Arc::new(FakeVcs::default());
    vcs.log.lock().expect("lock").push(tl_core::ports::CommitFiles { id: "abc1234def".into(), subject: "Add coupon field".into(), files: vec!["src/Coupon.tsx".into()] });
    let (app, _, codex) = two_agents(vcs);
    let f = app.create_feature("Coupons\n\nLet shoppers apply one coupon code.\n\n## Done when\n- A valid code lowers the total").expect("creates").id;
    app.approve_spec(&f).expect("approves");
    app.send_message(&f, "Build it", SendOptions::default()).expect("claude runs");

    let draft = app.handoff_draft(&f, Some("codex")).expect("drafts");
    assert_eq!((draft.from.as_deref(), draft.to.as_str(), draft.running), (Some("claude_code"), "codex", false));
    assert!(draft.note.contains("You (Codex) take over from Scripted."));
    assert!(draft.note.contains("- abc1234 Add coupon field"));
    assert!(draft.note.contains("Claude built it."));
    assert!(draft.note.contains("## Left to do\n- A valid code lowers the total"));
    assert!(app.hand_off(&f, Some("codex"), "  ", true, None).is_err(), "a note is needed");

    let edited = format!("{}\n\nAlso keep the API unchanged.", draft.note);
    let view = app.hand_off(&f, Some("codex"), &edited, true, None).expect("hands off");
    assert_eq!(view.last_run.as_ref().map(|r| r.agent.as_str()), Some("codex"));
    let prompt = codex.lock().expect("lock")[0].0.clone();
    assert!(prompt.contains("Also keep the API unchanged."));
    assert!(!prompt.contains("taking over this thread"), "no second, automatic summary");
    let thread = app.thread(&f).expect("thread");
    assert!(thread.iter().any(|e| matches!(&e.kind, EventKind::HandedOff { from: Some(from), to, .. } if from == "claude_code" && to == "codex")));

    let fresh = app.handoff_draft(&f, None).expect("a fresh session of the same agent");
    assert!(fresh.note.contains("A fresh Codex session takes over"));
}

#[test]
fn a_handoff_waits_for_a_running_agent_or_stops_it() {
    let agent = Arc::new(HeldAgent::new(false));
    let (app, ..) = app_with(agent.clone(), agent.prompts.clone());
    let f = app.create_feature("Cancel reasons").expect("creates").id;
    app.approve_spec(&f).expect("approves");
    app.send_message(&f, "Build it", SendOptions::default()).expect("runs");
    assert!(app.handoff_draft(&f, None).expect("drafts").running);
    app.hand_off(&f, None, "Start over from this note.", false, None).expect("waits");
    assert_eq!(agent.prompts.lock().expect("lock").len(), 1, "the running turn goes on");
    agent.finish("done");
    let prompts = agent.prompts.lock().expect("lock").clone();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].0.contains("Start over from this note.") && prompts[1].1.is_none(), "a fresh session");

    app.hand_off(&f, None, "Again, from scratch.", true, None).expect("stops and hands off");
    assert!(agent.cancelled.load(std::sync::atomic::Ordering::SeqCst));
}
