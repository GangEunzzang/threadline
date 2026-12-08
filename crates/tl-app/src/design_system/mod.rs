use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::{DesignSystemView, FeatureView, PresetInfo, TokenValue};

impl App {
    pub fn design_system(&self) -> DesignSystemView {
        self.inner.ports.systems.read(&self.inner.repo)
    }

    pub fn design_presets(&self) -> Vec<PresetInfo> {
        self.inner.ports.systems.presets()
    }

    pub fn fork_design_system(&self, preset: &str, name: &str) -> AppResult<DesignSystemView> {
        self.inner.ports.systems.fork(&self.inner.repo, preset, name)?;
        Ok(self.design_system())
    }

    pub fn save_design_tokens(&self, tokens: &[TokenValue]) -> AppResult<DesignSystemView> {
        if !self.design_system().source.managed {
            return Err(AppError::Rejected("Fork a system or import tokens first. Threadline doesn't rewrite your own token files.".into()));
        }
        self.inner.ports.systems.save(&self.inner.repo, tokens)?;
        Ok(self.design_system())
    }

    pub fn import_design_tokens(&self, file: &str) -> AppResult<DesignSystemView> {
        self.inner.ports.systems.import(&self.inner.repo, Path::new(file))?;
        Ok(self.design_system())
    }

    /// Starts a feature that replaces hard-coded values with the system's tokens.
    pub fn fix_off_system(&self) -> AppResult<FeatureView> {
        let view = self.design_system();
        if view.off_system.is_empty() {
            return Err(AppError::Rejected("Everything already uses the design system.".into()));
        }
        let list: Vec<String> = view
            .off_system
            .iter()
            .map(|o| match &o.nearest {
                Some(n) => format!("- {} in {}:{} (closest token: {n})", o.value, o.file, o.line),
                None => format!("- {} in {}:{}", o.value, o.file, o.line),
            })
            .collect();
        let description = format!(
            "Use the design system for {} hard-coded values\n\nReplace these values with the closest design token from {}. If no token fits, say so instead of adding one.\n\n{}",
            view.off_system.len(),
            view.files.join(", "),
            list.join("\n")
        );
        self.create_feature(&description)
    }
}
