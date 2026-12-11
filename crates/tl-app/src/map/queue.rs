use crate::{App, AppError, AppResult};
use std::time::Duration;
use tl_core::map::Health;
use tl_core::{t, BatchItem, BatchOutcome, FeatureId, QueueView, QueuedRun, RunBatch, RunScope};

const POLL: Duration = Duration::from_millis(300);
const KEEP_FIXED: usize = 20;

/// One queue per repository: screens run one at a time, in the order they were asked for.
#[derive(Default)]
pub(crate) struct Queue {
    view: QueueView,
    working: bool,
    /// Set when the run in `view.current` was cancelled, possibly before its command started.
    stop_current: bool,
    pub(super) prep: Option<super::ready::Prep>,
    /// The person said yes to fixes that ask first when Run all started, so a pause on the way doesn't ask again.
    pub(super) consented: bool,
    /// How often each screen of Run all was run again after the Mac was fixed.
    heals: std::collections::HashMap<String, u32>,
}

impl Queue {
    /// Ends getting ready, keeping what it started on the Mac.
    pub(super) fn retire_prep(&mut self) {
        if let Some(p) = self.prep.take() {
            self.note_fixed(p.view.log);
        }
    }

    pub(super) fn note_fixed(&mut self, notes: Vec<tl_core::ready::ReadyNote>) {
        self.view.fixed.extend(notes);
        let over = self.view.fixed.len().saturating_sub(KEEP_FIXED);
        self.view.fixed.drain(..over);
    }

    fn settle_batch(&mut self, screen: &str, run: Option<String>, outcome: BatchOutcome, now: i64) {
        let Some(b) = self.view.batch.as_mut().filter(|b| b.finished_ms.is_none()) else { return };
        if let Some(item) = b.items.iter_mut().find(|i| i.screen == screen && i.outcome.is_none()) {
            item.run = run.or(item.run.take());
            item.outcome = Some(outcome);
        }
        self.finish_batch_if_done(now);
    }

    fn finish_batch_if_done(&mut self, now: i64) {
        let busy = self.view.current.iter().chain(&self.view.waiting).any(|q| q.batch);
        if let Some(b) = self.view.batch.as_mut().filter(|b| b.finished_ms.is_none())
            && !busy
        {
            for item in b.items.iter_mut().filter(|i| i.outcome.is_none()) {
                item.outcome = Some(BatchOutcome::Stopped);
            }
            b.finished_ms = Some(now);
        }
    }
}

impl App {
    pub fn queue_view(&self) -> QueueView {
        self.inner.queue.lock().map(|q| QueueView { ready: q.prep.as_ref().map(|p| p.view.clone()), ..q.view.clone() }).unwrap_or_default()
    }

    /// Adds runs that aren't already waiting or running, and starts the worker if it is idle.
    pub(crate) fn enqueue(&self, runs: Vec<QueuedRun>) {
        let Ok(mut q) = self.inner.queue.lock() else { return };
        for run in runs {
            let view = &mut q.view;
            match view.waiting.iter_mut().chain(view.current.iter_mut()).find(|r| r.feature == run.feature && r.screen == run.screen) {
                Some(there) => there.batch |= run.batch,
                None => view.waiting.push(run),
            }
        }
        if q.working || q.view.waiting.is_empty() {
            return;
        }
        q.working = true;
        let app = self.clone();
        std::thread::spawn(move || app.work_queue());
    }

    fn work_queue(&self) {
        loop {
            let next = {
                let Ok(mut q) = self.inner.queue.lock() else { return };
                if q.view.waiting.is_empty() {
                    q.view.current = None;
                    q.working = false;
                    let now = self.inner.ports.clock.now_ms();
                    q.finish_batch_if_done(now);
                    return;
                }
                let next = q.view.waiting.remove(0);
                q.view.current = Some(next.clone());
                q.stop_current = false;
                next
            };
            let result = self.run_queued(&next);
            if let Err(e) = &result {
                eprintln!("queued run of {} skipped: {e}", next.screen);
            }
            let in_batch = next.feature.is_none() && (next.batch || self.inner.queue.lock().is_ok_and(|q| q.view.current.as_ref().is_some_and(|c| c.batch)));
            let cancelled = self.current_cancelled();
            let may_heal = in_batch || (!next.auto && self.ready_settings().fix_without_asking);
            let env = match &result {
                Ok(Some((id, BatchOutcome::Failed))) if may_heal && !cancelled => self.env_failure(&next.screen, id),
                _ => None,
            };
            if let Some(why) = &env
                && self.heal(&next, why)
            {
                continue;
            }
            let Ok(mut q) = self.inner.queue.lock() else { return };
            if !in_batch {
                q.heals.remove(&heal_key(&next));
            }
            if in_batch {
                let outcome = match &result {
                    _ if cancelled => BatchOutcome::Stopped,
                    Ok(Some(_)) if env.is_some() => BatchOutcome::Blocked,
                    Ok(Some((_, outcome))) => *outcome,
                    Ok(None) | Err(_) => BatchOutcome::Skipped,
                };
                let run = result.ok().flatten().map(|(id, _)| id);
                let now = self.inner.ports.clock.now_ms();
                q.view.current = None;
                if let Some(item) = q.view.batch.as_mut().and_then(|b| b.items.iter_mut().find(|i| i.screen == next.screen && i.outcome.is_none())) {
                    item.env = env.or(item.env.take());
                }
                q.settle_batch(&next.screen, run, outcome, now);
            }
        }
    }

