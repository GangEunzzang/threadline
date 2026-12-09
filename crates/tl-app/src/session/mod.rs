pub(crate) mod prompt;

use tl_core::t;
use crate::{App, AppError, AppResult};
use std::sync::Arc;
use tl_core::ports::{AgentEvent, RunRequest};
use tl_core::{EventKind, FeatureId, FeatureView, RunId, RunPurpose, StageId, StageStatus, VariantTarget};

pub const DEFAULT_AGENT: &str = "claude_code";

#[derive(Clone, Debug)]
pub struct SendOptions {
    pub agent: Option<String>,
    pub allow_commands: bool,
    pub attachments: Vec<String>,
    /// The design option the message is about; only that option is revised.
    pub target: Option<VariantTarget>,
}

impl Default for SendOptions {
    fn default() -> Self {
        Self { agent: None, allow_commands: true, attachments: Vec::new(), target: None }
    }
}

/// What a design run produces, so its end can be recorded.
#[derive(Clone, Debug)]
pub(crate) enum DesignJob {
    Round { round: u32, dir: String },
    Revision { round: u32, key: String, revision: u32, path: String, live: Option<tl_core::LiveOption> },
}

fn with_attachments(text: &str, files: &[String]) -> String {
    if files.is_empty() {
        return text.to_string();
    }
    let list = files.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
    format!("{text}\n\nAttached files (read them as part of this message):\n{list}")
}

