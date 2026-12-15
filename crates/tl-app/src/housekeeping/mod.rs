use tl_core::t;
use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use std::path::Path;
use tl_core::housekeeping::{finished_in, Finished, FinishedKind, RunRecord, WorktreeInfo};
use tl_core::{EventKind, FeatureId, RunPurpose};

/// A feature has at most one doc draft at a time, so one key tracks it.
const DOCS_RUN: &str = "docs";

const FINISHED_WINDOW_MS: i64 = 14 * 24 * 3_600_000;
const FINISHED_MAX: usize = 300;

impl App {
    pub fn worktrees(&self) -> AppResult<Vec<WorktreeInfo>> {
        Ok(self
            .list_features()?
            .into_iter()
            .filter_map(|f| {
                let Some(run) = f.last_run.as_ref() else { return self.made_before_a_run(&f) };
                Some(WorktreeInfo {
                    feature: f.id.clone(),
                    title: f.title.clone(),
                    branch: run.branch.clone(),
                    path: run.worktree.clone(),
                    exists: Path::new(&run.worktree).exists(),
                    shipped: f.shipped.as_ref().is_some_and(|s| s.landed()),
                    running: run.running || f.checks.as_ref().is_some_and(|c| c.running),
                    kept: f.worktree_kept,
                    updated_ms: f.updated_ms,
                })
            })
            .collect())
    }

    /// A folder made before the agent's first run, such as for an imported design or Open in.
    fn made_before_a_run(&self, f: &tl_core::FeatureView) -> Option<WorktreeInfo> {
        let path = self.repo().join(".threadline").join("worktrees").join(f.id.as_str());
        path.is_dir().then(|| WorktreeInfo {
            feature: f.id.clone(),
            title: f.title.clone(),
            branch: format!("thread/{}-{}", f.id.as_str().to_lowercase(), crate::session::slug(&f.title)),
            path: path.to_string_lossy().into_owned(),
            exists: true,
            shipped: false,
            running: f.checks.as_ref().is_some_and(|c| c.running),
            kept: f.worktree_kept,
            updated_ms: f.updated_ms,
        })
    }

    pub fn checkout_choices(&self) -> AppResult<Vec<(String, String, bool)>> {
        let vcs = &self.inner.ports.vcs;
        let managed = self.worktrees()?;
        Ok(vcs.checkout_paths(self.repo())?.into_iter().filter_map(|path| {
            if managed.iter().any(|tree| tree.path == path) {
                return None;
            }
            let dir = Path::new(&path);
            let branch = vcs.current_branch(dir).ok()?;
            let dirty = !vcs.work_status(dir).ok()?.is_empty();
            Some((path, branch, dirty))
        }).collect())
    }

    pub fn copy_checkout(&self, path: &str, description: &str) -> AppResult<tl_core::FeatureView> {
        let vcs = &self.inner.ports.vcs;
        if !self.checkout_choices()?.iter().any(|(dir, _, _)| dir == path) {
            return Err(AppError::Rejected(t!("That checkout is no longer available.", "그 작업 폴더를 더 이상 열 수 없어요.")));
        }
        let dir = Path::new(path);
        let commit = vcs.head(dir)?;
        let snapshot = vcs.snapshot(dir)?;
        if vcs.head(dir)? != commit {
            return Err(AppError::Rejected(t!("The checkout changed. Select it again.", "작업 폴더의 브랜치가 바뀌었어요. 다시 선택해 주세요.")));
        }
        let feature = self.create_feature(description)?;
        self.record(&feature.id, EventKind::CheckoutCopied { commit, snapshot })?;
        self.load(&feature.id)
    }

    pub fn keep_worktree(&self, id: &FeatureId, keep: bool) -> AppResult<()> {
        self.load(id)?;
        self.record(id, EventKind::WorktreeKept { keep })?;
        Ok(())
    }

