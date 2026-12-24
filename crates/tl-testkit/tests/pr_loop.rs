use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tl_app::session::SendOptions;
use tl_app::{App, Ports};
use tl_core::ports::AgentEvent;
use tl_core::{AskKind, CheckState, EventKind, FeatureGroup, FeatureId, MergeStyle, PrCheck, ShipMethod, StageStatus};
use tl_store::SqliteEventStore;
use tl_testkit::*;

struct Kit {
    app: App,
    vcs: Arc<FakeVcs>,
    prs: Arc<ScriptedPrs>,
    prompts: Prompts,
}

fn kit(script: Vec<AgentEvent>) -> Kit {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let vcs = Arc::new(FakeVcs::default());
    let prs = Arc::new(ScriptedPrs::default());
    prs.set(|s| s.state = "OPEN".into());
    let ports = Ports {
        records: tl_core::ports::in_repo(),
        capture: Arc::new(tl_testkit::MemoryCapture::default()),
        store: Arc::new(SqliteEventStore::in_memory().expect("store")),
        specs: Arc::new(MemorySpecs::default()),
        vcs: vcs.clone(),
        clock: Arc::new(FixedClock::default()),
        agents: vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() }) as Arc<dyn tl_core::ports::AgentDriver>].into(),
        checks: Arc::new(FakeChecks { ok: true }),
        prs: prs.clone(),
        project: Arc::new(FakeProject::default()),
        config: Arc::new(MemoryConfig::default()),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: Arc::new(FakeProcesses::default()),
        issues: Arc::new(FakeTrackers),
        maps: Arc::new(MemoryMaps::default()),
        runs: Arc::new(MemoryRuns::default()),
        deployer: Arc::new(FakeDeployer::default()),
        releases: Arc::new(MemoryReleases::default()),
        browser: Arc::new(tl_testkit::FakeBrowser::default()),
        vault: Arc::new(tl_testkit::FakeVault::default()),
        redactor: Arc::new(tl_core::Redactor::default()),
        docs: Arc::new(MemoryDocs::default()),
        files: Arc::new(tl_testkit::MemoryFiles::default()),
        passages: Arc::new(tl_core::ports::NoPassages),
        terminals: Arc::new(tl_testkit::FakeTerminals::default()),
        usage: Arc::new(tl_app::usage::UsageBook::new(Default::default(), Arc::new(FixedClock::default()))),
        providers: Arc::new(Vec::new),
        computer: Arc::new(tl_testkit::MemoryComputerPrefs::default()),
        probes: Arc::new(tl_testkit::FakeProbes::default()),
        agent_env: Vec::new(),
    };
    let app = App::new(Path::new("/repo"), ports, Arc::new(|_: &tl_core::Event| {})).expect("app");
    Kit { app, vcs, prs, prompts }
}

fn done(summary: &str) -> Vec<AgentEvent> {
    vec![AgentEvent::Finished { ok: true, summary: Some(summary.into()), duration_ms: 1, cost_usd: None }]
}

fn built(k: &Kit, from: Option<&str>) -> FeatureId {
    let from = k.app.branch_from(from).expect("branch");
    let f = k.app.create_feature("Add a coupon field").expect("creates");
    k.app.start_from(&f.id, from).expect("from");
    k.app.approve_spec(&f.id).expect("approves");
    k.app.skip_design(&f.id).expect("skips design");
    k.app.send_message(&f.id, "build it", SendOptions::default()).expect("runs");
    f.id
}

#[test]
fn a_new_feature_folder_starts_from_the_fetched_default_branch() {
    let k = kit(done("Built."));
    built(&k, None);
    assert_eq!(*k.vcs.bases.lock().expect("lock"), vec!["tip-of-origin/main".to_string()], "not the main checkout's HEAD");
    assert!(k.vcs.fetches.lock().expect("lock").contains(&"main".to_string()));
}

