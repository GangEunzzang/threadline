use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use tl_app::{App, Ports};
use tl_core::automation::{Automation, Finish, Missed, NearLimit, OpenPr, RunOutcome, SkipReason, Trigger, WaitReason, When};
use tl_core::ports::{AgentEvent, Clock};
use tl_core::{AutomationNotice, LimitWindow};
use tl_store::SqliteEventStore;
use tl_testkit::{FakeCaptures, FakeChecks, FakeDesigns, FakeProject, FakeSystems, FakeVcs, MemoryConfig, MemorySpecs, Prompts, ScriptedAgent};

const MIN: i64 = 60_000;
const DAY: i64 = 24 * 60 * MIN;
/// 2026-12-10 01:59 UTC.
const BEFORE_TWO: i64 = 1_796_860_800_000 + 119 * MIN;

/// A pull request host whose open list a test sets.
#[derive(Default)]
struct ListedPrs(Mutex<Vec<OpenPr>>);

impl tl_core::ports::PullRequests for ListedPrs {
    fn unavailable_reason(&self) -> Option<String> {
        None
    }
    fn open(&self, pr: tl_core::ports::PullRequest<'_>) -> tl_core::ports::PortResult<String> {
        Ok(format!("https://example.test/{}/pull/1", pr.branch))
    }
    fn status(&self, _dir: &Path, _url: &str) -> tl_core::ports::PortResult<tl_core::PrStatus> {
        Err(tl_core::ports::PortError::new("not here"))
    }
    fn open_list(&self, _dir: &Path) -> tl_core::ports::PortResult<Vec<OpenPr>> {
        Ok(self.0.lock().expect("lock").clone())
    }
}

#[derive(Default)]
struct SetClock(AtomicI64);

impl SetClock {
    fn set(&self, ms: i64) {
        self.0.store(ms, Ordering::SeqCst);
    }
}

impl Clock for SetClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Setup {
    app: App,
    clock: Arc<SetClock>,
    prompts: Prompts,
    config: Arc<MemoryConfig>,
    usage: Arc<tl_app::usage::UsageBook>,
    notices: Arc<Mutex<Vec<AutomationNotice>>>,
    vcs: Arc<FakeVcs>,
    prs: Arc<ListedPrs>,
}

fn built(ok: bool) -> Vec<AgentEvent> {
    vec![
        AgentEvent::Tool { name: "Edit".into(), target: "package.json".into() },
        AgentEvent::Finished { ok, summary: Some(if ok { "Bumped vite.".into() } else { "npm audit crashed".into() }), duration_ms: 50, cost_usd: Some(0.01) },
    ]
}

fn setup(script: Vec<AgentEvent>, checks_ok: bool) -> Setup {
    let prompts: Prompts = Arc::new(Mutex::new(Vec::new()));
    let agents: Vec<Arc<dyn tl_core::ports::AgentDriver>> = vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() })];
    let clock = Arc::new(SetClock::default());
    clock.set(BEFORE_TWO);
    let config = Arc::new(MemoryConfig::default());
    let usage = Arc::new(tl_app::usage::UsageBook::new(agents.clone(), clock.clone()));
    let vcs = Arc::new(FakeVcs::default());
    let prs = Arc::new(ListedPrs::default());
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
        usage: usage.clone(),
        agents: agents.into(),
        checks: Arc::new(FakeChecks { ok: checks_ok }),
        prs: prs.clone(),
        project: Arc::new(FakeProject::default()),
        config: config.clone(),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: Arc::new(tl_testkit::FakeProcesses::default()),
        issues: Arc::new(tl_testkit::FakeTrackers),
        maps: Arc::new(tl_testkit::MemoryMaps::default()),
        runs: Arc::new(tl_testkit::MemoryRuns::default()),
        deployer: Arc::new(tl_testkit::FakeDeployer::default()),
        releases: Arc::new(tl_testkit::MemoryReleases::default()),
        browser: Arc::new(tl_testkit::FakeBrowser::default()),
        vault: Arc::new(tl_testkit::FakeVault::default()),
        redactor: Arc::new(tl_core::Redactor::default()),
        docs: Arc::new(tl_testkit::MemoryDocs::default()),
        terminals: Arc::new(tl_testkit::FakeTerminals::default()),
        files: Arc::new(tl_testkit::MemoryFiles::default()),
        passages: Arc::new(tl_core::ports::NoPassages),
    };
    let app = App::new(Path::new("/repo"), ports, Arc::new(|_: &tl_core::Event| {})).expect("app");
    let notices = Arc::new(Mutex::new(Vec::new()));
    let seen = notices.clone();
    app.on_automations(Arc::new(move |n| {
        if let Some(n) = n {
            seen.lock().expect("lock").push(n);
        }
    }));
    Setup { app, clock, prompts, config, usage, notices, vcs, prs }
}

