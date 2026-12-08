use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::FeatureId;

impl App {
    pub fn file_diff(&self, id: &FeatureId, path: &str) -> AppResult<String> {
        let feature = self.load(id)?;
        let run = feature.last_run.ok_or_else(|| AppError::Rejected("The agent hasn’t changed anything yet.".into()))?;
        if !feature.files.iter().any(|f| f.path == path) {
            return Err(AppError::Rejected(format!("{path} isn’t one of this feature’s changes.")));
        }
        Ok(self.inner.ports.vcs.file_diff(Path::new(&run.worktree), &run.base, path)?)
    }
}
