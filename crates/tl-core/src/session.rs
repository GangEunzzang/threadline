use crate::event::{Event, EventKind};
use crate::ids::{FeatureId, RunId};
use serde::{Deserialize, Serialize};

/// Where an agent's conversation goes on from: a saved session, optionally cut back to one of its messages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionPoint {
    pub agent: String,
    pub id: String,
    /// The agent's message to continue after; none continues from the end.
    pub at: Option<String>,
    /// Continue in a copy, so the saved session stays as it was.
    pub fork: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    Agent,
    Shell,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Done,
    Failed,
    Stopped,
}

impl TaskStatus {
    pub fn from_agent(status: &str) -> Self {
        match status {
            "completed" => Self::Done,
            "failed" | "error" => Self::Failed,
            _ => Self::Stopped,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ForkView {
    pub feature: FeatureId,
    /// The message whose run the fork continues after.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RewindView {
    /// The rewind's own event.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub chat: bool,
    pub files: bool,
}

/// A message that started a run, and so a point the chat can go back to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TurnPoint {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    /// The feature folder was saved before the run, so its files can go back too.
    pub files: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionView {
    /// The session the next run continues; none starts a fresh one.
    pub next: Option<SessionPoint>,
    pub turns: Vec<TurnPoint>,
    pub forks: Vec<ForkView>,
    pub forked_from: Option<ForkView>,
    /// The latest rewind, while it can still be undone.
    pub undo: Option<RewindView>,
}

pub const UNDO_WINDOW_MS: i64 = 10 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RewindPreview {
    /// What putting the files back would change; none when they weren't saved before that message.
    pub files: Option<Vec<crate::ports::SnapshotChange>>,
    /// The agent starts a fresh session, because the chat goes back to its start or the agent can't resume part-way.
    pub fresh: bool,
}

/// Event ranges a rewind took out of the chat: `[from, to)` by seq, for rewinds that were not undone.
fn undone(events: &[Event]) -> Vec<i64> {
    events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::RewindUndone { rewind } => Some(rewind),
            _ => None,
        })
        .collect()
}

pub fn hidden(events: &[Event]) -> Vec<(i64, i64)> {
    let undone = undone(events);
    events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Rewound { seq, chat: true, .. } if !undone.contains(&e.seq) => Some((seq, e.seq)),
            _ => None,
        })
        .collect()
}

/// The session `agent` goes on from when it takes the next turn. A thread that switched agents starts the new one fresh,
/// with a handoff, since one agent can't resume another's session.
pub fn resume_for(events: &[Event], agent: &str) -> Option<SessionPoint> {
    point_before(events, i64::MAX).filter(|p| p.agent == agent)
}

/// The thread without what rewinds took out.
pub fn kept(events: &[Event]) -> Vec<Event> {
    visible(events).into_iter().cloned().collect()
}

/// The next run before `before` starts a new session only because a rewind or fork couldn't resume part-way,
/// so it needs the conversation so far told to it.
pub fn needs_recap(events: &[Event], before: i64) -> bool {
    let undone = undone(events);
    let mut lost = false;
    for e in visible(events).into_iter().filter(|e| e.seq < before && !undone.contains(&e.seq)) {
        match &e.kind {
            EventKind::Rewound { chat: true, session, .. } => lost = session.is_none(),
            EventKind::ForkedFrom { session, .. } => lost = session.is_none(),
            EventKind::AgentSession { .. } | EventKind::SessionAdopted { .. } | EventKind::SessionCleared => lost = false,
            _ => {}
        }
    }
    lost
}

fn visible(events: &[Event]) -> Vec<&Event> {
    let ranges = hidden(events);
    events.iter().filter(|e| !ranges.iter().any(|(from, to)| e.seq >= *from && e.seq < *to)).collect()
}

