use super::pr_url;
use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use std::collections::BTreeMap;
use tl_core::{t, FeatureId, FeatureView, GitHost, HostStatus, PrThreads, Reaction};

impl App {
    /// The pull request's review conversations, read from its host.
    pub fn pr_threads(&self, id: &FeatureId) -> AppResult<PrThreads> {
        let url = pr_url(&self.load(id)?)?;
        Ok(self.inner.ports.prs.threads(&self.inner.repo, &url)?)
    }

    /// Replies in a thread, or comments on the pull request when `thread` is None.
    pub fn pr_reply(&self, id: &FeatureId, thread: Option<&str>, body: &str) -> AppResult<PrThreads> {
        if body.trim().is_empty() {
            return Err(AppError::Rejected(t!("Write a reply first.", "먼저 답글을 써 주세요.")));
        }
        let url = pr_url(&self.load(id)?)?;
        self.inner.ports.prs.reply(&self.inner.repo, &url, thread, body.trim())?;
        self.pr_threads(id)
    }

    pub fn pr_resolve(&self, id: &FeatureId, thread: &str, resolved: bool) -> AppResult<PrThreads> {
        let url = pr_url(&self.load(id)?)?;
        self.inner.ports.prs.resolve(&self.inner.repo, &url, thread, resolved)?;
        self.pr_threads(id)
    }

    pub fn pr_react(&self, id: &FeatureId, comment: &str, reaction: Reaction, on: bool) -> AppResult<PrThreads> {
        let url = pr_url(&self.load(id)?)?;
        self.inner.ports.prs.react(&self.inner.repo, &url, comment, reaction, on)?;
        self.pr_threads(id)
    }

    /// Sends one conversation to the agent.
    pub fn pr_thread_to_agent(&self, id: &FeatureId, thread: &str) -> AppResult<FeatureView> {
        let url = pr_url(&self.load(id)?)?;
        let threads = self.pr_threads(id)?;
        let found = threads.threads.iter().find(|t| t.id == thread).ok_or_else(|| AppError::Rejected(t!("That conversation isn't on the pull request anymore.", "그 대화가 PR에 더 이상 없어요.")))?;
        self.send_message(id, &found.prompt(&url), SendOptions::default())
    }

    pub fn git_hosts(&self) -> Vec<HostStatus> {
        self.inner.ports.prs.hosts(&self.inner.repo)
    }

    pub fn connect_host(&self, host: GitHost, fields: &BTreeMap<String, String>) -> AppResult<Vec<HostStatus>> {
        self.inner.ports.prs.connect(host, fields)?;
        Ok(self.git_hosts())
    }
}
