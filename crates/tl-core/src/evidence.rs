use serde::{Deserialize, Deserializer, Serialize};

/// How many runs of each screen are kept; the last passing run is kept on top of these.
pub const KEEP_RUNS: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pass,
    Fail,
    #[default]
    Skip,
}

/// Commands write "pass", "passed", "FAIL" and so on; anything else counts as skipped.
impl<'de> Deserialize<'de> for StepStatus {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Option::<String>::deserialize(d)?.unwrap_or_default().to_lowercase();
        Ok(match raw.as_str() {
            "pass" | "passed" | "ok" => StepStatus::Pass,
            "fail" | "failed" | "error" => StepStatus::Fail,
            _ => StepStatus::Skip,
        })
    }
}

/// One step a journey command reported in `manifest.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EvidenceStep {
    #[serde(default)]
    pub journey: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: StepStatus,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ms: Option<u64>,
    /// A file name inside the run folder.
    #[serde(default)]
    pub screenshot: Option<String>,
    #[serde(default)]
    pub tree: Option<String>,
    #[serde(default)]
    pub route: Option<String>,
    /// Where the person tapped on this step's screen to reach the next step.
    #[serde(default)]
    pub hotspot: Option<Hotspot>,
}

/// A box on a screenshot as fractions of its width and height, from the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Hotspot {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Hotspot {
    /// Clipped to the screenshot; `None` when nothing of it is left.
    pub fn clipped(self) -> Option<Hotspot> {
        let fin = |v: f64| if v.is_finite() { v } else { 0.0 };
        let (x0, y0) = (fin(self.x).clamp(0.0, 1.0), fin(self.y).clamp(0.0, 1.0));
        let (x1, y1) = ((fin(self.x) + fin(self.w)).clamp(0.0, 1.0), (fin(self.y) + fin(self.h)).clamp(0.0, 1.0));
        (x1 > x0 && y1 > y0).then_some(Hotspot { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub steps: Vec<EvidenceStep>,
    /// While the command runs: the step it is on now and the ones still to come.
    #[serde(default)]
    pub current: Option<EvidenceStep>,
    #[serde(default)]
    pub pending: Vec<EvidenceStep>,
    /// An image of the screen right now, rewritten as the command goes.
    #[serde(default)]
    pub live: Option<String>,
    /// A recording of the whole run, written when it ends.
    #[serde(default)]
    pub video: Option<String>,
    /// A continuous picture of the screen while the command runs, served on this Mac.
    #[serde(default)]
    pub stream: Option<LiveStream>,
    /// The simulator's UDID or the Android device's serial the command drives, so Threadline can show its screen as video.
    #[serde(default)]
    pub device: Option<String>,
    /// What the command found missing on the Mac, with how to fix it.
    #[serde(default)]
    pub needs: Vec<crate::blocker::Need>,
}

/// Reads what a journey command wrote. Anything unreadable counts as no manifest.
pub fn parse_manifest(json: &str) -> Option<Manifest> {
    let mut m: Manifest = serde_json::from_str(json).ok()?;
    for s in m.steps.iter_mut().chain(m.current.iter_mut()).chain(m.pending.iter_mut()) {
        s.screenshot = s.screenshot.take().filter(|f| inside_run(f));
        s.tree = s.tree.take().filter(|f| inside_run(f));
        s.hotspot = s.hotspot.take().and_then(Hotspot::clipped);
    }
    let udid = |f: Option<&str>| f.map(str::trim).filter(|f| is_udid(f)).map(String::from);
    let udid_live = udid(m.live.as_deref());
    if udid_live.is_some() {
        m.live = None;
    }
    m.device = m.device.take().map(|d| d.trim().to_string()).filter(|d| device_id(d)).or(udid_live).or_else(|| udid(Some(&m.target)));
    m.live = m.live.take().filter(|f| inside_run(f));
    m.video = m.video.take().filter(|f| inside_run(f));
    m.stream = m.stream.take().filter(LiveStream::allowed);
    Some(m)
}

/// A simulator UDID: 8-4-4-4-12 hex digits.
pub fn is_udid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A device id safe to hand to `idb` or `adb` and to put in a URL path: a UDID, `emulator-5554`, `192.168.0.5:5555`.
pub fn device_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && !s.starts_with(['-', '.']) && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':' | '_'))
}

