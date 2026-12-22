use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which model an agent runs with. Empty fields leave the agent's own default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub effort: Option<String>,
    /// Claude Code's fast mode: quicker output, billed at a higher rate.
    #[serde(default)]
    pub fast: bool,
}

impl ModelChoice {
    pub fn is_default(&self) -> bool {
        self.model.is_none() && self.effort.is_none() && !self.fast
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelOption {
    /// What the agent's CLI takes, e.g. `opus` or `gpt-5-codex`.
    pub id: String,
    pub label: String,
    pub efforts: Vec<String>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub context_window: Option<u64>,
    pub fast: bool,
}

/// The models one agent offers, for the composer's picker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentModels {
    pub agent: String,
    pub models: Vec<ModelOption>,
    /// Effort levels for the agent's default model.
    pub efforts: Vec<String>,
    pub fast: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelsView {
    pub agents: Vec<AgentModels>,
    /// The repository's default per agent.
    pub defaults: BTreeMap<String, ModelChoice>,
}

/// How full the agent's context window was after its latest reply.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContextView {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub used: u64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub window: Option<u64>,
    pub model: Option<String>,
}

/// When the agent's prompt cache was last written or read, and how long it likely lives after that.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PromptCacheView {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub ttl_s: u32,
}

/// Claude's default cache lifetime; one hour when the session asks for it.
pub const PROMPT_CACHE_TTL_S: u32 = 300;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_choice_is_the_agent_default() {
        assert!(ModelChoice::default().is_default());
        assert!(!ModelChoice { fast: true, ..ModelChoice::default() }.is_default());
    }
}
