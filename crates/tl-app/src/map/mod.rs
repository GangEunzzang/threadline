mod prototype;

use tl_core::t;
use crate::{App, AppError, AppResult};
use crate::session::SendOptions;
use tl_core::evidence::{to_prune, MapRun, RunSummary, StepStatus};
use tl_core::map::{health, FeatureMap, MapScreen, MapView, ScreenChange, MapScreenView};
use tl_core::FeatureView;

/// The end of the output kept with a run, enough to explain a failure that wrote no steps.
const OUTPUT_TAIL: usize = 6_000;

pub(crate) fn run_id(now: i64, screen: &str) -> String {
    let safe: String = screen.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).take(40).collect();
    format!("{now}-{safe}")
}

pub(crate) fn tail(text: &str) -> String {
    let start = text.len().saturating_sub(OUTPUT_TAIL);
    let start = (start..text.len()).find(|&i| text.is_char_boundary(i)).unwrap_or(text.len());
    text[start..].to_string()
}

/// What a screen's journey commands are told: where to write evidence, which screen, which journeys.
pub(crate) fn journey_env(s: &MapScreen, dir: &std::path::Path) -> Vec<(String, String)> {
    let journeys = s.journeys.iter().filter(|j| j.command.as_deref().is_some_and(|c| !c.trim().is_empty())).map(|j| j.name.replace(',', " ")).collect::<Vec<_>>().join(",");
    vec![
        ("THREADLINE_RUN_DIR".to_string(), dir.display().to_string()),
        ("THREADLINE_SCREEN".to_string(), s.id.clone()),
        ("THREADLINE_JOURNEYS".to_string(), journeys),
    ]
}

impl App {
    fn map_key(&self, screen: &str) -> String {
        format!("{}#map#{screen}", self.repo().display())
    }

    fn screen(&self, map: &FeatureMap, id: &str) -> AppResult<MapScreen> {
        map.areas.iter().flat_map(|a| &a.screens).find(|s| s.id == id).cloned().ok_or_else(|| AppError::Rejected(t!("No such screen on the map.", "지도에 그런 화면이 없어요.")))
    }

    /// Finishes runs whose command has ended, reads their evidence, and drops old runs.
    fn settle_runs(&self, screen: &str) -> Vec<MapRun> {
        let ports = &self.inner.ports;
        let mut runs = ports.runs.list(self.repo(), screen);
        let process = ports.processes.view(&self.map_key(screen));
        for (i, run) in runs.iter_mut().enumerate().filter(|(_, r)| r.running()) {
            let ended = match &process {
                Some(p) if i == 0 && p.command == run.command => (!p.running).then(|| (p.exit_code, tail(&p.output))),
                _ => None,
            };
            match ended {
                Some((code, output)) => {
                    run.exit_code = code;
                    run.output = output;
                    if let Some(m) = ports.runs.manifest(self.repo(), &run.id) {
                        run.target = m.target;
                        run.steps = m.steps;
                        run.video = m.video;
                    }
                    run.current = None;
                    run.pending = Vec::new();
                    run.live = None;
                }
                None if i == 0 && process.as_ref().is_some_and(|p| p.running) => {
                    // Shown, not saved: the command rewrites its manifest as it goes.
                    if let Some(m) = ports.runs.manifest(self.repo(), &run.id) {
                        run.target = m.target;
                        run.steps = m.steps;
                        run.current = m.current;
                        run.pending = m.pending;
                        run.live = m.live;
                    }
                    continue;
                }
                None => run.interrupted = true,
            }
            run.finished_ms = Some(ports.clock.now_ms());
            let _ = ports.runs.save(self.repo(), run);
        }
        let gone = to_prune(&runs);
        for id in &gone {
            ports.runs.remove(self.repo(), id);
        }
        runs.retain(|r| !gone.contains(&r.id));
        runs
    }

    pub fn feature_map(&self) -> AppResult<MapView> {
        let saved = self.inner.ports.maps.read(self.repo())?;
        let exists = saved.is_some();
        let map = saved.unwrap_or_default();
        let features = self.list_features()?;
        let screens = map
            .areas
            .iter()
            .flat_map(|a| &a.screens)
            .map(|s| {
                let changed_by: Vec<ScreenChange> = features
                    .iter()
                    .filter(|f| f.files.iter().any(|c| s.touches(&c.path)))
                    .map(|f| ScreenChange { feature: f.id.clone(), title: f.title.clone(), shipped: f.shipped.as_ref().is_some_and(|x| !x.stale) })
                    .collect();
                let last_run = self.inner.ports.processes.view(&self.map_key(&s.id));
                let latest = self.settle_runs(&s.id).first().map(RunSummary::from);
                let changing = changed_by.iter().any(|c| !c.shipped);
                MapScreenView { id: s.id.clone(), health: health(last_run.as_ref(), latest.as_ref(), changing), changed_by, last_run, latest }
            })
            .collect();
        Ok(MapView { exists, map, screens })
    }

    pub fn draft_map(&self) -> AppResult<FeatureMap> {
        let checks = self.inner.ports.config.read(self.repo())?.and_then(|c| c.checks).or_else(|| self.inner.ports.checks.suggest(self.repo()));
        Ok(self.inner.ports.maps.draft(self.repo(), checks.as_deref(), &self.scan_scope()))
    }

