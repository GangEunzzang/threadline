use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeatureId(String);

impl FeatureId {
    pub fn from_number(n: u32) -> Self {
        Self(format!("FEAT-{n}"))
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let n: u32 = raw.strip_prefix("FEAT-")?.parse().ok()?;
        Some(Self::from_number(n))
    }

    pub fn number(&self) -> u32 {
        self.0.trim_start_matches("FEAT-").parse().unwrap_or(0)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FeatureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunId(String);

impl RunId {
    pub fn new(feature: &FeatureId, seq: i64) -> Self {
        Self(format!("{feature}-run-{seq}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