/// The session as it stood just before the event at `before`, following only what is still in the chat.
pub fn point_before(events: &[Event], before: i64) -> Option<SessionPoint> {
    let mut sessions: Vec<(&RunId, &str)> = Vec::new();
    let mut agents: Vec<(&RunId, &str)> = Vec::new();
    let mut point = None;
    let undone = undone(events);
    for e in visible(events).into_iter().filter(|e| e.seq < before && !undone.contains(&e.seq)) {
        match &e.kind {
            EventKind::RunStarted { run_id, agent, .. } => agents.push((run_id, agent)),
            EventKind::AgentSession { run_id, session_id } => {
                sessions.push((run_id, session_id));
                let agent = agents.iter().rev().find(|(r, _)| *r == run_id).map(|(_, a)| a.to_string()).unwrap_or_default();
                point = Some(SessionPoint { agent, id: session_id.clone(), at: None, fork: false });
            }
            EventKind::AgentCheckpoint { run_id, message } => {
                let session = sessions.iter().rev().find(|(r, _)| *r == run_id).map(|(_, s)| s.to_string());
                let agent = agents.iter().rev().find(|(r, _)| *r == run_id).map(|(_, a)| a.to_string()).unwrap_or_default();
                if let Some(id) = session {
                    point = Some(SessionPoint { agent, id, at: Some(message.clone()), fork: true });
                }
            }
            EventKind::SessionCleared => point = None,
            EventKind::ForkedFrom { session, .. } => point = session.as_deref().cloned(),
            EventKind::SessionAdopted { session, .. } => point = Some((**session).clone()),
            EventKind::Rewound { chat: true, session, .. } => point = session.as_deref().cloned(),
            _ => {}
        }
    }
    point
}

/// What going back to before the message at `seq` restores: the session then, and the folder's saved files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewindPlan {
    pub session: Option<SessionPoint>,
    pub snapshot: Option<String>,
}

/// The run a message at `seq` belongs to: the one it started, or the one it was sent into while it worked.
fn turn_run(feature: &FeatureId, shown: &[&Event], seq: i64) -> Option<(RunId, bool)> {
    if !shown.iter().any(|e| e.seq == seq && matches!(e.kind, EventKind::MessageSent { .. })) {
        return None;
    }
    let own = RunId::new(feature, seq);
    if shown.iter().any(|e| matches!(&e.kind, EventKind::RunStarted { run_id, .. } if *run_id == own)) {
        return Some((own, false));
    }
    let running = shown.iter().filter(|e| e.seq < seq).fold(None, |run, e| match &e.kind {
        EventKind::RunStarted { run_id, .. } => Some(run_id.clone()),
        EventKind::RunFinished { run_id, .. } if run.as_ref() == Some(run_id) => None,
        _ => run,
    })?;
    Some((running, true))
}

pub fn rewind_plan(feature: &FeatureId, events: &[Event], seq: i64) -> Option<RewindPlan> {
    let shown = visible(events);
    let (run, mid_run) = turn_run(feature, &shown, seq)?;
    let own = RunId::new(feature, seq);
    let snapshot = events.iter().find_map(|e| match &e.kind {
        EventKind::FilesSnapshot { run_id, commit } if *run_id == own => Some(commit.clone()),
        _ => None,
    });
    // A message sent mid-run was read by the agent after its last message then; that checkpoint is recorded once it was read.
    let read = shown.iter().find(|e| e.seq > seq && matches!(&e.kind, EventKind::AgentCheckpoint { run_id, .. } if *run_id == run)).map(|e| e.seq);
    let session = match read.filter(|_| mid_run) {
        Some(at) => point_before(events, at + 1),
        None => point_before(events, seq),
    };
    Some(RewindPlan { session, snapshot })
}

/// Where a fork made after the run started at `seq` picks up: that run's last message in its session.
pub fn fork_point(feature: &FeatureId, events: &[Event], seq: i64) -> Option<SessionPoint> {
    let run = RunId::new(feature, seq);
    let after = visible(events)
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EventKind::AgentCheckpoint { run_id, .. } | EventKind::RunFinished { run_id, .. } if *run_id == run))
        .map(|e| e.seq)?;
    point_before(events, after + 1)
}

