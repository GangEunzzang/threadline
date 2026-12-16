use crate::blocker::Blocker;
use serde::{Deserialize, Serialize};

/// One thing an agent (or the person, from the pane) asks the feature's browser to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum BrowserCmd {
    /// Starts the browser if needed and shows `url`, else the feature's preview.
    Open {
        #[serde(default)]
        url: Option<String>,
    },
    Goto { url: String },
    Back,
    Forward,
    Reload,
    Snapshot {
        #[serde(default)]
        interactive: bool,
    },
    Click { target: String },
    Hover { target: String },
    /// Types at the focused element, or into `target` after focusing it, without clearing it.
    Type {
        #[serde(default)]
        target: Option<String>,
        text: String,
    },
    Fill { target: String, value: String },
    Select { target: String, value: String },
    Press {
        key: String,
        #[serde(default)]
        target: Option<String>,
    },
    /// Scrolls the page by `dy` pixels, or brings `target` into view.
    Scroll {
        #[serde(default)]
        target: Option<String>,
        #[serde(default)]
        dy: i32,
    },
    Screenshot {
        #[serde(default)]
        path: Option<String>,
        #[serde(default)]
        full: bool,
    },
    Console {
        #[serde(default)]
        errors: bool,
        #[serde(default)]
        clear: bool,
    },
    Network {
        #[serde(default)]
        clear: bool,
    },
    Wait {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        gone: Option<String>,
        #[serde(default)]
        selector: Option<String>,
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        navigation: bool,
        #[serde(default)]
        timeout_ms: Option<u32>,
    },
    Tabs,
    TabNew {
        #[serde(default)]
        url: Option<String>,
    },
    TabSwitch { index: u32 },
    TabClose {
        #[serde(default)]
        index: Option<u32>,
    },
    /// Runs JavaScript in the page; only on the app under development, never on other sites.
    Eval { expression: String },
    Close,
}

impl BrowserCmd {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Open { .. } => "open",
            Self::Goto { .. } => "goto",
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Reload => "reload",
            Self::Snapshot { .. } => "snapshot",
            Self::Click { .. } => "click",
            Self::Hover { .. } => "hover",
            Self::Type { .. } => "type",
            Self::Fill { .. } => "fill",
            Self::Select { .. } => "select",
            Self::Press { .. } => "press",
            Self::Scroll { .. } => "scroll",
            Self::Screenshot { .. } => "screenshot",
            Self::Console { .. } => "console",
            Self::Network { .. } => "network",
            Self::Wait { .. } => "wait",
            Self::Tabs => "tabs",
            Self::TabNew { .. } => "tab_new",
            Self::TabSwitch { .. } => "tab_switch",
            Self::TabClose { .. } => "tab_close",
            Self::Eval { .. } => "eval",
            Self::Close => "close",
        }
    }

    /// Reading commands don't count as driving and still work while the person has taken over.
    pub fn reads_only(&self) -> bool {
        matches!(self, Self::Snapshot { .. } | Self::Screenshot { .. } | Self::Console { .. } | Self::Network { .. } | Self::Tabs | Self::Wait { .. })
    }
}

/// What the person does on the live picture in the pane, in the page's CSS pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BrowserInput {
    Click { x: f64, y: f64 },
    Wheel { x: f64, y: f64, dx: f64, dy: f64 },
    /// A key with a name (`Enter`, `Backspace`, `ArrowDown`) or one character.
    Key { key: String },
    Text { text: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BrowserActor {
    #[default]
    Agent,
    You,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserLogEntry {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub by: BrowserActor,
    /// The command, as in `BrowserCmd::kind`, or `input` for the person's clicks and keys.
    pub kind: String,
    /// What it acted on or where it went: `button "Sign in"`, a URL, a key.
    pub target: Option<String>,
    pub ok: bool,
    /// Why it failed, or a short result.
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserTab {
    pub index: u32,
    pub title: String,
    pub url: String,
    pub active: bool,
}

/// The feature's browser as the pane shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserState {
    pub open: bool,
    /// The browser it runs on, such as "Google Chrome".
    pub engine: Option<String>,
    /// What has to be fixed before it can open, as ask-and-fix cards.
    pub needs: Vec<Blocker>,
    pub tabs: Vec<BrowserTab>,
    pub url: String,
    pub title: String,
    pub can_back: bool,
    pub can_forward: bool,
    /// The person took over; agents only read until they hand it back.
    pub you_control: bool,
    /// An agent acted in the last few seconds.
    pub agent_active: bool,
    pub log: Vec<BrowserLogEntry>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub frame_seq: u64,
    pub width: u32,
    pub height: u32,
    pub console_errors: u32,
    /// The feature's preview address, when one is set up.
    pub preview_url: Option<String>,
    pub preview_running: bool,
    pub preview_configured: bool,
}

/// The latest picture of the active tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserFrame {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: u64,
    pub jpeg_base64: String,
    pub width: u32,
    pub height: u32,
}

/// What a command answers: a few lines for an agent to read, and the same facts as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserReply {
    pub text: String,
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub data: serde_json::Value,
}

/// An element reference from a snapshot: `e12` or `@e12`.
pub fn parse_ref(target: &str) -> Option<u32> {
    let t = target.trim();
    let t = t.strip_prefix('@').unwrap_or(t);
    let n = t.strip_prefix('e')?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

/// Hosts that count as the app under development, where agents may run JavaScript.
pub fn is_local_url(url: &str) -> bool {
    let Some(rest) = url.split_once("://").map(|(_, r)| r) else { return false };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = host_port.rsplit_once('@').map_or(host_port, |(_, h)| h);
    let host = if let Some(v6) = host_port.strip_prefix('[') { v6.split(']').next().unwrap_or("") } else { host_port.split(':').next().unwrap_or("") };
    let host = host.to_ascii_lowercase();
    host == "localhost" || host.ends_with(".localhost") || host == "::1" || host == "0.0.0.0" || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_element_refs() {
        assert_eq!(parse_ref("e3"), Some(3));
        assert_eq!(parse_ref("@e12"), Some(12));
        assert_eq!(parse_ref(" e7 "), Some(7));
        assert_eq!(parse_ref("e"), None);
        assert_eq!(parse_ref("em"), None);
        assert_eq!(parse_ref("button.e3"), None);
        assert_eq!(parse_ref("#e3"), None);
    }

    #[test]
    fn knows_local_hosts() {
        for u in ["http://localhost:3000/", "http://127.0.0.1:5173/x", "http://[::1]:8080", "http://app.localhost/", "http://user@localhost/"] {
            assert!(is_local_url(u), "{u}");
        }
        for u in ["https://example.com", "http://localhost.evil.com/", "about:blank", "file:///etc/passwd", "http://127.0.0.1.nip.io.example/"] {
            assert!(!is_local_url(u), "{u}");
        }
        assert!(!is_local_url("https://example.com/?u=http://localhost"));
    }

    #[test]
    fn commands_round_trip_as_json() {
        let c = BrowserCmd::Fill { target: "e3".into(), value: "ada@example.com".into() };
        let v = serde_json::to_value(&c).expect("json");
        assert_eq!(v["cmd"], "fill");
        assert_eq!(serde_json::from_value::<BrowserCmd>(v).expect("back"), c);
        let w: BrowserCmd = serde_json::from_value(serde_json::json!({ "cmd": "wait", "text": "Saved" })).expect("wait");
        assert!(matches!(w, BrowserCmd::Wait { text: Some(_), navigation: false, .. }));
        assert!(w.reads_only());
        assert!(!c.reads_only());
    }
}
