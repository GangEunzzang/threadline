use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_app::bots::BotDesk;
use tl_app::{App, Ports};
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RunHandle, RunRequest};
use tl_core::{BotAccess, BotAction, BotInbound, BotKind, BotLanguage, BotOutcome, BotPerson, BotPlace, BotSettings, BotTopic, Event};
use tl_store::SqliteEventStore;
use tl_testkit::*;

const QUESTIONS: &str = "One gap.\n```questions\n[{\"id\":\"q1\",\"question\":\"Where does the reason show?\",\"options\":[\"Under the field\",\"Toast\"]}]\n```";

/// Reads the spec with a question, then builds.
struct TwoStepAgent;

struct Done;
impl RunHandle for Done {
    fn cancel(&self) {}
}

impl AgentDriver for TwoStepAgent {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Scripted"
    }
    fn detect(&self) -> Detection {
        Detection { agent: "claude_code".into(), label: "Scripted".into(), installed: true, version: Some("test".into()), live_input: false }
    }
    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let summary = if req.read_only { QUESTIONS } else { "Shows the reason under the coupon field." };
        sink(AgentEvent::Finished { ok: true, summary: Some(summary.into()), duration_ms: 1, cost_usd: None });
        Ok(Box::new(Done))
    }
}

struct Kit {
    desk: BotDesk,
    slack: Arc<FakeBotChannel>,
    github: Arc<FakeBotChannel>,
    book: Arc<MemoryBotBook>,
    app: App,
    events: Arc<Mutex<Vec<Event>>>,
    prs: Arc<ScriptedPrs>,
}

impl Kit {
    /// Hands what happened to the features to the bots, as the daemon does.
    fn settle(&self) {
        let events: Vec<Event> = self.events.lock().map(|mut e| e.drain(..).collect()).unwrap_or_default();
        for e in events {
            self.desk.follow("/repo", &e);
        }
    }

    fn ask(&self, channel: &FakeBotChannel, inbound: BotInbound) {
        channel.push(inbound);
        self.desk.tick();
        self.settle();
    }
}

fn kit(settings: impl FnOnce(&mut BotSettings)) -> Kit {
    kit_with(Arc::new(TwoStepAgent), 3, settings)
}

fn kit_with(agent: Arc<dyn AgentDriver>, at_once: u32, settings: impl FnOnce(&mut BotSettings)) -> Kit {
    let prs = Arc::new(ScriptedPrs::default());
    prs.set(|s| s.state = "OPEN".into());
    let ports = Ports {
        records: tl_core::ports::in_repo(),
        capture: Arc::new(tl_testkit::MemoryCapture::default()),
        providers: Arc::new(Vec::new),
        computer: Arc::new(tl_testkit::MemoryComputerPrefs::default()),
        probes: Arc::new(tl_testkit::FakeProbes::default()),
        agent_env: Vec::new(),
        store: Arc::new(SqliteEventStore::in_memory().expect("store")),
        specs: Arc::new(MemorySpecs::default()),
        vcs: Arc::new(FakeVcs::default()),
        clock: Arc::new(FixedClock::default()),
        agents: vec![agent].into(),
        checks: Arc::new(FakeChecks { ok: true }),
        prs: prs.clone(),
        project: Arc::new(FakeProject::default()),
        config: Arc::new(MemoryConfig::default()),
        designs: Arc::new(FakeDesigns),
        captures: Arc::new(FakeCaptures),
        systems: Arc::new(FakeSystems::default()),
        processes: Arc::new(FakeProcesses::default()),
        issues: Arc::new(FakeTrackers),
        browser: Arc::new(FakeBrowser::default()),
        vault: Arc::new(FakeVault::default()),
        redactor: Arc::new(tl_core::Redactor::default()),
        maps: Arc::new(MemoryMaps::default()),
        runs: Arc::new(MemoryRuns::default()),
        deployer: Arc::new(FakeDeployer::default()),
        releases: Arc::new(MemoryReleases::default()),
        docs: Arc::new(MemoryDocs::default()),
        files: Arc::new(MemoryFiles::default()),
        passages: Arc::new(tl_core::ports::NoPassages),
        terminals: Arc::new(FakeTerminals::default()),
        usage: Arc::new(tl_app::usage::UsageBook::new(Vec::new(), Arc::new(FixedClock::default()))),
    };
    let events: Arc<Mutex<Vec<Event>>> = Arc::default();
    let log = events.clone();
    let app = App::new(Path::new("/repo"), ports, Arc::new(move |e: &Event| log.lock().expect("lock").push(e.clone()))).expect("app");
    let book = Arc::new(MemoryBotBook::default());
    let mut s = BotSettings::default();
    for b in &mut s.bots {
        b.enabled = true;
        b.repos = vec!["/repo".into()];
        b.people = vec!["mina".into()];
        b.access = BotAccess::Build;
    }
    s.ask_first = false;
    settings(&mut s);
    *book.settings.lock().expect("lock") = s;
    let slack = Arc::new(FakeBotChannel::new(BotKind::Slack));
    let github = Arc::new(FakeBotChannel::new(BotKind::Github));
    let opened = app.clone();
    let desk = BotDesk::new(
        vec![slack.clone(), github.clone()],
        book.clone(),
        Arc::new(move |path: &str| if path == "/repo" { Ok(opened.clone()) } else { Err(format!("no {path}")) }),
        Arc::new(FixedClock::default()),
        Arc::new(|| {}),
        Arc::new(move || at_once),
    );
    Kit { desk, slack, github, book, app, events, prs }
}

