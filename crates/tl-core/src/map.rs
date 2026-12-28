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
    /// The screen this one opens from, such as a list for its detail page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "ScreenKind::is_page")]
    pub kind: ScreenKind,
    /// A person named or placed it; drafting again keeps its name and area.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ScreenKind {
    #[default]
    Page,
    Detail,
    Modal,
    Tab,
}

impl ScreenKind {
    pub fn is_page(&self) -> bool {
        *self == ScreenKind::Page
    }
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
    /// How the screen looks in the feature's newest run next to the repository's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<crate::visual::VisualBadge>,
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
    /// When the screen was last photographed in the running app.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub photo: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PhotoPhase {
    /// The app is starting.
    Starting,
    Taking,
    /// Every page looks the same, as when each one shows the sign-in page, or the test account didn't get in; `error` says why.
    SignIn,
    Failed,
    Done,
}

/// Photographing the map's screens in the running web app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PhotosView {
    pub phase: PhotoPhase,
    pub done: u32,
    pub total: u32,
    /// The screen being photographed now.
    pub current: Option<String>,
    pub error: Option<String>,
    /// Screens whose page couldn't be photographed.
    pub missed: Vec<String>,
}

impl PhotosView {
    pub fn going(&self) -> bool {
        matches!(self.phase, PhotoPhase::Starting | PhotoPhase::Taking)
    }
}

