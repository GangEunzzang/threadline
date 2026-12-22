use super::pr_url;
use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tl_core::ports::{AgentEvent, RunRequest};
use tl_core::{t, EventKind, FeatureId, FeatureView, GitHost, HostStatus, PrThreads, Reaction, ReviewThread};

fn reply_prompt(thread: &ReviewThread, url: &str) -> String {
    let mut out = thread.prompt(url);
    if let Some(cut) = out.rfind("\nChange the code") {
        out.truncate(cut);
    }
    out.push_str("\nDraft my reply to this conversation, as the author of the change. Read the code in this folder if you need to, but change nothing. Answer the latest comment, keep it short and plain, and write in the language the reviewer used. Reply with only the text of the reply, nothing before or after it.");
    out
}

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

    /// Asks the agent to draft a reply to one thread. It reads the code but changes nothing; the draft waits for you to edit and send.
    pub fn draft_reply(&self, id: &FeatureId, thread: &str) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let url = pr_url(&feature)?;
        let key = (id.clone(), thread.to_string());
        if self.inner.reply_drafts.lock().is_ok_and(|d| d.contains_key(&key)) {
            return Err(AppError::Rejected(t!("A reply to this conversation is already being drafted.", "이 대화의 답글을 이미 쓰고 있어요.")));
        }
        let threads = self.pr_threads(id)?;
        let found = threads.threads.iter().find(|t| t.id == thread).ok_or_else(|| AppError::Rejected(t!("That conversation isn't on the pull request anymore.", "그 대화가 PR에 더 이상 없어요.")))?;
        let prompt = reply_prompt(found, &url);
        let (_, worktree, _, _) = self.ensure_worktree_for(id, &feature)?;
        let driver = self.agent_driver(None)?;
        if let Ok(mut d) = self.inner.reply_drafts.lock() {
            d.insert(key.clone(), None);
        }
        self.record(id, EventKind::ReplyDraftStarted { thread: thread.to_string(), agent: driver.id().into() })?;

        let app = self.clone();
        let done_key = key.clone();
        let said = Arc::new(Mutex::new(String::new()));
        let sink = Arc::new(move |ev: AgentEvent| match ev {
            AgentEvent::Text(text) => {
                if let Ok(mut s) = said.lock() {
                    s.push_str(&text);
                    s.push('\n');
                }
            }
            AgentEvent::Finished { ok, summary, cost_usd, .. } => {
                if app.inner.reply_drafts.lock().ok().and_then(|mut d| d.remove(&done_key)).is_none() {
                    return;
                }
                let text = summary.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                let text = tl_core::spec::without_blocks(&text).trim().to_string();
                let ok = ok && !text.is_empty();
                let _ = app.record(&done_key.0, EventKind::ReplyDrafted { thread: done_key.1.clone(), ok, text, cost_usd });
            }
            _ => {}
        });
        let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
        let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
        let request = RunRequest { env: Vec::new(), cwd: worktree.into(), prompt, resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
        match self.start_side(tl_core::housekeeping::SideKind::ReviewReply, false, Some(id), &driver, request, sink) {
            Ok(handle) => {
                if let Ok(mut d) = self.inner.reply_drafts.lock()
                    && let Some(slot) = d.get_mut(&key)
                {
                    *slot = Some(handle);
                }
            }
            Err(e) => {
                if let Ok(mut d) = self.inner.reply_drafts.lock() {
                    d.remove(&key);
                }
                self.record(id, EventKind::ReplyDrafted { thread: thread.to_string(), ok: false, text: e.to_string(), cost_usd: None })?;
            }
        }
        self.load(id)
    }

    pub fn stop_reply_draft(&self, id: &FeatureId, thread: &str) -> AppResult<FeatureView> {
        if let Some(handle) = self.inner.reply_drafts.lock().ok().and_then(|mut d| d.remove(&(id.clone(), thread.to_string()))) {
            if let Some(h) = handle {
                h.cancel();
            }
            self.record(id, EventKind::ReplyDrafted { thread: thread.to_string(), ok: false, text: t!("Stopped.", "멈췄어요."), cost_usd: None })?;
        }
        self.load(id)
    }

    pub fn git_hosts(&self) -> Vec<HostStatus> {
        self.inner.ports.prs.hosts(&self.inner.repo)
    }

    pub fn connect_host(&self, host: GitHost, fields: &BTreeMap<String, String>) -> AppResult<Vec<HostStatus>> {
        self.inner.ports.prs.connect(host, fields)?;
        Ok(self.git_hosts())
    }
}
