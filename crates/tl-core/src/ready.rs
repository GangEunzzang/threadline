use crate::blocker::{complete_sketch, detect, NeedFix, Probe, ProbeState};
use crate::evidence::RunScope;
use crate::ids::FeatureId;
use crate::t;
use serde::{Deserialize, Serialize};

/// What the runs wait for before they start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReadyGoal {
    Screen { screen: String },
    All { scope: RunScope },
    Feature {
        feature: FeatureId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        screen: Option<String>,
    },
    /// Run all stopped on a screen that hit something on the Mac; it runs that screen again and goes on.
    Resume { screen: String, name: String },
    /// One run stopped on something on the Mac; it runs again once that is fixed.
    Again { screen: String, name: String, feature: Option<FeatureId> },
}

/// What a fix that asks first changes, which decides whether a setting can say yes for the person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReadyAsk {
    /// Starts or restarts something already here, or stops this project's own server elsewhere.
    #[default]
    Fix,
    /// Puts new software on the Mac.
    Install,
    /// Only the person decides, such as stopping a program that isn't this project's.
    Always,
}

/// What getting ready may do without asking, per repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReadySettings {
    #[serde(default = "yes")]
    pub fix_without_asking: bool,
    #[serde(default)]
    pub install_without_asking: bool,
}

fn yes() -> bool {
    true
}

impl Default for ReadySettings {
    fn default() -> Self {
        Self { fix_without_asking: true, install_without_asking: false }
    }
}

impl ReadySettings {
    pub fn allows(&self, kind: ReadyAsk) -> bool {
        match kind {
            ReadyAsk::Fix => self.fix_without_asking,
            ReadyAsk::Install => self.install_without_asking,
            ReadyAsk::Always => false,
        }
    }
}

/// A fix getting ready started, kept so the person sees what was done on their Mac.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReadyNote {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub fix: String,
    /// The item as it was named when the fix started.
    pub item: String,
    /// Done by the setting, not by a yes.
    pub auto: bool,
    pub took_s: Option<u32>,
    /// Set once it came up or gave up.
    pub ok: Option<bool>,
}

/// Commands that put new software on the Mac, as opposed to starting what is already here.
pub fn installs(command: &str) -> bool {
    let c = command.to_lowercase();
    const WORDS: [&str; 13] = ["brew install", "brew reinstall", "brew upgrade", "--cask", "| sh", "| bash", "|sh", "|bash", "npm install -g", "npm i -g", "pipx install", "gem install", "cargo install"];
    WORDS.iter().any(|w| c.contains(w)) || c.contains("pip install") || c.contains("go install") || c.contains("softwareupdate")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReadyStatus {
    Ready,
    /// Starts once what it depends on is up.
    Waiting,
    Starting,
    /// It asks first, or nothing here can fix it.
    NeedsYou,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReadyItem {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub status: ReadyStatus,
    /// Fixing it changes something that is the person's: starting Docker Desktop, installing a tool, stopping a program.
    pub consent: bool,
    #[serde(default)]
    pub ask: ReadyAsk,
    /// It asks first, but the repository's setting said yes.
    #[serde(default)]
    pub auto: bool,
    /// What the fix is called and what it runs.
    pub fix: Option<String>,
    pub command: Option<String>,
    /// A page to get it from, when nothing here can install it.
    pub link: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub started_ms: Option<i64>,
    pub wait_s: u32,
    pub output: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReadyPhase {
    Starting,
    Asking,
    Stuck,
    Ready,
}

/// Getting the Mac ready for a run: every item it needs and how each stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReadyView {
    pub goal: ReadyGoal,
    pub phase: ReadyPhase,
    pub items: Vec<ReadyItem>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    /// The person said yes to the fixes that ask first.
    pub consented: bool,
    pub error: Option<String>,
    /// What was started, oldest first.
    #[serde(default)]
    pub log: Vec<ReadyNote>,
}

/// Whether the runs can go now, with the queue showing what is being got ready otherwise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReadyAnswer {
    pub go: bool,
    pub queue: crate::evidence::QueueView,
}

/// A program holding a port a run needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PortHolder {
    pub pid: u32,
    pub process: String,
    pub command: String,
    pub dir: Option<String>,
}

