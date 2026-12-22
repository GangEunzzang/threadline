use crate::{App, AppResult};
use tl_core::browser::GUEST_PROFILE;
use tl_core::BrowserView;

impl App {
    pub fn browser(&self) -> BrowserView {
        self.inner.ports.browser.view(self.repo())
    }

    pub fn add_profile(&self, name: &str) -> AppResult<BrowserView> {
        self.inner.ports.browser.add(self.repo(), name)?;
        Ok(self.browser())
    }

    pub fn rename_profile(&self, profile: &str, name: &str) -> AppResult<BrowserView> {
        self.inner.ports.browser.rename(self.repo(), profile, name)?;
        Ok(self.browser())
    }

    pub fn remove_profile(&self, profile: &str) -> AppResult<BrowserView> {
        self.inner.ports.browser.remove(self.repo(), profile)?;
        Ok(self.browser())
    }

    pub fn clear_profile(&self, profile: &str) -> AppResult<BrowserView> {
        self.inner.ports.browser.clear(self.repo(), profile)?;
        Ok(self.browser())
    }

    pub fn select_profile(&self, profile: &str) -> AppResult<BrowserView> {
        self.inner.ports.browser.select(self.repo(), profile)?;
        Ok(self.browser())
    }

    /// Copies another browser's cookies for a site into a profile. The person agreed before this is called.
    pub fn import_cookies(&self, profile: &str, source: &str, from_profile: Option<&str>, domain: &str) -> AppResult<u32> {
        Ok(self.inner.ports.browser.import(self.repo(), profile, source, from_profile, domain)?)
    }

    /// The cookies of the profile the preview uses now.
    pub fn preview_cookies(&self) -> Vec<tl_core::browser::Cookie> {
        self.inner.ports.browser.cookies(self.repo(), &self.browser().active)
    }

    pub(crate) fn reset_guest(&self) {
        if self.browser().active == GUEST_PROFILE {
            let _ = self.inner.ports.browser.clear(self.repo(), GUEST_PROFILE);
        }
    }

    /// The address that shows `url` with the active profile's cookies; the address itself when it can't be proxied.
    pub(crate) fn through_profile(&self, url: &str) -> String {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return url.to_string();
        }
        let jar = self.inner.ports.browser.jar(self.repo(), &self.browser().active);
        self.inner.ports.processes.picker_with(url, jar).unwrap_or_else(|_| url.to_string())
    }
}
