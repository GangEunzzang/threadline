use tl_core::t;
use crate::{App, AppResult};
use tl_core::{RepoConfig, SetupReport};

impl App {
    pub fn repo_config(&self) -> AppResult<Option<RepoConfig>> {
        Ok(self.inner.ports.config.read(&self.inner.repo)?)
    }

    pub fn setup_report(&self) -> AppResult<SetupReport> {
        let ports = &self.inner.ports;
        let repo = &self.inner.repo;
        let saved = self.repo_config()?;
        let configured = saved.is_some();
        let mut config = saved.unwrap_or_default();
        if config.checks.is_none() {
            config.checks = ports.checks.suggest(repo);
        }
        if config.preview.is_none() {
            config.preview = ports.project.preview(repo);
        }
        let agents: Vec<_> = ports.agents.iter().map(|a| a.detect()).collect();
        if config.agent.is_none() {
            config.agent = agents.iter().find(|a| a.installed).map(|a| a.agent.clone());
        }
        let github_blocked = if !ports.vcs.has_remote(repo) {
            Some(t!("This repository has no origin remote. You can still merge on this machine.", "이 저장소에는 origin 원격이 없어요. 이 컴퓨터에서 병합은 할 수 있어요."))
        } else {
            ports.prs.unavailable_reason()
        };
        Ok(SetupReport {
            name: repo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            branch: ports.vcs.current_branch(repo)?,
            clean: !ports.vcs.has_uncommitted(repo)?,
            configured,
            config,
            agents,
            design: ports.project.design_sources(repo),
            github_blocked,
        })
    }

    pub fn save_config(&self, config: &RepoConfig) -> AppResult<SetupReport> {
        let mut config = config.clone();
        config.checks = config.checks.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
        self.inner.ports.config.write(&self.inner.repo, &config)?;
        self.setup_report()
    }
}