/// A live picture of the app while a run goes, over http on this Mac: `mjpeg` is a multipart JPEG stream a journey command serves;
/// `h264` is Threadline's own device video, H.264 access units each sent as a 4-byte big-endian length, a key flag byte and Annex B bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LiveStream {
    pub kind: String,
    pub url: String,
}

impl LiveStream {
    /// Only an MJPEG stream on this Mac's loopback, so a run can't point the app at the network.
    pub fn allowed(&self) -> bool {
        let rest = ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"].iter().find_map(|p| self.url.strip_prefix(p));
        matches!(self.kind.as_str(), "mjpeg" | "h264") && rest.is_some_and(|r| r.split('/').next().is_some_and(|port| port.parse::<u16>().is_ok_and(|p| p > 0)) && !r.contains(char::is_whitespace))
    }
}

/// A file a run may point at: a plain name or sub-path inside its own folder.
pub fn inside_run(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && !name.starts_with('/') && !name.contains('\\') && !name.split('/').any(|p| p == ".." || p.is_empty())
}

/// The code a run tested: the checkout's commit when it started.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TestedCode {
    pub commit: String,
    /// The commit's title, with its pull request number first when it has one: `#215 Category keywords`.
    pub title: String,
    /// The checkout had uncommitted changes too.
    #[serde(default)]
    pub dirty: bool,
}

impl TestedCode {
    pub fn short(&self) -> &str {
        &self.commit[..self.commit.floor_char_boundary(7)]
    }
}

/// A commit's title as people know it: a merged pull request's own title, or a squash's subject, led by `#N`.
pub fn commit_title(message: &str) -> String {
    let mut lines = message.lines().map(str::trim);
    let subject = lines.next().unwrap_or_default();
    if let Some(rest) = subject.strip_prefix("Merge pull request #") {
        let number: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if !number.is_empty() {
            let body = lines.find(|l| !l.is_empty()).map(str::to_string);
            let branch = rest.split_once(" from ").map(|(_, b)| b.rsplit('/').next().unwrap_or(b).to_string());
            return match body.or(branch) {
                Some(t) => format!("#{number} {t}"),
                None => format!("#{number}"),
            };
        }
    }
    if let Some(open) = subject.rfind("(#")
        && subject.ends_with(')')
    {
        let number = &subject[open + 2..subject.len() - 1];
        if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) {
            return format!("#{number} {}", subject[..open].trim_end());
        }
    }
    subject.to_string()
}

/// One run of a map screen's journeys.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapRun {
    pub id: String,
    pub screen: String,
    pub command: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub finished_ms: Option<i64>,
    #[serde(default)]
    pub exit_code: Option<i32>,
    /// The run ended without Threadline seeing it finish, e.g. the app was closed.
    #[serde(default)]
    pub interrupted: bool,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub steps: Vec<EvidenceStep>,
    /// The end of the command's output, for runs whose steps don't explain the result.
    #[serde(default)]
    pub output: String,
    /// While running: the step on screen now, the steps still to come, and an image of the screen.
    #[serde(default)]
    pub current: Option<EvidenceStep>,
    #[serde(default)]
    pub pending: Vec<EvidenceStep>,
    #[serde(default)]
    pub live: Option<String>,
    /// A recording of the run to play back.
    #[serde(default)]
    pub video: Option<String>,
    /// While running: a continuous picture of the screen.
    #[serde(default)]
    pub stream: Option<LiveStream>,
    /// What the command said it needed and didn't find, from `needs` in its manifest.
    #[serde(default)]
    pub needs: Vec<crate::blocker::Blocker>,
    /// The feature whose folder the run used; none for the repository itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<crate::ids::FeatureId>,
    /// Started on its own after a build, not by a person.
    #[serde(default)]
    pub auto: bool,
    /// The background service that started the run; while it is up, only it finishes the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<u32>,
    /// A person chose to keep it: cleanup leaves the run and its recording alone.
    #[serde(default)]
    pub pinned: bool,
    /// Its recording was deleted to save space; the step screenshots remain.
    #[serde(default)]
    pub video_cleared: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested: Option<TestedCode>,
    /// A feature's run next to the repository's newest capture of the screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<crate::visual::VisualDiff>,
}

