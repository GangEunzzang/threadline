use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use std::sync::Arc;
use tl_core::automation::{self, Automation, AutomationLocal, AutomationNotice, AutomationRun, AutomationView, AutomationsView, Cron, Due, Finish, Missed, NearLimit, OpenPr, RunOutcome, SkipReason, Trigger, WaitReason, When};
use tl_core::{t, EventKind, FeatureId, ShipMethod};

/// Told about every change to the automations; `Some` when a run finished, failed or needs you.
pub type AutomationListener = Arc<dyn Fn(Option<AutomationNotice>) + Send + Sync>;

/// How long a run waits on a nearly used-up limit when the account didn't say when it resets.
const LIMIT_RETRY_MS: i64 = 30 * 60_000;

const RUN_MESSAGE: &str = "Do this now. Nobody is watching this run: don't ask questions. Make reasonable choices and say what you decided. If there is nothing to do, change nothing and say so.";

/// How often pushes and new pull requests are looked for, per repository.
const EVENTS_EVERY_MS: i64 = 60_000;

/// What the remote looked like for the automations that wait on it.
#[derive(Default)]
struct Remote {
    /// Push automation id → the watched branch's tip and its name.
    tips: Vec<(String, String, String)>,
    open_prs: Option<Vec<OpenPr>>,
}

/// Where a feature that is an automation run came from.
struct Origin {
    automation: String,
    run: String,
}

impl App {
    pub fn on_automations(&self, listener: AutomationListener) {
        if let Ok(mut l) = self.inner.automation_listener.lock() {
            *l = Some(listener);
        }
    }

    fn changed(&self, notice: Option<AutomationNotice>) {
        let listener = self.inner.automation_listener.lock().ok().and_then(|l| l.clone());
        if let Some(listener) = listener {
            listener(notice);
        }
    }

    fn automation_list(&self) -> AppResult<Vec<Automation>> {
        Ok(self.repo_config()?.map(|c| c.automations).unwrap_or_default())
    }

    pub fn has_automations(&self) -> bool {
        self.automation_list().is_ok_and(|l| !l.is_empty())
    }

    /// Reads, changes and saves this Mac's automation state while no one else does.
    fn with_local<R>(&self, f: impl FnOnce(&mut AutomationLocal) -> R) -> AppResult<R> {
        let _held = self.inner.automations.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let store = &self.inner.ports.store;
        let mut local = store.automation_local()?;
        let out = f(&mut local);
        store.set_automation_local(&local)?;
        Ok(out)
    }

    pub fn automations(&self, agents_at_once: u32) -> AppResult<AutomationsView> {
        let list = self.automation_list()?;
        let local = self.inner.ports.store.automation_local()?;
        let now = self.inner.ports.clock.now_ms();
        let offset = self.inner.ports.clock.local_offset_ms(now);
        let automations = list
            .into_iter()
            .map(|automation| {
                let on = local.is_on(&automation.id);
                let next_ms = on.then(|| Cron::parse(&automation.schedule).ok()).flatten().and_then(|c| c.after(now + offset)).map(|t| t - offset);
                let runs = local.runs.iter().rev().filter(|r| r.automation == automation.id).map(|r| self.live(r)).collect();
                AutomationView { automation, on, next_ms, runs }
            })
            .collect();
        Ok(AutomationsView { automations, agents_at_once })
    }

    /// A run whose feature went on after it last needed you shows as running again.
    fn live(&self, run: &AutomationRun) -> AutomationRun {
        let mut run = run.clone();
        if !run.outcome.finished()
            && let Some(feature) = run.feature.as_ref().and_then(|f| self.load(f).ok())
            && feature.last_run.as_ref().is_some_and(|r| r.running)
        {
            run.outcome = RunOutcome::Running;
        }
        run
    }

