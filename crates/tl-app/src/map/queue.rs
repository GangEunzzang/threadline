use crate::{App, AppResult};
use std::time::Duration;
use tl_core::{FeatureId, QueueView, QueuedRun};

const POLL: Duration = Duration::from_millis(300);

/// One queue per repository: screens run one at a time, in the order they were asked for.
#[derive(Default)]
pub(crate) struct Queue {
    view: QueueView,
    working: bool,
    /// Set when the run in `view.current` was cancelled, possibly before its command started.
    stop_current: bool,
}

impl App {
    pub fn queue_view(&self) -> QueueView {
        self.inner.queue.lock().map(|q| q.view.clone()).unwrap_or_default()
    }

    /// Adds runs that aren't already waiting or running, and starts the worker if it is idle.
    pub(crate) fn enqueue(&self, runs: Vec<QueuedRun>) {
        let Ok(mut q) = self.inner.queue.lock() else { return };
        for run in runs {
            if !q.view.has(run.feature.as_ref(), &run.screen) {
                q.view.waiting.push(run);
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
                    return;
                }
                let next = q.view.waiting.remove(0);
                q.view.current = Some(next.clone());
                q.stop_current = false;
                next
            };
            if let Err(e) = self.run_queued(&next) {
                eprintln!("queued run of {} skipped: {e}", next.screen);
            }
        }
    }

    fn current_cancelled(&self) -> bool {
        self.inner.queue.lock().map(|q| q.stop_current).unwrap_or(false)
    }

    /// Takes a screen off the queue, or stops it when it is the one running now. The stopped run is kept as stopped.
    pub fn cancel_screen_run(&self, feature: Option<&FeatureId>, screen: &str) -> QueueView {
        if let Ok(mut q) = self.inner.queue.lock() {
            q.view.waiting.retain(|r| !(r.feature.as_ref() == feature && r.screen == screen));
            if q.view.current.as_ref().is_some_and(|r| r.feature.as_ref() == feature && r.screen == screen) {
                q.stop_current = true;
            }
        }
        self.queue_view()
    }

    fn run_queued(&self, q: &QueuedRun) -> AppResult<()> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let screen = self.screen(&map, &q.screen)?;
        let feature = q.feature.as_ref().map(|f| self.load(f)).transpose()?;
        if self.current_cancelled() {
            return Ok(());
        }
        self.start_run(&screen, feature.as_ref(), q.auto)?;
        let key = self.map_key(&q.screen, q.feature.as_ref());
        while self.inner.ports.processes.view(&key).is_some_and(|p| p.running) {
            if self.current_cancelled() {
                self.inner.ports.processes.stop(&key);
                break;
            }
            std::thread::sleep(POLL);
        }
        self.settle_runs(&q.screen);
        Ok(())
    }
}
