use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use std::path::Path;
use tl_core::housekeeping::{RunRecord, WorktreeInfo};
use tl_core::{EventKind, FeatureId};

impl App {
    pub fn worktrees(&self) -> AppResult<Vec<WorktreeInfo>> {
        Ok(self
            .list_features()?
            .into_iter()
            .filter_map(|f| {
                let run = f.last_run.as_ref()?;
                Some(WorktreeInfo {
                    feature: f.id.clone(),
                    title: f.title.clone(),
                    branch: run.branch.clone(),
                    path: run.worktree.clone(),
                    exists: Path::new(&run.worktree).exists(),
                    shipped: f.shipped.as_ref().is_some_and(|s| !s.stale),
                    running: run.running || f.checks.as_ref().is_some_and(|c| c.running),
                    kept: f.worktree_kept,
                    updated_ms: f.updated_ms,
                })
            })
            .collect())
    }

    pub fn keep_worktree(&self, id: &FeatureId, keep: bool) -> AppResult<()> {
        self.load(id)?;
        self.record(id, EventKind::WorktreeKept { keep })?;
        Ok(())
    }

    /// Removes the feature's folder; its branch and thread stay, and the folder comes back when the agent runs again.
    pub fn remove_worktree(&self, id: &FeatureId) -> AppResult<()> {
        let info = self.worktrees()?.into_iter().find(|w| &w.feature == id).ok_or_else(|| AppError::Rejected("This feature has no folder.".into()))?;
        if info.running {
            return Err(AppError::Rejected("The agent or checks are still running in this folder.".into()));
        }
        if info.kept {
            return Err(AppError::Rejected("This folder is marked to keep. Unmark it first.".into()));
        }
        if info.exists {
            self.inner.ports.vcs.remove_worktree(self.repo(), Path::new(&info.path))?;
        }
        Ok(())
    }

    /// Agent runs in this repository, newest first.
    pub fn runs(&self) -> AppResult<Vec<RunRecord>> {
        let store = &self.inner.ports.store;
        let mut out = Vec::new();
        for id in store.feature_ids()? {
            let events = store.events(&id)?;
            let title = match events.first().map(|e| &e.kind) {
                Some(EventKind::FeatureCreated { title, .. }) => title.clone(),
                _ => id.to_string(),
            };
            let mut open: HashMap<String, usize> = HashMap::new();
            for e in &events {
                match &e.kind {
                    EventKind::RunStarted { run_id, agent, purpose, .. } => {
                        open.insert(run_id.to_string(), out.len());
                        out.push(RunRecord {
                            feature: id.clone(),
                            title: title.clone(),
                            agent: agent.clone(),
                            purpose: *purpose,
                            started_ms: e.at_ms,
                            duration_ms: None,
                            cost_usd: None,
                            ok: None,
                        });
                    }
                    EventKind::RunFinished { run_id, ok, duration_ms, cost_usd, .. } => {
                        if let Some(&i) = open.get(&run_id.to_string()) {
                            out[i].ok = Some(*ok);
                            out[i].duration_ms = Some(*duration_ms);
                            out[i].cost_usd = *cost_usd;
                        }
                    }
                    _ => {}
                }
            }
        }
        out.sort_by_key(|r| std::cmp::Reverse(r.started_ms));
        Ok(out)
    }
}
