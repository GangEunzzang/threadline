mod prompt;

use crate::{App, AppError, AppResult};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_core::docs::{self, DocChange, DocEntry, DocHit, DocsView, PendingDocChange};
use tl_core::ports::{AgentEvent, RunRequest};
use tl_core::{t, Event, EventKind, FeatureId, FeatureView, RunId, RunPurpose};

const NOTE: usize = 400;

fn short(text: &str) -> String {
    let text = tl_core::spec::without_blocks(text);
    let text = text.trim();
    if text.chars().count() <= NOTE {
        return text.to_string();
    }
    format!("{}…", text.chars().take(NOTE).collect::<String>().trim_end())
}

fn title(events: &[Event]) -> String {
    events
        .iter()
        .find_map(|e| match &e.kind {
            EventKind::FeatureCreated { title, .. } => Some(title.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

impl App {
    pub(crate) fn drafting(&self, id: &FeatureId) -> bool {
        self.inner.doc_drafts.lock().is_ok_and(|d| d.contains_key(id))
    }

    fn all_threads(&self) -> AppResult<Vec<(FeatureId, String, Vec<Event>)>> {
        let store = &self.inner.ports.store;
        let mut out = Vec::new();
        for id in store.feature_ids()? {
            let events = store.events(&id)?;
            out.push((id, title(&events), events));
        }
        Ok(out)
    }

    pub fn docs_view(&self) -> AppResult<DocsView> {
        let docs = self.inner.ports.docs.list(self.repo(), &self.scan_scope());
        let threads = self.all_threads()?;
        let (pending, drafts) = docs::project(&threads, &|id| self.drafting(id));
        let sources = docs::sources(&threads);
        Ok(DocsView { docs, pending, drafts, sources })
    }

    pub fn read_doc(&self, path: &str) -> AppResult<String> {
        self.inner.ports.docs.read(self.repo(), path)?.ok_or_else(|| AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요.")))
    }

    pub fn doc_image(&self, path: &str) -> AppResult<String> {
        Ok(self.inner.ports.docs.image(self.repo(), path)?)
    }

    pub fn search_docs(&self, query: &str) -> AppResult<Vec<DocHit>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let ports = &self.inner.ports;
        let list: Vec<(DocEntry, String)> = ports
            .docs
            .list(self.repo(), &self.scan_scope())
            .into_iter()
            .filter_map(|d| ports.docs.read(self.repo(), &d.path).ok().flatten().map(|text| (d, text)))
            .collect();
        Ok(docs::search(&list, query))
    }

    /// Starts a doc draft for a shipped feature, unless it already had one for this code or is a docs update itself.
    pub(crate) fn draft_docs_after_ship(&self, id: &FeatureId) {
        if !self.repo_config().ok().flatten().is_some_and(|c| c.docs_drafts) {
            return;
        }
        let Ok(events) = self.inner.ports.store.events(id) else { return };
        if !docs::wants_draft(&events) || self.drafting(id) {
            return;
        }
        let Ok(feature) = self.load(id) else { return };
        if let Err(e) = self.start_doc_draft(id, &feature)
            && !matches!(e, AppError::Rejected(ref m) if m == &no_docs())
        {
            let _ = self.record(id, EventKind::DocsDrafted { ok: false, changes: Vec::new(), note: Some(e.to_string()), duration_ms: 0, cost_usd: None });
        }
    }

    pub fn draft_docs(&self, id: &FeatureId) -> AppResult<DocsView> {
        let feature = self.load(id)?;
        let events = self.inner.ports.store.events(id)?;
        if docs::applied_for(&events).is_some() {
            return Err(AppError::Rejected(t!("This feature is itself a docs update.", "이 기능은 문서 수정 자체예요.")));
        }
        if feature.shipped.is_none() {
            return Err(AppError::Rejected(t!("Ship the feature first. Doc changes are drafted from shipped code.", "먼저 기능을 출시해 주세요. 문서 변경은 출시된 코드로 만들어요.")));
        }
        if self.drafting(id) {
            return Err(AppError::Rejected(t!("Doc changes for {id} are already being drafted.", "{id}의 문서 변경을 이미 만들고 있어요.")));
        }
        self.start_doc_draft(id, &feature)?;
        self.docs_view()
    }

    pub fn stop_doc_draft(&self, id: &FeatureId) -> AppResult<DocsView> {
        if let Some(Some(handle)) = self.inner.doc_drafts.lock().ok().and_then(|mut d| d.remove(id)) {
            handle.cancel();
        }
        self.docs_view()
    }

    fn start_doc_draft(&self, id: &FeatureId, feature: &FeatureView) -> AppResult<()> {
        if feature.last_run.is_none() {
            return Err(AppError::Rejected(t!("{id} has no feature folder to read.", "{id}에는 읽을 기능 폴더가 없어요.")));
        }
        let ports = &self.inner.ports;
        let (_, worktree, _, _) = self.ensure_worktree_for(id, feature)?;
        // Drafts start from the main checkout's docs: that is where an accepted change lands.
        let root = self.repo().to_path_buf();
        let scope = self.scan_scope();
        let list = ports.docs.list(&root, &scope);
        if list.is_empty() {
            return Err(AppError::Rejected(no_docs()));
        }
        let driver = self.agent_driver(None)?;
        let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
        let summary = self.pr_draft(id).map(|d| d.body).unwrap_or_default();
        let mut text = prompt::draft(feature, &summary, &list);
        if tl_core::i18n::korean() {
            text.push_str("\n\n(Write each reason and your reply in Korean. Write doc text in the language the doc already uses. Keep the JSON keys in English.)");
        }
        if let Ok(mut d) = self.inner.doc_drafts.lock() {
            d.insert(id.clone(), None);
        }
        self.record(id, EventKind::DocsDraftStarted { agent: driver.id().into() })?;

        let app = self.clone();
        let feature_id = id.clone();
        let said = Arc::new(Mutex::new(String::new()));
        let sink = Arc::new(move |ev: AgentEvent| match ev {
            AgentEvent::Text(text) => {
                if let Ok(mut s) = said.lock() {
                    s.push_str(&text);
                    s.push('\n');
                }
            }
            AgentEvent::Finished { ok, summary, duration_ms, cost_usd } => {
                let still = app.inner.doc_drafts.lock().ok().and_then(|mut d| d.remove(&feature_id)).is_some();
                if !still {
                    return;
                }
                let reply = summary.unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                let kind = match app.collect_doc_changes(&root, &scope, ok, &reply) {
                    EventKind::DocsDrafted { ok, changes, note, .. } => EventKind::DocsDrafted { ok, changes, note, duration_ms, cost_usd },
                    other => other,
                };
                let _ = app.record(&feature_id, kind);
            }
            _ => {}
        });
        let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
        let request = RunRequest { env: self.repo_agent_env(std::path::Path::new(&worktree)).unwrap_or_default(), cwd: worktree.clone().into(), prompt: text, resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
        match driver.start(request, sink) {
            Ok(handle) => {
                if let Ok(mut d) = self.inner.doc_drafts.lock()
                    && let Some(slot) = d.get_mut(id)
                {
                    *slot = Some(handle);
                }
                Ok(())
            }
            Err(e) => {
                if let Ok(mut d) = self.inner.doc_drafts.lock() {
                    d.remove(id);
                }
                self.record(id, EventKind::DocsDrafted { ok: false, changes: Vec::new(), note: Some(e.to_string()), duration_ms: 0, cost_usd: None })?;
                Err(e.into())
            }
        }
    }

    fn collect_doc_changes(&self, root: &Path, scope: &tl_core::ScanScope, ok: bool, reply: &str) -> EventKind {
        let Some(proposals) = docs::docs_block(reply) else {
            let note = if ok { t!("The agent didn't return doc changes. {}", "에이전트가 문서 변경을 돌려주지 않았어요. {}", short(reply)) } else { short(reply) };
            return EventKind::DocsDrafted { ok: false, changes: Vec::new(), note: Some(note.trim().to_string()), duration_ms: 0, cost_usd: None };
        };
        let mut changes: Vec<DocChange> = Vec::new();
        for p in proposals.iter().filter(|p| docs::is_doc(&p.path, scope)) {
            if changes.iter().any(|c| c.path == p.path) {
                continue;
            }
            let before = self.inner.ports.docs.read(root, &p.path).ok().flatten();
            if let Some(after) = docs::apply(before.as_deref(), p) {
                changes.push(DocChange { path: p.path.clone(), reason: p.reason.trim().to_string(), before: before.unwrap_or_default(), after });
            }
        }
        let note = (changes.is_empty() && !proposals.is_empty()).then(|| t!("The agent's edits didn't match the current docs.", "에이전트가 고친 내용이 지금 문서와 맞지 않았어요."));
        EventKind::DocsDrafted { ok, changes, note: note.or_else(|| Some(short(reply)).filter(|s| !s.is_empty())), duration_ms: 0, cost_usd: None }
    }

    fn pending_change(&self, source: &FeatureId, path: &str) -> AppResult<PendingDocChange> {
        let threads: Vec<_> = self.all_threads()?.into_iter().filter(|t| t.0 == *source).collect();
        let (pending, _) = docs::project(&threads, &|_| false);
        pending
            .into_iter()
            .find(|p| p.change.path == path)
            .ok_or_else(|| AppError::Rejected(t!("That doc change is gone. It may have been accepted already.", "그 문서 변경은 없어요. 이미 반영했을 수 있어요.")))
    }

    /// The unshipped feature collecting doc edits for `source`, or a new one ready to ship.
    fn docs_feature(&self, source: &FeatureId, source_title: &str) -> AppResult<FeatureId> {
        for (id, _, events) in self.all_threads()? {
            if docs::applied_for(&events).as_ref() == Some(source) && self.load(&id)?.shipped.is_none() {
                return Ok(id);
            }
        }
        let description = format!(
            "Update docs for {source}: {source_title}\n\nDoc changes drafted after {source} shipped, reviewed on the Docs screen.\n\n## Out of scope\n- Code changes\n"
        );
        let feature = self.create_feature(&description)?;
        self.record(&feature.id, EventKind::SpecApproved)?;
        self.record(&feature.id, EventKind::DesignSkipped)?;
        Ok(feature.id)
    }

    /// Writes the change (or the edited text) into a docs feature's folder, ready to ship like any feature.
    pub fn accept_doc_change(&self, source: &FeatureId, path: &str, text: Option<String>) -> AppResult<FeatureView> {
        let pending = self.pending_change(source, path)?;
        let after = text.unwrap_or_else(|| pending.change.after.clone());
        if after.trim().is_empty() {
            return Err(AppError::Rejected(t!("The doc can't be empty.", "문서가 비어 있으면 안 돼요.")));
        }
        let target = self.docs_feature(source, &pending.feature_title)?;
        let feature = self.load(&target)?;
        if feature.last_run.as_ref().is_some_and(|r| r.running) {
            return Err(AppError::Rejected(t!("The agent is working on {target}. Wait for it to finish first.", "에이전트가 {target}에서 작업 중이에요. 끝날 때까지 기다려 주세요.")));
        }
        let ports = &self.inner.ports;
        let (branch, worktree, base, _) = self.ensure_worktree_for(&target, &feature)?;
        let root = Path::new(&worktree);
        let current = ports.docs.read(root, path)?;
        let unchanged = match current.as_deref() {
            None => pending.change.before.is_empty(),
            Some(c) => c == pending.change.before || c == after,
        };
        if !unchanged {
            return Err(AppError::Rejected(t!(
                "{path} changed since this was drafted. Draft again to start from the current text.",
                "{path} 문서가 초안 뒤에 바뀌었어요. 지금 문서로 다시 만들어 주세요."
            )));
        }
        ports.docs.write(root, path, &after)?;
        let applied = self.record(&target, EventKind::DocsApplied { source: source.clone(), path: path.into() })?;
        let run_id = RunId::new(&target, applied.seq);
        self.record(&target, EventKind::RunStarted { run_id: run_id.clone(), agent: "threadline".into(), branch, worktree: worktree.clone(), base: base.clone(), purpose: RunPurpose::Build })?;
        let files = ports.vcs.changed_files(root, &base).unwrap_or_default();
        self.record(&target, EventKind::FilesChanged { run_id: run_id.clone(), files })?;
        let summary = t!("Updated {path} with the doc change drafted after {source}.", "{source} 뒤에 만든 문서 변경으로 {path}를 고쳤어요.");
        self.record(&target, EventKind::RunFinished { run_id, ok: true, summary: Some(summary), duration_ms: 0, cost_usd: None })?;
        self.record(&target, EventKind::QaVerified)?;
        self.record(source, EventKind::DocChangeAccepted { path: path.into(), into: target.clone() })?;
        self.load(&target)
    }

    pub fn dismiss_doc_change(&self, source: &FeatureId, path: &str) -> AppResult<DocsView> {
        let pending = self.pending_change(source, path)?;
        if !pending.dismissed {
            self.record(source, EventKind::DocChangeDismissed { path: path.into() })?;
        }
        self.docs_view()
    }

    pub fn restore_doc_change(&self, source: &FeatureId, path: &str) -> AppResult<DocsView> {
        let pending = self.pending_change(source, path)?;
        if pending.dismissed {
            self.record(source, EventKind::DocChangeRestored { path: path.into() })?;
        }
        self.docs_view()
    }
}

fn no_docs() -> String {
    t!("There are no Markdown docs in this repository yet.", "이 저장소에는 아직 마크다운 문서가 없어요.")
}
