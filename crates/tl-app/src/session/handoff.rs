use super::SendOptions;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::handoff::{HandoffDraft, NoteInput};
use tl_core::{t, EventKind, FeatureId, FeatureView, ModelChoice};

/// A handoff that goes out once the running agent has stopped or finished its turn.
#[derive(Clone, Debug)]
pub struct PendingHandoff {
    pub from: Option<String>,
    pub to: String,
    pub note: String,
    pub model: Option<ModelChoice>,
}

impl App {
    /// The note another agent (or a fresh session of `to`) would start with; the person edits it before it goes.
    pub fn handoff_draft(&self, id: &FeatureId, to: Option<&str>) -> AppResult<HandoffDraft> {
        let feature = self.load(id)?;
        let from = feature.last_run.as_ref().map(|r| r.agent.clone());
        let driver = self.agent_driver(to.or(from.as_deref()))?;
        let events = self.thread(id)?;
        let commits = match feature.last_run.as_ref() {
            Some(run) => self.inner.ports.vcs.commits_since(Path::new(&run.worktree), &run.base).unwrap_or_default(),
            None => Vec::new(),
        };
        let commits = commits.into_iter().map(|c| (c.id.chars().take(7).collect(), c.subject)).collect();
        let note = tl_core::handoff::note(&NoteInput {
            feature: &feature,
            events: &events,
            from: from.as_deref().map(|a| self.agent_label(a)),
            to: driver.label().to_string(),
            commits,
            link: tl_core::ping::link(&self.repo().to_string_lossy(), id.as_str()),
        });
        Ok(HandoffDraft {
            from,
            to: driver.id().to_string(),
            note,
            running: feature.last_run.as_ref().is_some_and(|r| r.running),
            limited: feature.paused.is_some(),
        })
    }

    /// Starts `agent` (or a fresh session of the same one) in the same folder with `note`. A running agent is stopped
    /// first when `stop`, otherwise the note waits for its turn to end.
    pub fn hand_off(&self, id: &FeatureId, agent: Option<&str>, note: &str, stop: bool, model: Option<ModelChoice>) -> AppResult<FeatureView> {
        let note = note.trim();
        if note.is_empty() {
            return Err(AppError::Rejected(t!("Write the handoff note first.", "먼저 인계 메모를 적어 주세요.")));
        }
        let feature = self.load(id)?;
        if !feature.spec_approved {
            return Err(AppError::Rejected(t!("Approve the spec before the agent starts.", "에이전트가 시작하기 전에 스펙을 승인해 주세요.")));
        }
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected(t!("Checks are running. Wait for them to finish first.", "점검이 실행 중이에요. 끝날 때까지 기다려 주세요.")));
        }
        let from = feature.last_run.as_ref().map(|r| r.agent.clone());
        let driver = self.agent_driver(agent.or(from.as_deref()))?;
        if !driver.detect().installed {
            return Err(AppError::Rejected(t!("{agent} isn’t installed on this Mac.", "이 Mac에 {agent}이(가) 설치돼 있지 않아요.", agent = driver.label())));
        }
        let usage = &self.inner.ports.usage;
        let account = usage.choose(driver.id(), None, None);
        if usage.blocked_until_on(driver.id(), &account).is_some() {
            return Err(AppError::Rejected(t!(
                "{agent} is at its plan limit too. Hand off to another agent, or wait for the limit to reset.",
                "{agent}도 사용 한도에 도달했어요. 다른 에이전트에게 넘기거나 한도가 초기화될 때까지 기다려 주세요.",
                agent = driver.label()
            )));
        }
        let pending = PendingHandoff { from, to: driver.id().to_string(), note: note.to_string(), model };
        if feature.last_run.as_ref().is_some_and(|r| r.running) {
            if let Ok(mut h) = self.inner.handoffs.lock() {
                h.insert(id.clone(), pending);
            }
            if stop {
                self.stop_run(id)?;
            }
            return self.load(id);
        }
        self.deliver_handoff(id, pending, false)?;
        self.load(id)
    }

    pub(crate) fn deliver_handoff(&self, id: &FeatureId, p: PendingHandoff, stopped: bool) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if let Some(paused) = &feature.paused {
            self.record(id, EventKind::PauseEnded { run_id: paused.run_id.clone(), resumed: false })?;
        }
        self.record(id, EventKind::HandedOff { from: p.from, to: p.to.clone(), stopped })?;
        self.send_message(id, &p.note, SendOptions { agent: Some(p.to), model: p.model, fresh: true, handoff: true, ..SendOptions::default() })
    }
}
