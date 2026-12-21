use crate::{App, AppError, AppResult};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tl_core::capture::{self, Backfill, CaptureCall, CaptureSettings, CaptureView, Inputs, LiveSession, Native, OutsideSession, SessionPrompt, ThreadDetail, WorkThread};
use tl_core::feature::title_from_description;
use tl_core::session::{session_ids, SessionPoint, TurnRole};
use tl_core::term_agent::TermAgentState;
use tl_core::{t, EventKind, FeatureId, FeatureView};

/// Told when what was collected for the repository changed.
pub type CaptureListener = Arc<dyn Fn() + Send + Sync>;

/// History and pull requests are read again when the last look is older than this.
const STALE_MS: i64 = 5 * 60_000;
/// Saved agent sessions are large and the hooks report new ones as they happen, so the files are read again only now and then.
const TRANSCRIPTS_STALE_MS: i64 = 6 * 3_600_000;
/// A hook call that changes nothing still moves the session's last-heard time this often.
const HEARTBEAT_MS: i64 = 60_000;
const DAY_MS: i64 = 86_400_000;

fn written_file(tool: &str) -> Option<&str> {
    let (name, target) = tool.split_once(' ')?;
    matches!(name, "Edit" | "Write" | "MultiEdit" | "NotebookEdit").then_some(target.trim()).filter(|t| !t.is_empty())
}

/// Everything `threads` needs, owned, so the views borrow from one place.
struct Collected {
    settings: CaptureSettings,
    backfill: Arc<Backfill>,
    sessions: Arc<Vec<OutsideSession>>,
    native: Native,
    adopted: BTreeMap<String, FeatureId>,
    now_ms: i64,
}

impl Collected {
    fn inputs(&self) -> Inputs<'_> {
        Inputs {
            settings: &self.settings,
            history: &self.backfill.history,
            prs: &self.backfill.prs,
            sessions: &self.sessions,
            native: &self.native,
            adopted: &self.adopted,
            issue_link: self.backfill.issue_link.as_deref(),
            pr_link: self.backfill.pr_link.as_deref(),
            now_ms: self.now_ms,
        }
    }
}

impl App {
    pub fn on_capture(&self, listener: CaptureListener) {
        if let Ok(mut l) = self.inner.capture_listener.lock() {
            *l = Some(listener);
        }
    }

    fn capture_changed(&self) {
        let listener = self.inner.capture_listener.lock().ok().and_then(|l| l.clone());
        if let Some(l) = listener {
            l();
        }
    }

    pub fn capture_settings(&self) -> CaptureSettings {
        self.inner.ports.capture.settings(self.repo())
    }

    /// `agents` says, per agent CLI, whether its hooks reach Threadline from outside its terminals.
    pub fn capture_view(&self, agents: Vec<capture::CaptureAgent>) -> CaptureView {
        let store = &self.inner.ports.capture;
        let backfill = store.backfill(self.repo());
        CaptureView {
            settings: store.settings(self.repo()),
            stored: store.stored(self.repo()),
            agents,
            collecting: self.inner.collecting.load(Ordering::Relaxed),
            collected_ms: backfill.as_ref().map(|b| b.at_ms),
            commits: backfill.as_ref().map_or(0, |b| b.history.commits.len() as u32),
            prs: backfill.as_ref().map_or(0, |b| capture::pull_requests(&b.history, &b.prs) as u32),
            pr_note: backfill.as_ref().and_then(|b| b.pr_note.clone()),
            transcripts: backfill.as_ref().map_or(0, |b| b.transcripts),
        }
    }

    /// Saves the choice. Turning it on, or changing how far back to read, starts collecting.
    pub fn set_capture(&self, settings: CaptureSettings) -> AppResult<()> {
        let settings = settings.cleaned().map_err(|e| AppError::Rejected(t!("That issue pattern isn't a regular expression: {e}", "이슈 패턴이 정규식이 아니에요: {e}")))?;
        let before = self.capture_settings();
        let settings = CaptureSettings { since_ms: before.since_ms, ..settings };
        self.inner.ports.capture.save_settings(self.repo(), &settings)?;
        if settings.on && (!before.on || before.backfill_days != settings.backfill_days) {
            self.collect(true);
        }
        self.capture_changed();
        Ok(())
    }

