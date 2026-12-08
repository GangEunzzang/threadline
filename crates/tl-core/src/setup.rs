use crate::ports::Detection;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Preview {
    pub command: String,
    pub url: String,
}

/// Shared by the team through `threadline/config.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RepoConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<Preview>,
    /// Runs once in each new feature folder, e.g. `npm install`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    /// Untracked files (like `.env`) copied from the repository into each new feature folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copy: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignSources {
    pub tokens: Vec<String>,
    pub components: Option<String>,
    /// UI packages the app's screens are built with, from package.json (e.g. @mui/material, an in-house kit).
    pub libraries: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SetupReport {
    pub name: String,
    pub branch: String,
    pub clean: bool,
    pub configured: bool,
    pub config: RepoConfig,
    pub agents: Vec<Detection>,
    pub design: DesignSources,
    pub github_blocked: Option<String>,
}
