use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;
use tl_core::orchestration::{log, worker_view, WorkState, WorkerView, WorkersView, DropReason, MAX_WORKER_DEPTH};
use tl_core::{t, EventKind, FeatureId, FeatureView, RunId};

/// How agent runs reach the `threadline` command: what goes into their environment and where its guide is.
#[derive(Clone, Debug, Default)]
pub struct CliSetup {
    pub env: Vec<(String, String)>,
    pub guide: Option<String>,
}

/// A part of a feature's work, handed to another agent in its own feature folder.
#[derive(Clone, Debug, Default)]
pub struct WorkerRequest {
    pub title: Option<String>,
    pub task: String,
    pub agent: Option<String>,
    /// The branch or commit to start from; the lead's branch when left out.
    pub from: Option<String>,
    /// Features that must be done before this worker starts.
    pub after: Vec<FeatureId>,
}

pub(crate) struct PendingAsk {
    token: u64,
    answer: mpsc::Sender<String>,
}

/// Rule that lets Claude Code call the command line without asking, even when other commands need approval.
const CLI_RULE: &str = "Bash(threadline:*)";

impl App {
    pub fn set_cli(&self, cli: CliSetup) {
        if let Ok(mut slot) = self.inner.cli.lock() {
            *slot = Some(cli);
        }
    }

    pub(crate) fn agent_env(&self, id: &FeatureId) -> Vec<(String, String)> {
        let Some(cli) = self.inner.cli.lock().ok().and_then(|c| c.clone()) else { return Vec::new() };
        let mut env = cli.env;
        env.push(("THREADLINE_FEATURE".into(), id.to_string()));
        env.push(("THREADLINE_REPO".into(), self.inner.repo.to_string_lossy().into_owned()));
        env
    }

    pub(crate) fn cli_rules(&self, read_only: bool) -> Vec<String> {
        let ready = self.inner.cli.lock().ok().is_some_and(|c| c.as_ref().is_some_and(|c| c.guide.is_some()));
        if ready && !read_only { vec![CLI_RULE.to_string()] } else { Vec::new() }
    }

    /// One line at the start of a new agent session saying the command line is there and where its guide is.
    pub(crate) fn cli_note(&self, id: &FeatureId) -> Option<String> {
        let guide = self.inner.cli.lock().ok()?.as_ref()?.guide.clone()?;
        Some(format!(
            "Threadline's `threadline` command is on your PATH; you work on {id}. Before you split work into worker features, wait on or answer them, or ask for a decision, run `threadline guide` (the same text is in {guide})."
        ))
    }

