mod starters;

use tl_core::t;
use crate::{App, AppError, AppResult};
use tl_core::{RepoConfig, ScanScope, SetupReport};

impl App {
    pub fn repo_config(&self) -> AppResult<Option<RepoConfig>> {
        Ok(self.inner.ports.config.read(&self.inner.repo)?)
    }

    /// The part of the repository that map drafts and design scans read. An unreadable config falls back to the whole repository.
    pub(crate) fn scan_scope(&self) -> ScanScope {
        self.repo_config().ok().flatten().map(|c| c.scope()).unwrap_or_default()
    }

    pub fn setup_report(&self) -> AppResult<SetupReport> {
        let ports = &self.inner.ports;
        let repo = &self.inner.repo;
        let saved = self.repo_config()?;
        let configured = saved.is_some();
        let mut config = saved.unwrap_or_default();
        if config.checks.is_none() {
            config.checks = self.detect_checks(repo, config.app.as_deref());
        }
        if config.preview.is_none() {
            config.preview = ports.project.preview(repo);
        }
        let agents: Vec<_> = ports.agents.all().iter().map(|a| a.detect()).collect();
        if config.agent.is_none() {
            config.agent = agents.iter().find(|a| a.installed).map(|a| a.agent.clone());
        }
        let design = ports.project.design_sources(repo, &config.scope());
        let github_blocked = if !ports.vcs.has_remote(repo) {
            Some(t!("This repository has no origin remote. You can still merge on this machine.", "이 저장소에는 origin 원격이 없어요. 이 컴퓨터에서 병합은 할 수 있어요."))
        } else {
            ports.prs.unavailable_at(repo)
        };
        Ok(SetupReport {
            name: repo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            branch: ports.vcs.current_branch(repo)?,
            clean: !ports.vcs.has_uncommitted(repo)?,
            configured,
            config,
            agents,
            design,
            github_blocked,
        })
    }

    pub fn save_config(&self, config: &RepoConfig) -> AppResult<SetupReport> {
        let mut config = config.clone();
        config.checks = config.checks.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
        let scope = config.scope();
        if let Some(app) = scope.app.as_ref().filter(|a| !self.inner.repo.join(a).is_dir()) {
            return Err(AppError::Rejected(t!("There is no folder {} in this repository.", "이 저장소에 {} 폴더가 없어요.", app)));
        }
        if let Some(deploy) = config.deploy.as_ref().map(|d| d.cleaned()) {
            if let Some(problem) = deploy.problem() {
                return Err(AppError::Rejected(problem));
            }
            config.deploy = (deploy.build.is_some() || !deploy.environments.is_empty()).then_some(deploy);
        }
        config.app = scope.app;
        config.ignore = scope.ignore;
        // Automations have their own screen; a setup form opened earlier mustn't undo their changes.
        config.automations = self.repo_config()?.map(|c| c.automations).unwrap_or_default();
        self.inner.ports.config.write(&self.inner.repo, &config)?;
        self.setup_report()
    }
}