impl App {
    pub fn send_message(&self, id: &FeatureId, text: &str, options: SendOptions) -> AppResult<FeatureView> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::Rejected(t!("Type a message first.", "먼저 메시지를 입력해 주세요.")));
        }
        let feature = self.ready_to_run(id)?;
        if design_open(&feature) {
            if let Some(design) = &feature.design {
                let target = options.target.clone().or_else(|| {
                    let round = design.rounds.iter().rev().find(|r| !r.variants.is_empty())?;
                    let keys: Vec<String> = round.variants.iter().map(|v| v.key.clone()).collect();
                    tl_core::design::aimed_variant(text, &keys).map(|key| VariantTarget { round: round.round, key })
                });
                if let Some(target) = target {
                    return self.revise_design(id, &target, text, options);
                }
                return self.request_design(id, text, options);
            }
            self.record(id, EventKind::DesignSkipped)?;
        }
        let text = &with_attachments(text, &options.attachments);
        let sent = self.record(id, EventKind::MessageSent { text: text.clone() })?;
        let prompt = match &feature.last_run {
            Some(run) if feature.build_started && run.session_id.is_some() => {
                format!("{}{text}{}", prompt::design_update(&feature), prompt::criteria_reminder(&feature))
            }
            _ => prompt::first_run(&feature, text),
        };
        self.launch(id, &feature, sent.seq, prompt, RunPurpose::Build, None, &options)
    }

    pub(crate) fn ready_to_run(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        if !feature.spec_approved {
            return Err(AppError::Rejected(t!("Approve the spec before the agent starts.", "에이전트가 시작하기 전에 스펙을 승인해 주세요.")));
        }
        Ok(feature)
    }

    /// Nothing else is running for this feature; the spec may still be a draft.
    pub(crate) fn idle(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected(t!("Checks are running. Wait for them to finish first.", "점검이 실행 중이에요. 끝날 때까지 기다려 주세요.")));
        }
        if feature.last_run.as_ref().is_some_and(|r| r.running) {
            return Err(AppError::Rejected(t!("The agent is still working. Wait for it or stop it first.", "에이전트가 아직 작업 중이에요. 끝날 때까지 기다리거나 먼저 멈춰 주세요.")));
        }
        Ok(feature)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn launch(
        &self,
        id: &FeatureId,
        feature: &FeatureView,
        seq: i64,
        prompt: String,
        purpose: RunPurpose,
        design_job: Option<DesignJob>,
        options: &SendOptions,
    ) -> AppResult<FeatureView> {
        let configured = self.repo_config().ok().flatten().and_then(|c| c.agent);
        let agent_id = options.agent.as_deref().or(configured.as_deref()).unwrap_or(DEFAULT_AGENT);
        let driver = self
            .inner
            .ports
            .agents
            .iter()
            .find(|a| a.id() == agent_id)
            .cloned()
            .ok_or_else(|| AppError::Rejected(t!("Unknown agent: {agent_id}", "알 수 없는 에이전트예요: {agent_id}")))?;
        let (branch, worktree, base, resume) = self.ensure_worktree(id, feature)?;
        let run_id = RunId::new(id, seq);
        self.record(
            id,
            EventKind::RunStarted {
                run_id: run_id.clone(),
                agent: driver.id().into(),
                branch,
                worktree: worktree.clone(),
                base: base.clone(),
                purpose,
            },
        )?;

        let app = self.clone();
        let feature_id = id.clone();
        let sink_run = run_id.clone();
        let sink_worktree = worktree.clone();
        let last_text = Arc::new(std::sync::Mutex::new(String::new()));
        let sink = Arc::new(move |ev: AgentEvent| {
            let kind = match ev {
                AgentEvent::Session(session_id) => EventKind::AgentSession { run_id: sink_run.clone(), session_id },
                AgentEvent::Text(text) => {
                    if let Ok(mut last) = last_text.lock() {
                        last.push_str(&text);
                        last.push('\n');
                    }
                    EventKind::AgentText { run_id: sink_run.clone(), text }
                }
                AgentEvent::Tool { name, target } => EventKind::AgentTool { run_id: sink_run.clone(), tool: name, target },
                AgentEvent::Finished { ok, summary, duration_ms, cost_usd } => {
                    let said = summary.clone().unwrap_or_else(|| last_text.lock().map(|t| t.clone()).unwrap_or_default());
                    match purpose {
                        RunPurpose::SpecReview => {
                            let questions = tl_core::spec::questions_block(&said).unwrap_or_default();
                            let _ = app.record(&feature_id, EventKind::SpecQuestions { questions });
                        }
                        RunPurpose::Build | RunPurpose::Verify => {
                            if let Some(items) = tl_core::spec::criteria_block(&said) {
                                let _ = app.record(&feature_id, EventKind::CriteriaReport { purpose, items });
                            }
                        }
                        RunPurpose::Design => {}
                    }
                    if let Some(job) = &design_job {
                        app.finish_design(&feature_id, std::path::Path::new(&sink_worktree), job, &said, ok);
                    }
                    app.finish_run(&feature_id, &sink_run, &sink_worktree, &base, ok, summary, duration_ms, cost_usd);
                    return;
                }
            };
            let _ = app.record(&feature_id, kind);
        });
        let read_only = purpose == RunPurpose::SpecReview;
        let extra_dirs = options.attachments.iter().filter_map(|f| std::path::Path::new(f).parent().map(|p| p.to_path_buf())).collect();
        let prompt = if tl_core::i18n::korean() {
            format!("{prompt}\n\n(Write your replies to me in Korean. Keep code, identifiers, file names, commit messages and any JSON blocks in English.)")
        } else {
            prompt
        };
        let request = RunRequest { cwd: worktree.into(), prompt, resume_session: resume, allow_commands: options.allow_commands, read_only, extra_dirs };
        let handle = driver.start(request, sink)?;
        if let Ok(mut runs) = self.inner.runs.lock() {
            runs.insert(id.clone(), handle);
        }
        self.load(id)
    }

    /// Where the feature's folder is, whether or not the agent has run there yet.
    pub(crate) fn worktree_path(&self, id: &FeatureId, feature: &FeatureView) -> std::path::PathBuf {
        feature
            .last_run
            .as_ref()
            .map(|r| std::path::PathBuf::from(&r.worktree))
            .unwrap_or_else(|| self.inner.repo.join(".threadline").join("worktrees").join(id.as_str()))
    }

    pub(crate) fn ensure_worktree_for(&self, id: &FeatureId, feature: &FeatureView) -> AppResult<(String, String, String, Option<String>)> {
        self.ensure_worktree(id, feature)
    }

    fn ensure_worktree(&self, id: &FeatureId, feature: &FeatureView) -> AppResult<(String, String, String, Option<String>)> {
        if let Some(run) = &feature.last_run {
            let path = std::path::Path::new(&run.worktree);
            if !path.exists() {
                self.inner.ports.vcs.restore_worktree(&self.inner.repo, path, &run.branch)?;
                self.prepare_worktree(path);
            }
            return Ok((run.branch.clone(), run.worktree.clone(), run.base.clone(), run.session_id.clone()));
        }
        let branch = format!("thread/{}-{}", id.as_str().to_lowercase(), slug(&feature.title));
        let path = self.inner.repo.join(".threadline").join("worktrees").join(id.as_str());
        let base = self.inner.ports.vcs.head(&self.inner.repo)?;
        if path.exists() {
            return Ok((branch, path.to_string_lossy().into_owned(), base, None));
        }
        self.inner.ports.vcs.create_worktree(&self.inner.repo, &path, &branch, &base)?;
        self.prepare_worktree(&path);
        Ok((branch, path.to_string_lossy().into_owned(), base, None))
    }

    /// Copies the configured untracked files in and runs the setup command, as the team configured.
    fn prepare_worktree(&self, path: &std::path::Path) {
        let Ok(Some(config)) = self.inner.ports.config.read(&self.inner.repo) else { return };
        for file in &config.copy {
            let from = self.inner.repo.join(file);
            let to = path.join(file);
            if from.is_file() {
                if let Some(dir) = to.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::copy(&from, &to);
            }
        }
        if let Some(setup) = config.setup.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let _ = self.inner.ports.checks.run(path, setup);
        }
    }

    pub fn stop_run(&self, id: &FeatureId) -> AppResult<()> {
        if let Some(handle) = self.inner.runs.lock().ok().and_then(|mut r| r.remove(id)) {
            handle.cancel();
            return Ok(());
        }
        // A run started by an earlier daemon has no handle here; close it so the feature isn't stuck as running.
        let feature = self.load(id)?;
        let Some(run) = feature.last_run.as_ref().filter(|r| r.running) else { return Ok(()) };
        if let Some(round) = feature.design.as_ref().and_then(|d| d.rounds.iter().find(|r| r.running)).map(|r| r.round) {
            self.record(id, EventKind::DesignRoundFinished { round, variants: Vec::new() })?;
        }
        self.record(
            id,
            EventKind::RunFinished {
                run_id: run.run_id.clone(),
                ok: false,
                summary: Some(t!("Stopped. The agent was no longer running.", "멈췄어요. 에이전트가 더 이상 실행 중이 아니었어요.")),
                duration_ms: 0,
                cost_usd: None,
            },
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_run(
        &self,
        id: &FeatureId,
        run_id: &RunId,
        worktree: &str,
        base: &str,
        ok: bool,
        summary: Option<String>,
        duration_ms: u64,
        cost_usd: Option<f64>,
    ) {
        if let Ok(mut runs) = self.inner.runs.lock() {
            runs.remove(id);
        }
        if let Ok(files) = self.inner.ports.vcs.changed_files(std::path::Path::new(worktree), base) {
            let _ = self.record(id, EventKind::FilesChanged { run_id: run_id.clone(), files });
        }
        let _ = self.record(id, EventKind::RunFinished { run_id: run_id.clone(), ok, summary, duration_ms, cost_usd });
    }
}

pub(crate) fn design_open(feature: &FeatureView) -> bool {
    feature
        .stages
        .iter()
        .find(|s| s.id == StageId::Design)
        .is_some_and(|s| matches!(s.status, StageStatus::NeedsYou | StageStatus::Failed))
}

pub(crate) fn slug(title: &str) -> String {
    let s: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let joined = s.split('-').filter(|p| !p.is_empty()).take(5).collect::<Vec<_>>().join("-");
    if joined.is_empty() { "feature".into() } else { joined }
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn slugs_are_short_and_ascii() {
        assert_eq!(slug("Add coupons to the cart page now please"), "add-coupons-to-the-cart");
        assert_eq!(slug("쿠폰 적용"), "feature");
    }
}
