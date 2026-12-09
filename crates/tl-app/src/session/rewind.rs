use super::SendOptions;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::session::{fork_point, files_after, rewind_plan, RewindPreview, SessionCommand, SessionPoint, UNDO_WINDOW_MS};
use tl_core::{t, EventKind, FeatureId, FeatureView, RunId, RunPurpose};

pub(crate) struct ForkOrigin {
    pub branch: String,
    pub base: String,
    pub files: Option<String>,
}

impl App {
    pub(crate) fn session_command(&self, id: &FeatureId, text: &str, command: SessionCommand, options: SendOptions) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        match command {
            SessionCommand::Clear => {
                if feature.session.next.is_none() {
                    return Err(AppError::Rejected(t!("The agent has nothing to forget yet.", "아직 비울 대화가 없어요.")));
                }
                self.record(id, EventKind::MessageSent { text: text.into() })?;
                self.record(id, EventKind::SessionCleared)?;
                self.load(id)
            }
            SessionCommand::Compact(_) => {
                let point = feature.session.next.clone().ok_or_else(|| AppError::Rejected(t!("There's no chat to compact yet.", "아직 줄일 대화가 없어요.")))?;
                let driver = self.agent_driver(Some(&point.agent))?;
                if !driver.can_rewind() {
                    let agent = driver.label();
                    return Err(AppError::Rejected(t!("{agent} can't compact its chat from Threadline. Use /clear to start fresh.", "{agent}는 Threadline에서 대화를 줄일 수 없어요. 새로 시작하려면 /clear를 쓰세요.")));
                }
                let sent = self.record(id, EventKind::MessageSent { text: text.into() })?;
                let options = SendOptions { agent: Some(point.agent), attachments: Vec::new(), target: None, ..options };
                self.launch(id, &feature, sent.seq, text.into(), RunPurpose::Compact, None, &options)
            }
        }
    }

    /// What going back to before the message at `seq` would do.
    pub fn rewind_preview(&self, id: &FeatureId, seq: i64) -> AppResult<RewindPreview> {
        let feature = self.load(id)?;
        let events = self.inner.ports.store.events(id)?;
        let plan = rewind_plan(id, &events, seq).ok_or_else(not_a_turn)?;
        let worktree = self.worktree_path(id, &feature);
        let files = plan.snapshot.as_ref().and_then(|snap| self.inner.ports.vcs.snapshot_changes(&worktree, snap).ok());
        let fresh = plan.session.as_ref().is_none_or(|p| !self.rewinds(p));
        Ok(RewindPreview { files, fresh })
    }

    pub fn rewind(&self, id: &FeatureId, seq: i64, chat: bool, files: bool) -> AppResult<FeatureView> {
        if !chat && !files {
            return Err(AppError::Rejected(t!("Pick the chat, the files or both.", "대화, 파일 중 하나 이상을 골라 주세요.")));
        }
        let feature = self.idle(id)?;
        let events = self.inner.ports.store.events(id)?;
        let plan = rewind_plan(id, &events, seq).ok_or_else(not_a_turn)?;
        let worktree = self.worktree_path(id, &feature);
        let undo = if files {
            let snap = plan.snapshot.as_deref().ok_or_else(|| {
                AppError::Rejected(t!("The files from before this message weren't saved, so only the chat can go back.", "이 메시지 전의 파일은 저장되지 않아서 대화만 되돌릴 수 있어요."))
            })?;
            let undo = self.inner.ports.vcs.snapshot(&worktree)?;
            self.inner.ports.vcs.restore_snapshot(&worktree, snap)?;
            Some(undo)
        } else {
            None
        };
        let session = if chat { plan.session.filter(|p| self.rewinds(p)) } else { feature.session.next.clone() };
        self.record(id, EventKind::Rewound { seq, chat, files, session: session.map(Box::new), before: feature.session.next.clone().map(Box::new), undo })?;
        if files {
            self.refresh_files(id, &feature, &worktree);
        }
        self.load(id)
    }

    pub fn undo_rewind(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        let last = feature.session.undo.clone().ok_or_else(|| AppError::Rejected(t!("There's no rewind to undo.", "되돌릴 되감기가 없어요.")))?;
        if self.inner.ports.clock.now_ms() - last.at_ms > UNDO_WINDOW_MS {
            return Err(AppError::Rejected(t!("A rewind can be undone for 10 minutes.", "되감기는 10분 안에만 취소할 수 있어요.")));
        }
        let events = self.inner.ports.store.events(id)?;
        let undo = events.iter().find(|e| e.seq == last.seq).and_then(|e| match &e.kind {
            EventKind::Rewound { undo, .. } => undo.clone(),
            _ => None,
        });
        let worktree = self.worktree_path(id, &feature);
        if let Some(snap) = &undo {
            self.inner.ports.vcs.restore_snapshot(&worktree, snap)?;
        }
        self.record(id, EventKind::RewindUndone { rewind: last.seq })?;
        if undo.is_some() {
            self.refresh_files(id, &feature, &worktree);
        }
        self.load(id)
    }

    /// Starts a new feature that carries on from the reply to the message at `seq`, in its own folder and branch.
    pub fn fork(&self, id: &FeatureId, seq: i64) -> AppResult<FeatureView> {
        let source = self.load(id)?;
        let events = self.inner.ports.store.events(id)?;
        let run_id = RunId::new(id, seq);
        let finished = events.iter().any(|e| matches!(&e.kind, EventKind::RunFinished { run_id: r, .. } if *r == run_id));
        let run = source.last_run.as_ref().filter(|_| finished).ok_or_else(|| AppError::Rejected(t!("Fork from a reply that has finished.", "끝난 답장에서 갈라 주세요.")))?;
        let session = fork_point(id, &events, seq).filter(|p| self.rewinds(p));
        let latest = !events.iter().any(|e| e.seq > seq && matches!(e.kind, EventKind::RunStarted { .. }));
        let worktree = Path::new(&run.worktree);
        let files = match files_after(id, &events, seq) {
            Some(snap) => Some(snap),
            None if latest && worktree.exists() => Some(self.inner.ports.vcs.snapshot(worktree)?),
            None => None,
        };
        let into = self.next_feature_id()?;
        let n = source.session.forks.len() + 1;
        let title = t!("{} · fork {n}", "{} · 포크 {n}", source.title);
        self.record(&into, EventKind::FeatureCreated { title, description: source.spec.clone() })?;
        if source.spec_approved {
            self.record(&into, EventKind::SpecApproved)?;
        }
        if source.build_started {
            self.record(&into, EventKind::DesignSkipped)?;
        }
        self.record(&into, EventKind::ForkedFrom { source: id.clone(), seq, session: session.map(Box::new), branch: run.branch.clone(), base: run.base.clone(), files })?;
        self.record(id, EventKind::Forked { seq, into: into.clone() })?;
        self.load(&into)
    }

    /// Stops one subagent or background command and lets the run go on.
    pub fn stop_task(&self, id: &FeatureId, task: &str) -> AppResult<()> {
        let events = self.inner.ports.store.events(id)?;
        let handle = events
            .iter()
            .find_map(|e| match &e.kind {
                EventKind::TaskStarted { task: t, handle, .. } if t == task => Some(handle.clone()),
                _ => None,
            })
            .ok_or_else(|| AppError::Rejected(t!("That helper was not found.", "그 도우미를 찾지 못했어요.")))?;
        let runs = self.inner.runs.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let run = runs.get(id).ok_or_else(|| AppError::Rejected(t!("The agent isn't running.", "에이전트가 실행 중이 아니에요.")))?;
        Ok(run.stop_task(&handle)?)
    }

    pub(crate) fn fork_origin(&self, id: &FeatureId) -> AppResult<Option<ForkOrigin>> {
        Ok(self.inner.ports.store.events(id)?.iter().find_map(|e| match &e.kind {
            EventKind::ForkedFrom { branch, base, files, .. } => Some(ForkOrigin { branch: branch.clone(), base: base.clone(), files: files.clone() }),
            _ => None,
        }))
    }

    fn rewinds(&self, point: &SessionPoint) -> bool {
        point.at.is_none() || self.agent_driver(Some(&point.agent)).is_ok_and(|d| d.can_rewind())
    }

    fn refresh_files(&self, id: &FeatureId, feature: &FeatureView, worktree: &Path) {
        if let Some(run) = &feature.last_run
            && let Ok(files) = self.inner.ports.vcs.changed_files(worktree, &run.base)
        {
            let _ = self.record(id, EventKind::FilesChanged { run_id: run.run_id.clone(), files });
        }
    }
}

fn not_a_turn() -> AppError {
    AppError::Rejected(t!("The chat can only go back to a message that started the agent.", "에이전트를 시작한 메시지로만 되돌릴 수 있어요."))
}
