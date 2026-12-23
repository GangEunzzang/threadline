use super::round_dir;
use crate::session::{design_open, SendOptions};
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::design::{edits_message, revision_path, DesignEdit, PinAuthor};
use tl_core::timeline::{timeline_path, Timeline};
use tl_core::{t, EventKind, FeatureId, FeatureView, VariantTarget};

const MAX_EDITS: usize = 200;

fn missing(target: &VariantTarget) -> AppError {
    AppError::Rejected(t!("There is no design {} in round {}.", "{}회차에 디자인 시안 {}이(가) 없어요.", target.key, target.round))
}

impl App {
    /// Saves an option as a person edited it. The first save makes a new revision next to the agent's version; later saves of the same editing pass `revision` and replace it.
    pub fn save_design_edit(&self, id: &FeatureId, target: &VariantTarget, revision: Option<u32>, html: &str, edits: Vec<DesignEdit>, timeline: Option<Timeline>) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let design = feature.design.as_ref().ok_or_else(|| AppError::Rejected(t!("No designs yet.", "아직 디자인 시안이 없어요.")))?;
        let round = design.rounds.iter().find(|r| r.round == target.round).ok_or_else(|| missing(target))?;
        if !round.variants.iter().any(|v| v.key == target.key) {
            return Err(missing(target));
        }
        if round.running || round.revising.as_deref() == Some(target.key.as_str()) {
            return Err(AppError::Rejected(t!("The agent is working on this option. Edit it when the agent is done.", "에이전트가 이 시안을 고치는 중이에요. 끝난 뒤에 편집해 주세요.")));
        }
        if html.trim().is_empty() {
            return Err(AppError::Rejected(t!("The edited design is empty, so it wasn't saved.", "편집한 디자인이 비어 있어서 저장하지 않았어요.")));
        }
        let versions: Vec<_> = round.versions.iter().filter(|v| v.key == target.key).collect();
        let latest = versions.iter().map(|v| v.revision).max().unwrap_or(1);
        let revision = match revision {
            None => latest + 1,
            Some(n) if n == latest && versions.iter().any(|v| v.revision == n && v.by == PinAuthor::Person) => n,
            Some(_) => return Err(AppError::Rejected(t!("This option changed since you opened it. Open the editor again to keep editing.", "편집기를 연 뒤에 이 시안이 바뀌었어요. 편집기를 다시 열어 주세요."))),
        };
        let path = revision_path(&round_dir(&design.screen, target.round), &target.key, revision);
        let (_, worktree, _, _) = self.ensure_worktree_for(id, &feature)?;
        let designs = &self.inner.ports.designs;
        designs.write(Path::new(&worktree), &path, html)?;
        if let Some(timeline) = timeline {
            let _ = designs.write(Path::new(&worktree), &timeline_path(&path), &timeline.bounded().to_json());
        }
        let variant = designs.variant_at(Path::new(&worktree), &path, &target.key).ok_or_else(|| AppError::Rejected(t!("The edited design couldn't be read back after saving.", "저장한 디자인을 다시 읽지 못했어요.")))?;
        let mut edits = edits;
        edits.truncate(MAX_EDITS);
        self.record(id, EventKind::DesignEdited { round: target.round, key: target.key.clone(), revision, variant: Box::new(variant), edits })?;
        self.load(id)
    }

    /// Hand edits of one option that the agent hasn't seen go to it in one message: while design is open the agent keeps them in the option's next version, afterwards the build applies them to the code.
    pub fn send_design_edits(&self, id: &FeatureId, target: &VariantTarget, options: SendOptions) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        let design = feature.design.as_ref().ok_or_else(|| AppError::Rejected(t!("No designs yet.", "아직 디자인 시안이 없어요.")))?;
        let round = design.rounds.iter().find(|r| r.round == target.round).ok_or_else(|| missing(target))?;
        let variant = round.variants.iter().find(|v| v.key == target.key).ok_or_else(|| missing(target))?;
        let unsent: Vec<DesignEdit> = design
            .edits
            .iter()
            .filter(|e| e.round == target.round && e.key == target.key && !e.sent)
            .map(|e| DesignEdit { summary: e.summary.clone(), selector: e.selector.clone(), before: e.before.clone(), after: e.after.clone(), token: e.token.clone() })
            .collect();
        let Some(revision) = design.edits.iter().filter(|e| e.round == target.round && e.key == target.key && !e.sent).map(|e| e.revision).max() else {
            return Err(AppError::Rejected(t!("There are no hand edits to send for this option.", "이 시안에는 보낼 직접 수정이 없어요.")));
        };
        let original = round.versions.iter().filter(|v| v.key == target.key && v.revision < revision && v.by == PinAuthor::Agent).max_by_key(|v| v.revision).map(|v| v.variant.path.clone());
        let open = design_open(&feature);
        let message = edits_message(&target.key, &variant.title, &variant.path, original.as_deref(), &unsent, !open);
        self.send_message(id, &message, SendOptions { target: open.then(|| target.clone()), ..options })?;
        self.record(id, EventKind::DesignEditsSent { round: target.round, key: target.key.clone(), revision })?;
        self.load(id)
    }
}
