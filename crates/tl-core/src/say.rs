use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A sentence as a code and its values, for a client that writes it in its own language (the phone).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Say {
    pub code: String,
    #[cfg_attr(feature = "ts", ts(type = "Record<string, string>"))]
    pub vars: BTreeMap<String, String>,
}

impl Say {
    pub fn new(code: &str) -> Self {
        Self { code: code.to_string(), vars: BTreeMap::new() }
    }

    pub fn with(mut self, key: &str, value: impl ToString) -> Self {
        self.vars.insert(key.to_string(), value.to_string());
        self
    }
}
