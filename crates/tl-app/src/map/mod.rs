mod android;
mod checkout;
mod living;
mod photos;
mod test_account;
mod prototype;
mod queue;
mod ready;
mod repair;
mod storage;

pub(crate) use photos::Photos;
pub(crate) use queue::Queue;

use tl_core::t;
use crate::{App, AppError, AppResult};
use crate::session::SendOptions;
use tl_core::evidence::{baseline, pair_steps, pixel_change, step_change, to_prune, MapRun, RunComparison, RunSummary, StepPair, StepStatus};
use tl_core::map::{health, journey_changes, FeatureMap, FeatureScreen, FeatureScreens, MapScreen, MapView, ScreenChange, MapScreenView};
use tl_core::visual::{base_run, compare_runs, PixelDiffInput, ScreenVisual, VisualBadge, VisualDiff};
use tl_core::{EventKind, FeatureId, FeatureView};

/// The end of the output kept with a run, enough to explain a failure that wrote no steps.
const OUTPUT_TAIL: usize = 6_000;
const MAP_FILE: &str = "threadline/map.json";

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
    /// Runs in a feature's folder have their own process, so they can go while the repository's own run of the screen does.
    fn map_key(&self, screen: &str, feature: Option<&FeatureId>) -> String {
        match feature {
            Some(f) => format!("{}#map#{screen}#{f}", self.repo().display()),
            None => format!("{}#map#{screen}", self.repo().display()),
        }
    }

    fn screen(&self, map: &FeatureMap, id: &str) -> AppResult<MapScreen> {
        map.areas.iter().flat_map(|a| &a.screens).find(|s| s.id == id).cloned().ok_or_else(|| AppError::Rejected(t!("No such screen on the map.", "지도에 그런 화면이 없어요.")))
    }

    /// Finishes runs whose command has ended, reads their evidence, and drops old runs.
    fn settle_runs(&self, screen: &str) -> Vec<MapRun> {
        let ports = &self.inner.ports;
        let guard = self.inner.settling.lock();
        let mut runs = ports.runs.list(self.repo(), screen);
        let mine = self.inner.map_runs.lock().map(|m| m.clone()).unwrap_or_default();
        let mut ended_runs = Vec::new();
        let mut ended_here = Vec::new();
        for run in runs.iter_mut() {
            if !run.running() {
                continue;
            }
            let key = self.map_key(screen, run.feature.as_ref());
            let process = if mine.get(&key) == Some(&run.id) { ports.processes.view(&key) } else { None };
            let elsewhere = process.is_none() && run.service.is_some_and(|s| s != std::process::id() && ports.processes.service_alive(s));
            let ended = match &process {
                Some(p) if p.command == run.command => (!p.running).then(|| (p.exit_code, tail(&p.output))),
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
                        run.needs = m.needs.into_iter().filter_map(tl_core::blocker::Need::into_blocker).collect();
                    }
                    run.current = None;
                    run.pending = Vec::new();
                    run.live = None;
                    run.stream = None;
                }
                None if elsewhere || process.as_ref().is_some_and(|p| p.running) => {
                    // Shown, not saved: the command rewrites its manifest as it goes.
                    if let Some(m) = ports.runs.manifest(self.repo(), &run.id) {
                        run.target = m.target;
                        run.steps = m.steps;
                        run.current = m.current;
                        run.pending = m.pending;
                        run.live = m.live;
                        run.stream = m.stream.or_else(|| m.device.as_deref().and_then(|d| ports.runs.device_stream(d)));
                    }
                    continue;
                }
                None => {
                    run.interrupted = true;
                    run.stream = None;
                }
            }
            run.finished_ms = Some(ports.clock.now_ms());
            let _ = ports.runs.save(self.repo(), run);
            if run.feature.is_some() && !run.interrupted {
                ended_runs.push(run.clone());
            } else if run.feature.is_none() {
                ended_here.push(run.clone());
            }
        }
        for i in 0..runs.len() {
            if ended_runs.iter().any(|r| r.id == runs[i].id) {
                runs[i].visual = self.visual_of(&runs[i], &runs);
                let _ = ports.runs.save(self.repo(), &runs[i]);
            }
        }
        let gone = to_prune(&runs);
        for id in &gone {
            ports.runs.remove(self.repo(), id);
        }
        runs.retain(|r| !gone.contains(&r.id));
        drop(guard);
        if !ended_runs.is_empty() || !ended_here.is_empty() {
            storage::apply(&mut runs, &self.clean_storage());
        }
        for run in ended_runs {
            self.record_screen_run(&run);
        }
        for run in ended_here {
            self.after_screen_run(&run);
        }
        runs
    }

    fn record_screen_run(&self, run: &MapRun) {
        let Some(feature) = &run.feature else { return };
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        let name = self.screen(&map, &run.screen).map(|s| s.name).unwrap_or_else(|_| run.screen.clone());
        let s = RunSummary::from(run);
        let _ = self.record(feature, EventKind::ScreenRunFinished { run: run.id.clone(), screen: run.screen.clone(), name, passed: s.passed, steps: s.steps, steps_passed: s.steps_passed, auto: run.auto });
    }

    pub fn feature_map(&self) -> AppResult<MapView> {
        let saved = self.inner.ports.maps.read(self.repo())?;
        let exists = saved.is_some();
        let map = saved.unwrap_or_default();
        let features = self.list_features()?;
        let copies: Vec<Option<FeatureMap>> = features.iter().map(|f| self.feature_copy(&f.id, f)).collect();
        let settled: Vec<Vec<MapRun>> = map.areas.iter().flat_map(|a| &a.screens).map(|s| self.settle_runs(&s.id)).collect();
        self.settle_repairs();
        let life = self.living();
        let screens = map
            .areas
            .iter()
            .flat_map(|a| &a.screens)
            .zip(settled)
            .map(|(s, runs)| {
                let changed_by: Vec<ScreenChange> = features
                    .iter()
                    .zip(&copies)
                    .filter(|(f, copy)| f.files.iter().any(|c| s.touches(&c.path)) || copy.as_ref().is_some_and(|m| screen_on(m, &s.id).is_some_and(|x| x.journeys != s.journeys)))
                    .map(|(f, _)| {
                        let visual = runs.iter().find(|r| r.feature.as_ref() == Some(&f.id) && !r.running()).and_then(|r| r.visual.as_ref().map(|v| VisualBadge { kind: v.kind, share: v.share, run: r.id.clone() }));
                        ScreenChange { feature: f.id.clone(), title: f.title.clone(), shipped: f.shipped.as_ref().is_some_and(|x| !x.stale), visual }
                    })
                    .collect();
                let last_run = self.inner.ports.processes.view(&self.map_key(&s.id, None));
                let latest = runs.iter().find(|r| r.feature.is_none()).map(RunSummary::from);
                let running = runs.iter().find(|r| r.running()).map(tl_core::map::RunningNow::of);
                let changing = changed_by.iter().any(|c| !c.shipped);
                let passed_ms = runs.iter().find(|r| r.feature.is_none() && r.passed()).map(|r| r.started_ms);
                let out_of_date = life.out_of_date(&s.id, passed_ms);
                MapScreenView {
                    id: s.id.clone(),
                    health: health(last_run.as_ref(), latest.as_ref(), changing),
                    changed_by,
                    last_run,
                    latest,
                    running,
                    mark: life.mark(&s.id),
                    out_of_date,
                    repair: life.repair_for(&s.id).cloned(),
                    photo: self.inner.ports.captures.photo_at(self.repo(), &s.id),
                }
            })
            .collect();
        let living = self.living_view(&life);
        Ok(MapView { exists, map, screens, queue: self.queue_view(), living, photos: self.photos_view(), can_photo: self.can_photo() })
    }

    pub fn draft_map(&self) -> AppResult<FeatureMap> {
        let checks = self.inner.ports.config.read(self.repo())?.and_then(|c| c.checks).or_else(|| self.inner.ports.checks.suggest(self.repo()));
        let drafted = self.inner.ports.maps.draft(self.repo(), checks.as_deref(), &self.scan_scope());
        Ok(match self.inner.ports.maps.read(self.repo()).ok().flatten() {
            Some(saved) => tl_core::living::redraft(&saved, &drafted),
            None => drafted,
        })
    }

    pub fn save_map(&self, map: &FeatureMap) -> AppResult<MapView> {
        let mut ids = std::collections::HashSet::new();
        for s in map.areas.iter().flat_map(|a| &a.screens) {
            if s.name.trim().is_empty() || s.id.trim().is_empty() {
                return Err(AppError::Rejected(t!("Every screen needs a name and an id.", "모든 화면에 이름과 id가 있어야 해요.")));
            }
            if !ids.insert(s.id.clone()) {
                return Err(AppError::Rejected(t!("Two screens share the id {}.", "두 화면이 같은 id {}을(를) 쓰고 있어요.", s.id)));
            }
        }
        self.inner.ports.maps.write(self.repo(), map)?;
        self.feature_map()
    }

    /// Runs the screen's journey commands from the repository root, in a fresh run folder the commands can write evidence to.
    pub fn run_screen(&self, screen: &str) -> AppResult<MapView> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let s = self.screen(&map, screen)?;
        let going = self.inner.ports.processes.view(&self.map_key(screen, None)).is_some_and(|p| p.running) || self.queue_view().current.is_some_and(|c| c.feature.is_none() && c.screen == screen);
        if !going {
            self.start_run(&s, None, false)?;
        }
        self.feature_map()
    }

    /// Runs the screen like `run_screen`; when the Mac stops it and the repository fixes the Mac without asking, it gets the Mac ready and runs it again.
    pub fn run_screen_recovering(&self, screen: &str) -> AppResult<MapView> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let s = self.screen(&map, screen)?;
        let going = self.inner.ports.processes.view(&self.map_key(screen, None)).is_some_and(|p| p.running) || self.queue_view().current.is_some_and(|c| c.feature.is_none() && c.screen == screen);
        if !going {
            let id = self.start_run(&s, None, false)?;
            let app = self.clone();
            std::thread::spawn(move || app.recover(s, id));
        }
        self.feature_map()
    }

    /// Starts one run of a screen's journeys, in the feature's folder when one is given. Returns the run's id.
    fn start_run(&self, s: &MapScreen, feature: Option<&FeatureView>, auto: bool) -> AppResult<String> {
        let command = s.command().ok_or_else(|| AppError::Rejected(t!("Give a journey a command first, such as an end-to-end test.", "먼저 사용 흐름에 명령을 정해 주세요. 예: end-to-end 테스트")))?;
        let key = self.map_key(&s.id, feature.map(|f| &f.id));
        if self.inner.ports.processes.view(&key).is_some_and(|p| p.running) {
            return Err(AppError::Rejected(t!("This screen is already running.", "이 화면은 이미 실행 중이에요.")));
        }
        let cwd = match feature {
            Some(f) => std::path::PathBuf::from(self.ensure_worktree_for(&f.id, f)?.1),
            None => self.repo().to_path_buf(),
        };
        let ports = &self.inner.ports;
        let now = ports.clock.now_ms();
        let id = run_id(now, &s.id);
        let dir = ports.runs.folder(self.repo(), &id)?;
        let mut env = self.run_env(feature.map(|f| &f.id), &cwd)?;
        env.extend(journey_env(s, &dir));
        self.add_device_env(&mut env);
        crate::computer::add_path(&mut env, &ports.agent_env);
        let tested = self.tested_code(&cwd);
        let run = MapRun { id: id.clone(), screen: s.id.clone(), command: command.clone(), started_ms: now, feature: feature.map(|f| f.id.clone()), auto, service: Some(std::process::id()), tested, ..MapRun::default() };
        let _settling = self.inner.settling.lock();
        ports.runs.save(self.repo(), &run)?;
        if let Err(e) = ports.processes.start_with(&key, &cwd, &command, &env) {
            ports.runs.remove(self.repo(), &id);
            return Err(e.into());
        }
        if let Ok(mut mine) = self.inner.map_runs.lock() {
            mine.insert(key.clone(), id.clone());
        }
        Ok(id)
    }

    /// Journey runs still going, so an update or a daemon swap waits for them.
    pub fn running_map_runs(&self) -> usize {
        let Ok(Some(map)) = self.inner.ports.maps.read(self.repo()) else { return 0 };
        let on_repo = map.areas.iter().flat_map(|a| &a.screens).filter(|s| self.inner.ports.processes.view(&self.map_key(&s.id, None)).is_some_and(|p| p.running)).count();
        on_repo + usize::from(self.queue_view().current.is_some())
    }

    /// Runs of one screen, newest first; only one feature's when `feature` is given.
    pub fn screen_runs(&self, screen: &str, feature: Option<&FeatureId>) -> AppResult<Vec<MapRun>> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        self.screen(&map, screen)?;
        let mut runs = self.settle_runs(screen);
        if let Some(f) = feature {
            runs.retain(|r| r.feature.as_ref() == Some(f));
        }
        Ok(runs)
    }

    /// The map screens a feature changes, with the runs made in its folder.
    pub fn feature_screens(&self, id: &FeatureId) -> AppResult<FeatureScreens> {
        let feature = self.load(id)?;
        let saved = self.inner.ports.maps.read(self.repo())?;
        let map_exists = saved.is_some();
        let main = saved.unwrap_or_default();
        let mine = self.feature_copy(id, &feature);
        let changed: Vec<String> = screen_paths(&feature).cloned().collect();
        let screens = feature_screen_list(&main, mine.as_ref(), &feature)
            .into_iter()
            .map(|s| {
                let all = self.settle_runs(&s.id);
                let before = all.iter().find(|r| r.feature.is_none() && !r.running()).map(RunSummary::from);
                let visual = all.iter().find(|r| r.feature.as_ref() == Some(id) && !r.running()).and_then(|r| self.fresh_visual(r, &all));
                let runs: Vec<MapRun> = all.into_iter().filter(|r| r.feature.as_ref() == Some(id)).collect();
                let base = screen_on(&main, &s.id);
                let theirs = mine.as_ref().and_then(|m| screen_on(m, &s.id));
                let journeys = journey_changes(base.as_ref(), theirs.as_ref(), &changed);
                FeatureScreen { runnable: s.command().is_some(), after: runs.first().map(RunSummary::from), before, journeys, added: base.is_none(), id: s.id, name: s.name, route: s.route, runs, visual }
            })
            .collect();
        let auto_runs = self.auto_runs_on();
        let kind = self.repo_kind();
        let domains = self.domain_details().map(|found| tl_core::domains::touched(&found, &changed)).unwrap_or_default();
        Ok(FeatureScreens { map_exists, screens, queue: self.queue_view(), auto_runs, kind, domains })
    }

    /// Queues every screen the feature changes to run in its folder, one at a time.
    pub fn run_feature_screens(&self, id: &FeatureId) -> AppResult<FeatureScreens> {
        self.run_feature_screen_checks(id, None)
    }

    pub fn run_feature_screen_checks(&self, id: &FeatureId, screen: Option<&str>) -> AppResult<FeatureScreens> {
        self.enqueue_feature(id, false, screen)?;
        self.feature_screens(id)
    }

    fn auto_runs_on(&self) -> bool {
        self.repo_config().ok().flatten().is_none_or(|c| c.auto_runs_on())
    }

    /// After a build, unless the repository turned auto-runs off. Failures only show as a warning before ship.
    pub(crate) fn after_build(&self, id: &FeatureId) {
        if self.repair_built(id) || !self.auto_runs_on() || self.inner.ports.probes.strained() {
            return;
        }
        let queue = self.queue_view();
        if queue.ready.is_some() || queue.current.iter().chain(&queue.waiting).any(|r| r.feature.as_ref() == Some(id)) {
            return;
        }
        let app = self.clone();
        let id = id.clone();
        std::thread::spawn(move || {
            if app.get_ready(tl_core::ready::ReadyGoal::Feature { feature: id.clone(), screen: None }, false).is_ok_and(|a| a.go) {
                let _ = app.enqueue_feature(&id, true, None);
            }
        });
    }

    /// The screens a feature's checks run, with commands, or why there are none.
    fn feature_run_screens(&self, id: &FeatureId, screen: Option<&str>) -> AppResult<Vec<MapScreen>> {
        let feature = self.load(id)?;
        crate::qa::idle_run(&feature)?;
        let map = self.inner.ports.maps.read(self.repo())?.ok_or_else(|| AppError::Rejected(t!("Draft the map first, on the Map screen.", "먼저 지도 화면에서 지도를 그려 주세요.")))?;
        let screens: Vec<MapScreen> = feature_screen_list(&map, self.feature_copy(id, &feature).as_ref(), &feature).into_iter().filter(|s| screen.is_none_or(|id| s.id == id) && s.command().is_some()).collect();
        if screens.is_empty() {
            return Err(AppError::Rejected(t!(
                "None of the screens this feature changes has a journey command to run.",
                "이 기능이 바꾸는 화면 중 실행할 사용 흐름 명령이 있는 화면이 없어요."
            )));
        }
        Ok(screens)
    }

    fn enqueue_feature(&self, id: &FeatureId, auto: bool, screen: Option<&str>) -> AppResult<()> {
        let screens = self.feature_run_screens(id, screen)?;
        // The check after a build waits for the Mac to get ready first; a feature that shipped meanwhile has nothing left to warn about.
        if auto && self.load(id)?.shipped.is_some() {
            return Ok(());
        }
        self.enqueue(screens.into_iter().map(|s| tl_core::QueuedRun { feature: Some(id.clone()), screen: s.id, name: s.name, auto, batch: false }).collect());
        Ok(())
    }

    /// A run side by side with the last passing run of the same screen, each step tagged when it changed.
    pub fn compare_run(&self, screen: &str, run: &str) -> AppResult<RunComparison> {
        let runs = self.screen_runs(screen, None)?;
        let now = runs.iter().find(|r| r.id == run).cloned().ok_or_else(|| AppError::Rejected(t!("That run is gone.", "그 실행 기록은 지워졌어요.")))?;
        let Some(before) = baseline(&runs, &now).cloned() else {
            return Ok(RunComparison { run: now, baseline: None, pairs: Vec::new() });
        };
        let pairs = pair_steps(&now.steps, &before.steps)
            .into_iter()
            .map(|(i, j)| {
                let a = i.and_then(|i| now.steps.get(i));
                let b = j.and_then(|j| before.steps.get(j));
                let screen_change = match (a.and_then(|s| s.screenshot.as_deref()), b.and_then(|s| s.screenshot.as_deref())) {
                    (Some(x), Some(y)) => Some(self.screen_change((&now.id, x), (&before.id, y))),
                    (Some(_), None) | (None, Some(_)) if a.is_some() && b.is_some() => Some(1.0),
                    _ => None,
                };
                StepPair { now: i.map(|i| i as u32), before: j.map(|j| j as u32), change: step_change(a, b, screen_change), screen_change }
            })
            .collect();
        Ok(RunComparison { run: now, baseline: Some(before), pairs })
    }

    fn screen_change(&self, a: (&str, &str), b: (&str, &str)) -> f32 {
        let runs = &self.inner.ports.runs;
        match (runs.pixels(self.repo(), a.0, a.1), runs.pixels(self.repo(), b.0, b.1)) {
            (Some(x), Some(y)) => pixel_change(&x, &y),
            _ if runs.same_file(self.repo(), a, b) => 0.0,
            _ => 1.0,
        }
    }

    /// A feature's run of a screen next to the repository's newest capture of it.
    fn visual_of(&self, run: &MapRun, runs: &[MapRun]) -> Option<VisualDiff> {
        let ports = &self.inner.ports;
        let read = |id: &str, name: &str| ports.runs.pixels(self.repo(), id, name).map(PixelDiffInput::Pixels).or_else(|| ports.runs.file(self.repo(), id, name).ok().map(|s| PixelDiffInput::Bytes(s.into_bytes())));
        compare_runs(run, base_run(runs), &read)
    }

    /// The run's comparison, made again when the repository has a newer capture than the one it was made with.
    fn fresh_visual(&self, run: &MapRun, runs: &[MapRun]) -> Option<VisualDiff> {
        if run.feature.is_none() || run.running() || run.interrupted {
            return None;
        }
        let base = base_run(runs).map(|b| b.id.clone());
        if let Some(v) = run.visual.as_ref().filter(|v| v.base == base) {
            return Some(v.clone());
        }
        let visual = self.visual_of(run, runs);
        let _settling = self.inner.settling.lock();
        if let Some(mut saved) = self.inner.ports.runs.list(self.repo(), &run.screen).into_iter().find(|r| r.id == run.id) {
            saved.visual = visual.clone();
            let _ = self.inner.ports.runs.save(self.repo(), &saved);
        }
        visual
    }

    /// A feature's newest capture of a screen, compared with the repository's newest.
    pub fn screen_visual(&self, screen: &str, feature: &FeatureId) -> AppResult<Option<ScreenVisual>> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let name = match self.screen(&map, screen) {
            Ok(s) => s.name,
            Err(e) => self.load(feature).ok().and_then(|f| self.feature_copy(feature, &f)).and_then(|m| screen_on(&m, screen)).map(|s| s.name).ok_or(e)?,
        };
        let runs = self.settle_runs(screen);
        let Some(run) = runs.iter().find(|r| r.feature.as_ref() == Some(feature) && !r.running() && !r.interrupted) else { return Ok(None) };
        Ok(self.fresh_visual(run, &runs).map(|visual| ScreenVisual { screen: screen.to_string(), name, feature: feature.clone(), run: run.id.clone(), started_ms: run.started_ms, visual }))
    }

    /// A screenshot or screen tree from a run.
    pub fn run_file(&self, run: &str, name: &str) -> AppResult<String> {
        Ok(self.inner.ports.runs.file(self.repo(), run, name)?)
    }

    /// Sends a failing step to an agent with its screenshot: to the feature the run checked or the one changing this screen, or as a new feature.
    pub fn send_back_step(&self, screen: &str, run: &str, step: usize) -> AppResult<FeatureView> {
        self.send_back_with_review(screen, run, step, None)
    }

    pub fn send_back_with_review(&self, screen: &str, run: &str, step: usize, review_thread: Option<&str>) -> AppResult<FeatureView> {
        self.send_back_evidence(screen, run, step, review_thread, false)
    }

    /// `to_source_worker`: the failed run checked a worker that started from another worker's saved result; that one gets the fix.
    pub fn send_back_evidence(&self, screen: &str, run: &str, step: usize, review_thread: Option<&str>, to_source_worker: bool) -> AppResult<FeatureView> {
        let view = self.feature_map()?;
        let found = self.settle_runs(screen).into_iter().find(|r| r.id == run).ok_or_else(|| AppError::Rejected(t!("That run is gone.", "그 실행 기록은 지워졌어요.")))?;
        let mine = found.feature.as_ref().and_then(|id| self.load(id).ok().and_then(|feature| self.feature_copy(id, &feature)));
        let s = mine.as_ref().and_then(|map| screen_on(map, screen)).map(Ok).unwrap_or_else(|| self.screen(&view.map, screen))?;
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
        let changing = view.screens.iter().find(|v| v.id == screen).and_then(|v| v.changed_by.iter().find(|c| !c.shipped)).map(|c| c.feature.clone());
        let target = if to_source_worker {
            let unavailable = || AppError::Rejected(t!("There is no worker to send this failed check to.", "이 실패를 받을 워커가 없어요."));
            let tester = self.load(found.feature.as_ref().ok_or_else(unavailable)?)?;
            let input = tester.worker_input.as_ref().ok_or_else(unavailable)?;
            let source = self.load(&input.worker)?;
            if tester.parent.is_none()
                || source.parent != tester.parent
                || source.worker_read_only
                || source.shipped.as_ref().is_some_and(|ship| ship.landed())
                || !tester.screen_checks.iter().any(|check| check.run == run && !check.stale && !check.passed)
            {
                return Err(unavailable());
            }
            text.push_str(&t!("\nThe check ran on {worker}’s saved result {commit}.", "\n{worker}에 저장된 결과 {commit}에서 이 점검을 실행했어요.", worker = input.worker, commit = input.commit));
            text.push_str(&t!("\nCheck command: {}", "\n점검 명령: {}", found.command));
            if !found.output.trim().is_empty() {
                text.push_str(&t!("\nCheck output:\n{}", "\n점검 출력:\n{}", tail(&found.output)));
            }
            Some(source.id)
        } else {
            found.feature.clone().filter(|f| self.load(f).is_ok_and(|v| {
                v.shipped.as_ref().is_none_or(|x| x.stale || (review_thread.is_some() && x.open_pr().is_some()))
            })).or(changing)
        };
        if let Some(thread) = review_thread {
            let feature = found.feature.as_ref().filter(|id| Some(*id) == target.as_ref()).ok_or_else(|| {
                AppError::Rejected(t!("Select a run from the pull request’s feature.", "PR에 연결된 기능의 실행을 선택해 주세요."))
            })?;
            let url = crate::ship::pr_url(&self.load(feature)?)?;
            let threads = self.pr_threads(feature)?;
            let review = threads.threads.iter().find(|review| review.id == thread).ok_or_else(|| {
                AppError::Rejected(t!("That review conversation is no longer available.", "그 리뷰 대화를 찾을 수 없어요."))
            })?;
            text.push_str(&t!("\nCheck command: {}", "\n점검 명령: {}", found.command));
            if !found.output.trim().is_empty() {
                text.push_str(&t!("\nCheck output:\n{}", "\n점검 출력:\n{}", tail(&found.output)));
            }
            text.push_str(&format!("\n\n{}", review.prompt(&url)));
        }
        if let Some(feature) = target {
            let options = SendOptions { attachments: shot.iter().map(|p| p.display().to_string()).collect(), ..SendOptions::default() };
            return self.send_message(&feature, &text, options);
        }
        self.create_feature(&format!("{}\n{text}", t!("Fix the {} screen", "{} 화면 고치기", s.name)))
    }
}

