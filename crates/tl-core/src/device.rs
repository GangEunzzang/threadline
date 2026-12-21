use crate::agent_browser::BrowserLogEntry;
use crate::blocker::Blocker;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DevicePlatform {
    Ios,
    Android,
}

/// A simulator, an emulator or a plugged-in device this Mac can see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceInfo {
    /// A simulator's UDID or an adb serial.
    pub id: String,
    pub name: String,
    pub platform: DevicePlatform,
    /// `iOS 26.0`, or empty when it isn't known.
    pub os: String,
    pub booted: bool,
    /// False for a real device over adb.
    pub simulated: bool,
}

/// One thing an agent (or the person, from the pane) asks the feature's device to do. Positions are 0..1 from the top left of the screen as it is turned now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum DeviceCmd {
    List,
    /// Attaches a booted device by id or name; without one, the only booted device.
    Attach {
        #[serde(default)]
        device: Option<String>,
    },
    Detach,
    /// Taps an element (`e3` from a snapshot, or its exact label) or a position; `hold_ms` makes it a long press.
    Tap {
        #[serde(default)]
        target: Option<String>,
        #[serde(default)]
        x: Option<f64>,
        #[serde(default)]
        y: Option<f64>,
        #[serde(default)]
        hold_ms: Option<u32>,
    },
    Swipe {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        #[serde(default)]
        duration_ms: Option<u32>,
    },
    Pinch { scale: f64 },
    Type { text: String },
    /// `home`, `lock`, `back`, `recents`, `volume_up`, `volume_down`, `enter`, `siri`.
    Button { name: String },
    /// `portrait` or `landscape`; without one, the other of the two.
    Rotate {
        #[serde(default)]
        to: Option<String>,
    },
    OpenUrl { url: String },
    /// Installs an `.app` or `.apk`, and starts it when its id can be read.
    Install { path: String },
    /// Starts an installed app by bundle id or package name.
    Launch { app: String },
    Screenshot {
        #[serde(default)]
        path: Option<String>,
    },
    Record {
        #[serde(default)]
        path: Option<String>,
        #[serde(default)]
        seconds: Option<u32>,
    },
    /// The screen as an accessibility tree with refs.
    Snapshot {
        #[serde(default)]
        interactive: bool,
    },
    Wait {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        gone: Option<String>,
        #[serde(default)]
        timeout_ms: Option<u32>,
    },
}

impl DeviceCmd {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Attach { .. } => "attach",
            Self::Detach => "detach",
            Self::Tap { hold_ms: Some(_), .. } => "long_press",
            Self::Tap { .. } => "tap",
            Self::Swipe { .. } => "swipe",
            Self::Pinch { .. } => "pinch",
            Self::Type { .. } => "type",
            Self::Button { .. } => "button",
            Self::Rotate { .. } => "rotate",
            Self::OpenUrl { .. } => "open_url",
            Self::Install { .. } => "install",
            Self::Launch { .. } => "launch",
            Self::Screenshot { .. } => "screenshot",
            Self::Record { .. } => "record",
            Self::Snapshot { .. } => "snapshot",
            Self::Wait { .. } => "wait",
        }
    }

    /// Looking doesn't count as driving and still works while the person has taken over.
    pub fn reads_only(&self) -> bool {
        matches!(self, Self::List | Self::Snapshot { .. } | Self::Screenshot { .. } | Self::Wait { .. })
    }
}

/// What the person does on the live picture in the pane, in 0..1 positions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeviceInput {
    Tap { x: f64, y: f64 },
    LongPress { x: f64, y: f64 },
    Swipe { x1: f64, y1: f64, x2: f64, y2: f64, ms: u32 },
    Text { text: String },
    /// `Enter` or `Backspace`.
    Key { key: String },
}

/// What the attached device's tools can do, so the pane only offers what works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceCan {
    /// Taps, swipes, typing and buttons.
    pub input: bool,
    pub rotate: bool,
    pub pinch: bool,
    pub volume: bool,
    /// Back and recents.
    pub back: bool,
    pub tree: bool,
}

/// An app build found in the feature folder that can go on the attached device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceBuild {
    /// Relative to the feature folder.
    pub path: String,
    pub name: String,
    pub platform: DevicePlatform,
}