    /// Deletes what was collected. Sessions the agents saved before now aren't read again; history and pull requests are.
    pub fn forget_capture(&self) -> AppResult<()> {
        let store = &self.inner.ports.capture;
        store.forget(self.repo())?;
        store.save_settings(self.repo(), &CaptureSettings { since_ms: self.inner.ports.clock.now_ms(), ..store.settings(self.repo()) })?;
        self.capture_changed();
        Ok(())
    }

    /// One hook call from an agent session outside Threadline. Ignored unless the repository is collected.
    pub fn capture_report(&self, call: &CaptureCall) -> AppResult<()> {
        let store = &self.inner.ports.capture;
        if !store.settings(self.repo()).on {
            return Ok(());
        }
        let redactor = &self.inner.ports.redactor;
        let mut call = call.clone();
        call.hook.prompt = call.hook.prompt.as_deref().map(|p| redactor.mask(p));
        call.hook.message = call.hook.message.as_deref().map(|m| redactor.mask(m));
        let known = store.sessions(self.repo()).iter().find(|s| s.id == call.session && s.agent == call.agent).cloned();
        let fresh = known.is_none();
        let mut session = known.unwrap_or_else(|| OutsideSession::start(&call));
        let before = session.clone();
        session.apply(&call);
        let same = |a: &OutsideSession, b: &OutsideSession| a.state == b.state && a.detail == b.detail && a.prompts.len() == b.prompts.len() && a.files.len() == b.files.len() && a.ended_ms == b.ended_ms && a.branch == b.branch;
        let told = !fresh && same(&before, &session);
        if told && session.updated_ms - before.updated_ms < HEARTBEAT_MS {
            return Ok(());
        }
        store.save_session(self.repo(), &session)?;
        if !told {
            self.capture_changed();
        }
        Ok(())
    }

    /// Reads history, pull requests and saved sessions again when the last look is old; `force` reads now.
    pub fn collect(&self, force: bool) {
        let settings = self.capture_settings();
        if !settings.on {
            return;
        }
        let now = self.inner.ports.clock.now_ms();
        let last = self.inner.ports.capture.backfill(self.repo());
        if !force && last.as_ref().is_some_and(|b| now - b.at_ms < STALE_MS && b.days == settings.backfill_days) {
            return;
        }
        if self.inner.collecting.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = self.clone();
        std::thread::spawn(move || {
            let read_sessions = force || last.as_ref().is_none_or(|b| now - b.transcripts_at_ms >= TRANSCRIPTS_STALE_MS);
            app.collect_now(&settings, last.as_deref(), read_sessions);
            app.inner.collecting.store(false, Ordering::SeqCst);
            app.capture_changed();
        });
        self.capture_changed();
    }

    fn collect_now(&self, settings: &CaptureSettings, last: Option<&Backfill>, read_sessions: bool) {
        let ports = &self.inner.ports;
        let repo = self.repo();
        let now = ports.clock.now_ms();
        let history = ports.vcs.history(repo, settings.backfill_days).unwrap_or_default();
        let (prs, pr_note) = if !ports.vcs.has_remote(repo) {
            (Vec::new(), Some(t!("This repository has no origin remote, so pull requests come from merge commits.", "origin 원격이 없어 PR은 병합 커밋에서 읽어요.")))
        } else {
            match ports.prs.recent(repo, settings.backfill_days) {
                Ok(list) => (list, None),
                Err(e) => (last.map(|b| b.prs.clone()).unwrap_or_default(), Some(e.to_string())),
            }
        };
        let keys = settings.keys();
        let sample = history.commits.iter().find_map(|c| keys.first(&c.subject)).or_else(|| prs.iter().find_map(|p| keys.first(&p.title).or_else(|| keys.first(&p.branch))));
        let issue_link = sample.as_deref().and_then(|k| ports.issues.link(repo, k)).or_else(|| last.and_then(|b| b.issue_link.clone()));
        let mut backfill = Backfill {
            at_ms: now,
            days: settings.backfill_days,
            history,
            prs,
            pr_note,
            issue_link,
            pr_link: ports.prs.link(repo),
            transcripts_at_ms: last.map_or(0, |b| b.transcripts_at_ms),
            transcripts: last.map_or(0, |b| b.transcripts),
        };
        if read_sessions {
            backfill.transcripts = self.read_saved_sessions((now - i64::from(settings.backfill_days) * DAY_MS).max(settings.since_ms));
            backfill.transcripts_at_ms = now;
        }
        let _ = ports.capture.save_backfill(repo, &backfill);
    }