/// Whether so many of the pages look the same that they are most likely one page, such as sign-in.
pub fn all_one_page(looks: &[u64]) -> bool {
    let most = looks.iter().map(|l| looks.iter().filter(|o| *o == l).count()).max().unwrap_or(0);
    looks.len() >= 5 && most * 5 >= looks.len() * 4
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

impl MapScreen {
    /// The page to open for a photo: a web route that needs no value filled in.
    pub fn page(&self) -> Option<&str> {
        (self.kind != ScreenKind::Modal && self.route.starts_with('/') && !self.route.contains([':', '[', '{', '*', '$', ' ', '('])).then_some(self.route.as_str())
    }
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
    pub photos: Option<PhotosView>,
    /// The repository has a web app to start and photograph.
    pub can_photo: bool,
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
    /// The repository's own newest finished run, from before the feature's change.
    pub before: Option<crate::evidence::RunSummary>,
    /// The feature's newest run.
    pub after: Option<crate::evidence::RunSummary>,
    /// Journeys the feature adds or changes on this screen.
    pub journeys: Vec<JourneyChange>,
    /// On the feature's map only: the feature adds the screen.
    pub added: bool,
    /// The feature's newest finished capture next to the repository's newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<crate::visual::VisualDiff>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum JourneyEdit {
    Added,
    Updated,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct JourneyChange {
    pub name: String,
    pub edit: JourneyEdit,
}

/// Journeys a feature adds or changes on a screen: by its copy of the map, or by changing a file a journey's command names.
pub fn journey_changes(main: Option<&MapScreen>, mine: Option<&MapScreen>, changed: &[String]) -> Vec<JourneyChange> {
    let Some(screen) = mine.or(main) else { return Vec::new() };
    screen
        .journeys
        .iter()
        .filter_map(|j| {
            let before = main.and_then(|m| m.journeys.iter().find(|b| b.name == j.name));
            let edit = match before {
                None if mine.is_some() => JourneyEdit::Added,
                Some(b) if b != j => JourneyEdit::Updated,
                _ if j.command.as_deref().is_some_and(|c| names_changed_file(c, changed)) => JourneyEdit::Updated,
                _ => return None,
            };
            Some(JourneyChange { name: j.name.clone(), edit })
        })
        .collect()
}

fn names_changed_file(command: &str, changed: &[String]) -> bool {
    command.split_whitespace().map(|w| w.trim_matches(|c| c == '"' || c == '\'')).any(|w| changed.iter().any(|f| f == w || w.ends_with(&format!("/{f}"))))
}

/// The screens a feature changes and the repository's run queue, for the feature's Checks step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeatureScreens {
    pub map_exists: bool,
    pub screens: Vec<FeatureScreen>,
    pub queue: crate::evidence::QueueView,
    pub auto_runs: bool,
    /// Whether the repository has screens at all; a backend-only one shows `domains` instead.
    #[serde(default)]
    pub kind: crate::domains::RepoKind,
    #[serde(default)]
    pub domains: Vec<crate::domains::TouchedDomain>,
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
        let s = MapScreen { id: "home".into(), name: "Home".into(), route: "/".into(), files: vec!["src/app".into(), "index.html".into()], journeys: vec![j(Some("npm test")), j(Some("npm test")), j(Some("npx playwright test home")), j(None)], ..MapScreen::default() };
        assert!(s.touches("src/app/page.tsx") && s.touches("index.html") && !s.touches("src/apple.ts"));
        assert_eq!(s.command().as_deref(), Some("npm test && npx playwright test home"));
        let done = |code| ProcessView { command: "c".into(), running: false, exit_code: Some(code), output: String::new() };
        assert_eq!(health(Some(&done(1)), None, false), Health::Failing);
        assert_eq!(health(Some(&done(0)), None, true), Health::Changing);
        assert_eq!(health(None, None, false), Health::Untested);
        let run = |passed, running| crate::evidence::RunSummary { id: "r".into(), started_ms: 0, running, passed, steps: 0, steps_passed: 0, cover: None, no_journey: false, tested: None };
        let gone = crate::evidence::RunSummary { no_journey: true, ..run(false, false) };
        assert_eq!(health(Some(&done(1)), Some(&gone), true), Health::NoJourney, "a missing journey file isn't a failure");
        assert_eq!(health(None, Some(&run(false, false)), false), Health::Failing, "a recorded run outlives the process");
        assert_eq!(health(Some(&done(0)), Some(&run(false, false)), false), Health::Failing, "steps can fail with exit 0");
        assert_eq!(health(None, Some(&run(true, false)), false), Health::Passing);
        assert_eq!(health(None, Some(&run(false, true)), false), Health::Running);
    }

    #[test]
    fn a_feature_adds_or_updates_journeys_by_its_map_or_their_files() {
        let j = |name: &str, step: &str, command: &str| Journey { name: name.into(), steps: vec![step.into()], command: Some(command.into()), ..Journey::default() };
        let screen = |journeys| MapScreen { id: "cart".into(), name: "Cart".into(), route: "/cart".into(), journeys, ..MapScreen::default() };
        let main = screen(vec![j("Pay", "Press pay", "node e2e/pay.mjs"), j("Empty", "Open it", "node e2e/empty.mjs"), j("Coupon", "Type a code", "node e2e/coupon.mjs")]);
        let mine = screen(vec![j("Pay", "Press pay now", "node e2e/pay.mjs"), j("Empty", "Open it", "node e2e/empty.mjs"), j("Coupon", "Type a code", "node e2e/coupon.mjs"), j("Free shipping", "Add 3", "node e2e/ship.mjs")]);
        let changed = vec!["e2e/coupon.mjs".to_string()];
        let got: Vec<(String, JourneyEdit)> = journey_changes(Some(&main), Some(&mine), &changed).into_iter().map(|c| (c.name, c.edit)).collect();
        assert_eq!(got, vec![("Pay".into(), JourneyEdit::Updated), ("Coupon".into(), JourneyEdit::Updated), ("Free shipping".into(), JourneyEdit::Added)]);
        let only_files: Vec<String> = journey_changes(Some(&main), None, &changed).into_iter().map(|c| c.name).collect();
        assert_eq!(only_files, vec!["Coupon"], "without the feature's map, only journeys whose files changed");
        assert_eq!(journey_changes(None, Some(&mine), &[]).len(), 4, "a screen the feature adds brings all its journeys");
        assert!(journey_changes(None, None, &changed).is_empty());
    }

    #[test]
    fn only_pages_without_a_value_to_fill_in_are_photographed() {
        let at = |route: &str| MapScreen { route: route.into(), ..MapScreen::default() };
        assert_eq!(at("/m/login").page(), Some("/m/login"));
        assert!(["/student/[id]", "/t/:team", "Settings", ""].iter().all(|r| at(r).page().is_none()));
    }

    #[test]
    fn many_equal_pages_are_one_page() {
        assert!(all_one_page(&[1, 1, 1, 1, 2]));
        assert!(!all_one_page(&[1, 1, 1, 1]), "too few to tell");
        assert!(!all_one_page(&[1, 1, 1, 2, 3]));
    }
}
