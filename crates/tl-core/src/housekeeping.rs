use crate::event::RunPurpose;
use crate::ids::FeatureId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorktreeInfo {
    pub feature: FeatureId,
    pub title: String,
    pub branch: String,
    pub path: String,
    pub exists: bool,
    pub shipped: bool,
    pub running: bool,
    pub kept: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunRecord {
    pub feature: FeatureId,
    pub title: String,
    pub agent: String,
    pub purpose: RunPurpose,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub duration_ms: Option<u64>,
    pub cost_usd: Option<f64>,
    pub ok: Option<bool>,
}
