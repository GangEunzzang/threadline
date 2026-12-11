use crate::evidence::{to_prune, MapRun};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MB: u64 = 1024 * 1024;
const MIN_CAP_MB: u64 = 100;
const MAX_KEEP_VIDEOS: u32 = 50;

/// How much of a repository's run evidence is kept, per repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StorageSettings {
    /// Recordings are kept for this many of each screen's newest runs.
    #[serde(default = "default_keep_videos")]
    pub keep_videos: u32,
    /// Past this many megabytes, the oldest recordings go first, then the oldest runs.
    #[serde(default = "default_cap_mb")]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub cap_mb: u64,
}

fn default_keep_videos() -> u32 {
    2
}

fn default_cap_mb() -> u64 {
    1024
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self { keep_videos: default_keep_videos(), cap_mb: default_cap_mb() }
    }
}

impl StorageSettings {
    pub fn clamped(self) -> Self {
        Self { keep_videos: self.keep_videos.min(MAX_KEEP_VIDEOS), cap_mb: self.cap_mb.max(MIN_CAP_MB) }
    }

    pub fn cap_bytes(&self) -> u64 {
        self.cap_mb.saturating_mul(MB)
    }
}

/// What one run folder holds on disk: every byte, and its recordings by file name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunDisk {
    pub id: String,
    pub bytes: u64,
    pub videos: Vec<(String, u64)>,
}

/// A repository's run evidence on disk, for Settings and the map.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StorageView {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub total_bytes: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub video_bytes: u64,
    pub runs: u32,
    pub pinned: u32,
    pub settings: StorageSettings,
}

impl StorageView {
    pub fn of(runs: &[MapRun], disk: &[RunDisk], settings: StorageSettings) -> Self {
        Self {
            total_bytes: disk.iter().map(|d| d.bytes).sum(),
            video_bytes: disk.iter().flat_map(|d| &d.videos).map(|v| v.1).sum(),
            runs: runs.len() as u32,
            pinned: runs.iter().filter(|r| r.pinned).count() as u32,
            settings,
        }
    }
}

/// What a cleanup deletes: recordings as (run, file name), and whole runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanupPlan {
    pub videos: Vec<(String, String)>,
    pub runs: Vec<String>,
}

impl CleanupPlan {
    pub fn is_empty(&self) -> bool {
        self.videos.is_empty() && self.runs.is_empty()
    }
}

/// The runs of one screen that cleanup never deletes: its newest pass, its newest failure, pinned and running runs.
pub struct Kept<'a> {
    pass: Option<&'a str>,
    fail: Option<&'a str>,
}

impl<'a> Kept<'a> {
    /// `runs` are one screen's, newest first.
    pub fn of(runs: &'a [MapRun]) -> Self {
        Self { pass: runs.iter().find(|r| r.passed()).map(|r| r.id.as_str()), fail: runs.iter().find(|r| r.failed()).map(|r| r.id.as_str()) }
    }

    pub fn newest(&self, run: &MapRun) -> bool {
        [self.pass, self.fail].contains(&Some(run.id.as_str()))
    }

    pub fn always(&self, run: &MapRun) -> bool {
        run.pinned || run.running() || self.newest(run)
    }
}

