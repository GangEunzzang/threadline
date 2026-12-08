use crate::{App, AppResult};
use tl_core::{Event, FeatureId, FeatureView};

impl App {
    pub fn list_features(&self) -> AppResult<Vec<FeatureView>> {
        let store = &self.inner.ports.store;
        let mut out = Vec::new();
        for id in store.feature_ids()? {
            if let Some(view) = FeatureView::project(&id, &store.events(&id)?) {
                out.push(view);
            }
        }
        out.sort_by_key(|f| std::cmp::Reverse(f.updated_ms));
        Ok(out)
    }

    pub fn feature(&self, id: &FeatureId) -> AppResult<FeatureView> {
        self.load(id)
    }

    pub fn thread(&self, id: &FeatureId) -> AppResult<Vec<Event>> {
        Ok(self.inner.ports.store.events(id)?)
    }

    pub(crate) fn next_feature_id(&self) -> AppResult<FeatureId> {
        let max = self.inner.ports.store.feature_ids()?.iter().map(FeatureId::number).max().unwrap_or(0);
        Ok(FeatureId::from_number(max + 1))
    }
}
