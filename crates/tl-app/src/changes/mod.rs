mod commit;
mod review;

use tl_core::t;
use crate::{App, AppError, AppResult};
use std::path::Path;
use std::collections::BTreeMap;
use tl_core::ports::DiffOptions;
use tl_core::{ChangeKind, FeatureId};

impl App {
    pub fn file_diff(&self, id: &FeatureId, path: &str) -> AppResult<String> {
        self.file_diff_with(id, path, DiffOptions::default())
    }

    /// Like `file_diff`, with whitespace left out or the whole file as context.
    pub fn file_diff_with(&self, id: &FeatureId, path: &str, options: DiffOptions) -> AppResult<String> {
        let feature = self.load(id)?;
        let run = feature.last_run.ok_or_else(|| AppError::Rejected(t!("The agent hasn’t changed anything yet.", "에이전트가 아직 아무것도 바꾸지 않았어요.")))?;
        if !feature.files.iter().any(|f| f.path == path) {
            return Err(AppError::Rejected(t!("{path} isn’t one of this feature’s changes.", "{path}은(는) 이 기능에서 바꾼 파일이 아니에요.")));
        }
        Ok(self.inner.ports.vcs.file_diff_with(Path::new(&run.worktree), &run.base, path, options)?)
    }

    /// Added, changed or deleted, for each file the feature changed.
    pub fn change_kinds(&self, id: &FeatureId) -> AppResult<BTreeMap<String, ChangeKind>> {
        let feature = self.load(id)?;
        let Some(run) = feature.last_run else { return Ok(BTreeMap::new()) };
        let dir = Path::new(&run.worktree);
        if !dir.exists() {
            return Ok(BTreeMap::new());
        }
        Ok(self.inner.ports.vcs.change_kinds(dir, &run.base)?.into_iter().collect())
    }
}