/// What to delete so a repository keeps what is useful: recordings only for each screen's newest `keep_videos` runs,
/// its newest failure and pinned runs; leftover recordings such as `raw.mp4`; old runs past `KEEP_RUNS`; then, while
/// over the size cap, the oldest recordings and after them the oldest runs. Each screen's newest pass and failure stay.
pub fn plan_cleanup(runs: &[MapRun], disk: &[RunDisk], settings: &StorageSettings) -> CleanupPlan {
    let mut by_screen: Vec<(&str, Vec<MapRun>)> = Vec::new();
    for r in runs {
        match by_screen.iter_mut().find(|(s, _)| *s == r.screen) {
            Some((_, list)) => list.push(r.clone()),
            None => by_screen.push((&r.screen, vec![r.clone()])),
        }
    }
    for (_, list) in by_screen.iter_mut() {
        list.sort_by(|a, b| b.started_ms.cmp(&a.started_ms).then_with(|| b.id.cmp(&a.id)));
    }
    let disk: HashMap<&str, &RunDisk> = disk.iter().map(|d| (d.id.as_str(), d)).collect();
    let mut plan = CleanupPlan::default();
    let mut gone_runs: HashSet<String> = HashSet::new();
    let mut gone_videos: HashSet<(String, String)> = HashSet::new();
    let mut protected: HashSet<String> = HashSet::new();
    let mut newest: HashSet<String> = HashSet::new();

    for (_, list) in &by_screen {
        let kept = Kept::of(list);
        for id in to_prune(list) {
            gone_runs.insert(id);
        }
        let mut with_video = 0;
        for r in list.iter().filter(|r| !gone_runs.contains(&r.id)) {
            if kept.always(r) {
                protected.insert(r.id.clone());
            }
            if kept.newest(r) {
                newest.insert(r.id.clone());
            }
            let Some(d) = disk.get(r.id.as_str()) else { continue };
            let wanted = r.video.as_deref();
            let main = |name: &str| if r.running() { name != "raw.mp4" || d.videos.len() == 1 } else { Some(name) == wanted };
            for (name, _) in d.videos.iter().filter(|(n, _)| !main(n)) {
                gone_videos.insert((r.id.clone(), name.clone()));
            }
            let has_main = d.videos.iter().any(|(n, _)| main(n));
            if !has_main {
                continue;
            }
            let keep = r.pinned || r.running() || with_video < settings.keep_videos || kept.fail == Some(r.id.as_str());
            with_video += 1;
            if !keep {
                for (name, _) in d.videos.iter().filter(|(n, _)| main(n)) {
                    gone_videos.insert((r.id.clone(), name.clone()));
                }
            }
        }
    }

    let cap = settings.cap_bytes();
    let video_size = |id: &str, name: &str| disk.get(id).and_then(|d| d.videos.iter().find(|v| v.0 == name)).map_or(0, |v| v.1);
    let mut total: u64 = disk.values().map(|d| d.bytes).sum();
    total = total.saturating_sub(gone_runs.iter().filter_map(|id| disk.get(id.as_str())).map(|d| d.bytes).sum());
    total = total.saturating_sub(gone_videos.iter().filter(|(id, _)| !gone_runs.contains(id)).map(|(id, n)| video_size(id, n)).sum());

    let mut oldest: Vec<&MapRun> = runs.iter().filter(|r| !gone_runs.contains(&r.id)).collect();
    oldest.sort_by(|a, b| a.started_ms.cmp(&b.started_ms).then_with(|| a.id.cmp(&b.id)));
    if total > cap {
        for r in oldest.iter().filter(|r| !r.pinned && !r.running() && !newest.contains(&r.id)) {
            let Some(d) = disk.get(r.id.as_str()) else { continue };
            for (name, size) in &d.videos {
                if total <= cap {
                    break;
                }
                if gone_videos.insert((r.id.clone(), name.clone())) {
                    total = total.saturating_sub(*size);
                }
            }
        }
    }
    if total > cap {
        for r in oldest.iter().filter(|r| !protected.contains(&r.id)) {
            if total <= cap {
                break;
            }
            let Some(d) = disk.get(r.id.as_str()) else { continue };
            let left: u64 = d.bytes.saturating_sub(d.videos.iter().filter(|(n, _)| gone_videos.contains(&(r.id.clone(), n.clone()))).map(|v| v.1).sum());
            gone_runs.insert(r.id.clone());
            total = total.saturating_sub(left);
        }
    }

    for r in runs {
        if gone_runs.contains(&r.id) {
            plan.runs.push(r.id.clone());
        } else if let Some(d) = disk.get(r.id.as_str()) {
            plan.videos.extend(d.videos.iter().filter(|(n, _)| gone_videos.contains(&(r.id.clone(), n.clone()))).map(|(n, _)| (r.id.clone(), n.clone())));
        }
    }
    plan
}

