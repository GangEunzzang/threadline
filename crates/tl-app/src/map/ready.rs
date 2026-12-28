use crate::{App, AppError, AppResult};
use std::time::{Duration, Instant};
use tl_core::blocker::{blocker_for, clear, detect, hint_probe, probe_for_id, probe_name, Blocker, FixAction, MachineFacts, Probe, ProbeState};
use tl_core::evidence::{MapRun, StepStatus};
use tl_core::map::MapScreen;
use tl_core::ready::{ask_kind, asks_first, checkout_of, holder_title, backoff_s, environment_failure, harness_command, parse_report, phase_of, programs, stale_words, status_of, wait_for, ReadyAsk, FixState, HarnessItem, ItemFacts, ReadyAnswer, ReadyGoal, ReadyItem, ReadyNote, ReadyPhase, ReadySettings, ReadyStatus, ReadyView};
use tl_core::t;

const TICK: Duration = Duration::from_millis(400);
const RECHECK: Duration = Duration::from_secs(2);
const TRIES: u32 = 3;
const DEPS: &str = "deps";
const GIVE_UP: Duration = Duration::from_secs(30 * 60);
/// Times a screen of Run all is run again after the Mac was fixed, before it counts as blocked.
pub(super) const HEALS: u32 = 2;

/// Getting ready, as kept in the queue: what the person did since it began.
pub(crate) struct Prep {
    /// Which getting-ready this is, so a finished one never clears the next.
    pub id: u64,
    pub view: ReadyView,
    pub revision: u64,
    pub cancelled: bool,
    pub anyway: bool,
}

/// One thing a run needs, as found on the Mac just now.
#[derive(Clone, Debug)]
struct Need {
    id: String,
    title: String,
    detail: String,
    ready: bool,
    /// One of the harness's own services; they start after the Mac is ready.
    service: bool,
    /// What starts first: the Mac (0), helpers that need it (1), the harness's services (2).
    rank: u8,
    fix: Option<String>,
    command: Option<String>,
    runnable: bool,
    link: Option<String>,
    asks: bool,
    ask: ReadyAsk,
    wait_s: u32,
}

/// A fix started while getting ready.
struct Started {
    command: String,
    key: String,
    at: Instant,
    started_ms: i64,
    tries: u32,
    retry_at: Option<Instant>,
    noticed: bool,
}

fn fix_of(b: &Blocker) -> (Option<String>, Option<String>, bool, Option<String>) {
    let link = b.fixes.iter().find_map(|f| match &f.action {
        FixAction::Url { url } => Some(url.clone()),
        _ => None,
    });
    for f in &b.fixes {
        match &f.action {
            FixAction::Command { command } => return (Some(f.label.clone()), Some(command.clone()), true, link),
            FixAction::OpenApp { app } => return (Some(f.label.clone()), Some(format!("open -a '{}'", app.replace('\'', ""))), true, link),
            FixAction::Copy { command } => return (Some(f.label.clone()), Some(command.clone()), false, link),
            FixAction::Url { .. } => {}
        }
    }
    (None, None, false, link)
}

/// What a finished run printed and what its failing steps said.
pub(super) fn run_text(run: &MapRun) -> String {
    let mut text = run.output.clone();
    for s in run.steps.iter().filter(|s| s.status == StepStatus::Fail) {
        text.push('\n');
        text.push_str(&s.detail);
    }
    text
}

impl App {
    fn ready_env(&self) -> Vec<(String, String)> {
        let mut env = Vec::new();
        crate::computer::add_path(&mut env, &self.inner.ports.agent_env);
        env
    }

    fn mac_need(&self, probe: &Probe, facts: &MachineFacts, needed_by: Option<&str>) -> Need {
        let state = self.inner.ports.probes.state(probe);
        let b = blocker_for(probe, &state, facts, needed_by);
        let (fix, command, runnable, link) = fix_of(&b);
        let need = Need { wait_s: wait_for(&b.id, Some(probe), None), asks: asks_first(Some(probe), &state, false), ask: ask_kind(Some(probe), &state, command.as_deref()), ready: clear(probe, &state), service: false, rank: u8::from(matches!(probe, Probe::IdbCompanion { .. })), id: b.id, title: b.title, detail: b.detail, fix, command, runnable, link };
        Self::named(need, Some(probe))
    }

