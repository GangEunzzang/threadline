mod branch;
pub(crate) mod prompt;
mod tools;

use tl_core::t;
use crate::{App, AppError, AppResult};
use std::sync::Arc;
use tl_core::ports::{AgentDriver, AgentEvent, RunRequest};
use tl_core::{EventKind, FeatureId, FeatureView, RunId, RunPurpose, StageId, StageStatus, VariantTarget};

pub const DEFAULT_AGENT: &str = "claude_code";

#[derive(Clone, Debug)]
pub struct SendOptions {
    pub agent: Option<String>,
    pub allow_commands: bool,
    pub attachments: Vec<String>,
    /// The design option the message is about; only that option is revised.
    pub target: Option<VariantTarget>,
    /// The agent account already chosen for this run; None picks one.
    pub account: Option<String>,
    /// Start a new session even when the last one could be resumed.
    pub fresh: bool,
}

impl Default for SendOptions {
    fn default() -> Self {
        Self { agent: None, allow_commands: true, attachments: Vec::new(), target: None, account: None, fresh: false }
    }
}

/// What a design run produces, so its end can be recorded.
#[derive(Clone, Debug)]
pub(crate) enum DesignJob {
    Round { round: u32, dir: String },
    Revision { round: u32, key: String, revision: u32, path: String, live: Option<tl_core::LiveOption> },
}

pub(crate) fn with_attachments(text: &str, files: &[String]) -> String {
    if files.is_empty() {
        return text.to_string();
    }
    let list = files.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
    format!("{text}\n\nAttached files (read them as part of this message):\n{list}")
}

