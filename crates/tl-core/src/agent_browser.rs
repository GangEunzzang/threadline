use crate::blocker::Blocker;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    Dblclick { target: String },
    Check { target: String },
    Uncheck { target: String },
    Focus { target: String },
    /// Empties a field.
    Clear { target: String },
    /// Drags one element onto another.
    Drag { from: String, to: String },
    /// Puts files on a file input, or on whatever file picker clicking `target` opens.
    Upload { target: String, files: Vec<String> },
    /// Clicks `target` and saves what it downloads; without a target, sets where downloads go.
    Download {
        #[serde(default)]
        target: Option<String>,
        #[serde(default)]
        dir: Option<String>,
    },
    /// Reads `text`, `html`, `value`, `attr` (with `name`) or `box` of an element, or the page's `url` and `title`.
    Get {
        what: String,
        #[serde(default)]
        target: Option<String>,
        #[serde(default)]
        name: Option<String>,
    },
    /// Asks whether an element is `visible`, `enabled`, `checked`, `focused` or `editable`.
    Is { what: String, target: String },
    /// Finds elements by `role` (with an optional accessible `name`), `text`, `label`, `placeholder` or `testid`, and gives them refs.
    Find {
        by: String,
        value: String,
        #[serde(default)]
        name: Option<String>,
    },
    /// Outlines an element on the live picture for a few seconds.
    Highlight { target: String },
    /// `move`, `down`, `up`, `click` or `wheel` at page coordinates.
    Mouse {
        action: String,
        #[serde(default)]
        x: Option<f64>,
        #[serde(default)]
        y: Option<f64>,
        #[serde(default)]
        dx: Option<f64>,
        #[serde(default)]
        dy: Option<f64>,
    },
    /// Emulates a device by preset name, or by size; `desktop` goes back to the default.
    Device {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        width: Option<u32>,
        #[serde(default)]
        height: Option<u32>,
        #[serde(default)]
        dpr: Option<f64>,
        #[serde(default)]
        touch: Option<bool>,
        #[serde(default)]
        user_agent: Option<String>,
    },
    Offline { on: bool },
    /// `color_scheme` is light, dark or none; `reduced_motion` is reduce, no-preference or none.
    Media {
        #[serde(default)]
        color_scheme: Option<String>,
        #[serde(default)]
        reduced_motion: Option<String>,
    },
    /// Headers sent with every request of this profile; kept in the keychain, never logged.
    Headers {
        #[serde(default)]
        headers: BTreeMap<String, String>,
        #[serde(default)]
        clear: bool,
    },
    /// HTTP sign-in for sites that ask for it; kept in the keychain, never logged.
    Credentials {
        #[serde(default)]
        user: Option<String>,
        #[serde(default)]
        pass: Option<String>,
        #[serde(default)]
        clear: bool,
    },
    /// Reads the page's clipboard, or writes `text` to it.
    Clipboard {
        #[serde(default)]
        text: Option<String>,
    },
    /// Answers the alert, confirm or prompt the page opened.
    Dialog {
        accept: bool,
        #[serde(default)]
        text: Option<String>,
    },
    /// `area` is local or session; `op` is get, set, clear or list.
    Storage {
        area: String,
        op: String,
        #[serde(default)]
        key: Option<String>,
        #[serde(default)]
        value: Option<String>,
    },
    /// `list`, `create`, `use`, `clone` or `delete` the repository's browser profiles.
    Profile {
        action: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        from: Option<String>,
    },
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
            Self::Dblclick { .. } => "dblclick",
            Self::Check { .. } => "check",
            Self::Uncheck { .. } => "uncheck",
            Self::Focus { .. } => "focus",
            Self::Clear { .. } => "clear",
            Self::Drag { .. } => "drag",
            Self::Upload { .. } => "upload",
            Self::Download { .. } => "download",
            Self::Get { .. } => "get",
            Self::Is { .. } => "is",
            Self::Find { .. } => "find",
            Self::Highlight { .. } => "highlight",
            Self::Mouse { .. } => "mouse",
            Self::Device { .. } => "device",
            Self::Offline { .. } => "offline",
            Self::Media { .. } => "media",
            Self::Headers { .. } => "headers",
            Self::Credentials { .. } => "credentials",
            Self::Clipboard { .. } => "clipboard",
            Self::Dialog { .. } => "dialog",
            Self::Storage { .. } => "storage",
            Self::Profile { .. } => "profile",
        }
    }

    /// Reading commands don't count as driving and still work while the person has taken over.
    pub fn reads_only(&self) -> bool {
        match self {
            Self::Snapshot { .. } | Self::Screenshot { .. } | Self::Console { .. } | Self::Network { .. } | Self::Tabs | Self::Wait { .. } => true,
            Self::Get { .. } | Self::Is { .. } | Self::Find { .. } | Self::Highlight { .. } => true,
            Self::Clipboard { text } => text.is_none(),
            Self::Storage { op, .. } => op == "get" || op == "list",
            Self::Profile { action, .. } => action == "list",
            _ => false,
        }
    }

    /// Commands whose arguments hold secrets: the log and replies name what changed, never the values.
    pub fn secret(&self) -> bool {
        matches!(self, Self::Headers { .. } | Self::Credentials { .. })
    }
}