#[test]
fn a_picked_branch_is_where_the_folder_starts_and_where_the_pull_request_goes() {
    let k = kit(done("Built."));
    assert_eq!(k.app.branch_from(Some("origin/main")).expect("default"), None, "the default isn't stored");
    assert!(k.app.branch_from(Some("origin/missing")).is_err());
    assert_eq!(k.app.branches().expect("list").default, "origin/main");
    let id = built(&k, Some("origin/release"));
    assert_eq!(k.app.feature(&id).expect("loads").branch_from.as_deref(), Some("origin/release"));
    assert_eq!(*k.vcs.bases.lock().expect("lock"), vec!["tip-of-origin/release".to_string()]);
    k.app.verify_qa(&id).expect("verified");
    assert_eq!(k.app.ship_options(&id).expect("options").pr_base, "release");
    k.app.ship_as(&id, ShipMethod::PullRequest, None, true).expect("opens");
    assert!(k.prs.calls.lock().expect("lock").iter().any(|c| c.ends_with("into release as draft")));
}

#[test]
fn a_feature_can_start_from_a_commit_and_still_follows_the_default_branch() {
    let k = kit(done("Built."));
    assert!(k.app.branch_from(Some("0000000")).is_err(), "a commit that isn't there after fetching");
    let id = built(&k, Some("8c1f7e6"));
    let full = format!("{:0<40}", "8c1f7e6");
    assert_eq!(k.app.feature(&id).expect("loads").branch_from.as_deref(), Some(full.as_str()));
    assert_eq!(*k.vcs.bases.lock().expect("lock"), vec![full], "the folder starts at that commit");
    assert!(k.vcs.fetches.lock().expect("lock").contains(&"*".to_string()), "everything is fetched before looking for the commit");
    k.app.verify_qa(&id).expect("verified");
    assert_eq!(k.app.ship_options(&id).expect("options").pr_base, "main");
}

#[test]
fn behind_counts_and_update_merges_the_default_branch_in() {
    let k = kit(done("Built."));
    let id = built(&k, None);
    k.vcs.behind.store(3, Ordering::SeqCst);
    let status = k.app.branch_status(&id).expect("status");
    assert!(status.is_none(), "the sample folder isn't on disk here");

    *k.vcs.conflicts.lock().expect("lock") = vec!["src/cart.rs".into()];
    let update = k.app.update_branch(&id).expect("tries");
    assert_eq!(update.conflicts, vec!["src/cart.rs".to_string()]);
    assert_eq!(update.feature.last_run.as_ref().map(|r| r.base.as_str()), Some("tip-of-origin/main"));
    assert!(k.vcs.commits.lock().expect("lock").iter().any(|c| c.starts_with(&format!("{id}: "))), "work so far is committed before merging");

    k.app.send_conflicts(&id, &update.conflicts).expect("hands over");
    let prompt = k.prompts.lock().expect("lock").last().map(|p| p.0.clone()).unwrap_or_default();
    assert!(prompt.contains("git merge origin/main") && prompt.contains("- src/cart.rs"));

    k.vcs.conflicts.lock().expect("lock").clear();
    let update = k.app.update_branch(&id).expect("merges");
    assert!(update.conflicts.is_empty());
    assert!(k.vcs.merges.lock().expect("lock").contains(&"origin/main into feature".to_string()));
    let thread = k.app.thread(&id).expect("thread");
    assert!(thread.iter().any(|e| matches!(&e.kind, EventKind::BranchUpdated { from, commit } if from == "main" && commit == "tip-of-origin/main")));
}