    /// A run hit something on the Mac: the queue waits here, gets the Mac ready (asking only what the setting doesn't cover), then runs the screen again. False when the screen has been run again enough and counts as blocked.
    fn heal(&self, run: &QueuedRun, why: &str) -> bool {
        if !run.batch {
            let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
            if !self.screen(&map, &run.screen).is_ok_and(|s| self.something_to_fix(&s)) {
                return false;
            }
        }
        let screens = {
            let Ok(mut q) = self.inner.queue.lock() else { return false };
            if !run.batch && q.prep.is_some() {
                return false;
            }
            let tries = q.heals.entry(heal_key(run)).or_insert(0);
            *tries += 1;
            if *tries > super::ready::HEALS {
                return false;
            }
            let tries = *tries;
            if let Some(item) = q.view.batch.as_mut().and_then(|b| b.items.iter_mut().find(|i| i.screen == run.screen && i.outcome.is_none())) {
                item.env = Some(why.to_string());
            }
            q.view.current = None;
            q.view.waiting.insert(0, run.clone());
            let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
            let consented = run.batch && q.consented;
            drop(q);
            let goal = if run.batch {
                tl_core::ready::ReadyGoal::Resume { screen: run.screen.clone(), name: run.name.clone() }
            } else {
                tl_core::ready::ReadyGoal::Again { screen: run.screen.clone(), name: run.name.clone(), feature: run.feature.clone() }
            };
            let id = self.begin_prep(goal, consented);
            // Something that only refused a connection gets a moment before the screen goes again.
            std::thread::sleep(Duration::from_secs(u64::from(tl_core::ready::backoff_s(tries))).min(Duration::from_secs(2)));
            (id, self.screen(&map, &run.screen).map(|s| vec![s]).unwrap_or_default())
        };
        let (id, screens) = screens;
        let ready = self.drive(id, &screens);
        self.end_prep(id);
        match (ready, run.batch) {
            (true, _) => {}
            (false, true) => {
                self.stop_run_all();
            }
            (false, false) => {
                self.cancel_screen_run(run.feature.as_ref(), &run.screen);
            }
        }
        true
    }

    fn current_cancelled(&self) -> bool {
        self.inner.queue.lock().map(|q| q.stop_current).unwrap_or(false)
    }

    /// Takes a screen off the queue, or stops it when it is the one running now. The stopped run is kept as stopped.
    pub fn cancel_screen_run(&self, feature: Option<&FeatureId>, screen: &str) -> QueueView {
        if let Ok(mut q) = self.inner.queue.lock() {
            let removed: Vec<QueuedRun> = q.view.waiting.iter().filter(|r| r.feature.as_ref() == feature && r.screen == screen).cloned().collect();
            q.view.waiting.retain(|r| !(r.feature.as_ref() == feature && r.screen == screen));
            if q.view.current.as_ref().is_some_and(|r| r.feature.as_ref() == feature && r.screen == screen) {
                q.stop_current = true;
            }
            let now = self.inner.ports.clock.now_ms();
            for r in removed.iter().filter(|r| r.batch) {
                q.settle_batch(&r.screen, None, BatchOutcome::Stopped, now);
            }
        }
        self.queue_view()
    }