    /// Adds the automation, or replaces the one with the same id. A new one runs on this Mac right away.
    pub fn save_automation(&self, automation: &Automation) -> AppResult<Automation> {
        let mut automation = automation::check(automation).map_err(AppError::Rejected)?;
        if let Some(agent) = &automation.agent {
            self.agent_driver(Some(agent))?;
        }
        let mut config = self.repo_config()?.unwrap_or_default();
        let existing = config.automations.iter().position(|a| a.id == automation.id && !a.id.is_empty());
        let added = existing.is_none();
        match existing {
            Some(i) => config.automations[i] = automation.clone(),
            None => {
                let taken: Vec<String> = config.automations.iter().map(|a| a.id.clone()).collect();
                automation.id = automation::new_id(&automation.name, &taken);
                config.automations.push(automation.clone());
            }
        }
        self.inner.ports.config.write(&self.inner.repo, &config)?;
        if added {
            let now = self.inner.ports.clock.now_ms();
            self.with_local(|l| l.set_on(&automation.id, true, now))?;
        }
        self.changed(None);
        Ok(automation)
    }

    pub fn delete_automation(&self, id: &str) -> AppResult<()> {
        let mut config = self.repo_config()?.unwrap_or_default();
        config.automations.retain(|a| a.id != id);
        self.inner.ports.config.write(&self.inner.repo, &config)?;
        self.with_local(|l| l.forget(id))?;
        self.changed(None);
        Ok(())
    }

    /// Pauses or resumes the automation on this Mac only.
    pub fn set_automation_on(&self, id: &str, on: bool) -> AppResult<()> {
        self.find_automation(id)?;
        let now = self.inner.ports.clock.now_ms();
        self.with_local(|l| l.set_on(id, on, now))?;
        self.changed(None);
        Ok(())
    }