    /// Sessions the agents saved on disk for this repository and its worktrees, read without changing them.
    fn read_saved_sessions(&self, since_ms: i64) -> u32 {
        let ports = &self.inner.ports;
        let repo = self.repo();
        let mut roots = ports.vcs.checkout_paths(repo).unwrap_or_default();
        let here = repo.to_string_lossy().into_owned();
        if !roots.contains(&here) {
            roots.insert(0, here);
        }
        let feature_folders = repo.join(".threadline");
        let known = ports.capture.sessions(repo);
        let native = self.native_work();
        let mut found = 0;
        for driver in ports.agents.all() {
            let mut seen = std::collections::HashSet::new();
            for root in roots.iter().filter(|r| !Path::new(r).starts_with(&feature_folders)) {
                for summary in driver.sessions(Path::new(root), "") {
                    if summary.updated_ms < since_ms || !seen.insert(summary.id.clone()) || native.sessions.contains(&summary.id) || Path::new(&summary.cwd).starts_with(&feature_folders) {
                        continue;
                    }
                    found += 1;
                    let old = known.iter().find(|s| s.id == summary.id && s.agent == summary.agent);
                    if old.is_some_and(|s| !s.backfilled || s.updated_ms >= summary.updated_ms) {
                        continue;
                    }
                    let Some(transcript) = driver.transcript(&summary.id) else { continue };
                    let worktree = roots.iter().filter(|r| Path::new(&summary.cwd).starts_with(r)).max_by_key(|r| r.len()).cloned().unwrap_or_else(|| root.clone());
                    let prompts: Vec<SessionPrompt> = transcript.turns.iter().filter(|turn| turn.role == TurnRole::User).filter_map(|turn| capture::prompt(&turn.text, None)).collect();
                    let mut files: Vec<String> = Vec::new();
                    for file in transcript.turns.iter().filter(|turn| turn.role == TurnRole::Tool).filter_map(|turn| written_file(&turn.text)) {
                        let rel = file.strip_prefix(&worktree).map(|r| r.trim_start_matches('/')).unwrap_or(file).to_string();
                        if !files.contains(&rel) && files.len() < 400 {
                            files.push(rel);
                        }
                    }
                    let session = OutsideSession {
                        id: summary.id.clone(),
                        agent: summary.agent.clone(),
                        cwd: summary.cwd.clone(),
                        worktree,
                        branch: summary.branch.clone(),
                        started_ms: summary.started_ms,
                        updated_ms: summary.updated_ms,
                        ended_ms: Some(summary.updated_ms),
                        state: TermAgentState::Done,
                        detail: None,
                        prompts,
                        files,
                        backfilled: true,
                    };
                    let _ = ports.capture.save_session(repo, &session);
                }
            }
        }
        found
    }

    /// Branches, pull requests and sessions of Threadline's own features: they are already on the list.
    fn native_work(&self) -> Native {
        let store = &self.inner.ports.store;
        let mut native = Native::default();
        for id in store.feature_ids().unwrap_or_default() {
            let Ok(events) = store.events(&id) else { continue };
            native.sessions.extend(session_ids(&events).into_iter().filter(|(_, here)| *here).map(|(s, _)| s));
            let Some(view) = FeatureView::project(&id, &events) else { continue };
            if view.adopted_thread.is_some() {
                continue;
            }
            native.branches.extend(view.last_run.iter().map(|r| r.branch.clone()));
            native.branches.extend(view.linked.iter().map(|l| l.branch.clone()));
            let number: Option<u64> = view.shipped.as_ref().and_then(|s| s.url.as_deref()).and_then(|u| u.trim_end_matches('/').rsplit('/').next()?.parse().ok());
            native.prs.extend(number);
        }
        native
    }