/// A screen size, pixel density and touch to emulate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DevicePreset {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub dpr: f64,
    pub mobile: bool,
    pub touch: bool,
    pub user_agent: Option<String>,
}

const IOS_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const IPAD_UA: &str = "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const ANDROID_UA: &str = "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";

pub const DESKTOP: (u32, u32) = (1280, 800);

/// The devices `threadline browser device <name>` knows, desktop first.
pub fn device_presets() -> Vec<DevicePreset> {
    let d = |id: &str, name: &str, width: u32, height: u32, dpr: f64, ua: Option<&str>| DevicePreset {
        id: id.into(),
        name: name.into(),
        width,
        height,
        dpr,
        mobile: ua.is_some(),
        touch: ua.is_some(),
        user_agent: ua.map(str::to_string),
    };
    vec![
        d("desktop", "Desktop", DESKTOP.0, DESKTOP.1, 1.0, None),
        d("laptop", "Laptop", 1440, 900, 2.0, None),
        d("iphone-16", "iPhone 16", 393, 852, 3.0, Some(IOS_UA)),
        d("iphone-se", "iPhone SE", 375, 667, 2.0, Some(IOS_UA)),
        d("pixel-9", "Pixel 9", 412, 915, 2.625, Some(ANDROID_UA)),
        d("galaxy-s24", "Galaxy S24", 360, 780, 3.0, Some(ANDROID_UA)),
        d("ipad-air", "iPad Air", 820, 1180, 2.0, Some(IPAD_UA)),
        d("ipad-pro", "iPad Pro 13", 1032, 1376, 2.0, Some(IPAD_UA)),
    ]
}

/// A preset by id or name, ignoring case, spaces and dashes: `iphone16`, `iPhone 16`.
pub fn device_preset(name: &str) -> Option<DevicePreset> {
    let key = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    let want = key(name);
    device_presets().into_iter().find(|p| key(&p.id) == want || key(&p.name) == want)
}

/// The alert, confirm or prompt waiting for an answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserDialog {
    /// alert, confirm, prompt or beforeunload.
    pub kind: String,
    pub message: String,
    pub default_prompt: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserDownload {
    pub name: String,
    pub path: String,
    /// inProgress, completed or canceled.
    pub state: String,
}

/// One of the repository's browser profiles, as the agent browser uses them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentProfile {
    pub name: String,
    /// The feature whose browser has it open, when one does.
    pub open_in: Option<String>,
}

/// How the browser is set up: profile, device, network and what's kept in the keychain (by name only).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrowserSetup {
    pub profile: String,
    pub profiles: Vec<AgentProfile>,
    /// The person let agent browsers start with the preview's cookies.
    pub preview_cookies: bool,
    pub device: String,
    pub devices: Vec<DevicePreset>,
    pub offline: bool,
    pub color_scheme: Option<String>,
    pub reduced_motion: Option<String>,
    pub header_names: Vec<String>,
    pub http_auth: bool,
    pub download_dir: String,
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
    pub setup: BrowserSetup,
    pub dialog: Option<BrowserDialog>,
    pub downloads: Vec<BrowserDownload>,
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
        let h: BrowserCmd = serde_json::from_value(serde_json::json!({ "cmd": "headers", "headers": { "X-Team": "a" } })).expect("headers");
        assert!(h.secret() && !h.reads_only());
        let read: BrowserCmd = serde_json::from_value(serde_json::json!({ "cmd": "storage", "area": "local", "op": "get", "key": "k" })).expect("storage");
        assert!(read.reads_only());
        assert!(!BrowserCmd::Clipboard { text: Some("x".into()) }.reads_only());
    }

    #[test]
    fn finds_devices_by_loose_names() {
        assert_eq!(device_preset("iphone16").map(|p| p.width), Some(393));
        assert_eq!(device_preset("iPhone 16").map(|p| p.id), Some("iphone-16".into()));
        assert_eq!(device_preset("Pixel-9").map(|p| p.touch), Some(true));
        assert!(device_preset("desktop").is_some_and(|p| !p.mobile && p.width == DESKTOP.0));
        assert!(device_preset("nokia").is_none());
    }
}
