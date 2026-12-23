use crate::t;
use serde::{Deserialize, Serialize};

/// Something on the Mac a run needs that isn't there: Docker off, a simulator shut down, a CLI missing, a port taken.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Blocker {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    /// The first one is the main way out.
    #[serde(default)]
    pub fixes: Vec<BlockerFix>,
    /// How to tell it has cleared; without one it clears when a fix command succeeds.
    #[serde(default)]
    pub probe: Option<Probe>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BlockerFix {
    pub label: String,
    pub action: FixAction,
}

/// What a fix does. Nothing here runs without the person pressing it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FixAction {
    Command { command: String },
    OpenApp { app: String },
    Url { url: String },
    /// Shown to copy and run by hand, for a command whose folder or effects aren't known.
    Copy { command: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Probe {
    Docker,
    Simulator {
        #[serde(default)]
        device: Option<String>,
    },
    Emulator,
    /// The Android SDK's command-line tools.
    AndroidSdk,
    /// A package of the Android SDK: `adb` (platform-tools) or `emulator`.
    AndroidTool { name: String },
    /// An Android virtual device to start.
    Avd,
    Cli { name: String },
    Port { port: u16 },
    /// The helper idb drives a simulator through, listening on `/tmp/idb/<udid>_companion.sock`.
    IdbCompanion {
        #[serde(default)]
        udid: Option<String>,
    },
}

/// What a probe saw on the Mac just now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProbeState {
    Ready,
    /// Installed and not running.
    Stopped,
    Missing,
    /// A port another program is listening on.
    Taken { pid: u32, process: String },
    #[default]
    Unknown,
}

/// What the probes need to pick a fix: what is installed to fix it with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MachineFacts {
    pub brew: bool,
    pub docker_app: bool,
    /// A simulator to boot when the text named none: its id and name.
    pub simulator: Option<(String, String)>,
    /// An Android virtual device to start, with the emulator's path.
    pub emulator: Option<(String, String)>,
    /// Where idb keeps its companions' sockets; `/tmp/idb` when empty.
    pub idb_dir: String,
    pub android: crate::android::AndroidFacts,
}

/// A fix started from a card, as the card shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FixProgress {
    pub label: String,
    /// What runs, in words a person can check.
    pub command: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    pub running: bool,
    /// Set once the command ended.
    pub ok: Option<bool>,
    pub output: String,
}

/// A blocker as it is now on this Mac.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BlockerView {
    pub blocker: Blocker,
    pub state: ProbeState,
    pub cleared: bool,
    pub fixing: Option<FixProgress>,
    /// The repository chose to fix this one without asking.
    pub auto: bool,
    /// How long to wait after a fix before calling it stuck, in seconds.
    pub wait_s: u32,
}

/// One entry of `needs` in a journey command's `manifest.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Need {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub fix: Option<NeedFix>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NeedFix {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub open_app: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    /// Kept for the format; every fix asks first.
    #[serde(default)]
    pub confirm: Option<bool>,
}

/// The probe a need's id names: `docker`, `simulator`, `emulator`, `cli:<name>` or `port:<n>`.
pub fn probe_for_id(id: &str) -> Option<Probe> {
    let id = id.trim().to_lowercase();
    if id == "docker" || id.starts_with("docker-") {
        return Some(Probe::Docker);
    }
    if id == "simulator" || id == "ios-simulator" {
        return Some(Probe::Simulator { device: None });
    }
    if id == "emulator" || id == "android-emulator" {
        return Some(Probe::Emulator);
    }
    if id == "android-sdk" {
        return Some(Probe::AndroidSdk);
    }
    if id == "avd" || id == "android-avd" {
        return Some(Probe::Avd);
    }
    if let Some(name) = id.strip_prefix("android:").filter(|n| matches!(*n, "adb" | "emulator")) {
        return Some(Probe::AndroidTool { name: name.to_string() });
    }
    if id == "idb-companion" || id == "idb_companion" {
        return Some(Probe::IdbCompanion { udid: None });
    }
    if let Some(name) = id.strip_prefix("cli:").filter(|n| is_tool_name(n)) {
        return Some(Probe::Cli { name: name.to_string() });
    }
    id.strip_prefix("port:").and_then(|p| p.parse().ok()).map(|port| Probe::Port { port })
}

impl Need {
    pub fn into_blocker(self) -> Option<Blocker> {
        let id = self.id.trim().to_string();
        if id.is_empty() || self.title.trim().is_empty() {
            return None;
        }
        let fixes = self
            .fix
            .and_then(|f| {
                let label = f.label.trim().to_string();
                let action = match (f.command.filter(|c| !c.trim().is_empty()), f.open_app.filter(|a| !a.trim().is_empty()), f.url.filter(|u| u.starts_with("https://"))) {
                    (Some(command), _, _) => FixAction::Command { command },
                    (None, Some(app), _) => FixAction::OpenApp { app },
                    (None, None, Some(url)) => FixAction::Url { url },
                    _ => return None,
                };
                Some(BlockerFix { label: if label.is_empty() { t!("Fix it", "해결") } else { label }, action })
            })
            .into_iter()
            .collect();
        Some(Blocker { probe: probe_for_id(&id), id, title: self.title.trim().to_string(), detail: self.detail.trim().to_string(), fixes })
    }
}

