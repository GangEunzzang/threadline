use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    Color,
    Size,
    Font,
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Token {
    pub name: String,
    pub value: String,
    pub kind: TokenKind,
    pub uses: u32,
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ComponentInfo {
    pub name: String,
    pub file: String,
    pub uses: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OffSystem {
    pub value: String,
    pub file: String,
    pub line: u32,
    pub nearest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PresetInfo {
    pub id: String,
    pub name: String,
    pub org: String,
    pub license: String,
    pub url: String,
    pub tokens: Vec<TokenValue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TokenValue {
    pub name: String,
    pub value: String,
}

/// Where the tokens agents design with come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SystemSource {
    pub managed: bool,
    pub name: String,
    pub base: Option<PresetInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignSystemView {
    pub source: SystemSource,
    pub files: Vec<String>,
    pub components_dir: Option<String>,
    pub tokens: Vec<Token>,
    pub components: Vec<ComponentInfo>,
    pub off_system: Vec<OffSystem>,
}