/// What the holder is, in the words people use for it.
pub fn holder_name(h: &PortHolder) -> String {
    let c = h.command.to_lowercase();
    if c.contains("expo start") || c.contains("react-native start") || c.contains("metro") {
        "Metro".into()
    } else if c.contains("vite") {
        "Vite".into()
    } else if c.contains("next dev") || c.contains("next-server") {
        "Next.js".into()
    } else if h.process.is_empty() {
        format!("pid {}", h.pid)
    } else {
        h.process.clone()
    }
}

/// A folder as `~/…/parent/name`, short enough for one line.
pub fn short_dir(dir: &str, home: &str) -> String {
    let rel = match dir.strip_prefix(home).filter(|_| !home.is_empty()) {
        Some(rest) => format!("~{rest}"),
        None => dir.to_string(),
    };
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() <= 3 {
        return rel;
    }
    let head = if rel.starts_with('~') { "~" } else { "" };
    format!("{head}/…/{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
}

/// "Metro from ~/…/MoneyMinder/nautilus holds 8081".
pub fn holder_title(h: &PortHolder, port: u16, home: &str) -> String {
    let name = holder_name(h);
    match h.dir.as_deref() {
        Some(d) => {
            let dir = short_dir(d, home);
            t!("{name} from {dir} holds {port}", "{dir}의 {name}이(가) {port}번 포트 사용 중")
        }
        None => {
            let pid = h.pid;
            t!("{name} (pid {pid}) holds {port}", "{name}(pid {pid})이(가) {port}번 포트 사용 중")
        }
    }
}

/// The folder a project's command runs from: what it changed into, below the checkout.
pub fn checkout_of(dir: &str, top: &str) -> bool {
    dir == top || dir.starts_with(&format!("{}/", top.trim_end_matches('/')))
}

/// What a harness's `ready --json` printed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct HarnessReport {
    #[serde(default)]
    pub items: Vec<HarnessItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct HarnessItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub consent: bool,
    /// Seconds it may take to come up once started.
    #[serde(default)]
    pub wait: Option<u32>,
    #[serde(default)]
    pub fix: Option<NeedFix>,
    /// False when nothing can start it for the person, such as another project's server on its port.
    #[serde(default)]
    pub fixable: Option<bool>,
    /// The port it serves on, so whoever holds it can be named.
    #[serde(default)]
    pub port: Option<u16>,
    /// It runs, but from older code than the checkout's.
    #[serde(default)]
    pub stale: Option<HarnessStale>,
}

/// A service started from an older commit, or a dev build installed before native files changed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct HarnessStale {
    /// `service` restarts it; `build` rebuilds and reinstalls the app.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub changed: u32,
}

/// What a stale item says and what its fix is called.
pub fn stale_words(s: &HarnessStale) -> (String, String) {
    let (from, to, n) = (s.from.as_str(), s.to.as_str(), s.changed);
    if s.kind == "build" {
        let files = s.files.iter().map(|f| f.rsplit('/').next().unwrap_or(f)).collect::<Vec<_>>().join(", ");
        let detail = if files.is_empty() {
            t!("The installed build is from {from}; native files changed since.", "설치된 빌드는 {from} 기준. 이후 네이티브 파일 변경")
        } else {
            t!("The installed build is from {from}; native files changed since: {files}.", "설치된 빌드는 {from} 기준. 이후 네이티브 파일 변경: {files}")
        };
        return (detail, t!("Rebuild and install", "다시 빌드해 설치"));
    }
    let detail = match n {
        0 => t!("Started from {from}; the code is now {to}.", "{from}에서 켜짐. 지금 코드는 {to}"),
        1 => t!("Started from {from}; the code is now {to}, 1 file changed.", "{from}에서 켜짐. 지금 코드는 {to}, 파일 1개 바뀜"),
        _ => t!("Started from {from}; the code is now {to}, {n} files changed.", "{from}에서 켜짐. 지금 코드는 {to}, 파일 {n}개 바뀜"),
    };
    (detail, t!("Restart on the latest code", "최신 코드로 다시 켜기"))
}