/// The feature's device as the pane shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceState {
    pub attached: Option<DeviceInfo>,
    /// Every device this Mac can see, booted ones first.
    pub devices: Vec<DeviceInfo>,
    /// What has to be fixed before a device can be attached or driven, as ask-and-fix cards.
    pub needs: Vec<Blocker>,
    pub can: DeviceCan,
    pub builds: Vec<DeviceBuild>,
    /// The person took over; agents only look until they hand it back.
    pub you_control: bool,
    /// An agent acted in the last few seconds.
    pub agent_active: bool,
    pub log: Vec<BrowserLogEntry>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub frame_seq: u64,
    /// The latest picture's size in pixels; 0 before the first one.
    pub width: u32,
    pub height: u32,
    /// The device's screen as video, when this Mac can capture it; the pane falls back to pictures without it.
    #[serde(default)]
    pub stream: Option<crate::evidence::LiveStream>,
}

/// The latest picture of the device's screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceFrame {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: u64,
    /// `image/png` or `image/jpeg`.
    pub mime: String,
    pub base64: String,
    pub width: u32,
    pub height: u32,
}

/// What a command answers: a few lines for an agent to read, and the same facts as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceReply {
    pub text: String,
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub data: serde_json::Value,
}

/// One element of the screen, with where it is in the units taps are sent in (points on iOS, pixels on Android).
#[derive(Clone, Debug, PartialEq)]
pub struct UiNode {
    pub role: String,
    pub label: String,
    pub value: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub enabled: bool,
    pub interactive: bool,
}

impl UiNode {
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// A 0..1 position as the device's own units, on a screen whose short and long sides are given and which may be turned on its side.
pub fn to_units(nx: f64, ny: f64, short: f64, long: f64, landscape: bool) -> (f64, f64) {
    let (w, h) = if landscape { (long, short) } else { (short, long) };
    let at = |n: f64, size: f64| (n.clamp(0.0, 1.0) * size).round().min((size - 1.0).max(0.0));
    (at(nx, w), at(ny, h))
}

/// `xcrun simctl list devices`: the simulators whose runtime is installed.
pub fn parse_simulators(out: &str) -> Vec<DeviceInfo> {
    let mut os = String::new();
    let mut usable = false;
    let mut list = Vec::new();
    for line in out.lines() {
        if let Some(head) = line.strip_prefix("-- ").and_then(|l| l.strip_suffix(" --")) {
            usable = !head.starts_with("Unavailable");
            os = head.to_string();
            continue;
        }
        if !usable || !line.starts_with(' ') || line.contains("(unavailable") {
            continue;
        }
        let line = line.trim();
        let Some(state_at) = line.rfind(" (") else { continue };
        let state = line[state_at + 2..].trim_end_matches(')');
        let rest = &line[..state_at];
        let Some(id_at) = rest.rfind(" (") else { continue };
        let id = rest[id_at + 2..].trim_end_matches(')');
        if id.len() != 36 || !crate::evidence::device_id(id) {
            continue;
        }
        list.push(DeviceInfo { id: id.to_string(), name: rest[..id_at].to_string(), platform: DevicePlatform::Ios, os: os.clone(), booted: state == "Booted", simulated: true });
    }
    list
}

/// `adb devices -l`: devices that answer, named by their model.
pub fn parse_adb_devices(out: &str) -> Vec<DeviceInfo> {
    out.lines()
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let serial = parts.next()?;
            if parts.next()? != "device" || !crate::evidence::device_id(serial) {
                return None;
            }
            let model = parts.find_map(|p| p.strip_prefix("model:")).map(|m| m.replace('_', " "));
            let simulated = serial.starts_with("emulator-");
            let name = model.unwrap_or_else(|| if simulated { "Android emulator".to_string() } else { "Android device".to_string() });
            Some(DeviceInfo { id: serial.to_string(), name: format!("{name} ({serial})"), platform: DevicePlatform::Android, os: String::new(), booted: true, simulated })
        })
        .collect()
}

/// `adb shell wm size`: the override when there is one, else the physical size, as (width, height) in pixels.
pub fn parse_wm_size(out: &str) -> Option<(f64, f64)> {
    let pick = |prefix: &str| {
        out.lines().find_map(|l| {
            let (w, h) = l.trim().strip_prefix(prefix)?.trim().split_once('x')?;
            Some((w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?))
        })
    };
    pick("Override size:").or_else(|| pick("Physical size:"))
}

