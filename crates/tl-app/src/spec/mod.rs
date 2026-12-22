use tl_core::t;
use crate::{App, AppError, AppResult};
use tl_core::feature::title_from_description;
use tl_core::{EventKind, FeatureId, FeatureView};

impl App {
    pub fn create_feature(&self, description: &str) -> AppResult<FeatureView> {
        let description = description.trim();
        if description.is_empty() {
            return Err(AppError::Rejected(t!("Describe the feature first.", "먼저 기능을 설명해 주세요.")));
        }
        let id = self.next_feature_id()?;
        let title = title_from_description(description);
        self.record(&id, EventKind::FeatureCreated { title, description: tl_core::spec::template(description) })?;
        self.load(&id)
    }

    /// `base` is the spec the editor's text was typed over. What was added to the spec since (an answer, a suggestion)
    /// is kept instead of being overwritten by the older text.
    pub fn edit_spec(&self, id: &FeatureId, body: &str, base: Option<&str>) -> AppResult<FeatureView> {
        self.rewrite_spec(id, |feature| {
            if feature.spec_approved {
                return Err(AppError::Rejected(t!("The spec is approved. Reopen it before editing.", "스펙을 승인했어요. 고치려면 먼저 다시 열어 주세요.")));
            }
            Ok(match base {
                Some(base) => tl_core::spec::rebase(base, body, &feature.spec),
                None => body.to_string(),
            })
        })
    }

    pub fn approve_spec(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.spec_approved {
            return Ok(feature);
        }
        if feature.questions.iter().any(|q| q.answer.is_none()) {
            return Err(AppError::Rejected(t!("Answer the agent's questions first. Their answers go into the spec.", "먼저 에이전트의 질문에 답해 주세요. 답은 스펙에 들어가요.")));
        }
        if feature.reviewing {
            return Err(AppError::Rejected(t!("The agent is still reviewing the spec.", "에이전트가 아직 스펙을 검토하고 있어요.")));
        }
        if feature.spec.trim().is_empty() {
            return Err(AppError::Rejected(t!("Write the spec before approving it.", "승인하기 전에 스펙을 써 주세요.")));
        }
        self.record(id, EventKind::SpecApproved)?;
        let approved = self.load(id)?;
        // Nothing to design: a repository with no screens and a spec that names none goes straight to build.
        if crate::session::design_open(&approved) && self.repo_kind() == tl_core::domains::RepoKind::Backend && tl_core::spec::screens(&approved.spec).is_empty() {
            self.record(id, EventKind::DesignSkipped)?;
            return self.load(id);
        }
        Ok(approved)
    }
}