    pub fn start_worker(&self, parent: &FeatureId, req: WorkerRequest) -> AppResult<FeatureView> {
        let lead = self.load(parent)?;
        let task = req.task.trim();
        if task.is_empty() {
            return Err(AppError::Rejected(t!("Say what the worker should do.", "워커가 할 일을 적어 주세요.")));
        }
        if self.depth(&lead)? >= MAX_WORKER_DEPTH {
            return Err(AppError::Rejected(t!(
                "{parent} is already {MAX_WORKER_DEPTH} levels down. Start this worker from a feature higher up.",
                "{parent}은 이미 {MAX_WORKER_DEPTH}단계 아래 워커예요. 더 위 기능에서 시작해 주세요."
            )));
        }
        for dep in &req.after {
            if dep == parent {
                return Err(AppError::Rejected(t!("A worker can’t wait for its own lead.", "워커는 자기 리드를 기다릴 수 없어요.")));
            }
            self.load(dep)?;
        }
        let driver = self.agent_driver(req.agent.as_deref())?;
        if !driver.detect().installed {
            return Err(AppError::Rejected(t!("{agent} isn’t installed on this Mac.", "이 Mac에 {agent}가 설치돼 있지 않아요.", agent = driver.label())));
        }
        let from = match req.from.as_deref() {
            Some(from) => self.branch_from(Some(from))?,
            None => match lead.last_run.as_ref() {
                Some(run) => self.branch_from(Some(&run.branch))?,
                None => None,
            },
        };
        let description = match req.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(title) => format!("{title}\n\n{task}"),
            None => task.to_string(),
        };
        let worker = self.create_feature(&description)?;
        self.record(&worker.id, EventKind::WorkerOf { parent: parent.clone() })?;
        self.start_from(&worker.id, from)?;
        self.approve_spec(&worker.id)?;
        self.record(parent, EventKind::WorkerStarted { worker: worker.id.clone(), agent: driver.id().into(), task: description })?;
        if req.after.is_empty() && self.agents_working() < self.parallel_agents() {
            let brief = worker_brief(&lead);
            return self.send_message(&worker.id, &brief, SendOptions { agent: Some(driver.id().into()), ..SendOptions::default() });
        }
        self.record(&worker.id, EventKind::WorkerWaiting { after: req.after.clone(), agent: driver.id().into() })?;
        self.start_ready_workers();
        self.load(&worker.id)
    }

    fn depth(&self, feature: &FeatureView) -> AppResult<u32> {
        let mut depth = 0;
        let mut up = feature.parent.clone();
        while let Some(p) = up {
            depth += 1;
            if depth > MAX_WORKER_DEPTH {
                break;
            }
            up = self.load(&p)?.parent;
        }
        Ok(depth)
    }

    /// Sets how many agents may work at once here before further workers wait; at least one.
    pub fn set_parallel_agents(&self, n: usize) {
        self.inner.parallel.store(n.max(1), Ordering::SeqCst);
        self.start_ready_workers();
    }

    pub fn parallel_agents(&self) -> usize {
        self.inner.parallel.load(Ordering::SeqCst)
    }

    fn agents_working(&self) -> usize {
        self.inner.runs.lock().map(|r| r.len()).unwrap_or(0)
    }

    /// Starts every waiting worker whose features are done, while agent slots are free, and drops those waiting on a failed one.
    pub fn start_ready_workers(&self) {
        self.inner.reschedule.store(true, Ordering::SeqCst);
        let Ok(_one) = self.inner.scheduling.try_lock() else { return };
        while self.inner.reschedule.swap(false, Ordering::SeqCst) {
            if let Err(e) = self.schedule_once() {
                eprintln!("threadline: could not start waiting workers: {e}");
            }
        }
    }

    fn schedule_once(&self) -> AppResult<()> {
        let mut waiting: Vec<FeatureView> = Vec::new();
        for id in self.inner.ports.store.feature_ids()? {
            let f = self.load(&id)?;
            if f.waiting_for.is_some() && !f.last_run.as_ref().is_some_and(|r| r.running) {
                waiting.push(f);
            }
        }
        waiting.sort_by_key(|f| f.id.number());
        for f in waiting {
            let after = f.waiting_for.clone().unwrap_or_default();
            let mut ready = true;
            let mut dropped = None;
            for dep in &after {
                match self.load(dep).map(|d| WorkState::of(&d)) {
                    Ok(WorkState::Done) => {}
                    Ok(WorkState::Failed) => dropped = Some(DropReason::DependencyFailed { feature: dep.clone() }),
                    Ok(_) => ready = false,
                    Err(_) => dropped = Some(DropReason::DependencyGone { feature: dep.clone() }),
                }
            }
            if let Some(reason) = dropped {
                self.record(&f.id, EventKind::WorkerWaitEnded { reason })?;
                continue;
            }
            if !ready || self.agents_working() >= self.parallel_agents() {
                continue;
            }
            let Some(lead) = f.parent.as_ref().map(|p| self.load(p)).transpose()? else { continue };
            let options = SendOptions { agent: f.waiting_agent.clone(), ..SendOptions::default() };
            if let Err(e) = self.send_message(&f.id, &worker_brief(&lead), options) {
                self.record(&f.id, EventKind::WorkerWaitEnded { reason: DropReason::StartFailed { message: e.to_string() } })?;
            }
        }
        Ok(())
    }

    /// The lead and every worker under it, nested ones right after their own lead.
    fn subtree(&self, id: &FeatureId, depth: u32, out: &mut Vec<(FeatureId, u32)>) -> AppResult<()> {
        let f = self.load(id)?;
        for w in &f.workers {
            if out.iter().any(|(seen, _)| seen == w) {
                continue;
            }
            out.push((w.clone(), depth));
            if depth < MAX_WORKER_DEPTH {
                self.subtree(w, depth + 1, out)?;
            }
        }
        Ok(())
    }

    pub fn workers(&self, id: &FeatureId) -> AppResult<WorkersView> {
        let lead = self.load(id)?;
        let lead_events = self.thread(id)?;
        let mut tree = Vec::new();
        self.subtree(id, 1, &mut tree)?;
        let mut workers = Vec::new();
        let mut threads = Vec::new();
        for (wid, depth) in tree {
            let events = self.thread(&wid)?;
            if let Some(view) = FeatureView::project(&wid, &events) {
                workers.push(WorkerView { depth, ..worker_view(&view, &events) });
                threads.push((wid, events));
            }
        }
        Ok(WorkersView { lead: worker_view(&lead, &lead_events), log: log(&lead_events, &threads), workers })
    }

    /// Records the question and waits for its answer; `None` when none came in time.
    pub fn ask(&self, id: &FeatureId, question: &str, timeout: Duration) -> AppResult<Option<String>> {
        let question = question.trim();
        if question.is_empty() {
            return Err(AppError::Rejected(t!("Write the question first.", "먼저 질문을 적어 주세요.")));
        }
        let feature = self.load(id)?;
        let run_id = feature.last_run.as_ref().map(|r| r.run_id.clone()).unwrap_or_else(|| RunId::new(id, 0));
        let (tx, rx) = mpsc::channel();
        let token = self.inner.ask_tokens.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut asks) = self.inner.asks.lock() {
            asks.insert(id.clone(), PendingAsk { token, answer: tx });
        }
        self.record(id, EventKind::AgentAsked { run_id, question: question.into() })?;
        match rx.recv_timeout(timeout) {
            Ok(answer) => Ok(Some(answer)),
            Err(_) => {
                if let Ok(mut asks) = self.inner.asks.lock()
                    && asks.get(id).is_some_and(|a| a.token == token)
                {
                    asks.remove(id);
                }
                Ok(None)
            }
        }
    }

    /// Answers what the feature's agent asked: straight back to an agent that is waiting on `threadline ask`, otherwise as its next message.
    pub fn reply(&self, id: &FeatureId, answer: &str) -> AppResult<FeatureView> {
        let answer = answer.trim();
        if answer.is_empty() {
            return Err(AppError::Rejected(t!("Write the answer first.", "먼저 답을 적어 주세요.")));
        }
        let waiting = self.inner.asks.lock().ok().and_then(|mut a| a.remove(id));
        if let Some(pending) = waiting
            && pending.answer.send(answer.to_string()).is_ok()
        {
            self.record(id, EventKind::AskAnswered { answer: answer.into() })?;
            return self.load(id);
        }
        let feature = self.load(id)?;
        if feature.last_run.is_none() && feature.asked.is_some() {
            self.record(id, EventKind::AskAnswered { answer: answer.into() })?;
            return self.load(id);
        }
        let agent = feature.last_run.as_ref().map(|r| r.agent.clone());
        self.send_message(id, answer, SendOptions { agent, ..SendOptions::default() })
    }

    pub fn lead_note(&self, id: &FeatureId, text: &str) -> AppResult<()> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::Rejected(t!("Write the note first.", "먼저 메모를 적어 주세요.")));
        }
        self.record(id, EventKind::LeadNote { text: text.into() })?;
        Ok(())
    }

    /// Stops the feature's agent and every worker's under it, and calls off workers still waiting; returns how many were working.
    pub fn stop_all(&self, id: &FeatureId) -> AppResult<usize> {
        let mut tree = vec![(id.clone(), 0)];
        self.subtree(id, 1, &mut tree)?;
        let mut stopped = 0;
        for (fid, _) in &tree {
            if let Ok(mut asks) = self.inner.asks.lock() {
                asks.remove(fid);
            }
            let f = self.load(fid)?;
            if f.waiting_for.is_some() && !f.last_run.as_ref().is_some_and(|r| r.running) {
                self.record(fid, EventKind::WorkerWaitEnded { reason: DropReason::Stopped })?;
            }
            if f.last_run.is_some_and(|r| r.running) {
                self.stop_run(fid)?;
                stopped += 1;
            }
        }
        Ok(stopped)
    }
}

fn worker_brief(lead: &FeatureView) -> String {
    format!(
        "You are a worker for {id} ({title}). Do the task in the spec above, in this folder only.\n\
         If you need a decision you can't make from the task, run `threadline ask \"<question>\"`; it waits for the answer.\n\
         When you're done, reply with a short summary: what you changed and how you checked it.",
        id = lead.id,
        title = lead.title,
    )
}
