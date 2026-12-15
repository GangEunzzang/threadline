use crate::{App, AppResult};
use tl_core::review::{areas, asked, ReviewPack};
use tl_core::FeatureId;

impl App {
    /// A finished feature on one page: what was asked, the diff by area, the screens it changed, a replay, checks and the pull request.
    pub fn review_pack(&self, id: &FeatureId) -> AppResult<ReviewPack> {
        let feature = self.load(id)?;
        let map = self.inner.ports.maps.read(self.repo())?;
        let screens = self.feature_screens(id)?;
        let finished = |r: &&tl_core::MapRun| !r.running() && !r.interrupted;
        let runs: Vec<&tl_core::MapRun> = screens.screens.iter().flat_map(|s| s.runs.iter()).filter(finished).collect();
        let newest = |list: Vec<&tl_core::MapRun>| list.into_iter().max_by_key(|r| r.started_ms).cloned();
        let replay = newest(runs.iter().copied().filter(|r| r.video.is_some()).collect()).or_else(|| newest(runs.iter().copied().filter(|r| r.steps.iter().any(|s| s.screenshot.is_some())).collect()));
        Ok(ReviewPack { asked: asked(&feature.spec, &feature.title), areas: areas(&feature.files, map.as_ref()), screens, replay, feature })
    }
}