/// The last JSON object line of the output, so log lines before it don't matter.
pub fn parse_report(output: &str) -> Option<HarnessReport> {
    output.lines().rev().map(str::trim).filter(|l| l.starts_with('{')).find_map(|l| serde_json::from_str(l).ok())
}

/// A feature-qa journey command with its verb swapped, such as `ready --json` or `prepare` for `run home`.
pub fn harness_command(journey: &str, verb: &str) -> Option<String> {
    if !journey.contains("ctl.mjs") {
        return None;
    }
    complete_sketch(&format!("ctl.mjs … {verb}"), journey)
}

/// Programs a command starts, so a missing one is found before the run.
pub fn programs(command: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for segment in command.split("&&").flat_map(|s| s.split("||")).flat_map(|s| s.split(';')) {
        let first = segment.split_whitespace().find(|w| !w.contains('='));
        let Some(word) = first.map(|w| w.trim_matches(|c| c == '"' || c == '\'' || c == '(')) else { continue };
        if matches!(word, "cd" | "export" | "sh" | "bash" | "zsh" | "env" | "exec" | "echo" | "test" | "true" | "false" | "[" | "if" | "then" | "set") {
            continue;
        }
        if crate::blocker::is_tool_name(word) && !out.iter().any(|w| w == word) {
            out.push(word.to_string());
        }
    }
    out
}

/// What a fix that asks first changes: installing when the tool is missing or the command installs, never a stray port's program.
pub fn ask_kind(probe: Option<&Probe>, state: &ProbeState, command: Option<&str>) -> ReadyAsk {
    match probe {
        Some(Probe::Port { .. }) => ReadyAsk::Always,
        Some(Probe::AndroidSdk | Probe::AndroidTool { .. } | Probe::Avd) => ReadyAsk::Install,
        Some(Probe::Cli { .. } | Probe::Simulator { .. } | Probe::IdbCompanion { .. }) if *state == ProbeState::Missing => ReadyAsk::Install,
        _ if command.is_some_and(installs) => ReadyAsk::Install,
        _ => ReadyAsk::Fix,
    }
}

/// Whether fixing it asks first. Starting Docker Desktop, installing and stopping a program do; helpers a run owns don't.
pub fn asks_first(probe: Option<&Probe>, state: &ProbeState, harness_says: bool) -> bool {
    match probe {
        Some(Probe::Docker | Probe::Cli { .. } | Probe::Port { .. } | Probe::AndroidSdk | Probe::AndroidTool { .. } | Probe::Avd) => true,
        Some(Probe::Simulator { .. } | Probe::IdbCompanion { .. }) => *state == ProbeState::Missing,
        Some(Probe::Emulator) => false,
        None => harness_says,
    }
}

/// How long an item may take to come up once its fix started.
pub fn wait_for(id: &str, probe: Option<&Probe>, harness: Option<u32>) -> u32 {
    if let Some(s) = harness.filter(|s| *s > 0) {
        return s;
    }
    if probe.is_some() {
        return crate::blocker::wait_for(probe);
    }
    let id = id.to_lowercase();
    if id.contains("metro") || id.contains("bundle") {
        180
    } else if id.contains("build") {
        900
    } else {
        120
    }
}

const CONNECTION: [&str; 9] = ["econnrefused", "econnreset", "connection refused", "connection reset", "socket hang up", "statuscode.unavailable", "failed to connect to", "연결이 거절", "연결이 끊"];

/// A connection that dropped or was refused: worth waiting and trying again before calling it a failure.
pub fn connection_error(text: &str) -> bool {
    let lower = text.to_lowercase();
    CONNECTION.iter().any(|k| lower.contains(k))
}

