use tl_core::t;
use crate::{App, AppError, AppResult};
use tl_core::map::{health, FeatureMap, MapView, ScreenChange, MapScreenView};

impl App {
    fn map_key(&self, screen: &str) -> String {
        format!("{}#map#{screen}", self.repo().display())
    }

    pub fn feature_map(&self) -> AppResult<MapView> {
        let saved = self.inner.ports.maps.read(self.repo())?;
        let exists = saved.is_some();
        let map = saved.unwrap_or_default();
        let features = self.list_features()?;
        let screens = map
            .areas
            .iter()
            .flat_map(|a| &a.screens)
            .map(|s| {
                let changed_by: Vec<ScreenChange> = features
                    .iter()
                    .filter(|f| f.files.iter().any(|c| s.touches(&c.path)))
                    .map(|f| ScreenChange { feature: f.id.clone(), title: f.title.clone(), shipped: f.shipped.as_ref().is_some_and(|x| !x.stale) })
                    .collect();
                let last_run = self.inner.ports.processes.view(&self.map_key(&s.id));
                let changing = changed_by.iter().any(|c| !c.shipped);
                MapScreenView { id: s.id.clone(), health: health(last_run.as_ref(), changing), changed_by, last_run }
            })
            .collect();
        Ok(MapView { exists, map, screens })
    }

    pub fn draft_map(&self) -> AppResult<FeatureMap> {
        let checks = self.inner.ports.config.read(self.repo())?.and_then(|c| c.checks).or_else(|| self.inner.ports.checks.suggest(self.repo()));
        Ok(self.inner.ports.maps.draft(self.repo(), checks.as_deref(), &self.scan_scope()))
    }

    pub fn save_map(&self, map: &FeatureMap) -> AppResult<MapView> {
        let mut ids = std::collections::HashSet::new();
        for s in map.areas.iter().flat_map(|a| &a.screens) {
            if s.name.trim().is_empty() || s.id.trim().is_empty() {
                return Err(AppError::Rejected(t!("Every screen needs a name and an id.", "모든 화면에 이름과 id가 있어야 해요.")));
            }
            if !ids.insert(s.id.clone()) {
                return Err(AppError::Rejected(t!("Two screens share the id {}.", "두 화면이 같은 id {}를 쓰고 있어요.", s.id)));
            }
        }
        self.inner.ports.maps.write(self.repo(), map)?;
        self.feature_map()
    }

    /// Runs the screen's journey commands from the repository root.
    pub fn run_screen(&self, screen: &str) -> AppResult<MapView> {
        let view = self.feature_map()?;
        let s = view.map.areas.iter().flat_map(|a| &a.screens).find(|s| s.id == screen).ok_or_else(|| AppError::Rejected(t!("No such screen on the map.", "지도에 그런 화면이 없어요.")))?;
        let command = s.command().ok_or_else(|| AppError::Rejected(t!("Give a journey a command first, such as an end-to-end test.", "먼저 사용 흐름에 명령을 정해 주세요. 예: end-to-end 테스트")))?;
        self.inner.ports.processes.start(&self.map_key(screen), self.repo(), &command)?;
        self.feature_map()
    }
}
