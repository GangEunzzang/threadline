//! Settings that belong to this Mac rather than to one repository.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum KeepAwake {
    On,
    #[default]
    WhileAgents,
    Off,
}

impl KeepAwake {
    pub fn wanted(self, running: usize) -> bool {
        match self {
            KeepAwake::On => true,
            KeepAwake::WhileAgents => running > 0,
            KeepAwake::Off => false,
        }
    }
}

/// How much of the person's own Claude Code setup agent runs pick up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UserTools {
    /// MCP servers, skills, subagents and commands; not hooks, plugins or permission rules.
    #[default]
    Tools,
    All,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MachinePrefs {
    #[serde(default)]
    pub keep_awake: KeepAwake,
    #[serde(default)]
    pub user_tools: UserTools,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MachineView {
    pub prefs: MachinePrefs,
    /// The Mac is being kept awake right now.
    pub awake: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OpenApp {
    VsCode,
    Cursor,
    Zed,
    Xcode,
    Finder,
}

impl OpenApp {
    pub const ALL: [OpenApp; 5] = [OpenApp::VsCode, OpenApp::Cursor, OpenApp::Zed, OpenApp::Xcode, OpenApp::Finder];

    pub fn bundle_id(self) -> &'static str {
        match self {
            OpenApp::VsCode => "com.microsoft.VSCode",
            OpenApp::Cursor => "com.todesktop.230313mzl4w4u92",
            OpenApp::Zed => "dev.zed.Zed",
            OpenApp::Xcode => "com.apple.dt.Xcode",
            OpenApp::Finder => "com.apple.finder",
        }
    }

    /// The application's name as macOS knows it.
    pub fn app_name(self) -> &'static str {
        match self {
            OpenApp::VsCode => "Visual Studio Code",
            OpenApp::Cursor => "Cursor",
            OpenApp::Zed => "Zed",
            OpenApp::Xcode => "Xcode",
            OpenApp::Finder => "Finder",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ToolOrigin {
    User,
    Project,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentTool {
    pub name: String,
    pub origin: ToolOrigin,
    /// A command, an address or a one-line description.
    pub detail: String,
}

/// What a Claude Code run in this repository will see, read from the person's and the repository's files.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentToolsView {
    pub user_tools: UserTools,
    pub mcp_servers: Vec<AgentTool>,
    pub skills: Vec<AgentTool>,
    /// User-level hooks, plugins and permission rules, which only "All" brings in.
    pub user_hooks: u32,
    pub user_plugins: Vec<String>,
    pub user_rules: u32,
    /// Tool rules this repository always allows, from refused calls.
    pub allowed: Vec<String>,
}

/// How a shared folder reached a new feature folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared {
    Cloned,
    Linked,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_awake_follows_the_setting_and_running_agents() {
        assert!(KeepAwake::On.wanted(0));
        assert!(!KeepAwake::WhileAgents.wanted(0));
        assert!(KeepAwake::WhileAgents.wanted(2));
        assert!(!KeepAwake::Off.wanted(3));
    }

    #[test]
    fn missing_prefs_mean_the_defaults() {
        let prefs: MachinePrefs = serde_json::from_str("{}").expect("test files");
        assert_eq!(prefs, MachinePrefs { keep_awake: KeepAwake::WhileAgents, user_tools: UserTools::Tools });
    }
}
