use tl_core::t;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::{DesignSetsView, DesignSystemView, FeatureId, FeatureView, PresetInfo, SetChanged, SetFrom, TokenValue};

impl App {
    pub fn design_system(&self) -> DesignSystemView {
        self.inner.ports.systems.read(&self.inner.repo, &self.scan_scope())
    }

    /// One design set in full; the repository's default when none is named.
    pub fn design_set(&self, set: Option<&str>) -> AppResult<DesignSystemView> {
        match set {
            None => Ok(self.design_system()),
            Some(id) => self.inner.ports.systems.read_set(&self.inner.repo, &self.scan_scope(), id).ok_or_else(|| AppError::Rejected(t!("That design set was not found.", "그 디자인 세트를 찾지 못했어요."))),
        }
    }

    /// The repository's design sets, and for a feature the one it designs with.
    pub fn design_sets(&self, feature: Option<&FeatureId>) -> DesignSetsView {
        let mut view = self.inner.ports.systems.sets(&self.inner.repo, &self.scan_scope());
        if let Some(f) = feature.and_then(|id| self.load(id).ok()) {
            view.for_feature = Some(self.design_set_of(&f, &view));
        }
        view
    }

    /// The set a feature designs with: the one picked for it, else the one of the app folder it works in, else the repository's default.
    pub(crate) fn design_set_of(&self, feature: &FeatureView, sets: &DesignSetsView) -> String {
        if let Some(picked) = feature.design_set.as_ref().filter(|p| sets.sets.iter().any(|s| s.id == **p)) {
            return picked.clone();
        }
        let paths: Vec<String> = feature.files.iter().map(|f| f.path.clone()).collect();
        tl_core::design_system::set_for_paths(&sets.sets, &sets.default, &paths)
    }

    pub fn pick_design_set(&self, id: &FeatureId, set: &str) -> AppResult<FeatureView> {
        if !self.design_sets(None).sets.iter().any(|s| s.id == set) {
            return Err(AppError::Rejected(t!("That design set was not found.", "그 디자인 세트를 찾지 못했어요.")));
        }
        self.record(id, tl_core::EventKind::DesignSetPicked { set: set.to_string() })?;
        self.load(id)
    }

    fn set_changed(&self, id: String) -> SetChanged {
        SetChanged { id, sets: self.design_sets(None) }
    }

    pub fn create_design_set(&self, name: &str, from: &SetFrom) -> AppResult<SetChanged> {
        let id = self.inner.ports.systems.create(&self.inner.repo, &self.scan_scope(), name, from)?;
        Ok(self.set_changed(id))
    }

    pub fn rename_design_set(&self, set: &str, name: &str) -> AppResult<SetChanged> {
        self.inner.ports.systems.rename(&self.inner.repo, &self.scan_scope(), set, name)?;
        Ok(self.set_changed(set.to_string()))
    }

    pub fn delete_design_set(&self, set: &str) -> AppResult<SetChanged> {
        self.inner.ports.systems.delete(&self.inner.repo, &self.scan_scope(), set)?;
        let sets = self.design_sets(None);
        Ok(SetChanged { id: sets.default.clone(), sets })
    }

    pub fn default_design_set(&self, set: &str) -> AppResult<SetChanged> {
        self.inner.ports.systems.set_default(&self.inner.repo, &self.scan_scope(), set)?;
        Ok(self.set_changed(set.to_string()))
    }

    pub fn design_set_app(&self, set: &str, app: Option<&str>) -> AppResult<SetChanged> {
        self.inner.ports.systems.set_app(&self.inner.repo, &self.scan_scope(), set, app)?;
        Ok(self.set_changed(set.to_string()))
    }

    pub fn design_set_notes(&self, set: &str, notes: &str) -> AppResult<DesignSystemView> {
        self.inner.ports.systems.set_notes(&self.inner.repo, &self.scan_scope(), set, notes)?;
        self.design_set(Some(set))
    }

    pub fn save_design_set(&self, set: &str, theme: Option<&str>, tokens: &[TokenValue]) -> AppResult<DesignSystemView> {
        self.inner.ports.systems.save_set(&self.inner.repo, &self.scan_scope(), set, theme, tokens)?;
        self.design_set(Some(set))
    }

    pub fn export_design_set(&self, set: &str, file: &str) -> AppResult<()> {
        Ok(self.inner.ports.systems.export(&self.inner.repo, &self.scan_scope(), set, Path::new(file))?)
    }

    pub fn map_design_token(&self, from: &str, to: &str, token: &str, target: Option<&str>) -> AppResult<DesignSetsView> {
        self.inner.ports.systems.map_token(&self.inner.repo, &self.scan_scope(), from, to, token, target)?;
        Ok(self.design_sets(None))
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
            return Err(AppError::Rejected(t!("Fork a system or import tokens first. Threadline doesn't rewrite your own token files.", "먼저 디자인 시스템을 복제하거나 토큰을 가져와 주세요. Threadline은 직접 만든 토큰 파일을 고쳐 쓰지 않아요.")));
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
            return Err(AppError::Rejected(t!("Everything already uses the design system.", "이미 모두 디자인 시스템을 쓰고 있어요.")));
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
