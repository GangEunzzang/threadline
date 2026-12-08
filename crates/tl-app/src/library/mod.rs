use crate::{App, AppError, AppResult};
use tl_core::{Capture, ScreenView};

impl App {
    pub fn design_library(&self) -> AppResult<Vec<ScreenView>> {
        Ok(tl_core::library::library(&self.list_features()?))
    }

    pub fn capture_screen(&self, screen: &str, url: &str) -> AppResult<Capture> {
        if !self.design_library()?.iter().any(|s| s.screen == screen) {
            return Err(AppError::Rejected(format!("There is no designed screen called {screen}.")));
        }
        Ok(self.inner.ports.captures.capture(&self.inner.repo, screen, url.trim())?)
    }

    pub fn last_capture(&self, screen: &str) -> Option<Capture> {
        self.inner.ports.captures.last(&self.inner.repo, screen)
    }
}