fn nightly() -> Automation {
    Automation {
        id: String::new(),
        name: "Nightly dependency bump".into(),
        prompt: "Update patch and minor versions. Run the tests.".into(),
        when: When::Schedule,
        schedule: "0 2 * * *".into(),
        branch: None,
        agent: None,
        model: Some("haiku".into()),
        checks: false,
        finish: Finish::DraftPr,
        missed: Missed::RunOnce,
        near_limit: NearLimit::Wait,
    }
}

fn tick(app: &App) {
    let mut running = 0;
    app.tick_automations(&mut running, 2);
}

fn runs(app: &App) -> Vec<tl_core::AutomationRun> {
    app.automations(2).expect("lists").automations.into_iter().flat_map(|a| a.runs).collect()
}

fn wait_for(app: &App, done: impl Fn(&RunOutcome) -> bool) -> tl_core::AutomationRun {
    for _ in 0..200 {
        if let Some(run) = runs(app).into_iter().find(|r| done(&r.outcome)) {
            return run;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the run never got there: {:?}", runs(app));
}

#[test]
fn a_scheduled_run_builds_in_a_new_feature_and_opens_a_draft_pr() {
    let s = setup(built(true), true);
    let saved = s.app.save_automation(&nightly()).expect("saves");
    assert_eq!(saved.id, "nightly-dependency-bump");
    let view = s.app.automations(2).expect("lists");
    assert!(view.automations[0].on, "a new automation runs on the Mac that made it");
    assert_eq!(view.automations[0].next_ms, Some(BEFORE_TWO + MIN));

    tick(&s.app);
    assert!(runs(&s.app).is_empty(), "not yet 02:00");
    s.clock.set(BEFORE_TWO + MIN + 10_000);
    tick(&s.app);
    tick(&s.app);

    let all = runs(&s.app);
    assert_eq!(all.len(), 1, "one run per scheduled time");
    let run = &all[0];
    assert_eq!(run.trigger, Trigger::Scheduled);
    assert_eq!(run.outcome, RunOutcome::Done { pr: Some("https://example.test/thread/feat-1-nightly-dependency-bump-12-10/pull/1".into()), files: 1 });
    assert_eq!(run.cost_usd, Some(0.01));
    let feature = s.app.feature(run.feature.as_ref().expect("has a feature")).expect("loads");
    assert_eq!(feature.title, "Nightly dependency bump · 12-10 02:00");
    assert_eq!(feature.automation.as_deref(), Some("Nightly dependency bump"));
    assert!(feature.spec_approved);
    assert!(feature.shipped.is_some());
    let prompt = s.prompts.lock().expect("lock")[0].0.clone();
    assert!(prompt.contains("Update patch and minor versions") && prompt.contains("don't ask questions"));
    let notices = s.notices.lock().expect("lock");
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].name, "Nightly dependency bump");
}

#[test]
fn failing_checks_stop_before_the_pull_request() {
    let s = setup(built(true), false);
    s.app.save_automation(&Automation { checks: true, ..nightly() }).expect("saves");
    s.clock.set(BEFORE_TWO + MIN);
    tick(&s.app);
    let run = wait_for(&s.app, |o| matches!(o, RunOutcome::NeedsYou { .. }));
    assert_eq!(run.outcome, RunOutcome::NeedsYou { checks_failed: true });
    assert!(s.app.feature(run.feature.as_ref().expect("feature")).expect("loads").shipped.is_none());
}

#[test]
fn passing_checks_then_only_tell() {
    let s = setup(built(true), true);
    s.app.save_automation(&Automation { checks: true, finish: Finish::Tell, ..nightly() }).expect("saves");
    s.clock.set(BEFORE_TWO + MIN);
    tick(&s.app);
    let run = wait_for(&s.app, |o| matches!(o, RunOutcome::Done { .. }));
    assert_eq!(run.outcome, RunOutcome::Done { pr: None, files: 1 });
}

#[test]
fn a_failed_agent_run_is_reported() {
    let s = setup(built(false), true);
    s.app.save_automation(&nightly()).expect("saves");
    s.clock.set(BEFORE_TWO + MIN);
    tick(&s.app);
    assert_eq!(runs(&s.app)[0].outcome, RunOutcome::Failed { reason: "npm audit crashed".into() });
    assert!(matches!(s.notices.lock().expect("lock")[0].outcome, RunOutcome::Failed { .. }));
}