impl MapRun {
    pub fn running(&self) -> bool {
        self.finished_ms.is_none()
    }

    pub fn passed(&self) -> bool {
        !self.running() && !self.interrupted && self.exit_code == Some(0) && !self.steps.iter().any(|s| s.status == StepStatus::Fail)
    }

    /// Ended and didn't pass, not counting runs cut off before they could finish.
    pub fn failed(&self) -> bool {
        !self.running() && !self.interrupted && !self.passed()
    }

    /// The command never reached a journey: no steps, and it failed because the journey file it names isn't there.
    pub fn no_journey(&self) -> bool {
        !self.running() && !self.interrupted && self.steps.is_empty() && self.exit_code.is_some_and(|c| c != 0) && file_missing(&self.output)
    }

    /// The screenshot that stands for this run: the first failing step's, else the last one taken.
    pub fn cover(&self) -> Option<&str> {
        let shot = |s: &&EvidenceStep| s.screenshot.is_some();
        self.steps.iter().filter(|s| s.status == StepStatus::Fail).find(shot).or_else(|| self.steps.iter().rev().find(shot)).and_then(|s| s.screenshot.as_deref())
    }
}

/// Which runs of one screen to delete: older than the newest `KEEP_RUNS`, except the newest pass, the newest failure and pinned runs. Runs are newest first.
pub fn to_prune(runs: &[MapRun]) -> Vec<String> {
    let kept = crate::storage::Kept::of(runs);
    runs.iter().skip(KEEP_RUNS).filter(|r| !kept.always(r)).map(|r| r.id.clone()).collect()
}

/// Steps in the order a person should look at them: failures first, then the rest as they ran.
pub fn strip_order(steps: &[EvidenceStep]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..steps.len()).collect();
    idx.sort_by_key(|&i| (steps[i].status != StepStatus::Fail, i));
    idx
}

/// A screen to run in the repository's queue, for a feature's folder or the repository itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QueuedRun {
    pub feature: Option<crate::ids::FeatureId>,
    pub screen: String,
    pub name: String,
    pub auto: bool,
    /// Part of the map's Run all.
    #[serde(default)]
    pub batch: bool,
}

/// Which screens Run all takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RunScope {
    #[default]
    All,
    Failing,
    /// Not run yet, or changed by a feature since their newest run.
    Stale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BatchOutcome {
    Passed,
    Failed,
    Stopped,
    /// It couldn't start, e.g. its command was taken off the map meanwhile, or the journey file its command names isn't there.
    Skipped,
    /// Something on the Mac stopped it and couldn't be fixed, so it never got to test the app.
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BatchItem {
    pub screen: String,
    pub name: String,
    pub run: Option<String>,
    pub outcome: Option<BatchOutcome>,
    /// What on the Mac got in its way, fixed or not.
    #[serde(default)]
    pub env: Option<String>,
}

/// One Run all on the map: its screens in order with how each went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunBatch {
    pub id: String,
    pub scope: RunScope,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub finished_ms: Option<i64>,
    pub stopped: bool,
    pub items: Vec<BatchItem>,
    /// The code the batch tested, from its first run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested: Option<TestedCode>,
}