    fn harness_need(&self, item: HarnessItem, journey: &str, facts: &MachineFacts) -> Need {
        let probe = probe_for_id(&item.id);
        let mut need = match &probe {
            Some(p) => {
                let state = if item.ready { ProbeState::Ready } else { ProbeState::Stopped };
                let mut n = self.mac_need(p, facts, None);
                if n.ready != item.ready {
                    let b = blocker_for(p, &state, facts, None);
                    n.title = b.title;
                    n.detail = b.detail;
                }
                n.ready = item.ready;
                n
            }
            None => Need { id: item.id.clone(), title: item.title.clone(), detail: item.detail.clone(), ready: item.ready, service: true, rank: 2, fix: None, command: None, runnable: false, link: None, asks: item.consent, ask: ReadyAsk::Fix, wait_s: wait_for(&item.id, None, item.wait) },
        };
        if !item.detail.is_empty() {
            need.detail = item.detail.clone();
        }
        if let Some(f) = item.fix.filter(|f| f.command.is_some() || f.open_app.is_some() || f.url.is_some()) {
            let theirs = Some(f.label.clone()).filter(|l| !l.trim().is_empty());
            let label = if probe.is_some() { need.fix.take().or(theirs) } else { theirs }.unwrap_or_else(|| t!("Start it", "켜기"));
            let command = match (f.command, f.open_app) {
                (Some(c), _) if c.contains('…') || c.contains("...") => tl_core::blocker::complete_sketch(&c, journey),
                (Some(c), _) => Some(c),
                (None, Some(app)) => Some(format!("open -a '{}'", app.replace('\'', ""))),
                _ => None,
            };
            need.link = f.url.filter(|u| u.starts_with("https://")).or(need.link);
            need.runnable = command.is_some();
            need.fix = Some(label);
            if need.ask != ReadyAsk::Always && command.as_deref().is_some_and(tl_core::ready::installs) {
                need.ask = ReadyAsk::Install;
            }
            need.command = command;
        }
        if let Some(stale) = item.stale.as_ref().filter(|_| !item.ready && need.command.is_some()) {
            let (detail, fix) = stale_words(stale);
            need.detail = detail;
            need.fix = Some(fix);
            need.asks = true;
            need.ask = ReadyAsk::Fix;
            return need;
        }
        if !item.ready
            && let Some(port) = item.port
            && let Some(holder) = self.inner.ports.probes.port_holder(port)
            && holder.dir.as_deref().is_none_or(|d| !checkout_of(d, &self.repo().display().to_string()))
        {
            let home = std::env::var("HOME").unwrap_or_default();
            need.title = holder_title(&holder, port, &home);
            need.link = None;
            let ours = holder.dir.as_deref().is_some_and(|d| self.inner.ports.probes.same_project(self.repo(), std::path::Path::new(d)));
            if ours {
                need.detail = t!("Another checkout of this project runs it. Stopping it lets this checkout start its own.", "같은 프로젝트의 다른 체크아웃에서 실행 중. 멈추면 이 체크아웃에서 새로 켬");
                need.fix = Some(t!("Stop it and use this checkout", "멈추고 이 체크아웃 쓰기"));
                need.command = Some(format!("kill {}", holder.pid));
                need.runnable = true;
                need.asks = true;
                need.ask = ReadyAsk::Fix;
            } else {
                need.detail = t!("Stop it there, or run from that folder.", "그쪽에서 멈추거나 그 폴더에서 실행");
                need.fix = None;
                need.command = None;
                need.runnable = false;
                need.asks = true;
                need.ask = ReadyAsk::Always;
            }
            return Self::named(need, probe.as_ref());
        }
        if item.fixable == Some(false) {
            need.fix = None;
            need.command = None;
            need.runnable = false;
            return need;
        }
        if need.command.is_none() && probe.is_none() {
            need.command = harness_command(journey, "prepare");
            need.runnable = need.command.is_some();
            need.fix = need.command.as_ref().map(|_| t!("Start it", "켜기"));
        }
        if probe.is_some() && item.consent {
            need.asks = true;
        }
        Self::named(need, probe.as_ref())
    }