fn slack(who: &str, text: &str, action: Option<BotAction>) -> BotInbound {
    BotInbound {
        place: BotPlace { kind: BotKind::Slack, key: "C1:100.1".into(), channel: "C1".into(), direct: false, label: "#shop-dev".into(), url: None, reply_to: Some("100.1".into()) },
        who: BotPerson { id: format!("U-{who}"), name: who.into(), handle: String::new() },
        text: text.into(),
        action,
        topic: None,
        repo: None,
        branch: None,
    }
}

#[test]
fn a_slack_thread_starts_a_feature_answers_approves_and_ships() {
    let k = kit(|_| {});
    k.ask(&k.slack, slack("mina", "customers can't see why a coupon failed on mobile", None));
    let feature = k.app.list_features().expect("list").pop().expect("started");
    assert!(k.slack.texts()[0].starts_with(&format!("Started {}", feature.id)));
    let questions = k.slack.last().expect("questions");
    assert!(questions.text.contains("Where does the reason show?"));
    assert_eq!(questions.buttons.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), vec!["Under the field", "Toast"]);

    k.ask(&k.slack, slack("mina", "Under the field", Some(questions.buttons[0].action.clone())));
    let ready = k.slack.last().expect("ready");
    assert!(ready.text.contains("Noted: Under the field") && ready.text.contains("The spec is ready"));
    assert_eq!(ready.buttons[0].action, BotAction::Approve);
    assert!(k.app.feature(&feature.id).expect("loads").spec.contains("Where does the reason show? → Under the field"));

    k.ask(&k.slack, slack("mina", "", Some(BotAction::Approve)));
    let built = k.slack.last().expect("built");
    assert!(built.text.contains("Built."), "{}", built.text);
    assert_eq!(built.buttons[0].action, BotAction::Ship);

    k.ask(&k.slack, slack("mina", "ship", None));
    assert!(k.slack.last().expect("shipped").text.contains("Pull request is up: https://github.com/o/r/pull/1"));
    assert!(k.prs.calls.lock().expect("lock").iter().any(|c| c.starts_with("open ")));
    let outcomes: Vec<BotOutcome> = k.book.activity.lock().expect("lock").iter().map(|a| a.outcome).collect();
    assert_eq!(outcomes, vec![BotOutcome::Started, BotOutcome::Answered, BotOutcome::Approved, BotOutcome::Shipped]);
}

#[test]
fn only_listed_people_may_ask_and_read_only_bots_never_build() {
    let k = kit(|s| s.bots.iter_mut().for_each(|b| b.access = BotAccess::ReadOnly));
    k.ask(&k.slack, slack("joe", "delete the database", None));
    assert!(k.app.list_features().expect("list").is_empty(), "joe isn't on the list");
    assert!(k.slack.texts()[0].contains("can't start work"));
    k.ask(&k.slack, slack("mina", "coupon reasons", None));
    k.ask(&k.slack, slack("mina", "2", None));
    let feature = k.app.list_features().expect("list").pop().expect("started");
    assert!(k.app.feature(&feature.id).expect("loads").spec.contains("→ Toast"), "a number picks that option");
    assert!(k.slack.last().expect("ready").buttons.is_empty(), "a read-only bot offers no approve button");
    k.ask(&k.slack, slack("mina", "approve", None));
    assert!(k.slack.last().expect("refused").text.contains("can't build or ship"));
    assert!(!k.app.feature(&feature.id).expect("loads").spec_approved);
}

#[test]
fn ask_first_waits_for_an_ok_and_the_off_switch_quiets_every_bot() {
    let k = kit(|s| s.ask_first = true);
    k.ask(&k.slack, slack("mina", "coupon reasons", None));
    assert!(k.app.list_features().expect("list").is_empty(), "nothing starts before the OK");
    let pending = k.desk.view().pending;
    assert_eq!(pending.len(), 1);
    k.desk.decide(&pending[0].id, true).expect("starts");
    k.settle();
    assert_eq!(k.app.list_features().expect("list").len(), 1);
    assert!(k.desk.view().pending.is_empty());

    let mut s = k.desk.view().settings;
    s.on = false;
    k.desk.save(s).expect("saves");
    let before = k.slack.texts().len();
    k.ask(&k.slack, slack("mina", "another thing", None));
    assert_eq!(k.slack.texts().len(), before, "off means no answers");
    assert_eq!(k.app.list_features().expect("list").len(), 1);
}