/// A run that failed because something on the Mac wasn't there or answering, not because the app did the wrong thing.
pub fn environment_failure(text: &str, needs: bool) -> bool {
    needs || !detect(text).is_empty() || connection_error(text)
}

/// Where the whole list stands: ready when every item is; asking when the rest waits on the person.
pub fn phase_of(items: &[ReadyItem]) -> ReadyPhase {
    let any = |s: ReadyStatus| items.iter().any(|i| i.status == s);
    if items.iter().all(|i| i.status == ReadyStatus::Ready) {
        ReadyPhase::Ready
    } else if any(ReadyStatus::Starting) || any(ReadyStatus::Waiting) && !any(ReadyStatus::NeedsYou) && !any(ReadyStatus::Failed) {
        ReadyPhase::Starting
    } else if any(ReadyStatus::NeedsYou) {
        ReadyPhase::Asking
    } else {
        ReadyPhase::Stuck
    }
}

/// A fix that was started for an item, as the item sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixState {
    pub started_ms: i64,
    pub running: bool,
    /// Set once the command ended.
    pub ok: Option<bool>,
    /// Tries left after this one, for a fix that failed on something passing.
    pub retries_left: u32,
}

/// What decides an item's status apart from its fix.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemFacts {
    pub ready: bool,
    pub can_fix: bool,
    pub asks: bool,
    /// Something it depends on isn't ready yet.
    pub behind: bool,
    pub wait_s: u32,
}

/// How one item stands now; `now` counts from when its fix started.
pub fn status_of(item: ItemFacts, consented: bool, fix: Option<FixState>, now: i64) -> ReadyStatus {
    let ItemFacts { ready, can_fix, asks, behind, wait_s } = item;
    if ready {
        return ReadyStatus::Ready;
    }
    if !can_fix || (asks && !consented) {
        return ReadyStatus::NeedsYou;
    }
    let Some(f) = fix else { return if behind { ReadyStatus::Waiting } else { ReadyStatus::Starting } };
    let late = now - f.started_ms > i64::from(wait_s) * 1000;
    match (f.running, f.ok) {
        (true, _) if !late => ReadyStatus::Starting,
        (false, Some(false)) if f.retries_left > 0 => ReadyStatus::Starting,
        (false, Some(false)) => ReadyStatus::Failed,
        _ if late => ReadyStatus::Failed,
        _ => ReadyStatus::Starting,
    }
}

