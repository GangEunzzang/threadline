use crate::ports::ProcessView;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ProcessKind {
    Terminal,
    Preview,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PreviewView {
    pub configured: bool,
    pub command: String,
    pub url: String,
    pub ready: bool,
    pub process: Option<ProcessView>,
    /// The same app with the element picker added, when it could be set up.
    pub picker: Option<String>,
    /// The browser profile whose cookies the preview uses.
    pub profile: String,
    /// Stopped while idle to save memory; opening the preview starts it again.
    #[serde(default)]
    pub asleep: bool,
}