#[test]
fn a_pull_request_waits_fails_and_lands_through_what_github_reports() {
    let k = kit(done("Built."));
    let id = built(&k, None);
    k.app.verify_qa(&id).expect("verified");
    let opened = k.app.ship(&id, ShipMethod::PullRequest).expect("opens");
    let ship = opened.stages.iter().find(|s| s.id == tl_core::StageId::Ship).expect("ship");
    assert_eq!((ship.status, ship.note.as_str()), (StageStatus::Waiting, "Pull request open"));
    assert_eq!(opened.group, FeatureGroup::InProgress, "not shipped until GitHub merges it");

    k.prs.set(|s| {
        s.head = "h1".into();
        s.checks = vec![PrCheck { name: "rust".into(), state: CheckState::Pending, url: None }];
    });
    assert_eq!(k.app.poll_prs(), 1);
    assert_eq!(k.app.poll_prs(), 0, "not due again yet");
    assert!(!k.app.thread(&id).expect("thread").iter().any(|e| matches!(e.kind, EventKind::PrChecks { .. })), "nothing settled yet");

    k.prs.set(|s| s.checks[0].state = CheckState::Fail);
    k.app.pr_status(&id).expect("status");
    let failed = k.app.feature(&id).expect("loads");
    assert_eq!(failed.shipped.as_ref().map(|s| s.failing.clone()), Some(vec!["rust".to_string()]));
    assert_eq!(failed.group, FeatureGroup::NeedsYou);
    k.app.pr_status(&id).expect("status");
    let checks = k.app.thread(&id).expect("thread").iter().filter(|e| matches!(e.kind, EventKind::PrChecks { .. })).count();
    assert_eq!(checks, 1, "the same result on the same commit is recorded once");
    let pushed = k.app.ship(&id, ShipMethod::PullRequest).expect("pushes the fix");
    assert!(pushed.shipped.as_ref().is_some_and(|s| s.failing.is_empty()), "a new push starts its checks over");
    assert_eq!(pushed.group, FeatureGroup::InProgress);

    k.prs.set(|s| {
        s.head = "h2".into();
        s.checks[0].state = CheckState::Pass;
    });
    k.app.merge_pr(&id, MergeStyle::Squash, true).expect("auto-merge on");
    assert!(k.prs.calls.lock().expect("lock").contains(&"merge Squash auto".to_string()));
    assert_eq!(k.app.feature(&id).expect("loads").shipped.map(|s| s.failing), Some(vec![]));

    k.prs.set(|s| s.state = "MERGED".into());
    k.app.pr_status(&id).expect("status");
    let landed = k.app.feature(&id).expect("loads");
    assert_eq!(landed.group, FeatureGroup::Shipped);
    assert!(landed.shipped.as_ref().is_some_and(|s| s.landed() && s.merged_ms.is_some()));
    assert!(k.app.merge_pr(&id, MergeStyle::Squash, false).is_err(), "nothing left to merge");
}

#[test]
fn polling_backs_off_while_github_cant_be_reached() {
    let k = kit(done("Built."));
    let id = built(&k, None);
    k.app.verify_qa(&id).expect("verified");
    k.app.ship(&id, ShipMethod::PullRequest).expect("opens");
    k.prs.down.store(true, Ordering::SeqCst);
    assert_eq!(k.app.poll_prs(), 1);
    assert_eq!(k.app.poll_prs(), 0);
    assert_eq!(k.app.feature(&id).expect("loads").group, FeatureGroup::InProgress);
}

fn watched(number: u64, head: &str, checks: &[(&str, CheckState)], merge_state: &str) -> tl_core::ci::PrWatch {
    tl_core::ci::PrWatch {
        number,
        title: "Retry failed exports".into(),
        url: format!("https://github.com/o/r/pull/{number}"),
        branch: "mina/eng-41-retry".into(),
        base: "main".into(),
        head: head.into(),
        merge_state: merge_state.into(),
        checks: checks.iter().map(|(name, state)| tl_core::ci::CiCheck { name: name.to_string(), state: *state, job: Some(9), ..Default::default() }).collect(),
        ..Default::default()
    }
    .settle()
}