/// `idb describe --json`: the screen's size in points.
pub fn parse_idb_screen(json: &str) -> Option<(f64, f64)> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let s = v.get("screen_dimensions")?;
    Some((s.get("width_points")?.as_f64()?, s.get("height_points")?.as_f64()?))
}

const IOS_CONTROLS: [&str; 12] = ["Button", "TextField", "SecureTextField", "TextArea", "SearchField", "Switch", "Slider", "Link", "Cell", "Tab", "MenuItem", "Checkbox"];

/// `idb ui describe-all --json`: every element with a label or a value.
pub fn ios_tree(json: &str) -> Vec<UiNode> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let text = |v: &serde_json::Value, key: &str| v.get(key).and_then(serde_json::Value::as_str).map(str::trim).unwrap_or("").to_string();
    items
        .iter()
        .filter_map(|v| {
            let frame = v.get("frame")?;
            let n = |k: &str| frame.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
            let role = text(v, "type");
            let label = text(v, "AXLabel");
            let value = text(v, "AXValue");
            let interactive = IOS_CONTROLS.contains(&role.as_str());
            if (label.is_empty() && value.is_empty() && !interactive) || n("width") <= 0.0 || n("height") <= 0.0 {
                return None;
            }
            Some(UiNode { role, label, value, x: n("x"), y: n("y"), w: n("width"), h: n("height"), enabled: v.get("enabled").and_then(serde_json::Value::as_bool).unwrap_or(true), interactive })
        })
        .collect()
}

fn xml_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let end = tag[at..].find('"')?;
    Some(&tag[at..at + end])
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&#10;", " ").replace("&amp;", "&")
}

/// `[x1,y1][x2,y2]` as (x, y, width, height).
fn bounds(s: &str) -> Option<(f64, f64, f64, f64)> {
    let nums: Vec<f64> = s.split(['[', ']', ',']).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect();
    match nums.as_slice() {
        [x1, y1, x2, y2] => Some((*x1, *y1, x2 - x1, y2 - y1)),
        _ => None,
    }
}

/// `uiautomator dump`: every node with text or a description, and every one that can be tapped. A description or hint names a node whose text is its value.
pub fn android_tree(xml: &str) -> Vec<UiNode> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find("<node ") {
        let Some(end) = rest[at..].find('>') else { break };
        let tag = &rest[at..at + end];
        rest = &rest[at + end..];
        let attr = |n: &str| xml_attr(tag, n).map(unescape).unwrap_or_default();
        let Some((x, y, w, h)) = xml_attr(tag, "bounds").and_then(bounds) else { continue };
        let (text, described) = (attr("text"), Some(attr("content-desc")).filter(|d| !d.is_empty()).unwrap_or_else(|| attr("hint")));
        let (label, value) = if described.is_empty() || described == text { (text, String::new()) } else { (described, text) };
        let class = attr("class");
        let role = class.rsplit('.').next().unwrap_or("").to_string();
        let interactive = attr("clickable") == "true" || role.contains("EditText") || attr("checkable") == "true";
        if (label.is_empty() && value.is_empty() && !interactive) || w <= 0.0 || h <= 0.0 {
            continue;
        }
        out.push(UiNode { role, label, value, x, y, w, h, enabled: attr("enabled") != "false", interactive });
    }
    out
}

/// The tree as lines an agent reads: role, label, value and a ref on every element.
pub fn snapshot_text(nodes: &[UiNode], interactive: bool) -> String {
    let mut out = String::new();
    for (i, n) in nodes.iter().enumerate() {
        if interactive && !n.interactive {
            continue;
        }
        out.push_str(&format!("- {}", if n.role.is_empty() { "Element" } else { &n.role }));
        if !n.label.is_empty() {
            out.push_str(&format!(" \"{}\"", n.label.replace('"', "'")));
        }
        if !n.value.is_empty() && n.value != n.label {
            out.push_str(&format!(" value \"{}\"", n.value.replace('"', "'")));
        }
        if !n.enabled {
            out.push_str(" disabled");
        }
        out.push_str(&format!(" [ref=e{}]\n", i + 1));
    }
    if out.is_empty() {
        out.push_str("(nothing with a label on screen)\n");
    }
    out
}

