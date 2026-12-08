mod prompt;

use crate::{App, AppError, AppResult};
use std::sync::Arc;
use tl_core::ports::{AgentEvent, RunRequest};
use tl_core::{EventKind, FeatureId, FeatureView, RunId};

pub const DEFAULT_AGENT: &str = "claude_code";

#[derive(Clone, Debug)]
pub struct SendOptions {
    pub agent: Option<String>,
    pub allow_commands: bool,
}

impl Default for SendOptions {
    fn default() -> Self {
        Self { agent: None, allow_commands: true }
    }
}

impl App {
    pub fn send_message(&self, id: &FeatureId, text: &str, options: SendOptions) -> AppResult<FeatureView> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::Rejected("Type a message first.".into()));
        }
        let feature = self.load(id)?;
        if !feature.spec_approved {
            return Err(AppError::Rejected("Approve the spec before the agent starts building.".into()));
        }
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected("Checks are running. Wait for them to finish first.".into()));
        }
        if feature.last_run.as_ref().is_some_and(|r| r.running) {
            return Err(AppError::Rejected("The agent is still working. Wait for it or stop it first.".into()));
        }
        let configured = self.repo_config().ok().flatten().and_then(|c| c.agent);
        let agent_id = options.agent.as_deref().or(configured.as_deref()).unwrap_or(DEFAULT_AGENT);
        let driver = self
            .inner
            .ports
            .agents
            .iter()
            .find(|a| a.id() == agent_id)
            .cloned()
            .ok_or_else(|| AppError::Rejected(format!("Unknown agent: {agent_id}")))?;

        let sent = self.record(id, EventKind::MessageSent { text: text.into() })?;
        let (branch, worktree, base, resume) = match &feature.last_run {
            Some(run) => (run.branch.clone(), run.worktree.clone(), run.base.clone(), run.session_id.clone()),
            None => {
                let branch = format!("thread/{}-{}", id.as_str().to_lowercase(), slug(&feature.title));
                let path = self.inner.repo.join(".threadline").join("worktrees").join(id.as_str());
                let base = self.inner.ports.vcs.head(&self.inner.repo)?;
                self.inner.ports.vcs.create_worktree(&self.inner.repo, &path, &branch, &base)?;
                (branch, path.to_string_lossy().into_owned(), base, None)
            }
        };
        let prompt = match resume {
            Some(_) => text.to_string(),
            None => prompt::first_run(&feature, text),
        };
        let run_id = RunId::new(id, sent.seq);
        self.record(
            id,
            EventKind::RunStarted {
                run_id: run_id.clone(),
                agent: driver.id().into(),
                branch,
                worktree: worktree.clone(),
                base: base.clone(),
            },
        )?;

        let app = self.clone();
        let feature_id = id.clone();
        let sink_run = run_id.clone();
        let sink_worktree = worktree.clone();
        let sink = Arc::new(move |ev: AgentEvent| {
            let kind = match ev {
                AgentEvent::Session(session_id) => EventKind::AgentSession { run_id: sink_run.clone(), session_id },
                AgentEvent::Text(text) => EventKind::AgentText { run_id: sink_run.clone(), text },
                AgentEvent::Tool { name, target } => EventKind::AgentTool { run_id: sink_run.clone(), tool: name, target },
                AgentEvent::Finished { ok, summary, duration_ms, cost_usd } => {
                    app.finish_run(&feature_id, &sink_run, &sink_worktree, &base, ok, summary, duration_ms, cost_usd);
                    return;
                }
            };
            let _ = app.record(&feature_id, kind);
        });
        let handle = driver.start(RunRequest { cwd: worktree.into(), prompt, resume_session: resume, allow_commands: options.allow_commands }, sink)?;
        if let Ok(mut runs) = self.inner.runs.lock() {
            runs.insert(id.clone(), handle);
        }
        self.load(id)
    }

    pub fn stop_run(&self, id: &FeatureId) -> AppResult<()> {
        if let Some(handle) = self.inner.runs.lock().ok().and_then(|mut r| r.remove(id)) {
            handle.cancel();
        }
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

fn slug(title: &str) -> String {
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