pub(super) fn changed_screens(map: &FeatureMap, feature: &FeatureView) -> Vec<MapScreen> {
    map.areas.iter().flat_map(|a| &a.screens).filter(|s| feature.files.iter().any(|c| s.touches(&c.path))).cloned().collect()
}

fn screen_on(map: &FeatureMap, id: &str) -> Option<MapScreen> {
    map.areas.iter().flat_map(|a| &a.screens).find(|s| s.id == id).cloned()
}

/// The screens a feature touches, as its own copy of the map has them: by their files, by journeys it changed, or added.
/// The files a feature's checks cover: its own changes and those of the saved result it started from.
fn screen_paths(feature: &FeatureView) -> impl Iterator<Item = &String> {
    feature.files.iter().map(|f| &f.path).chain(feature.worker_input.iter().flat_map(|input| &input.files))
}

fn feature_screen_list(main: &FeatureMap, mine: Option<&FeatureMap>, feature: &FeatureView) -> Vec<MapScreen> {
    let mut picked: Vec<MapScreen> = main
        .areas
        .iter()
        .flat_map(|a| &a.screens)
        .filter(|s| screen_paths(feature).any(|path| s.touches(path)))
        .map(|s| mine.and_then(|m| screen_on(m, &s.id)).unwrap_or_else(|| s.clone()))
        .collect();
    for s in mine.iter().flat_map(|m| m.areas.iter().flat_map(|a| &a.screens)) {
        if !picked.iter().any(|p| p.id == s.id) && screen_on(main, &s.id).is_none_or(|b| b.journeys != s.journeys) {
            picked.push(s.clone());
        }
    }
    picked
}

impl App {
    /// The feature's own `threadline/map.json`, when it changed it.
    pub(crate) fn feature_copy(&self, id: &FeatureId, feature: &FeatureView) -> Option<FeatureMap> {
        if !screen_paths(feature).any(|path| path == MAP_FILE) {
            return None;
        }
        self.inner.ports.maps.read(&self.worktree_path(id, feature)).ok().flatten()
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