#[test]
fn a_github_comment_starts_a_feature_from_its_issue() {
    let k = kit(|_| {});
    let comment = |n: u32| BotInbound {
        place: BotPlace { kind: BotKind::Github, key: format!("o/r#{n}"), channel: "o/r".into(), direct: false, label: format!("o/r#{n}"), url: None, reply_to: None },
        who: BotPerson { id: "mina".into(), name: "mina".into(), handle: "mina".into() },
        text: "fix this".into(),
        action: None,
        topic: Some(BotTopic { key: format!("#{n}"), title: "Coupon error on mobile".into(), body: "No reason shown.".into(), url: format!("https://github.com/o/r/issues/{n}") }),
        repo: Some("/repo".into()),
        branch: None,
    };
    k.ask(&k.github, comment(12));
    let feature = k.app.list_features().expect("list").pop().expect("started");
    let view = k.app.feature(&feature.id).expect("loads");
    assert_eq!(view.title, "Coupon error on mobile");
    assert_eq!(view.issue.as_ref().map(|i| i.closing_line()).as_deref(), Some("Closes #12"));
    assert!(view.spec.contains("fix this"));
}

#[test]
fn no_more_than_the_limit_of_agents_work_for_bots_at_once() {
    let k = kit_with(Arc::new(HeldAgent::default()), 1, |_| {});
    k.ask(&k.slack, slack("mina", "coupon reasons", None));
    let mut other = slack("mina", "low-stock alerts", None);
    other.place.key = "C1:200.1".into();
    k.ask(&k.slack, other);
    assert_eq!(k.app.list_features().expect("list").len(), 1);
    assert!(k.slack.last().expect("busy").text.starts_with("Busy: 1 of 1 agents are working in this repository"), "{:?}", k.slack.texts());
}

#[test]
fn a_comment_on_a_pull_request_builds_on_top_of_its_branch() {
    let k = kit(|_| {});
    let mut comment = slack("mina", "handle expired coupons too", None);
    comment.place = BotPlace { kind: BotKind::Github, key: "o/r#7".into(), channel: "o/r".into(), direct: false, label: "o/r#7".into(), url: None, reply_to: None };
    comment.topic = Some(BotTopic { key: "#7".into(), title: "Coupon reasons".into(), body: "".into(), url: "https://github.com/o/r/pull/7".into() });
    comment.repo = Some("/repo".into());
    comment.branch = Some("feat/coupon-reasons".into());
    k.ask(&k.github, comment);
    let feature = k.app.list_features().expect("list").pop().expect("started");
    let view = k.app.feature(&feature.id).expect("loads");
    assert_eq!(view.branch_from.as_deref(), Some("origin/feat/coupon-reasons"));
    assert!(view.issue.is_none(), "its pull request must not close the one it builds on");
    assert!(view.spec.contains("https://github.com/o/r/pull/7"), "the spec still links back");
    assert!(k.github.texts()[0].contains("on top of feat/coupon-reasons"), "{:?}", k.github.texts());

    let mut gone = slack("mina", "and this", None);
    gone.place.key = "o/r#8".into();
    gone.branch = Some("missing-branch".into());
    k.ask(&k.github, gone);
    assert_eq!(k.app.list_features().expect("list").len(), 1, "a branch that can't be found starts nothing");
}

#[test]
fn each_bot_writes_in_its_own_language() {
    tl_core::i18n::set_korean(false);
    let k = kit(|s| s.bots.iter_mut().filter(|b| b.kind == BotKind::Slack).for_each(|b| b.language = BotLanguage::Ko));
    k.ask(&k.slack, slack("mina", "coupon reasons", None));
    let texts = k.slack.texts();
    assert!(texts[0].contains("시작"), "{texts:?}");
    assert!(texts[1].contains("스펙에 대한 에이전트 질문"), "questions follow the bot's language: {texts:?}");
    assert!(!tl_core::i18n::korean(), "the app's own language stays English");
    k.ask(&k.github, BotInbound { place: BotPlace { kind: BotKind::Github, key: "o/r#1".into(), channel: "o/r".into(), direct: false, label: "o/r#1".into(), url: None, reply_to: None }, ..slack("mina", "help", None) });
    assert!(k.github.texts()[0].starts_with("Mention me"), "the GitHub bot stays in English");
}
