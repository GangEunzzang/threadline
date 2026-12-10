use tl_core::t;
use crate::{App, AppError, AppResult};
use tl_core::{Capture, ScreenView};

impl App {
    pub fn design_library(&self) -> AppResult<Vec<ScreenView>> {
        Ok(tl_core::library::library(&self.list_features()?))
    }

    pub fn capture_screen(&self, screen: &str, url: &str) -> AppResult<Capture> {
        if !self.design_library()?.iter().any(|s| s.screen == screen) {
            return Err(AppError::Rejected(t!("There is no designed screen called {screen}.", "{screen}이라는 디자인된 화면이 없어요.")));
        }
        self.capture_signed_in(screen, url.trim())
    }

    /// Captures through the active browser profile, so a page that needs a login is captured signed in.
    fn capture_signed_in(&self, screen: &str, url: &str) -> AppResult<Capture> {
        let mut capture = self.inner.ports.captures.capture(&self.inner.repo, screen, &self.through_profile(url))?;
        capture.url = url.to_string();
        Ok(capture)
    }

    /// Captures the running app for this feature's design screen.
    /// A reference shot gets its own name each time; the built screen replaces the last capture of the design screen.
    pub fn capture_feature(&self, id: &tl_core::FeatureId, url: &str, reference: bool) -> AppResult<Capture> {
        let feature = self.load(id)?;
        let design = feature.design.as_ref().map(|d| d.screen.clone());
        let screen = match (reference, design) {
            (true, screen) => format!("{}-ref-{}", screen.unwrap_or_else(|| crate::session::slug(&feature.title)), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())),
            (false, Some(screen)) => screen,
            (false, None) => return Err(AppError::Rejected(t!("This feature has no design to compare with.", "이 기능에는 비교할 디자인이 없어요."))),
        };
        self.capture_signed_in(&screen, url.trim())
    }

    pub fn sign_in_for_captures(&self, url: &str) -> AppResult<()> {
        Ok(self.inner.ports.captures.sign_in(&self.through_profile(url.trim()))?)
    }

    pub fn last_capture(&self, screen: &str) -> Option<Capture> {
        self.inner.ports.captures.last(&self.inner.repo, screen)
    }
}