impl RunBatch {
    pub fn count(&self, o: BatchOutcome) -> usize {
        self.items.iter().filter(|i| i.outcome == Some(o)).count()
    }

    pub fn done(&self) -> usize {
        self.items.iter().filter(|i| i.outcome.is_some()).count()
    }
}

/// The repository's run queue: one screen runs at a time, the rest wait in order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QueueView {
    pub current: Option<QueuedRun>,
    pub waiting: Vec<QueuedRun>,
    /// The latest Run all, kept after it ends until it is cleared.
    #[serde(default)]
    pub batch: Option<RunBatch>,
    /// Getting the Mac ready before runs start, or while Run all waits on it.
    #[serde(default)]
    pub ready: Option<crate::ready::ReadyView>,
    /// What getting ready started on the Mac, newest last, after its panel went.
    #[serde(default)]
    pub fixed: Vec<crate::ready::ReadyNote>,
}

impl QueueView {
    pub fn has(&self, feature: Option<&crate::ids::FeatureId>, screen: &str) -> bool {
        self.current.iter().chain(&self.waiting).any(|q| q.feature.as_ref() == feature && q.screen == screen)
    }
}

/// The newest passing run that started before `run`: what a run is compared with. Runs are newest first.
pub fn baseline<'a>(runs: &'a [MapRun], run: &MapRun) -> Option<&'a MapRun> {
    runs.iter().find(|r| r.id != run.id && r.started_ms <= run.started_ms && r.passed())
}

/// A screenshot decoded to 8-bit RGBA.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A pixel counts as changed when any channel moved by more than this, so compression noise doesn't.
pub const PIXEL_TOLERANCE: u8 = 24;
/// A screenshot counts as changed when more than this share of its pixels changed.
pub const SCREEN_CHANGED: f32 = 0.01;

/// The share of pixels that changed between two screenshots, from 0 to 1. Different sizes count as all changed.
pub fn pixel_change(a: &Pixels, b: &Pixels) -> f32 {
    let n = (a.width as usize) * (a.height as usize);
    if a.width != b.width || a.height != b.height || n == 0 || a.rgba.len() != n * 4 || b.rgba.len() != n * 4 {
        return 1.0;
    }
    let changed = a.rgba.as_chunks::<4>().0.iter().zip(b.rgba.as_chunks::<4>().0).filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > PIXEL_TOLERANCE)).count();
    changed as f32 / n as f32
}

/// Why a step is tagged as changed against the last passing run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StepChange {
    Same,
    /// Passed before and not now, or the other way round.
    Status,
    /// The screenshot looks different, or only one run has one.
    Screen,
    /// The step is only in this run.
    New,
    /// The step was in the last passing run and isn't now.
    Gone,
}

/// One step side by side: its place in this run and in the last passing run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StepPair {
    pub now: Option<u32>,
    pub before: Option<u32>,
    pub change: StepChange,
    /// The share of pixels that changed, when both screenshots could be read.
    pub screen_change: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunComparison {
    pub run: MapRun,
    pub baseline: Option<MapRun>,
    pub pairs: Vec<StepPair>,
}

fn step_key(s: &EvidenceStep) -> (String, String) {
    let name = if s.id.trim().is_empty() { s.name.trim() } else { s.id.trim() };
    (s.journey.trim().to_lowercase(), name.to_lowercase())
}

/// Matches steps by journey and id (or name), the n-th repeat with the n-th. This run's steps keep their order; steps only in `before` come last.
pub fn pair_steps(now: &[EvidenceStep], before: &[EvidenceStep]) -> Vec<(Option<usize>, Option<usize>)> {
    let mut used = vec![false; before.len()];
    let mut pairs: Vec<(Option<usize>, Option<usize>)> = now
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let key = step_key(s);
            let found = (0..before.len()).find(|&j| !used[j] && step_key(&before[j]) == key);
            if let Some(j) = found {
                used[j] = true;
            }
            (Some(i), found)
        })
        .collect();
    pairs.extend(used.iter().enumerate().filter(|(_, u)| !**u).map(|(j, _)| (None, Some(j))));
    pairs
}

