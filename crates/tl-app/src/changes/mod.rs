use tl_core::t;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::FeatureId;

impl App {
    pub fn file_diff(&self, id: &FeatureId, path: &str) -> AppResult<String> {
        let feature = self.load(id)?;
        let run = feature.last_run.ok_or_else(|| AppError::Rejected(t!("The agent hasn’t changed anything yet.", "에이전트가 아직 아무것도 바꾸지 않았어요.")))?;
        if !feature.files.iter().any(|f| f.path == path) {
            return Err(AppError::Rejected(t!("{path} isn’t one of this feature’s changes.", "{path}는 이 기능에서 바꾼 파일이 아니에요.")));
        }
        Ok(self.inner.ports.vcs.file_diff(Path::new(&run.worktree), &run.base, path)?)
    }
}