impl App {
    pub fn send_message(&self, id: &FeatureId, text: &str, options: SendOptions) -> AppResult<FeatureView> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::Rejected(t!("Type a message first.", "먼저 메시지를 입력해 주세요.")));
        }
        if let Some(view) = self.send_while_running(id, text, &options)? {
            return Ok(view);
        }
        let feature = self.ready_to_run(id)?;
        if design_open(&feature) {
            if let Some(design) = &feature.design {
                let target = options.target.clone().or_else(|| {
                    let round = design.rounds.iter().rev().find(|r| !r.variants.is_empty())?;
                    let keys: Vec<String> = round.variants.iter().map(|v| v.key.clone()).collect();
                    tl_core::design::aimed_variant(text, &keys).map(|key| VariantTarget { round: round.round, key })
                });
                if let Some(target) = target {
                    return self.revise_design(id, &target, text, options);
                }
                return self.request_design(id, text, options);
            }
            self.record(id, EventKind::DesignSkipped)?;
        }
        let text = &with_attachments(text, &options.attachments);
        let mut options = options;
        let driver = self.agent_driver(options.agent.as_deref())?;
        let account = self.account_for(id, &feature, driver.id(), options.account.as_deref())?;
        options.account = Some(account.clone());
        let resumes = !options.fresh && self.resumable(&feature, driver.as_ref(), &account).is_some();
        let sent = self.record(id, EventKind::MessageSent { text: text.clone() })?;
        let prompt = match &feature.last_run {
            Some(_) if feature.build_started && resumes => {
                format!("{}{text}{}", prompt::design_update(&feature), prompt::criteria_reminder(&feature))
            }
            _ => prompt::first_run(&feature, text),
        };
        self.launch(id, &feature, sent.seq, prompt, RunPurpose::Build, None, &options)
    }

    /// During a run, a message goes straight into the session when the agent takes input mid-run,
    /// and otherwise waits as the next turn. `None` means nothing is running.
    fn send_while_running(&self, id: &FeatureId, text: &str, options: &SendOptions) -> AppResult<Option<FeatureView>> {
        let _turn = self.inner.turns.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let feature = self.load(id)?;
        let Some(run) = feature.last_run.as_ref().filter(|r| r.running) else { return Ok(None) };
        if matches!(run.purpose, RunPurpose::SpecReview | RunPurpose::SpecAsk) {
            return Err(AppError::Rejected(t!("The agent is reading the spec. Wait for it to finish first.", "에이전트가 스펙을 읽고 있어요. 끝날 때까지 기다려 주세요.")));
        }
        // A message about one design option has to start that option's revision, so it waits for its own turn.
        let live = options.attachments.is_empty()
            && options.target.is_none()
            && self.inner.runs.lock().ok().is_some_and(|runs| runs.get(id).is_some_and(|h| h.send(text).is_ok()));
        let kind = if live {
            EventKind::MessageSent { text: text.into() }
        } else {
            EventKind::MessageQueued { text: text.into(), attachments: options.attachments.clone(), allow_commands: options.allow_commands, target: options.target.clone() }
        };
        self.record(id, kind)?;
        self.load(id).map(Some)
    }

    pub fn cancel_queued(&self, id: &FeatureId, seq: i64) -> AppResult<FeatureView> {
        let _turn = self.inner.turns.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let feature = self.load(id)?;
        if !feature.queued.iter().any(|q| q.seq == seq) {
            return Err(AppError::Rejected(t!("That message already went to the agent.", "이미 에이전트에게 보낸 메시지예요.")));
        }
        self.record(id, EventKind::MessageUnqueued { seq, sent: false })?;
        self.load(id)
    }

    /// Everything that waited during a run goes out together as the next turn.
    fn deliver_queued(&self, id: &FeatureId, feature: &FeatureView) -> AppResult<()> {
        let queued = &feature.queued;
        let Some(last) = queued.last() else { return Ok(()) };
        for q in queued {
            self.record(id, EventKind::MessageUnqueued { seq: q.seq, sent: true })?;
        }
        let text = queued.iter().map(|q| q.text.as_str()).collect::<Vec<_>>().join("\n\n");
        let attachments: Vec<String> = queued.iter().flat_map(|q| q.attachments.iter().cloned()).collect();
        let target = queued.iter().rev().find_map(|q| q.target.clone());
        let options = SendOptions { agent: feature.last_run.as_ref().map(|r| r.agent.clone()), allow_commands: last.allow_commands, attachments, target, account: None, fresh: false };
        self.send_message(id, &text, options).map(|_| ()).inspect_err(|_| {
            for q in queued {
                let _ = self.record(id, EventKind::MessageQueued { text: q.text.clone(), attachments: q.attachments.clone(), allow_commands: q.allow_commands, target: q.target.clone() });
            }
        })
    }

    /// Sends what is still queued after a stopped run, without waiting for another run to end.
    pub fn send_queued(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.queued.is_empty() {
            return Err(AppError::Rejected(t!("Nothing is waiting to be sent.", "보낼 메시지가 없어요.")));
        }
        if feature.last_run.as_ref().is_some_and(|r| r.running) {
            return Err(AppError::Rejected(t!("These go out when the agent finishes.", "에이전트가 끝나면 보내요.")));
        }
        self.deliver_queued(id, &feature)?;
        self.load(id)
    }

    pub(crate) fn ready_to_run(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        if !feature.spec_approved {
            return Err(AppError::Rejected(t!("Approve the spec before the agent starts.", "에이전트가 시작하기 전에 스펙을 승인해 주세요.")));
        }
        Ok(feature)
    }

    /// Nothing else is running for this feature; the spec may still be a draft.
    pub(crate) fn idle(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected(t!("Checks are running. Wait for them to finish first.", "점검이 실행 중이에요. 끝날 때까지 기다려 주세요.")));
        }
        if feature.last_run.as_ref().is_some_and(|r| r.running) {
            return Err(AppError::Rejected(t!("The agent is still working. Wait for it or stop it first.", "에이전트가 아직 작업 중이에요. 끝날 때까지 기다리거나 먼저 멈춰 주세요.")));
        }
        Ok(feature)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn launch(
        &self,
        id: &FeatureId,
        feature: &FeatureView,
        seq: i64,
        prompt: String,
        purpose: RunPurpose,
        design_job: Option<DesignJob>,
        options: &SendOptions,
    ) -> AppResult<FeatureView> {
        let driver = self.agent_driver(options.agent.as_deref())?;
        let account = match &options.account {
            Some(account) => account.clone(),
            None => self.account_for(id, feature, driver.id(), None)?,
        };
        let home = self.inner.ports.usage.home(driver.id(), &account);
        let (branch, worktree, base, _) = self.ensure_worktree(id, feature)?;
        let resume = if options.fresh { None } else { self.resumable(feature, driver.as_ref(), &account) };
        // A session moved from another account may still be refused by the service; then it's handed over instead.
        let moved = resume.is_some() && feature.last_run.as_ref().is_some_and(|r| r.account.as_deref().unwrap_or(tl_core::SYSTEM_ACCOUNT) != account);
        let prompt = match resume {
            Some(_) => prompt,
            None => {
                let before: Vec<_> = self.thread(id)?.into_iter().filter(|e| e.seq < seq).collect();
                match tl_core::handoff::summary(&before, driver.id(), |a| self.agent_label(a)) {
                    Some(summary) => format!("{summary}\n\n---\n\n{prompt}"),
                    None => prompt,
                }
            }
        };
        let run_id = RunId::new(id, seq);
        self.record(
            id,
            EventKind::RunStarted {
                run_id: run_id.clone(),
                agent: driver.id().into(),
                branch,
                worktree: worktree.clone(),
                base: base.clone(),
                purpose,
            },
        )?;
        self.record(id, EventKind::RunAccount { run_id: run_id.clone(), account: account.clone() })?;

        let app = self.clone();
        let feature_id = id.clone();
        let sink_run = run_id.clone();
        let sink_worktree = worktree.clone();
        let last_text = Arc::new(std::sync::Mutex::new(String::new()));
        let agent_id = driver.id();
        let run_account = account.clone();
        let limit_hit: Arc<std::sync::Mutex<Option<Option<i64>>>> = Arc::default();
        let sink = Arc::new(move |ev: AgentEvent| {
            let kind = match ev {
                AgentEvent::Limits { windows, hit, resets_ms } => {
                    app.inner.ports.usage.note_run_on(agent_id, &run_account, &windows);
                    if hit && let Ok(mut h) = limit_hit.lock() {
                        *h = Some(resets_ms);
                    }
                    return;
                }
                AgentEvent::Session(session_id) => EventKind::AgentSession { run_id: sink_run.clone(), session_id },
                AgentEvent::Text(text) => {
                    if let Ok(mut last) = last_text.lock() {
                        last.push_str(&text);
                        last.push('\n');
                    }
                    EventKind::AgentText { run_id: sink_run.clone(), text }
                }
                AgentEvent::Tool { name, target } => EventKind::AgentTool { run_id: sink_run.clone(), tool: name, target },
                AgentEvent::Usage(u) => EventKind::AgentUsage {
                    run_id: sink_run.clone(),
                    input_tokens: u.input_tokens,
                    cached_input_tokens: u.cached_input_tokens,
                    output_tokens: u.output_tokens,
                },
                AgentEvent::Asked(question) => EventKind::AgentAsked { run_id: sink_run.clone(), question },
                AgentEvent::Refused { name, target, rule } => EventKind::ToolRefused { run_id: sink_run.clone(), tool: name, target, rule },
                AgentEvent::Finished { ok, summary, duration_ms, cost_usd } => {
                    let said = summary.clone().unwrap_or_else(|| last_text.lock().map(|t| t.clone()).unwrap_or_default());
                    if ok
                        && purpose == RunPurpose::Build
                        && let Some(question) = tl_core::feature::closing_question(&said)
                    {
                        let _ = app.record(&feature_id, EventKind::AgentAsked { run_id: sink_run.clone(), question });
                    }
                    match purpose {
                        RunPurpose::SpecReview => {
                            let questions = tl_core::spec::questions_block(&said).unwrap_or_default();
                            let _ = app.record(&feature_id, EventKind::SpecQuestions { questions });
                        }
                        RunPurpose::Build | RunPurpose::Verify => {
                            if let Some(items) = tl_core::spec::criteria_block(&said) {
                                let _ = app.record(&feature_id, EventKind::CriteriaReport { purpose, items });
                            }
                        }
                        RunPurpose::SpecAsk => {
                            if let Some(items) = tl_core::spec::suggestions_block(&said).filter(|i| !i.is_empty()) {
                                let _ = app.record(&feature_id, EventKind::SpecSuggestions { run_id: sink_run.clone(), items });
                            }
                        }
                        RunPurpose::Design | RunPurpose::Docs => {}
                    }
                    if let Some(job) = &design_job {
                        app.finish_design(&feature_id, std::path::Path::new(&sink_worktree), job, &said, ok);
                    }
                    let hit = limit_hit.lock().ok().and_then(|h| *h);
                    let usage = &app.inner.ports.usage;
                    let limited = if ok {
                        None
                    } else if let Some(resets) = hit {
                        Some(resets.or_else(|| usage.blocked_until_on(agent_id, &run_account)))
                    } else if summary.as_deref().is_some_and(tl_core::usage::says_limit_hit) {
                        usage.ran_on(agent_id, &run_account);
                        Some(usage.blocked_until_on(agent_id, &run_account))
                    } else {
                        None
                    };
                    usage.ran_on(agent_id, &run_account);
                    let limit = limited.map(|resets_ms| Limited { agent: agent_id, account: run_account.clone(), resets_ms });
                    let silent = last_text.lock().map(|t| t.trim().is_empty()).unwrap_or(false);
                    let refused_move = moved && !ok && limit.is_none() && silent && purpose == RunPurpose::Build;
                    app.finish_run(&feature_id, &sink_run, &sink_worktree, &base, ok, summary, duration_ms, cost_usd, limit);
                    if ok && purpose == RunPurpose::Build {
                        app.after_build(&feature_id);
                    }
                    if refused_move {
                        let _ = app.go_on_fresh(&feature_id, &sink_run, &run_account);
                    }
                    return;
                }
            };
            let _ = app.record(&feature_id, kind);
        });
        let read_only = matches!(purpose, RunPurpose::SpecReview | RunPurpose::SpecAsk);
        let extra_dirs = options.attachments.iter().filter_map(|f| std::path::Path::new(f).parent().map(|p| p.to_path_buf())).collect();
        let prompt = if tl_core::i18n::korean() {
            format!("{prompt}\n\n(Write your replies to me in Korean. Keep code, identifiers, file names, commit messages and any JSON blocks in English.)")
        } else {
            prompt
        };
        let allowed_tools = self.allowed_tools(id);
        let request = RunRequest { cwd: worktree.into(), prompt, resume_session: resume, allow_commands: options.allow_commands, read_only, extra_dirs, allowed_tools, home };
        if let Ok(mut stopped) = self.inner.stopped.lock() {
            stopped.remove(id);
        }
        let handle = driver.start(request, sink).inspect_err(|e| {
            let _ = self.record(id, EventKind::RunFinished { run_id: run_id.clone(), ok: false, summary: Some(e.to_string()), duration_ms: 0, cost_usd: None });
        })?;
        let view = self.load(id)?;
        if view.last_run.as_ref().is_some_and(|r| r.running && r.run_id == run_id)
            && let Ok(mut runs) = self.inner.runs.lock()
        {
            runs.insert(id.clone(), handle);
        }
        Ok(view)
    }

    fn agent_label(&self, id: &str) -> String {
        self.inner.ports.agents.iter().find(|a| a.id() == id).map(|a| a.label().to_string()).unwrap_or_else(|| id.to_string())
    }

    /// The asked-for agent, else the repository's configured one, else the default.
    pub(crate) fn agent_driver(&self, requested: Option<&str>) -> AppResult<Arc<dyn tl_core::ports::AgentDriver>> {
        let configured = self.repo_config().ok().flatten().and_then(|c| c.agent);
        let agent_id = requested.or(configured.as_deref()).unwrap_or(DEFAULT_AGENT);
        self.inner
            .ports
            .agents
            .iter()
            .find(|a| a.id() == agent_id)
            .cloned()
            .ok_or_else(|| AppError::Rejected(t!("Unknown agent: {agent_id}", "알 수 없는 에이전트예요: {agent_id}")))
    }

    /// The account this feature's next run of `agent` uses: the one it picked, else the default, unless
    /// that one is at its limit and another is ready. A switch away from the last run's account is noted.
    fn account_for(&self, id: &FeatureId, feature: &FeatureView, agent: &str, decided: Option<&str>) -> AppResult<String> {
        if let Some(account) = decided {
            return Ok(account.to_string());
        }
        let usage = &self.inner.ports.usage;
        let wanted = feature.accounts.iter().find(|p| p.agent == agent).map(|p| p.account.clone()).unwrap_or_else(|| usage.default_account(agent));
        let chosen = usage.choose(agent, Some(&wanted), None);
        let last = feature.last_run.as_ref().filter(|r| r.agent == agent).and_then(|r| r.account.clone());
        if chosen != wanted && last.as_deref() != Some(chosen.as_str()) {
            self.note_switch(id, agent, &wanted, &chosen, usage.blocked_until_on(agent, &wanted))?;
        }
        Ok(chosen)
    }

    fn note_switch(&self, id: &FeatureId, agent: &str, from: &str, to: &str, back_ms: Option<i64>) -> AppResult<()> {
        let usage = &self.inner.ports.usage;
        if !usage.prefs().note_switch {
            return Ok(());
        }
        let kind = EventKind::AccountSwitched {
            agent: agent.into(),
            from: from.into(),
            to: to.into(),
            from_label: usage.label(agent, from),
            to_label: usage.label(agent, to),
            back_ms,
        };
        self.record(id, kind).map(|_| ())
    }

    /// The session the next run can pick up: the same agent's, moved to `account` when it ran on another one.
    fn resumable(&self, feature: &FeatureView, driver: &dyn AgentDriver, account: &str) -> Option<String> {
        let run = feature.last_run.as_ref().filter(|r| r.agent == driver.id())?;
        let session = run.session_id.clone()?;
        let from = run.account.as_deref().unwrap_or(tl_core::SYSTEM_ACCOUNT);
        if from == account {
            return Some(session);
        }
        let usage = &self.inner.ports.usage;
        driver.carry_session(&session, usage.home(driver.id(), from).as_deref(), usage.home(driver.id(), account).as_deref()).then_some(session)
    }

    /// The person picks which of an agent's accounts this feature's runs use.
    pub fn pick_account(&self, id: &FeatureId, agent: &str, account: &str) -> AppResult<FeatureView> {
        let known = self.inner.ports.usage.accounts(false).accounts.iter().any(|a| a.agent == agent && a.id == account);
        if !known {
            return Err(AppError::Rejected(t!("That account was removed.", "삭제된 계정이에요.")));
        }
        self.record(id, EventKind::AccountPicked { agent: agent.into(), account: account.into() })?;
        self.load(id)
    }

    /// Where the feature's folder is, whether or not the agent has run there yet.
    pub(crate) fn worktree_path(&self, id: &FeatureId, feature: &FeatureView) -> std::path::PathBuf {
        feature
            .last_run
            .as_ref()
            .map(|r| std::path::PathBuf::from(&r.worktree))
            .unwrap_or_else(|| self.inner.repo.join(".threadline").join("worktrees").join(id.as_str()))
    }

    pub(crate) fn ensure_worktree_for(&self, id: &FeatureId, feature: &FeatureView) -> AppResult<(String, String, String, Option<String>)> {
        self.ensure_worktree(id, feature)
    }

    fn ensure_worktree(&self, id: &FeatureId, feature: &FeatureView) -> AppResult<(String, String, String, Option<String>)> {
        if let Some(run) = &feature.last_run {
            let path = std::path::Path::new(&run.worktree);
            if !path.exists() {
                self.inner.ports.vcs.restore_worktree(&self.inner.repo, path, &run.branch)?;
                self.prepare_worktree(path);
            }
            return Ok((run.branch.clone(), run.worktree.clone(), run.base.clone(), run.session_id.clone()));
        }
        let branch = format!("thread/{}-{}", id.as_str().to_lowercase(), slug(&feature.title));
        let path = self.inner.repo.join(".threadline").join("worktrees").join(id.as_str());
        let base = self.fresh_base(feature)?;
        if path.exists() {
            return Ok((branch, path.to_string_lossy().into_owned(), base, None));
        }
        self.inner.ports.vcs.create_worktree(&self.inner.repo, &path, &branch, &base)?;
        self.prepare_worktree(&path);
        Ok((branch, path.to_string_lossy().into_owned(), base, None))
    }

    /// Shares the heavy folders, copies the configured untracked files in and runs the setup command, as the team configured.
    fn prepare_worktree(&self, path: &std::path::Path) {
        let Ok(Some(config)) = self.inner.ports.config.read(&self.inner.repo) else { return };
        for shared in &config.shared {
            let Some(folder) = tl_core::setup::clean_relative(&shared.path) else { continue };
            let from = self.inner.repo.join(&folder);
            let to = path.join(&folder);
            if from.is_dir() && !to.exists() {
                if let Some(dir) = to.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = self.inner.ports.project.share(&from, &to, shared.link);
            }
        }
        for file in &config.copy {
            let from = self.inner.repo.join(file);
            let to = path.join(file);
            if from.is_file() {
                if let Some(dir) = to.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::copy(&from, &to);
            }
        }
        if let Some(setup) = config.setup.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let _ = self.inner.ports.checks.run(path, setup);
        }
    }

    pub fn stop_run(&self, id: &FeatureId) -> AppResult<()> {
        let run = self.inner.runs.lock().ok().and_then(|mut r| r.remove(id));
        let draft = self.inner.doc_drafts.lock().ok().and_then(|mut d| d.remove(id));
        if run.is_some() || draft.is_some() {
            if run.is_some()
                && let Ok(mut stopped) = self.inner.stopped.lock()
            {
                stopped.insert(id.clone());
            }
            run.into_iter().chain(draft.flatten()).for_each(|h| h.cancel());
            return Ok(());
        }
        // A run started by an earlier daemon has no handle here; close it so the feature isn't stuck as running.
        self.close_unowned_run(id, t!("Stopped. The agent was no longer running.", "멈췄어요. 에이전트가 더 이상 실행 중이 아니었어요."))?;
        Ok(())
    }

    /// Closes the runs this daemon has no handle for. Call once, right after the repo is opened.
    pub fn close_unowned_runs(&self) -> AppResult<usize> {
        let mut closed = 0;
        for id in self.inner.ports.store.feature_ids()? {
            let owned = self.inner.runs.lock().map(|r| r.contains_key(&id)).unwrap_or(true);
            if !owned && self.close_unowned_run(&id, t!("Interrupted. Threadline restarted while this run was open.", "Threadline이 다시 시작돼서 멈췄어요."))? {
                closed += 1;
            }
        }
        Ok(closed)
    }

    fn close_unowned_run(&self, id: &FeatureId, summary: String) -> AppResult<bool> {
        let feature = self.load(id)?;
        let Some(run) = feature.last_run.as_ref().filter(|r| r.running) else { return Ok(false) };
        if let Some(round) = feature.design.as_ref().and_then(|d| d.rounds.iter().find(|r| r.running)).map(|r| r.round) {
            self.record(id, EventKind::DesignRoundFinished { round, variants: Vec::new() })?;
        }
        self.record(id, EventKind::RunFinished { run_id: run.run_id.clone(), ok: false, summary: Some(summary), duration_ms: 0, cost_usd: None })?;
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_run(
        &self,
        id: &FeatureId,
        run_id: &RunId,
        worktree: &str,
        base: &str,
        ok: bool,
        summary: Option<String>,
        duration_ms: u64,
        cost_usd: Option<f64>,
        limited: Option<Limited>,
    ) {
        let after = {
            let _turn = self.inner.turns.lock();
            if let Ok(mut runs) = self.inner.runs.lock() {
                runs.remove(id);
            }
            let moved = self.moved_base(id, std::path::Path::new(worktree), base);
            let base = moved.as_deref().unwrap_or(base);
            if let Ok(files) = self.inner.ports.vcs.changed_files(std::path::Path::new(worktree), base) {
                let _ = self.record(id, EventKind::FilesChanged { run_id: run_id.clone(), files });
            }
            let _ = self.record(id, EventKind::RunFinished { run_id: run_id.clone(), ok, summary, duration_ms, cost_usd });
            self.load(id)
        };
        let stopped = self.inner.stopped.lock().is_ok_and(|mut s| s.remove(id));
        if !stopped && let Some(limit) = limited {
            let usage = &self.inner.ports.usage;
            let next = usage.choose(limit.agent, Some(&limit.account), Some(&limit.account));
            let back_ms = limit.resets_ms.or_else(|| usage.blocked_until_on(limit.agent, &limit.account));
            if next != limit.account && self.note_switch(id, limit.agent, &limit.account, &next, back_ms).is_ok() {
                let _ = self.go_on(id, run_id, &next);
                return;
            }
            let resets_ms = [limit.resets_ms, usage.next_ready_at(limit.agent, &limit.account)].into_iter().flatten().min();
            let resumes = resets_ms.is_some() && usage.prefs().auto_continue;
            if self.record(id, EventKind::RunPaused { run_id: run_id.clone(), resets_ms, resumes }).is_ok()
                && let (true, Some(at)) = (resumes, resets_ms)
            {
                self.arm_resume(id, run_id, at);
            }
            return;
        }
        if !stopped && let Ok(feature) = &after {
            let _ = self.deliver_queued(id, feature);
        }
    }

    /// Goes on with a run that stopped at a plan limit, a little after the limit resets.
    fn arm_resume(&self, id: &FeatureId, run_id: &RunId, at_ms: i64) {
        const AFTER_RESET_MS: i64 = 30_000;
        let now = self.inner.ports.clock.now_ms();
        let wait = if at_ms > now { at_ms - now + AFTER_RESET_MS } else { 0 };
        let (app, id, run_id) = (self.clone(), id.clone(), run_id.clone());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(wait as u64));
            let _ = app.resume_paused(&id, &run_id);
        });
    }

    /// Sets the timers again for runs that were waiting on a limit when the daemon last stopped.
    pub fn arm_paused_runs(&self) -> AppResult<usize> {
        let mut armed = 0;
        for feature in self.list_features()? {
            if let Some(p) = feature.paused.filter(|p| p.resumes)
                && let Some(at) = p.resets_ms
            {
                self.arm_resume(&feature.id, &p.run_id, at);
                armed += 1;
            }
        }
        Ok(armed)
    }

    fn resume_paused(&self, id: &FeatureId, run_id: &RunId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let waiting = feature.paused.as_ref().is_some_and(|p| p.run_id == *run_id && p.resumes);
        if !waiting || feature.last_run.as_ref().is_some_and(|r| r.running) {
            return Ok(feature);
        }
        self.record(id, EventKind::PauseEnded { run_id: run_id.clone(), resumed: true })?;
        let Some(run) = feature.last_run.as_ref().filter(|r| r.run_id == *run_id) else { return self.load(id) };
        let account = self.account_for(id, &feature, &run.agent, None)?;
        self.go_on(id, run_id, &account)
    }

    fn go_on(&self, id: &FeatureId, run_id: &RunId, account: &str) -> AppResult<FeatureView> {
        self.go_on_with(id, run_id, account, false)
    }

    /// A moved session failed before saying anything: the run starts over with a written handoff.
    fn go_on_fresh(&self, id: &FeatureId, run_id: &RunId, account: &str) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.last_run.as_ref().is_some_and(|r| r.running) || !feature.queued.is_empty() {
            return Ok(feature);
        }
        self.go_on_with(id, run_id, account, true)
    }

    /// Runs again what a limit stopped, with `account`. A session that can't follow the account is handed over in the prompt.
    fn go_on_with(&self, id: &FeatureId, run_id: &RunId, account: &str, fresh: bool) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let Some(run) = feature.last_run.as_ref().filter(|r| r.run_id == *run_id) else { return Ok(feature) };
        let options = SendOptions { agent: Some(run.agent.clone()), account: Some(account.to_string()), fresh, ..SendOptions::default() };
        match run.purpose {
            RunPurpose::Build => {
                if !feature.queued.is_empty() {
                    self.deliver_queued(id, &feature)?;
                    return self.load(id);
                }
                let text = t!("Go on where you stopped.", "멈춘 곳부터 이어서 해 주세요.");
                let driver = self.agent_driver(Some(&run.agent))?;
                if !fresh && self.resumable(&feature, driver.as_ref(), account).is_some() {
                    return self.send_message(id, &text, options);
                }
                let feature = self.ready_to_run(id)?;
                let events = self.inner.ports.store.events(id)?;
                let sent = self.record(id, EventKind::MessageSent { text: text.clone() })?;
                let prompt = prompt::first_run(&feature, &format!("{text}\n\n{}", prompt::handoff(&feature, &events)));
                self.launch(id, &feature, sent.seq, prompt, RunPurpose::Build, None, &options)
            }
            RunPurpose::SpecReview => self.review_spec(id),
            RunPurpose::Verify => self.verify_spec(id),
            RunPurpose::SpecAsk => match self.started_by(id, run_id)? {
                Some(EventKind::MessageSent { text }) => self.ask_spec(id, &text),
                _ => self.load(id),
            },
            RunPurpose::Design => match self.started_by(id, run_id)? {
                Some(EventKind::DesignRequested { brief, .. }) => self.request_design(id, &brief, options),
                Some(EventKind::DesignRevisionRequested { round, key, brief, .. }) => self.revise_design(id, &VariantTarget { round, key }, &brief, options),
                _ => self.load(id),
            },
            RunPurpose::Docs => self.load(id),
        }
    }

    /// The event that started a run; a run's id ends with its sequence number.
    fn started_by(&self, id: &FeatureId, run_id: &RunId) -> AppResult<Option<EventKind>> {
        let Some(seq) = run_id.as_str().rsplit_once("-run-").and_then(|(_, n)| n.parse::<i64>().ok()) else { return Ok(None) };
        Ok(self.inner.ports.store.events(id)?.into_iter().find(|e| e.seq == seq).map(|e| e.kind))
    }

    /// The person doesn't want a paused run to go on by itself.
    pub fn cancel_resume(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let Some(paused) = feature.paused else { return Ok(feature) };
        self.record(id, EventKind::PauseEnded { run_id: paused.run_id, resumed: false })?;
        self.load(id)
    }
}

/// A run that stopped at a plan limit: the account that ran out and when it starts over.
pub(crate) struct Limited {
    agent: &'static str,
    account: String,
    resets_ms: Option<i64>,
}

pub(crate) fn design_open(feature: &FeatureView) -> bool {
    feature
        .stages
        .iter()
        .find(|s| s.id == StageId::Design)
        .is_some_and(|s| matches!(s.status, StageStatus::NeedsYou | StageStatus::Failed))
}

pub(crate) fn slug(title: &str) -> String {
    let s: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let joined = s.split('-').filter(|p| !p.is_empty()).take(5).collect::<Vec<_>>().join("-");
    if joined.is_empty() { "feature".into() } else { joined }
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn slugs_are_short_and_ascii() {
        assert_eq!(slug("Add coupons to the cart page now please"), "add-coupons-to-the-cart");
        assert_eq!(slug("쿠폰 적용"), "feature");
    }
}