/// What a failure's text points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    Docker { needed_by: Option<String> },
    Cli(String),
    Simulator { device: Option<String> },
    Emulator,
    Port(u16),
    IdbCompanion { udid: Option<String> },
    /// A line from a harness that couldn't get something ready: what, why, and what to do.
    Prepare { label: String, why: String, fix: Option<String> },
}

const DOCKER_OFF: [&str; 8] = [
    "cannot connect to the docker daemon",
    "is the docker daemon running",
    "docker daemon is not running",
    "failed to connect to the docker api",
    "docker desktop is not running",
    "docker.sock: connect",
    "docker가 꺼져",
    "docker desktop 이 켜져",
];
const SIM_OFF: [&str; 6] = ["no devices are booted", "unable to lookup in current state: shutdown", "device is not booted", "invalid device state", "시뮬레이터가 다시 꺼짐", "시뮬레이터가 꺼져"];
const EMU_OFF: [&str; 3] = ["no devices/emulators found", "error: no devices found", "adb: device offline"];
const PORT_TAKEN: [&str; 5] = ["eaddrinuse", "address already in use", "is already in use", "is in use", "already running on port"];
/// Tools the run itself may print as missing that are better named by what they belong to.
const NOT_TOOLS: [&str; 6] = ["sh", "zsh", "bash", "env", "exec", "then"];

pub fn is_tool_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

/// `sh: 1: ./e2e/run.sh: not found` is a script that isn't in the repository, not a program to install.
fn names_a_file(line: &str) -> bool {
    line.split(": not found").next().and_then(|l| l.rsplit(": ").next()).is_some_and(|name| name.contains('/'))
}

fn missing_tool(line: &str) -> Option<String> {
    let lower = line.to_lowercase();
    let word_after = |key: &str| lower.find(key).map(|i| lower[i + key.len()..].trim_start().split(|c: char| c.is_whitespace() || c == ':' || c == '\'' || c == '"').next().unwrap_or("").to_string());
    let word_before = |key: &str| {
        lower.find(key).map(|i| {
            let head = lower[..i].trim_end().trim_end_matches(':');
            head.rsplit(|c: char| c.is_whitespace() || c == ':' || c == '/').next().unwrap_or("").to_string()
        })
    };
    let name = word_after("command not found:")
        .or_else(|| word_before(": command not found"))
        .or_else(|| word_before(": not found").filter(|_| lower.starts_with("sh:") || lower.contains("sh: 1:")).filter(|_| !names_a_file(&lower)))
        .or_else(|| lower.find("spawn ").and_then(|i| lower[i + 6..].split_whitespace().take(2).collect::<Vec<_>>().get(..2).filter(|w| w[1] == "enoent").map(|w| w[0].to_string())))
        .or_else(|| lower.strip_prefix("env: ").and_then(|r| r.strip_suffix(": no such file or directory")).map(str::to_string))
        .or_else(|| (lower.contains("명령이 없음") || lower.contains("명령을 찾을 수 없")).then(|| lower.split_whitespace().find(|w| is_tool_name(w)).unwrap_or("").to_string()))?;
    let name = name.trim_matches(|c: char| c == '`' || c == '\'' || c == '"').to_string();
    (is_tool_name(&name) && !NOT_TOOLS.contains(&name.as_str())).then_some(name)
}

fn port_in(line: &str) -> Option<u16> {
    let lower = line.to_lowercase();
    let after_colon = lower.rsplit(':').next().and_then(|tail| tail.trim().split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse::<u16>().ok());
    let after_port = lower.split("port").nth(1).and_then(|tail| tail.trim_start().split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse::<u16>().ok());
    after_port.or(after_colon).filter(|p| *p >= 80)
}

fn udid_in(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_hexdigit() || c == '-')).find(|w| {
        let parts: Vec<usize> = w.split('-').map(str::len).collect();
        parts == [8, 4, 4, 4, 12]
    }).map(str::to_string)
}

fn backticked(text: &str) -> Option<String> {
    let mut parts = text.split('`');
    parts.next()?;
    parts.next().map(str::trim).filter(|c| !c.is_empty()).map(str::to_string)
}

fn hint_in(line: &str) -> Option<Hint> {
    let lower = line.to_lowercase();
    if DOCKER_OFF.iter().any(|k| lower.contains(k)) {
        return Some(Hint::Docker { needed_by: None });
    }
    if SIM_OFF.iter().any(|k| lower.contains(k)) {
        return Some(Hint::Simulator { device: udid_in(line) });
    }
    if EMU_OFF.iter().any(|k| lower.contains(k)) {
        return Some(Hint::Emulator);
    }
    if lower.contains("_companion.sock") || lower.contains("command failed: idb ") || (lower.contains("idb") && lower.contains("connection refused")) {
        return Some(Hint::IdbCompanion { udid: udid_in(line) });
    }
    if let Some(name) = missing_tool(line) {
        return Some(if name == "docker" { Hint::Docker { needed_by: None } } else { Hint::Cli(name) });
    }
    if lower.contains("xcrun: error: unable to find utility") || lower.contains("xcode-select: error") {
        return Some(Hint::Cli("xcrun".into()));
    }
    if PORT_TAKEN.iter().any(|k| lower.contains(k)) {
        return port_in(line).map(Hint::Port);
    }
    None
}