/// The saved files a fork after the run started at `seq` starts from: the next run's snapshot, if there is one.
pub fn files_after(feature: &FeatureId, events: &[Event], seq: i64) -> Option<String> {
    let run = RunId::new(feature, seq);
    let finished = events.iter().find(|e| matches!(&e.kind, EventKind::RunFinished { run_id, .. } if *run_id == run))?.seq;
    events.iter().filter(|e| e.seq > finished).find_map(|e| match &e.kind {
        EventKind::FilesSnapshot { commit, .. } => Some(commit.clone()),
        _ => None,
    })
}

pub fn project(feature: &FeatureId, events: &[Event]) -> SessionView {
    let mut view = SessionView { next: point_before(events, i64::MAX), ..SessionView::default() };
    let shown = visible(events);
    let snapshots: Vec<&RunId> = events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::FilesSnapshot { run_id, .. } => Some(run_id),
            _ => None,
        })
        .collect();
    for e in &shown {
        if let EventKind::MessageSent { .. } = e.kind
            && turn_run(feature, &shown, e.seq).is_some()
        {
            view.turns.push(TurnPoint { seq: e.seq, files: snapshots.contains(&&RunId::new(feature, e.seq)) });
        }
    }
    let mut last_run_at = 0;
    for e in events {
        match &e.kind {
            EventKind::Forked { seq, into } => view.forks.push(ForkView { feature: into.clone(), seq: *seq, at_ms: e.at_ms }),
            EventKind::ForkedFrom { source, seq, .. } => view.forked_from = Some(ForkView { feature: source.clone(), seq: *seq, at_ms: e.at_ms }),
            EventKind::RunStarted { .. } => last_run_at = e.seq,
            EventKind::Rewound { chat, files, .. } => view.undo = Some(RewindView { seq: e.seq, at_ms: e.at_ms, chat: *chat, files: *files }),
            EventKind::RewindUndone { .. } => view.undo = None,
            _ => {}
        }
    }
    if view.undo.as_ref().is_some_and(|u| u.seq < last_run_at) {
        view.undo = None;
    }
    view
}

/// One agent session saved on this machine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionSummary {
    pub agent: String,
    pub id: String,
    pub title: String,
    pub cwd: String,
    /// What started it, as the agent records it: `cli`, `claude-vscode`, `sdk-cli`, `codex_exec`…
    pub origin: String,
    pub branch: Option<String>,
    pub model: Option<String>,
    pub messages: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
    /// Set when a tool started it for its own purposes rather than a person: its first message is that tool's prompt.
    #[serde(default)]
    pub system: Option<crate::system_text::SystemRun>,
}

/// What a saved session says about the work: what the person typed and the files the agent wrote, nothing of the replies.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedSession {
    pub summary: SessionSummary,
    pub prompts: Vec<String>,
    pub files: Vec<String>,
}

const WRITE_TOOLS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

