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
}

/// Reads what a journey command wrote. Anything unreadable counts as no manifest.
pub fn parse_manifest(json: &str) -> Option<Manifest> {
    let mut m: Manifest = serde_json::from_str(json).ok()?;
    for s in m.steps.iter_mut().chain(m.current.iter_mut()).chain(m.pending.iter_mut()) {
        s.screenshot = s.screenshot.take().filter(|f| inside_run(f));
        s.tree = s.tree.take().filter(|f| inside_run(f));
        s.hotspot = s.hotspot.take().and_then(Hotspot::clipped);
    }
    m.live = m.live.take().filter(|f| inside_run(f));
    m.video = m.video.take().filter(|f| inside_run(f));
    Some(m)
}

/// A file a run may point at: a plain name or sub-path inside its own folder.
pub fn inside_run(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && !name.starts_with('/') && !name.contains('\\') && !name.split('/').any(|p| p == ".." || p.is_empty())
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
}

impl MapRun {
    pub fn running(&self) -> bool {
        self.finished_ms.is_none()
    }

    pub fn passed(&self) -> bool {
        !self.running() && !self.interrupted && self.exit_code == Some(0) && !self.steps.iter().any(|s| s.status == StepStatus::Fail)
    }

    /// The screenshot that stands for this run: the first failing step's, else the last one taken.
    pub fn cover(&self) -> Option<&str> {
        let shot = |s: &&EvidenceStep| s.screenshot.is_some();
        self.steps.iter().filter(|s| s.status == StepStatus::Fail).find(shot).or_else(|| self.steps.iter().rev().find(shot)).and_then(|s| s.screenshot.as_deref())
    }
}

/// Which runs to delete: older than the newest `KEEP_RUNS`, except the newest passing run. Runs are newest first.
pub fn to_prune(runs: &[MapRun]) -> Vec<String> {
    let last_pass = runs.iter().find(|r| r.passed()).map(|r| r.id.as_str());
    runs.iter().skip(KEEP_RUNS).filter(|r| Some(r.id.as_str()) != last_pass && !r.running()).map(|r| r.id.clone()).collect()
}

/// Steps in the order a person should look at them: failures first, then the rest as they ran.
pub fn strip_order(steps: &[EvidenceStep]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..steps.len()).collect();
    idx.sort_by_key(|&i| (steps[i].status != StepStatus::Fail, i));
    idx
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