#[test]
fn remote_checks_of_pull_requests_opened_anywhere_are_watched_told_once_and_merged_only_when_asked() {
    use tl_core::ci::{CiNoticeKind, CiState};
    let k = kit(done("Built it."));
    let told: Arc<Mutex<Vec<(CiNoticeKind, u64)>>> = Arc::default();
    let heard = told.clone();
    k.app.on_ci(Arc::new(move |notice| {
        if let Some(n) = notice {
            heard.lock().expect("told").push((n.kind, n.number));
        }
    }));
    let set = |prs: Vec<tl_core::ci::PrWatch>| *k.prs.watched.lock().expect("watched") = prs;
    let calls = |what: &str| k.prs.calls.lock().expect("calls").iter().filter(|c| c.starts_with(what)).count();

    set(vec![watched(14, "aaa", &[("unit", CheckState::Fail)], "unstable")]);
    assert!(k.app.poll_ci(false), "the first look is due at once");
    assert!(!k.app.poll_ci(false), "the next one waits");
    assert!(told.lock().expect("told").is_empty(), "the first look only sets the baseline");
    assert_eq!(k.app.ci_view().prs[0].state, CiState::Failed);

    let detail = k.app.ci_detail("#14").expect("detail");
    assert_eq!(detail.logs[0].tests, vec!["cart::rounds".to_string()]);
    assert!(detail.prompt.contains("--- unit · cargo test ---") && detail.prompt.contains("`threadline ci 14`"), "{}", detail.prompt);
    k.app.ci_detail("14").expect("again");
    assert_eq!(calls("log "), 1, "a commit's log is read once");

    set(vec![watched(14, "bbb", &[("unit", CheckState::Fail)], "unstable")]);
    k.app.poll_ci(true);
    set(vec![watched(14, "bbb", &[("unit", CheckState::Pass)], "clean")]);
    k.app.poll_ci(true);
    k.app.poll_ci(true);
    assert_eq!(*told.lock().expect("told"), vec![(CiNoticeKind::Failed, 14), (CiNoticeKind::Ready, 14)], "each state once per commit");
    assert_eq!(calls("merge"), 0, "nothing is merged until the repository is set to");

    let settings = tl_core::ci::CiSettings { auto_merge: true, auto_merge_asked: true, ..Default::default() };
    let view = k.app.set_ci_settings(settings).expect("saves");
    assert_eq!(view.method, Some(MergeStyle::Merge), "squash isn't allowed here, so the first allowed way is used");
    k.app.poll_ci(true);
    assert_eq!(k.prs.calls.lock().expect("calls").iter().filter(|c| c.starts_with("merge")).cloned().collect::<Vec<_>>(), vec!["merge Merge".to_string()], "merged once at this commit");
    assert_eq!(told.lock().expect("told").last(), Some(&(CiNoticeKind::Merged, 14)));

    set(vec![watched(15, "ccc", &[("unit", CheckState::Pass)], "blocked")]);
    k.app.poll_ci(true);
    assert_eq!((k.app.ci_view().prs[0].state, calls("merge")), (CiState::Passed, 1), "one that still needs a review is left alone");

    k.prs.down.store(true, Ordering::SeqCst);
    k.app.poll_ci(true);
    let view = k.app.ci_view();
    assert!(matches!(view.problem, Some(tl_core::ci::CiProblem::Failed { .. })) && view.prs.len() == 1, "the last state stays while the host can't be reached");

    k.app.set_ci_settings(tl_core::ci::CiSettings { watch: false, ..Default::default() }).expect("saves");
    assert!(!k.app.poll_ci(true) && k.app.ci_view().prs.is_empty(), "turning it off forgets what was seen");
}

#[test]
fn the_agent_asking_or_being_refused_waits_on_you_until_you_reply() {
    let mut script = vec![AgentEvent::Refused { name: "Bash".into(), target: "curl -s https://example.com".into(), rule: "Bash(curl:*)".into() }];
    script.extend(done("I added the field.\n\nShould the code be case-sensitive?"));
    let k = kit(script);
    let id = built(&k, None);
    let f = k.app.feature(&id).expect("loads");
    let asked = f.asked.expect("asked");
    assert_eq!((asked.kind, asked.text.as_str()), (AskKind::Question, "Should the code be case-sensitive?"));
    assert_eq!(f.group, FeatureGroup::NeedsYou);
    let thread = k.app.thread(&id).expect("thread");
    assert!(thread.iter().any(|e| matches!(&e.kind, EventKind::ToolRefused { tool, .. } if tool == "Bash")));
    let moved_on = k.app.verify_qa(&id).expect("verified by hand");
    assert!(moved_on.asked.is_none(), "moving on answers it");
}

