use tl_core::t;
use crate::{App, AppError, AppResult};
use std::path::Path;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tl_core::housekeeping::{finished_in, runs_in, side_records, side_runs_from, side_runs_stored, Finished, FinishedKind, RunRecord, SideKind, SideRun, WorktreeInfo};
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, PortResult, RunHandle, RunRequest};
use tl_core::{EventKind, FeatureId};

const SIDE_KEY: &str = "side_runs";
/// Side runs this process started that haven't ended. One left open in the store by an earlier process has ended.
static SIDE_LIVE: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static SIDE_WRITE: Mutex<()> = Mutex::new(());
static SIDE_SEQ: AtomicU64 = AtomicU64::new(0);

fn side_live(id: &str) -> bool {
    SIDE_LIVE.lock().is_ok_and(|l| l.as_ref().is_some_and(|l| l.contains(id)))
}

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
            branch: tl_core::commit::branch_name(f.id.as_str(), &f.title, !self.plain_branches()),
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

    pub(crate) fn side_runs(&self) -> Vec<SideRun> {
        side_runs_from(self.inner.ports.store.local(SIDE_KEY).ok().flatten().as_deref())
    }

    fn edit_side_run(&self, id: &str, edit: impl FnOnce(&mut SideRun)) {
        let Ok(_writing) = SIDE_WRITE.lock() else { return };
        let mut runs = self.side_runs();
        if let Some(run) = runs.iter_mut().find(|r| r.id == id) {
            edit(run);
        }
        let _ = self.inner.ports.store.set_local(SIDE_KEY, &side_runs_stored(&runs));
    }

    /// Keeps a run that already ended on the ledger: one the service made outside any repository's own flow, such as trying an agent entry.
    pub fn note_side_run(&self, kind: SideKind, agent: &str, started_ms: i64, duration_ms: u64, ok: bool, cost_usd: Option<f64>) {
        let id = format!("{}#{started_ms}-{}", self.repo().display(), SIDE_SEQ.fetch_add(1, Ordering::Relaxed));
        let run = SideRun { id, kind, auto: false, feature: None, agent: agent.into(), started_ms, duration_ms: Some(duration_ms), cost_usd, ok: Some(ok), model: None, input_tokens: None, cached_input_tokens: None, output_tokens: None, session: None };
        let Ok(_writing) = SIDE_WRITE.lock() else { return };
        let mut runs = self.side_runs();
        runs.push(run);
        let _ = self.inner.ports.store.set_local(SIDE_KEY, &side_runs_stored(&runs));
    }

    /// Starts an agent for something other than a feature's spec, design or build, and keeps the run on the ledger:
    /// what it was for, whether Threadline started it by itself, how long it took and what it cost.
    pub(crate) fn start_side(&self, kind: SideKind, auto: bool, feature: Option<&FeatureId>, driver: &Arc<dyn AgentDriver>, request: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let now = self.inner.ports.clock.now_ms();
        let id = format!("{}#{now}-{}", self.repo().display(), SIDE_SEQ.fetch_add(1, Ordering::Relaxed));
        let run = SideRun { id: id.clone(), kind, auto, feature: feature.cloned(), agent: driver.id().into(), started_ms: now, duration_ms: None, cost_usd: None, ok: None, model: request.model.model.clone(), input_tokens: None, cached_input_tokens: None, output_tokens: None, session: None };
        if let Ok(_writing) = SIDE_WRITE.lock() {
            let mut runs = self.side_runs();
            runs.push(run);
            let _ = self.inner.ports.store.set_local(SIDE_KEY, &side_runs_stored(&runs));
        }
        if let Ok(mut live) = SIDE_LIVE.lock() {
            live.get_or_insert_with(HashSet::new).insert(id.clone());
        }
        let (app, key) = (self.clone(), id.clone());
        let watched: AgentSink = Arc::new(move |event: AgentEvent| {
            match &event {
                AgentEvent::Usage(u) => app.edit_side_run(&key, |r| {
                    r.input_tokens = Some(r.input_tokens.unwrap_or(0) + u.input_tokens);
                    r.cached_input_tokens = Some(r.cached_input_tokens.unwrap_or(0) + u.cached_input_tokens);
                    r.output_tokens = Some(r.output_tokens.unwrap_or(0) + u.output_tokens);
                }),
                AgentEvent::Context { model: Some(m), .. } => app.edit_side_run(&key, |r| r.model = Some(m.clone())),
                AgentEvent::Session(session) => app.edit_side_run(&key, |r| r.session = Some(session.clone())),
                AgentEvent::Finished { ok, duration_ms, cost_usd, .. } => {
                    app.edit_side_run(&key, |r| {
                        r.ok = Some(*ok);
                        r.duration_ms = Some(*duration_ms);
                        r.cost_usd = *cost_usd;
                    });
                    if let Ok(mut live) = SIDE_LIVE.lock()
                        && let Some(live) = live.as_mut()
                    {
                        live.remove(&key);
                    }
                }
                _ => {}
            }
            sink(event);
        });
        let started = driver.start(request, watched);
        if started.is_err() {
            if let Ok(mut live) = SIDE_LIVE.lock()
                && let Some(live) = live.as_mut()
            {
                live.remove(&id);
            }
            if let Ok(_writing) = SIDE_WRITE.lock() {
                let mut runs = self.side_runs();
                runs.retain(|r| r.id != id);
                let _ = self.inner.ports.store.set_local(SIDE_KEY, &side_runs_stored(&runs));
            }
        }
        started
    }

    /// Agent runs in this repository, or of one feature, newest first.
    pub fn runs(&self, only: Option<&FeatureId>, prices: &tl_core::cost::PriceTable) -> AppResult<Vec<RunRecord>> {
        let store = &self.inner.ports.store;
        let mut out = Vec::new();
        for id in store.feature_ids()? {
            if only.is_some_and(|f| f != &id) {
                continue;
            }
            let events = store.events(&id)?;
            let title = match events.first().map(|e| &e.kind) {
                Some(EventKind::FeatureCreated { title, .. }) => title.clone(),
                _ => id.to_string(),
            };
            out.extend(runs_in(&id, &title, &events, self.drafting(&id), prices));
        }
        let side: Vec<SideRun> = self.side_runs().into_iter().filter(|s| only.is_none_or(|f| s.feature.as_ref() == Some(f))).collect();
        out.extend(side_records(&side, |f| self.load(f).ok().map(|v| v.title), side_live, prices));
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
                        end: None,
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