/// The feature-qa harness: `FAIL <label>을(를) 준비하지 못함: <why> — <fix>`.
fn prepare_line(line: &str) -> Option<Hint> {
    const KEY: &str = "준비하지 못함:";
    let at = line.find(KEY)?;
    let label = line[..at].trim().trim_start_matches("FAIL").trim().trim_end_matches("을(를)").trim().to_string();
    let rest = line[at + KEY.len()..].trim();
    let (why, fix) = match rest.split_once(" — ") {
        Some((w, f)) => (w.trim().to_string(), Some(f.trim().to_string())),
        None => (rest.to_string(), None),
    };
    if let Some(Hint::Docker { .. }) = hint_in(&why) {
        return Some(Hint::Docker { needed_by: Some(label) });
    }
    if let Some(h) = hint_in(&why).filter(|h| !matches!(h, Hint::Port(_))) {
        return Some(h);
    }
    Some(Hint::Prepare { label, why, fix })
}

/// What a failed run's output points at, most specific first and each once.
pub fn detect(text: &str) -> Vec<Hint> {
    let mut found: Vec<Hint> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let Some(h) = prepare_line(line).or_else(|| hint_in(line)) else { continue };
        let same = |a: &Hint| match (a, &h) {
            (Hint::Docker { .. }, Hint::Docker { .. }) | (Hint::Simulator { .. }, Hint::Simulator { .. }) | (Hint::Emulator, Hint::Emulator) | (Hint::IdbCompanion { .. }, Hint::IdbCompanion { .. }) => true,
            _ => *a == h,
        };
        match found.iter_mut().find(|a| same(a)) {
            Some(Hint::Docker { needed_by }) if needed_by.is_none() => {
                if let Hint::Docker { needed_by: by } = &h {
                    needed_by.clone_from(by);
                }
            }
            Some(_) => {}
            None => found.push(h),
        }
    }
    found
}

/// How to install a CLI Threadline knows: a Homebrew or other command, and a page about it.
pub fn install_for(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "maestro" => ("curl -fsSL \"https://get.maestro.mobile.dev\" | bash", "https://maestro.mobile.dev"),
        "gh" => ("brew install gh", "https://cli.github.com"),
        "glab" => ("brew install glab", "https://gitlab.com/gitlab-org/cli"),
        "op" => ("brew install 1password-cli", "https://developer.1password.com/docs/cli/get-started/"),
        "doppler" => ("brew install dopplerhq/cli/doppler", "https://docs.doppler.com/docs/install-cli"),
        "adb" => ("brew install --cask android-platform-tools", "https://developer.android.com/tools/releases/platform-tools"),
        "xcrun" | "simctl" => ("xcode-select --install", "https://developer.apple.com/xcode/"),
        "idb" | "idb_companion" => ("brew install facebook/fb/idb-companion", "https://fbidb.io"),
        "claude" => ("npm install -g @anthropic-ai/claude-code", "https://docs.anthropic.com/en/docs/claude-code"),
        "codex" => ("npm install -g @openai/codex", "https://github.com/openai/codex"),
        "node" | "npm" | "npx" => ("brew install node", "https://nodejs.org"),
        "pnpm" => ("npm install -g pnpm", "https://pnpm.io/installation"),
        "yarn" => ("npm install -g yarn", "https://yarnpkg.com"),
        "ffmpeg" => ("brew install ffmpeg", "https://ffmpeg.org"),
        "flyctl" | "fly" => ("brew install flyctl", "https://fly.io/docs/flyctl/install/"),
        "daytona" => ("brew install daytonaio/cli/daytona", "https://www.daytona.io/docs"),
        _ => return None,
    })
}

const DOCKER_URL: &str = "https://www.docker.com/products/docker-desktop/";

fn needs_brew(command: &str) -> bool {
    command.starts_with("brew ")
}