/// Seconds to wait before trying a failed fix again: 2, 4, 8.
pub fn backoff_s(tried: u32) -> u32 {
    2u32.saturating_pow(tried.clamp(1, 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_the_harness_verb() {
        let journey = "export FEATURE_QA_REPO=\"$PWD\" && cd \"$HOME/vault\" && node harness/_scripts/feature-qa/ctl.mjs \"projects/App/map\" run onboarding";
        assert_eq!(harness_command(journey, "ready --json").as_deref(), Some("export FEATURE_QA_REPO=\"$PWD\" && cd \"$HOME/vault\" && node harness/_scripts/feature-qa/ctl.mjs \"projects/App/map\" ready --json"));
        assert_eq!(harness_command("npx playwright test", "ready --json"), None);
    }

    #[test]
    fn reads_the_last_json_line() {
        let out = "준비 확인 중…\n{\"items\":[{\"id\":\"docker\",\"title\":\"Docker\",\"ready\":false,\"consent\":true},{\"id\":\"metro\",\"title\":\"Metro\",\"ready\":true,\"wait\":180}]}\n";
        let r = parse_report(out).expect("reads");
        assert_eq!(r.items.len(), 2);
        assert!(r.items[0].consent && !r.items[0].ready);
        assert_eq!(r.items[1].wait, Some(180));
        assert_eq!(parse_report("모르는 명령: ready"), None);
    }

    #[test]
    fn reads_what_runs_from_old_code() {
        crate::i18n::set_korean(false);
        let out = r#"{"items":[{"id":"backend","title":"Server","ready":false,"consent":true,"stale":{"kind":"service","from":"4417007","to":"4e6671c","files":["backend/A.java"],"changed":17},"fix":{"label":"x","command":"ctl.mjs … prepare"}},{"id":"dev-client","title":"Dev build","ready":false,"stale":{"kind":"build","from":"8f2a49f","to":"4e6671c","files":["mobile/app.json","mobile/package.json (expo-camera)"],"changed":2}}]}"#;
        let r = parse_report(out).expect("reads");
        let service = r.items[0].stale.as_ref().expect("stale");
        assert_eq!(stale_words(service), ("Started from 4417007; the code is now 4e6671c, 17 files changed.".to_string(), "Restart on the latest code".to_string()));
        let build = r.items[1].stale.as_ref().expect("stale");
        assert_eq!(stale_words(build).0, "The installed build is from 8f2a49f; native files changed since: app.json, package.json (expo-camera).");
        assert_eq!(stale_words(build).1, "Rebuild and install");
    }

    #[test]
    fn finds_the_programs_a_command_starts() {
        assert_eq!(programs("cd mobile && FOO=1 maestro test flows/home.yaml"), vec!["maestro"]);
        assert_eq!(programs("export A=1 && node qa/ctl.mjs map run home; sh x.sh"), vec!["node"]);
        assert!(programs("sh journeys/needs.sh").is_empty());
    }

    #[test]
    fn only_what_is_the_persons_asks_first() {
        assert!(asks_first(Some(&Probe::Docker), &ProbeState::Stopped, false));
        assert!(asks_first(Some(&Probe::Cli { name: "maestro".into() }), &ProbeState::Missing, false));
        assert!(!asks_first(Some(&Probe::IdbCompanion { udid: None }), &ProbeState::Stopped, true), "a helper the run owns starts by itself");
        assert!(!asks_first(Some(&Probe::Simulator { device: None }), &ProbeState::Stopped, false));
        assert!(asks_first(None, &ProbeState::Unknown, true), "the harness says");
        assert!(!asks_first(None, &ProbeState::Unknown, false));
    }

    #[test]
    fn a_setting_says_yes_to_starting_but_not_to_installing_or_stray_programs() {
        let on = ReadySettings::default();
        assert!(on.fix_without_asking && !on.install_without_asking, "fixing is on, installing off by default");
        assert_eq!(serde_json::from_str::<ReadySettings>("{}").expect("reads"), on);
        assert_eq!(ask_kind(Some(&Probe::Docker), &ProbeState::Stopped, Some("open -a 'Docker'")), ReadyAsk::Fix);
        assert_eq!(ask_kind(Some(&Probe::Docker), &ProbeState::Missing, Some("brew install --cask docker")), ReadyAsk::Install);
        assert_eq!(ask_kind(Some(&Probe::Cli { name: "maestro".into() }), &ProbeState::Missing, Some("curl -Ls https://get.maestro.mobile.dev | bash")), ReadyAsk::Install);
        assert_eq!(ask_kind(Some(&Probe::Port { port: 8081 }), &ProbeState::Stopped, Some("kill 7")), ReadyAsk::Always);
        assert_eq!(ask_kind(None, &ProbeState::Unknown, Some("pnpm install")), ReadyAsk::Fix, "the project's own packages");
        assert!(on.allows(ReadyAsk::Fix) && !on.allows(ReadyAsk::Install) && !on.allows(ReadyAsk::Always));
        let all = ReadySettings { fix_without_asking: true, install_without_asking: true };
        assert!(all.allows(ReadyAsk::Install) && !all.allows(ReadyAsk::Always));
    }

    #[test]
    fn tells_the_mac_from_the_app() {
        assert!(environment_failure("Error: connect ECONNREFUSED 127.0.0.1:18080", false));
        assert!(environment_failure("앱을 띄우지 못함: Command failed: idb ui describe-all --udid 2FAD0000-1111-2222-3333-444455556666 --json", false));
        assert!(environment_failure("Cannot connect to the Docker daemon at unix:///var/run/docker.sock", false));
        assert!(environment_failure("anything", true), "the run said what it needs");
        assert!(!environment_failure("「홈」 이(가) 15초 안에 나타나지 않음", false));
        assert!(!environment_failure("expected 3, got 0", false));
    }

    #[test]
    fn statuses_follow_the_fix_and_the_clock() {
        let f = |running, ok, retries_left| Some(FixState { started_ms: 0, running, ok, retries_left });
        let item = |ready, can_fix, asks, behind| ItemFacts { ready, can_fix, asks, behind, wait_s: 10 };
        assert_eq!(status_of(item(true, false, true, false), false, None, 0), ReadyStatus::Ready);
        assert_eq!(status_of(item(false, true, true, false), false, None, 0), ReadyStatus::NeedsYou, "asks first");
        assert_eq!(status_of(item(false, true, true, false), true, None, 0), ReadyStatus::Starting, "said yes");
        assert_eq!(status_of(item(false, false, false, false), true, None, 0), ReadyStatus::NeedsYou, "nothing here fixes it");
        assert_eq!(status_of(item(false, true, false, true), false, None, 0), ReadyStatus::Waiting);
        let going = item(false, true, false, false);
        assert_eq!(status_of(going, false, f(true, None, 2), 5_000), ReadyStatus::Starting);
        assert_eq!(status_of(going, false, f(true, None, 2), 11_000), ReadyStatus::Failed, "past its wait");
        assert_eq!(status_of(going, false, f(false, Some(true), 2), 5_000), ReadyStatus::Starting, "started, still coming up");
        assert_eq!(status_of(going, false, f(false, Some(false), 1), 1_000), ReadyStatus::Starting, "tries again");
        assert_eq!(status_of(going, false, f(false, Some(false), 0), 1_000), ReadyStatus::Failed);
        assert_eq!((backoff_s(1), backoff_s(2), backoff_s(3), backoff_s(9)), (2, 4, 8, 8));
    }

    #[test]
    fn names_who_holds_a_port() {
        crate::i18n::set_korean(false);
        let metro = PortHolder { pid: 7, process: "node".into(), command: "node /x/mobile/node_modules/.bin/expo start --port 8081".into(), dir: Some("/Users/me/orca/workspaces/MoneyMinder/nautilus".into()) };
        assert_eq!(holder_title(&metro, 8081, "/Users/me"), "Metro from ~/…/MoneyMinder/nautilus holds 8081");
        assert_eq!(short_dir("/Users/me/app", "/Users/me"), "~/app");
        assert_eq!(short_dir("/srv/a/b/c/d", ""), "/…/c/d");
        let bare = PortHolder { pid: 9, process: "java".into(), command: "java -jar app.jar".into(), dir: None };
        assert_eq!(holder_title(&bare, 18080, "/Users/me"), "java (pid 9) holds 18080");
        assert!(checkout_of("/r/app/mobile", "/r/app") && !checkout_of("/r/app2", "/r/app"));
    }

    #[test]
    fn the_list_is_ready_only_when_every_item_is() {
        let item = |status| ReadyItem { id: "x".into(), title: String::new(), detail: String::new(), status, consent: false, ask: ReadyAsk::Fix, auto: false, fix: None, command: None, link: None, started_ms: None, wait_s: 0, output: String::new() };
        use ReadyStatus as S;
        assert_eq!(phase_of(&[item(S::Ready), item(S::Ready)]), ReadyPhase::Ready);
        assert_eq!(phase_of(&[item(S::Ready), item(S::Starting), item(S::NeedsYou)]), ReadyPhase::Starting, "keeps going while something starts");
        assert_eq!(phase_of(&[item(S::Waiting), item(S::NeedsYou)]), ReadyPhase::Asking, "the rest waits on the person");
        assert_eq!(phase_of(&[item(S::Ready), item(S::Failed)]), ReadyPhase::Stuck);
        assert_eq!(wait_for("docker", Some(&Probe::Docker), None), 120);
        assert_eq!(wait_for("metro", None, None), 180);
        assert_eq!(wait_for("backend", None, Some(90)), 90);
    }
}
