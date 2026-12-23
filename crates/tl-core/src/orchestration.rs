use crate::event::{Event, EventKind};
use crate::feature::FeatureView;
use crate::ids::{FeatureId, RunId};
use serde::{Deserialize, Serialize};

/// The operating manual for agents: `threadline guide`, the MCP guide resource and the installed skill.
pub const AGENT_GUIDE: &str = include_str!("../../../docs/agents.md");

/// A worker's folder as one of its runs left it, saved as a commit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkerSnapshot {
    pub worker: FeatureId,
    pub run_id: RunId,
    pub commit: String,
    /// What it changed, together with what it started from.
    #[serde(default)]
    pub files: Vec<String>,
}

/// One tool call of a worker's current run: what it read, edited, ran or searched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkerActivity {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    pub tool: String,
    pub target: String,
}

/// Why a waiting worker stopped waiting without starting; the app words it in the person's language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DropReason {
    DependencyFailed { feature: FeatureId },
    DependencyGone { feature: FeatureId },
    Stopped,
    /// The agent couldn't be started; `message` is what it said.
    StartFailed { message: String },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Coded {
    DependencyFailed { feature: FeatureId },
    DependencyGone { feature: FeatureId },
    Stopped,
    StartFailed { message: String },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Code(Coded),
    Text(String),
}

/// Also reads early builds, which saved the reason as text.
impl<'de> Deserialize<'de> for DropReason {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match Stored::deserialize(d)? {
            Stored::Code(Coded::DependencyFailed { feature }) => Self::DependencyFailed { feature },
            Stored::Code(Coded::DependencyGone { feature }) => Self::DependencyGone { feature },
            Stored::Code(Coded::Stopped) => Self::Stopped,
            Stored::Code(Coded::StartFailed { message }) => Self::StartFailed { message },
            Stored::Text(message) => Self::StartFailed { message },
        })
    }
}

impl DropReason {
    pub fn english(&self) -> String {
        match self {
            Self::DependencyFailed { feature } => format!("{feature} failed"),
            Self::DependencyGone { feature } => format!("{feature} no longer exists"),
            Self::Stopped => "stopped".into(),
            Self::StartFailed { message } => format!("couldn't start: {message}"),
        }
    }
}

/// How deep workers may nest: a lead's workers are level 1, their workers level 2, and so on.
pub const MAX_WORKER_DEPTH: u32 = 3;

/// Where a feature's work stands, in the words the command line and the workers view use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WorkState {
    /// No agent has run yet.
    Queued,
    /// Starts by itself once the features it waits for are done and an agent slot is free.
    Waiting,
    Working,
    /// The agent asked something, or needs a permission.
    NeedsYou,
    /// Stopped at a plan limit.
    Paused,
    Done,
    Failed,
}

