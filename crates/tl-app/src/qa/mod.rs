use crate::{App, AppError, AppResult};
use std::path::{Path, PathBuf};
use tl_core::{EventKind, FeatureId, FeatureView, RunState};

impl App {
    pub fn suggest_checks(&self, id: &FeatureId) -> AppResult<Option<String>> {
        let feature = self.load(id)?;
        if let Some(checks) = &feature.checks {
            return Ok(Some(checks.command.clone()));
        }
        if let Some(command) = self.repo_config()?.and_then(|c| c.checks) {
            return Ok(Some(command));
        }
        let dir = feature.last_run.map(|r| PathBuf::from(r.worktree)).unwrap_or_else(|| self.inner.repo.clone());
        Ok(self.inner.ports.checks.suggest(&dir))
    }

    pub fn run_checks(&self, id: &FeatureId, command: &str) -> AppResult<FeatureView> {
        let command = command.trim().to_string();
        if command.is_empty() {
            return Err(AppError::Rejected("Type the command that runs your checks, such as npm test.".into()));
        }
        let feature = self.load(id)?;
        let run = idle_run(&feature)?;
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected("Checks are already running.".into()));
        }
        self.record(id, EventKind::ChecksStarted { command: command.clone() })?;
        let app = self.clone();
        let feature_id = id.clone();
        std::thread::spawn(move || {
            let outcome = app.inner.ports.checks.run(Path::new(&run.worktree), &command);
            let _ = app.record(
                &feature_id,
                EventKind::ChecksFinished { command, ok: outcome.ok, output: outcome.output, duration_ms: outcome.duration_ms },
            );
        });
        self.load(id)
    }

    pub fn verify_qa(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        idle_run(&feature)?;
        if feature.files.is_empty() {
            return Err(AppError::Rejected("There are no changes to verify yet.".into()));
        }
        self.record(id, EventKind::QaVerified)?;
        self.load(id)
    }
}

pub(crate) fn idle_run(feature: &FeatureView) -> AppResult<RunState> {
    let run = feature
        .last_run
        .clone()
        .ok_or_else(|| AppError::Rejected("Nothing has been built yet. Ask the agent to build it first.".into()))?;
    if run.running {
        return Err(AppError::Rejected("The agent is still working. Wait for it to finish first.".into()));
    }
    Ok(run)
}