    fn named(mut need: Need, probe: Option<&Probe>) -> Need {
        if need.ready && let Some(p) = probe {
            need.title = probe_name(p);
            need.detail = String::new();
        }
        need
    }

    /// Everything the screens' runs need, each once: what their harness reports, the programs their commands start, and what their last failure pointed at.
    /// What the screens' last failed runs pointed at; it doesn't change while getting ready.
    fn history_probes(&self, screens: &[MapScreen]) -> Vec<Probe> {
        let mut out: Vec<Probe> = Vec::new();
        for s in screens {
            let Some(last) = self.settle_runs(&s.id).into_iter().find(|r| r.feature.is_none() && !r.running()) else { continue };
            if last.passed() || last.interrupted {
                continue;
            }
            let hints = detect(&run_text(&last));
            let found = last.needs.iter().filter_map(|b| b.probe.clone()).chain(hints.iter().filter_map(hint_probe));
            for p in found {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    }

    fn install_key(&self) -> String {
        format!("{}#ready#{DEPS}", self.repo().display())
    }

    fn is_package_tool(&self, probe: &Probe) -> bool {
        matches!(probe, Probe::Cli { name } if self.inner.ports.project.package_tool(self.repo(), name))
    }

    /// Why the project's packages can't be used yet. A package manager makes node_modules long before it is done, so the folder alone doesn't count.
    fn packages_missing(&self, history: &[Probe]) -> Option<String> {
        let ports = &self.inner.ports;
        if let Some(p) = ports.processes.view(&self.install_key()) {
            if p.running {
                return Some(t!("They are still being installed.", "설치 중"));
            }
            if p.exit_code != Some(0) {
                return Some(t!("The last install didn’t finish.", "지난 설치가 끝나지 않음"));
            }
        }
        if !ports.project.has_file(self.repo(), "node_modules") {
            return Some(t!("There is no node_modules folder yet.", "node_modules 폴더 없음"));
        }
        history.iter().find_map(|p| match p {
            Probe::Cli { name } if self.is_package_tool(p) && !ports.project.has_file(self.repo(), &format!("node_modules/.bin/{name}")) => Some(t!("{name} is missing from node_modules.", "node_modules에 {name} 없음")),
            _ => None,
        })
    }

    fn ready_needs(&self, screens: &[MapScreen], history: &[Probe]) -> Vec<Need> {
        let ports = &self.inner.ports;
        let facts = ports.probes.facts();
        let env = self.ready_env();
        let mut out: Vec<Need> = Vec::new();
        let push = |n: Need, out: &mut Vec<Need>| {
            if !out.iter().any(|o| o.id == n.id) {
                out.push(n);
            }
        };
        let mut commands: Vec<String> = Vec::new();
        for c in screens.iter().filter_map(MapScreen::command) {
            if !commands.contains(&c) {
                commands.push(c);
            }
        }
        let mut asked: Vec<String> = Vec::new();
        for journey in &commands {
            let Some(ready) = harness_command(journey, "ready --json").filter(|r| !asked.contains(r)) else { continue };
            asked.push(ready.clone());
            let outcome = ports.checks.run_with(self.repo(), &ready, &env);
            match parse_report(&outcome.output) {
                Some(report) => {
                    for item in report.items.into_iter().filter(|i| !i.id.trim().is_empty() && !i.title.trim().is_empty()) {
                        push(self.harness_need(item, journey, &facts), &mut out);
                    }
                }
                None if harness_missing(&outcome.output) => push(
                    Need {
                        id: "harness".into(),
                        title: t!("The QA harness isn’t here", "QA 하네스 없음"),
                        detail: outcome.output.lines().find(|l| l.contains("Cannot find module") || l.contains("No such file") || l.contains("can't cd to")).unwrap_or("").trim().to_string(),
                        ready: false,
                        service: false,
                        rank: 0,
                        fix: None,
                        command: None,
                        runnable: false,
                        link: None,
                        asks: true,
                        ask: ReadyAsk::Always,
                        wait_s: 30,
                    },
                    &mut out,
                ),
                None => {}
            }
        }
        for journey in &commands {
            for name in programs(journey) {
                let probe = Probe::Cli { name };
                if ports.probes.state(&probe) == ProbeState::Missing {
                    push(self.mac_need(&probe, &facts, None), &mut out);
                }
            }
            if !journey.trim_start().starts_with("cd ") && programs(journey).iter().any(|p| matches!(p.as_str(), "npm" | "npx" | "pnpm" | "yarn" | "bun" | "bunx")) && ports.project.has_file(self.repo(), "package.json") && let Some(detail) = self.packages_missing(history) {
                push(
                    Need {
                        id: DEPS.into(),
                        title: t!("The project’s packages aren’t installed", "프로젝트 패키지 설치 안 됨"),
                        detail,
                        ready: false,
                        service: false,
                        rank: 0,
                        fix: Some(t!("Install", "설치")),
                        command: Some(self.install_command(self.repo()).into()),
                        runnable: true,
                        link: None,
                        asks: true,
                        ask: ReadyAsk::Fix,
                        wait_s: 600,
                    },
                    &mut out,
                );
            }
        }
        for p in history.iter().filter(|p| !self.is_package_tool(p)) {
            push(self.mac_need(p, &facts, None), &mut out);
        }
        let simulator = |p: &Probe| matches!(p, Probe::Simulator { .. } | Probe::IdbCompanion { .. });
        let drives_simulator = commands.iter().any(|j| programs(j).iter().any(|p| matches!(p.as_str(), "idb" | "idb_companion")))
            || history.iter().any(simulator)
            || out.iter().any(|n| probe_for_id(&n.id).as_ref().is_some_and(simulator));
        let ffmpeg = Probe::Cli { name: "ffmpeg".into() };
        // Without ffmpeg the simulator video falls back to idb's own H.264, so this is only offered when installs are allowed.
        if drives_simulator && self.ready_settings().install_without_asking && ports.probes.state(&ffmpeg) == ProbeState::Missing {
            let mut need = self.mac_need(&ffmpeg, &facts, None);
            need.detail = t!("For clean simulator video in the run panel.", "실행 패널의 깨끗한 시뮬레이터 영상용");
            push(need, &mut out);
        }
        let services: u32 = out.iter().filter(|n| n.service).map(|n| n.wait_s).sum();
        for n in out.iter_mut().filter(|n| n.service) {
            n.wait_s = services.max(n.wait_s);
        }
        out
    }

    /// The screens a goal runs, or why it can't run.
    fn goal_screens(&self, goal: &ReadyGoal) -> AppResult<Vec<MapScreen>> {
        match goal {
            ReadyGoal::Screen { screen } | ReadyGoal::Resume { screen, .. } | ReadyGoal::Again { screen, .. } => {
                let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
                let s = self.screen(&map, screen)?;
                if s.command().is_none() {
                    return Err(AppError::Rejected(t!("Give a journey a command first, such as an end-to-end test.", "먼저 사용 흐름에 명령을 정해 주세요. 예: end-to-end 테스트")));
                }
                Ok(vec![s])
            }
            ReadyGoal::All { scope } => self.run_all_screens(*scope),
            ReadyGoal::Feature { feature, screen } => self.feature_run_screens(feature, screen.as_deref()),
        }
    }

    fn launch_goal(&self, goal: &ReadyGoal, consented: bool) -> AppResult<()> {
        match goal {
            ReadyGoal::Screen { screen } => self.run_screen_recovering(screen).map(|_| ()),
            ReadyGoal::All { scope } => {
                self.run_all(*scope)?;
                if let Ok(mut q) = self.inner.queue.lock() {
                    q.consented = consented;
                }
                Ok(())
            }
            ReadyGoal::Feature { feature, screen } => self.enqueue_feature(feature, false, screen.as_deref()),
            ReadyGoal::Resume { .. } | ReadyGoal::Again { .. } => Ok(()),
        }
    }

    /// Checks what the runs need. When everything is ready it says go; otherwise it starts what starts by itself, asks for the rest, waits, and starts the runs once ready.
    pub fn get_ready(&self, goal: ReadyGoal, consent: bool) -> AppResult<ReadyAnswer> {
        if let Ok(mut q) = self.inner.queue.lock()
            && let Some(p) = q.prep.as_mut().filter(|p| !p.cancelled)
        {
            p.view.consented |= consent;
            p.view.error = None;
            p.revision += 1;
            drop(q);
            return Ok(ReadyAnswer { go: false, queue: self.queue_view() });
        }
        let screens = self.goal_screens(&goal)?;
        let history = self.history_probes(&screens);
        let needs = self.ready_needs(&screens, &history);
        if needs.iter().all(|n| n.ready) {
            return Ok(ReadyAnswer { go: true, queue: self.queue_view() });
        }
        let id = self.begin_prep(goal.clone(), consent);
        let app = self.clone();
        std::thread::spawn(move || {
            let ready = app.drive(id, &screens);
            let consented = app.inner.queue.lock().ok().and_then(|q| q.prep.as_ref().filter(|p| p.id == id).map(|p| p.view.consented)).unwrap_or(false);
            let failed = if ready { app.launch_goal(&goal, consented).err() } else { None };
            if let Ok(mut q) = app.inner.queue.lock()
                && q.prep.as_ref().is_some_and(|p| p.id == id)
            {
                match (failed, q.prep.as_mut()) {
                    (Some(e), Some(p)) if !p.cancelled => {
                        p.view.error = Some(e.to_string());
                        p.view.phase = ReadyPhase::Stuck;
                        p.cancelled = true;
                    }
                    _ => q.retire_prep(),
                }
            }
        });
        Ok(ReadyAnswer { go: false, queue: self.queue_view() })
    }

    pub(super) fn begin_prep(&self, goal: ReadyGoal, consented: bool) -> u64 {
        let now = self.inner.ports.clock.now_ms();
        let Ok(mut q) = self.inner.queue.lock() else { return 0 };
        let id = q.prep.as_ref().map_or(0, |p| p.id) + 1;
        q.prep = Some(Prep { id, view: ReadyView { goal, phase: ReadyPhase::Starting, items: Vec::new(), started_ms: now, consented, error: None, log: Vec::new() }, revision: 0, cancelled: false, anyway: false });
        id
    }

    /// Clears getting-ready when it is still the one `id` began.
    pub(super) fn end_prep(&self, id: u64) -> bool {
        let Ok(mut q) = self.inner.queue.lock() else { return false };
        let mine = q.prep.as_ref().is_some_and(|p| p.id == id);
        if mine {
            let consented = q.prep.as_ref().is_some_and(|p| p.view.consented);
            q.consented |= consented;
            q.retire_prep();
        }
        mine
    }

    /// Stops getting ready. When Run all was waiting on it, Run all stops too.
    pub fn cancel_ready(&self) -> tl_core::QueueView {
        let resume = match self.inner.queue.lock() {
            Ok(mut q) => {
                let resume = q.prep.as_ref().is_some_and(|p| matches!(p.view.goal, ReadyGoal::Resume { .. }));
                match q.prep.as_mut() {
                    Some(p) if !p.cancelled => p.cancelled = true,
                    _ => q.retire_prep(),
                }
                resume
            }
            Err(_) => false,
        };
        if resume {
            return self.stop_run_all();
        }
        self.queue_view()
    }

    pub fn ready_settings(&self) -> ReadySettings {
        self.inner.ports.store.ready_settings().unwrap_or_default()
    }

    pub fn set_ready_settings(&self, settings: ReadySettings) -> AppResult<ReadySettings> {
        self.inner.ports.store.set_ready_settings(&settings)?;
        if let Ok(mut q) = self.inner.queue.lock()
            && let Some(p) = q.prep.as_mut()
        {
            p.revision += 1;
        }
        Ok(settings)
    }

    /// Runs without waiting for the rest to be ready.
    pub fn ready_anyway(&self) -> tl_core::QueueView {
        if let Ok(mut q) = self.inner.queue.lock()
            && let Some(p) = q.prep.as_mut()
        {
            p.anyway = true;
        }
        self.queue_view()
    }

    fn prep_flags(&self, id: u64) -> Option<(u64, bool, bool, bool)> {
        let q = self.inner.queue.lock().ok()?;
        q.prep.as_ref().filter(|p| p.id == id).map(|p| (p.revision, p.view.consented, p.cancelled, p.anyway))
    }

    /// Starts what each item needs, in order (the Mac, then the harness's services), and waits until every item is ready. False when it was stopped.
    pub(super) fn drive(&self, id: u64, screens: &[MapScreen]) -> bool {
        let ports = &self.inner.ports;
        let begun = Instant::now();
        let history = self.history_probes(screens);
        let mut needs = self.ready_needs(screens, &history);
        let mut checked = Instant::now();
        let mut fixes: Vec<Started> = Vec::new();
        let mut seen = None;
        let mut serial = 0u32;
        let mut log: Vec<(String, ReadyNote)> = Vec::new();
        loop {
            let Some((revision, consented, cancelled, anyway)) = self.prep_flags(id) else { return false };
            if cancelled {
                return false;
            }
            if anyway {
                return true;
            }
            let running = |f: &Started| ports.processes.view(&f.key).is_some_and(|p| p.running);
            if seen.is_some_and(|s| s != revision) {
                fixes.retain(|f| running(f));
                needs = self.ready_needs(screens, &history);
                checked = Instant::now();
            }
            seen = Some(revision);
            let settings = self.ready_settings();
            let mut ended = false;
            for f in fixes.iter_mut().filter(|f| !f.noticed) {
                if !running(f) {
                    f.noticed = true;
                    ended = true;
                }
            }
            if ended || checked.elapsed() >= RECHECK {
                needs = self.ready_needs(screens, &history);
                checked = Instant::now();
            }
            let mut items = Vec::new();
            for n in &needs {
                let at = n.command.as_ref().and_then(|c| fixes.iter().position(|f| &f.command == c));
                let fix = at.map(|i| {
                    let f = &fixes[i];
                    let p = ports.processes.view(&f.key);
                    FixState { started_ms: 0, running: p.as_ref().is_some_and(|p| p.running), ok: p.as_ref().filter(|p| !p.running).map(|p| p.exit_code == Some(0)), retries_left: TRIES.saturating_sub(f.tries) }
                });
                let elapsed = at.map(|i| fixes[i].at.elapsed().as_millis() as i64).unwrap_or(0);
                let behind = needs.iter().any(|m| m.rank < n.rank && !m.ready);
                let facts = ItemFacts { ready: n.ready, can_fix: n.runnable, asks: n.asks, behind, wait_s: n.wait_s };
                let auto = n.asks && !consented && settings.allows(n.ask);
                let status = status_of(facts, consented || auto, fix, elapsed);
                if status == ReadyStatus::Starting
                    && let Some(command) = &n.command
                {
                    match at {
                        None => {
                            serial += 1;
                            let key = if n.id == DEPS { self.install_key() } else { format!("{}#ready#{serial}", self.repo().display()) };
                            // An install still going from an earlier getting-ready is waited for, not started over.
                            let going = n.id == DEPS && ports.processes.view(&key).is_some_and(|p| p.running);
                            if going || ports.processes.start_with(&key, self.repo(), command, &self.ready_env()).is_ok() {
                                let started_ms = ports.clock.now_ms();
                                log.push((n.id.clone(), ReadyNote { at_ms: started_ms, fix: n.fix.clone().unwrap_or_else(|| t!("Start it", "켜기")), item: n.title.clone(), auto, took_s: None, ok: None }));
                                fixes.push(Started { command: command.clone(), key, at: Instant::now(), started_ms, tries: 1, retry_at: None, noticed: false });
                            }
                        }
                        Some(i) if fix.is_some_and(|f| f.ok == Some(false)) => {
                            let f = &mut fixes[i];
                            let due = *f.retry_at.get_or_insert_with(|| Instant::now() + Duration::from_secs(u64::from(backoff_s(f.tries))));
                            if Instant::now() >= due && ports.processes.start_with(&f.key, self.repo(), command, &self.ready_env()).is_ok() {
                                f.tries += 1;
                                f.retry_at = None;
                                f.noticed = false;
                                f.at = Instant::now();
                            }
                        }
                        _ => {}
                    }
                }
                let f = n.command.as_ref().and_then(|c| fixes.iter().find(|f| &f.command == c));
                if let Some((_, note)) = log.iter_mut().rev().find(|(id, note)| *id == n.id && note.ok.is_none()) {
                    match status {
                        ReadyStatus::Ready => {
                            note.ok = Some(true);
                            note.took_s = Some(u32::try_from((ports.clock.now_ms() - note.at_ms).max(0) / 1000).unwrap_or(u32::MAX));
                        }
                        ReadyStatus::Failed => note.ok = Some(false),
                        _ => {}
                    }
                }
                items.push(ReadyItem {
                    id: n.id.clone(),
                    title: n.title.clone(),
                    detail: n.detail.clone(),
                    status,
                    consent: n.asks,
                    ask: n.ask,
                    auto: auto && n.runnable,
                    fix: n.fix.clone(),
                    command: n.command.clone(),
                    link: n.link.clone(),
                    started_ms: f.map(|f| f.started_ms),
                    wait_s: n.wait_s,
                    output: f.and_then(|f| ports.processes.view(&f.key)).map(|p| crate::map::tail(&p.output)).map(|o| last_lines(&o, 6)).unwrap_or_default(),
                });
            }
            let phase = phase_of(&items);
            if let Ok(mut q) = self.inner.queue.lock()
                && let Some(p) = q.prep.as_mut().filter(|p| p.id == id)
            {
                p.view.items = items;
                p.view.phase = phase;
                p.view.log = log.iter().map(|(_, note)| note.clone()).collect();
            }
            if phase == ReadyPhase::Ready {
                return true;
            }
            if begun.elapsed() > GIVE_UP {
                return false;
            }
            std::thread::sleep(TICK);
        }
    }

    /// Waits for a single run; when the Mac stopped it and the setting allows, gets the Mac ready and runs it again, a few times at most.
    pub(super) fn recover(&self, screen: MapScreen, mut run: String) {
        for _ in 0..HEALS {
            while self.settle_runs(&screen.id).iter().any(|r| r.id == run && r.running()) {
                std::thread::sleep(RECHECK / 2);
            }
            if !self.ready_settings().fix_without_asking || self.env_failure(&screen.id, &run).is_none() {
                return;
            }
            if self.inner.queue.lock().map_or(true, |q| q.prep.is_some()) {
                return;
            }
            let screens = std::slice::from_ref(&screen);
            if !self.something_to_fix(&screen) {
                return;
            }
            let id = self.begin_prep(ReadyGoal::Again { screen: screen.id.clone(), name: screen.name.clone(), feature: None }, false);
            let ready = self.drive(id, screens);
            self.end_prep(id);
            if !ready {
                return;
            }
            match self.start_run(&screen, None, false) {
                Ok(next) => run = next,
                Err(_) => return,
            }
        }
    }

    /// Whether getting ready finds anything not ready for the screen's runs now.
    pub(super) fn something_to_fix(&self, screen: &MapScreen) -> bool {
        let screens = std::slice::from_ref(screen);
        self.ready_needs(screens, &self.history_probes(screens)).iter().any(|n| !n.ready)
    }

    /// What on the Mac stopped a finished run, when it was the Mac and not the app.
    pub(super) fn env_failure(&self, screen: &str, run: &str) -> Option<String> {
        let r = self.settle_runs(screen).into_iter().find(|r| r.id == run)?;
        if r.passed() || r.interrupted {
            return None;
        }
        let text = run_text(&r);
        if !environment_failure(&text, !r.needs.is_empty()) {
            return None;
        }
        let facts = self.inner.ports.probes.facts();
        let named = r.needs.first().map(|b| b.title.clone()).or_else(|| {
            detect(&text).iter().find_map(|h| match (h, hint_probe(h)) {
                (_, Some(p)) if self.is_package_tool(&p) => Some(t!("The project’s packages aren’t installed", "프로젝트 패키지 설치 안 됨")),
                (_, Some(p)) => Some(blocker_for(&p, &self.inner.ports.probes.state(&p), &facts, None).title),
                (tl_core::blocker::Hint::Prepare { label, .. }, None) => Some(t!("{label} isn’t ready", "{label} 준비 안 됨")),
                _ => None,
            })
        });
        Some(named.unwrap_or_else(|| t!("A connection was refused or dropped", "연결이 거절되거나 끊김")))
    }
}

fn harness_missing(output: &str) -> bool {
    output.contains("Cannot find module") && output.contains("ctl.mjs") || (output.contains("No such file or directory") || output.contains("can't cd to")) && output.contains("cd:")
}

pub(super) fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}