#[test]
fn linked_pull_requests_link_to_each_other_and_are_watched_too() {
    let k = kit(done("Built both."));
    let web = std::env::temp_dir().join(format!("tl-linked-pr-{}", std::process::id())).join("web");
    std::fs::create_dir_all(&web).expect("test dir");
    let web_key = web.to_string_lossy().into_owned();
    let f = k.app.create_feature("Add a coupon field").expect("creates");
    let link = k.app.link_repo(&f.id, &web_key).expect("links").linked[0].clone();
    std::fs::create_dir_all(&link.folder).expect("folder");
    k.app.approve_spec(&f.id).expect("approves");
    k.app.skip_design(&f.id).expect("skips design");
    k.app.send_message(&f.id, "build it", SendOptions::default()).expect("runs");
    k.app.ship(&f.id, ShipMethod::PullRequest).expect("ships");
    let calls = k.prs.calls.lock().expect("lock").clone();
    assert_eq!(calls.iter().filter(|c| c.starts_with("open ")).count(), 2, "{calls:?}");
    let edits: Vec<&String> = calls.iter().filter(|c| c.starts_with("edit body")).collect();
    assert_eq!(edits.len(), 2);
    assert!(edits.iter().all(|e| e.contains("Part of FEAT-1 across repositories")));

    k.prs.set(|s| s.checks = vec![PrCheck { name: "web-tests".into(), state: CheckState::Fail, url: None }]);
    k.app.poll_prs();
    let view = k.app.feature(&f.id).expect("loads");
    assert_eq!(view.linked[0].shipped.as_ref().map(|s| s.failing.clone()), Some(vec!["web-tests".to_string()]));
    k.app.pr_feedback(&f.id).expect("sends");
    assert!(k.prompts.lock().expect("lock").last().is_some_and(|p| p.0.contains("other repositories") && p.0.contains("web-tests")));

    k.prs.set(|s| {
        s.state = "MERGED".into();
        s.checks.clear();
    });
    let merged = |k: &Kit| k.app.feature(&f.id).expect("loads").linked[0].shipped.as_ref().is_some_and(|s| s.merged);
    for _ in 0..200 {
        if merged(&k) {
            break;
        }
        k.app.poll_prs();
    }
    assert!(merged(&k), "the next look sees the linked pull request merged");
    let _ = std::fs::remove_dir_all(web.parent().expect("parent"));
}

/// A feature picked with a web repository beside its own, built, with both pull requests open. Returns the web folder's parent, to remove.
fn across(k: &Kit, name: &str) -> (FeatureId, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tl-across-{name}-{}", std::process::id()));
    let web = dir.join("web");
    std::fs::create_dir_all(&web).expect("test dir");
    let pick = |repo: String| tl_core::project::RepoPick { repo, from: None };
    assert!(k.app.check_picks(vec![pick("/repo".into())]).is_err(), "its own repository");
    assert!(k.app.check_picks(vec![pick(dir.join("gone").to_string_lossy().into_owned())]).is_err(), "no such folder");
    let plans = k.app.check_picks(vec![pick(web.to_string_lossy().into_owned())]).expect("fits");
    let f = k.app.create_feature("Add a coupon field").expect("creates");
    let f = k.app.plan_repos(&f.id, plans).expect("plans");
    assert_eq!((f.planned.len(), f.linked.len()), (1, 0), "no folder until the agent starts");
    let f = k.app.draft_spec(&f.id).expect("drafts");
    assert_eq!((f.planned.len(), f.linked.len()), (0, 1));
    let prompt = k.prompts.lock().expect("lock").last().expect("prompt").0.clone();
    assert!(prompt.contains("## Shared API") && prompt.contains("Read the code it touches in every one") && prompt.contains(&f.linked[0].folder), "{prompt}");
    std::fs::create_dir_all(&f.linked[0].folder).expect("folder");
    k.app.approve_spec(&f.id).expect("approves");
    k.app.skip_design(&f.id).expect("skips design");
    k.app.send_message(&f.id, "build it", SendOptions::default()).expect("runs");
    k.app.verify_qa(&f.id).expect("verified");
    k.app.ship(&f.id, ShipMethod::PullRequest).expect("ships");
    (f.id, dir)
}