/// A file name that is a screen recording.
pub fn is_video(name: &str) -> bool {
    matches!(name.rsplit('.').next().map(str::to_lowercase).as_deref(), Some("mp4" | "webm" | "mov" | "m4v"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::{EvidenceStep, StepStatus};

    fn run(screen: &str, at: i64, passed: bool) -> MapRun {
        MapRun {
            id: format!("{screen}-{at}"),
            screen: screen.into(),
            started_ms: at,
            finished_ms: Some(at + 1),
            exit_code: Some(if passed { 0 } else { 1 }),
            video: Some("run.mp4".into()),
            ..MapRun::default()
        }
    }

    fn disk(r: &MapRun, video_mb: u64) -> RunDisk {
        RunDisk { id: r.id.clone(), bytes: MB + video_mb * MB, videos: vec![("run.mp4".into(), video_mb * MB)] }
    }

    fn videos_of(plan: &CleanupPlan) -> Vec<&str> {
        plan.videos.iter().map(|v| v.0.as_str()).collect()
    }

    #[test]
    fn keeps_video_for_the_newest_two_the_newest_failure_and_pinned_runs() {
        let mut runs: Vec<MapRun> = (0..6).rev().map(|i| run("home", i, i != 1)).collect();
        runs[5].pinned = true;
        let d: Vec<RunDisk> = runs.iter().map(|r| disk(r, 5)).collect();
        let plan = plan_cleanup(&runs, &d, &StorageSettings::default());
        assert!(plan.runs.is_empty());
        assert_eq!(videos_of(&plan), vec!["home-3", "home-2"], "home-5 and home-4 are newest, home-1 failed last, home-0 is pinned");
    }

    #[test]
    fn leftover_recordings_go_once_the_run_ends_or_its_video_is_written() {
        let mut done = run("home", 10, true);
        let d = RunDisk { id: done.id.clone(), bytes: 30 * MB, videos: vec![("raw.mp4".into(), 20 * MB), ("run.mp4".into(), 2 * MB)] };
        let plan = plan_cleanup(std::slice::from_ref(&done), std::slice::from_ref(&d), &StorageSettings::default());
        assert_eq!(plan.videos, vec![(done.id.clone(), "raw.mp4".to_string())]);

        done.finished_ms = None;
        let recording = RunDisk { videos: vec![("raw.mp4".into(), 20 * MB)], ..d.clone() };
        assert!(plan_cleanup(std::slice::from_ref(&done), &[recording], &StorageSettings::default()).is_empty(), "still recording");
        assert_eq!(plan_cleanup(std::slice::from_ref(&done), &[d], &StorageSettings::default()).videos.len(), 1, "converted while running");
    }

    #[test]
    fn over_the_cap_the_oldest_videos_go_first_then_the_oldest_runs() {
        let runs: Vec<MapRun> = (0..4).rev().map(|i| run("home", i, true)).chain((0..3).rev().map(|i| run("cart", i, false))).collect();
        let d: Vec<RunDisk> = runs.iter().map(|r| disk(r, 40)).collect();
        let settings = StorageSettings { keep_videos: 10, cap_mb: 200 };
        let plan = plan_cleanup(&runs, &d, &settings);
        assert!(plan.runs.is_empty(), "dropping videos is enough: {plan:?}");
        assert_eq!(videos_of(&plan), vec!["home-0", "cart-1", "cart-0"]);

        let tight = StorageSettings { keep_videos: 10, cap_mb: 50 };
        let plan = plan_cleanup(&runs, &d, &tight);
        assert_eq!(plan.runs, vec!["home-2", "home-1", "home-0", "cart-1", "cart-0"]);
        assert!(plan.videos.is_empty(), "the newest pass and failure keep their recordings");
        assert!(!plan.runs.contains(&"home-3".to_string()) && !plan.runs.contains(&"cart-2".to_string()), "newest pass and failure stay");
    }

    #[test]
    fn pinned_and_running_runs_are_never_touched() {
        let mut runs: Vec<MapRun> = (0..5).rev().map(|i| run("home", i, true)).collect();
        runs[4].pinned = true;
        runs[3].finished_ms = None;
        let d: Vec<RunDisk> = runs.iter().map(|r| disk(r, 50)).collect();
        let plan = plan_cleanup(&runs, &d, &StorageSettings { keep_videos: 0, cap_mb: 100 });
        assert!(!plan.runs.contains(&"home-0".to_string()) && !plan.runs.contains(&"home-1".to_string()));
        assert!(!videos_of(&plan).contains(&"home-0") && !videos_of(&plan).contains(&"home-1"));
        assert!(plan.runs.contains(&"home-2".to_string()));
    }

    #[test]
    fn a_failed_step_makes_a_failure_and_settings_stay_in_range() {
        let mut r = run("home", 1, true);
        r.steps.push(EvidenceStep { status: StepStatus::Fail, ..EvidenceStep::default() });
        assert!(r.failed());
        r.interrupted = true;
        assert!(!r.failed(), "cut off, not failed");
        assert_eq!(StorageSettings { keep_videos: 999, cap_mb: 1 }.clamped(), StorageSettings { keep_videos: 50, cap_mb: 100 });
        assert!(is_video("run.MP4") && is_video("a/b.webm") && !is_video("live.jpg"));
    }
}