/// The element a target names: a ref from the last snapshot, else the first element with exactly that label.
pub fn find_node<'a>(nodes: &'a [UiNode], target: &str) -> Option<&'a UiNode> {
    if let Some(n) = crate::agent_browser::parse_ref(target) {
        return nodes.get((n as usize).checked_sub(1)?);
    }
    let want = target.trim();
    nodes.iter().find(|n| n.label == want).or_else(|| nodes.iter().find(|n| n.label.eq_ignore_ascii_case(want)))
}

pub fn has_text(nodes: &[UiNode], text: &str) -> bool {
    let want = text.to_lowercase();
    nodes.iter().any(|n| n.label.to_lowercase().contains(&want) || n.value.to_lowercase().contains(&want))
}

/// Text as `adb shell input text` takes it: one shell word, spaces as `%s`.
pub fn adb_text(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        match c {
            ' ' => out.push_str("%s"),
            '\'' => out.push_str("'\\''"),
            '%' => out.push_str("\\%"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// The key event a button name stands for on Android.
pub fn android_key(name: &str) -> Option<&'static str> {
    Some(match name {
        "home" => "KEYCODE_HOME",
        "back" => "KEYCODE_BACK",
        "recents" | "app_switch" => "KEYCODE_APP_SWITCH",
        "lock" | "power" => "KEYCODE_POWER",
        "volume_up" => "KEYCODE_VOLUME_UP",
        "volume_down" => "KEYCODE_VOLUME_DOWN",
        "enter" => "KEYCODE_ENTER",
        "backspace" => "KEYCODE_DEL",
        "menu" => "KEYCODE_MENU",
        _ => return None,
    })
}

/// The name `idb ui button` takes.
pub fn ios_button(name: &str) -> Option<&'static str> {
    Some(match name {
        "home" => "HOME",
        "lock" | "power" => "LOCK",
        "side" => "SIDE_BUTTON",
        "siri" => "SIRI",
        _ => return None,
    })
}

/// A PNG's or JPEG's size in pixels, read from its header.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) && bytes.len() >= 24 {
        let n = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        return Some((n(16), n(20)));
    }
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    while at + 9 < bytes.len() {
        if bytes[at] != 0xFF {
            at += 1;
            continue;
        }
        let marker = bytes[at + 1];
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let h = u32::from(u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]));
            let w = u32::from(u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]));
            return Some((w, h));
        }
        if matches!(marker, 0xD0..=0xD9 | 0x01 | 0xFF) {
            at += 2;
            continue;
        }
        at += 2 + usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
    }
    None
}

/// `CFBundleIdentifier` from an XML Info.plist; a binary one has to go through `plutil`.
pub fn plist_bundle_id(xml: &str) -> Option<String> {
    const KEY: &str = "<key>CFBundleIdentifier</key>";
    let after = &xml[xml.find(KEY)? + KEY.len()..];
    let from = after.find("<string>")? + 8;
    let to = after[from..].find("</string>")?;
    Some(after[from..from + to].trim().to_string()).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')))
}

