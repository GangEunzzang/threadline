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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MachinePrefs {
    #[serde(default)]
    pub keep_awake: KeepAwake,
    #[serde(default)]
    pub user_tools: UserTools,
    /// Every tool of the person's own MCP servers is allowed without asking.
    #[serde(default)]
    pub allow_user_mcp: bool,
    /// How many agents work at once in one repository before further workers wait for a slot.
    #[serde(default = "parallel_default")]
    pub parallel_agents: u32,
    /// A LaunchAgent starts the background service at login, so automations run before the app is opened.
    #[serde(default)]
    pub start_at_login: bool,
    /// Minutes before idle preview servers and agent terminals are put to sleep; 0 means never.
    #[serde(default = "default_sleep_after")]
    pub sleep_after_min: u32,
}

pub const PARALLEL_AGENTS_DEFAULT: u32 = 3;

fn parallel_default() -> u32 {
    PARALLEL_AGENTS_DEFAULT
}

fn default_sleep_after() -> u32 {
    30
}

impl Default for MachinePrefs {
    fn default() -> Self {
        Self { keep_awake: KeepAwake::default(), user_tools: UserTools::default(), allow_user_mcp: false, parallel_agents: PARALLEL_AGENTS_DEFAULT, start_at_login: false, sleep_after_min: default_sleep_after() }
    }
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
    Intellij,
    Webstorm,
    Pycharm,
    Goland,
    Rustrover,
    AndroidStudio,
    Terminal,
    Iterm,
    Ghostty,
    Warp,
    Finder,
}

impl OpenApp {
    pub const ALL: [OpenApp; 15] = [
        OpenApp::VsCode,
        OpenApp::Cursor,
        OpenApp::Zed,
        OpenApp::Xcode,
        OpenApp::Intellij,
        OpenApp::Webstorm,
        OpenApp::Pycharm,
        OpenApp::Goland,
        OpenApp::Rustrover,
        OpenApp::AndroidStudio,
        OpenApp::Terminal,
        OpenApp::Iterm,
        OpenApp::Ghostty,
        OpenApp::Warp,
        OpenApp::Finder,
    ];

    /// Bundle ids, the main edition first.
    pub fn bundle_ids(self) -> &'static [&'static str] {
        match self {
            OpenApp::VsCode => &["com.microsoft.VSCode"],
            OpenApp::Cursor => &["com.todesktop.230313mzl4w4u92"],
            OpenApp::Zed => &["dev.zed.Zed"],
            OpenApp::Xcode => &["com.apple.dt.Xcode"],
            OpenApp::Intellij => &["com.jetbrains.intellij", "com.jetbrains.intellij.ce"],
            OpenApp::Webstorm => &["com.jetbrains.WebStorm"],
            OpenApp::Pycharm => &["com.jetbrains.pycharm", "com.jetbrains.pycharm.ce"],
            OpenApp::Goland => &["com.jetbrains.goland"],
            OpenApp::Rustrover => &["com.jetbrains.rustrover"],
            OpenApp::AndroidStudio => &["com.google.android.studio"],
            OpenApp::Terminal => &["com.apple.Terminal"],
            OpenApp::Iterm => &["com.googlecode.iterm2"],
            OpenApp::Ghostty => &["com.mitchellh.ghostty"],
            OpenApp::Warp => &["dev.warp.Warp-Stable"],
            OpenApp::Finder => &["com.apple.finder"],
        }
    }

    /// The `.app` names it is installed under, the main edition first.
    pub fn app_names(self) -> &'static [&'static str] {
        match self {
            OpenApp::VsCode => &["Visual Studio Code"],
            OpenApp::Cursor => &["Cursor"],
            OpenApp::Zed => &["Zed"],
            OpenApp::Xcode => &["Xcode"],
            OpenApp::Intellij => &["IntelliJ IDEA", "IntelliJ IDEA Ultimate", "IntelliJ IDEA CE", "IntelliJ IDEA Community Edition"],
            OpenApp::Webstorm => &["WebStorm"],
            OpenApp::Pycharm => &["PyCharm", "PyCharm Professional Edition", "PyCharm CE", "PyCharm Community Edition"],
            OpenApp::Goland => &["GoLand"],
            OpenApp::Rustrover => &["RustRover"],
            OpenApp::AndroidStudio => &["Android Studio"],
            OpenApp::Terminal => &["Terminal"],
            OpenApp::Iterm => &["iTerm"],
            OpenApp::Ghostty => &["Ghostty"],
            OpenApp::Warp => &["Warp"],
            OpenApp::Finder => &["Finder"],
        }
    }

    pub fn app_name(self) -> &'static str {
        self.app_names()[0]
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
    /// For an MCP server, the rule that allows all its tools.
    pub rule: Option<String>,
}

/// Claude names a server's tools `mcp__<server>__<tool>`, with anything but letters, digits, `_` and `-` turned into `_`.
pub fn mcp_rule(server: &str) -> String {
    let name: String = server.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    format!("mcp__{name}__*")
}

/// The server-wide rule for a tool name such as `mcp__pencil__get_guidelines`.
pub fn server_rule(tool: &str) -> Option<String> {
    let rest = tool.strip_prefix("mcp__")?;
    let (server, name) = rest.split_once("__")?;
    (!server.is_empty() && !name.is_empty()).then(|| format!("mcp__{server}__*"))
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
    fn server_rules_follow_claudes_tool_names() {
        assert_eq!(mcp_rule("pencil"), "mcp__pencil__*");
        assert_eq!(mcp_rule("claude.ai Figma"), "mcp__claude_ai_Figma__*");
        assert_eq!(server_rule("mcp__pencil__get_guidelines").as_deref(), Some("mcp__pencil__*"));
        assert_eq!(server_rule("mcp__claude_ai_Figma__get_code").as_deref(), Some("mcp__claude_ai_Figma__*"));
        assert_eq!(server_rule("WebFetch"), None);
    }

    #[test]
    fn missing_prefs_mean_the_defaults() {
        let prefs: MachinePrefs = serde_json::from_str("{}").expect("test files");
        assert_eq!(prefs, MachinePrefs { keep_awake: KeepAwake::WhileAgents, user_tools: UserTools::Tools, allow_user_mcp: false, parallel_agents: 3, start_at_login: false, sleep_after_min: 30 });
    }
}