#[test]
fn missed_times_run_once_or_are_skipped() {
    let s = setup(built(true), true);
    s.app.save_automation(&nightly()).expect("saves");
    s.app.save_automation(&Automation { name: "Skip when asleep".into(), missed: Missed::Skip, ..nightly() }).expect("saves");
    s.clock.set(BEFORE_TWO + 3 * DAY + 5 * 60 * MIN);
    tick(&s.app);
    let view = s.app.automations(2).expect("lists");
    let once = &view.automations[0].runs;
    assert_eq!(once.len(), 1, "three missed nights make one run");
    assert_eq!(once[0].trigger, Trigger::Missed);
    assert!(matches!(once[0].outcome, RunOutcome::Done { .. }));
    let skipped = &view.automations[1].runs;
    assert_eq!(skipped[0].outcome, RunOutcome::Skipped { reason: SkipReason::Missed });
    assert!(skipped[0].feature.is_none());
}

#[test]
fn waits_while_too_many_agents_work() {
    let s = setup(built(true), true);
    s.app.save_automation(&nightly()).expect("saves");
    s.clock.set(BEFORE_TWO + MIN);
    let mut running = 2;
    s.app.tick_automations(&mut running, 2);
    assert_eq!(runs(&s.app)[0].outcome, RunOutcome::Waiting { reason: WaitReason::Busy, until_ms: None });
    let mut running = 1;
    s.app.tick_automations(&mut running, 2);
    assert_eq!(running, 2);
    assert!(matches!(runs(&s.app)[0].outcome, RunOutcome::Done { .. }));
}

#[test]
fn near_the_plan_limit_it_waits_for_the_reset_or_skips() {
    let s = setup(built(true), true);
    s.usage.note_run("claude_code", &[LimitWindow::new(300, 93.0, Some(BEFORE_TWO + 60 * MIN))]);
    s.app.save_automation(&nightly()).expect("saves");
    s.app.save_automation(&Automation { name: "Skip near limit".into(), near_limit: NearLimit::Skip, ..nightly() }).expect("saves");
    s.clock.set(BEFORE_TWO + MIN);
    tick(&s.app);
    let view = s.app.automations(2).expect("lists");
    assert_eq!(view.automations[0].runs[0].outcome, RunOutcome::Waiting { reason: WaitReason::Limit, until_ms: Some(BEFORE_TWO + 60 * MIN) });
    assert_eq!(view.automations[1].runs[0].outcome, RunOutcome::Skipped { reason: SkipReason::Limit });

    s.clock.set(BEFORE_TWO + 61 * MIN);
    tick(&s.app);
    assert!(matches!(s.app.automations(2).expect("lists").automations[0].runs[0].outcome, RunOutcome::Done { .. }), "starts once the limit reset");
}

#[test]
fn a_teammates_automation_stays_off_here_until_turned_on() {
    let s = setup(built(true), true);
    *s.config.0.lock().expect("lock") = Some(tl_core::RepoConfig { automations: vec![Automation { id: "weekly".into(), ..nightly() }], ..Default::default() });
    s.clock.set(BEFORE_TWO + MIN);
    tick(&s.app);
    assert!(runs(&s.app).is_empty());
    assert!(!s.app.automations(2).expect("lists").automations[0].on);

    s.app.set_automation_on("weekly", true).expect("turns on");
    s.clock.set(BEFORE_TWO + DAY + MIN);
    tick(&s.app);
    assert_eq!(runs(&s.app).len(), 1, "times before it was turned on don't count as missed");

    s.app.set_automation_on("weekly", false).expect("pauses");
    s.clock.set(BEFORE_TWO + 2 * DAY + MIN);
    tick(&s.app);
    assert_eq!(runs(&s.app).len(), 1);

    s.app.run_automation_now("weekly").expect("runs now while paused");
    let all = runs(&s.app);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].trigger, Trigger::Manual);
}

