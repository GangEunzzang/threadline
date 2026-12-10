use crate::{App, AppError, AppResult};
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
        self.touch(id);
        Ok(self.inner.ports.store.events(id)?)
    }

    /// Pinned features that still exist, in sidebar order.
    pub fn pins(&self) -> AppResult<Vec<FeatureId>> {
        let store = &self.inner.ports.store;
        Ok(tl_core::pins::clean(&store.pins()?, &store.feature_ids()?))
    }

    pub fn prompts(&self) -> AppResult<Vec<tl_core::SavedPrompt>> {
        Ok(self.inner.ports.store.prompts()?)
    }

    pub fn save_prompt(&self, text: &str, name: Option<&str>) -> AppResult<Vec<tl_core::SavedPrompt>> {
        let store = &self.inner.ports.store;
        let saved = store.prompts()?;
        let id = format!("p{}-{}", self.inner.ports.clock.now_ms(), saved.len());
        let list = tl_core::prompts::add(&saved, text, name, id)
            .ok_or_else(|| AppError::Rejected(tl_core::t!("Type the prompt first.", "먼저 프롬프트를 입력해 주세요.")))?;
        store.set_prompts(&list)?;
        Ok(list)
    }

    pub fn remove_prompt(&self, id: &str) -> AppResult<Vec<tl_core::SavedPrompt>> {
        let store = &self.inner.ports.store;
        let list: Vec<_> = store.prompts()?.into_iter().filter(|p| p.id != id).collect();
        store.set_prompts(&list)?;
        Ok(list)
    }

    pub fn set_pins(&self, ids: &[FeatureId]) -> AppResult<Vec<FeatureId>> {
        let store = &self.inner.ports.store;
        let pins = tl_core::pins::clean(ids, &store.feature_ids()?);
        store.set_pins(&pins)?;
        Ok(pins)
    }

    pub(crate) fn next_feature_id(&self) -> AppResult<FeatureId> {
        let max = self.inner.ports.store.feature_ids()?.iter().map(FeatureId::number).max().unwrap_or(0);
        Ok(FeatureId::from_number(max + 1))
    }
}
