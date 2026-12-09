use super::SendOptions;
use crate::{App, AppError, AppResult};
use tl_core::{t, EventKind, FeatureId, FeatureView};

impl App {
    /// The repository's always-allowed rules plus the ones allowed once for this feature's next run.
    pub(crate) fn allowed_tools(&self, id: &FeatureId) -> Vec<String> {
        let mut rules = self.always_allowed();
        if let Some(once) = self.inner.allowed_once.lock().ok().and_then(|mut m| m.remove(id)) {
            rules.extend(once);
        }
        let mut seen = std::collections::HashSet::new();
        rules.retain(|r| seen.insert(r.clone()));
        rules
    }

    pub fn always_allowed(&self) -> Vec<String> {
        self.repo_config().ok().flatten().map(|c| c.allow_tools).unwrap_or_default()
    }

    /// Lets a refused tool through, once or for every run in this repository, and asks the agent to try again.
    pub fn allow_tool(&self, id: &FeatureId, rule: &str, always: bool, allow_commands: bool) -> AppResult<FeatureView> {
        let rule = rule.trim();
        if rule.is_empty() {
            return Err(AppError::Rejected(t!("There is nothing to allow.", "허용할 항목이 없어요.")));
        }
        let feature = self.load(id)?;
        if always {
            self.remember_tool(rule)?;
        } else if let Ok(mut once) = self.inner.allowed_once.lock() {
            once.entry(id.clone()).or_default().push(rule.to_string());
        }
        self.record(id, EventKind::ToolAllowed { rule: rule.to_string(), always })?;
        let options = SendOptions { agent: feature.last_run.as_ref().map(|r| r.agent.clone()), allow_commands, ..SendOptions::default() };
        let text = t!("I allowed `{rule}`. Try that again.", "`{rule}` 허용했어요. 다시 해 주세요.");
        self.send_message(id, &text, options)
    }

    /// Saves a rule every run in this repository gets, e.g. `mcp__pencil__*` for all of a server's tools.
    pub fn remember_tool(&self, rule: &str) -> AppResult<Vec<String>> {
        let rule = rule.trim();
        if rule.is_empty() {
            return Err(AppError::Rejected(t!("There is nothing to allow.", "허용할 항목이 없어요.")));
        }
        let mut config = self.repo_config()?.unwrap_or_default();
        if !config.allow_tools.iter().any(|r| r == rule) {
            config.allow_tools.push(rule.to_string());
            self.inner.ports.config.write(&self.inner.repo, &config)?;
        }
        Ok(config.allow_tools)
    }

    pub fn forget_tool(&self, rule: &str) -> AppResult<Vec<String>> {
        let mut config = self.repo_config()?.unwrap_or_default();
        config.allow_tools.retain(|r| r != rule);
        self.inner.ports.config.write(&self.inner.repo, &config)?;
        Ok(config.allow_tools)
    }
}
