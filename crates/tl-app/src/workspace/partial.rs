use crate::{App, AppError, AppResult};
use tl_core::setup::{partial_folders, RepoLayout};
use tl_core::{t, EventKind, FeatureId, FeatureView};

impl App {
    /// The repository's tracked folders and whether it's big enough to offer a partial checkout, with the app folder ticked.
    pub fn layout(&self) -> AppResult<RepoLayout> {
        let mut layout = self.inner.ports.vcs.layout(&self.inner.repo)?;
        if let Some(app) = self.repo_config().ok().flatten().and_then(|c| c.app).map(|a| a.trim().trim_matches('/').to_string())
            && layout.folders.iter().any(|f| f.path == app)
        {
            layout.suggested = vec![app];
        }
        Ok(layout)
    }

    /// Checks out only `folders` in the feature's folder: decided before the folder exists, or applied to it now.
    pub fn set_partial_checkout(&self, id: &FeatureId, folders: &[String]) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let layout = self.inner.ports.vcs.layout(&self.inner.repo)?;
        let folders = partial_folders(folders, &layout);
        if let Some(missing) = folders.iter().find(|f| !layout.folders.iter().any(|c| c.path == **f)) {
            return Err(AppError::Rejected(t!("{missing} isn't a folder in this repository.", "{missing}은(는) 이 저장소에 없는 폴더예요.")));
        }
        if folders == feature.partial_checkout {
            return Ok(feature);
        }
        let path = self.worktree_path(id, &feature);
        if path.exists() {
            self.inner.ports.vcs.set_partial(&path, &folders)?;
        }
        self.record(id, EventKind::PartialCheckout { folders })?;
        self.load(id)
    }
}