    pub fn save_map(&self, map: &FeatureMap) -> AppResult<MapView> {
        let mut ids = std::collections::HashSet::new();
        for s in map.areas.iter().flat_map(|a| &a.screens) {
            if s.name.trim().is_empty() || s.id.trim().is_empty() {
                return Err(AppError::Rejected(t!("Every screen needs a name and an id.", "모든 화면에 이름과 id가 있어야 해요.")));
            }
            if !ids.insert(s.id.clone()) {
                return Err(AppError::Rejected(t!("Two screens share the id {}.", "두 화면이 같은 id {}를 쓰고 있어요.", s.id)));
            }
        }
        self.inner.ports.maps.write(self.repo(), map)?;
        self.feature_map()
    }

    /// Runs the screen's journey commands from the repository root, in a fresh run folder the commands can write evidence to.
    pub fn run_screen(&self, screen: &str) -> AppResult<MapView> {
        let view = self.feature_map()?;
        let s = self.screen(&view.map, screen)?;
        let command = s.command().ok_or_else(|| AppError::Rejected(t!("Give a journey a command first, such as an end-to-end test.", "먼저 사용 흐름에 명령을 정해 주세요. 예: end-to-end 테스트")))?;
        if self.inner.ports.processes.view(&self.map_key(screen)).is_some_and(|p| p.running) {
            return Err(AppError::Rejected(t!("This screen is already running.", "이 화면은 이미 실행 중이에요.")));
        }
        let ports = &self.inner.ports;
        let now = ports.clock.now_ms();
        let id = run_id(now, screen);
        let dir = ports.runs.folder(self.repo(), &id)?;
        let env = journey_env(&s, &dir);
        ports.runs.save(self.repo(), &MapRun { id: id.clone(), screen: screen.into(), command: command.clone(), started_ms: now, ..MapRun::default() })?;
        if let Err(e) = ports.processes.start_with(&self.map_key(screen), self.repo(), &command, &env) {
            ports.runs.remove(self.repo(), &id);
            return Err(e.into());
        }
        self.feature_map()
    }

    /// Journey runs still going, so an update or a daemon swap waits for them.
    pub fn running_map_runs(&self) -> usize {
        let Ok(Some(map)) = self.inner.ports.maps.read(self.repo()) else { return 0 };
        map.areas.iter().flat_map(|a| &a.screens).filter(|s| self.inner.ports.processes.view(&self.map_key(&s.id)).is_some_and(|p| p.running)).count()
    }

    /// Runs of one screen, newest first.
    pub fn screen_runs(&self, screen: &str) -> AppResult<Vec<MapRun>> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        self.screen(&map, screen)?;
        Ok(self.settle_runs(screen))
    }

    /// A screenshot or screen tree from a run.
    pub fn run_file(&self, run: &str, name: &str) -> AppResult<String> {
        Ok(self.inner.ports.runs.file(self.repo(), run, name)?)
    }

    /// Sends a failing step to an agent with its screenshot: to the feature changing this screen, or as a new feature.
    pub fn send_back_step(&self, screen: &str, run: &str, step: usize) -> AppResult<FeatureView> {
        let view = self.feature_map()?;
        let s = self.screen(&view.map, screen)?;
        let found = self.settle_runs(screen).into_iter().find(|r| r.id == run).ok_or_else(|| AppError::Rejected(t!("That run is gone.", "그 실행 기록은 지워졌어요.")))?;
        let st = found.steps.get(step).ok_or_else(|| AppError::Rejected(t!("That step isn't in the run.", "그 단계는 실행 기록에 없어요.")))?;
        if st.status != StepStatus::Fail {
            return Err(AppError::Rejected(t!("Only a failed step can be sent back.", "실패한 단계만 보낼 수 있어요.")));
        }
        let shot = st.screenshot.as_deref().and_then(|f| self.inner.ports.runs.path(self.repo(), run, f));
        let journey = if st.journey.is_empty() { s.name.clone() } else { st.journey.clone() };
        let mut text = t!(
            "On the {} screen ({}), the journey \"{journey}\" failed at the step \"{}\": {}",
            "{} 화면({})에서 \"{journey}\" 사용 흐름이 \"{}\" 단계에서 실패했어요: {}",
            s.name,
            s.route,
            st.name,
            if st.detail.is_empty() { "-" } else { &st.detail }
        );
        match &shot {
            Some(p) => text.push_str(&t!("\nThe screenshot from that moment: {}", "\n그 순간의 스크린샷: {}", p.display())),
            None => text.push_str(&t!("\nThere is no screenshot for this step.", "\n이 단계에는 스크린샷이 없어요.")),
        }
        text.push_str(&t!("\nFix it so the step passes, then say what you changed.", "\n이 단계가 통과하도록 고친 뒤 무엇을 바꿨는지 알려 주세요."));
        if let Some(c) = view.screens.iter().find(|v| v.id == screen).and_then(|v| v.changed_by.iter().find(|c| !c.shipped)) {
            let options = SendOptions { attachments: shot.iter().map(|p| p.display().to_string()).collect(), ..SendOptions::default() };
            return self.send_message(&c.feature, &text, options);
        }
        self.create_feature(&format!("{}\n{text}", t!("Fix the {} screen", "{} 화면 고치기", s.name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_ids_and_output_tails_are_safe() {
        assert_eq!(run_id(5, "Home / 홈"), "5-home----");
        let long = "가".repeat(5_000);
        let t = tail(&long);
        assert!(t.len() <= OUTPUT_TAIL && t.chars().all(|c| c == '가'));
    }
}
