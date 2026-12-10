use super::Job;
use crate::map::{journey_env, run_id, tail};
use crate::{App, AppError, AppResult};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tl_core::evidence::MapRun;
use tl_core::ports::{StepCommand, StepEnd};
use tl_core::release::{Release, ReleaseKind, ReleaseState, SmokeScreen, StepKind, StepState};
use tl_core::{t, EventKind, RunSummary};

/// A step's log keeps its last part, like a terminal's scrollback.
const LOG_KEEP: usize = 100_000;
const HEALTH_TRIES: u32 = 20;
const HEALTH_WAIT: Duration = Duration::from_millis(1500);

struct Run<'a> {
    app: &'a App,
    release: &'a Arc<Mutex<Release>>,
    stop: &'a AtomicBool,
}

fn push_log(log: &mut String, text: &str) {
    log.push_str(text);
    if log.len() > LOG_KEEP {
        let cut = log.len() - LOG_KEEP;
        let cut = (cut..log.len()).find(|&i| log.is_char_boundary(i)).unwrap_or(log.len());
        log.drain(..cut);
    }
}

impl Run<'_> {
    fn with<T>(&self, f: impl FnOnce(&mut Release) -> T) -> T {
        let mut r = self.release.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut r)
    }

    fn save(&self) {
        let snapshot = self.with(|r| r.clone());
        let _ = self.app.inner.ports.releases.save(self.app.repo(), &snapshot);
    }

    fn now(&self) -> i64 {
        self.app.inner.ports.clock.now_ms()
    }

    fn log(&self, step: usize, text: &str) {
        self.with(|r| {
            if let Some(s) = r.steps.get_mut(step) {
                push_log(&mut s.log, text);
                s.log = self.app.inner.ports.redactor.mask(&s.log);
            }
        });
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn env(&self, step: usize, repo: &Path) -> Vec<(String, String)> {
        let config = self.app.deploy_config().unwrap_or_default();
        self.with(|r| {
            let mut env = vec![
                ("THREADLINE_RELEASE".to_string(), r.id.to_string()),
                ("THREADLINE_REF".to_string(), r.commit.clone()),
                ("THREADLINE_BRANCH".to_string(), r.branch.clone()),
                ("THREADLINE_REPO".to_string(), repo.display().to_string()),
            ];
            if let Some(e) = r.steps.get(step).and_then(|s| s.environment.as_deref()).and_then(|name| config.find(name)) {
                env.push(("THREADLINE_ENV".to_string(), e.name.clone()));
                env.push(("THREADLINE_BASE_URL".to_string(), e.url_for(&r.branch)));
            }
            env
        })
    }

    /// Runs a command; Ok when it exits 0, Err with the reason otherwise.
    fn command(&self, step: usize, dir: &Path, command: &str, env: &[(String, String)]) -> Result<(), String> {
        let end = self.app.inner.ports.deployer.run(StepCommand { dir, command, env }, &|text| self.log(step, text), &|| self.stopped()).map_err(|e| e.to_string())?;
        match end {
            StepEnd::Exited(0) => Ok(()),
            StepEnd::Exited(code) => Err(t!("The command exited with code {code}.", "명령이 실패했어요 (종료 코드 {code}).")),
            StepEnd::Stopped => Err(t!("Cancelled.", "취소했어요.")),
            StepEnd::TimedOut => Err(t!("The command ran for 30 minutes and was stopped.", "명령이 30분 넘게 실행돼서 멈췄어요.")),
        }
    }

    fn health(&self, step: usize, dir: &Path, command: &str, env: &[(String, String)]) -> Result<(), String> {
        for attempt in 1..=HEALTH_TRIES {
            match self.command(step, dir, command, env) {
                Ok(()) => return Ok(()),
                Err(e) if self.stopped() => return Err(e),
                Err(_) if attempt < HEALTH_TRIES => {
                    self.log(step, &t!("\nNot up yet. Trying again ({attempt}/{HEALTH_TRIES})…\n", "\n아직 응답이 없어요. 다시 확인하는 중 ({attempt}/{HEALTH_TRIES})…\n"));
                    for _ in 0..15 {
                        if self.stopped() {
                            return Err(t!("Cancelled.", "취소했어요."));
                        }
                        std::thread::sleep(HEALTH_WAIT / 15);
                    }
                }
                Err(_) => {}
            }
        }
        Err(t!("The health check never passed.", "상태 확인이 끝내 통과하지 못했어요."))
    }

    /// Runs each map screen's journeys against the environment, keeping the evidence as map runs.
    fn smoke(&self, step: usize, env: &[(String, String)]) -> Result<(), String> {
        let ports = &self.app.inner.ports;
        let repo = self.app.repo();
        let map = ports.maps.read(repo).map_err(|e| e.to_string())?.unwrap_or_default();
        let target = env.iter().find(|(k, _)| k == "THREADLINE_ENV").map(|(_, v)| v.clone()).unwrap_or_default();
        let mut failed = 0;
        for screen in map.areas.iter().flat_map(|a| &a.screens) {
            let Some(command) = screen.command() else { continue };
            if self.stopped() {
                return Err(t!("Cancelled.", "취소했어요."));
            }
            self.log(step, &format!("▸ {} ({})\n", screen.name, screen.route));
            let started = self.now();
            let id = run_id(started, &screen.id);
            let dir = ports.runs.folder(repo, &id).map_err(|e| e.to_string())?;
            let mut vars = env.to_vec();
            vars.extend(journey_env(screen, &dir));
            crate::computer::add_path(&mut vars, &ports.agent_env);
            let output = Mutex::new(String::new());
            let end = ports.deployer.run(StepCommand { dir: repo, command: &command, env: &vars }, &|text| {
                self.log(step, text);
                if let Ok(mut o) = output.lock() {
                    o.push_str(text);
                }
            }, &|| self.stopped());
            let exit_code = match end {
                Ok(StepEnd::Exited(code)) => Some(code),
                Ok(_) => None,
                Err(e) => {
                    self.log(step, &format!("{e}\n"));
                    None
                }
            };
            let manifest = ports.runs.manifest(repo, &id).unwrap_or_default();
            let run = MapRun {
                id: id.clone(),
                screen: screen.id.clone(),
                command,
                started_ms: started,
                finished_ms: Some(self.now()),
                exit_code,
                interrupted: exit_code.is_none(),
                target: if manifest.target.is_empty() { target.clone() } else { manifest.target },
                steps: manifest.steps,
                output: tail(&output.into_inner().unwrap_or_default()),
                video: manifest.video,
                ..MapRun::default()
            };
            let _ = ports.runs.save(repo, &run);
            let summary = RunSummary::from(&run);
            if !summary.passed {
                failed += 1;
            }
            self.log(step, &if summary.steps > 0 {
                t!("{}: {} of {} steps passed\n\n", "{}: {}단계 중 {}단계 통과\n\n", screen.name, summary.steps_passed, summary.steps)
            } else if summary.passed {
                t!("{}: passed\n\n", "{}: 통과\n\n", screen.name)
            } else {
                t!("{}: failed\n\n", "{}: 실패\n\n", screen.name)
            });
            self.with(|r| {
                if let Some(s) = r.steps.get_mut(step) {
                    s.smoke.push(SmokeScreen { screen: screen.id.clone(), name: screen.name.clone(), run: id, passed: summary.passed, steps: summary.steps, steps_passed: summary.steps_passed });
                }
            });
        }
        match failed {
            0 => Ok(()),
            n => Err(t!("{n} screens failed the smoke run.", "스모크 점검에서 화면 {n}개가 실패했어요.")),
        }
    }

    /// Everything a finished release leads to (thread events, cleanup) happens before its new state is visible.
    fn finish(&self, state: ReleaseState, error: Option<String>) {
        let (id, kind, features, environment, commit) = self.with(|r| (r.id, r.kind, r.features.clone(), r.deployed_to().last().map(|s| s.to_string()).unwrap_or_default(), r.commit.clone()));
        if state == ReleaseState::Done && kind == ReleaseKind::Release {
            for f in features {
                let _ = self.app.record(&f, EventKind::Released { release: id, environment: environment.clone(), commit: commit.clone() });
            }
        }
        self.app.inner.ports.deployer.remove_checkout(self.app.repo(), id);
        let now = self.now();
        self.with(|r| {
            r.state = state;
            r.error = error;
            r.finished_ms = Some(now);
            r.waiting_steps_to_skipped();
        });
        self.save();
    }

    fn drive(&self, git_ref: &str) {
        let ports = &self.app.inner.ports;
        let repo = self.app.repo().to_path_buf();
        let id = self.with(|r| r.id);
        let checkout = match ports.deployer.checkout(&repo, id, git_ref) {
            Ok(c) => c,
            Err(e) => return self.finish(ReleaseState::Failed, Some(e.to_string())),
        };
        self.with(|r| r.commit = checkout.commit.clone());
        self.save();
        let folder_gone = checkout.fresh && self.with(|r| r.steps.iter().any(|s| s.state != StepState::Waiting));
        let dir: PathBuf = checkout.dir;
        let count = self.with(|r| r.steps.len());
        for i in 0..count {
            let (kind, command, production, state) = self.with(|r| {
                let s = &r.steps[i];
                (s.kind, s.command.clone(), s.production, s.state)
            });
            let redo = kind == StepKind::Build && state == StepState::Passed && folder_gone;
            if state != StepState::Waiting && !redo {
                continue;
            }
            if production && self.with(|r| r.approved_ms.is_none()) {
                self.with(|r| r.state = ReleaseState::WaitingForUser);
                self.save();
                return;
            }
            let now = self.now();
            self.with(|r| {
                let s = &mut r.steps[i];
                s.state = StepState::Running;
                s.started_ms = Some(now);
                if redo {
                    push_log(&mut s.log, &t!("\nThe release folder was gone. Building again.\n", "\n릴리스 폴더가 없어져서 다시 빌드해요.\n"));
                }
            });
            self.save();
            let result = match self.app.run_env(None, &repo) {
                Err(e) => {
                    self.log(i, &format!("{e}\n"));
                    Err(e.to_string())
                }
                Ok(mut env) => {
                    env.extend(self.env(i, &repo));
                    match kind {
                        StepKind::Build | StepKind::Deploy => self.command(i, &dir, &command, &env),
                        StepKind::Health => self.health(i, &dir, &command, &env),
                        StepKind::Smoke => self.smoke(i, &env),
                    }
                }
            };
            let now = self.now();
            self.with(|r| {
                let s = &mut r.steps[i];
                s.state = if result.is_ok() { StepState::Passed } else if self.stopped() { StepState::Cancelled } else { StepState::Failed };
                s.finished_ms = Some(now);
            });
            self.save();
            if self.stopped() {
                return self.finish(ReleaseState::Cancelled, None);
            }
            if let Err(e) = result {
                return self.finish(ReleaseState::Failed, Some(e));
            }
        }
        self.finish(ReleaseState::Done, None);
    }
}

impl App {
    pub(super) fn spawn_pipeline(&self, release: Release, git_ref: String) -> AppResult<()> {
        let id = release.id;
        let shared = Arc::new(Mutex::new(release));
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut jobs = self.inner.jobs.0.lock().map_err(|_| AppError::Rejected("lock".into()))?;
            jobs.insert(id, Job { release: shared.clone(), stop: stop.clone() });
        }
        let snapshot = shared.lock().map(|r| r.clone()).unwrap_or_default();
        if let Err(e) = self.inner.ports.releases.save(self.repo(), &snapshot) {
            if let Ok(mut jobs) = self.inner.jobs.0.lock() {
                jobs.remove(&id);
            }
            return Err(e.into());
        }
        let app = self.clone();
        std::thread::spawn(move || {
            Run { app: &app, release: &shared, stop: &stop }.drive(&git_ref);
            if let Ok(mut jobs) = app.inner.jobs.0.lock() {
                jobs.remove(&id);
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn logs_keep_their_end() {
        let mut log = String::new();
        super::push_log(&mut log, &"가".repeat(40_000));
        super::push_log(&mut log, "end");
        assert!(log.len() <= super::LOG_KEEP && log.ends_with("end"));
    }
}
