use serde::{Deserialize, Serialize};

pub const MANIFEST: &str = "threadline-plugin.json";
const MAX_NODES: usize = 200;
const MAX_TEXT: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum PluginPermission {
    /// Read the feature list and one feature at a time.
    #[serde(rename = "features.read")]
    FeaturesRead,
    /// Read agent runs: who ran, how long, what it cost.
    #[serde(rename = "runs.read")]
    RunsRead,
    /// Show a panel in the sidebar.
    #[serde(rename = "panel")]
    Panel,
    /// Add commands to the command palette.
    #[serde(rename = "commands")]
    Commands,
}

impl PluginPermission {
    /// The daemon methods this permission opens.
    fn methods(self) -> &'static [&'static str] {
        match self {
            Self::FeaturesRead => &["repo.recent", "features.list", "feature.get"],
            Self::RunsRead => &["repo.recent", "runs.list"],
            Self::Panel => &["plugin.panel"],
            Self::Commands => &[],
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::FeaturesRead => crate::t!("Read features", "기능 읽기"),
            Self::RunsRead => crate::t!("Read agent runs", "에이전트 실행 기록 읽기"),
            Self::Panel => crate::t!("Show a sidebar panel", "사이드바 패널 표시"),
            Self::Commands => crate::t!("Add ⌘K commands", "⌘K 명령 추가"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginCommand {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginPanelDecl {
    pub title: String,
}

/// `threadline-plugin.json` at the root of a plugin's folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    /// The program to start, run in the plugin's folder; e.g. `node`.
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<PluginPermission>,
    #[serde(default)]
    pub commands: Vec<PluginCommand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub panel: Option<PluginPanelDecl>,
}

impl PluginManifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        let m: Self = serde_json::from_str(text).map_err(|e| crate::t!("{MANIFEST} can’t be read: {e}", "{MANIFEST}을(를) 읽지 못했어요: {e}"))?;
        m.check()?;
        Ok(m)
    }

    fn check(&self) -> Result<(), String> {
        let id_ok = !self.id.is_empty() && self.id.len() <= 64 && self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            return Err(crate::t!("The plugin id takes lowercase letters, digits and -.", "플러그인 id는 영문 소문자, 숫자, -만 돼요."));
        }
        if self.name.trim().is_empty() || self.command.trim().is_empty() {
            return Err(crate::t!("A plugin needs a name and a command.", "플러그인에는 이름과 명령이 필요해요."));
        }
        if !self.commands.is_empty() && !self.permissions.contains(&PluginPermission::Commands) {
            return Err(crate::t!("Commands need the commands permission.", "명령을 추가하려면 commands 권한이 필요해요."));
        }
        if self.panel.is_some() && !self.permissions.contains(&PluginPermission::Panel) {
            return Err(crate::t!("A panel needs the panel permission.", "패널을 보이려면 panel 권한이 필요해요."));
        }
        let mut ids: Vec<&str> = self.commands.iter().map(|c| c.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != self.commands.len() || self.commands.iter().any(|c| c.id.is_empty() || c.title.trim().is_empty()) {
            return Err(crate::t!("Each command needs its own id and a title.", "명령마다 서로 다른 id와 제목이 필요해요."));
        }
        Ok(())
    }

    /// Whether a plugin connection may call `method`.
    pub fn allows(&self, method: &str) -> bool {
        matches!(method, "plugin.hello" | "daemon.info") || self.permissions.iter().any(|p| p.methods().contains(&method))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UiTone {
    #[default]
    Normal,
    Muted,
    Good,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UiItem {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub meta: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub badge: Option<String>,
}

/// What a plugin panel can show. Plugins describe it; the app draws it with its own components.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiNode {
    Heading { text: String },
    Text { text: String, #[serde(default)] tone: UiTone },
    Stat { label: String, value: String },
    List { items: Vec<UiItem> },
    /// Runs one of the plugin's own commands.
    Button { label: String, command: String },
    Divider,
}

/// Checks a panel a plugin sent: size limits, and buttons only for commands it declared.
pub fn check_panel(nodes: &[UiNode], manifest: &PluginManifest) -> Result<(), String> {
    let count: usize = nodes.iter().map(|n| if let UiNode::List { items } = n { 1 + items.len() } else { 1 }).sum();
    if count > MAX_NODES {
        return Err(format!("a panel holds at most {MAX_NODES} items"));
    }
    let long = |s: &str| s.chars().count() > MAX_TEXT;
    for node in nodes {
        let too_long = match node {
            UiNode::Heading { text } | UiNode::Text { text, .. } => long(text),
            UiNode::Stat { label, value } => long(label) || long(value),
            UiNode::List { items } => items.iter().any(|i| long(&i.title) || i.meta.as_deref().is_some_and(long) || i.badge.as_deref().is_some_and(long)),
            UiNode::Button { label, command } => {
                if !manifest.commands.iter().any(|c| &c.id == command) {
                    return Err(format!("button runs `{command}`, which the manifest doesn't declare"));
                }
                long(label)
            }
            UiNode::Divider => false,
        };
        if too_long {
            return Err(format!("text is limited to {MAX_TEXT} characters"));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PluginState {
    Off,
    Starting,
    Running,
    /// It exited or never connected; `error` says why.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginPanelView {
    pub title: String,
    pub nodes: Vec<UiNode>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub updated_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginView {
    pub manifest: PluginManifest,
    pub folder: String,
    pub enabled: bool,
    pub state: PluginState,
    pub error: Option<String>,
    /// The permissions in words, in the manifest's order.
    pub permission_labels: Vec<String>,
    pub panel: Option<PluginPanelView>,
    /// The last lines the plugin wrote to stderr.
    pub log: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> PluginManifest {
        PluginManifest::parse(
            r#"{"id":"pulse","name":"Feature pulse","command":"node","args":["index.mjs"],
                "permissions":["features.read","panel","commands"],
                "commands":[{"id":"refresh","title":"Refresh feature pulse"}],
                "panel":{"title":"Pulse"}}"#,
        )
        .expect("valid")
    }

    #[test]
    fn permissions_open_only_their_methods() {
        let m = manifest();
        assert!(m.allows("plugin.hello"));
        assert!(m.allows("features.list") && m.allows("feature.get") && m.allows("plugin.panel"));
        assert!(!m.allows("runs.list"), "runs.read wasn't asked for");
        assert!(!m.allows("message.send") && !m.allows("files.write") && !m.allows("plugins.add"));
    }

    #[test]
    fn manifests_must_ask_for_what_they_use() {
        assert!(PluginManifest::parse(r#"{"id":"x","name":"X","command":"node","commands":[{"id":"a","title":"A"}]}"#).is_err());
        assert!(PluginManifest::parse(r#"{"id":"x","name":"X","command":"node","panel":{"title":"P"}}"#).is_err());
        assert!(PluginManifest::parse(r#"{"id":"Bad Id","name":"X","command":"node"}"#).is_err());
        assert!(PluginManifest::parse(r#"{"id":"x","name":"X","command":"node","permissions":["files.write"]}"#).is_err(), "unknown permissions are refused");
    }

    #[test]
    fn panels_are_checked_before_they_show() {
        let m = manifest();
        let ok = vec![
            UiNode::Heading { text: "Features".into() },
            UiNode::Stat { label: "Open".into(), value: "4".into() },
            UiNode::List { items: vec![UiItem { title: "FEAT-1".into(), meta: Some("Build".into()), badge: None }] },
            UiNode::Button { label: "Refresh".into(), command: "refresh".into() },
        ];
        assert!(check_panel(&ok, &m).is_ok());
        assert!(check_panel(&[UiNode::Button { label: "Go".into(), command: "rm".into() }], &m).is_err());
        assert!(check_panel(&[UiNode::Text { text: "x".repeat(601), tone: UiTone::Normal }], &m).is_err());
        let many = vec![UiNode::Divider; 201];
        assert!(check_panel(&many, &m).is_err());
        let parsed: Vec<UiNode> = serde_json::from_str(r#"[{"type":"text","text":"hi"},{"type":"divider"}]"#).expect("json");
        assert_eq!(parsed[0], UiNode::Text { text: "hi".into(), tone: UiTone::Normal });
        assert!(serde_json::from_str::<Vec<UiNode>>(r#"[{"type":"html","html":"<script>"}]"#).is_err(), "no node renders markup");
    }
}