    fn collected(&self) -> Collected {
        let store = &self.inner.ports.capture;
        Collected {
            settings: store.settings(self.repo()),
            backfill: store.backfill(self.repo()).unwrap_or_default(),
            sessions: store.sessions(self.repo()),
            native: self.native_work(),
            adopted: store.adopted(self.repo()),
            now_ms: self.inner.ports.clock.now_ms(),
        }
    }

    /// Threads of work collected outside Threadline; empty while the repository isn't collected.
    pub fn work_threads(&self) -> Vec<WorkThread> {
        if !self.capture_settings().on {
            return Vec::new();
        }
        self.collect(false);
        capture::threads(&self.collected().inputs())
    }

    pub fn work_thread(&self, id: &str) -> AppResult<ThreadDetail> {
        capture::thread(&self.collected().inputs(), id).ok_or_else(|| AppError::Rejected(t!("There is no collected thread {id}.", "수집된 스레드 {id}가 없어요.")))
    }

    /// Threads for an issue key, a pull request number or address, or text in a title or branch.
    pub fn find_threads(&self, query: &str) -> Vec<WorkThread> {
        let settings = self.capture_settings();
        if !settings.on {
            return Vec::new();
        }
        let want = capture::wanted(query, &settings.keys());
        capture::find(capture::threads(&self.collected().inputs()), &want)
    }

    /// Outside sessions working or waiting right now.
    pub fn live_sessions(&self) -> Vec<LiveSession> {
        if !self.capture_settings().on {
            return Vec::new();
        }
        let now = self.inner.ports.clock.now_ms();
        if self.inner.ports.capture.sessions(self.repo()).iter().all(|s| s.live(now).is_none()) {
            return Vec::new();
        }
        capture::live(&self.collected().inputs(), &self.repo().to_string_lossy())
    }

    /// Makes a Threadline feature out of a collected thread: it starts from the thread's branch and newest session, and the thread keeps its history.
    pub fn adopt_thread(&self, id: &str) -> AppResult<FeatureView> {
        let store = &self.inner.ports.capture;
        let mut adopted = store.adopted(self.repo());
        if let Some(f) = adopted.get(id)
            && let Ok(view) = self.load(f)
        {
            return Ok(view);
        }
        let detail = self.work_thread(id)?;
        let thread = &detail.thread;
        let f = self.next_feature_id()?;
        let brief = capture::adoption_brief(&detail);
        self.record(&f, EventKind::FeatureCreated { title: title_from_description(&brief), description: tl_core::spec::template(&brief) })?;
        self.record(&f, EventKind::ThreadAdopted { thread: id.to_string(), title: thread.title.clone(), issue_key: thread.issue_key.clone() })?;
        let open_branch = thread.branches.iter().rev().find(|b| self.inner.ports.vcs.resolve(self.repo(), b).is_ok() && !thread.prs.iter().any(|p| p.branch == **b && p.state == capture::PrState::Merged));
        if let Some(branch) = open_branch {
            self.record(&f, EventKind::BranchFromChosen { from: branch.clone() })?;
        }
        let resumable = thread.sessions.iter().find(|s| self.inner.ports.agents.all().iter().any(|d| d.id() == s.agent && d.can_resume() && d.resumes(&s.id)));
        if let Some(s) = resumable {
            let session = SessionPoint { agent: s.agent.clone(), id: s.id.clone(), at: None, fork: true };
            self.record(&f, EventKind::SessionAdopted { session: Box::new(session), title: s.title.clone(), turns: s.prompts })?;
        }
        adopted.insert(id.to_string(), f.clone());
        store.save_adopted(self.repo(), &adopted)?;
        self.capture_changed();
        self.load(&f)
    }
}