    /// Runs the run's screen and waits for it; the run's id and how it went (skipped when its journey file is missing), or nothing when it was stopped before starting.
    fn run_queued(&self, q: &QueuedRun) -> AppResult<Option<(String, BatchOutcome)>> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let feature = q.feature.as_ref().map(|f| self.load(f)).transpose()?;
        let theirs = feature.as_ref().and_then(|f| self.feature_copy(&f.id, f)).and_then(|m| self.screen(&m, &q.screen).ok());
        let screen = match theirs {
            Some(s) => s,
            None => self.screen(&map, &q.screen)?,
        };
        if self.current_cancelled() {
            return Ok(None);
        }
        let key = self.map_key(&q.screen, q.feature.as_ref());
        let id = match self.start_run(&screen, feature.as_ref(), q.auto) {
            Ok(id) => id,
            Err(e) => {
                // Already going, started by someone else: its result counts.
                let going = self.settle_runs(&q.screen).into_iter().find(|r| r.running() && r.feature == q.feature).map(|r| r.id);
                going.ok_or(e)?
            }
        };
        loop {
            let running = self.inner.ports.processes.view(&key).is_some_and(|p| p.running) || self.settle_runs(&q.screen).iter().any(|r| r.id == id && r.running());
            if !running {
                break;
            }
            if self.current_cancelled() {
                self.inner.ports.processes.stop(&key);
                break;
            }
            std::thread::sleep(POLL);
        }
        let outcome = match self.settle_runs(&q.screen).iter().find(|r| r.id == id) {
            Some(r) if r.passed() => BatchOutcome::Passed,
            Some(r) if r.no_journey() => BatchOutcome::Skipped,
            _ => BatchOutcome::Failed,
        };
        Ok(Some((id, outcome)))
    }

    /// The screens Run all takes for a scope, or why it can't start.
    pub(super) fn run_all_screens(&self, scope: RunScope) -> AppResult<Vec<tl_core::map::MapScreen>> {
        if self.queue_view().batch.is_some_and(|b| b.finished_ms.is_none()) {
            return Err(AppError::Rejected(t!("Run all is already going. Stop it first.", "이미 전체 실행 중이에요. 먼저 멈춰 주세요.")));
        }
        let view = self.feature_map()?;
        if !view.exists {
            return Err(AppError::Rejected(t!("Draft the map first, on the Map screen.", "먼저 지도 화면에서 지도를 그려 주세요.")));
        }
        let features = self.list_features()?;
        let screens: Vec<_> = view
            .map
            .areas
            .iter()
            .flat_map(|a| &a.screens)
            .filter(|s| s.command().is_some())
            .filter(|s| {
                let v = view.screens.iter().find(|v| v.id == s.id);
                match scope {
                    RunScope::All => true,
                    RunScope::Failing => v.is_some_and(|v| v.health == Health::Failing) && self.settle_runs(&s.id).iter().find(|r| r.feature.is_none()).is_none_or(|r| !r.interrupted),
                    RunScope::Stale if v.is_some_and(|v| !v.out_of_date.is_empty()) => true,
                    RunScope::Stale => match v.and_then(|v| v.latest.as_ref()) {
                        None => true,
                        Some(latest) => features.iter().any(|f| f.updated_ms > latest.started_ms && f.files.iter().any(|c| s.touches(&c.path))),
                    },
                }
            })
            .cloned()
            .collect();
        if screens.is_empty() {
            return Err(AppError::Rejected(match scope {
                RunScope::All => t!("No screen has a journey command to run yet.", "아직 실행할 사용 흐름 명령이 있는 화면이 없어요."),
                RunScope::Failing => t!("No screen is failing.", "실패한 화면이 없어요."),
                RunScope::Stale => t!("Every screen has run since it last changed.", "모든 화면이 마지막 변경 뒤에 실행됐어요."),
            }));
        }
        Ok(screens)
    }

    /// Queues every screen with a journey command, or only the failing or out-of-date ones, to run one after another.
    pub fn run_all(&self, scope: RunScope) -> AppResult<QueueView> {
        let screens = self.run_all_screens(scope)?;
        let now = self.inner.ports.clock.now_ms();
        let items = screens.iter().map(|s| BatchItem { screen: s.id.clone(), name: s.name.clone(), run: None, outcome: None, env: None }).collect();
        let tested = self.tested_code(self.repo());
        if let Ok(mut q) = self.inner.queue.lock() {
            q.view.batch = Some(RunBatch { id: format!("batch-{now}"), scope, started_ms: now, finished_ms: None, stopped: false, items, tested });
            q.consented = false;
            q.heals.clear();
        }
        self.enqueue(screens.into_iter().map(|s| QueuedRun { feature: None, screen: s.id.clone(), name: s.name.clone(), auto: false, batch: true }).collect());
        Ok(self.queue_view())
    }

    /// Stops Run all: the screen running now is stopped and the rest are taken off the queue.
    pub fn stop_run_all(&self) -> QueueView {
        if let Ok(mut q) = self.inner.queue.lock() {
            if let Some(p) = q.prep.as_mut().filter(|p| matches!(p.view.goal, tl_core::ready::ReadyGoal::Resume { .. })) {
                p.cancelled = true;
            }
            q.view.waiting.retain(|r| !r.batch);
            if q.view.current.as_ref().is_some_and(|r| r.batch) {
                q.stop_current = true;
            }
            if let Some(b) = q.view.batch.as_mut().filter(|b| b.finished_ms.is_none()) {
                b.stopped = true;
            }
            let now = self.inner.ports.clock.now_ms();
            q.finish_batch_if_done(now);
        }
        self.queue_view()
    }

    /// Forgets a finished Run all, so its summary goes away.
    pub fn clear_batch(&self) -> QueueView {
        if let Ok(mut q) = self.inner.queue.lock()
            && q.view.batch.as_ref().is_some_and(|b| b.finished_ms.is_some())
        {
            q.view.batch = None;
        }
        self.queue_view()
    }
}

fn heal_key(run: &QueuedRun) -> String {
    format!("{}#{}", run.feature.as_ref().map(FeatureId::as_str).unwrap_or_default(), run.screen)
}