#[test]
fn saving_checks_the_fields_and_deleting_forgets_the_runs() {
    let s = setup(built(true), true);
    assert!(s.app.save_automation(&Automation { schedule: "every night".into(), ..nightly() }).is_err());
    assert!(s.app.save_automation(&Automation { agent: Some("gemini".into()), ..nightly() }).is_err());
    let saved = s.app.save_automation(&nightly()).expect("saves");
    let renamed = s.app.save_automation(&Automation { name: "Renamed".into(), ..saved.clone() }).expect("updates");
    assert_eq!(renamed.id, saved.id, "an edit keeps the id");
    assert_eq!(s.app.automations(2).expect("lists").automations.len(), 1);
    s.app.save_config(&tl_core::RepoConfig { checks: Some("npm test".into()), ..Default::default() }).expect("setup saves");
    assert_eq!(s.app.automations(2).expect("lists").automations.len(), 1, "saving repository setup keeps the automations");
    s.app.run_automation_now(&saved.id).expect("runs");
    s.app.delete_automation(&saved.id).expect("deletes");
    assert!(s.app.automations(2).expect("lists").automations.is_empty());
    assert!(s.app.run_automation_now(&saved.id).is_err());
}

#[test]
fn a_push_to_the_watched_branch_starts_a_run_from_it() {
    let s = setup(built(true), true);
    s.app.save_automation(&Automation { name: "On push".into(), when: When::Push, schedule: String::new(), branch: Some("release".into()), finish: Finish::Tell, ..nightly() }).expect("saves");
    s.vcs.tips.lock().expect("lock").insert("origin/release".into(), "aaaaaaa111".into());
    tick(&s.app);
    assert!(runs(&s.app).is_empty(), "the first look only remembers the tip");
    assert_eq!(s.vcs.fetches.lock().expect("lock").last().map(String::as_str), Some("release"));

    s.vcs.tips.lock().expect("lock").insert("origin/release".into(), "bbbbbbb222".into());
    s.clock.set(BEFORE_TWO + 30_000);
    tick(&s.app);
    assert!(runs(&s.app).is_empty(), "the remote is looked at once a minute");
    s.clock.set(BEFORE_TWO + 2 * MIN);
    tick(&s.app);
    let all = runs(&s.app);
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].trigger, all[0].source.as_deref()), (Trigger::Push, Some("bbbbbbb")));
    assert!(matches!(all[0].outcome, RunOutcome::Done { .. }));
    let feature = s.app.feature(all[0].feature.as_ref().expect("feature")).expect("loads");
    assert_eq!(feature.branch_from.as_deref(), Some("origin/release"));
    let prompt = s.prompts.lock().expect("lock")[0].0.clone();
    assert!(prompt.contains("push to release: aaaaaaa..bbbbbbb"), "{prompt}");

    s.clock.set(BEFORE_TWO + 4 * MIN);
    tick(&s.app);
    assert_eq!(runs(&s.app).len(), 1, "no new commit, no new run");
}

#[test]
fn each_newly_opened_pull_request_starts_a_run_on_its_branch() {
    let s = setup(built(true), true);
    let pr = |n: u64, head: &str, base: &str| OpenPr { number: n, url: format!("https://github.com/o/r/pull/{n}"), title: format!("Change {n}"), head: head.into(), base: base.into() };
    *s.prs.0.lock().expect("lock") = vec![pr(4, "old", "main")];
    s.app.save_automation(&Automation { name: "Review PRs".into(), when: When::PullRequest, schedule: String::new(), branch: Some("main".into()), finish: Finish::Tell, ..nightly() }).expect("saves");
    tick(&s.app);
    assert!(runs(&s.app).is_empty(), "pull requests open before it was turned on don't count");

    *s.prs.0.lock().expect("lock") = vec![pr(4, "old", "main"), pr(9, "fix-login", "main"), pr(10, "thread/feat-1-x", "main"), pr(11, "docs", "release")];
    s.clock.set(BEFORE_TWO + 2 * MIN);
    tick(&s.app);
    let all = runs(&s.app);
    assert_eq!(all.len(), 1, "Threadline's own and other bases are left out: {all:?}");
    assert_eq!((all[0].trigger, all[0].source.as_deref()), (Trigger::PullRequest, Some("#9")));
    let feature = s.app.feature(all[0].feature.as_ref().expect("feature")).expect("loads");
    assert_eq!(feature.branch_from.as_deref(), Some("origin/fix-login"));
    assert!(s.prompts.lock().expect("lock")[0].0.contains("pull request #9 “Change 9” (fix-login into main)"));
}

#[test]
fn a_schedule_with_a_branch_starts_from_that_branch() {
    let s = setup(built(true), true);
    s.app.save_automation(&Automation { branch: Some("release".into()), finish: Finish::Tell, ..nightly() }).expect("saves");
    s.clock.set(BEFORE_TWO + MIN);
    tick(&s.app);
    let run = &runs(&s.app)[0];
    let feature = s.app.feature(run.feature.as_ref().expect("feature")).expect("loads");
    assert_eq!(feature.branch_from.as_deref(), Some("origin/release"));
}
