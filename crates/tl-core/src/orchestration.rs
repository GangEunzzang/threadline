use crate::event::{Event, EventKind};
use crate::feature::FeatureView;
use crate::ids::FeatureId;
use serde::{Deserialize, Serialize};

/// What agents in Threadline runs read to use the `threadline` command.
pub const AGENT_GUIDE: &str = include_str!("agent_guide.md");

/// Where a feature's work stands, in the words the command line and the workers view use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WorkState {
    /// No agent has run yet.
    Queued,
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
        if f.asked.is_some() {
            return Self::NeedsYou;
        }
        if f.paused.is_some() {
            return Self::Paused;
        }
        match &f.last_run {
            None => Self::Queued,
            Some(r) if r.running => Self::Working,
            Some(r) if r.ok == Some(false) => Self::Failed,
            Some(_) => Self::Done,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Working => "working",
            Self::NeedsYou => "needs_you",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    /// Nothing more happens until someone acts.
    pub fn settled(self) -> bool {
        !matches!(self, Self::Working)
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
    pub files: u32,
    pub added: u32,
    pub removed: u32,
    pub folder: Option<String>,
    pub branch: Option<String>,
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
    Note,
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkersView {
    pub lead: WorkerView,
    pub workers: Vec<WorkerView>,
    /// Newest last.
    pub log: Vec<LogLine>,
}

const SAID_CHARS: usize = 280;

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
        agent: f.last_run.as_ref().map(|r| r.agent.clone()).or_else(|| started_agent(events)),
        state: WorkState::of(f),
        task,
        said: Some(clip(said.trim(), SAID_CHARS)).filter(|s| !s.is_empty()),
        question: f.asked.as_ref().map(|a| a.text.clone()),
        files: f.files.len() as u32,
        added: f.files.iter().map(|c| c.added).sum(),
        removed: f.files.iter().map(|c| c.removed).sum(),
        folder: f.last_run.as_ref().map(|r| r.worktree.clone()),
        branch: f.last_run.as_ref().map(|r| r.branch.clone()),
        updated_ms: f.updated_ms,
    }
}

fn started_agent(events: &[Event]) -> Option<String> {
    events.iter().rev().find_map(|e| match &e.kind {
        EventKind::RunStarted { agent, .. } => Some(agent.clone()),
        _ => None,
    })
}

/// The lead's log: its notes and workers starting, with what each worker asked, was told, and how its runs ended.
pub fn log(lead: &[Event], workers: &[(FeatureId, Vec<Event>)]) -> Vec<LogLine> {
    let mut out: Vec<LogLine> = Vec::new();
    for e in lead {
        match &e.kind {
            EventKind::WorkerStarted { worker, task, .. } => out.push(LogLine { at_ms: e.at_ms, kind: LogKind::Started, worker: Some(worker.clone()), text: first_line(task) }),
            EventKind::LeadNote { text } => out.push(LogLine { at_ms: e.at_ms, kind: LogKind::Note, worker: None, text: text.clone() }),
            _ => {}
        }
    }
    for (id, events) in workers {
        let mut asking = false;
        for e in events {
            let line = |kind, text: &str| LogLine { at_ms: e.at_ms, kind, worker: Some(id.clone()), text: clip(text.trim(), SAID_CHARS) };
            match &e.kind {
                EventKind::AgentAsked { question, .. } => {
                    asking = true;
                    out.push(line(LogKind::Asked, question));
                }
                EventKind::AskAnswered { answer } => {
                    asking = false;
                    out.push(line(LogKind::Answered, answer));
                }
                EventKind::MessageSent { text } if asking => {
                    asking = false;
                    out.push(line(LogKind::Answered, text));
                }
                EventKind::RunFinished { ok, summary, .. } => {
                    let text = summary.as_deref().map(first_line).unwrap_or_default();
                    out.push(line(if *ok { LogKind::Done } else { LogKind::Failed }, &text));
                }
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
    use crate::ids::RunId;

    fn ev(seq: i64, feature: &str, kind: EventKind) -> Event {
        Event { seq, feature_id: FeatureId::parse(feature).expect("id"), at_ms: seq * 10, v: 1, kind }
    }

    fn started(seq: i64, feature: &str) -> Event {
        let id = FeatureId::parse(feature).expect("id");
        ev(seq, feature, EventKind::RunStarted { run_id: RunId::new(&id, seq), agent: "codex".into(), branch: "b".into(), worktree: "/w".into(), base: "c".into(), purpose: Default::default() })
    }

    fn finished(seq: i64, feature: &str, ok: bool) -> Event {
        let id = FeatureId::parse(feature).expect("id");
        ev(seq, feature, EventKind::RunFinished { run_id: RunId::new(&id, 2), ok, summary: Some("Added the endpoint.".into()), duration_ms: 1, cost_usd: None })
    }

    fn worker(events: &[Event]) -> WorkerView {
        let id = events[0].feature_id.clone();
        let view = FeatureView::project(&id, events).expect("projects");
        worker_view(&view, events)
    }

    #[test]
    fn a_worker_moves_from_queued_to_done_and_back_when_it_asks() {
        let mut events = vec![ev(1, "FEAT-2", EventKind::FeatureCreated { title: "API".into(), description: "API\n\nAdd the redeem endpoint".into() })];
        events.push(ev(2, "FEAT-2", EventKind::WorkerOf { parent: FeatureId::from_number(1) }));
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
            ev(5, "FEAT-2", EventKind::WorkerOf { parent: FeatureId::from_number(1) }),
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
}