impl WorkState {
    pub fn of(f: &FeatureView) -> Self {
        if f.asked.is_some() || f.gate.is_some() {
            return Self::NeedsYou;
        }
        if f.paused.is_some() {
            return Self::Paused;
        }
        if f.waiting_for.is_some() && !f.last_run.as_ref().is_some_and(|r| r.running) {
            return Self::Waiting;
        }
        match &f.last_run {
            None => Self::Queued,
            Some(r) if r.running => Self::Working,
            Some(r) if r.end.is_some_and(crate::event::RunEnd::failed) => Self::Failed,
            Some(r) if r.ok == Some(false) => Self::NeedsYou,
            Some(_) => Self::Done,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Waiting => "waiting",
            Self::Working => "working",
            Self::NeedsYou => "needs_you",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    /// Nothing more happens until someone acts.
    pub fn settled(self) -> bool {
        !matches!(self, Self::Working | Self::Waiting)
    }
}

/// One feature as a lead or a worker sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkerView {
    pub id: FeatureId,
    pub title: String,
    pub agent: Option<String>,
    pub state: WorkState,
    /// What it was asked to do.
    pub task: String,
    /// The last thing its agent said, shortened.
    pub said: Option<String>,
    pub question: Option<String>,
    /// A decision it waits on from the person.
    #[serde(default)]
    pub gate: Option<crate::mailbox::GateView>,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
    pub folder: Option<String>,
    pub branch: Option<String>,
    /// The feature it works for; none for the lead.
    pub parent: Option<FeatureId>,
    /// 0 for the lead, 1 for its workers, 2 for theirs.
    pub depth: u32,
    /// What it waits for before it starts.
    pub after: Vec<FeatureId>,
    /// The current run's latest tool calls, newest first.
    #[serde(default)]
    pub activity: Vec<WorkerActivity>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub started_ms: Option<i64>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub duration_ms: Option<u64>,
    /// The check command running in its folder now.
    #[serde(default)]
    pub check_running: Option<String>,
    /// The check command that failed on its current changes.
    #[serde(default)]
    pub check_failed: Option<String>,
    /// The map screen whose journeys run on its folder now.
    #[serde(default)]
    pub screen_running: Option<String>,
    /// The failed screen check, else the latest one, on its current changes.
    #[serde(default)]
    pub screen_result: Option<crate::feature::ScreenCheckView>,
    #[serde(default)]
    pub read_only: bool,
    /// The worker whose saved result it starts from.
    #[serde(default)]
    pub input_from: Option<FeatureId>,
    #[serde(default)]
    pub input: Option<WorkerSnapshot>,
    /// Its own saved result, after a build run that ended well.
    #[serde(default)]
    pub output: Option<WorkerSnapshot>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Started,
    Asked,
    Answered,
    Done,
    Failed,
    /// The run ended without finishing and did not fail: somebody stopped it.
    Stopped,
    Note,
    /// A waiting worker gave up waiting, and why.
    Dropped,
    /// It stopped for a decision only the person can make.
    Gate,
    /// The person made it.
    Decided,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LogLine {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub kind: LogKind,
    /// The worker it is about; none for the lead's own notes.
    pub worker: Option<FeatureId>,
    pub text: String,
    /// Why a waiting worker won't start, for `Dropped` lines.
    pub reason: Option<DropReason>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkersView {
    pub lead: WorkerView,
    /// Every worker under the lead, nested ones right after their own lead.
    pub workers: Vec<WorkerView>,
    /// Newest last.
    pub log: Vec<LogLine>,
    /// Messages between the lead, its workers and the person, oldest first.
    #[serde(default)]
    pub mail: Vec<crate::mailbox::Mail>,
}

const SAID_CHARS: usize = 280;
const ACTIVITY_ITEMS: usize = 8;

pub fn worker_view(f: &FeatureView, events: &[Event]) -> WorkerView {
    let task = events
        .iter()
        .find_map(|e| match &e.kind {
            EventKind::FeatureCreated { description, .. } => Some(description.clone()),
            _ => None,
        })
        .map(|d| d.lines().take_while(|l| !l.trim_start().starts_with("## ")).collect::<Vec<_>>().join("\n").trim().to_string())
        .unwrap_or_default();
    let mut said = String::new();
    let mut run_text = String::new();
    let active_run = f.last_run.as_ref().map(|run| &run.run_id);
    let activity = events
        .iter()
        .rev()
        .filter_map(|e| match &e.kind {
            EventKind::AgentTool { run_id, tool, target } if Some(run_id) == active_run => {
                Some(WorkerActivity { at_ms: e.at_ms, seq: e.seq, tool: clip(tool, 64), target: first_line(target) })
            }
            _ => None,
        })
        .take(ACTIVITY_ITEMS)
        .collect();
    let mut started_ms = None;
    let mut duration_ms = None;
    for e in events.iter().rev() {
        match &e.kind {
            EventKind::RunStarted { run_id, .. } if Some(run_id) == active_run => {
                started_ms = Some(e.at_ms);
                break;
            }
            EventKind::RunFinished { run_id, duration_ms: elapsed, .. } if Some(run_id) == active_run => duration_ms = Some(*elapsed),
            _ => {}
        }
    }
    let screen_result = f
        .screen_checks
        .iter()
        .rev()
        .find(|c| !c.stale && !c.passed)
        .or_else(|| f.screen_checks.iter().rev().find(|c| !c.stale))
        .cloned();
    for e in events {
        match &e.kind {
            EventKind::RunStarted { .. } => run_text.clear(),
            EventKind::AgentText { text, .. } => {
                run_text.push_str(text);
                run_text.push('\n');
                said = run_text.clone();
            }
            EventKind::RunFinished { summary, .. } => {
                if let Some(s) = summary.as_deref().filter(|s| !s.trim().is_empty()) {
                    said = s.to_string();
                }
            }
            _ => {}
        }
    }
    WorkerView {
        id: f.id.clone(),
        title: f.title.clone(),
        agent: f.last_run.as_ref().map(|r| r.agent.clone()).or_else(|| started_agent(events)).or_else(|| f.waiting_agent.clone()),
        state: WorkState::of(f),
        task,
        said: Some(clip(said.trim(), SAID_CHARS)).filter(|s| !s.is_empty()),
        question: f.asked.as_ref().map(|a| a.text.clone()),
        gate: f.gate.clone(),
        files: f.files.len() as u32,
        added: f.files.iter().map(|c| c.added).sum(),
        removed: f.files.iter().map(|c| c.removed).sum(),
        folder: f.last_run.as_ref().map(|r| r.worktree.clone()),
        branch: f.last_run.as_ref().map(|r| r.branch.clone()),
        parent: f.parent.clone(),
        depth: 0,
        after: f.waiting_for.clone().unwrap_or_default(),
        activity,
        started_ms,
        duration_ms,
        check_running: f.checks.as_ref().filter(|c| c.running).map(|c| c.command.clone()),
        check_failed: f.checks.as_ref().filter(|c| !c.running && !c.stale && c.ok == Some(false)).map(|c| c.command.clone()),
        screen_running: None,
        screen_result,
        read_only: f.worker_read_only,
        input_from: f.worker_input_from.clone(),
        input: f.worker_input.clone(),
        output: f.worker_output.clone(),
        updated_ms: f.updated_ms,
    }
}

fn started_agent(events: &[Event]) -> Option<String> {
    events.iter().rev().find_map(|e| match &e.kind {
        EventKind::RunStarted { agent, .. } => Some(agent.clone()),
        _ => None,
    })
}

/// The lead's log: notes and workers starting across the tree, with what each worker asked, was told, and how its runs ended.
pub fn log(lead: &[Event], workers: &[(FeatureId, Vec<Event>)]) -> Vec<LogLine> {
    let mut out: Vec<LogLine> = Vec::new();
    let threads = std::iter::once((None, lead)).chain(workers.iter().map(|(id, e)| (Some(id), e.as_slice())));
    for (who, events) in threads {
        let mut asking = false;
        for e in events {
            let line = |kind, worker: Option<&FeatureId>, text: &str| LogLine { at_ms: e.at_ms, kind, worker: worker.cloned(), text: clip(text.trim(), SAID_CHARS), reason: None };
            match &e.kind {
                EventKind::WorkerStarted { worker, task, .. } => out.push(line(LogKind::Started, Some(worker), &first_line(task))),
                EventKind::LeadNote { text } => out.push(line(LogKind::Note, who, text)),
                EventKind::GateOpened { question, .. } => out.push(line(LogKind::Gate, who, question)),
                EventKind::GateResolved { choice, .. } => out.push(line(LogKind::Decided, who, choice)),
                _ if who.is_none() => {}
                EventKind::AgentAsked { question, .. } => {
                    asking = true;
                    out.push(line(LogKind::Asked, who, question));
                }
                EventKind::AskAnswered { answer } => {
                    asking = false;
                    out.push(line(LogKind::Answered, who, answer));
                }
                EventKind::MessageSent { text } if asking => {
                    asking = false;
                    out.push(line(LogKind::Answered, who, text));
                }
                EventKind::RunFinished { ok, summary, end, .. } => {
                    let text = summary.as_deref().map(first_line).unwrap_or_default();
                    let kind = match crate::event::RunEnd::of(*ok, *end) {
                        crate::event::RunEnd::Finished => LogKind::Done,
                        crate::event::RunEnd::Failed => LogKind::Failed,
                        _ => LogKind::Stopped,
                    };
                    out.push(line(kind, who, &text));
                }
                EventKind::WorkerWaitEnded { reason } => out.push(LogLine { reason: Some(reason.clone()), ..line(LogKind::Dropped, who, "") }),
                _ => {}
            }
        }
    }
    out.sort_by_key(|l| l.at_ms);
    out
}

fn first_line(text: &str) -> String {
    clip(text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default(), SAID_CHARS)
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max).collect();
    out = out.trim_end().to_string();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(seq: i64, feature: &str, kind: EventKind) -> Event {
        Event { seq, feature_id: FeatureId::parse(feature).expect("id"), at_ms: seq * 10, v: 1, kind }
    }

    fn started(seq: i64, feature: &str) -> Event {
        let id = FeatureId::parse(feature).expect("id");
        ev(seq, feature, EventKind::RunStarted { run_id: RunId::new(&id, seq), agent: "codex".into(), branch: "b".into(), worktree: "/w".into(), base: "c".into(), purpose: Default::default() })
    }

    fn finished(seq: i64, feature: &str, ok: bool) -> Event {
        ended(seq, feature, if ok { crate::event::RunEnd::Finished } else { crate::event::RunEnd::Failed })
    }

    fn ended(seq: i64, feature: &str, end: crate::event::RunEnd) -> Event {
        let id = FeatureId::parse(feature).expect("id");
        let ok = end == crate::event::RunEnd::Finished;
        ev(seq, feature, EventKind::RunFinished { run_id: RunId::new(&id, 2), ok, summary: Some("Added the endpoint.".into()), duration_ms: 1, cost_usd: None, end: Some(end) })
    }

    fn worker(events: &[Event]) -> WorkerView {
        let id = events[0].feature_id.clone();
        let view = FeatureView::project(&id, events).expect("projects");
        worker_view(&view, events)
    }

    #[test]
    fn a_worker_shows_what_its_current_run_is_doing_and_for_how_long() {
        let id = FeatureId::from_number(2);
        let tool = |seq, run, name: &str, target: &str| ev(seq, "FEAT-2", EventKind::AgentTool { run_id: RunId::new(&id, run), tool: name.into(), target: target.into() });
        let mut events = vec![
            ev(1, "FEAT-2", EventKind::FeatureCreated { title: "API".into(), description: "API".into() }),
            ev(2, "FEAT-2", EventKind::WorkerOf { parent: FeatureId::from_number(1), read_only: Some(true), input_from: None }),
            started(3, "FEAT-2"),
            tool(4, 3, "Read", "src/old.rs"),
            ev(5, "FEAT-2", EventKind::RunFinished { run_id: RunId::new(&id, 3), ok: true, summary: None, duration_ms: 20, cost_usd: None, end: None }),
            started(6, "FEAT-2"),
            tool(7, 6, "Edit", "src/coupon.rs\nmore"),
            tool(8, 6, "Bash", "cargo test"),
        ];
        let w = worker(&events);
        assert_eq!(w.activity.iter().map(|a| (a.tool.as_str(), a.target.as_str())).collect::<Vec<_>>(), [("Bash", "cargo test"), ("Edit", "src/coupon.rs")]);
        assert_eq!((w.started_ms, w.duration_ms, w.read_only), (Some(60), None, true));
        events.push(ev(9, "FEAT-2", EventKind::RunFinished { run_id: RunId::new(&id, 6), ok: true, summary: None, duration_ms: 31_000, cost_usd: None, end: None }));
        let w = worker(&events);
        assert_eq!((w.started_ms, w.duration_ms, w.activity.len()), (Some(60), Some(31_000), 2));
    }

    #[test]
    fn a_worker_moves_from_queued_to_done_and_back_when_it_asks() {
        let mut events = vec![ev(1, "FEAT-2", EventKind::FeatureCreated { title: "API".into(), description: "API\n\nAdd the redeem endpoint".into() })];
        events.push(ev(2, "FEAT-2", EventKind::WorkerOf { parent: FeatureId::from_number(1), read_only: None, input_from: None }));
        assert_eq!(worker(&events).state, WorkState::Queued);
        events.push(started(3, "FEAT-2"));
        let w = worker(&events);
        assert_eq!((w.state, w.agent.as_deref()), (WorkState::Working, Some("codex")));
        let id = FeatureId::from_number(2);
        events.push(ev(4, "FEAT-2", EventKind::AgentAsked { run_id: RunId::new(&id, 3), question: "Same field as coupons?".into() }));
        let w = worker(&events);
        assert_eq!((w.state, w.question.as_deref()), (WorkState::NeedsYou, Some("Same field as coupons?")));
        events.push(ev(5, "FEAT-2", EventKind::AskAnswered { answer: "Yes".into() }));
        assert_eq!(worker(&events).state, WorkState::Working);
        events.push(finished(6, "FEAT-2", true));
        let w = worker(&events);
        assert_eq!((w.state, w.said.as_deref()), (WorkState::Done, Some("Added the endpoint.")));
        assert!(w.task.contains("Add the redeem endpoint"));
        events.push(started(7, "FEAT-2"));
        events.push(finished(8, "FEAT-2", false));
        assert_eq!(worker(&events).state, WorkState::Failed);
        assert!(WorkState::Failed.settled() && !WorkState::Working.settled());
        events.push(started(9, "FEAT-2"));
        events.push(ended(10, "FEAT-2", crate::event::RunEnd::Stopped));
        assert_eq!(worker(&events).state, WorkState::NeedsYou, "a worker somebody stopped did not fail");
    }

    #[test]
    fn the_parent_lists_its_workers_and_the_worker_its_parent() {
        let lead = vec![
            ev(1, "FEAT-1", EventKind::FeatureCreated { title: "Gift cards".into(), description: "Gift cards".into() }),
            ev(2, "FEAT-1", EventKind::WorkerStarted { worker: FeatureId::from_number(2), agent: "codex".into(), task: "API\n\nAdd it".into() }),
            ev(3, "FEAT-1", EventKind::LeadNote { text: "Plan: API, then UI".into() }),
        ];
        let view = FeatureView::project(&FeatureId::from_number(1), &lead).expect("projects");
        assert_eq!(view.workers, vec![FeatureId::from_number(2)]);
        assert_eq!(view.parent, None);
        let id = FeatureId::from_number(2);
        let child = vec![
            ev(4, "FEAT-2", EventKind::FeatureCreated { title: "API".into(), description: "API".into() }),
            ev(5, "FEAT-2", EventKind::WorkerOf { parent: FeatureId::from_number(1), read_only: None, input_from: None }),
            started(6, "FEAT-2"),
            ev(7, "FEAT-2", EventKind::AgentAsked { run_id: RunId::new(&id, 6), question: "Which field?".into() }),
            ev(8, "FEAT-2", EventKind::MessageSent { text: "The coupon one".into() }),
            finished(9, "FEAT-2", true),
        ];
        assert_eq!(FeatureView::project(&id, &child).expect("projects").parent, Some(FeatureId::from_number(1)));
        let kinds: Vec<(LogKind, String)> = log(&lead, &[(id, child)]).into_iter().map(|l| (l.kind, l.text)).collect();
        assert_eq!(
            kinds,
            vec![
                (LogKind::Started, "API".into()),
                (LogKind::Note, "Plan: API, then UI".into()),
                (LogKind::Asked, "Which field?".into()),
                (LogKind::Answered, "The coupon one".into()),
                (LogKind::Done, "Added the endpoint.".into()),
            ]
        );
    }

    #[test]
    fn a_waiting_worker_is_not_settled_until_it_starts_or_gives_up() {
        let mut events = vec![ev(1, "FEAT-3", EventKind::FeatureCreated { title: "UI".into(), description: "UI".into() })];
        events.push(ev(2, "FEAT-3", EventKind::WorkerWaiting { after: vec![FeatureId::from_number(2)], agent: "codex".into() }));
        let w = worker(&events);
        assert_eq!((w.state, w.after.clone()), (WorkState::Waiting, vec![FeatureId::from_number(2)]));
        assert!(!w.state.settled());
        let mut running = events.clone();
        running.push(started(3, "FEAT-3"));
        assert_eq!(worker(&running).state, WorkState::Working);
        assert!(worker(&running).after.is_empty());
        events.push(ev(3, "FEAT-3", EventKind::WorkerWaitEnded { reason: DropReason::DependencyFailed { feature: FeatureId::from_number(2) } }));
        assert_eq!(worker(&events).state, WorkState::Queued);
        let lines = log(&[], &[(FeatureId::from_number(3), events)]);
        let old: EventKind = serde_json::from_str(r#"{"type":"worker_wait_ended","reason":"FEAT-2 failed"}"#).expect("reads old text");
        assert_eq!(old, EventKind::WorkerWaitEnded { reason: DropReason::StartFailed { message: "FEAT-2 failed".into() } });
        let last = lines.last().expect("line");
        assert_eq!((last.kind, last.reason.as_ref().map(DropReason::english).as_deref()), (LogKind::Dropped, Some("FEAT-2 failed")));
    }
}
