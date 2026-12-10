use crate::ids::FeatureId;
use crate::ports::ProcessView;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Journey {
    pub name: String,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub pass_when: String,
    #[serde(default)]
    pub watch_out: String,
    /// A command that checks this journey, such as an end-to-end test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapScreen {
    pub id: String,
    pub name: String,
    pub route: String,
    /// Files that make up the screen; a feature that changes one of them changed the screen.
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub journeys: Vec<Journey>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapArea {
    pub name: String,
    pub screens: Vec<MapScreen>,
}

/// Shared by the team as `threadline/map.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeatureMap {
    pub areas: Vec<MapArea>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreenChange {
    pub feature: FeatureId,
    pub title: String,
    pub shipped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Passing,
    Failing,
    Running,
    Changing,
    Untested,
    /// The journey file its command names isn't there.
    NoJourney,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapScreenView {
    pub id: String,
    pub health: Health,
    pub changed_by: Vec<ScreenChange>,
    pub last_run: Option<ProcessView>,
    /// The newest recorded run, with its cover screenshot.
    pub latest: Option<crate::evidence::RunSummary>,
    /// A run of this screen going now, whoever started it.
    pub running: Option<RunningNow>,
    /// New since the map last followed the code, or its route is gone.
    pub mark: Option<crate::living::ScreenMark>,
    /// Commits and shipped features that changed the screen's files since its last passing run.
    pub out_of_date: Vec<crate::living::ChangeCause>,
    /// The newest agent update of this screen's journeys.
    pub repair: Option<crate::living::JourneyRepair>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunningNow {
    pub run: String,
    pub feature: Option<FeatureId>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    /// The step on screen now.
    pub step: Option<String>,
    pub done: u32,
    pub total: u32,
}

impl RunningNow {
    pub fn of(r: &crate::evidence::MapRun) -> Self {
        let done = r.steps.len() as u32;
        RunningNow {
            run: r.id.clone(),
            feature: r.feature.clone(),
            started_ms: r.started_ms,
            step: r.current.as_ref().map(|s| if s.name.is_empty() { s.journey.clone() } else { s.name.clone() }),
            done,
            total: done + u32::from(r.current.is_some()) + r.pending.len() as u32,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapView {
    pub exists: bool,
    pub map: FeatureMap,
    pub screens: Vec<MapScreenView>,
    /// Screens waiting to run one after another, such as auto-runs after a build.
    pub queue: crate::evidence::QueueView,
    pub living: crate::living::LivingView,
}

/// A map screen a feature changes, with the runs made in that feature's folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeatureScreen {
    pub id: String,
    pub name: String,
    pub route: String,
    /// Some journey on the screen has a command to run.
    pub runnable: bool,
    /// Newest first.
    pub runs: Vec<crate::evidence::MapRun>,
}

/// The screens a feature changes and the repository's run queue, for the feature's Checks step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeatureScreens {
    pub map_exists: bool,
    pub screens: Vec<FeatureScreen>,
    pub queue: crate::evidence::QueueView,
    pub auto_runs: bool,
}

impl MapScreen {
    pub fn touches(&self, changed: &str) -> bool {
        self.files.iter().any(|f| changed == f || changed.starts_with(&format!("{}/", f.trim_end_matches('/'))))
    }

    /// Every journey's command, run one after another.
    pub fn command(&self) -> Option<String> {
        let cmds: Vec<&str> = self.journeys.iter().filter_map(|j| j.command.as_deref()).map(str::trim).filter(|c| !c.is_empty()).collect();
        let mut unique: Vec<&str> = Vec::new();
        for c in cmds {
            if !unique.contains(&c) {
                unique.push(c);
            }
        }
        (!unique.is_empty()).then(|| unique.join(" && "))
    }
}

/// A screen's health from its newest run, or from the process when no run was recorded.
pub fn health(last: Option<&ProcessView>, latest: Option<&crate::evidence::RunSummary>, changing: bool) -> Health {
    let running = last.is_some_and(|p| p.running) || latest.is_some_and(|r| r.running);
    let passed = latest.map(|r| r.passed).or_else(|| last.map(|p| p.exit_code == Some(0)));
    match passed {
        _ if running => Health::Running,
        Some(false) if latest.is_some_and(|r| r.no_journey) => Health::NoJourney,
        Some(false) => Health::Failing,
        _ if changing => Health::Changing,
        Some(true) => Health::Passing,
        None => Health::Untested,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screens_know_their_files_commands_and_health() {
        let j = |c: Option<&str>| Journey { name: "j".into(), command: c.map(String::from), ..Journey::default() };
        let s = MapScreen { id: "home".into(), name: "Home".into(), route: "/".into(), files: vec!["src/app".into(), "index.html".into()], journeys: vec![j(Some("npm test")), j(Some("npm test")), j(Some("npx playwright test home")), j(None)] };
        assert!(s.touches("src/app/page.tsx") && s.touches("index.html") && !s.touches("src/apple.ts"));
        assert_eq!(s.command().as_deref(), Some("npm test && npx playwright test home"));
        let done = |code| ProcessView { command: "c".into(), running: false, exit_code: Some(code), output: String::new() };
        assert_eq!(health(Some(&done(1)), None, false), Health::Failing);
        assert_eq!(health(Some(&done(0)), None, true), Health::Changing);
        assert_eq!(health(None, None, false), Health::Untested);
        let run = |passed, running| crate::evidence::RunSummary { id: "r".into(), started_ms: 0, running, passed, steps: 0, steps_passed: 0, cover: None, no_journey: false };
        let gone = crate::evidence::RunSummary { no_journey: true, ..run(false, false) };
        assert_eq!(health(Some(&done(1)), Some(&gone), true), Health::NoJourney, "a missing journey file isn't a failure");
        assert_eq!(health(None, Some(&run(false, false)), false), Health::Failing, "a recorded run outlives the process");
        assert_eq!(health(Some(&done(0)), Some(&run(false, false)), false), Health::Failing, "steps can fail with exit 0");
        assert_eq!(health(None, Some(&run(true, false)), false), Health::Passing);
        assert_eq!(health(None, Some(&run(false, true)), false), Health::Running);
    }
}
