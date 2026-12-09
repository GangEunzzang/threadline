use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_app::session::SendOptions;
use tl_app::{App, Ports};
use tl_core::ports::AgentEvent;
use tl_core::{EventKind, FeatureGroup, ShipMethod, StageStatus};
use tl_store::SqliteEventStore;
use tl_testkit::{FakeSystems, FakeCaptures, FakeChecks, FakeDesigns, FakePrs, FakeProject, FakeVcs, FixedClock, MemoryConfig, MemorySpecs, Prompts, ScriptedAgent};

fn app(script: Vec<AgentEvent>) -> (App, Prompts, Arc<Mutex<usize>>) {
    let (app, prompts, published, _, _) = app_parts(script);
    (app, prompts, published)
}

type Parts = (App, Prompts, Arc<Mutex<usize>>, Arc<tl_testkit::FakeProcesses>, Arc<tl_testkit::MemoryRuns>);

fn app_parts(script: Vec<AgentEvent>) -> Parts {
    app_parts_with(script, Arc::new(tl_testkit::MemoryDocs::default()))
}

fn app_parts_with(script: Vec<AgentEvent>, docs: Arc<tl_testkit::MemoryDocs>) -> Parts {
    let processes = Arc::new(tl_testkit::FakeProcesses::default());
    let runs = Arc::new(tl_testkit::MemoryRuns::default());
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let published = Arc::new(Mutex::new(0usize));
    let counter = published.clone();
    let ports = Ports {
        store: Arc::new(SqliteEventStore::in_memory().expect("store")),
        specs: Arc::new(MemorySpecs::default()),
        vcs: Arc::new(FakeVcs::default()),
        clock: Arc::new(FixedClock::default()),
        agents: vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() }), Arc::new(Silent)],
        checks: Arc::new(FakeChecks { ok: true }),
        prs: Arc::new(FakePrs),
        project: Arc::new(FakeProject),
        config: Arc::new(MemoryConfig::default()),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: processes.clone(),
        issues: Arc::new(tl_testkit::FakeTrackers),
        maps: Arc::new(tl_testkit::MemoryMaps::default()),
        runs: runs.clone(),
        docs,
    };
    let publish = Arc::new(move |_: &tl_core::Event| {
        if let Ok(mut n) = counter.lock() {
            *n += 1;
        }
    });
    (App::new(Path::new("/repo"), ports, publish).expect("app"), prompts, published, processes, runs)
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
fn worktrees_can_be_kept_removed_and_come_back() {
    let (app, id) = built_app();
    let list = app.worktrees().expect("lists");
    assert_eq!(list.len(), 1);
    app.keep_worktree(&id, true).expect("keeps");
    assert!(app.worktrees().expect("lists")[0].kept);
    assert!(app.remove_worktree(&id).is_err(), "kept folders stay");
    app.keep_worktree(&id, false).expect("unkeeps");
    app.remove_worktree(&id).expect("removes");
    let runs = app.runs().expect("runs");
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
    assert!(app.run_screen("home").is_err(), "one run of a screen at a time");
    assert_eq!(app.running_map_runs(), 1, "a journey run counts as work in progress");
    let id = dir.rsplit('/').next().expect("id").to_string();
    assert!(app.screen_runs("home").expect("runs")[0].running());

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
    let recorded = app.screen_runs("home").expect("runs");
    assert_eq!(recorded[0].target, "iPhone");
    assert!(app.run_file(&id, "2.jpg").expect("file").starts_with("data:image/jpeg"));

    assert!(app.send_back_step("home", &id, 0).is_err(), "only failed steps go back");
    app.send_back_step("home", &id, 1).expect("sends");
    let sent = prompts.lock().expect("lock").last().map(|p| p.0.clone()).expect("prompt");
    assert!(sent.contains("Shows the total") && sent.contains("Total not found"), "{sent}");
    assert!(sent.contains(&format!("{dir}/2.jpg")), "the screenshot goes with it: {sent}");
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
    let run = app.screen_runs("home").expect("runs").remove(0);
    assert!(run.running());
    assert_eq!(run.steps.len(), 1);
    assert_eq!(run.current.as_ref().map(|s| s.name.as_str()), Some("Shows the total"));
    assert_eq!((run.pending.len(), run.live.as_deref()), (1, Some("live.jpg")));

    write(
        r#"{"steps":[{"name":"Opens","status":"pass"},{"name":"Shows the total","status":"pass"},{"name":"Saves","status":"pass"}],"video":"run.mp4"}"#,
    );
    let key = processes.started.lock().expect("lock").last().map(|s| s.0.clone()).expect("key");
    processes.finished.lock().expect("lock").push((key, 0));
    let done = app.screen_runs("home").expect("runs").remove(0);
    assert!(done.passed());
    assert_eq!((done.current, done.pending.len(), done.live), (None, 0, None), "progress goes away when the run ends");
    assert_eq!(done.video.as_deref(), Some("run.mp4"));
}

const DOCS_REPLY: &str = "Updated the guide.\n```docs\n[{\"path\": \"docs/guide.md\", \"reason\": \"Mention the fast flag\", \"edits\": [{\"find\": \"Run it.\", \"replace\": \"Run it with --fast.\"}]}]\n```";

fn shipped_with_docs(reply: &str) -> (App, Prompts, Arc<tl_testkit::MemoryDocs>, tl_core::FeatureId) {
    shipped_with(reply, true)
}

fn shipped_with(reply: &str, auto: bool) -> (App, Prompts, Arc<tl_testkit::MemoryDocs>, tl_core::FeatureId) {
    let docs = Arc::new(tl_testkit::MemoryDocs::with(&[("README.md", "# Shop\n"), ("docs/guide.md", "# Guide\n\nRun it.\n"), ("src/notes.md", "not a doc")]));
    let script = vec![AgentEvent::Session("s-1".into()), AgentEvent::Finished { ok: true, summary: Some(reply.into()), duration_ms: 5, cost_usd: Some(0.03) }];
    let (app, prompts, _, _, _) = app_parts_with(script, docs.clone());
    app.save_config(&tl_core::RepoConfig { docs_drafts: auto, ..tl_core::RepoConfig::default() }).expect("saves");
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
    assert_eq!(change.after, "# Guide\n\nRun it with --fast.\n");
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
fn doc_drafts_after_ship_are_off_until_turned_on_but_can_be_started_by_hand() {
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
    let runs = app.runs().expect("runs");
    let docs: Vec<_> = runs.iter().filter(|r| r.purpose == tl_core::RunPurpose::Docs).collect();
    assert_eq!(docs.len(), 1);
    assert_eq!((docs[0].feature.clone(), docs[0].ok, docs[0].duration_ms, docs[0].cost_usd), (id, Some(true), Some(5), Some(0.03)));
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
        tl_core::ports::Detection { agent: "silent".into(), label: "Silent".into(), installed: true, version: None }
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
    let docs = |app: &App| app.runs().expect("runs").into_iter().filter(|r| r.purpose == tl_core::RunPurpose::Docs).map(|r| r.ok).collect::<Vec<_>>();
    assert_eq!(docs(&app), vec![None]);
    app.stop_run(&id).expect("stops");
    assert_eq!(docs(&app), vec![Some(false)]);
    app.save_config(&config("claude_code")).expect("saves");
    app.draft_docs(&id).expect("drafts again");
    assert_eq!(docs(&app), vec![Some(true), Some(false)]);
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
}
