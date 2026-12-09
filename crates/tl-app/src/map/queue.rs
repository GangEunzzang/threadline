use crate::{App, AppResult};
use std::time::Duration;
use tl_core::{QueueView, QueuedRun};

const POLL: Duration = Duration::from_millis(300);

/// One queue per repository: screens run one at a time, in the order they were asked for.
#[derive(Default)]
pub(crate) struct Queue {
    view: QueueView,
    working: bool,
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
                next
            };
            if let Err(e) = self.run_queued(&next) {
                eprintln!("queued run of {} skipped: {e}", next.screen);
            }
        }
    }

    fn run_queued(&self, q: &QueuedRun) -> AppResult<()> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let screen = self.screen(&map, &q.screen)?;
        let feature = q.feature.as_ref().map(|f| self.load(f)).transpose()?;
        self.start_run(&screen, feature.as_ref(), q.auto)?;
        let key = self.map_key(&q.screen, q.feature.as_ref());
        while self.inner.ports.processes.view(&key).is_some_and(|p| p.running) {
            std::thread::sleep(POLL);
        }
        self.settle_runs(&q.screen);
        Ok(())
    }
}
