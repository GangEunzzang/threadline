mod prompt;

use crate::{App, AppError, AppResult};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_core::doc_index::{self, DocIndex, DocKind, DocsHealth, Placed};
use tl_core::docs::{self, DocChange, DocEntry, DocHit, DocsView, PendingDocChange};
use tl_core::search::{HitKind, Item, SearchHit};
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
        let built = self.doc_index()?;
        let threads = self.all_threads()?;
        let (pending, drafts) = docs::project(&threads, &|id| self.drafting(id));
        let sources = docs::sources(&threads);
        Ok(DocsView { docs: built.docs, pending, drafts, sources, health: built.health, site: built.site })
    }

    /// Every doc with its text, as listed now.
    fn doc_texts(&self) -> Vec<(DocEntry, String)> {
        let ports = &self.inner.ports;
        ports.docs.list(self.repo(), &self.scan_scope()).into_iter().filter_map(|d| ports.docs.read(self.repo(), &d.path).ok().flatten().map(|text| (d, text))).collect()
    }

    fn doc_index(&self) -> AppResult<Built> {
        let ports = &self.inner.ports;
        let root = self.repo();
        let texts = self.doc_texts();
        let titles: Vec<(String, String)> = texts.iter().map(|(d, _)| (d.path.clone(), d.title.clone())).collect();
        let map = ports.maps.read(root).ok().flatten().unwrap_or_default();
        let files = ports.files.index(root).unwrap_or_default();
        let (history, dirty) = ports.docs.history(root);
        let saved = ports.docs.load_index(root);
        let filed = self.repo_config().ok().flatten().map(|c| c.filed).unwrap_or_default();
        let features: Vec<(String, Vec<String>)> = self.list_features()?.into_iter().map(|f| (f.id.to_string(), f.files.into_iter().map(|c| c.path).collect())).collect();
        let (docs, health) = doc_index::build(doc_index::Inputs { docs: texts, map: &map, files: &files, history: &history, dirty: &dirty, saved: saved.as_ref(), filed: &filed, features: &features });
        let site = tl_core::doc_nav::site_nav(&ports.docs.site_configs(root), &titles);
        Ok(Built { docs, health, site, saved, head: history.first().map(|c| c.sha.clone()), history })
    }

    /// Writes `threadline/docs.json` with `change` applied to one doc, and moves old filings of docs out of the config.
    fn save_doc_index(&self, path: &str, change: impl FnOnce(&mut doc_index::IndexEntry)) -> AppResult<DocsView> {
        let built = self.doc_index()?;
        if !built.docs.iter().any(|d| d.path == path) {
            return Err(AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요.")));
        }
        let mut index = doc_index::index_of(&built.docs, built.saved.as_ref());
        if let Some(e) = index.docs.iter_mut().find(|e| e.path == path) {
            change(e);
        }
        self.inner.ports.docs.save_index(self.repo(), &index)?;
        if let Some(mut config) = self.repo_config().ok().flatten()
            && config.filed.keys().any(|k| k.starts_with("doc:"))
        {
            config.filed.retain(|k, _| !k.starts_with("doc:"));
            self.inner.ports.config.write(self.repo(), &config)?;
        }
        self.docs_view()
    }

    /// Files a doc under a kind or a map screen by hand.
    pub fn file_doc(&self, path: &str, kind: Option<DocKind>, screen: Option<String>) -> AppResult<DocsView> {
        if let Some(s) = &screen {
            let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
            if !map.areas.iter().any(|a| a.screens.iter().any(|x| &x.id == s)) {
                return Err(AppError::Rejected(t!("{s} isn't a screen on the map.", "{s} 화면이 지도에 없어요.")));
            }
        }
        self.save_doc_index(path, |e| {
            if let Some(k) = kind {
                e.kind = k;
            }
            if let Some(s) = screen
                && !e.screens.contains(&s)
            {
                e.screens.push(s);
            }
            e.placed = Placed::Hand;
        })
    }

    /// Marks a doc as checked against the code at the current commit, so earlier changes no longer make it stale.
    pub fn mark_doc_reviewed(&self, path: &str) -> AppResult<DocsView> {
        let head = self.doc_index()?.head.ok_or_else(|| AppError::Rejected(t!("This repository has no commits yet.", "이 저장소에는 아직 커밋이 없어요.")))?;
        self.save_doc_index(path, |e| e.reviewed_commit = Some(head))
    }

    /// Features, map screens, docs with their headings, and designs that fit `query`, best first.
    pub fn search_all(&self, query: &str) -> AppResult<Vec<SearchHit>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let mut items: Vec<Item> = Vec::new();
        for f in self.list_features()? {
            let detail = if f.status_line.is_empty() { format!("{:?}", f.group).to_lowercase() } else { f.status_line.clone() };
            items.push(Item { kind: HitKind::Feature, key: f.id.to_string(), title: format!("{} · {}", f.id, f.title), detail, also: Vec::new(), anchor: None });
        }
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        for a in &map.areas {
            for s in &a.screens {
                items.push(Item { kind: HitKind::Screen, key: s.id.clone(), title: s.name.clone(), detail: format!("{} · {}", a.name, s.route), also: vec![s.route.clone(), a.name.clone()], anchor: None });
            }
        }
        for (d, text) in self.doc_texts() {
            let (fields, _) = docs::frontmatter(&text);
            let heads = docs::headings(&text);
            let (kind, _) = doc_index::classify(&d.path, &fields, &heads);
            items.push(Item { kind: HitKind::Doc, key: d.path.clone(), title: d.title.clone(), detail: match d.path.rsplit_once('/') {
                Some((dir, _)) => format!("{} · {}", kind_label(kind), dir.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/")),
                None => kind_label(kind).to_string(),
            }, also: vec![d.path.clone()], anchor: None });
            for (_, h) in heads.iter().filter(|(l, _)| (2..=3).contains(l)).take(60) {
                items.push(Item { kind: HitKind::Heading, key: d.path.clone(), title: h.clone(), detail: d.title.clone(), also: Vec::new(), anchor: Some(slug(h)) });
            }
        }
        for d in self.design_library().unwrap_or_default() {
            items.push(Item { kind: HitKind::Design, key: d.screen.clone(), title: d.title.clone(), detail: format!("{} versions", d.versions.len()), also: vec![d.screen.clone()], anchor: None });
        }
        Ok(tl_core::search::search(&items, query))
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
        Ok(docs::search(&self.doc_texts(), query))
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
        let list = ports.docs.list(self.repo(), &self.scan_scope());
        if list.is_empty() {
            return Err(AppError::Rejected(no_docs()));
        }
        let summary = self.pr_draft(id).map(|d| d.body).unwrap_or_default();
        self.run_docs_agent(id, worktree, prompt::draft(feature, &summary, &list))
    }

    /// Runs the read-only doc agent for `id` in `cwd`; its reply becomes pending doc changes on the main checkout's docs.
    fn run_docs_agent(&self, id: &FeatureId, worktree: String, mut text: String) -> AppResult<()> {
        let root = self.repo().to_path_buf();
        let scope = self.scan_scope();
        let driver = self.agent_driver(None)?;
        let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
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
            let own = id == *source && docs::update_for(&events).is_some();
            if (own || docs::applied_for(&events).as_ref() == Some(source)) && self.load(&id)?.shipped.is_none() {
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

struct Built {
    docs: Vec<DocEntry>,
    health: DocsHealth,
    site: Option<tl_core::doc_nav::SiteNav>,
    saved: Option<DocIndex>,
    head: Option<String>,
    history: Vec<doc_index::Commit>,
}

impl App {
    /// The doc rounds started from the Docs screen that are still drafting, by doc path (empty for starter docs).
    fn updating(&self, path: &str) -> bool {
        let Ok(threads) = self.all_threads() else { return false };
        threads.iter().any(|(id, _, events)| docs::update_for(events).as_deref() == Some(path) && self.drafting(id))
    }

    fn docs_round(&self, title: &str, body: &str, path: &str) -> AppResult<FeatureId> {
        let description = format!("{title}\n\n{body}\n\n## Out of scope\n- Code changes\n");
        let feature = self.create_feature(&description)?;
        self.record(&feature.id, EventKind::SpecApproved)?;
        self.record(&feature.id, EventKind::DesignSkipped)?;
        self.record(&feature.id, EventKind::DocsUpdateFor { path: path.into() })?;
        Ok(feature.id)
    }

    /// Drafts an update of one doc from the files it points at that changed since it was last edited.
    pub fn update_doc(&self, path: &str) -> AppResult<DocsView> {
        let built = self.doc_index()?;
        let Some(doc) = built.docs.iter().find(|d| d.path == path) else {
            return Err(AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요.")));
        };
        if self.updating(path) {
            return Err(AppError::Rejected(t!("An update of {path} is already being drafted.", "{path} 문서 수정을 이미 만들고 있어요.")));
        }
        let changed = doc.stale.as_ref().map(|s| s.files.clone()).unwrap_or_default();
        let commits: Vec<String> = built.history.iter().filter(|c| c.files.iter().any(|f| changed.contains(f))).take(12).map(|c| format!("{} {}", &c.sha[..c.sha.len().min(8)], c.subject)).collect();
        let text = prompt::update(doc, &changed, &commits);
        let id = self.docs_round(&t!("Update {title}", "{title} 문서 고치기", title = doc.title), &format!("Bring {path} up to date with the code it describes."), path)?;
        self.run_docs_agent(&id, self.repo().to_string_lossy().into_owned(), text)?;
        self.docs_view()
    }

    /// Drafts a first README and overview for a repository with no docs, from its code and map.
    pub fn start_docs(&self) -> AppResult<DocsView> {
        if self.updating("") {
            return Err(AppError::Rejected(t!("Starter docs are already being drafted.", "시작 문서를 이미 만들고 있어요.")));
        }
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        let existing = self.inner.ports.docs.list(self.repo(), &self.scan_scope());
        let text = prompt::starter(&map, &existing);
        let id = self.docs_round(&t!("Write starter docs", "시작 문서 쓰기"), "A README and a short overview of what the app does, its screens and how to run it.", "")?;
        self.run_docs_agent(&id, self.repo().to_string_lossy().into_owned(), text)?;
        self.docs_view()
    }
}

pub(crate) fn kind_label(kind: DocKind) -> &'static str {
    match kind {
        DocKind::Guide => "Guide",
        DocKind::Reference => "Reference",
        DocKind::Spec => "Spec",
        DocKind::Decision => "Decision",
        DocKind::Runbook => "Runbook",
        DocKind::Changelog => "Changelog",
        DocKind::Agent => "Agent instructions",
        DocKind::Meta => "Repo meta",
    }
}

/// The id a heading gets on the Docs screen (GitHub style), so a search hit can scroll to it.
fn slug(text: &str) -> String {
    text.trim().to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '_' || *c == '-').map(|c| if c.is_whitespace() { '-' } else { c }).collect()
}

fn no_docs() -> String {
    t!("There are no Markdown docs in this repository yet.", "이 저장소에는 아직 마크다운 문서가 없어요.")
}