/// The rule for the "changed" tag: the step is new or gone, its result differs, or more than `SCREEN_CHANGED` of its screenshot changed.
/// `screen` is the share of changed pixels; callers pass 1.0 when only one run has a screenshot or the files can't be decoded and differ.
pub fn step_change(now: Option<&EvidenceStep>, before: Option<&EvidenceStep>, screen: Option<f32>) -> StepChange {
    match (now, before) {
        (Some(_), None) => StepChange::New,
        (None, _) => StepChange::Gone,
        (Some(a), Some(b)) if a.status != b.status => StepChange::Status,
        _ if screen.is_some_and(|s| s > SCREEN_CHANGED) => StepChange::Screen,
        _ => StepChange::Same,
    }
}

/// What a run looks like on its map card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunSummary {
    pub id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    pub running: bool,
    pub passed: bool,
    pub steps: u32,
    pub steps_passed: u32,
    pub cover: Option<String>,
    /// The journey file the command names isn't there, so nothing was checked.
    #[serde(default)]
    pub no_journey: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested: Option<TestedCode>,
}

/// Output of a command whose script or module isn't there, from node, python, ruby, sh and friends.
pub fn file_missing(output: &str) -> bool {
    output.lines().any(|line| {
        if let Some(rest) = line.split("Cannot find module ").nth(1) {
            let name = rest.trim_start_matches(['\'', '"']);
            return name.starts_with('/') || name.starts_with('.') || name.starts_with("file:");
        }
        // `sh` on Debian and Ubuntu: `sh: 1: ./e2e/run.sh: not found`; with no path in it, that is a program to install.
        if let Some(name) = line.strip_suffix(": not found").and_then(|l| l.rsplit(": ").next()) {
            return name.contains('/');
        }
        ["No such file or directory", "can't cd to ", "can't open file", "cannot load such file", "Could not open input file", ": cannot open "].iter().any(|p| line.contains(p))
    })
}

