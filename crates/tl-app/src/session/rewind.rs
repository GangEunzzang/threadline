use super::SendOptions;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::session::{fork_point, files_after, rewind_plan, RewindPreview, SessionCommand, SessionPoint, UNDO_WINDOW_MS};
use tl_core::{t, EventKind, FeatureId, FeatureView, RunId, RunPurpose};

pub(crate) struct ForkOrigin {
    pub agent: Option<String>,
    pub source: FeatureId,
    pub seq: i64,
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
                    return Err(AppError::Rejected(t!("{agent} can't compact its chat from Threadline. Use /clear to start fresh.", "{agent}은(는) Threadline에서 대화를 줄일 수 없어요. 새로 시작하려면 /clear를 쓰세요.")));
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
        self.rewind_files(id, seq, chat, files, None)
    }

    pub fn rewind_files(&self, id: &FeatureId, seq: i64, chat: bool, files: bool, paths: Option<Vec<String>>) -> AppResult<FeatureView> {
        if paths.as_ref().is_some_and(|paths| !files || paths.is_empty()) {
            return Err(AppError::Rejected(t!("Select files to restore.", "복원할 파일을 선택해 주세요.")));
        }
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
            let vcs = &self.inner.ports.vcs;
            if let Some(paths) = paths.as_deref() {
                let changes = vcs.snapshot_changes(&worktree, snap)?;
                if paths.iter().any(|path| !changes.iter().any(|change| &change.path == path)) {
                    return Err(AppError::Rejected(t!("The files changed. Open the restore preview again.", "파일이 변경됐어요. 복원 미리보기를 다시 열어 주세요.")));
                }
                if let Err(error) = vcs.restore_snapshot_paths(&worktree, snap, paths) {
                    vcs.restore_snapshot_paths(&worktree, &undo, paths)?;
                    return Err(error.into());
                }
            } else {
                vcs.restore_snapshot(&worktree, snap)?;
            }
            Some(undo)
        } else {
            None
        };
        let session = if chat { plan.session.filter(|p| self.rewinds(p)) } else { feature.session.next.clone() };
        self.record(id, EventKind::Rewound { seq, chat, files, session: session.map(Box::new), before: feature.session.next.clone().map(Box::new), undo, paths })?;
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
        let restore = events.iter().find(|e| e.seq == last.seq).and_then(|e| match &e.kind {
            EventKind::Rewound { undo: Some(snapshot), paths, .. } => Some((snapshot, paths)),
            _ => None,
        });
        let worktree = self.worktree_path(id, &feature);
        if let Some((snap, paths)) = restore {
            if let Some(paths) = paths {
                self.inner.ports.vcs.restore_snapshot_paths(&worktree, snap, paths)?;
            } else {
                self.inner.ports.vcs.restore_snapshot(&worktree, snap)?;
            }
        }
        self.record(id, EventKind::RewindUndone { rewind: last.seq })?;
        if restore.is_some() {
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
        self.record(&into, EventKind::ForkedFrom { source: id.clone(), seq, session: session.map(Box::new), branch: run.branch.clone(), base: run.base.clone(), files, agent: Some(run.agent.clone()) })?;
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
            EventKind::ForkedFrom { source, seq, branch, base, files, agent, .. } => {
                Some(ForkOrigin { agent: agent.clone(), source: source.clone(), seq: *seq, branch: branch.clone(), base: base.clone(), files: files.clone() })
            }
            _ => None,
        }))
    }

    /// What a new session needs to know when it can't pick the conversation up where it left off:
    /// the thread so far, or for a fork without a session, its source's thread up to the forked reply.
    pub(crate) fn recap_before(&self, id: &FeatureId, seq: i64) -> AppResult<Option<String>> {
        let events = self.inner.ports.store.events(id)?;
        if !tl_core::session::needs_recap(&events, seq) {
            return Ok(None);
        }
        let mut before: Vec<tl_core::Event> = Vec::new();
        if let Some(fork) = self.fork_origin(id)?
            && !events.iter().any(|e| e.seq < seq && matches!(e.kind, EventKind::RunStarted { .. }))
        {
            let source = self.inner.ports.store.events(&fork.source)?;
            let run = RunId::new(&fork.source, fork.seq);
            let end = source.iter().find(|e| matches!(&e.kind, EventKind::RunFinished { run_id, .. } if *run_id == run)).map_or(i64::MAX, |e| e.seq);
            before.extend(tl_core::session::kept(&source).into_iter().filter(|e| e.seq <= end));
        }
        before.extend(tl_core::session::kept(&events).into_iter().filter(|e| e.seq < seq));
        Ok(tl_core::handoff::recap_with(&before, &self.adopted_turns(&before)))
    }

    /// The turns a session taken over into this thread had before it came here, read from the agent's own file.
    fn adopted_turns(&self, events: &[tl_core::Event]) -> Vec<tl_core::SessionTurn> {
        let Some((session, turns)) = events.iter().rev().find_map(|e| match &e.kind {
            EventKind::SessionAdopted { session, turns, .. } => Some((session.clone(), *turns)),
            _ => None,
        }) else {
            return Vec::new();
        };
        let Some(transcript) = self.agent_driver(Some(&session.agent)).ok().and_then(|d| d.transcript(&session.id)) else { return Vec::new() };
        let keep = (turns.saturating_sub(transcript.omitted) as usize).min(transcript.turns.len());
        transcript.turns.into_iter().take(keep).collect()
    }

    /// The agent a message goes to when the person didn't pick one: the session's, the last run's, or the one a fork came from.
    pub(crate) fn thread_agent(&self, id: &FeatureId, feature: &FeatureView) -> Option<String> {
        feature
            .session
            .next
            .as_ref()
            .map(|p| p.agent.clone())
            .or_else(|| feature.last_run.as_ref().map(|r| r.agent.clone()))
            .or_else(|| self.fork_origin(id).ok().flatten().and_then(|f| f.agent))
    }

    /// The agent can go back to this point of its session. Without a message to stop at, only a copy left untouched since
    /// (a session taken over from elsewhere) is the same as it was then.
    fn rewinds(&self, point: &SessionPoint) -> bool {
        self.agent_driver(Some(&point.agent)).is_ok_and(|d| d.can_rewind()) && (point.at.is_some() || point.fork)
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
