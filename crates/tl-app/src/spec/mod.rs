use crate::{App, AppError, AppResult};
use tl_core::feature::title_from_description;
use tl_core::{EventKind, FeatureId, FeatureView};

impl App {
    pub fn create_feature(&self, description: &str) -> AppResult<FeatureView> {
        let description = description.trim();
        if description.is_empty() {
            return Err(AppError::Rejected("Describe the feature first.".into()));
        }
        let id = self.next_feature_id()?;
        let title = title_from_description(description);
        self.record(&id, EventKind::FeatureCreated { title: title.clone(), description: description.into() })?;
        self.inner.ports.specs.write(&id, &title, description, false)?;
        self.load(&id)
    }

    pub fn edit_spec(&self, id: &FeatureId, body: &str) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.spec_approved {
            return Err(AppError::Rejected("The spec is approved. Reopen it before editing.".into()));
        }
        self.record(id, EventKind::SpecEdited { body: body.into() })?;
        self.inner.ports.specs.write(id, &feature.title, body, false)?;
        self.load(id)
    }

    pub fn approve_spec(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.spec_approved {
            return Ok(feature);
        }
        if feature.spec.trim().is_empty() {
            return Err(AppError::Rejected("Write the spec before approving it.".into()));
        }
        self.record(id, EventKind::SpecApproved)?;
        self.inner.ports.specs.write(id, &feature.title, &feature.spec, true)?;
        self.load(id)
    }
}
