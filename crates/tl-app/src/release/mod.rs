mod notes;
mod pipeline;

use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tl_core::release::{draft_note, live_on, plan, unreleased, DeployConfig, EnvView, NoteDraft, Release, ReleaseKind, ReleaseState, ReleasesView, StepState};
use tl_core::t;

struct Job {
    release: Arc<Mutex<Release>>,
    stop: Arc<AtomicBool>,
}

/// Releases whose pipeline is running in the daemon right now.
/// A pipeline leaves Running, saves and drops out of this map in one step under its lock,
/// so whoever holds the lock sees either the job here or its final state on disk.
#[derive(Default)]
pub(crate) struct Jobs(Mutex<HashMap<u32, Job>>);

impl Jobs {
    pub(crate) fn running(&self) -> usize {
        self.0.lock().map(|j| j.len()).unwrap_or(0)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u32, Job>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl App {
    fn deploy_config(&self) -> AppResult<DeployConfig> {
        Ok(self.repo_config()?.and_then(|c| c.deploy).unwrap_or_default().cleaned())
    }

    /// Stored releases with running ones as they are right now. A release left running by a closed daemon is marked stopped.
    fn history(&self) -> Vec<Release> {
        let ports = &self.inner.ports;
        let jobs = self.inner.jobs.lock();
        let mut list = ports.releases.list(self.repo());
        for r in &mut list {
            if let Some(job) = jobs.get(&r.id) {
                *r = job.release.lock().unwrap_or_else(|e| e.into_inner()).clone();
            } else if r.state == ReleaseState::Running {
                for s in r.steps.iter_mut().filter(|s| s.state == StepState::Running) {
                    s.state = StepState::Failed;
                }
                r.waiting_steps_to_skipped();
                r.state = ReleaseState::Failed;
                r.error = Some(t!("Stopped when Threadline closed.", "Threadline이 닫혀서 멈췄어요."));
                r.finished_ms = Some(ports.clock.now_ms());
                ports.deployer.remove_checkout(self.repo(), r.id);
                let _ = ports.releases.save(self.repo(), r);
            }
        }
        list
    }

    fn find_release(&self, id: u32) -> AppResult<Release> {
        self.history().into_iter().find(|r| r.id == id).ok_or_else(|| AppError::Rejected(t!("There is no release {id}.", "그런 릴리스가 없어요: {id}")))
    }

    fn smoke_screens(&self) -> u32 {
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        map.areas.iter().flat_map(|a| &a.screens).filter(|s| s.command().is_some()).count() as u32
    }

    pub fn releases(&self) -> AppResult<ReleasesView> {
        let config = self.deploy_config()?;
        let releases = self.history();
        let environments = config
            .environments
            .iter()
            .map(|e| {
                let live = live_on(&releases, &e.name);
                EnvView {
                    environment: e.clone(),
                    live: live.map(|r| r.id),
                    live_commit: live.map(|r| r.commit.clone()),
                    live_ms: live.and_then(|r| r.deployed_ms(&e.name)),
                    url: live.map(|r| e.url_for(&r.branch)).unwrap_or_else(|| e.url.clone()),
                }
            })
            .collect();
        let mut branches = vec![self.inner.ports.vcs.current_branch(self.repo())?];
        for f in self.list_features()? {
            if let Some(b) = f.last_run.map(|r| r.branch).filter(|b| !branches.contains(b)) {
                branches.push(b);
            }
        }
        Ok(ReleasesView { config, environments, releases, branches, smoke_screens: self.smoke_screens() })
    }

    /// A release note from the features shipped since the last release.
    pub fn release_draft(&self) -> AppResult<NoteDraft> {
        let features = self.list_features()?;
        let list = unreleased(&features, &self.history());
        Ok(NoteDraft { note: draft_note(&list), features: list.iter().map(|f| f.id.clone()).collect(), branch: self.inner.ports.vcs.current_branch(self.repo())? })
    }

    fn begin(&self, mut release: Release, git_ref: String) -> AppResult<ReleasesView> {
        let config = self.deploy_config()?;
        if config.environments.is_empty() {
            return Err(AppError::Rejected(t!("Add an environment in Repository setup first.", "먼저 저장소 설정에서 환경을 추가해 주세요.")));
        }
        let history = self.history();
        if history.iter().any(|r| r.state == ReleaseState::Running) {
            return Err(AppError::Rejected(t!("A release is already running. Wait for it or cancel it.", "다른 릴리스가 실행 중이에요. 끝날 때까지 기다리거나 취소해 주세요.")));
        }
        release.steps = plan(&config, release.kind, self.smoke_screens() > 0);
        if !release.steps.iter().any(|s| s.kind == tl_core::StepKind::Deploy) {
            return Err(AppError::Rejected(match release.kind {
                ReleaseKind::Preview => t!("Add a branch preview environment in Repository setup first.", "먼저 저장소 설정에서 브랜치 미리보기 환경을 추가해 주세요."),
                ReleaseKind::Rollback => t!("Add a production environment in Repository setup first.", "먼저 저장소 설정에서 프로덕션 환경을 추가해 주세요."),
                ReleaseKind::Release => t!("Add a staging or production environment in Repository setup first.", "먼저 저장소 설정에서 스테이징이나 프로덕션 환경을 추가해 주세요."),
            }));
        }
        let ports = &self.inner.ports;
        release.id = history.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        release.created_ms = ports.clock.now_ms();
        release.state = ReleaseState::Running;
        for mut old in history.into_iter().filter(|r| r.state == ReleaseState::WaitingForUser) {
            old.state = ReleaseState::Cancelled;
            old.waiting_steps_to_skipped();
            old.error = Some(t!("Replaced by release {}.", "새 릴리스 {} 시작으로 취소했어요.", release.id));
            old.finished_ms = Some(release.created_ms);
            ports.deployer.remove_checkout(self.repo(), old.id);
            ports.releases.save(self.repo(), &old)?;
        }
        self.spawn_pipeline(release, git_ref)?;
        self.releases()
    }

    /// Builds the current branch, deploys it to each staging environment with a smoke run, then waits for approval before production.
    pub fn start_release(&self, note: &str) -> AppResult<ReleasesView> {
        let draft = self.release_draft()?;
        let release = Release { kind: ReleaseKind::Release, branch: draft.branch.clone(), note: note.trim().to_string(), features: draft.features, ..Release::default() };
        self.begin(release, draft.branch)
    }

    /// Deploys a branch to the branch preview environment.
    pub fn preview_branch(&self, branch: &str) -> AppResult<ReleasesView> {
        let branch = branch.trim();
        if branch.is_empty() {
            return Err(AppError::Rejected(t!("Pick a branch to preview.", "미리 볼 브랜치를 골라 주세요.")));
        }
        let release = Release { kind: ReleaseKind::Preview, branch: branch.into(), note: t!("Preview of {branch}", "{branch} 미리보기"), ..Release::default() };
        self.begin(release, branch.into())
    }

    /// Deploys an earlier release's commit to production again and records it as a new release.
    pub fn roll_back(&self, to: u32) -> AppResult<ReleasesView> {
        let config = self.deploy_config()?;
        let target = self.find_release(to)?;
        let prod = config.production().ok_or_else(|| AppError::Rejected(t!("Add a production environment in Repository setup first.", "먼저 저장소 설정에서 프로덕션 환경을 추가해 주세요.")))?;
        if target.kind == ReleaseKind::Preview || !target.deployed_to().contains(&prod.name.as_str()) {
            return Err(AppError::Rejected(t!("Release {to} never reached production.", "이 릴리스는 프로덕션에 올라간 적이 없어요.")));
        }
        if live_on(&self.history(), &prod.name).is_some_and(|r| r.commit == target.commit) {
            return Err(AppError::Rejected(t!("That code is already live on {}.", "그 코드가 이미 {}에 올라가 있어요.", prod.name)));
        }
        let release = Release {
            kind: ReleaseKind::Rollback,
            branch: target.branch.clone(),
            rollback_to: Some(to),
            note: t!("Roll back to release {to}", "릴리스 {to} 시점으로 되돌리기"),
            ..Release::default()
        };
        self.begin(release, target.commit)
    }

    /// Someone approved the release for production: run the production steps.
    pub fn promote_release(&self, id: u32) -> AppResult<ReleasesView> {
        let mut release = self.find_release(id)?;
        if release.state != ReleaseState::WaitingForUser {
            return Err(AppError::Rejected(t!("Release {id} isn't waiting for approval.", "이 릴리스는 승인을 기다리고 있지 않아요.")));
        }
        if self.history().iter().any(|r| r.state == ReleaseState::Running) {
            return Err(AppError::Rejected(t!("A release is already running. Wait for it or cancel it.", "다른 릴리스가 실행 중이에요. 끝날 때까지 기다리거나 취소해 주세요.")));
        }
        release.approved_ms = Some(self.inner.ports.clock.now_ms());
        release.state = ReleaseState::Running;
        let commit = release.commit.clone();
        self.spawn_pipeline(release, commit)?;
        self.releases()
    }

    pub fn cancel_release(&self, id: u32) -> AppResult<ReleasesView> {
        let running = self.inner.jobs.lock().get(&id).map(|job| job.stop.store(true, Ordering::SeqCst)).is_some();
        if running {
            return self.releases();
        }
        let mut release = self.find_release(id)?;
        if !release.active() {
            return Err(AppError::Rejected(t!("Release {id} has already ended.", "이 릴리스는 이미 끝났어요.")));
        }
        release.state = ReleaseState::Cancelled;
        release.waiting_steps_to_skipped();
        release.finished_ms = Some(self.inner.ports.clock.now_ms());
        self.inner.ports.deployer.remove_checkout(self.repo(), id);
        self.inner.ports.releases.save(self.repo(), &release)?;
        self.releases()
    }

    pub fn edit_release_note(&self, id: u32, note: &str) -> AppResult<ReleasesView> {
        let running = self.inner.jobs.lock().get(&id).map(|job| job.release.lock().unwrap_or_else(|e| e.into_inner()).note = note.to_string()).is_some();
        if running {
            return self.releases();
        }
        let mut release = self.find_release(id)?;
        release.note = note.to_string();
        self.inner.ports.releases.save(self.repo(), &release)?;
        self.releases()
    }
}