/// The card for a probe as the Mac is now. `detail` says what needed it.
pub fn blocker_for(probe: &Probe, state: &ProbeState, facts: &MachineFacts, needed_by: Option<&str>) -> Blocker {
    let mut b = Blocker { probe: Some(probe.clone()), ..Blocker::default() };
    match probe {
        Probe::Docker => {
            b.id = "docker".into();
            b.detail = match needed_by {
                Some(by) => t!("{by} needs it.", "{by}에 필요해요."),
                None => t!("This run needs Docker.", "이 실행에 Docker가 필요해요."),
            };
            if *state == ProbeState::Missing {
                b.title = t!("Docker isn’t installed", "Docker가 설치돼 있지 않아요");
                if facts.brew {
                    b.fixes.push(BlockerFix { label: t!("Install with Homebrew", "Homebrew로 설치"), action: FixAction::Command { command: "brew install --cask docker".into() } });
                }
                b.fixes.push(BlockerFix { label: t!("Get Docker Desktop", "Docker Desktop 받기"), action: FixAction::Url { url: DOCKER_URL.into() } });
            } else {
                b.title = t!("Docker Desktop is off", "Docker Desktop이 꺼져 있어요");
                b.fixes.push(if facts.docker_app {
                    BlockerFix { label: t!("Start Docker", "Docker 켜기"), action: FixAction::OpenApp { app: "Docker".into() } }
                } else {
                    BlockerFix { label: t!("Start Docker", "Docker 켜기"), action: FixAction::Copy { command: "colima start".into() } }
                });
            }
        }
        Probe::Simulator { device } => {
            b.id = "simulator".into();
            let target = device.clone().map(|d| (d.clone(), d)).or_else(|| facts.simulator.clone());
            b.title = t!("The simulator is off", "시뮬레이터가 꺼져 있어요");
            b.detail = t!("It shuts down when its window is closed. Start it again and keep the window open.", "창을 닫으면 꺼져요. 다시 켜고 창은 열어 두세요.");
            if let Some((id, _)) = target {
                b.fixes.push(BlockerFix { label: t!("Start it again", "다시 켜기"), action: FixAction::Command { command: format!("xcrun simctl boot {id} 2>/dev/null; open -a Simulator") } });
            } else {
                b.fixes.push(BlockerFix { label: t!("Open Simulator", "Simulator 열기"), action: FixAction::OpenApp { app: "Simulator".into() } });
            }
        }
        Probe::Emulator => {
            b.id = "emulator".into();
            b.title = t!("No Android emulator is running", "Android 에뮬레이터가 꺼져 있어요");
            b.detail = t!("The run needs a device that adb can see.", "adb가 볼 수 있는 기기가 필요해요.");
            let a = &facts.android;
            let start = facts.emulator.clone().or_else(|| Some((a.avds.first()?.clone(), a.emulator.clone()?)));
            if let Some((avd, emulator)) = start {
                b.detail = t!("The run needs a device that adb can see. It starts without a window; its screen shows in the run panel.", "adb가 볼 수 있는 기기가 필요해요. 창 없이 켜고 화면은 실행 패널에 보여요.");
                b.fixes.push(BlockerFix { label: t!("Start {avd}", "{avd} 켜기"), action: FixAction::Command { command: crate::android::start_command(&emulator, &avd) } });
            }
        }
        Probe::AndroidSdk => {
            b.id = "android-sdk".into();
            b.title = t!("The Android SDK isn’t installed", "Android SDK가 설치돼 있지 않아요");
            b.detail = t!("Map runs on Android need its command-line tools: adb, the emulator and a system image.", "Android 지도 실행에는 명령줄 도구(adb, 에뮬레이터, 시스템 이미지)가 필요해요.");
            if facts.brew {
                b.fixes.push(BlockerFix { label: t!("Install with Homebrew", "Homebrew로 설치"), action: FixAction::Command { command: "brew install --cask android-commandlinetools".into() } });
            }
            b.fixes.push(BlockerFix { label: t!("How to install", "설치 방법"), action: FixAction::Url { url: "https://developer.android.com/studio#command-line-tools-only".into() } });
        }
        Probe::AndroidTool { name } => {
            let a = &facts.android;
            let package = if name == "adb" { "platform-tools" } else { "emulator" };
            b.id = format!("android:{name}");
            b.title = if name == "adb" { t!("`adb` isn’t installed", "`adb`가 설치돼 있지 않아요") } else { t!("The Android emulator isn’t installed", "Android 에뮬레이터가 설치돼 있지 않아요") };
            b.detail = t!("It comes with the Android SDK as the `{package}` package.", "Android SDK의 `{package}` 패키지에 들어 있어요.");
            if let Some(sdkmanager) = &a.sdkmanager {
                b.fixes.push(BlockerFix { label: t!("Install", "설치"), action: FixAction::Command { command: crate::android::install_command(sdkmanager, a.sdk.as_deref(), package) } });
            } else if name == "adb" && facts.brew {
                b.fixes.push(BlockerFix { label: t!("Install with Homebrew", "Homebrew로 설치"), action: FixAction::Command { command: "brew install --cask android-platform-tools".into() } });
            }
            b.fixes.push(BlockerFix { label: t!("How to install", "설치 방법"), action: FixAction::Url { url: "https://developer.android.com/tools".into() } });
        }
        Probe::Avd => {
            b.id = "avd".into();
            b.title = t!("No Android virtual device yet", "Android 가상 기기가 아직 없어요");
            b.detail = t!("Threadline makes a Pixel 7 on Android 15 called {name}. The system image is about 1.5 GB.", "Android 15 Pixel 7 기기({name})을(를) 만들어요. 시스템 이미지는 약 1.5GB예요.", name = crate::android::AVD_NAME);
            if let Some(command) = crate::android::create_avd_command(&facts.android) {
                b.fixes.push(BlockerFix { label: t!("Create it", "만들기"), action: FixAction::Command { command } });
            }
            b.fixes.push(BlockerFix { label: t!("About virtual devices", "가상 기기 안내"), action: FixAction::Url { url: "https://developer.android.com/studio/run/managing-avds".into() } });
        }
        Probe::Cli { name } => {
            b.id = format!("cli:{name}");
            b.title = t!("`{name}` isn’t installed", "`{name}`이(가) 설치돼 있지 않아요");
            b.detail = t!("The run called {name} and this Mac doesn’t have it.", "실행이 {name}을(를) 불렀는데 이 Mac에 없어요.");
            if let Some((command, url)) = install_for(name) {
                if !needs_brew(command) || facts.brew {
                    b.fixes.push(BlockerFix { label: t!("Install", "설치"), action: FixAction::Command { command: command.into() } });
                }
                b.fixes.push(BlockerFix { label: t!("How to install", "설치 방법"), action: FixAction::Url { url: url.into() } });
            }
        }
        Probe::IdbCompanion { udid } => {
            b.id = "idb-companion".into();
            b.title = t!("The simulator’s control helper isn’t running", "시뮬레이터 제어 도우미가 꺼져 있어요");
            b.detail = t!("idb drives the simulator through idb_companion, and it stopped.", "idb는 idb_companion으로 시뮬레이터를 다루는데, 이게 멈췄어요.");
            if let Some(id) = udid.clone().or_else(|| facts.simulator.as_ref().map(|s| s.0.clone())) {
                let dir = if facts.idb_dir.is_empty() { "/tmp/idb" } else { facts.idb_dir.as_str() };
                let sock = format!("{dir}/{id}_companion.sock");
                b.fixes.push(BlockerFix {
                    label: t!("Start it", "켜기"),
                    action: FixAction::Command { command: format!("mkdir -p '{dir}' && rm -f '{sock}' && nohup idb_companion --udid {id} --grpc-domain-sock '{sock}' >/dev/null 2>&1 &") },
                });
            }
        }
        Probe::Port { port } => {
            b.id = format!("port:{port}");
            match state {
                ProbeState::Taken { pid, process } => {
                    b.title = t!("Port {port} is taken by {process}", "{port}번 포트를 {process}이(가) 쓰고 있어요");
                    b.detail = t!("Stopping {process} (pid {pid}) frees it.", "{process}(pid {pid})을(를) 멈추면 포트가 비어요.");
                    b.fixes.push(BlockerFix { label: t!("Stop {process}", "{process} 멈추기"), action: FixAction::Command { command: format!("kill {pid}") } });
                }
                _ => {
                    b.title = t!("Port {port} was taken", "{port}번 포트가 사용 중이었어요");
                    b.detail = t!("Another program was listening on it when the run started.", "실행할 때 다른 프로그램이 쓰고 있었어요.");
                }
            }
        }
    }
    b
}

