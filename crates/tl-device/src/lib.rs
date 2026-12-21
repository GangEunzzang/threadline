//! A simulator, emulator or device per feature that agents drive and the person watches and drives in the pane.

mod tools;

use base64::Engine;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tl_core::agent_browser::{BrowserActor, BrowserLogEntry};
use tl_core::blocker::{Blocker, BlockerFix, FixAction};
use tl_core::device::{self, DeviceBuild, DeviceCan, DeviceCmd, DeviceFrame, DeviceInfo, DeviceInput, DevicePlatform, DeviceReply, DeviceState, UiNode};
use tl_core::t;
use tools::Tools;

const LOG: usize = 200;
/// How long the agent counts as driving after its last command.
const ACTIVE_MS: i64 = 8_000;
/// Pictures stop when no pane has asked for one this long.
const UNWATCHED: Duration = Duration::from_secs(6);
const BETWEEN_PICTURES: Duration = Duration::from_millis(220);
/// A picture older than this is taken again before a position is turned into the device's units.
const FRESH: Duration = Duration::from_secs(2);
const LISTED_FOR: Duration = Duration::from_secs(2);

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Picture {
    seq: u64,
    bytes: Arc<Vec<u8>>,
    width: u32,
    height: u32,
    at: Instant,
}

struct Attached {
    info: DeviceInfo,
    /// The screen's short and long side in the units taps are sent in; found on first use.
    sides: Option<(f64, f64)>,
}

#[derive(Default)]
struct Slot {
    attached: Option<Attached>,
    log: VecDeque<BrowserLogEntry>,
    you: bool,
    agent_ms: i64,
    watched: Option<Instant>,
    capturing: bool,
    picture: Option<Picture>,
    /// The elements of the last snapshot, which refs point into.
    nodes: Vec<UiNode>,
    builds: Option<(Instant, Vec<DeviceBuild>)>,
}

type Key = (String, String);
type Shared = Arc<Mutex<Slot>>;
pub type Notify = Arc<dyn Fn(&str, &str) + Send + Sync>;

pub struct Devices {
    scratch: PathBuf,
    slots: Mutex<HashMap<Key, Shared>>,
    listed: Mutex<Option<(Instant, Tools, Vec<DeviceInfo>)>>,
    notify: Notify,
}

fn fix(label: String, command: String) -> BlockerFix {
    BlockerFix { label, action: FixAction::Command { command } }
}

fn link(label: String, url: &str) -> BlockerFix {
    BlockerFix { label, action: FixAction::Url { url: url.into() } }
}

/// The card for a Mac with neither Xcode's simulators nor adb.
fn no_tools(tools: &Tools) -> Blocker {
    let mut fixes = vec![link(t!("Get Xcode", "Xcode 받기"), "https://developer.apple.com/xcode/")];
    if tools.brew {
        fixes.push(fix(t!("Install adb", "adb 설치"), "brew install --cask android-platform-tools".into()));
    }
    fixes.push(link(t!("Get Android platform tools", "Android 플랫폼 도구 받기"), "https://developer.android.com/tools/releases/platform-tools"));
    Blocker {
        id: "device-tools".into(),
        title: t!("No simulator or emulator tools on this Mac", "이 Mac에 시뮬레이터·에뮬레이터 도구가 없어요"),
        detail: t!("iOS simulators come with Xcode. Android emulators and devices need adb from the Android platform tools.", "iOS 시뮬레이터는 Xcode에 들어 있어요. Android 에뮬레이터와 기기는 Android 플랫폼 도구의 adb가 필요해요."),
        fixes,
        probe: None,
    }
}

/// The card for a simulator that can be seen but not touched: idb is missing.
fn no_idb(tools: &Tools) -> Blocker {
    let mut fixes = Vec::new();
    if tools.brew {
        fixes.push(fix(t!("Install idb", "idb 설치"), "brew tap facebook/fb && brew install idb-companion && python3 -m pip install --user fb-idb".into()));
    }
    fixes.push(link(t!("How to install idb", "idb 설치 방법"), "https://fbidb.io/docs/installation"));
    Blocker {
        id: "device-idb".into(),
        title: t!("`idb` isn’t installed", "`idb`가 설치돼 있지 않아요"),
        detail: t!("The simulator's screen shows without it, but taps, typing, buttons and the element tree go through idb.", "화면은 idb 없이도 보이지만, 탭·입력·버튼·요소 트리는 idb를 거쳐요."),
        fixes,
        probe: None,
    }
}