impl From<&MapRun> for RunSummary {
    fn from(r: &MapRun) -> Self {
        let count = |st: StepStatus| r.steps.iter().filter(|s| s.status == st).count() as u32;
        RunSummary {
            id: r.id.clone(),
            started_ms: r.started_ms,
            running: r.running(),
            passed: r.passed(),
            steps: r.steps.len() as u32,
            steps_passed: count(StepStatus::Pass),
            cover: r.cover().map(String::from),
            no_journey: r.no_journey(),
            tested: r.tested.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_tested_commit_like_its_pull_request() {
        assert_eq!(commit_title("Merge pull request #215 from me/feat/214-category-keywords\n\nCategory keywords from the server\n"), "#215 Category keywords from the server");
        assert_eq!(commit_title("Merge pull request #9 from me/fix-login"), "#9 fix-login");
        assert_eq!(commit_title("feat: budget alerts (#214)"), "#214 feat: budget alerts");
        assert_eq!(commit_title("fix: keep (some) parens"), "fix: keep (some) parens");
        assert_eq!(TestedCode { commit: "4e6671ca23f2".into(), title: String::new(), dirty: false }.short(), "4e6671c");
    }

    #[test]
    fn a_command_whose_journey_file_is_missing_ran_no_journey() {
        let run = |code, output: &str, steps: Vec<EvidenceStep>| MapRun { exit_code: Some(code), finished_ms: Some(1), output: output.into(), steps, ..MapRun::default() };
        let node = "Error: Cannot find module '/repo/e2e/screens-extra.mjs'\n  code: 'MODULE_NOT_FOUND'";
        assert!(run(1, node, vec![]).no_journey());
        assert!(run(2, "python3: can't open file '/repo/j.py': [Errno 2] No such file or directory", vec![]).no_journey());
        assert!(!run(1, node, vec![EvidenceStep::default()]).no_journey(), "a journey that wrote steps ran");
        assert!(!run(0, node, vec![]).no_journey());
        assert!(!run(1, "AssertionError: total is 0", vec![]).no_journey());
        assert!(RunSummary::from(&run(1, node, vec![])).no_journey);
        let package = "Error [ERR_MODULE_NOT_FOUND]: Cannot find package 'playwright' imported from /repo/e2e/run.mjs\n  code: 'ERR_MODULE_NOT_FOUND'";
        assert!(!run(1, package, vec![]).no_journey(), "a missing package isn't a missing journey");
        assert!(!run(1, "Error: Cannot find module 'playwright'\nRequire stack:", vec![]).no_journey(), "a missing CommonJS package isn't a missing journey");
        assert!(run(1, "Error: Cannot find module '/repo/e2e/gone.js'", vec![]).no_journey());
        for dash in ["sh: 0: cannot open e2e/run.sh: No such file", "sh: 1: ./e2e/run.sh: not found", "sh: 1: cd: can't cd to qa"] {
            assert!(run(2, dash, vec![]).no_journey(), "{dash}");
        }
        assert!(!run(127, "sh: 1: maestro: not found", vec![]).no_journey(), "a missing program is something to install");
    }

    #[test]
    fn a_live_stream_stays_on_this_mac() {
        let s = |kind: &str, url: &str| LiveStream { kind: kind.into(), url: url.into() }.allowed();
        assert!(s("mjpeg", "http://127.0.0.1:5123/stream"));
        assert!(s("mjpeg", "http://localhost:9000"));
        assert!(!s("mjpeg", "http://example.com:80/x"));
        assert!(!s("mjpeg", "http://127.0.0.1.evil.com:80/"));
        assert!(!s("mjpeg", "https://127.0.0.1:5123/"));
        assert!(s("h264", "http://127.0.0.1:5123/device/X"));
        assert!(!s("hevc", "http://127.0.0.1:5123/"));
        let m = parse_manifest(r#"{"steps":[],"stream":{"kind":"mjpeg","url":"http://10.0.0.2:80/"}}"#).expect("parses");
        assert_eq!(m.stream, None);
        let m = parse_manifest(r#"{"steps":[],"stream":{"kind":"mjpeg","url":"http://127.0.0.1:81/s"}}"#).expect("parses");
        assert!(m.stream.is_some());
    }

    #[test]
    fn a_run_names_its_device_in_device_live_or_target() {
        const U: &str = "2FAD9002-0EAB-4645-A2C9-7E8761629074";
        let m = parse_manifest(&format!(r#"{{"steps":[],"device":"{U}","live":"live.jpg"}}"#)).expect("parses");
        assert_eq!((m.device.as_deref(), m.live.as_deref()), (Some(U), Some("live.jpg")));
        let m = parse_manifest(&format!(r#"{{"steps":[],"live":"{U}"}}"#)).expect("parses");
        assert_eq!((m.device.as_deref(), m.live), (Some(U), None), "a UDID in live is the device, not a file");
        let m = parse_manifest(&format!(r#"{{"steps":[],"target":"{U}"}}"#)).expect("parses");
        assert_eq!(m.device.as_deref(), Some(U));
        assert_eq!(parse_manifest(r#"{"steps":[],"target":"iPhone 17 Pro"}"#).expect("parses").device, None);
        assert_eq!(parse_manifest(r#"{"steps":[],"device":"emulator-5554"}"#).expect("parses").device.as_deref(), Some("emulator-5554"));
        for bad in ["--help", "a b", "x/../y", "a;rm", ""] {
            assert!(!device_id(bad), "{bad}");
        }
        assert!(device_id("192.168.0.5:5555"));
    }

    #[test]
    fn steps_pair_by_journey_and_name_and_change_by_a_simple_rule() {
        let step = |j: &str, n: &str, st| EvidenceStep { journey: j.into(), name: n.into(), status: st, ..EvidenceStep::default() };
        let now = vec![step("cart", "Opens", StepStatus::Pass), step("cart", "Adds", StepStatus::Fail), step("cart", "Pays", StepStatus::Pass)];
        let before = vec![step("cart", "Adds", StepStatus::Pass), step("cart", "Opens", StepStatus::Pass), step("cart", "Leaves", StepStatus::Pass)];
        assert_eq!(pair_steps(&now, &before), vec![(Some(0), Some(1)), (Some(1), Some(0)), (Some(2), None), (None, Some(2))]);
        assert_eq!(step_change(now.first(), before.get(1), Some(0.0)), StepChange::Same);
        assert_eq!(step_change(now.first(), before.get(1), Some(0.005)), StepChange::Same, "under 1% is noise");
        assert_eq!(step_change(now.first(), before.get(1), Some(0.2)), StepChange::Screen);
        assert_eq!(step_change(now.get(1), before.first(), Some(0.0)), StepChange::Status, "the result changes first");
        assert_eq!(step_change(now.get(2), None, None), StepChange::New);
        assert_eq!(step_change(None, before.get(2), None), StepChange::Gone);
    }

    #[test]
    fn pixel_change_counts_pixels_past_the_tolerance() {
        let img = |v: &[u8]| Pixels { width: 2, height: 2, rgba: v.iter().flat_map(|&x| [x, x, x, 255]).collect() };
        let a = img(&[0, 0, 0, 0]);
        assert_eq!(pixel_change(&a, &a), 0.0);
        assert_eq!(pixel_change(&a, &img(&[10, 20, 0, 0])), 0.0, "small shifts are noise");
        assert_eq!(pixel_change(&a, &img(&[200, 0, 0, 0])), 0.25);
        assert_eq!(pixel_change(&a, &Pixels { width: 4, height: 1, rgba: a.rgba.clone() }), 1.0, "a different size is a different screen");
    }

    #[test]
    fn the_baseline_is_the_newest_earlier_pass() {
        let mut runs: Vec<MapRun> = (0..4).rev().map(|i| MapRun { started_ms: i, ..run(&format!("r{i}"), Some(1), true) }).collect();
        runs[2].exit_code = Some(0);
        runs[3].exit_code = Some(0);
        assert_eq!(baseline(&runs, &runs[0]).map(|r| r.id.as_str()), Some("r1"));
        assert_eq!(baseline(&runs, &runs[2]).map(|r| r.id.as_str()), Some("r0"), "never itself");
        assert!(baseline(&runs, &runs[3]).is_none());
    }

    fn run(id: &str, code: Option<i32>, finished: bool) -> MapRun {
        MapRun { id: id.into(), screen: "home".into(), exit_code: code, finished_ms: finished.then_some(1), ..MapRun::default() }
    }

    #[test]
    fn reads_progress_and_keeps_its_files_inside_the_run() {
        let m = parse_manifest(
            r#"{"steps":[{"name":"Opens","status":"pass"}],"current":{"name":"Shows the total","screenshot":"../x.jpg"},"pending":[{"name":"Saves"}],"live":"live.jpg","video":"/etc/run.mp4"}"#,
        )
        .expect("reads");
        assert_eq!(m.current.as_ref().map(|s| s.name.as_str()), Some("Shows the total"));
        assert_eq!(m.current.and_then(|s| s.screenshot), None, "no paths outside the run");
        assert_eq!(m.pending.len(), 1);
        assert_eq!(m.live.as_deref(), Some("live.jpg"));
        assert_eq!(m.video, None);
        let blocked = parse_manifest(r#"{"steps":[],"needs":[{"id":"docker","title":"Docker is off","fix":{"label":"Start Docker","open_app":"Docker","confirm":true}}]}"#).expect("reads");
        assert_eq!(blocked.needs.len(), 1);
    }

    #[test]
    fn reads_a_manifest_loosely() {
        let m = parse_manifest(
            r#"{"version":1,"target":"iPhone","extra":true,"steps":[
            {"journey":"budget","id":"chip","name":"Pace chip","status":"PASS","ms":120,"screenshot":"budget__chip.jpg","tree":"t.txt"},
            {"name":"No status","screenshot":"../../etc/passwd"},
            {"id":"x","status":"failed","detail":"Not found","screenshot":"/abs.png"}]}"#,
        )
        .expect("parses");
        assert_eq!(m.target, "iPhone");
        assert_eq!(m.steps[0].status, StepStatus::Pass);
        assert_eq!(m.steps[0].screenshot.as_deref(), Some("budget__chip.jpg"));
        assert_eq!(m.steps[1].status, StepStatus::Skip);
        assert_eq!(m.steps[1].screenshot, None, "no escaping the run folder");
        assert_eq!(m.steps[2].status, StepStatus::Fail);
        assert_eq!(m.steps[2].screenshot, None);
        assert!(parse_manifest("not json").is_none());
        let tapped = parse_manifest(r#"{"steps":[{"hotspot":{"x":0.9,"y":-0.1,"w":0.2,"h":0.3}},{"hotspot":{"x":2,"y":0,"w":1,"h":1}}]}"#).expect("parses");
        let h = tapped.steps[0].hotspot.expect("kept");
        assert!((h.x - 0.9).abs() < 1e-9 && (h.w - 0.1).abs() < 1e-9 && h.y == 0.0 && (h.h - 0.2).abs() < 1e-9, "clipped to the screenshot");
        assert_eq!(tapped.steps[1].hotspot, None, "off the screenshot");
        assert!(parse_manifest("{}").expect("empty is fine").steps.is_empty());
    }

    #[test]
    fn passing_needs_exit_zero_and_no_failed_step() {
        let mut r = run("a", Some(0), true);
        assert!(r.passed());
        r.steps.push(EvidenceStep { status: StepStatus::Fail, ..EvidenceStep::default() });
        assert!(!r.passed(), "a failed step fails the run even with exit 0");
        assert!(!run("b", Some(1), true).passed());
        assert!(!run("c", None, false).passed(), "still running");
        let mut gone = run("d", None, true);
        gone.interrupted = true;
        assert!(!gone.passed());
    }

    #[test]
    fn keeps_the_last_twenty_and_the_last_pass() {
        let mut runs: Vec<MapRun> = (0..25).map(|i| run(&format!("r{i}"), Some(1), true)).collect();
        runs[22].exit_code = Some(0);
        let gone = to_prune(&runs);
        assert_eq!(gone, vec!["r20", "r21", "r23", "r24"]);
        runs[3].exit_code = Some(0);
        assert_eq!(to_prune(&runs).len(), 5, "an older pass goes once a newer one exists");
        assert!(to_prune(&runs[..20]).is_empty());
    }

    #[test]
    fn failures_come_first_and_cover_the_run() {
        let step = |st, shot: Option<&str>| EvidenceStep { status: st, screenshot: shot.map(String::from), ..EvidenceStep::default() };
        let steps = vec![step(StepStatus::Pass, Some("1.jpg")), step(StepStatus::Fail, Some("2.jpg")), step(StepStatus::Skip, None), step(StepStatus::Fail, None)];
        assert_eq!(strip_order(&steps), vec![1, 3, 0, 2]);
        let mut r = run("a", Some(1), true);
        r.steps = steps;
        assert_eq!(r.cover(), Some("2.jpg"));
        let s = RunSummary::from(&r);
        assert_eq!((s.steps, s.steps_passed, s.passed), (4, 1, false));
        r.steps.retain(|s| s.status != StepStatus::Fail);
        assert_eq!(r.cover(), Some("1.jpg"), "else the last screenshot taken");
    }
}