/// What a probe checks, named plainly, for a list where it may be ready.
pub fn probe_name(probe: &Probe) -> String {
    match probe {
        Probe::Docker => "Docker Desktop".into(),
        Probe::Simulator { .. } => t!("Simulator", "시뮬레이터"),
        Probe::Emulator => t!("Android emulator", "Android 에뮬레이터"),
        Probe::AndroidSdk => "Android SDK".into(),
        Probe::AndroidTool { name } => format!("`{name}`"),
        Probe::Avd => t!("Android virtual device", "Android 가상 기기"),
        Probe::Cli { name } => format!("`{name}`"),
        Probe::Port { port } => t!("Port {port}", "{port}번 포트"),
        Probe::IdbCompanion { .. } => t!("Simulator control helper (idb_companion)", "시뮬레이터 제어 도우미(idb_companion)"),
    }
}

/// The card for a harness line that couldn't get something ready. `journey` is the run's command, which completes a fix the line only sketched, like `ctl.mjs … down`.
pub fn prepare_blocker(label: &str, why: &str, fix: Option<&str>, journey: Option<&str>) -> Blocker {
    let id = format!("prepare:{}", label.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase());
    let title = t!("{label} isn’t ready", "{label} 준비 안 됨");
    let command = fix.and_then(backticked);
    let Some(sketch) = command.as_deref().filter(|c| is_sketch(c)) else {
        let mut detail = why.to_string();
        if let Some(f) = fix {
            detail.push_str(" — ");
            detail.push_str(f);
        }
        let fixes = command.map(|command| BlockerFix { label: t!("Copy the command", "명령 복사"), action: FixAction::Copy { command } }).into_iter().collect();
        return Blocker { id, title, detail, fixes, probe: None };
    };
    match journey.and_then(|j| complete_sketch(sketch, j)) {
        Some(command) => Blocker { id, title, detail: why.to_string(), fixes: vec![BlockerFix { label: t!("Fix it and run again", "고친 뒤 다시 실행"), action: FixAction::Command { command } }], probe: None },
        None => Blocker { id, title, detail: format!("{why}\n{}", t!("Its harness gave only part of the fix. Fix it by hand, then run again.", "하네스가 해결 명령 일부만 알려 줌. 직접 고친 뒤 다시 실행")), fixes: Vec::new(), probe: None },
    }
}

