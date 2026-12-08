use crate::event::{Event, EventKind, FileChange};
use crate::ids::{FeatureId, RunId};
use crate::stage::{registry, StageStatus, StageView};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default)]
pub struct ThreadFacts {
    pub spec_approved: bool,
    pub run_running: bool,
    pub last_run_ok: Option<bool>,
    pub files_changed: usize,
    pub agent: Option<String>,
}

impl ThreadFacts {
    pub fn agent_label(&self) -> &str {
        match self.agent.as_deref() {
            Some("codex") => "Codex",
            _ => "Claude Code",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FeatureGroup {
    NeedsYou,
    InProgress,
    Shipped,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunState {
    pub run_id: RunId,
    pub agent: String,
    pub running: bool,
    pub session_id: Option<String>,
    pub branch: String,
    pub worktree: String,
    pub base: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeatureView {
    pub id: FeatureId,
    pub title: String,
    pub spec: String,
    pub spec_approved: bool,
    pub stages: Vec<StageView>,
    pub group: FeatureGroup,
    pub status_line: String,
    pub last_run: Option<RunState>,
    pub files: Vec<FileChange>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
}

impl FeatureView {
    pub fn project(id: &FeatureId, events: &[Event]) -> Option<Self> {
        let mut title = None;
        let mut spec = String::new();
        let mut facts = ThreadFacts::default();
        let mut last_run: Option<RunState> = None;
        let mut files = Vec::new();
        let created_ms = events.first()?.at_ms;
        let updated_ms = events.last()?.at_ms;

        for e in events {
            match &e.kind {
                EventKind::FeatureCreated { title: t, description } => {
                    title = Some(t.clone());
                    spec = description.clone();
                }
                EventKind::SpecEdited { body } => spec = body.clone(),
                EventKind::SpecApproved => facts.spec_approved = true,
                EventKind::RunStarted { run_id, agent, branch, worktree, base } => {
                    facts.run_running = true;
                    facts.agent = Some(agent.clone());
                    last_run = Some(RunState {
                        run_id: run_id.clone(),
                        agent: agent.clone(),
                        running: true,
                        session_id: last_run.as_ref().and_then(|r| r.session_id.clone()),
                        branch: branch.clone(),
                        worktree: worktree.clone(),
                        base: base.clone(),
                    });
                }
                EventKind::AgentSession { session_id, .. } => {
                    if let Some(r) = last_run.as_mut() {
                        r.session_id = Some(session_id.clone());
                    }
                }
                EventKind::RunFinished { ok, .. } => {
                    facts.run_running = false;
                    facts.last_run_ok = Some(*ok);
                    if let Some(r) = last_run.as_mut() {
                        r.running = false;
                    }
                }
                EventKind::FilesChanged { files: f, .. } => {
                    facts.files_changed = f.len();
                    files = f.clone();
                }
                EventKind::MessageSent { .. } | EventKind::AgentText { .. } | EventKind::AgentTool { .. } => {}
            }
        }

        let stages: Vec<StageView> = registry().iter().map(|s| s.view(&facts)).collect();
        let group = if stages.iter().any(|s| s.status.wants_attention()) {
            FeatureGroup::NeedsYou
        } else if stages.last().is_some_and(|s| s.status == StageStatus::Done) {
            FeatureGroup::Shipped
        } else {
            FeatureGroup::InProgress
        };
        let status_line = stages
            .iter()
            .find(|s| !matches!(s.status, StageStatus::Done | StageStatus::Skipped))
            .map(|s| s.note.clone())
            .unwrap_or_default();

        Some(Self {
            id: id.clone(),
            title: title?,
            spec,
            spec_approved: facts.spec_approved,
            stages,
            group,
            status_line,
            last_run,
            files,
            created_ms,
            updated_ms,
        })
    }
}

pub fn title_from_description(description: &str) -> String {
    let first = description.lines().find(|l| !l.trim().is_empty()).unwrap_or("Untitled feature").trim();
    let mut title: String = first.chars().take(60).collect();
    if first.chars().count() > 60 {
        title = format!("{}…", title.trim_end());
    }
    title
}