/// The card for tools that are there with nothing running: one fix per device that can be started.
fn nothing_booted(tools: &Tools, devices: &[DeviceInfo]) -> Blocker {
    let mut fixes: Vec<BlockerFix> = devices
        .iter()
        .filter(|d| d.platform == DevicePlatform::Ios && !d.booted)
        .filter(|d| d.name.starts_with("iPhone"))
        .chain(devices.iter().filter(|d| d.platform == DevicePlatform::Ios && !d.booted && !d.name.starts_with("iPhone")))
        .take(3)
        .map(|d| fix(t!("Boot {}", "{} 켜기", d.name), format!("xcrun simctl boot {}", d.id)))
        .collect();
    if let Some(emulator) = &tools.emulator {
        fixes.extend(tools.avds.iter().take(2).map(|avd| fix(t!("Start {avd}", "{avd} 켜기"), tl_core::android::start_command(&emulator.to_string_lossy(), avd))));
    }
    let detail = if fixes.is_empty() {
        t!("There is no simulator or virtual device to start yet. Add one in Xcode (Settings → Components) or in Android Studio's Device Manager, or plug in an Android device.", "아직 켤 시뮬레이터나 가상 기기가 없어요. Xcode(설정 → Components)나 Android Studio의 Device Manager에서 추가하거나 Android 기기를 연결해 주세요.")
    } else {
        t!("Booting starts it without a window; its screen shows here.", "창 없이 켜고 화면은 여기에 보여요.")
    };
    Blocker { id: "device-none-booted".into(), title: t!("No simulator or emulator is running", "켜진 시뮬레이터·에뮬레이터가 없어요"), detail, fixes, probe: None }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { format!("{}…", s.chars().take(max).collect::<String>()) }
}

fn at(x: f64, y: f64) -> String {
    format!("({x:.2}, {y:.2})")
}

/// App builds in a feature folder: `.app` bundles for the simulator and `.apk` files, newest folders first.
fn find_builds(dir: &Path) -> Vec<DeviceBuild> {
    const SKIP: [&str; 9] = ["node_modules", ".git", "Pods", ".gradle", ".expo", "DerivedData.noindex", "intermediates", ".threadline", "vendor"];
    let mut out = Vec::new();
    let mut queue: VecDeque<(PathBuf, u8)> = VecDeque::from([(dir.to_path_buf(), 0)]);
    let mut seen = 0;
    while let Some((folder, depth)) = queue.pop_front() {
        seen += 1;
        if seen > 4000 || out.len() >= 8 {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let rel = || path.strip_prefix(dir).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            if is_dir && name.ends_with(".app") {
                if path.join("Info.plist").is_file() && !rel().contains("iphoneos") {
                    out.push(DeviceBuild { path: rel(), name, platform: DevicePlatform::Ios });
                }
            } else if is_dir {
                if depth < 9 && !SKIP.contains(&name.as_str()) && !name.starts_with('.') {
                    queue.push_back((path, depth + 1));
                }
            } else if name.ends_with(".apk") {
                out.push(DeviceBuild { path: rel(), name, platform: DevicePlatform::Android });
            }
        }
    }
    out
}

impl Devices {
    /// `scratch` holds pictures in flight, screenshots and recordings.
    pub fn new(scratch: PathBuf, notify: Notify) -> Self {
        Self { scratch, slots: Mutex::default(), listed: Mutex::new(None), notify }
    }

    fn slot(&self, repo: &str, id: &str) -> Shared {
        lock(&self.slots).entry((repo.to_string(), id.to_string())).or_default().clone()
    }

    /// The tools and the devices they see, asked again after a moment.
    fn look(&self, again: bool) -> (Tools, Vec<DeviceInfo>) {
        let mut listed = lock(&self.listed);
        if !again
            && let Some((at, tools, devices)) = listed.as_ref()
            && at.elapsed() < LISTED_FOR
        {
            return (tools.clone(), devices.clone());
        }
        let tools = Tools::find();
        let devices = tools.devices();
        *listed = Some((Instant::now(), tools.clone(), devices.clone()));
        (tools, devices)
    }

    /// Where the tools are, as last found: taking a picture or sending a tap doesn't ask which devices there are again.
    fn tools(&self) -> Tools {
        if let Some((_, tools, _)) = lock(&self.listed).as_ref() {
            return tools.clone();
        }
        self.look(true).0
    }