fn is_sketch(command: &str) -> bool {
    command.contains('…') || command.contains("...")
}

/// Shell words with where each ends in `text`; quotes stay part of their word.
fn words(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => {
                quote = None;
                word.push(c);
            }
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                word.push(c);
            }
            (None, c) if c.is_whitespace() => {
                if !word.is_empty() {
                    out.push((std::mem::take(&mut word), i));
                }
            }
            (None, c) => word.push(c),
        }
    }
    if !word.is_empty() {
        out.push((word, text.len()));
    }
    out
}

/// `ctl.mjs … down` against `cd app && node qa/ctl.mjs "maps" run home`: the same script and arguments, with `down` for `run home`.
pub fn complete_sketch(sketch: &str, journey: &str) -> Option<String> {
    let (head, tail) = sketch.split_once('…').or_else(|| sketch.split_once("..."))?;
    let anchor = head.split_whitespace().last()?;
    let tail = tail.trim();
    if tail.is_empty() || is_sketch(tail) {
        return None;
    }
    let mut kept: Vec<&str> = Vec::new();
    for segment in journey.split("&&").map(str::trim) {
        let ws = words(segment);
        let Some(at) = ws.iter().position(|(w, _)| w == anchor || w.ends_with(&format!("/{anchor}"))) else {
            if segment.starts_with("cd ") || segment.starts_with("export ") {
                kept.push(segment);
            }
            continue;
        };
        let plain = |w: &str| w.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && !w.contains('/') && !w.contains('=');
        let after = &ws[at + 1..];
        let verb = after.iter().position(|(w, _)| w == "run").or_else(|| after.iter().position(|(w, _)| plain(w))).unwrap_or(after.len());
        let end = if verb == 0 { ws[at].1 } else { after[verb - 1].1 };
        kept.push(segment[..end].trim_end());
        let mut line = kept.join(" && ");
        line.push(' ');
        line.push_str(tail);
        return Some(line);
    }
    None
}

/// The probe a hint is checked with.
pub fn hint_probe(h: &Hint) -> Option<Probe> {
    Some(match h {
        Hint::Docker { .. } => Probe::Docker,
        Hint::Cli(name) => Probe::Cli { name: name.clone() },
        Hint::Simulator { device } => Probe::Simulator { device: device.clone() },
        Hint::Emulator => Probe::Emulator,
        Hint::Port(p) => Probe::Port { port: *p },
        Hint::IdbCompanion { udid } => Probe::IdbCompanion { udid: udid.clone() },
        Hint::Prepare { .. } => return None,
    })
}

/// Whether the state means the run can go now.
pub fn clear(probe: &Probe, state: &ProbeState) -> bool {
    match probe {
        Probe::Port { .. } => !matches!(state, ProbeState::Taken { .. }),
        _ => *state == ProbeState::Ready,
    }
}

/// How long a started fix may take before the card calls it stuck.
pub fn wait_for(probe: Option<&Probe>) -> u32 {
    match probe {
        Some(Probe::Docker | Probe::Simulator { .. } | Probe::Emulator) => 120,
        Some(Probe::IdbCompanion { .. }) => 30,
        Some(Probe::Cli { .. } | Probe::AndroidSdk | Probe::AndroidTool { .. }) => 600,
        Some(Probe::Avd) => 1200,
        _ => 30,
    }
}

