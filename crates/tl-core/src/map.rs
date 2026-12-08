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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapScreenView {
    pub id: String,
    pub health: Health,
    pub changed_by: Vec<ScreenChange>,
    pub last_run: Option<ProcessView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapView {
    pub exists: bool,
    pub map: FeatureMap,
    pub screens: Vec<MapScreenView>,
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

pub fn health(last: Option<&ProcessView>, changing: bool) -> Health {
    match last {
        Some(p) if p.running => Health::Running,
        Some(p) if p.exit_code != Some(0) => Health::Failing,
        _ if changing => Health::Changing,
        Some(_) => Health::Passing,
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
        assert_eq!(health(Some(&done(1)), false), Health::Failing);
        assert_eq!(health(Some(&done(0)), true), Health::Changing);
        assert_eq!(health(None, false), Health::Untested);
    }
}