fn urls(k: &Kit, id: &FeatureId) -> (String, String) {
    let f = k.app.feature(id).expect("loads");
    (f.shipped.and_then(|s| s.url).expect("home"), f.linked[0].shipped.as_ref().and_then(|s| s.url.clone()).expect("web"))
}

#[test]
fn pull_requests_merge_one_after_another_once_each_has_landed() {
    let k = kit(done("Built both."));
    let (id, dir) = across(&k, "queue");
    let (home, web) = urls(&k, &id);
    k.app.merge_pr(&id, MergeStyle::Squash, true).expect("queues");
    assert_eq!(*k.prs.merges.lock().expect("lock"), vec![home.clone()], "the second waits for the first");
    assert!(k.app.feature(&id).expect("loads").merge_queue.is_some_and(|q| q.running));

    k.prs.states.lock().expect("lock").insert(home.clone(), "MERGED".into());
    k.app.pr_status(&id).expect("sees it merged");
    let f = k.app.feature(&id).expect("loads");
    assert_ne!(f.group, FeatureGroup::Shipped, "the other repository's pull request is still open");
    for _ in 0..200 {
        if k.prs.merges.lock().expect("lock").len() > 1 {
            break;
        }
        k.app.poll_prs();
    }
    assert_eq!(*k.prs.merges.lock().expect("lock"), vec![home, web.clone()]);

    k.prs.states.lock().expect("lock").insert(web, "MERGED".into());
    for _ in 0..200 {
        k.app.poll_prs();
    }
    let f = k.app.feature(&id).expect("loads");
    assert_eq!((f.merge_queue, f.group), (None, FeatureGroup::Shipped));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_closed_pull_request_stops_the_ones_after_it() {
    let k = kit(done("Built both."));
    let (id, dir) = across(&k, "closed");
    let (home, _) = urls(&k, &id);
    k.app.merge_pr(&id, MergeStyle::Squash, true).expect("queues");
    k.prs.states.lock().expect("lock").insert(home.clone(), "CLOSED".into());
    for _ in 0..200 {
        k.app.poll_prs();
    }
    assert_eq!(*k.prs.merges.lock().expect("lock"), vec![home]);
    let queue = k.app.feature(&id).expect("loads").merge_queue.expect("kept");
    assert!(!queue.running && queue.error.is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_is_left_merges_after_the_home_pull_request_landed() {
    let k = kit(done("Built both."));
    let (id, dir) = across(&k, "rest");
    let (home, web) = urls(&k, &id);
    k.prs.states.lock().expect("lock").insert(home, "MERGED".into());
    k.app.pr_status(&id).expect("merged on GitHub");
    k.app.merge_pr(&id, MergeStyle::Squash, false).expect("merges the rest");
    assert_eq!(*k.prs.merges.lock().expect("lock"), vec![web]);
    let _ = std::fs::remove_dir_all(dir);
}

fn stacked(k: &Kit, parent: &FeatureId) -> FeatureId {
    k.app.can_stack_on(parent).expect("can stack");
    let f = k.app.create_feature("Gift cards at checkout").expect("creates");
    k.app.stack_on(&f.id, parent).expect("stacks");
    k.app.approve_spec(&f.id).expect("approves");
    k.app.skip_design(&f.id).expect("skips design");
    k.app.send_message(&f.id, "build it", SendOptions::default()).expect("runs");
    f.id
}

#[test]
fn a_stacked_feature_opens_into_its_parent_and_moves_to_main_when_the_parent_merges() {
    let k = kit(done("Built."));
    let parent = built(&k, None);
    let parent_branch = k.app.feature(&parent).expect("loads").last_run.expect("run").branch;
    k.vcs.dirty.store(true, Ordering::SeqCst);
    let child = stacked(&k, &parent);
    k.vcs.dirty.store(false, Ordering::SeqCst);
    assert!(k.vcs.commits.lock().expect("lock").iter().any(|c| c.starts_with(&format!("{parent}: "))), "the parent's work is committed before stacking on it");
    let view = k.app.feature(&child).expect("loads");
    assert_eq!(view.stacked_on.as_ref(), Some(&parent));
    assert_eq!(k.vcs.bases.lock().expect("lock").last(), Some(&format!("tip-of-{parent_branch}")), "the folder starts on the parent's branch");

    k.app.verify_qa(&parent).expect("verified");
    k.app.ship(&parent, ShipMethod::PullRequest).expect("parent opens");
    k.app.verify_qa(&child).expect("verified");
    let options = k.app.ship_options(&child).expect("options");
    assert_eq!(options.pr_base, parent_branch);
    assert!(options.merge_blocked.is_some_and(|m| m.contains(&parent.to_string())), "no local merge before the parent lands");
    k.app.ship(&child, ShipMethod::PullRequest).expect("child opens");
    let child_branch = k.app.feature(&child).expect("loads").last_run.expect("run").branch;
    assert!(k.prs.calls.lock().expect("lock").contains(&format!("open {child_branch} into {parent_branch}")));
    assert!(k.vcs.pushes.lock().expect("lock").contains(&parent_branch), "the parent's branch is pushed so the pull request has a base");

    let stack = k.app.stack(&child).expect("stack");
    assert_eq!(stack.iter().map(|e| (e.id.clone(), e.current)).collect::<Vec<_>>(), vec![(child.clone(), true), (parent.clone(), false)]);
    assert_eq!(stack[1].on, "main");
    assert_eq!(k.app.stack(&parent).expect("stack")[0].on, parent.to_string());

    k.prs.set(|s| s.state = "MERGED".into());
    k.app.pr_status(&parent).expect("parent merged");
    let view = k.app.feature(&child).expect("loads");
    assert_eq!((view.stacked_on, view.branch_from), (None, None), "it follows main now");
    let child_url = view.shipped.as_ref().and_then(|s| s.url.clone()).expect("url");
    assert!(k.prs.calls.lock().expect("lock").contains(&format!("retarget {child_url} to main")));
    let base = format!("tip-of-{parent_branch}");
    assert_eq!(*k.vcs.rebases.lock().expect("lock"), vec![format!("{base}..HEAD onto origin/main")], "only the child's own commits move");
    assert!(k.vcs.pushes.lock().expect("lock").contains(&format!("{child_branch} (force)")));
    let ship = k.app.feature(&child).expect("loads").shipped.expect("shipped");
    assert_eq!((ship.target.as_str(), ship.stale, ship.url.as_deref()), ("main", false, Some(child_url.as_str())), "the pull request is shown open against main, up to date");
    assert_eq!(k.app.ship_options(&child).expect("options").pr_base, "main");
    assert!(k.app.thread(&child).expect("thread").iter().any(|e| matches!(&e.kind, EventKind::Restacked { onto } if onto == "main")));
}

#[test]
fn the_stack_shows_draft_auto_merge_and_checks_of_every_open_pull_request() {
    let k = kit(done("Built."));
    let parent = built(&k, None);
    let child = stacked(&k, &parent);
    k.app.verify_qa(&parent).expect("verified");
    k.app.verify_qa(&child).expect("verified");
    k.prs.set(|s| {
        s.draft = true;
        s.auto_merge = Some(MergeStyle::Squash);
        s.checks = vec![PrCheck { name: "ci".into(), state: CheckState::Pending, url: None }];
    });
    k.app.ship(&parent, ShipMethod::PullRequest).expect("parent opens");
    k.app.ship(&child, ShipMethod::PullRequest).expect("child opens");
    let stack = k.app.stack(&child).expect("stack");
    assert!(stack.iter().all(|e| e.draft && e.auto_merge && e.checks == Some(CheckState::Pending)), "{stack:?}");
    k.prs.set(|s| s.checks[0].state = CheckState::Fail);
    k.app.pr_status(&parent).expect("looked again");
    let stack = k.app.stack(&child).expect("stack");
    assert_eq!(stack.iter().find(|e| e.id == parent).and_then(|e| e.checks), Some(CheckState::Fail), "the last answer is what shows");
}

#[test]
fn the_agent_drafts_a_reply_you_send_yourself() {
    let k = kit(done("Rounding once at the end matches the receipt."));
    let id = built(&k, None);
    k.app.verify_qa(&id).expect("verified");
    k.app.ship(&id, ShipMethod::PullRequest).expect("opens");
    let view = k.app.draft_reply(&id, "T1").expect("drafts");
    let draft = view.reply_drafts.iter().find(|d| d.thread == "T1").expect("draft");
    assert!(draft.ok && !draft.running && draft.text == "Rounding once at the end matches the receipt.", "{draft:?}");
    let prompt = k.prompts.lock().expect("lock").last().map(|p| p.0.clone()).unwrap_or_default();
    assert!(prompt.contains("mina: Should rounding happen per code?") && prompt.contains("change nothing") && !prompt.contains("Change the code"), "{prompt}");
    assert!(!k.prs.calls.lock().expect("lock").iter().any(|c| c.starts_with("reply")), "nothing is posted until you send it");
    assert!(k.app.draft_reply(&id, "gone").is_err());
}

#[test]
fn only_a_built_feature_that_hasnt_landed_can_be_stacked_on() {
    let k = kit(done("Built."));
    let bare = k.app.create_feature("Nothing yet").expect("creates");
    assert!(k.app.can_stack_on(&bare.id).is_err(), "no branch yet");
    let parent = built(&k, None);
    assert!(k.app.stack_on(&parent, &parent).is_err());
    k.app.verify_qa(&parent).expect("verified");
    k.app.ship(&parent, ShipMethod::Merge).expect("merged here");
    assert!(k.app.can_stack_on(&parent).is_err(), "it already landed");
    assert!(k.app.stack(&parent).expect("stack").is_empty(), "a feature alone isn't a stack");
}

#[test]
fn review_threads_can_be_answered_resolved_reacted_to_and_sent_to_the_agent() {
    let k = kit(done("Built."));
    let id = built(&k, None);
    assert!(k.app.pr_threads(&id).is_err(), "no pull request yet");
    k.app.verify_qa(&id).expect("verified");
    k.app.ship(&id, ShipMethod::PullRequest).expect("opens");
    let threads = k.app.pr_threads(&id).expect("threads");
    assert_eq!(threads.threads[0].comments[0].author, "mina");
    assert!(k.app.pr_reply(&id, Some("T1"), "  ").is_err(), "an empty reply");
    k.app.pr_reply(&id, Some("T1"), "Rounded once at the end.").expect("reply");
    k.app.pr_reply(&id, None, "Thanks").expect("comment");
    k.app.pr_resolve(&id, "T1", true).expect("resolve");
    k.app.pr_react(&id, "C1", tl_core::Reaction::Heart, true).expect("react");
    let calls = k.prs.calls.lock().expect("lock").clone();
    for want in ["reply T1 Rounded once at the end.", "reply - Thanks", "resolve T1 true", "react C1 Heart true"] {
        assert!(calls.iter().any(|c| c == want), "{want} in {calls:?}");
    }
    k.app.pr_thread_to_agent(&id, "T1").expect("sends");
    let prompt = k.prompts.lock().expect("lock").last().map(|p| p.0.clone()).unwrap_or_default();
    assert!(prompt.contains("on src/cart.rs:23") && prompt.contains("mina: Should rounding happen per code?"), "{prompt}");
    assert!(k.app.pr_thread_to_agent(&id, "gone").is_err());
}
