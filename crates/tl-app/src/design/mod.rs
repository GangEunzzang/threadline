mod build;
mod edit;
mod image;
mod live;
mod revise;
use tl_core::t;
pub(crate) use build::DesignBuild;
use crate::session::prompt;
use crate::session::{design_open, slug, DesignJob, SendOptions};
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::{DesignVariant, EventKind, FeatureId, FeatureView, RunPurpose};

pub fn round_dir(screen: &str, round: u32) -> String {
    format!("threadline/designs/{screen}/v{round}")
}

impl App {
    pub fn request_design(&self, id: &FeatureId, brief: &str, options: SendOptions) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        if !design_open(&feature) {
            return Err(AppError::Rejected(t!("Design is closed for this feature. It was approved, skipped, or building has started.", "이 기능은 디자인이 닫혔어요. 승인했거나 건너뛰었거나 빌드를 시작했어요.")));
        }
        let round = feature.design.as_ref().map_or(0, |d| d.rounds.len() as u32) + 1;
        let screen = feature.design.as_ref().map_or_else(|| slug(&feature.title), |d| d.screen.clone());
        let dir = round_dir(&screen, round);
        let previous = feature
            .design
            .as_ref()
            .and_then(|d| d.rounds.iter().rev().find(|r| !r.variants.is_empty()))
            .map(|r| round_dir(&screen, r.round));
        let brief = brief.trim().to_string();
        let sets = self.design_sets(None);
        let set = options.design_set.clone().filter(|s| sets.sets.iter().any(|x| x.id == *s)).unwrap_or_else(|| self.design_set_of(&feature, &sets));
        let sent = self.record(id, EventKind::DesignRequested { round, screen, brief: brief.clone(), set: Some(set.clone()), source: None })?;
        if !brief.is_empty() {
            self.record(id, EventKind::MessageSent { text: brief.clone() })?;
        }
        let mut options = options;
        let (sources, live, drawn_with) = self.design_context(&feature, &mut options, &set);
        let text = prompt::design(&feature, &dir, previous.as_deref(), &brief, &sources, &options.attachments, live, drawn_with.as_ref());
        let job = DesignJob::Round { round, dir };
        self.follow_build(id, &feature, &job);
        self.launch(id, &feature, sent.seq, text, RunPurpose::Design, Some(job), &options).inspect_err(|_| {
            self.drop_build(id);
            let _ = self.record(id, EventKind::DesignRoundFinished { round, variants: Vec::new() });
        })
    }

    pub(crate) fn follow_build(&self, id: &FeatureId, feature: &FeatureView, job: &DesignJob) {
        if let Ok((_, worktree, _, _)) = self.ensure_worktree_for(id, feature) {
            self.begin_build(id, Path::new(&worktree), job);
        }
    }

    /// What the agent reads before it draws: the token files of the design set in use, the rule documents, and the set itself in words.
    pub(crate) fn design_context(&self, feature: &FeatureView, options: &mut SendOptions, set: &str) -> (tl_core::DesignSources, bool, Option<prompt::DrawnWith>) {
        let worktree_hint = feature.last_run.as_ref().map(|r| r.worktree.clone());
        let scope = self.scan_scope();
        let mut sources = self.inner.ports.project.design_sources(worktree_hint.as_deref().map(Path::new).unwrap_or(&self.inner.repo), &scope);
        let sets = self.design_sets(None);
        let drawn_with = sets.sets.iter().find(|s| s.id == set).filter(|s| s.tokens > 0 || sets.sets.len() > 1).map(|info| {
            let files = self.inner.ports.systems.token_files(&self.inner.repo, &scope, set);
            if set != sets.default || !files.is_empty() {
                sources.tokens = files;
            }
            let notes = self.inner.ports.systems.read_set(&self.inner.repo, &scope, set).map(|v| v.notes).unwrap_or_default();
            prompt::DrawnWith { name: info.name.clone(), notes, variables: info.tokens > 0, alone: sets.sets.len() == 1 }
        });
        for token in sources.tokens.iter().filter(|t| Path::new(t).is_absolute()) {
            if !options.attachments.contains(token) {
                options.attachments.push(token.clone());
            }
        }
        let config = self.inner.ports.config.read(&self.inner.repo).ok().flatten().unwrap_or_default();
        let live = config.preview.as_ref().is_some_and(|p| !p.command.trim().is_empty());
        for guide in &config.design_guides {
            let full = match guide.trim().strip_prefix("~/") {
                Some(rest) => std::env::var("HOME").map(|h| format!("{h}/{rest}")).unwrap_or_else(|_| guide.trim().to_string()),
                None => guide.trim().to_string(),
            };
            if !sources.guides.contains(&full) {
                sources.guides.push(full.clone());
            }
            if Path::new(&full).is_absolute() && !options.attachments.contains(&full) {
                options.attachments.push(full);
            }
        }
        (sources, live, drawn_with)
    }

    /// Opens the design step again after it was skipped or approved, even once building has started.
    pub fn reopen_design(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        if design_open(&feature) {
            return Err(AppError::Rejected(tl_core::t!("Design is already open for this feature.", "이 기능의 디자인 단계가 이미 열려 있어요.")));
        }
        self.record(id, EventKind::DesignReopened)?;
        self.load(id)
    }

    /// Adds an image as a design round of its own, so it can be approved like an agent's option.
    pub fn import_design(&self, id: &FeatureId, image: &str) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        if !design_open(&feature) {
            return Err(AppError::Rejected(t!("Design is closed for this feature. It was approved, skipped, or building has started.", "이 기능은 디자인이 닫혔어요. 승인했거나 건너뛰었거나 빌드를 시작했어요.")));
        }
        let round = feature.design.as_ref().map_or(0, |d| d.rounds.len() as u32) + 1;
        let screen = feature.design.as_ref().map_or_else(|| slug(&feature.title), |d| d.screen.clone());
        let dir = round_dir(&screen, round);
        let (_, worktree, _, _) = self.ensure_worktree_for(id, &feature)?;
        let variant = self.inner.ports.designs.import_image(Path::new(&worktree), &dir, "A", Path::new(image))?;
        self.record(id, EventKind::DesignRequested { round, screen, brief: format!("Imported {}", variant.title), set: None, source: None })?;
        self.record(id, EventKind::DesignRoundFinished { round, variants: vec![variant] })?;
        self.load(id)
    }

    pub fn approve_design(&self, id: &FeatureId, round: u32, key: &str) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let found = feature
            .design
            .as_ref()
            .and_then(|d| d.rounds.iter().find(|r| r.round == round))
            .is_some_and(|r| r.variants.iter().any(|v| v.key == key));
        if !found {
            return Err(AppError::Rejected(t!("There is no design {key} in round {round}.", "{round}회차에 디자인 시안 {key}이(가) 없어요.")));
        }
        if !design_open(&feature) {
            return Err(AppError::Rejected(t!("A design is already approved, or building has started.", "이미 승인한 디자인이 있거나 빌드를 시작했어요.")));
        }
        self.record(id, EventKind::DesignApproved { round, key: key.into() })?;
        self.load(id)
    }

    pub fn skip_design(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if design_open(&feature) {
            self.record(id, EventKind::DesignSkipped)?;
        }
        self.load(id)
    }

    /// While a round runs, options show up here as soon as the agent writes them.
    pub fn design_variants(&self, id: &FeatureId, round: u32) -> AppResult<Vec<DesignVariant>> {
        let feature = self.load(id)?;
        let Some(design) = &feature.design else { return Ok(Vec::new()) };
        Ok(self.inner.ports.designs.variants(&self.worktree_path(id, &feature), &round_dir(&design.screen, round)))
    }

    pub fn design_file(&self, id: &FeatureId, path: &str) -> AppResult<String> {
        let feature = self.load(id)?;
        if feature.design.is_none() {
            return Err(AppError::Rejected(t!("No designs yet.", "아직 디자인 시안이 없어요.")));
        }
        if !path.starts_with("threadline/designs/") || path.contains("..") {
            return Err(AppError::Rejected(t!("Only design files can be opened here.", "여기서는 디자인 파일만 열 수 있어요.")));
        }
        Ok(self.inner.ports.designs.read(&self.worktree_path(id, &feature), path)?)
    }
}
