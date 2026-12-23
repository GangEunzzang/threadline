use super::worker_brief;
use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use std::path::Path;
use std::time::Duration;
use tl_core::attempts::{self, AttemptAgent, AttemptGroupView, AttemptSpec, AttemptsView, Group, PickError, ReviewInput, MAX_ATTEMPTS, MIN_ATTEMPTS};
use tl_core::orchestration::WorkState;
use tl_core::{t, EventKind, FeatureId, FeatureView, ModelChoice, RunEnd, RunId, RunPurpose};

const DIFF_LIMIT: usize = 1024 * 1024;

fn model(choice: Option<&str>) -> Option<ModelChoice> {
    choice.map(str::trim).filter(|m| !m.is_empty()).map(|m| ModelChoice { model: Some(m.to_string()), ..ModelChoice::default() })
}

impl App {
    /// Runs the same task as 2–4 worker features at once, each in its own folder, to keep the best.
    pub fn start_attempts(&self, lead_id: &FeatureId, task: Option<&str>, wanted: &[AttemptAgent]) -> AppResult<AttemptsView> {
        let lead = self.idle(lead_id)?;
        if !lead.spec_approved {
            return Err(AppError::Rejected(t!("Approve the spec before trying several ways.", "여러 방법을 시도하기 전에 스펙을 승인해 주세요.")));
        }
        if !(MIN_ATTEMPTS..=MAX_ATTEMPTS).contains(&wanted.len()) {
            return Err(AppError::Rejected(t!("Pick 2 to 4 attempts.", "시도는 2~4개로 골라 주세요.")));
        }
        let events = self.thread(lead_id)?;
        if attempts::open_group(&events).is_some() {
            return Err(AppError::Rejected(t!("Pick or drop the attempts already here first.", "먼저 진행 중인 시도 중 하나를 고르거나 모두 버려 주세요.")));
        }
        if self.depth(&lead)? >= tl_core::orchestration::MAX_WORKER_DEPTH {
            return Err(AppError::Rejected(t!("This feature is too far down to start attempts from.", "이 기능은 너무 깊은 워커라 시도를 시작할 수 없어요.")));
        }
        let mut drivers = Vec::new();
        for want in wanted {
            let driver = self.agent_driver(want.agent.as_deref())?;
            if !driver.detect().installed {
                return Err(AppError::Rejected(t!("{agent} isn’t installed on this Mac.", "이 Mac에 {agent}이(가) 설치돼 있지 않아요.", agent = driver.label())));
            }
            let usage = &self.inner.ports.usage;
            let account = usage.choose(driver.id(), None, None);
            if usage.blocked_until_on(driver.id(), &account).is_some() {
                return Err(AppError::Rejected(t!(
                    "{agent} is at its plan limit. Pick another agent, or wait for the limit to reset.",
                    "{agent}이(가) 사용 한도에 도달했어요. 다른 에이전트를 고르거나 한도가 초기화될 때까지 기다려 주세요.",
                    agent = driver.label()
                )));
            }
            drivers.push((driver, want.model.clone().filter(|m| !m.trim().is_empty())));
        }
        let task = match task.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => t.to_string(),
            None => spec_task(&lead),
        };
        let from = match lead.last_run.as_ref() {
            Some(run) => self.branch_from(Some(&run.branch))?,
            None => lead.branch_from.clone(),
        };
        if crate::session::design_open(&lead) {
            if lead.design.is_some() {
                return Err(AppError::Rejected(t!("Pick a design or skip designs first.", "먼저 디자인을 고르거나 건너뛰어 주세요.")));
            }
            self.record(lead_id, EventKind::DesignSkipped)?;
        }
        let total = drivers.len();
        let mut specs = Vec::new();
        for (i, (driver, model)) in drivers.iter().enumerate() {
            let description = format!("{}\n\n{task}", t!("Attempt {n} of {total}: {title}", "시도 {n}/{total}: {title}", n = i + 1, total = total, title = lead.title));
            let worker = self.create_feature(&description)?;
            self.record(&worker.id, EventKind::WorkerOf { parent: lead_id.clone(), read_only: None, input_from: None })?;
            self.start_from(&worker.id, from.clone())?;
            self.approve_spec(&worker.id)?;
            self.record(lead_id, EventKind::WorkerStarted { worker: worker.id.clone(), agent: driver.id().into(), task: description })?;
            specs.push(AttemptSpec { feature: worker.id, agent: driver.id().into(), model: model.clone() });
        }
        self.record(lead_id, EventKind::AttemptsStarted { group: attempts::next_group(&events), task, attempts: specs.clone() })?;
        let lead = self.load(lead_id)?;
        for spec in &specs {
            if self.agents_working() < self.parallel_agents() {
                let options = SendOptions { agent: Some(spec.agent.clone()), model: model(spec.model.as_deref()), ..SendOptions::default() };
                if let Err(e) = self.send_message(&spec.feature, &worker_brief(&lead, false, None), options) {
                    self.record(&spec.feature, EventKind::WorkerWaitEnded { reason: tl_core::orchestration::DropReason::StartFailed { message: e.to_string() } })?;
                }
            } else {
                self.record(&spec.feature, EventKind::WorkerWaiting { after: Vec::new(), agent: spec.agent.clone() })?;
            }
        }
        self.start_ready_workers();
        self.attempts(lead_id)
    }

    pub fn attempts(&self, lead_id: &FeatureId) -> AppResult<AttemptsView> {
        let events = self.thread(lead_id)?;
        let mut groups = Vec::new();
        for g in attempts::groups(&events).into_iter().rev() {
            let mut views = Vec::new();
            for spec in &g.attempts {
                let thread = self.thread(&spec.feature)?;
                let Some(f) = FeatureView::project(&spec.feature, &thread) else { continue };
                let mut view = attempts::attempt_view(spec, &f, &thread, &g);
                view.folder_exists = view.folder.as_deref().is_some_and(|d| Path::new(d).is_dir());
                view.limited_until = f.paused.as_ref().and_then(|p| p.resets_ms);
                views.push(view);
            }
            let review = match &g.reviewer {
                Some(id) => {
                    let thread = self.thread(id)?;
                    FeatureView::project(id, &thread).map(|f| attempts::review_view(&f, &thread, &g))
                }
                None => None,
            };
            groups.push(AttemptGroupView {
                group: g.group,
                task: g.task.clone(),
                started_ms: g.started_ms,
                attempts: views,
                review,
                closed: g.closed.is_some(),
                winner: g.closed.as_ref().and_then(|c| c.winner.clone()),
            });
        }
        Ok(AttemptsView { lead: lead_id.clone(), groups })
    }

    fn open_group(&self, lead_id: &FeatureId) -> AppResult<Group> {
        attempts::open_group(&self.thread(lead_id)?).ok_or_else(|| AppError::Rejected(t!("No attempts are waiting for a pick.", "고를 시도가 없어요.")))
    }

    /// The attempt's changes as a patch, new files included.
    pub fn attempt_diff(&self, lead_id: &FeatureId, attempt: &FeatureId) -> AppResult<String> {
        let in_lead = attempts::groups(&self.thread(lead_id)?).iter().any(|g| g.has(attempt));
        if !in_lead {
            return Err(AppError::Rejected(t!("{attempt} isn’t one of this feature’s attempts.", "{attempt}은(는) 이 기능의 시도가 아니에요.")));
        }
        let patch = self.attempt_patch(&self.load(attempt)?)?;
        if patch.len() > DIFF_LIMIT {
            return Err(AppError::Rejected(t!("This diff is too large to show here. Open {attempt} to review it.", "여기서 보기엔 변경이 너무 커요. {attempt}을(를) 열어 확인해 주세요.")));
        }
        Ok(String::from_utf8_lossy(&patch).into_owned())
    }

    fn attempt_patch(&self, f: &FeatureView) -> AppResult<Vec<u8>> {
        let run = f.last_run.as_ref().ok_or_else(|| AppError::Rejected(t!("{id} hasn’t built anything yet.", "{id}은(는) 아직 만든 게 없어요.", id = f.id)))?;
        let dir = Path::new(&run.worktree);
        let vcs = &self.inner.ports.vcs;
        let snapshot = vcs.snapshot(dir).map_err(|e| if dir.is_dir() { AppError::from(e) } else { AppError::Rejected(t!("{id}’s folder was cleaned up.", "{id}의 기능 폴더가 정리됐어요.", id = f.id)) })?;
        Ok(vcs.snapshot_patch(dir, &run.base, &snapshot)?)
    }

    /// Starts a read-only agent that compares the settled attempts and recommends one, with reasons.
    pub fn compare_attempts(&self, lead_id: &FeatureId, agent: Option<&str>) -> AppResult<AttemptsView> {
        let lead = self.load(lead_id)?;
        let group = self.open_group(lead_id)?;
        if let Some(r) = &group.reviewer
            && !WorkState::of(&self.load(r)?).settled()
        {
            return Err(AppError::Rejected(t!("An agent is already comparing them.", "에이전트가 이미 비교하고 있어요.")));
        }
        let mut loaded = Vec::new();
        for spec in &group.attempts {
            let f = self.load(&spec.feature)?;
            if !WorkState::of(&f).settled() || f.checks.as_ref().is_some_and(|c| c.running) {
                return Err(AppError::Rejected(t!("Wait for every attempt and its checks to finish first.", "모든 시도와 점검이 끝날 때까지 기다려 주세요.")));
            }
            let diff = self.attempt_patch(&f).map(|p| String::from_utf8_lossy(&p).into_owned()).unwrap_or_default();
            loaded.push((spec, f, diff));
        }
        if loaded.iter().all(|(_, f, _)| f.files.is_empty()) {
            return Err(AppError::Rejected(t!("None of the attempts changed any files.", "어느 시도도 파일을 바꾸지 않았어요.")));
        }
        let driver = self.agent_driver(agent)?;
        if !matches!(driver.id(), "claude_code" | "codex") {
            return Err(AppError::Rejected(t!("Choose Claude Code or Codex to compare.", "비교는 Claude Code 또는 Codex로 골라 주세요.")));
        }
        if !driver.detect().installed {
            return Err(AppError::Rejected(t!("{agent} isn’t installed on this Mac.", "이 Mac에 {agent}이(가) 설치돼 있지 않아요.", agent = driver.label())));
        }
        let inputs: Vec<ReviewInput> = loaded
            .iter()
            .map(|(spec, f, diff)| ReviewInput {
                attempt: spec,
                label: self.agent_label(&spec.agent),
                folder: f.last_run.as_ref().map(|r| r.worktree.clone()),
                base: f.last_run.as_ref().map(|r| r.base.clone()),
                files: &f.files,
                checks: f.checks.as_ref(),
                state: WorkState::of(f),
                diff: diff.clone(),
            })
            .collect();
        let brief = attempts::review_brief(lead_id, &lead.title, &group.task, &inputs);
        let description = format!("{}\n\n{brief}", t!("Compare attempts: {title}", "시도 비교: {title}", title = lead.title));
        let reviewer = self.create_feature(&description)?;
        self.record(&reviewer.id, EventKind::WorkerOf { parent: lead_id.clone(), read_only: Some(true), input_from: None })?;
        self.approve_spec(&reviewer.id)?;
        self.record(lead_id, EventKind::WorkerStarted { worker: reviewer.id.clone(), agent: driver.id().into(), task: description })?;
        self.record(lead_id, EventKind::AttemptsReviewStarted { group: group.group, reviewer: reviewer.id.clone() })?;
        let ask = "Compare the attempts as the spec above says and end with the recommend block. Leave every file untouched.";
        self.send_message(&reviewer.id, ask, SendOptions { agent: Some(driver.id().into()), ..SendOptions::default() })?;
        self.attempts(lead_id)
    }

    /// Takes the winner's changes into the lead (none: drops them all), marks `keep` folders to stay and removes the rest.
    pub fn pick_attempt(&self, lead_id: &FeatureId, winner: Option<&FeatureId>, keep: &[FeatureId]) -> AppResult<AttemptsView> {
        let group = self.open_group(lead_id)?;
        attempts::check_pick(&group, winner, keep).map_err(|e| match e {
            PickError::Closed => AppError::Rejected(t!("These attempts are settled already.", "이미 정리된 시도예요.")),
            PickError::NotAnAttempt(id) => AppError::Rejected(t!("{id} isn’t one of these attempts.", "{id}은(는) 이 시도에 없어요.")),
        })?;
        if let Some(w) = winner {
            self.promote(lead_id, w)?;
        }
        for k in keep {
            self.keep_worktree(k, true)?;
        }
        self.record(lead_id, EventKind::AttemptPicked { group: group.group, winner: winner.cloned(), kept: keep.to_vec() })?;
        let mut gone = attempts::to_clean(&group, keep);
        gone.extend(group.reviewer.clone());
        self.clean_up(gone);
        self.attempts(lead_id)
    }

    fn promote(&self, lead_id: &FeatureId, winner: &FeatureId) -> AppResult<()> {
        let _turn = self.inner.turns.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let w = self.load(winner)?;
        if w.last_run.as_ref().is_some_and(|r| r.running) {
            return Err(AppError::Rejected(t!("{winner} is still working. Wait for it or stop it first.", "{winner}이(가) 아직 작업 중이에요. 끝날 때까지 기다리거나 먼저 멈춰 주세요.")));
        }
        let patch = self.attempt_patch(&w)?;
        let lead = self.idle(lead_id)?;
        let agent = w.last_run.as_ref().map(|r| r.agent.clone()).unwrap_or_default();
        let label = self.agent_label(&agent);
        let vcs = &self.inner.ports.vcs;
        match lead.last_run.as_ref() {
            Some(run) => {
                let (_, folder, base, _) = self.ensure_worktree_for(lead_id, &lead)?;
                if !patch.is_empty() {
                    vcs.apply_reviewed_patch(Path::new(&folder), &patch)?;
                }
                let files = vcs.changed_files(Path::new(&folder), &base)?;
                self.record(lead_id, EventKind::FilesChanged { run_id: run.run_id.clone(), files })?;
                self.lead_note(lead_id, &t!("Took {winner}’s changes ({agent}).", "{winner}의 변경을 가져왔어요 ({agent}).", agent = label))?;
            }
            None => {
                let (branch, folder, base, _) = self.ensure_worktree_for(lead_id, &lead)?;
                if !patch.is_empty() {
                    vcs.apply_reviewed_patch(Path::new(&folder), &patch)?;
                }
                let files = vcs.changed_files(Path::new(&folder), &base)?;
                let said = self.workers_said(winner)?;
                let picked = self.record(lead_id, EventKind::MessageSent { text: t!("Keep {winner} ({agent}).", "{winner}을(를) 남겨요 ({agent}).", agent = label) })?;
                let run_id = RunId::new(lead_id, picked.seq);
                self.record(lead_id, EventKind::RunStarted { run_id: run_id.clone(), agent, branch, worktree: folder, base, purpose: RunPurpose::Build })?;
                if !said.is_empty() {
                    self.record(lead_id, EventKind::AgentText { run_id: run_id.clone(), text: said.clone() })?;
                }
                self.record(lead_id, EventKind::FilesChanged { run_id: run_id.clone(), files })?;
                self.record(lead_id, EventKind::RunFinished { run_id, ok: true, summary: Some(said).filter(|s| !s.is_empty()), duration_ms: 0, cost_usd: None, end: Some(RunEnd::Finished) })?;
            }
        }
        Ok(())
    }

    fn workers_said(&self, id: &FeatureId) -> AppResult<String> {
        let events = self.thread(id)?;
        let f = self.load(id)?;
        Ok(tl_core::orchestration::worker_view(&f, &events).said.unwrap_or_default())
    }

    /// Stops what still runs in these features and removes their folders, in the background; branches and threads stay.
    fn clean_up(&self, ids: Vec<FeatureId>) {
        let app = self.clone();
        std::thread::spawn(move || {
            for id in &ids {
                if app.load(id).is_ok_and(|f| f.last_run.is_some_and(|r| r.running)) {
                    let _ = app.stop_run(id);
                }
            }
            for id in &ids {
                for _ in 0..60 {
                    if !app.load(id).is_ok_and(|f| f.last_run.is_some_and(|r| r.running) || f.checks.is_some_and(|c| c.running)) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                if let Err(e) = app.remove_worktree(id) {
                    eprintln!("threadline: could not clean up {id}: {e}");
                }
            }
        });
    }

    /// After an attempt's build, its checks run by themselves when the repository has a checks command.
    pub(crate) fn after_attempt(&self, id: &FeatureId) {
        let Ok(f) = self.load(id) else { return };
        let Some(parent) = f.parent.as_ref() else { return };
        let Ok(events) = self.thread(parent) else { return };
        if !attempts::open_group(&events).is_some_and(|g| g.has(id)) || f.checks.as_ref().is_some_and(|c| c.running) {
            return;
        }
        if let Ok(Some(command)) = self.suggest_checks(id)
            && let Err(e) = self.run_checks(id, &command)
        {
            eprintln!("threadline: could not run checks for {id}: {e}");
        }
    }

    /// The model a waiting attempt was asked to use.
    pub(crate) fn attempt_model(&self, lead: &FeatureId, id: &FeatureId) -> Option<ModelChoice> {
        model(attempts::model_of(&self.thread(lead).ok()?, id).as_deref())
    }

    /// Attempts and the agents comparing them, which the workers view shows on their own.
    pub(crate) fn attempt_ids(&self, lead: &FeatureId) -> AppResult<Vec<FeatureId>> {
        Ok(attempts::groups(&self.thread(lead)?).into_iter().flat_map(|g| g.attempts.into_iter().map(|a| a.feature).chain(g.reviewer)).collect())
    }
}

/// The lead's spec without its title line, as the task every attempt gets.
fn spec_task(lead: &FeatureView) -> String {
    let spec = lead.spec.trim();
    let task = match spec.split_once('\n') {
        Some((first, rest)) if first.trim() == lead.title.trim() => rest.trim(),
        _ => spec,
    };
    if task.is_empty() { lead.title.clone() } else { task.to_string() }
}