    fn log(&self, repo: &str, id: &str, by: BrowserActor, kind: &str, target: Option<String>, result: Result<Option<String>, &str>) {
        let slot = self.slot(repo, id);
        {
            let mut s = lock(&slot);
            if s.log.len() >= LOG {
                s.log.pop_front();
            }
            let (ok, detail) = match result {
                Ok(d) => (true, d),
                Err(e) => (false, Some(e.lines().next().unwrap_or("").to_string())),
            };
            s.log.push_back(BrowserLogEntry { at_ms: now_ms(), by, kind: kind.into(), target, ok, detail });
        }
        (self.notify)(repo, id);
    }

    fn can(tools: &Tools, d: &DeviceInfo) -> DeviceCan {
        match d.platform {
            DevicePlatform::Ios => {
                let idb = tools.idb.is_some();
                DeviceCan { input: idb, rotate: false, pinch: false, volume: false, back: false, tree: idb }
            }
            DevicePlatform::Android => DeviceCan { input: true, rotate: true, pinch: false, volume: true, back: true, tree: true },
        }
    }

    /// The feature's device. Only with `look` are the tools asked what is there; without it this answers from what is already known.
    pub fn state(&self, repo: &str, id: &str, dir: &Path, look: bool) -> DeviceState {
        let slot = self.slot(repo, id);
        if !look {
            let s = lock(&slot);
            return DeviceState {
                attached: s.attached.as_ref().map(|a| a.info.clone()),
                you_control: s.you,
                agent_active: !s.you && now_ms() - s.agent_ms < ACTIVE_MS,
                log: s.log.iter().cloned().collect(),
                frame_seq: s.picture.as_ref().map_or(0, |p| p.seq),
                ..DeviceState::default()
            };
        }
        let (tools, devices) = self.look(false);
        let mut s = lock(&slot);
        if s.attached.as_ref().is_some_and(|a| !devices.iter().any(|d| d.id == a.info.id && d.booted)) {
            s.attached = None;
            s.picture = None;
            s.nodes.clear();
        }
        let attached = s.attached.as_ref().map(|a| a.info.clone());
        let mut needs = Vec::new();
        if tools.xcrun.is_none() && tools.adb.is_none() {
            needs.push(no_tools(&tools));
        } else if attached.is_none() && !devices.iter().any(|d| d.booted) {
            needs.push(nothing_booted(&tools, &devices));
        }
        let ios_in_use = attached.as_ref().map_or_else(|| devices.iter().any(|d| d.booted && d.platform == DevicePlatform::Ios), |a| a.platform == DevicePlatform::Ios);
        if ios_in_use && tools.idb.is_none() {
            needs.push(no_idb(&tools));
        }
        let builds = match (&attached, &s.builds) {
            (None, _) => Vec::new(),
            (Some(_), Some((at, list))) if at.elapsed() < Duration::from_secs(20) => list.clone(),
            (Some(_), _) => {
                let list = find_builds(dir);
                s.builds = Some((Instant::now(), list.clone()));
                list
            }
        };
        let platform = attached.as_ref().map(|a| a.platform);
        DeviceState {
            can: attached.as_ref().map(|a| Self::can(&tools, a)).unwrap_or_default(),
            builds: builds.into_iter().filter(|b| Some(b.platform) == platform).collect(),
            attached,
            devices,
            needs,
            you_control: s.you,
            agent_active: !s.you && now_ms() - s.agent_ms < ACTIVE_MS,
            log: s.log.iter().cloned().collect(),
            frame_seq: s.picture.as_ref().map_or(0, |p| p.seq),
            width: s.picture.as_ref().map_or(0, |p| p.width),
            height: s.picture.as_ref().map_or(0, |p| p.height),
            stream: None,
        }
    }

    fn attached(&self, slot: &Shared) -> Result<DeviceInfo, String> {
        lock(slot).attached.as_ref().map(|a| a.info.clone()).ok_or_else(|| "No device is attached. Attach one with: threadline device attach [name]".to_string())
    }

    /// Takes a picture now and keeps it when it differs from the last one.
    fn capture(&self, tools: &Tools, slot: &Shared, d: &DeviceInfo) -> Result<(), String> {
        let _ = std::fs::create_dir_all(&self.scratch);
        let bytes = tools.screenshot(d, &self.scratch)?;
        let (width, height) = device::image_size(&bytes).ok_or("The device answered with something that isn't a picture.")?;
        let mut s = lock(slot);
        if s.attached.as_ref().is_none_or(|a| a.info.id != d.id) {
            return Ok(());
        }
        match &mut s.picture {
            Some(p) if *p.bytes == bytes => p.at = Instant::now(),
            other => {
                let seq = other.as_ref().map_or(0, |p| p.seq) + 1;
                *other = Some(Picture { seq, bytes: Arc::new(bytes), width, height, at: Instant::now() });
            }
        }
        Ok(())
    }