/// An app id safe to hand to `simctl launch` or `monkey -p`.
pub fn app_id(s: &str) -> bool {
    (3..=200).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Addresses `openurl` may be given: web pages and app deep links, never a file or a script.
pub fn openable_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else { return false };
    let ok = !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) && scheme.starts_with(|c: char| c.is_ascii_alphabetic());
    ok && !matches!(scheme.to_ascii_lowercase().as_str(), "file" | "javascript" | "data") && !rest.is_empty() && !url.chars().any(|c| c.is_control() || c == ' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_map_to_device_units_in_both_orientations() {
        assert_eq!(to_units(0.5, 0.5, 393.0, 852.0, false), (197.0, 426.0));
        assert_eq!(to_units(0.5, 0.5, 393.0, 852.0, true), (426.0, 197.0));
        assert_eq!(to_units(0.0, 0.0, 1080.0, 2400.0, false), (0.0, 0.0));
        assert_eq!(to_units(1.0, 1.0, 1080.0, 2400.0, false), (1079.0, 2399.0));
        assert_eq!(to_units(1.7, -0.2, 1080.0, 2400.0, true), (2399.0, 0.0));
        assert_eq!(to_units(0.25, 0.75, 1080.0, 2400.0, true), (600.0, 810.0));
    }

    #[test]
    fn reads_simulators_and_leaves_out_missing_runtimes() {
        let out = "== Devices ==\n-- iOS 26.0 --\n    iPhone 17 Pro (E2E00000-1111-2222-3333-444455556666) (Booted) \n    iPad Air 11-inch (M3) (0A1B2C3D-0000-1111-2222-333344445555) (Shutdown) \n-- Unavailable: com.apple.CoreSimulator.SimRuntime.iOS-17-0 --\n    iPhone 15 (11111111-0000-1111-2222-333344445555) (Shutdown) (unavailable, runtime profile not found)\n";
        let list = parse_simulators(out);
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].name.as_str(), list[0].os.as_str(), list[0].booted), ("iPhone 17 Pro", "iOS 26.0", true));
        assert_eq!((list[1].name.as_str(), list[1].booted), ("iPad Air 11-inch (M3)", false));
        assert!(parse_simulators("garbage").is_empty());
    }

    #[test]
    fn reads_adb_devices_and_sizes() {
        let out = "List of devices attached\nemulator-5554          device product:sdk_gphone64_arm64 model:sdk_gphone64_arm64 device:emu64a transport_id:1\nR5CT123ABCD            unauthorized usb:1-1\n\n";
        let list = parse_adb_devices(out);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].id.as_str(), list[0].name.as_str(), list[0].simulated), ("emulator-5554", "sdk gphone64 arm64 (emulator-5554)", true));
        assert_eq!(parse_adb_devices("List of devices attached\nemulator-5554\tdevice\n")[0].name, "Android emulator (emulator-5554)");
        assert_eq!(parse_wm_size("Physical size: 1080x2400\n"), Some((1080.0, 2400.0)));
        assert_eq!(parse_wm_size("Physical size: 1080x2400\nOverride size: 720x1600\n"), Some((720.0, 1600.0)));
        assert_eq!(parse_wm_size("error"), None);
        assert_eq!(parse_idb_screen(r#"{"udid":"x","screen_dimensions":{"width":1179,"height":2556,"density":3.0,"width_points":393,"height_points":852}}"#), Some((393.0, 852.0)));
    }

    #[test]
    fn the_ios_tree_keeps_labelled_elements_and_controls_with_refs() {
        let json = r#"[
            {"type":"Application","AXLabel":"Pocket","frame":{"x":0,"y":0,"width":393,"height":852},"enabled":true},
            {"type":"Group","AXLabel":null,"frame":{"x":0,"y":0,"width":393,"height":100}},
            {"type":"TextField","AXLabel":"Amount","AXValue":"12","frame":{"x":24,"y":200,"width":345,"height":44},"enabled":true},
            {"type":"Button","AXLabel":"Add \"lunch\"","frame":{"x":24,"y":600,"width":345,"height":48},"enabled":false}
        ]"#;
        let nodes = ios_tree(json);
        assert_eq!(nodes.len(), 3);
        assert_eq!(snapshot_text(&nodes, false), "- Application \"Pocket\" [ref=e1]\n- TextField \"Amount\" value \"12\" [ref=e2]\n- Button \"Add 'lunch'\" disabled [ref=e3]\n");
        assert_eq!(snapshot_text(&nodes, true), "- TextField \"Amount\" value \"12\" [ref=e2]\n- Button \"Add 'lunch'\" disabled [ref=e3]\n");
        assert_eq!(find_node(&nodes, "e2").map(UiNode::center), Some((196.5, 222.0)));
        assert_eq!(find_node(&nodes, "@e3").map(|n| n.role.as_str()), Some("Button"));
        assert_eq!(find_node(&nodes, "amount").map(|n| n.role.as_str()), Some("TextField"));
        assert!(find_node(&nodes, "e9").is_none() && find_node(&nodes, "e0").is_none() && find_node(&nodes, "Nope").is_none());
        assert!(has_text(&nodes, "pocket") && has_text(&nodes, "12") && !has_text(&nodes, "Saved"));
        assert_eq!(snapshot_text(&[], false), "(nothing with a label on screen)\n");
        assert!(ios_tree("not json").is_empty());
    }

    #[test]
    fn the_android_tree_reads_text_descriptions_and_bounds() {
        let xml = r#"<?xml version='1.0' encoding='UTF-8' standalone='yes' ?><hierarchy rotation="0"><node index="0" text="" class="android.widget.FrameLayout" content-desc="" clickable="false" enabled="true" bounds="[0,0][1080,2400]"><node index="0" text="Tom &amp; Ada" class="android.widget.TextView" content-desc="" clickable="false" enabled="true" bounds="[48,200][1032,290]" /><node index="1" text="" class="android.widget.ImageButton" content-desc="Add expense" clickable="true" enabled="true" bounds="[840,2100][1032,2292]" /><node index="2" text="" class="android.widget.EditText" content-desc="" clickable="true" enabled="false" bounds="[48,400][1032,520]" /><node index="3" text="12" class="android.widget.EditText" content-desc="" hint="Amount" clickable="true" enabled="true" bounds="[48,600][1032,720]" /></node></hierarchy>"#;
        let nodes = android_tree(xml);
        assert_eq!(snapshot_text(&nodes, false), "- TextView \"Tom & Ada\" [ref=e1]\n- ImageButton \"Add expense\" [ref=e2]\n- EditText disabled [ref=e3]\n- EditText \"Amount\" value \"12\" [ref=e4]\n");
        assert_eq!(find_node(&nodes, "Add expense").map(UiNode::center), Some((936.0, 2196.0)));
        assert!(android_tree("<hierarchy/>").is_empty());
    }

    #[test]
    fn text_buttons_apps_and_addresses_are_made_safe() {
        assert_eq!(adb_text("hello world"), "'hello%sworld'");
        assert_eq!(adb_text("it's 50%; rm -rf ~\n"), "'it'\\''s%s50\\%;%srm%s-rf%s~'");
        assert_eq!(android_key("recents"), Some("KEYCODE_APP_SWITCH"));
        assert_eq!(android_key("siri"), None);
        assert_eq!(ios_button("home"), Some("HOME"));
        assert_eq!(ios_button("volume_up"), None);
        assert!(app_id("com.acme.shop") && !app_id("com.acme.shop; rm") && !app_id("a"));
        for u in ["https://example.com/a?b=1", "pocket://budget/3", "exp+pocket://x"] {
            assert!(openable_url(u), "{u}");
        }
        for u in ["file:///etc/passwd", "javascript:alert(1)", "no scheme", "http://a b", ":x", "1a://x"] {
            assert!(!openable_url(u), "{u}");
        }
        assert_eq!(plist_bundle_id("<plist><dict><key>CFBundleIdentifier</key>\n\t<string>com.acme.pocket</string></dict></plist>").as_deref(), Some("com.acme.pocket"));
        assert_eq!(plist_bundle_id("bplist00"), None);
    }

    #[test]
    fn reads_picture_sizes_from_headers() {
        let mut png = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png.extend_from_slice(&270u32.to_be_bytes());
        png.extend_from_slice(&585u32.to_be_bytes());
        assert_eq!(image_size(&png), Some((270, 585)));
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xC0, 0, 17, 8, 0x0A, 0x00, 0x04, 0x9B, 3, 1];
        assert_eq!(image_size(&jpeg), Some((1179, 2560)));
        assert_eq!(image_size(b"nope"), None);
    }

    #[test]
    fn commands_round_trip_and_know_which_only_look() {
        let c: DeviceCmd = serde_json::from_value(serde_json::json!({ "cmd": "tap", "target": "e3" })).expect("tap");
        assert_eq!(c, DeviceCmd::Tap { target: Some("e3".into()), x: None, y: None, hold_ms: None });
        assert_eq!((c.kind(), c.reads_only()), ("tap", false));
        let hold: DeviceCmd = serde_json::from_value(serde_json::json!({ "cmd": "tap", "x": 0.5, "y": 0.5, "hold_ms": 800 })).expect("hold");
        assert_eq!(hold.kind(), "long_press");
        assert!(DeviceCmd::Snapshot { interactive: true }.reads_only() && DeviceCmd::Wait { text: Some("x".into()), gone: None, timeout_ms: None }.reads_only());
        assert!(!DeviceCmd::Rotate { to: None }.reads_only() && !DeviceCmd::Attach { device: None }.reads_only());
    }
}