    fn find_automation(&self, id: &str) -> AppResult<Automation> {
        self.automation_list()?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| AppError::Rejected(t!("That automation was removed.", "그 자동화는 삭제됐어요.")))
    }

    /// Starts a run straight away, whatever the schedule, limits or the number of agents working.
    pub fn run_automation_now(&self, id: &str) -> AppResult<AutomationRun> {
        let automation = self.find_automation(id)?;
        let now = self.inner.ports.clock.now_ms();
        let run = self.with_local(|l| {
            if l.runs.iter().any(|r| r.automation == id && r.outcome.open()) {
                return None;
            }
            let mut run = new_run(&automation.id, Trigger::Manual, now);
            run.from = automation.branch.clone().filter(|_| automation.when != When::PullRequest);
            l.add_run(run.clone());
            Some(run)
        })?;
        let run = run.ok_or_else(|| AppError::Rejected(t!("This automation is already running.", "이 자동화는 이미 실행 중이에요.")))?;
        self.changed(None);
        self.start_automation_run(&automation, &run.id)
    }

    /// Looks at every schedule and starts what is due. `running` is how many agents work on this Mac now,
    /// across every repository, and goes up with each run started here.
    pub fn tick_automations(&self, running: &mut usize, agents_at_once: u32) {
        let Ok(list) = self.automation_list() else { return };
        let now = self.inner.ports.clock.now_ms();
        let offset = self.inner.ports.clock.local_offset_ms(now);
        let opened_ms = self.inner.opened_ms;
        let on_here = self.inner.ports.store.automation_local().map(|l| l.on).unwrap_or_default();
        let remote = self.look_at_remote(&list, &on_here, now);
        let Ok((waiting, stale, added)) = self.with_local(|local| {
            local.on.retain(|id| list.iter().any(|a| &a.id == id));
            let mut added = self.note_remote(local, &list, &remote, now);
            let on: Vec<&Automation> = list.iter().filter(|a| a.when == When::Schedule && local.is_on(&a.id)).collect();
            for a in on {
                let Ok(cron) = Cron::parse(&a.schedule) else { continue };
                let checked = local.checked_ms.get(&a.id).copied().unwrap_or(now);
                local.checked_ms.insert(a.id.clone(), now);
                let (at, trigger) = match automation::due(&cron, checked, now, offset) {
                    Due::No => continue,
                    Due::OnTime(at) => (at, Trigger::Scheduled),
                    Due::Missed(at) => (at, Trigger::Missed),
                };
                let mut run = new_run(&a.id, trigger, at);
                run.from = a.branch.clone();
                if trigger == Trigger::Missed && a.missed == Missed::Skip {
                    run.outcome = RunOutcome::Skipped { reason: SkipReason::Missed };
                    run.finished_ms = Some(now);
                } else if local.runs.iter().any(|r| r.automation == a.id && r.outcome.open()) {
                    run.outcome = RunOutcome::Skipped { reason: SkipReason::StillRunning };
                    run.finished_ms = Some(now);
                }
                local.add_run(run);
                added = true;
            }
            let waiting: Vec<AutomationRun> = local.runs.iter().filter(|r| r.feature.is_none() && matches!(r.outcome, RunOutcome::Waiting { .. })).cloned().collect();
            let stale: Vec<FeatureId> = local
                .runs
                .iter()
                .filter(|r| matches!(r.outcome, RunOutcome::Running) && r.started_ms.is_some_and(|s| s < opened_ms))
                .filter_map(|r| r.feature.clone())
                .collect();
            (waiting, stale, added)
        }) else {
            return;
        };
        if added {
            self.changed(None);
        }
        for feature in stale {
            if self.load(&feature).is_ok_and(|f| !f.last_run.as_ref().is_some_and(|r| r.running)) {
                self.automation_after_run(&feature);
            }
        }
        for run in waiting {
            let Some(a) = list.iter().find(|a| a.id == run.automation) else { continue };
            let agent = self.agent_driver(a.agent.as_deref()).map(|d| d.id().to_string()).unwrap_or_else(|_| crate::session::DEFAULT_AGENT.into());
            let windows = self.inner.ports.usage.report(&agent).map(|r| r.windows).unwrap_or_default();
            if let Some(resets) = automation::near_limit(&windows, a.model.as_deref(), now) {
                let outcome = match a.near_limit {
                    NearLimit::Skip => RunOutcome::Skipped { reason: SkipReason::Limit },
                    NearLimit::Wait => match (&run.outcome, resets) {
                        (RunOutcome::Waiting { reason: WaitReason::Limit, until_ms }, None) => RunOutcome::Waiting { reason: WaitReason::Limit, until_ms: *until_ms },
                        _ => RunOutcome::Waiting { reason: WaitReason::Limit, until_ms: Some(resets.unwrap_or(now + LIMIT_RETRY_MS)) },
                    },
                };
                // The limit is read again each time, so a run starts as soon as the account has room, not only at the reset.
                if outcome != run.outcome {
                    self.set_outcome(&run.id, outcome);
                }
                continue;
            }
            if *running >= agents_at_once.max(1) as usize {
                if !matches!(run.outcome, RunOutcome::Waiting { reason: WaitReason::Busy, .. }) {
                    self.set_outcome(&run.id, RunOutcome::Waiting { reason: WaitReason::Busy, until_ms: None });
                }
                continue;
            }
            *running += 1;
            let _ = self.start_automation_run(a, &run.id);
        }
    }

    /// Fetches the branches push automations watch and lists open pull requests, at most once a minute.
    fn look_at_remote(&self, list: &[Automation], on: &[String], now: i64) -> Remote {
        let watching: Vec<&Automation> = list.iter().filter(|a| a.when != When::Schedule && on.contains(&a.id)).collect();
        if watching.is_empty() {
            return Remote::default();
        }
        {
            let Ok(mut last) = self.inner.events_polled_ms.lock() else { return Remote::default() };
            if *last + EVENTS_EVERY_MS > now {
                return Remote::default();
            }
            *last = now;
        }
        let ports = &self.inner.ports;
        let repo = &self.inner.repo;
        if !ports.vcs.has_remote(repo) {
            return Remote::default();
        }
        let mut remote = Remote::default();
        for a in watching.iter().filter(|a| a.when == When::Push) {
            let Some(branch) = a.branch.clone().or_else(|| ports.vcs.default_branch(repo)) else { continue };
            if ports.vcs.fetch(repo, Some(&branch)).is_ok()
                && let Ok(tip) = ports.vcs.resolve(repo, &format!("origin/{branch}"))
            {
                remote.tips.push((a.id.clone(), tip, branch));
            }
        }
        if watching.iter().any(|a| a.when == When::PullRequest) {
            remote.open_prs = ports.prs.open_list(repo).ok();
        }
        remote
    }

    /// Adds a run for each push and each newly opened pull request. The first look only remembers what's there.
    fn note_remote(&self, local: &mut AutomationLocal, list: &[Automation], remote: &Remote, now: i64) -> bool {
        let mut added = false;
        for (id, tip, branch) in &remote.tips {
            let Some(a) = list.iter().find(|a| &a.id == id) else { continue };
            let before = local.seen_commit.insert(id.clone(), tip.clone());
            let Some(before) = before.filter(|b| b != tip) else { continue };
            let mut run = new_run(id, Trigger::Push, now);
            run.source = Some(tip.chars().take(7).collect());
            run.from = a.branch.clone();
            run.context = Some(format!(
                "This run follows a push to {branch}: {}..{}. `git log {before}..{tip}` shows what changed.",
                before.chars().take(7).collect::<String>(),
                tip.chars().take(7).collect::<String>()
            ));
            local.add_run(run);
            added = true;
        }
        if let Some(open) = &remote.open_prs {
            let watching: Vec<&Automation> = list.iter().filter(|a| a.when == When::PullRequest && local.is_on(&a.id)).collect();
            for a in watching {
                let (fresh, seen) = automation::new_prs(local.seen_prs.get(&a.id).map(Vec::as_slice), open, a.branch.as_deref());
                local.seen_prs.insert(a.id.clone(), seen);
                for (i, pr) in fresh.iter().enumerate() {
                    let mut run = new_run(&a.id, Trigger::PullRequest, now);
                    run.id = format!("{}-{i}", run.id);
                    run.source = Some(format!("#{}", pr.number));
                    run.from = Some(pr.head.clone());
                    run.context = Some(format!("This run follows pull request #{} “{}” ({} into {}): {}. Its branch is checked out here.", pr.number, pr.title, pr.head, pr.base, pr.url));
                    local.add_run(run);
                    added = true;
                }
            }
        }
        added
    }

    /// Makes the run's feature, approves the prompt as its spec and hands it to the agent.
    fn start_automation_run(&self, a: &Automation, run_id: &str) -> AppResult<AutomationRun> {
        let run = self.automation_run(run_id);
        let started = self.make_run_feature(a, run_id, run.as_ref().and_then(|r| r.from.as_deref()));
        let now = self.inner.ports.clock.now_ms();
        let feature = match started {
            Ok(feature) => feature,
            Err(e) => {
                self.set_outcome(run_id, RunOutcome::Failed { reason: e.to_string() });
                return Err(e);
            }
        };
        self.update_run(run_id, |r| {
            r.feature = Some(feature.clone());
            r.started_ms = Some(now);
            r.outcome = RunOutcome::Running;
        });
        let model = a.model.clone().map(|m| tl_core::ModelChoice { model: Some(m), ..Default::default() });
        let options = SendOptions { agent: a.agent.clone(), model, ..SendOptions::default() };
        let message = match run.and_then(|r| r.context) {
            Some(context) => format!("{RUN_MESSAGE}\n\n{context}"),
            None => RUN_MESSAGE.to_string(),
        };
        if let Err(e) = self.send_message(&feature, &message, options) {
            self.set_outcome(run_id, RunOutcome::Failed { reason: e.to_string() });
            return Err(e);
        }
        self.automation_run(run_id).ok_or_else(|| AppError::Rejected("run lost".into()))
    }

    fn make_run_feature(&self, a: &Automation, run_id: &str, from: Option<&str>) -> AppResult<FeatureId> {
        let driver = self.agent_driver(a.agent.as_deref())?;
        if !driver.detect().installed {
            return Err(AppError::Rejected(t!("{} isn’t installed on this Mac.", "이 Mac에 {}이(가) 설치돼 있지 않아요.", driver.label())));
        }
        let from = match from {
            Some(branch) if self.inner.ports.vcs.has_remote(&self.inner.repo) => self.branch_from(Some(&format!("origin/{branch}")))?,
            Some(branch) => self.branch_from(Some(branch))?,
            None => None,
        };
        let now = self.inner.ports.clock.now_ms();
        let title = format!("{} · {}", a.name, automation::stamp(now + self.inner.ports.clock.local_offset_ms(now)));
        let id = self.next_feature_id()?;
        self.record(&id, EventKind::FeatureCreated { title, description: a.prompt.clone() })?;
        self.record(
            &id,
            EventKind::AutomationStarted { automation: a.id.clone(), name: a.name.clone(), run: run_id.into(), agent: driver.id().into(), model: a.model.clone() },
        )?;
        self.start_from(&id, from)?;
        self.record(&id, EventKind::SpecApproved)?;
        Ok(id)
    }

    pub fn automation_run(&self, run_id: &str) -> Option<AutomationRun> {
        let local = self.inner.ports.store.automation_local().ok()?;
        local.runs.iter().find(|r| r.id == run_id).map(|r| self.live(r))
    }

    fn update_run(&self, run_id: &str, f: impl FnOnce(&mut AutomationRun)) -> Option<(RunOutcome, AutomationRun)> {
        let updated = self
            .with_local(|l| {
                let run = l.run_mut(run_id)?;
                let before = run.outcome.clone();
                f(run);
                if run.outcome.finished() && run.finished_ms.is_none() {
                    run.finished_ms = Some(self.inner.ports.clock.now_ms());
                }
                Some((before, run.clone()))
            })
            .ok()
            .flatten();
        if let Some((before, run)) = &updated {
            let worth = before != &run.outcome && matches!(run.outcome, RunOutcome::Done { .. } | RunOutcome::Failed { .. } | RunOutcome::NeedsYou { .. });
            let notice = worth.then(|| {
                let name = self.find_automation(&run.automation).map(|a| a.name).unwrap_or_else(|_| run.automation.clone());
                AutomationNotice { automation: run.automation.clone(), name, outcome: run.outcome.clone(), feature: run.feature.clone() }
            });
            self.changed(notice);
        }
        updated
    }

    fn set_outcome(&self, run_id: &str, outcome: RunOutcome) {
        self.update_run(run_id, |r| r.outcome = outcome);
    }

    /// The automation run a feature belongs to.
    fn origin(&self, feature: &FeatureId) -> Option<Origin> {
        self.inner.ports.store.events(feature).ok()?.into_iter().find_map(|e| match e.kind {
            EventKind::AutomationStarted { automation, run, .. } => Some(Origin { automation, run }),
            _ => None,
        })
    }

    /// After an automation's build run ends: stop on failure or a question, else check and finish.
    pub(crate) fn automation_after_run(&self, id: &FeatureId) {
        let Some(origin) = self.origin(id) else { return };
        let Some(run) = self.automation_run(&origin.run) else { return };
        if run.outcome.finished() {
            return;
        }
        let Ok(feature) = self.load(id) else { return };
        if feature.last_run.as_ref().is_some_and(|r| r.running) {
            return;
        }
        let (ok, summary, cost) = self.last_finish(id);
        self.update_run(&origin.run, |r| r.cost_usd = cost);
        if let Some(paused) = &feature.paused {
            let outcome = RunOutcome::Waiting { reason: WaitReason::Limit, until_ms: paused.resets_ms };
            self.set_outcome(&origin.run, outcome);
            return;
        }
        if !ok {
            let reason = summary.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| t!("The agent’s run failed.", "에이전트 작업이 실패했어요."));
            self.set_outcome(&origin.run, RunOutcome::Failed { reason });
            return;
        }
        if feature.asked.is_some() {
            self.set_outcome(&origin.run, RunOutcome::NeedsYou { checks_failed: false });
            return;
        }
        let automation = self.find_automation(&origin.automation).ok();
        if automation.as_ref().is_some_and(|a| a.checks)
            && !feature.files.is_empty()
            && let Ok(Some(command)) = self.suggest_checks(id)
        {
            self.set_outcome(&origin.run, RunOutcome::Checking);
            if let Err(e) = self.run_checks(id, &command) {
                self.set_outcome(&origin.run, RunOutcome::Failed { reason: e.to_string() });
            }
            return;
        }
        self.finish_automation(id, &origin.run, automation.map(|a| a.finish).unwrap_or(Finish::Tell));
    }

    /// Did the feature's last run succeed, what did it say, and what did all its runs cost.
    fn last_finish(&self, id: &FeatureId) -> (bool, Option<String>, Option<f64>) {
        let events = self.inner.ports.store.events(id).unwrap_or_default();
        let mut last = (false, None);
        let mut cost: Option<f64> = None;
        for e in events {
            if let EventKind::RunFinished { ok, summary, cost_usd, .. } = e.kind {
                last = (ok, summary);
                if let Some(c) = cost_usd {
                    cost = Some(cost.unwrap_or(0.0) + c);
                }
            }
        }
        (last.0, last.1, cost)
    }

    fn automation_after_checks(&self, id: &FeatureId, ok: bool) {
        let Some(origin) = self.origin(id) else { return };
        if !self.automation_run(&origin.run).is_some_and(|r| r.outcome == RunOutcome::Checking) {
            return;
        }
        if !ok {
            self.set_outcome(&origin.run, RunOutcome::NeedsYou { checks_failed: true });
            return;
        }
        let finish = self.find_automation(&origin.automation).map(|a| a.finish).unwrap_or(Finish::Tell);
        self.finish_automation(id, &origin.run, finish);
    }

    fn finish_automation(&self, id: &FeatureId, run_id: &str, finish: Finish) {
        let Ok(feature) = self.load(id) else { return };
        let files = feature.files.len() as u32;
        if files == 0 || finish == Finish::Tell {
            self.set_outcome(run_id, RunOutcome::Done { pr: None, files });
            return;
        }
        let outcome = match self.ship_as(id, ShipMethod::PullRequest, None, finish == Finish::DraftPr) {
            Ok(view) => RunOutcome::Done { pr: view.shipped.and_then(|s| s.url), files },
            Err(e) => RunOutcome::Failed { reason: e.to_string() },
        };
        self.set_outcome(run_id, outcome);
    }

    /// Where events of an automation's feature move its run along.
    pub(crate) fn react_for_automation(&self, event: &tl_core::Event) {
        match &event.kind {
            EventKind::ChecksFinished { ok, .. } => self.automation_after_checks(&event.feature_id, *ok),
            EventKind::Shipped { url, .. } => {
                let Some(origin) = self.origin(&event.feature_id) else { return };
                if self.automation_run(&origin.run).is_some_and(|r| !r.outcome.finished()) {
                    let files = self.load(&event.feature_id).map(|f| f.files.len() as u32).unwrap_or(0);
                    self.set_outcome(&origin.run, RunOutcome::Done { pr: url.clone(), files });
                }
            }
            _ => {}
        }
    }
}

fn new_run(automation: &str, trigger: Trigger, due_ms: i64) -> AutomationRun {
    AutomationRun {
        id: format!("{automation}@{due_ms}"),
        automation: automation.into(),
        trigger,
        due_ms,
        started_ms: None,
        finished_ms: None,
        feature: None,
        outcome: RunOutcome::Waiting { reason: WaitReason::Busy, until_ms: None },
        cost_usd: None,
        source: None,
        from: None,
        context: None,
    }
}