/// How a fix reads on the card: the command, or what opens.
pub fn describe(action: &FixAction) -> String {
    match action {
        FixAction::Command { command } | FixAction::Copy { command } => command.clone(),
        FixAction::OpenApp { app } => format!("open -a \"{app}\""),
        FixAction::Url { url } => url.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_docker_off_and_missing_from_plain_output() {
        let off = "Error: Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?";
        assert_eq!(detect(off), vec![Hint::Docker { needed_by: None }]);
        assert_eq!(detect("zsh: command not found: docker"), vec![Hint::Docker { needed_by: None }]);
        assert_eq!(detect("sh: docker: command not found\nsh: docker: command not found"), vec![Hint::Docker { needed_by: None }], "once");
    }

    #[test]
    fn reads_missing_tools_ports_and_devices() {
        assert_eq!(detect("zsh: command not found: maestro"), vec![Hint::Cli("maestro".into())]);
        assert_eq!(detect("sh: glab: command not found"), vec![Hint::Cli("glab".into())]);
        assert_eq!(detect("sh: 1: maestro: not found"), vec![Hint::Cli("maestro".into())]);
        assert!(detect("sh: 1: ./e2e/run.sh: not found").is_empty(), "a script of the repository");
        assert_eq!(detect("Error: spawn op ENOENT"), vec![Hint::Cli("op".into())]);
        assert_eq!(detect("env: node: No such file or directory"), vec![Hint::Cli("node".into())]);
        assert_eq!(detect("Error: listen EADDRINUSE: address already in use :::3000"), vec![Hint::Port(3000)]);
        assert_eq!(detect("Port 5173 is already in use"), vec![Hint::Port(5173)]);
        assert_eq!(detect("Something is already running on port 8081."), vec![Hint::Port(8081)]);
        let sim = "An error was encountered processing the command (domain=com.apple.CoreSimulator.SimError, code=405):\nUnable to lookup in current state: Shutdown 1B2C3D4E-1111-2222-3333-444455556666";
        assert_eq!(detect(sim), vec![Hint::Simulator { device: Some("1B2C3D4E-1111-2222-3333-444455556666".into()) }]);
        assert_eq!(detect("adb: error: no devices/emulators found"), vec![Hint::Emulator]);
        let idb = "앱을 띄우지 못함: Command failed: idb ui describe-all --udid 2FAD0000-1111-2222-3333-444455556666 --json";
        assert_eq!(detect(idb), vec![Hint::IdbCompanion { udid: Some("2FAD0000-1111-2222-3333-444455556666".into()) }]);
        crate::i18n::set_korean(false);
        let b = blocker_for(&Probe::IdbCompanion { udid: Some("2FAD0000-1111-2222-3333-444455556666".into()) }, &ProbeState::Stopped, &MachineFacts::default(), None);
        assert!(matches!(&b.fixes[0].action, FixAction::Command { command } if command.contains("idb_companion --udid 2FAD0000-1111-2222-3333-444455556666 --grpc-domain-sock '/tmp/idb/2FAD0000-1111-2222-3333-444455556666_companion.sock'")));
        assert!(detect("2 tests failed\nexpected 3, got 0").is_empty(), "an ordinary failure is not a blocker");
    }

    #[test]
    fn reads_the_feature_qa_prepare_line() {
        let line = "FAIL MySQL(3306)을(를) 준비하지 못함: Docker가 꺼져 있음 — Docker Desktop 이 켜져 있는지 본다";
        assert_eq!(detect(line), vec![Hint::Docker { needed_by: Some("MySQL(3306)".into()) }]);
        let build = "FAIL 시뮬레이터의 MoneyMinder 개발 빌드을(를) 준비하지 못함: 개발 빌드가 깔려 있지 않음 — 저장소의 mobile 에서 `npx expo run:ios --device \"iPhone 17 Pro\"` 로 한 번 깐다(10분쯤)";
        let found = detect(build);
        let Some(Hint::Prepare { label, why, fix }) = found.first() else { panic!("{found:?}") };
        assert_eq!((label.as_str(), why.as_str()), ("시뮬레이터의 MoneyMinder 개발 빌드", "개발 빌드가 깔려 있지 않음"));
        let b = prepare_blocker(label, why, fix.as_deref(), None);
        assert_eq!(b.fixes.first().map(|f| f.action.clone()), Some(FixAction::Copy { command: "npx expo run:ios --device \"iPhone 17 Pro\"".into() }));
        assert_eq!(detect("FAIL 시뮬레이터(iPhone 17 Pro)을(를) 준비하지 못함: 시뮬레이터가 다시 꺼짐 — 창을 둔 채 다시 실행"), vec![Hint::Simulator { device: None }]);
    }

    #[test]
    fn a_sketched_fix_is_completed_from_the_journey_command() {
        crate::i18n::set_korean(false);
        let line = "FAIL 앱 개발 서버 Metro(8081)을(를) 준비하지 못함: 응답 없음 — `ctl.mjs … down` 뒤 다시 돌린다";
        let Some(Hint::Prepare { label, why, fix }) = detect(line).into_iter().next() else { panic!("no prepare hint") };
        let journey = "cd mobile && FOO=1 node harness/_scripts/feature-qa/ctl.mjs \"/Users/me/qa maps\" run home";
        let b = prepare_blocker(&label, &why, fix.as_deref(), Some(journey));
        assert_eq!(b.fixes.first().map(|f| f.action.clone()), Some(FixAction::Command { command: "cd mobile && FOO=1 node harness/_scripts/feature-qa/ctl.mjs \"/Users/me/qa maps\" down".into() }));
        assert!(!b.detail.contains('…'));
        let lost = prepare_blocker(&label, &why, fix.as_deref(), Some("npm test"));
        assert!(lost.fixes.is_empty() && !lost.detail.contains("ctl.mjs"), "{lost:?}");
        assert_eq!(complete_sketch("ctl.mjs ... down", "node qa/ctl.mjs maps/ run a && echo done").as_deref(), Some("node qa/ctl.mjs maps/ down"));
        assert_eq!(complete_sketch("ctl.mjs … ", "node ctl.mjs run a"), None);
    }

    #[test]
    fn docker_cards_follow_the_mac() {
        crate::i18n::set_korean(false);
        let facts = MachineFacts { brew: true, docker_app: true, ..MachineFacts::default() };
        let off = blocker_for(&Probe::Docker, &ProbeState::Stopped, &facts, Some("The MySQL step"));
        assert_eq!(off.title, "Docker Desktop is off");
        assert_eq!(off.detail, "The MySQL step needs it.");
        assert_eq!(off.fixes[0].action, FixAction::OpenApp { app: "Docker".into() });
        let missing = blocker_for(&Probe::Docker, &ProbeState::Missing, &facts, None);
        assert_eq!(missing.id, off.id, "one card that changes as Docker is installed and started");
        assert_eq!(missing.fixes.iter().map(|f| f.label.as_str()).collect::<Vec<_>>(), vec!["Install with Homebrew", "Get Docker Desktop"]);
        let no_brew = blocker_for(&Probe::Docker, &ProbeState::Missing, &MachineFacts::default(), None);
        assert_eq!(no_brew.fixes.len(), 1, "no Homebrew, no brew command");
    }

    #[test]
    fn ports_and_tools_name_their_fix() {
        crate::i18n::set_korean(false);
        let taken = blocker_for(&Probe::Port { port: 3000 }, &ProbeState::Taken { pid: 42, process: "node".into() }, &MachineFacts::default(), None);
        assert_eq!(taken.fixes[0].action, FixAction::Command { command: "kill 42".into() });
        assert!(clear(&Probe::Port { port: 3000 }, &ProbeState::Ready));
        assert!(!clear(&Probe::Port { port: 3000 }, &ProbeState::Taken { pid: 42, process: "node".into() }));
        let maestro = blocker_for(&Probe::Cli { name: "maestro".into() }, &ProbeState::Missing, &MachineFacts::default(), None);
        assert!(matches!(&maestro.fixes[0].action, FixAction::Command { command } if command.contains("get.maestro.mobile.dev")));
        let unknown = blocker_for(&Probe::Cli { name: "acme".into() }, &ProbeState::Missing, &MachineFacts::default(), None);
        assert!(unknown.fixes.is_empty(), "no guessing an install command");
    }

    #[test]
    fn manifest_needs_become_cards() {
        let need: Need = serde_json::from_str(r#"{"id":"docker","title":"Docker is off","detail":"MySQL needs it","fix":{"label":"Start Docker","open_app":"Docker","confirm":true}}"#).expect("reads");
        let b = need.into_blocker().expect("card");
        assert_eq!(b.probe, Some(Probe::Docker));
        assert_eq!(b.fixes[0].action, FixAction::OpenApp { app: "Docker".into() });
        let build: Need = serde_json::from_str(r#"{"id":"dev-build","title":"The dev build isn't installed","fix":{"label":"Install it","command":"cd mobile && npx expo run:ios"}}"#).expect("reads");
        let b = build.into_blocker().expect("card");
        assert_eq!(b.probe, None);
        assert_eq!(b.fixes[0].action, FixAction::Command { command: "cd mobile && npx expo run:ios".into() });
        let bad: Need = serde_json::from_str(r#"{"id":"x","title":"X","fix":{"url":"javascript:alert(1)"}}"#).expect("reads");
        assert!(bad.into_blocker().expect("card").fixes.is_empty(), "only https links");
        assert_eq!(probe_for_id("port:5432"), Some(Probe::Port { port: 5432 }));
        assert_eq!(probe_for_id("cli:maestro"), Some(Probe::Cli { name: "maestro".into() }));
    }

    #[test]
    fn android_cards_install_create_and_start_without_a_window() {
        let a = crate::android::AndroidFacts {
            sdk: Some("/sdk".into()),
            sdkmanager: Some("/sdk/cmdline-tools/latest/bin/sdkmanager".into()),
            avdmanager: Some("/sdk/cmdline-tools/latest/bin/avdmanager".into()),
            emulator: Some("/sdk/emulator/emulator".into()),
            avds: vec!["Pixel_7".into()],
            abi: "arm64-v8a".into(),
            ..Default::default()
        };
        let facts = MachineFacts { brew: true, android: a, ..MachineFacts::default() };
        let cmd = |b: &Blocker| match &b.fixes[0].action {
            FixAction::Command { command } => command.clone(),
            other => panic!("{other:?}"),
        };
        let sdk = blocker_for(&Probe::AndroidSdk, &ProbeState::Missing, &facts, None);
        assert_eq!(cmd(&sdk), "brew install --cask android-commandlinetools");
        let no_brew = blocker_for(&Probe::AndroidSdk, &ProbeState::Missing, &MachineFacts::default(), None);
        assert!(matches!(no_brew.fixes[0].action, FixAction::Url { .. }));
        let adb = blocker_for(&Probe::AndroidTool { name: "adb".into() }, &ProbeState::Missing, &facts, None);
        assert_eq!((adb.id.as_str(), cmd(&adb).as_str()), ("android:adb", "yes | '/sdk/cmdline-tools/latest/bin/sdkmanager' --sdk_root='/sdk' 'platform-tools'"));
        assert!(cmd(&blocker_for(&Probe::Avd, &ProbeState::Missing, &facts, None)).contains("create avd -n threadline_api35"));
        let start = blocker_for(&Probe::Emulator, &ProbeState::Stopped, &facts, None);
        assert!(cmd(&start).contains("-avd Pixel_7 -no-window"), "{}", cmd(&start));
        assert_eq!(probe_for_id("android:emulator"), Some(Probe::AndroidTool { name: "emulator".into() }));
        assert_eq!(probe_for_id("android-sdk"), Some(Probe::AndroidSdk));
    }
}