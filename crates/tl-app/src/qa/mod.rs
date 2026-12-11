use tl_core::t;
use crate::{App, AppError, AppResult};
use std::path::{Path, PathBuf};
use tl_core::{EventKind, FeatureId, FeatureView, RunState};

impl App {
    pub fn suggest_checks(&self, id: &FeatureId) -> AppResult<Option<String>> {
        let feature = self.load(id)?;
        if let Some(checks) = &feature.checks {
            return Ok(Some(checks.command.clone()));
        }
        let config = self.repo_config()?;
        if let Some(command) = config.as_ref().and_then(|c| c.checks.clone()) {
            return Ok(Some(command));
        }
        let mut others = self.list_features()?;
        others.sort_by_key(|f| std::cmp::Reverse(f.updated_ms));
        if let Some(command) = others.into_iter().find_map(|f| f.checks.map(|c| c.command)) {
            return Ok(Some(command));
        }
        let dir = feature.last_run.map(|r| PathBuf::from(r.worktree)).unwrap_or_else(|| self.inner.repo.clone());
        Ok(self.detect_checks(&dir, config.as_ref().and_then(|c| c.app.as_deref())))
    }

    /// The project's test command, also when the app sits in a subfolder such as `mobile`.
    pub(crate) fn detect_checks(&self, dir: &Path, app: Option<&str>) -> Option<String> {
        let checks = &self.inner.ports.checks;
        checks.suggest(dir).or_else(|| {
            let app = app.map(|a| a.trim_matches('/')).filter(|a| !a.is_empty())?;
            checks.suggest(&dir.join(app)).map(|c| format!("cd {app} && {c}"))
        })
    }

    pub fn run_checks(&self, id: &FeatureId, command: &str) -> AppResult<FeatureView> {
        let command = command.trim().to_string();
        if command.is_empty() {
            return Err(AppError::Rejected(t!("Type the command that runs your checks, such as npm test.", "점검을 실행할 명령을 입력해 주세요. 예: npm test")));
        }
        let feature = self.load(id)?;
        let run = idle_run(&feature)?;
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected(t!("Checks are already running.", "점검이 이미 실행 중이에요.")));
        }
        self.record(id, EventKind::ChecksStarted { command: command.clone() })?;
        let app = self.clone();
        let feature_id = id.clone();
        let env = self.run_env(Some(id), Path::new(&run.worktree))?;
        std::thread::spawn(move || {
            let outcome = app.inner.ports.checks.run_with(Path::new(&run.worktree), &command, &env);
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
            return Err(AppError::Rejected(t!("There are no changes to verify yet.", "아직 확인할 변경이 없어요.")));
        }
        self.record(id, EventKind::QaVerified)?;
        self.load(id)
    }
}

pub(crate) fn idle_run(feature: &FeatureView) -> AppResult<RunState> {
    let run = feature
        .last_run
        .clone()
        .ok_or_else(|| AppError::Rejected(t!("Nothing has been built yet. Ask the agent to build it first.", "아직 빌드한 게 없어요. 먼저 에이전트에게 빌드를 맡겨 주세요.")))?;
    if run.running {
        return Err(AppError::Rejected(t!("The agent is still working. Wait for it to finish first.", "에이전트가 아직 작업 중이에요. 끝날 때까지 기다려 주세요.")));
    }
    Ok(run)
}