    /// Removes the feature's folder; its branch and thread stay, and the folder comes back when the agent runs again.
    pub fn remove_worktree(&self, id: &FeatureId) -> AppResult<()> {
        let info = self.worktrees()?.into_iter().find(|w| &w.feature == id).ok_or_else(|| AppError::Rejected(t!("This feature has no folder.", "이 기능에는 기능 폴더가 없어요.")))?;
        if info.running {
            return Err(AppError::Rejected(t!("The agent or checks are still running in this folder.", "이 폴더에서 에이전트나 점검이 아직 실행 중이에요.")));
        }
        if info.kept {
            return Err(AppError::Rejected(t!("This folder is marked to keep. Unmark it first.", "보관하도록 표시한 폴더예요. 먼저 표시를 해제해 주세요.")));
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
                    // Accepted doc changes are written by Threadline itself, not an agent.
                    EventKind::RunStarted { agent, .. } if agent == "threadline" => {}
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
                    EventKind::DocsDraftStarted { agent } => {
                        if let Some(i) = open.insert(DOCS_RUN.into(), out.len()) {
                            out[i].ok = Some(false);
                        }
                        out.push(RunRecord {
                            feature: id.clone(),
                            title: title.clone(),
                            agent: agent.clone(),
                            purpose: RunPurpose::Docs,
                            started_ms: e.at_ms,
                            duration_ms: None,
                            cost_usd: None,
                            ok: None,
                        });
                    }
                    EventKind::DocsDrafted { ok, duration_ms, cost_usd, .. } => {
                        if let Some(i) = open.remove(DOCS_RUN) {
                            out[i].ok = Some(*ok);
                            out[i].duration_ms = (*duration_ms > 0).then_some(*duration_ms);
                            out[i].cost_usd = *cost_usd;
                        }
                    }
                    _ => {}
                }
            }
            // A draft that was stopped, or lost to a restart, never records its end.
            if let Some(i) = open.remove(DOCS_RUN).filter(|_| !self.drafting(&id)) {
                out[i].ok = Some(false);
            }
        }
        out.sort_by_key(|r| std::cmp::Reverse(r.started_ms));
        Ok(out)
    }

    /// Work that ended in the last two weeks, newest first: builds, design rounds, checks, pull requests and map runs.
    pub fn finished(&self) -> AppResult<Vec<Finished>> {
        let ports = &self.inner.ports;
        let since = ports.clock.now_ms() - FINISHED_WINDOW_MS;
        let mut out = Vec::new();
        for id in ports.store.feature_ids()? {
            let events = ports.store.events(&id)?;
            if events.last().is_none_or(|e| e.at_ms < since) {
                continue;
            }
            let title = match events.first().map(|e| &e.kind) {
                Some(EventKind::FeatureCreated { title, .. }) => title.clone(),
                _ => id.to_string(),
            };
            out.extend(finished_in(&id, &title, &events).into_iter().filter(|f| f.at_ms >= since));
        }
        if let Some(map) = ports.maps.read(self.repo())? {
            for screen in map.areas.iter().flat_map(|a| &a.screens) {
                for run in ports.runs.list(self.repo(), &screen.id) {
                    let Some(at_ms) = run.finished_ms.filter(|&t| t >= since) else { continue };
                    if run.feature.is_some() || run.interrupted || run.no_journey() {
                        continue;
                    }
                    let passed = run.steps.iter().filter(|s| s.status == tl_core::StepStatus::Pass).count();
                    out.push(Finished {
                        key: format!("map#{}", run.id),
                        kind: FinishedKind::MapRun,
                        feature: None,
                        title: screen.name.clone(),
                        ok: run.passed(),
                        at_ms,
                        url: None,
                        detail: format!("{} · {passed}/{}", screen.name, run.steps.len()),
                    });
                }
            }
        }
        out.sort_by_key(|f| std::cmp::Reverse(f.at_ms));
        out.truncate(FINISHED_MAX);
        Ok(out)
    }
}