impl SavedSession {
    pub fn from_transcript(t: Transcript) -> Self {
        let prompts = t.turns.iter().filter(|turn| turn.role == TurnRole::User).map(|turn| turn.text.clone()).collect();
        let mut files: Vec<String> = Vec::new();
        for turn in t.turns.iter().filter(|turn| turn.role == TurnRole::Tool) {
            if let Some((tool, target)) = turn.text.split_once(' ')
                && WRITE_TOOLS.contains(&tool)
                && !target.trim().is_empty()
                && !files.iter().any(|f| f == target.trim())
            {
                files.push(target.trim().to_string());
            }
        }
        Self { summary: t.summary, prompts, files }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TurnRole {
    User,
    Agent,
    Tool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionTurn {
    pub role: TurnRole,
    pub text: String,
    /// Set when Threadline built this message: it is shown as a line that says what was asked, never as the person's words.
    #[serde(default)]
    pub sent: Option<crate::system_text::SentPrompt>,
    /// The person's own words inside a message Threadline built around them.
    #[serde(default)]
    pub own: Option<String>,
}

impl SessionTurn {
    /// A turn as the session file holds it; a person's turn is checked for what Threadline wrote around it.
    pub fn new(role: TurnRole, text: String) -> Self {
        let sent = (role == TurnRole::User).then(|| crate::system_text::sent_prompt(&text)).flatten();
        Self { role, text, sent: sent.as_ref().map(|s| s.kind), own: sent.and_then(|s| s.own) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Transcript {
    pub summary: SessionSummary,
    pub turns: Vec<SessionTurn>,
    /// Older turns left out of `turns`.
    pub omitted: u32,
    /// Newer turns left out, when the transcript was opened around an older message.
    #[serde(default)]
    pub later: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionRow {
    pub summary: SessionSummary,
    /// The feature whose chat this session is, when Threadline ran it or it was continued here.
    pub feature: Option<FeatureId>,
    pub feature_title: Option<String>,
    /// Threadline started it, rather than taking it over from somewhere else.
    pub started_here: bool,
    /// The session's agent can continue it here.
    pub resumable: bool,
}

/// Sessions linked to a feature: every session its runs had (true) and every one it took over (false).
pub fn session_ids(events: &[Event]) -> Vec<(String, bool)> {
    events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::AgentSession { session_id, .. } => Some((session_id.clone(), true)),
            EventKind::SessionAdopted { session, .. } => Some((session.id.clone(), false)),
            _ => None,
        })
        .collect()
}

/// A slash command for the agent's session rather than a message to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionCommand {
    Compact(String),
    Clear,
}

pub fn session_command(text: &str) -> Option<SessionCommand> {
    let text = text.trim();
    let (head, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    match head {
        "/compact" => Some(SessionCommand::Compact(rest.trim().to_string())),
        "/clear" if rest.trim().is_empty() => Some(SessionCommand::Clear),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::RunPurpose;

    fn f() -> FeatureId {
        FeatureId::from_number(1)
    }

    struct Log(Vec<Event>);

    impl Log {
        fn push(&mut self, kind: EventKind) -> i64 {
            let seq = self.0.len() as i64 + 1;
            self.0.push(Event { seq, feature_id: f(), at_ms: seq * 1000, v: 1, kind });
            seq
        }

        fn turn(&mut self, text: &str, session: &str, checkpoint: &str, snapshot: bool) -> i64 {
            let seq = self.push(EventKind::MessageSent { text: text.into() });
            let run_id = RunId::new(&f(), seq);
            self.push(EventKind::RunStarted { run_id: run_id.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "/w".into(), base: "c0".into(), purpose: RunPurpose::Build });
            if snapshot {
                self.push(EventKind::FilesSnapshot { run_id: run_id.clone(), commit: format!("snap-{seq}") });
            }
            self.push(EventKind::AgentSession { run_id: run_id.clone(), session_id: session.into() });
            self.push(EventKind::AgentCheckpoint { run_id: run_id.clone(), message: checkpoint.into() });
            self.push(EventKind::RunFinished { run_id, ok: true, summary: None, duration_ms: 1, cost_usd: None, end: None });
            seq
        }
    }

    #[test]
    fn rewinding_the_first_message_starts_fresh_and_later_ones_resume_at_the_turn_before() {
        let mut log = Log(Vec::new());
        let a = log.turn("a", "s1", "m1", true);
        let b = log.turn("b", "s1", "m2", true);
        assert_eq!(rewind_plan(&f(), &log.0, a), Some(RewindPlan { session: None, snapshot: Some(format!("snap-{a}")) }));
        let plan = rewind_plan(&f(), &log.0, b).expect("plan");
        assert_eq!(plan.session, Some(SessionPoint { agent: "claude_code".into(), id: "s1".into(), at: Some("m1".into()), fork: true }));
        assert_eq!(project(&f(), &log.0).turns.len(), 2);
        assert!(rewind_plan(&f(), &log.0, a + 1).is_none(), "only messages that started a run");
    }

    #[test]
    fn a_rewind_hides_what_came_after_and_the_next_rewind_follows_the_kept_chat() {
        let mut log = Log(Vec::new());
        log.turn("a", "s1", "m1", true);
        let b = log.turn("b", "s1", "m2", true);
        let session = rewind_plan(&f(), &log.0, b).expect("plan").session;
        let rewind = log.push(EventKind::Rewound { seq: b, chat: true, files: false, session: session.clone().map(Box::new), before: None, undo: None, paths: None });
        assert_eq!(hidden(&log.0), vec![(b, rewind)]);
        let view = project(&f(), &log.0);
        assert_eq!(view.next, session);
        assert_eq!(view.turns.len(), 1, "the rewound message can't be picked again");
        assert!(view.undo.is_some());
        let c = log.turn("c", "s2", "m3", false);
        assert!(project(&f(), &log.0).undo.is_none(), "a new run ends the undo");
        let plan = rewind_plan(&f(), &log.0, c).expect("plan");
        assert_eq!(plan.session.and_then(|s| s.at), Some("m1".into()), "the hidden turn's checkpoint is skipped");
        assert_eq!(plan.snapshot, None);
    }

    #[test]
    fn undoing_a_rewind_brings_the_chat_back() {
        let mut log = Log(Vec::new());
        log.turn("a", "s1", "m1", true);
        let b = log.turn("b", "s1", "m2", true);
        let rewind = log.push(EventKind::Rewound { seq: b, chat: true, files: true, session: None, before: None, undo: Some("u".into()), paths: None });
        log.push(EventKind::RewindUndone { rewind });
        assert!(hidden(&log.0).is_empty());
        let view = project(&f(), &log.0);
        assert!(view.undo.is_none());
        assert_eq!(view.next.map(|p| p.id), Some("s1".into()));
    }

    #[test]
    fn clearing_starts_fresh_and_forks_pick_up_after_their_run() {
        let mut log = Log(Vec::new());
        let a = log.turn("a", "s1", "m1", true);
        log.turn("b", "s1", "m2", true);
        assert_eq!(fork_point(&f(), &log.0, a).and_then(|p| p.at), Some("m1".into()));
        assert!(files_after(&f(), &log.0, a).is_some_and(|s| s.starts_with("snap-")));
        log.push(EventKind::SessionCleared);
        assert_eq!(project(&f(), &log.0).next, None);
    }

    #[test]
    fn a_message_sent_mid_run_goes_back_to_where_the_agent_read_it() {
        let mut log = Log(Vec::new());
        let a = log.push(EventKind::MessageSent { text: "a".into() });
        let run_id = RunId::new(&f(), a);
        log.push(EventKind::RunStarted { run_id: run_id.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "/w".into(), base: "c0".into(), purpose: RunPurpose::Build });
        log.push(EventKind::AgentSession { run_id: run_id.clone(), session_id: "s1".into() });
        let b = log.push(EventKind::MessageSent { text: "also b".into() });
        log.push(EventKind::FilesSnapshot { run_id: RunId::new(&f(), b), commit: "snap-b".into() });
        log.push(EventKind::AgentCheckpoint { run_id: run_id.clone(), message: "m-before-b".into() });
        log.push(EventKind::AgentCheckpoint { run_id: run_id.clone(), message: "m-end".into() });
        log.push(EventKind::RunFinished { run_id, ok: true, summary: None, duration_ms: 1, cost_usd: None, end: None });
        let plan = rewind_plan(&f(), &log.0, b).expect("a mid-run message is a point to go back to");
        assert_eq!(plan.snapshot.as_deref(), Some("snap-b"));
        assert_eq!(plan.session.and_then(|p| p.at), Some("m-before-b".into()));
        let turns = project(&f(), &log.0).turns;
        assert_eq!(turns, vec![TurnPoint { seq: a, files: false }, TurnPoint { seq: b, files: true }]);
        let idle = log.push(EventKind::MessageSent { text: "/clear".into() });
        assert!(rewind_plan(&f(), &log.0, idle).is_none(), "a message that didn't reach the agent isn't one");
    }

    #[test]
    fn reads_session_commands() {
        assert_eq!(session_command("/compact"), Some(SessionCommand::Compact(String::new())));
        assert_eq!(session_command(" /compact keep the test list "), Some(SessionCommand::Compact("keep the test list".into())));
        assert_eq!(session_command("/clear"), Some(SessionCommand::Clear));
        assert_eq!(session_command("/clear the cache"), None);
        assert_eq!(session_command("please /compact"), None);
    }
}
