use crate::{App, AppError, AppResult};
use tl_core::t;
use tl_core::{EventKind, FeatureId, FeatureView, ModelChoice, ModelsView};

/// More files than this and the list is cut; the mention search still finds most paths by name.
const FILE_LIMIT: usize = 20_000;

impl App {
    /// The model for a run: what was asked for, else what this feature last ran with, else the repository default.
    pub(crate) fn model_for(&self, agent: &str, feature: &FeatureView, requested: Option<&ModelChoice>) -> ModelChoice {
        requested
            .cloned()
            .or_else(|| feature.last_run.as_ref().filter(|r| r.agent == agent).and_then(|r| r.model.clone()))
            .or_else(|| self.repo_config().ok().flatten().and_then(|c| c.models.get(agent).cloned()))
            .unwrap_or_default()
    }

    pub fn models(&self) -> AppResult<ModelsView> {
        let defaults = self.repo_config()?.map(|c| c.models).unwrap_or_default();
        Ok(ModelsView { agents: self.inner.ports.agents.iter().map(|a| a.models()).collect(), defaults })
    }

    /// Sets the model new chats in this repository start with; the agent's own default clears it.
    pub fn set_default_model(&self, agent: &str, choice: &ModelChoice) -> AppResult<ModelsView> {
        if !self.inner.ports.agents.iter().any(|a| a.id() == agent) {
            return Err(AppError::Rejected(t!("Unknown agent: {agent}", "알 수 없는 에이전트예요: {agent}")));
        }
        let mut config = self.repo_config()?.unwrap_or_default();
        if choice.is_default() {
            config.models.remove(agent);
        } else {
            config.models.insert(agent.to_string(), choice.clone());
        }
        self.inner.ports.config.write(&self.inner.repo, &config)?;
        self.models()
    }

    pub fn edit_queued(&self, id: &FeatureId, seq: i64, text: &str) -> AppResult<FeatureView> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::Rejected(t!("Type a message first.", "먼저 메시지를 입력해 주세요.")));
        }
        let _turn = self.inner.turns.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let feature = self.load(id)?;
        if !feature.queued.iter().any(|q| q.seq == seq) {
            return Err(AppError::Rejected(t!("That message already went to the agent.", "이미 에이전트에게 보낸 메시지예요.")));
        }
        self.record(id, EventKind::MessageQueueEdited { seq, text: text.to_string() })?;
        self.load(id)
    }

    pub fn reorder_queued(&self, id: &FeatureId, seqs: &[i64]) -> AppResult<FeatureView> {
        let _turn = self.inner.turns.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let feature = self.load(id)?;
        let mut asked = seqs.to_vec();
        let mut waiting: Vec<i64> = feature.queued.iter().map(|q| q.seq).collect();
        asked.sort_unstable();
        waiting.sort_unstable();
        if asked != waiting {
            return Err(AppError::Rejected(t!("The queue changed. Try again.", "대기열이 바뀌었어요. 다시 해 주세요.")));
        }
        self.record(id, EventKind::MessageQueueReordered { seqs: seqs.to_vec() })?;
        self.load(id)
    }

    /// Files the agent can read in the feature's folder, or in the repository before the folder exists.
    pub fn feature_files(&self, id: &FeatureId) -> AppResult<Vec<String>> {
        let feature = self.load(id)?;
        let dir = Some(self.worktree_path(id, &feature)).filter(|p| p.exists()).unwrap_or_else(|| self.inner.repo.clone());
        let mut files = self.inner.ports.vcs.list_files(&dir)?;
        files.truncate(FILE_LIMIT);
        Ok(files)
    }

    /// Saves an image pasted into the composer where the agent can read it, and returns its path.
    pub fn save_paste(&self, id: &FeatureId, png_base64: &str) -> AppResult<String> {
        self.load(id)?;
        let dir = self.inner.repo.join(".threadline").join("attachments").join(id.as_str());
        let out = dir.join(format!("paste-{}.png", self.inner.ports.clock.now_ms()));
        self.inner.ports.captures.write_png(&out, png_base64)?;
        Ok(out.to_string_lossy().into_owned())
    }
}