    /// The screen's width and height in tap units as it is turned now.
    fn sides(&self, tools: &Tools, slot: &Shared, d: &DeviceInfo) -> Result<(f64, f64, bool), String> {
        if lock(slot).picture.as_ref().is_none_or(|p| p.at.elapsed() > FRESH) {
            self.capture(tools, slot, d)?;
        }
        let (known, picture) = {
            let s = lock(slot);
            (s.attached.as_ref().and_then(|a| a.sides), s.picture.as_ref().map(|p| (f64::from(p.width), f64::from(p.height))))
        };
        let (pw, ph) = picture.ok_or("The device has no picture yet.")?;
        let sides = match known.or_else(|| tools.screen(d)) {
            Some(s) => s,
            // Without a size from the tools, a phone's picture is three pixels to a point on iOS and one to one on Android.
            None if d.platform == DevicePlatform::Ios => (pw.min(ph) / 3.0, pw.max(ph) / 3.0),
            None => (pw.min(ph), pw.max(ph)),
        };
        if let Some(a) = lock(slot).attached.as_mut() {
            a.sides = Some(sides);
        }
        Ok((sides.0, sides.1, pw > ph))
    }

    fn units(&self, tools: &Tools, slot: &Shared, d: &DeviceInfo, x: f64, y: f64) -> Result<(f64, f64), String> {
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return Err(format!("Positions go from 0 to 1 from the top left; {} is outside the screen.", at(x, y)));
        }
        let (short, long, landscape) = self.sides(tools, slot, d)?;
        Ok(device::to_units(x, y, short, long, landscape))
    }

    fn pick(devices: &[DeviceInfo], wanted: Option<&str>) -> Result<DeviceInfo, String> {
        let booted: Vec<&DeviceInfo> = devices.iter().filter(|d| d.booted).collect();
        let Some(wanted) = wanted.map(str::trim).filter(|w| !w.is_empty()) else {
            return match booted.as_slice() {
                [one] => Ok((*one).clone()),
                [] => Err("No simulator or emulator is running. Ask the person to boot one in the feature's Device pane; agents don't boot devices.".into()),
                many => Err(format!("{} devices are running. Name one: {}.", many.len(), many.iter().map(|d| format!("\"{}\"", d.name)).collect::<Vec<_>>().join(", "))),
            };
        };
        let lower = wanted.to_lowercase();
        let found = devices.iter().find(|d| d.id.eq_ignore_ascii_case(wanted)).or_else(|| devices.iter().find(|d| d.name.eq_ignore_ascii_case(wanted))).or_else(|| booted.iter().copied().find(|d| d.name.to_lowercase().contains(&lower)));
        match found {
            Some(d) if d.booted => Ok(d.clone()),
            Some(d) => Err(format!("{} is shut down. Ask the person to boot it in the feature's Device pane; agents don't boot devices.", d.name)),
            None => Err(format!("No device named {wanted}. threadline device list shows them.")),
        }
    }

    /// Runs a command from an agent or from the pane, and logs it.
    pub fn run(&self, repo: &str, id: &str, cmd: &DeviceCmd, by: BrowserActor, dir: &Path) -> Result<DeviceReply, String> {
        let slot = self.slot(repo, id);
        let drives = !cmd.reads_only();
        if by == BrowserActor::Agent && drives && lock(&slot).you {
            return Err("The person took over this device. Wait for them to hand it back, or ask them; looking (snapshot, screenshot, wait) still works.".into());
        }
        if by == BrowserActor::Agent && drives {
            lock(&slot).agent_ms = now_ms();
            (self.notify)(repo, id);
        }
        let result = self.execute(repo, id, &slot, cmd, dir);
        if !matches!(cmd, DeviceCmd::List | DeviceCmd::Snapshot { .. }) {
            let (target, outcome) = match &result {
                Ok((_, target)) => (target.clone(), Ok(None)),
                Err(e) => (None, Err(e.as_str())),
            };
            self.log(repo, id, by, cmd.kind(), target, outcome);
        }
        result.map(|(reply, _)| reply)
    }

    fn execute(&self, repo: &str, id: &str, slot: &Shared, cmd: &DeviceCmd, dir: &Path) -> Result<(DeviceReply, Option<String>), String> {
        let done = |text: String, data: Value, target: Option<String>| Ok((DeviceReply { text, data }, target));
        let (tools, devices) = self.look(matches!(cmd, DeviceCmd::List | DeviceCmd::Attach { .. }));
        match cmd {
            DeviceCmd::List => {
                let current = lock(slot).attached.as_ref().map(|a| a.info.id.clone());
                let mut text = String::new();
                for d in &devices {
                    let state = if current.as_deref() == Some(&d.id) { "attached" } else if d.booted { "booted" } else { "shut down" };
                    text.push_str(&format!("{:<10} {:<8} {}  {}  {}\n", state, if d.platform == DevicePlatform::Ios { "ios" } else { "android" }, d.id, d.name, d.os));
                }
                if text.is_empty() {
                    text = "No simulators, emulators or devices on this Mac.\n".into();
                }
                done(text, json!({ "devices": devices, "attached": current }), None)
            }
            DeviceCmd::Attach { device } => {
                let info = Self::pick(&devices, device.as_deref())?;
                {
                    let mut s = lock(slot);
                    if s.attached.as_ref().is_none_or(|a| a.info.id != info.id) {
                        s.picture = None;
                        s.nodes.clear();
                        s.builds = None;
                    }
                    s.attached = Some(Attached { info: info.clone(), sides: None });
                }
                let _ = self.capture(&tools, slot, &info);
                let can = Self::can(&tools, &info);
                let note = if can.input { "Take a snapshot to see what is on screen." } else { "idb isn't installed, so you can look (screenshot) and open URLs, but not tap or type." };
                done(format!("Attached {} ({}). {note}", info.name, if info.os.is_empty() { info.id.as_str() } else { info.os.as_str() }), json!({ "device": info, "can": can }), Some(info.name.clone()))
            }
            DeviceCmd::Detach => {
                let mut s = lock(slot);
                let was = s.attached.take().map(|a| a.info.name);
                s.picture = None;
                s.nodes.clear();
                done("Detached. The device keeps running.".into(), Value::Null, was)
            }
            DeviceCmd::Tap { target, x, y, hold_ms } => {
                let d = self.attached(slot)?;
                let hold = hold_ms.map(|ms| ms.clamp(300, 10_000));
                let ((ux, uy), what) = match (target.as_deref().map(str::trim).filter(|t| !t.is_empty()), x, y) {
                    (Some(target), _, _) => {
                        let by_ref = tl_core::agent_browser::parse_ref(target).is_some();
                        let known = lock(slot).nodes.clone();
                        let nodes = if by_ref && !known.is_empty() { known } else { tools.tree(&d)? };
                        let node = device::find_node(&nodes, target).ok_or_else(|| format!("Nothing on screen matches {target}. Take a snapshot again; refs change when the screen does."))?;
                        (node.center(), format!("{} \"{}\"", node.role, clip(&node.label, 40)))
                    }
                    (None, Some(x), Some(y)) => (self.units(&tools, slot, &d, *x, *y)?, at(*x, *y)),
                    _ => return Err("Say where: an element (e3 or its label), or x and y from 0 to 1.".into()),
                };
                tools.tap(&d, ux, uy, hold)?;
                done(format!("{} {what}.", if hold.is_some() { "Pressed and held" } else { "Tapped" }), json!({ "x": ux, "y": uy }), Some(what))
            }
            DeviceCmd::Swipe { x1, y1, x2, y2, duration_ms } => {
                let d = self.attached(slot)?;
                let from = self.units(&tools, slot, &d, *x1, *y1)?;
                let to = self.units(&tools, slot, &d, *x2, *y2)?;
                tools.swipe(&d, from, to, duration_ms.unwrap_or(300).clamp(50, 5000))?;
                let what = format!("{} → {}", at(*x1, *y1), at(*x2, *y2));
                done(format!("Swiped {what}."), json!({ "from": [from.0, from.1], "to": [to.0, to.1] }), Some(what))
            }
            DeviceCmd::Pinch { .. } => {
                self.attached(slot)?;
                Err("idb and adb send one finger at a time, so a pinch can't be done from here. Use the app's own zoom controls, or ask the person.".into())
            }
            DeviceCmd::Type { text } => {
                let d = self.attached(slot)?;
                if text.is_empty() || text.len() > 2000 {
                    return Err("Type between 1 and 2000 characters at a time.".into());
                }
                tools.text(&d, text)?;
                done(format!("Typed {} characters.", text.chars().count()), Value::Null, Some(format!("\"{}\"", clip(text, 40))))
            }
            DeviceCmd::Button { name } => {
                let d = self.attached(slot)?;
                let name = name.trim().to_lowercase().replace([' ', '-'], "_");
                tools.button(&d, &name)?;
                done(format!("Pressed {name}."), Value::Null, Some(name))
            }
            DeviceCmd::Rotate { to } => {
                let d = self.attached(slot)?;
                let (_, _, now) = self.sides(&tools, slot, &d)?;
                let landscape = match to.as_deref().map(str::trim) {
                    None | Some("") => !now,
                    Some("landscape" | "left" | "right") => true,
                    Some("portrait") => false,
                    Some(other) => return Err(format!("Rotate to portrait or landscape, not {other}.")),
                };
                tools.rotate(&d, landscape)?;
                let what = if landscape { "landscape" } else { "portrait" };
                done(format!("Turned to {what}."), json!({ "orientation": what }), Some(what.into()))
            }
            DeviceCmd::OpenUrl { url } => {
                let d = self.attached(slot)?;
                if !device::openable_url(url) {
                    return Err(format!("{url} isn't an address a device can open. Use https://… or an app link like myapp://path."));
                }
                tools.open_url(&d, url)?;
                done(format!("Opened {url}."), Value::Null, Some(clip(url, 80)))
            }
            DeviceCmd::Install { path } => {
                let d = self.attached(slot)?;
                let file = if Path::new(path).is_absolute() { PathBuf::from(path) } else { dir.join(path) };
                let wanted = if d.platform == DevicePlatform::Ios { ".app" } else { ".apk" };
                if !file.exists() || !path.trim_end_matches('/').ends_with(wanted) {
                    return Err(format!("{path} isn't a {wanted} build that exists. Build the app first."));
                }
                tools.install(&d, &file)?;
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let app = if d.platform == DevicePlatform::Ios { tools.bundle_id(&file) } else { None };
                match &app {
                    Some(bundle) => {
                        tools.launch(&d, bundle)?;
                        done(format!("Installed {name} and started {bundle}."), json!({ "installed": path, "launched": bundle }), Some(name))
                    }
                    None => done(format!("Installed {name}. Start it with: threadline device launch <app id>"), json!({ "installed": path }), Some(name)),
                }
            }
            DeviceCmd::Launch { app } => {
                let d = self.attached(slot)?;
                if !device::app_id(app) {
                    return Err(format!("{app} isn't a bundle id or package name, like com.acme.shop."));
                }
                tools.launch(&d, app)?;
                done(format!("Started {app}."), Value::Null, Some(app.clone()))
            }
            DeviceCmd::Screenshot { path } => {
                let d = self.attached(slot)?;
                self.capture(&tools, slot, &d)?;
                let (bytes, width, height) = lock(slot).picture.as_ref().map(|p| (p.bytes.clone(), p.width, p.height)).ok_or("The device has no picture yet.")?;
                let ext = if bytes.starts_with(&[0xFF, 0xD8]) { "jpg" } else { "png" };
                let file = match path {
                    Some(p) => PathBuf::from(p),
                    None => self.scratch.join(format!("{id}-{}.{ext}", now_ms())),
                };
                if let Some(parent) = file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                std::fs::write(&file, bytes.as_slice()).map_err(|e| format!("Couldn't save {}: {e}", file.display()))?;
                let shown = file.display().to_string();
                done(format!("Saved a {width}×{height} screenshot to {shown}"), json!({ "path": shown, "width": width, "height": height }), Some(shown.clone()))
            }
            DeviceCmd::Record { path, seconds } => {
                let d = self.attached(slot)?;
                let seconds = seconds.unwrap_or(5).clamp(1, 30);
                let file = match path {
                    Some(p) => PathBuf::from(p),
                    None => self.scratch.join(format!("{id}-{}.mp4", now_ms())),
                };
                if let Some(parent) = file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                tools.record(&d, &file, seconds)?;
                let shown = file.display().to_string();
                done(format!("Recorded {seconds} s to {shown}"), json!({ "path": shown, "seconds": seconds }), Some(shown.clone()))
            }
            DeviceCmd::Snapshot { interactive } => {
                let d = self.attached(slot)?;
                let nodes = tools.tree(&d)?;
                let (short, long, landscape) = self.sides(&tools, slot, &d).unwrap_or((0.0, 0.0, false));
                let (w, h) = if landscape { (long, short) } else { (short, long) };
                let head = format!("{} · {}{w:.0}×{h:.0} {}, {}\n", d.name, if d.os.is_empty() { String::new() } else { format!("{} · ", d.os) }, if d.platform == DevicePlatform::Ios { "points" } else { "pixels" }, if landscape { "landscape" } else { "portrait" });
                let text = format!("{head}{}", device::snapshot_text(&nodes, *interactive));
                let count = nodes.len();
                lock(slot).nodes = nodes;
                done(text, json!({ "elements": count, "width": w, "height": h, "landscape": landscape }), None)
            }
            DeviceCmd::Wait { text, gone, timeout_ms } => {
                let d = self.attached(slot)?;
                let (want, present) = match (text.as_deref().filter(|t| !t.is_empty()), gone.as_deref().filter(|t| !t.is_empty())) {
                    (Some(t), _) => (t, true),
                    (None, Some(g)) => (g, false),
                    _ => return Err("Say what to wait for: text that shows, or text that goes away.".into()),
                };
                let limit = Duration::from_millis(u64::from(timeout_ms.unwrap_or(10_000).clamp(200, 60_000)));
                let started = Instant::now();
                loop {
                    if device::has_text(&tools.tree(&d)?, want) == present {
                        let what = format!("\"{}\"{}", clip(want, 40), if present { "" } else { " to go" });
                        return done(format!("{} after {:.1} s.", if present { "It shows" } else { "It is gone" }, started.elapsed().as_secs_f64()), json!({ "met": true }), Some(what));
                    }
                    if started.elapsed() >= limit {
                        return Err(format!("\"{want}\" {} after {} s. Take a snapshot to see what is on screen.", if present { "didn't show" } else { "is still there" }, limit.as_secs()));
                    }
                    std::thread::sleep(Duration::from_millis(400));
                }
            }
        }
        .inspect(|_| (self.notify)(repo, id))
    }

    /// Taps and typing from the person on the live picture; using it takes over from the agent.
    pub fn input(&self, repo: &str, id: &str, input: &DeviceInput) -> Result<(), String> {
        let slot = self.slot(repo, id);
        let d = self.attached(&slot)?;
        let tools = self.tools();
        lock(&slot).you = true;
        let (kind, target, result) = match input {
            DeviceInput::Tap { x, y } => ("tap", at(*x, *y), self.units(&tools, &slot, &d, *x, *y).and_then(|(ux, uy)| tools.tap(&d, ux, uy, None))),
            DeviceInput::LongPress { x, y } => ("long_press", at(*x, *y), self.units(&tools, &slot, &d, *x, *y).and_then(|(ux, uy)| tools.tap(&d, ux, uy, Some(800)))),
            DeviceInput::Swipe { x1, y1, x2, y2, ms } => {
                let both = self.units(&tools, &slot, &d, *x1, *y1).and_then(|from| Ok((from, self.units(&tools, &slot, &d, *x2, *y2)?)));
                ("swipe", format!("{} → {}", at(*x1, *y1), at(*x2, *y2)), both.and_then(|(from, to)| tools.swipe(&d, from, to, (*ms).clamp(50, 5000))))
            }
            DeviceInput::Text { text } => ("type", format!("\"{}\"", clip(text, 40)), tools.text(&d, text)),
            DeviceInput::Key { key } => ("button", key.to_lowercase(), tools.button(&d, &key.to_lowercase())),
        };
        self.log(repo, id, BrowserActor::You, kind, Some(target), result.as_ref().map(|_| None).map_err(String::as_str));
        result
    }

    pub fn control(&self, repo: &str, id: &str, you: bool) {
        let slot = self.slot(repo, id);
        let changed = {
            let mut s = lock(&slot);
            let changed = s.you != you;
            s.you = you;
            changed
        };
        if changed {
            self.log(repo, id, BrowserActor::You, if you { "take_over" } else { "hand_back" }, None, Ok(None));
        }
    }

    /// The newest picture after `after`; asking keeps pictures coming.
    pub fn frame(self: &Arc<Self>, repo: &str, id: &str, after: u64) -> Option<DeviceFrame> {
        let slot = self.slot(repo, id);
        let start = {
            let mut s = lock(&slot);
            s.attached.as_ref()?;
            s.watched = Some(Instant::now());
            !std::mem::replace(&mut s.capturing, true)
        };
        if start {
            let me = Arc::downgrade(self);
            let watched = slot.clone();
            std::thread::spawn(move || {
                loop {
                    let Some(devices) = me.upgrade() else { break };
                    let d = {
                        let mut s = lock(&watched);
                        match (&s.attached, s.watched) {
                            (Some(a), Some(at)) if at.elapsed() < UNWATCHED => a.info.clone(),
                            _ => {
                                s.capturing = false;
                                break;
                            }
                        }
                    };
                    let _ = devices.capture(&devices.tools(), &watched, &d);
                    drop(devices);
                    std::thread::sleep(BETWEEN_PICTURES);
                }
            });
        }
        let s = lock(&slot);
        let p = s.picture.as_ref().filter(|p| p.seq > after)?;
        let mime = if p.bytes.starts_with(&[0xFF, 0xD8]) { "image/jpeg" } else { "image/png" };
        Some(DeviceFrame { seq: p.seq, mime: mime.into(), base64: base64::engine::general_purpose::STANDARD.encode(p.bytes.as_slice()), width: p.width, height: p.height })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, name: &str, booted: bool) -> DeviceInfo {
        DeviceInfo { id: id.into(), name: name.into(), platform: DevicePlatform::Ios, os: "iOS 26.0".into(), booted, simulated: true }
    }

    #[test]
    fn picks_the_only_booted_device_or_the_one_named() {
        let list = vec![dev("A1", "iPhone 17 Pro", true), dev("B2", "iPad Air", false)];
        assert_eq!(Devices::pick(&list, None).map(|d| d.id), Ok("A1".into()));
        assert_eq!(Devices::pick(&list, Some("iphone 17 pro")).map(|d| d.id), Ok("A1".into()));
        assert_eq!(Devices::pick(&list, Some("17 pro")).map(|d| d.id), Ok("A1".into()));
        assert!(Devices::pick(&list, Some("iPad Air")).is_err_and(|e| e.contains("shut down") && e.contains("agents don't boot")));
        assert!(Devices::pick(&list, Some("Pixel")).is_err_and(|e| e.contains("No device named")));
        let two = vec![dev("A1", "iPhone 17 Pro", true), dev("C3", "iPhone 17", true)];
        assert!(Devices::pick(&two, None).is_err_and(|e| e.contains("2 devices are running")));
        assert!(Devices::pick(&[dev("B2", "iPad Air", false)], None).is_err_and(|e| e.contains("agents don't boot")));
    }

    #[test]
    fn cards_offer_to_boot_and_install_and_never_more_than_asked() {
        let tools = Tools { brew: true, ..Tools::default() };
        let none = no_tools(&tools);
        assert!(none.fixes.iter().any(|f| matches!(&f.action, FixAction::Command { command } if command.contains("android-platform-tools"))));
        let list = vec![dev("B2", "iPad Air", false), dev("D4", "iPhone 17", false), dev("A1", "iPhone 17 Pro", true)];
        let card = nothing_booted(&tools, &list);
        let commands: Vec<&str> = card.fixes.iter().filter_map(|f| if let FixAction::Command { command } = &f.action { Some(command.as_str()) } else { None }).collect();
        assert_eq!(commands, ["xcrun simctl boot D4", "xcrun simctl boot B2"]);
        assert!(nothing_booted(&tools, &[]).fixes.is_empty());
        assert!(matches!(&no_idb(&tools).fixes[0].action, FixAction::Command { command } if command.contains("idb-companion")));
        assert!(matches!(&no_idb(&Tools::default()).fixes[0].action, FixAction::Url { .. }));
    }

    #[test]
    fn finds_simulator_and_android_builds_in_a_folder() {
        let dir = std::env::temp_dir().join(format!("tl-device-builds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("ios/build/Build/Products/Debug-iphonesimulator/Pocket.app");
        std::fs::create_dir_all(&app).expect("app");
        std::fs::write(app.join("Info.plist"), "<plist/>").expect("plist");
        let phone = dir.join("ios/build/Build/Products/Release-iphoneos/Pocket.app");
        std::fs::create_dir_all(&phone).expect("device app");
        std::fs::write(phone.join("Info.plist"), "<plist/>").expect("plist");
        let apk = dir.join("android/app/build/outputs/apk/debug");
        std::fs::create_dir_all(&apk).expect("apk dir");
        std::fs::write(apk.join("app-debug.apk"), b"PK").expect("apk");
        std::fs::create_dir_all(dir.join("node_modules/x/y.app")).expect("ignored");
        let mut found: Vec<(String, DevicePlatform)> = find_builds(&dir).into_iter().map(|b| (b.path, b.platform)).collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(found, [("android/app/build/outputs/apk/debug/app-debug.apk".to_string(), DevicePlatform::Android), ("ios/build/Build/Products/Debug-iphonesimulator/Pocket.app".to_string(), DevicePlatform::Ios)]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
