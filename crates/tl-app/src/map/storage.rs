use crate::{App, AppError, AppResult};
use tl_core::evidence::MapRun;
use tl_core::storage::{plan_cleanup, CleanupPlan, StorageSettings, StorageView};
use tl_core::t;

impl App {
    pub fn storage(&self) -> StorageView {
        let ports = &self.inner.ports;
        StorageView::of(&ports.runs.all(self.repo()), &ports.runs.disk(self.repo()), self.storage_settings())
    }

    fn storage_settings(&self) -> StorageSettings {
        self.inner.ports.store.storage_settings().unwrap_or_default().clamped()
    }

    pub fn set_storage_settings(&self, settings: StorageSettings) -> AppResult<StorageView> {
        self.inner.ports.store.set_storage_settings(&settings.clamped())?;
        self.clean_storage();
        Ok(self.storage())
    }

    /// Deletes what the repository's storage settings don't keep. Returns what went.
    pub fn clean_storage(&self) -> CleanupPlan {
        let ports = &self.inner.ports;
        let _settling = self.inner.settling.lock();
        let runs = ports.runs.all(self.repo());
        let plan = plan_cleanup(&runs, &ports.runs.disk(self.repo()), &self.storage_settings());
        for (id, name) in &plan.videos {
            ports.runs.remove_file(self.repo(), id, name);
        }
        for run in runs.iter().filter(|r| r.video.is_some() && plan.videos.iter().any(|(id, n)| *id == r.id && Some(n) == r.video.as_ref())) {
            let _ = ports.runs.save(self.repo(), &MapRun { video: None, video_cleared: true, ..run.clone() });
        }
        for id in &plan.runs {
            ports.runs.remove(self.repo(), id);
        }
        plan
    }

    /// Cleans up off the request, for when the daemon opens the repository.
    pub fn clean_storage_soon(&self) {
        let app = self.clone();
        std::thread::spawn(move || {
            app.clean_storage();
        });
    }

    /// Keeps a run, with its recording, out of cleanup; or lets it go again.
    pub fn pin_run(&self, id: &str, pinned: bool) -> AppResult<MapRun> {
        let ports = &self.inner.ports;
        let _settling = self.inner.settling.lock();
        let mut run = ports.runs.all(self.repo()).into_iter().find(|r| r.id == id).ok_or_else(|| AppError::Rejected(t!("That run is gone.", "그 실행 기록은 없어요.")))?;
        run.pinned = pinned;
        ports.runs.save(self.repo(), &run)?;
        Ok(run)
    }
}

/// Brings runs already read up to date with a cleanup that happened since.
pub(crate) fn apply(runs: &mut Vec<MapRun>, plan: &CleanupPlan) {
    runs.retain(|r| !plan.runs.contains(&r.id));
    for r in runs.iter_mut() {
        if r.video.as_ref().is_some_and(|v| plan.videos.iter().any(|(id, n)| *id == r.id && n == v)) {
            r.video = None;
            r.video_cleared = true;
        }
    }
}
