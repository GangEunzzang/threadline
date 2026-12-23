mod ask;
mod pins;
mod prompt;
mod site;

pub(crate) use ask::AskBook;
mod wiki;

use crate::{App, AppError, AppResult};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_core::doc_health::{self, GapKind, Purpose};
use tl_core::reference::{self, GeneratedPage};
use tl_core::doc_index::{self, DocIndex, DocKind, DocsHealth, Placed};
use tl_core::docs::{self, DocChange, DocEntry, DocHit, DocsView, PendingDocChange};
use tl_core::search::{HitKind, Item, SearchHit};
use tl_core::ports::{AgentEvent, RunRequest};
use tl_core::{t, Event, EventKind, FeatureId, FeatureView, RunEnd, RunId, RunPurpose};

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

    pub(crate) fn all_threads(&self) -> AppResult<Vec<(FeatureId, String, Vec<Event>)>> {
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
        let ready = docs::ready(&threads, &|id| self.load(id).map(|f| f.shipped.is_some()).unwrap_or(true));
        let sorting = self.inner.docs_sorting.lock().is_ok_and(|s| *s);
        Ok(DocsView { docs: built.docs.clone(), pending, drafts, sources, health: built.health.clone(), site: built.site.clone(), sorting, ready, score: built.score.clone(), generated: built.generated.clone(), pins: built.pins.clone(), wiki: built.wiki.iter().map(|p| tl_core::wiki::WikiPageView { has_prose: built.texts.iter().find(|(path, _)| *path == p.path).is_some_and(|(_, t)| tl_core::wiki::prose(t).is_some()), drafting: self.updating(&p.path), ..p.clone() }).collect(), reading_code: self.inner.reference.lock().is_ok_and(|s| s.running || s.head != built.ref_head) })
    }

    /// Every doc with its text, as listed now.
    fn doc_texts(&self) -> Vec<(DocEntry, String)> {
        let ports = &self.inner.ports;
        ports.docs.list(self.repo(), &self.scan_scope()).into_iter().filter_map(|d| ports.docs.read(self.repo(), &d.path).ok().flatten().map(|text| (d, text))).collect()
    }

    #[doc(hidden)]
    pub fn forget_docs_for_tests(&self) {
        self.forget_doc_index();
    }

    pub(crate) fn forget_doc_index(&self) {
        self.inner.docs_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut c) = self.inner.docs_cache.lock() {
            *c = None;
        }
    }

    /// Where docs keep themselves and an index is saved, looks at the docs again as after a commit, so a doc the service just wrote is in the index now.
    pub(crate) fn reindex_docs(&self) {
        if !self.repo_config().ok().flatten().is_some_and(|c| c.docs_auto()) || self.inner.ports.docs.load_index(self.repo()).is_none() {
            return;
        }
        if let Ok(mut c) = self.inner.docs_cache.lock()
            && let Some(c) = c.as_mut()
        {
            c.head.clear();
        }
        let _ = self.doc_index();
    }

    /// The domains docs are scored per: the saved map, else the one drafted from the last reading of the code.
    fn read_domains(&self) -> Option<tl_core::domains::DomainMap> {
        self.inner.ports.maps.read_domains(self.repo()).ok().flatten().or_else(|| Some(self.domain_map())).filter(|d| !d.is_empty())
    }

    /// The docs index, rebuilt only when HEAD, a doc, the map, the index or the features changed; then it keeps itself up to date.
    fn doc_index(&self) -> AppResult<Arc<Built>> {
        let ports = &self.inner.ports;
        let root = self.repo();
        let features_n = ports.store.feature_ids().map(|v| v.len()).unwrap_or(0);
        let cached = self.inner.docs_cache.lock().ok().and_then(|c| c.clone());
        let read_at = self.inner.reference.lock().ok().and_then(|s| s.head.clone());
        if let Some(c) = cached.as_ref().filter(|c| c.head == ports.vcs.head(root).unwrap_or_default() && c.features == features_n && c.built.ref_head == read_at)
            && (c.at.elapsed() < FRESH || (c.at.elapsed() < STILL && ports.docs.stamp(root, &c.paths) == c.stamp))
            && !(c.built.score.source == "folders" && self.read_domains().is_some())
        {
            return Ok(c.built.clone());
        }
        let generation = self.inner.docs_gen.load(std::sync::atomic::Ordering::SeqCst);
        let head_now = ports.vcs.head(root).unwrap_or_default();
        let (generated, scan, ref_head, wiki) = self.reference_for(&head_now);
        let texts = self.doc_texts();
        let titles: Vec<(String, String)> = texts.iter().map(|(d, _)| (d.path.clone(), d.title.clone())).collect();
        let raw: Vec<(String, String)> = texts.iter().map(|(d, t)| (d.path.clone(), t.clone())).collect();
        let map = ports.maps.read(root).ok().flatten().unwrap_or_default();
        let files = ports.files.index(root).unwrap_or_default();
        let (history, dirty) = ports.docs.history(root);
        let saved = ports.docs.load_index(root);
        let config = self.repo_config().ok().flatten();
        let filed = config.as_ref().map(|c| c.filed.clone()).unwrap_or_default();
        let features: Vec<(String, Vec<String>)> = self.list_features()?.into_iter().map(|f| (f.id.to_string(), f.files.into_iter().map(|c| c.path).collect())).collect();
        let (docs, health) = doc_index::build(doc_index::Inputs { docs: texts, map: &map, files: &files, history: &history, dirty: &dirty, saved: saved.as_ref(), filed: &filed, features: &features });
        let (mut docs, mut health) = (docs, health);
        self.flag_notion_docs(&mut docs, &history);
        health.stale = docs.iter().filter(|d| d.stale.is_some()).count() as u32;
        let (pins, settled) = pins::all_pins(self, &docs, &raw, saved.as_ref(), &scan);
        for d in docs.iter_mut() {
            d.stale_pins = pins.iter().find(|p| p.path == d.path).map(|p| p.pins.iter().filter(|v| matches!(v.state, tl_core::doc_pins::PinState::Changed | tl_core::doc_pins::PinState::Missing)).count() as u32).unwrap_or(0);
        }
        let saved = match settled {
            Some(index) if config.as_ref().is_some_and(|c| c.docs_auto()) && self.save_index_unless_edited(saved.as_ref(), &index) => Some(index),
            _ => saved,
        };
        let site = tl_core::doc_nav::site_nav(&ports.docs.site_configs(root), &titles);
        let head = ports.vcs.head(root).unwrap_or_default();
        let paths: Vec<String> = docs.iter().map(|d| d.path.clone()).collect();
        let domains = self.read_domains();
        let (areas, source) = health_areas(&map, domains.as_ref(), &files);
        let mut listed = std::collections::HashSet::new();
        if let Some(s) = &site {
            listed_paths(&s.items, &mut listed);
        }
        listed.extend(docs.iter().filter(|d| tl_core::wiki::is_wiki_path(&d.path)).map(|d| d.path.clone()));
        // A wiki page counts as a doc of its area once someone wrote or reviewed text for it.
        let scored: Vec<DocEntry> = docs.iter().zip(&raw).filter(|(d, (_, t))| !(d.generated && tl_core::wiki::is_wiki_path(&d.path) && tl_core::wiki::prose(t).is_none())).map(|(d, _)| d.clone()).collect();
        let score = doc_health::score(doc_health::ScoreInputs { docs: &scored, texts: &raw, files: &files, areas: &areas, source, listed: &listed });
        let built = Arc::new(Built { docs, health, site, saved, head: history.first().map(|c| c.sha.clone()), history, texts: raw, map, score, areas, generated, scan, pins, ref_head, wiki });
        let moved = cached.as_ref().is_none_or(|c| c.head != head);
        let guessed: Vec<String> = built.docs.iter().filter(|d| d.placed == Placed::Guess).map(|d| d.path.clone()).collect();
        if let Ok(mut c) = self.inner.docs_cache.lock()
            && self.inner.docs_gen.load(std::sync::atomic::Ordering::SeqCst) == generation
        {
            *c = Some(DocsCache { at: std::time::Instant::now(), head, features: features_n, stamp: ports.docs.stamp(root, &paths), paths, built: built.clone(), guessed });
        }
        if config.is_some_and(|c| c.docs_auto()) {
            self.keep_docs(&built, moved, cached.as_ref().map(|c| c.guessed.as_slice()));
            if let Ok(mut c) = self.inner.docs_cache.lock()
                && let Some(c) = c.as_mut().filter(|c| Arc::ptr_eq(&c.built, &built))
            {
                c.stamp = ports.docs.stamp(root, &c.paths);
            }
        }
        Ok(built)
    }

    /// Saves an index Docs worked out by itself, unless the one on disk is no longer the one it was worked out from: a pin or a
    /// filing made by hand while this reading was under way must not be written over. The next reading starts from the edit.
    fn save_index_unless_edited(&self, read: Option<&DocIndex>, index: &DocIndex) -> bool {
        let ports = &self.inner.ports;
        ports.docs.load_index(self.repo()).as_ref() == read && ports.docs.save_index(self.repo(), index).is_ok()
    }

    /// What Docs does by itself: saves the index when the code moved, sorts docs no rule placed, and drafts starter docs when there are none.
    /// `known` is the unsorted docs seen at the last rebuild: only docs that turned up unsorted since then are sorted without asking.
    fn keep_docs(&self, built: &Built, moved: bool, known: Option<&[String]>) {
        if moved && !built.docs.is_empty() {
            let index = doc_index::index_of(&built.docs, built.saved.as_ref());
            if built.saved.as_ref() != Some(&index) && self.save_index_unless_edited(built.saved.as_ref(), &index) {
                self.tidy_soon(&built.map, &built.docs);
            }
        }
        let unsorted: Vec<String> = match known {
            Some(known) => doc_index::to_sort(&built.docs, built.saved.as_ref()).iter().map(|d| d.path.clone()).filter(|p| !known.contains(p)).collect(),
            None => Vec::new(),
        };
        if !unsorted.is_empty() && self.agent_driver(None).is_ok() {
            let _ = self.start_sort(built, &unsorted);
        }
        if built.docs.is_empty()
            && !built.map.areas.is_empty()
            && let Ok(_once) = self.inner.docs_starting.try_lock()
            && !self.updating_any("")
        {
            let _ = self.start_docs_with(true);
        }
    }

    /// Writes the reference pages the code can fill into `threadline/reference/`, keeping text outside their markers and pages written by hand.
    fn write_reference(&self, scan: &reference::ReferenceScan) -> Vec<GeneratedPage> {
        let ports = &self.inner.ports;
        let mut out = Vec::new();
        for r in reference::render(scan) {
            let path = r.page.path();
            let old = ports.docs.read(self.repo(), &path).ok().flatten();
            let by_hand = old.as_deref().is_some_and(|o| !o.contains(reference::START));
            if !by_hand && let Some(text) = reference::merge(old.as_deref(), &r) {
                let _ = ports.docs.write(self.repo(), &path, &text);
            }
            if !by_hand {
                for part in &r.parts {
                    let old = ports.docs.read(self.repo(), &part.path).ok().flatten();
                    if old.as_deref().is_none_or(|o| o.contains(reference::START))
                        && let Some(text) = reference::merge_part(old.as_deref(), part, &r.source)
                    {
                        let _ = ports.docs.write(self.repo(), &part.path, &text);
                    }
                }
                let kept: Vec<String> = r.parts.iter().map(|p| p.path.clone()).collect();
                ports.docs.keep_generated(self.repo(), &r.page.parts_dir(), &kept);
            }
            out.push(GeneratedPage { page: r.page, path, source: r.source.clone(), items: reference::items(scan, r.page), by_hand });
        }
        out
    }

    /// The reference pages for `head`: as read for it, else as last read while the code is read again in the background.
    fn reference_for(&self, head: &str) -> (Vec<GeneratedPage>, Arc<reference::ReferenceScan>, Option<String>, Vec<tl_core::wiki::WikiPageView>) {
        let Ok(mut state) = self.inner.reference.lock() else { return Default::default() };
        if state.head.as_deref() == Some(head) || state.running {
            return (state.generated.clone(), state.scan.clone(), state.head.clone(), state.wiki.clone());
        }
        state.running = true;
        let app = self.clone();
        let head = head.to_string();
        std::thread::spawn(move || {
            app.read_reference(&head);
            app.forget_doc_index();
        });
        (state.generated.clone(), state.scan.clone(), state.head.clone(), state.wiki.clone())
    }

    /// Reads the code for reference pages and writes them when docs keep themselves.
    fn read_reference(&self, head: &str) {
        let scan = Arc::new(self.inner.ports.docs.reference(self.repo(), &self.scan_scope()));
        let auto = self.repo_config().ok().flatten().is_some_and(|c| c.docs_auto());
        let korean = self.docs_korean();
        let (pages, (wiki, wiki_texts)) = tl_core::i18n::in_language(korean, || if auto { (self.write_reference(&scan), self.write_wiki(&scan)) } else { Default::default() });
        if let Ok(mut state) = self.inner.reference.lock() {
            *state = RefState { head: Some(head.to_string()), running: false, generated: pages, scan, wiki, wiki_texts };
        }
    }

    /// Whether this repository's generated pages are written in Korean: what its config says, else the language of its own docs,
    /// else of the pages already generated, else the app's. Read from the repository, so it is the same for everyone who regenerates.
    fn docs_korean(&self) -> bool {
        if let Some(lang) = self.repo_config().ok().flatten().and_then(|c| c.docs_lang) {
            return lang == "ko";
        }
        let texts = self.doc_texts();
        let generated = |d: &DocEntry| reference::is_generated_path(&d.path);
        let own = texts.iter().filter(|(d, _)| !generated(d) && !tl_core::external::is_external_path(&d.path)).map(|(_, t)| t.as_str());
        tl_core::wiki::reads_korean(own)
            .or_else(|| tl_core::wiki::reads_korean(texts.iter().filter(|(d, _)| generated(d)).map(|(_, t)| t.as_str())))
            .unwrap_or_else(tl_core::i18n::korean)
    }

    /// Reads the code again and rewrites the reference pages now.
    pub fn regenerate_reference(&self) -> AppResult<DocsView> {
        let head = self.inner.ports.vcs.head(self.repo()).unwrap_or_default();
        self.read_reference(&head);
        self.forget_doc_index();
        self.docs_view()
    }

    /// Every doc as the Docs screen places it now.
    pub(crate) fn doc_entries(&self) -> AppResult<Vec<DocEntry>> {
        Ok(self.doc_index()?.docs.clone())
    }

    /// Writes `threadline/docs.json` with `change` applied to one doc, and moves old filings of docs out of the config.
    fn save_doc_index(&self, path: &str, change: impl FnOnce(&mut doc_index::IndexEntry)) -> AppResult<DocsView> {
        let built = self.doc_index()?;
        if !built.docs.iter().any(|d| d.path == path) {
            return Err(AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요.")));
        }
        self.edit_doc_index(|_, index| {
            if let Some(e) = index.docs.iter_mut().find(|e| e.path == path) {
                change(e);
            }
        })?;
        self.docs_view()
    }

    /// Writes `threadline/docs.json` as built now with `change` applied, and moves old filings of docs out of the config.
    pub(crate) fn edit_doc_index<T>(&self, change: impl FnOnce(&[DocEntry], &mut DocIndex) -> T) -> AppResult<T> {
        let built = self.doc_index()?;
        let mut index = doc_index::index_of(&built.docs, built.saved.as_ref());
        let out = change(&built.docs, &mut index);
        self.inner.ports.docs.save_index(self.repo(), &index)?;
        self.forget_doc_index();
        if let Some(mut config) = self.repo_config().ok().flatten()
            && config.filed.keys().any(|k| k.starts_with("doc:"))
        {
            config.filed.retain(|k, _| !k.starts_with("doc:"));
            self.inner.ports.config.write(self.repo(), &config)?;
        }
        Ok(out)
    }

    /// Files a doc under a kind or a map screen by hand.
    pub fn file_doc(&self, path: &str, kind: Option<DocKind>, screen: Option<String>) -> AppResult<DocsView> {
        self.place_doc(path, kind, screen, None)
    }

    /// Files a doc under a kind, a map screen or a purpose by hand.
    pub fn place_doc(&self, path: &str, kind: Option<DocKind>, screen: Option<String>, purpose: Option<Purpose>) -> AppResult<DocsView> {
        if let Some(s) = &screen {
            let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
            if !map.areas.iter().any(|a| a.screens.iter().any(|x| &x.id == s)) {
                return Err(AppError::Rejected(t!("{s} isn't a screen on the map.", "{s} 화면이 지도에 없어요.")));
            }
        }
        let only_purpose = kind.is_none() && screen.is_none() && purpose.is_some();
        self.save_doc_index(path, |e| {
            if let Some(p) = purpose {
                e.purpose = Some(p);
                e.purpose_by = Some(Placed::Hand);
            }
            if only_purpose {
                return;
            }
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
        let head = self.doc_index()?.head.clone().ok_or_else(|| AppError::Rejected(t!("This repository has no commits yet.", "이 저장소에는 아직 커밋이 없어요.")))?;
        self.save_doc_index(path, |e| e.reviewed_commit = Some(head))
    }

    /// Features, map screens, docs with their headings, and designs that fit `query`, best first.
    pub fn search_all(&self, query: &str) -> AppResult<Vec<SearchHit>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let built = self.doc_index()?;
        let mut items: Vec<Item> = Vec::new();
        for f in self.list_features()? {
            let detail = if f.status_line.is_empty() { format!("{:?}", f.group).to_lowercase() } else { f.status_line.clone() };
            items.push(Item { kind: HitKind::Feature, key: f.id.to_string(), title: format!("{} · {}", f.id, f.title), detail, also: tl_core::links::search_words(&f), anchor: None });
        }
        for a in &built.map.areas {
            for s in &a.screens {
                items.push(Item { kind: HitKind::Screen, key: s.id.clone(), title: s.name.clone(), detail: format!("{} · {}", a.name, s.route), also: vec![s.route.clone(), a.name.clone()], anchor: None });
            }
        }
        for (d, (_, text)) in built.docs.iter().zip(built.texts.iter()) {
            let heads = docs::headings(text);
            let kind = d.kind;
            items.push(Item { kind: HitKind::Doc, key: d.path.clone(), title: d.title.clone(), detail: match d.path.rsplit_once('/') {
                Some((dir, _)) => format!("{} · {}", kind_label(kind), dir.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/")),
                None => kind_label(kind),
            }, also: vec![d.path.clone()], anchor: None });
            for (_, h) in heads.iter().filter(|(l, _)| (2..=3).contains(l)).take(60) {
                items.push(Item { kind: HitKind::Heading, key: d.path.clone(), title: h.clone(), detail: d.title.clone(), also: Vec::new(), anchor: Some(slug(h)) });
            }
        }
        for d in self.design_library().unwrap_or_default() {
            items.push(Item { kind: HitKind::Design, key: d.screen.clone(), title: d.title.clone(), detail: match d.versions.len() {
                1 => t!("1 version", "버전 1개"),
                n => t!("{n} versions", "버전 {n}개"),
            }, also: vec![d.screen.clone()], anchor: None });
        }
        Ok(tl_core::search::search(&items, query))
    }

    pub fn read_doc(&self, path: &str) -> AppResult<String> {
        self.inner.ports.docs.read(self.repo(), path)?.or_else(|| self.wiki_text(path)).ok_or_else(|| AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요.")))
    }

    /// Writes a doc edited by hand, unless the file is no longer the one the edit started from (`base` is its hash then).
    /// Without `base` the doc is new and must not exist yet.
    pub fn save_doc(&self, path: &str, text: &str, base: Option<&str>) -> AppResult<tl_core::docs::DocSaved> {
        use tl_core::docs::{content_hash, DocSaved};
        let now = self.inner.ports.docs.read(self.repo(), path)?;
        match (&now, base) {
            (Some(t), Some(b)) if content_hash(t) == b => {}
            (None, None) => {}
            (Some(t), _) => return Ok(DocSaved { saved: false, hash: content_hash(t), theirs: Some(t.clone()) }),
            (None, Some(_)) => return Err(AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요."))),
        }
        self.inner.ports.docs.write(self.repo(), path, text)?;
        self.forget_doc_index();
        Ok(DocSaved { saved: true, hash: content_hash(text), theirs: None })
    }

    /// Takes a doc's file out of the working tree. Git still has it when it was committed.
    pub fn remove_doc(&self, path: &str) -> AppResult<()> {
        if self.inner.ports.docs.read(self.repo(), path)?.is_none() || tl_core::notion::is_notion_path(path) || path.split('/').any(|p| p == "..") {
            return Err(AppError::Rejected(t!("{path} isn't a doc in the repository.", "{path}은(는) 저장소의 문서가 아니에요.")));
        }
        std::fs::remove_file(self.repo().join(path)).map_err(|e| AppError::Rejected(e.to_string()))?;
        self.forget_doc_index();
        Ok(())
    }

    pub fn doc_image(&self, path: &str) -> AppResult<String> {
        Ok(self.inner.ports.docs.image(self.repo(), path)?)
    }

    pub fn search_docs(&self, query: &str) -> AppResult<Vec<DocHit>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let built = self.doc_index()?;
        let list: Vec<(DocEntry, String)> = built.docs.iter().cloned().zip(built.texts.iter().map(|(_, t)| t.clone())).collect();
        Ok(docs::search(&list, query))
    }

    /// Starts a doc draft for a shipped feature, unless it already had one for this code or is a docs update itself.
    pub(crate) fn draft_docs_after_ship(&self, id: &FeatureId) {
        if !self.repo_config().ok().flatten().is_some_and(|c| c.docs_auto()) {
            return;
        }
        let Ok(events) = self.inner.ports.store.events(id) else { return };
        if !docs::wants_draft(&events) || self.drafting(id) {
            return;
        }
        let Ok(feature) = self.load(id) else { return };
        self.forget_doc_index();
        let Ok(built) = self.doc_index() else { return };
        let changed: Vec<String> = feature.files.iter().map(|f| f.path.clone()).collect();
        let linked = doc_index::linked_to(&built.docs, &changed, &built.map);
        if linked.is_empty() {
            return;
        }
        if let Err(e) = self.start_doc_draft(id, &feature, Some(linked), true)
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
        self.start_doc_draft(id, &feature, None, false)?;
        self.docs_view()
    }

    pub fn stop_doc_draft(&self, id: &FeatureId) -> AppResult<DocsView> {
        if let Some(Some(handle)) = self.inner.doc_drafts.lock().ok().and_then(|mut d| d.remove(id)) {
            handle.cancel();
        }
        self.docs_view()
    }

    /// `only` narrows the docs the agent is shown; `auto` collects its changes into a docs feature to ship without a review per doc.
    fn start_doc_draft(&self, id: &FeatureId, feature: &FeatureView, only: Option<Vec<DocEntry>>, auto: bool) -> AppResult<()> {
        if feature.last_run.is_none() {
            return Err(AppError::Rejected(t!("{id} has no feature folder to read.", "{id}에는 읽을 기능 폴더가 없어요.")));
        }
        let ports = &self.inner.ports;
        let (_, worktree, _, _) = self.ensure_worktree_for(id, feature)?;
        // Drafts start from the main checkout's docs: that is where an accepted change lands.
        let list = only.unwrap_or_else(|| ports.docs.list(self.repo(), &self.scan_scope()));
        if list.is_empty() {
            return Err(AppError::Rejected(no_docs()));
        }
        let summary = self.pr_draft(id).map(|d| d.body).unwrap_or_default();
        self.run_docs_agent(id, worktree, prompt::draft(feature, &summary, &list), auto)
    }

    /// Runs the read-only doc agent for `id` in `cwd`; its reply becomes pending doc changes on the main checkout's docs.
    pub(crate) fn run_docs_agent(&self, id: &FeatureId, worktree: String, mut text: String, auto: bool) -> AppResult<()> {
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
        self.record(id, EventKind::DocsDraftStarted { agent: driver.id().into(), auto })?;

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
                let paths: Vec<String> = match &kind {
                    EventKind::DocsDrafted { changes, .. } => changes.iter().map(|c| c.path.clone()).collect(),
                    _ => Vec::new(),
                };
                let _ = app.record(&feature_id, kind);
                if auto {
                    for path in paths {
                        let _ = app.accept_doc_change(&feature_id, &path, None);
                    }
                }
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
            let before = self.inner.ports.docs.read(root, &p.path).ok().flatten().or_else(|| self.wiki_text(&p.path));
            let after = if tl_core::wiki::is_wiki_path(&p.path) { before.as_deref().zip(wiki::prose_of(p)).map(|(b, prose)| tl_core::wiki::with_prose(b, &prose)).filter(|a| Some(a.as_str()) != before.as_deref()) } else { docs::apply(before.as_deref(), p) };
            if let Some(after) = after {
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
        if tl_core::wiki::is_wiki_path(path) {
            // The wiki lives beside its generated part in the record, so reviewed prose is saved there and not shipped as a feature.
            let prose = tl_core::wiki::prose(&after).map(str::to_string).ok_or_else(|| AppError::Rejected(t!("The text can't be empty.", "글이 비어 있으면 안 돼요.")))?;
            let current = self.read_doc(path)?;
            self.inner.ports.docs.write(self.repo(), path, &tl_core::wiki::with_prose(&current, &prose))?;
            self.record(source, EventKind::DocChangeAccepted { path: path.into(), into: source.clone() })?;
            self.forget_doc_index();
            return self.load(source);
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
        let summary = t!("Updated {path} with the doc change drafted after {source}.", "{source} 뒤에 만든 문서 변경으로 {path}을(를) 고쳤어요.");
        self.record(&target, EventKind::RunFinished { run_id, ok: true, summary: Some(summary), duration_ms: 0, cost_usd: None, end: Some(RunEnd::Finished) })?;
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

/// A rebuilt index is reused this long with only HEAD checked; requests come in bursts.
const FRESH: std::time::Duration = std::time::Duration::from_secs(2);
/// After this the index is rebuilt anyway, to pick up new docs that aren't committed yet.
const STILL: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Default)]
pub(crate) struct RefState {
    head: Option<String>,
    running: bool,
    generated: Vec<GeneratedPage>,
    scan: Arc<reference::ReferenceScan>,
    pub(super) wiki: Vec<tl_core::wiki::WikiPageView>,
    /// Wiki pages that aren't files in the repository yet, with their text.
    pub(super) wiki_texts: Vec<(String, String)>,
}

pub(crate) struct Built {
    docs: Vec<DocEntry>,
    health: DocsHealth,
    site: Option<tl_core::doc_nav::SiteNav>,
    saved: Option<DocIndex>,
    head: Option<String>,
    history: Vec<doc_index::Commit>,
    /// Each doc's text, in the order of `docs`.
    texts: Vec<(String, String)>,
    map: tl_core::map::FeatureMap,
    score: doc_health::DocsScore,
    areas: Vec<doc_health::HealthArea>,
    generated: Vec<GeneratedPage>,
    scan: Arc<reference::ReferenceScan>,
    pins: Vec<tl_core::doc_pins::DocPins>,
    /// The commit the reference pages were read at.
    ref_head: Option<String>,
    wiki: Vec<tl_core::wiki::WikiPageView>,
}

/// The parts of the code docs are scored per: the map's areas, else the backend's domains, else the code's folders.
fn health_areas(map: &tl_core::map::FeatureMap, domains: Option<&tl_core::domains::DomainMap>, files: &[String]) -> (Vec<doc_health::HealthArea>, &'static str) {
    if map.areas.is_empty()
        && let Some(d) = domains.filter(|d| !d.is_empty())
    {
        return (d.domains().map(|(_, x)| doc_health::HealthArea { name: x.name.clone(), dirs: x.dirs.clone() }).collect(), "domains");
    }
    if !map.areas.is_empty() {
        let areas = map
            .areas
            .iter()
            .map(|a| doc_health::HealthArea { name: a.name.clone(), dirs: a.screens.iter().flat_map(|s| s.files.iter().filter(|f| f.contains('/')).cloned()).collect() })
            .collect();
        return (areas, "map");
    }
    (doc_health::code_areas(files), "folders")
}

fn listed_paths(items: &[tl_core::doc_nav::NavItem], out: &mut std::collections::HashSet<String>) {
    for i in items {
        if let Some(p) = &i.path {
            out.insert(p.clone());
        }
        listed_paths(&i.items, out);
    }
}

#[derive(Clone)]
pub(crate) struct DocsCache {
    at: std::time::Instant,
    head: String,
    features: usize,
    stamp: u64,
    paths: Vec<String>,
    built: Arc<Built>,
    guessed: Vec<String>,
}

impl App {
    /// The doc rounds started from the Docs screen that are still drafting, by doc path (empty for starter docs).
    pub(crate) fn updating(&self, path: &str) -> bool {
        let Ok(threads) = self.all_threads() else { return false };
        threads.iter().any(|(id, _, events)| docs::update_for(events).as_deref() == Some(path) && self.drafting(id))
    }

    /// Whether a round for `path` was ever started, so automatic rounds start once.
    fn updating_any(&self, path: &str) -> bool {
        let Ok(threads) = self.all_threads() else { return true };
        threads.iter().any(|(_, _, events)| docs::update_for(events).as_deref() == Some(path))
    }

    /// Sorts docs no rule could place: one read-only agent run that answers with a type, area and summary for each.
    pub fn sort_docs(&self) -> AppResult<DocsView> {
        let built = self.doc_index()?;
        let unsorted: Vec<String> = built.docs.iter().filter(|d| d.placed == Placed::Guess && !d.obsolete).map(|d| d.path.clone()).collect();
        if unsorted.is_empty() {
            return Err(AppError::Rejected(t!("Every doc already has a type.", "모든 문서에 이미 종류가 있어요.")));
        }
        self.start_sort(&built, &unsorted)?;
        self.docs_view()
    }

    fn start_sort(&self, built: &Built, paths: &[String]) -> AppResult<()> {
        {
            let mut sorting = self.inner.docs_sorting.lock().map_err(|_| AppError::Rejected("lock".into()))?;
            if *sorting {
                return Err(AppError::Rejected(t!("Docs are already being sorted.", "문서를 이미 정리하고 있어요.")));
            }
            *sorting = true;
        }
        let picked: Vec<(&DocEntry, &str)> = built.docs.iter().zip(built.texts.iter()).filter(|(d, _)| paths.contains(&d.path)).map(|(d, (_, t))| (d, t.as_str())).take(40).collect();
        let hashes: Vec<(String, String)> = picked.iter().map(|(d, _)| (d.path.clone(), d.hash.clone())).collect();
        let text = prompt::sort(&picked, &built.map);
        let started = (|| -> AppResult<()> {
            let driver = self.agent_driver(None)?;
            let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
            let app = self.clone();
            let said = Arc::new(Mutex::new(String::new()));
            let sink = Arc::new(move |ev: AgentEvent| match ev {
                AgentEvent::Text(text) => {
                    if let Ok(mut s) = said.lock() {
                        s.push_str(&text);
                        s.push('\n');
                    }
                }
                AgentEvent::Finished { summary, .. } => {
                    let reply = summary.unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                    app.apply_sorted(&hashes, &doc_index::sort_block(&reply).unwrap_or_default());
                    if let Ok(mut s) = app.inner.docs_sorting.lock() {
                        *s = false;
                    }
                }
                _ => {}
            });
            let worktree = self.repo().to_path_buf();
            let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
            let request = RunRequest { env: self.repo_agent_env(&worktree).unwrap_or_default(), cwd: worktree, prompt: text, resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
            self.start_side(tl_core::housekeeping::SideKind::DocsSort, true, None, &driver, request, sink)?;
            Ok(())
        })();
        if started.is_err()
            && let Ok(mut s) = self.inner.docs_sorting.lock()
        {
            *s = false;
        }
        started
    }

    /// Saves what the sorting agent said into `threadline/docs.json`, and marks every doc it was shown so the same text isn't sent again.
    fn apply_sorted(&self, shown: &[(String, String)], sorted: &[doc_index::Sorted]) {
        self.forget_doc_index();
        let Ok(built) = self.doc_index() else { return };
        let mut index = doc_index::index_of(&built.docs, built.saved.as_ref());
        let areas: Vec<&str> = built.map.areas.iter().map(|a| a.name.as_str()).collect();
        for e in index.docs.iter_mut() {
            let Some((_, hash)) = shown.iter().find(|(p, _)| *p == e.path) else { continue };
            e.sorted_hash = Some(hash.clone());
            if let Some(s) = sorted.iter().find(|s| s.path == e.path)
                && let Some(kind) = DocKind::parse(&s.kind)
            {
                e.kind = kind;
                e.placed = Placed::Agent;
                if let Some(a) = s.area.as_deref().filter(|a| areas.contains(a))
                    && !e.areas.iter().any(|x| x == a)
                {
                    e.areas.insert(0, a.to_string());
                }
                if !s.summary.trim().is_empty() {
                    e.summary = s.summary.trim().to_string();
                }
            }
        }
        let _ = self.inner.ports.docs.save_index(self.repo(), &index);
        self.forget_doc_index();
        if let Ok(built) = self.doc_index() {
            self.tidy_soon(&built.map, &built.docs);
        }
    }

    pub(crate) fn docs_round(&self, title: &str, body: &str, path: &str) -> AppResult<FeatureId> {
        let description = format!("{title}\n\n{body}\n\n## Out of scope\n- Code changes\n");
        let feature = self.create_feature(&description)?;
        self.record(&feature.id, EventKind::SpecApproved)?;
        self.record(&feature.id, EventKind::DesignSkipped)?;
        self.record(&feature.id, EventKind::DocsUpdateFor { path: path.into() })?;
        Ok(feature.id)
    }

    /// Drafts an update of one doc from the files it points at that changed since it was last edited.
    pub fn update_doc(&self, path: &str) -> AppResult<DocsView> {
        self.forget_doc_index();
        let built = self.doc_index()?;
        let Some(doc) = built.docs.iter().find(|d| d.path == path) else {
            return Err(AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요.")));
        };
        if self.updating(path) {
            return Err(AppError::Rejected(t!("An update of {path} is already being drafted.", "{path} 문서 수정을 이미 만들고 있어요.")));
        }
        let changed = doc.stale.as_ref().map(|s| s.files.clone()).unwrap_or_default();
        let commits: Vec<String> = built.history.iter().filter(|c| c.files.iter().any(|f| changed.contains(f))).take(12).map(|c| format!("{} {}", &c.sha[..c.sha.floor_char_boundary(8)], c.subject)).collect();
        let text = prompt::update(doc, &changed, &commits);
        let id = self.docs_round(&t!("Update {title}", "{title} 문서 고치기", title = doc.title), &format!("Bring {path} up to date with the code it describes."), path)?;
        self.run_docs_agent(&id, self.repo().to_string_lossy().into_owned(), text, false)?;
        self.docs_view()
    }

    /// Starts a docs round scoped to one area's gap: a missing overview, reference or how-to, its stale docs, or its broken links.
    pub fn draft_gap(&self, area: &str, need: GapKind) -> AppResult<DocsView> {
        let built = self.doc_index()?;
        let Some(health) = built.score.areas.iter().find(|a| a.name == area) else {
            return Err(AppError::Rejected(t!("{area} isn't an area anymore.", "{area} 영역이 더 이상 없어요.")));
        };
        if need == GapKind::Duplicates {
            return Err(AppError::Rejected(t!("Copies are merged with Tidy.", "중복 문서는 정리에서 합쳐요.")));
        }
        if matches!(need, GapKind::NoDocs | GapKind::NoOverview)
            && let Some(page) = self.wiki_page_of(area)
        {
            return self.draft_wiki(&page);
        }
        let key = format!("area:{area}");
        if self.updating(&key) {
            return Err(AppError::Rejected(t!("Docs for {area} are already being drafted.", "{area} 문서를 이미 만들고 있어요.")));
        }
        let gap_docs: Vec<String> = health.gaps.iter().find(|g| g.kind == need).map(|g| g.docs.clone()).unwrap_or_default();
        let details: Vec<String> = match need {
            GapKind::Stale => built.docs.iter().filter(|d| gap_docs.contains(&d.path)).map(|d| format!("{}: {}", d.path, d.stale.as_ref().map(|s| s.files.join(", ")).unwrap_or_default())).collect(),
            GapKind::Broken => built.score.broken.iter().filter(|b| gap_docs.contains(&b.doc)).map(|b| format!("{}:{} → {}", b.doc, b.line, b.target)).collect(),
            _ => Vec::new(),
        };
        let dirs = built.areas.iter().find(|a| a.name == area).map(|a| a.dirs.clone()).unwrap_or_default();
        let screens: Vec<String> = built.map.areas.iter().filter(|a| a.name == area).flat_map(|a| a.screens.iter().map(|s| format!("{} ({})", s.name, s.route))).collect();
        let mine: Vec<&DocEntry> = built.docs.iter().filter(|d| health.docs.contains(&d.path)).collect();
        let ask = prompt::GapAsk { area, need, dirs: &dirs, screens, mine, all: built.docs.iter().map(|d| d.path.as_str()).collect(), details };
        let title = match need {
            GapKind::NoDocs | GapKind::NoOverview => t!("Write the {area} overview", "{area} 설명 쓰기"),
            GapKind::NoReference => t!("Write the {area} reference", "{area} 레퍼런스 쓰기"),
            GapKind::NoHowTo => t!("Write a {area} how-to", "{area} 방법 안내 쓰기"),
            GapKind::Stale => t!("Update the {area} docs", "{area} 문서 고치기"),
            _ => t!("Fix the {area} doc links", "{area} 문서 링크 고치기"),
        };
        let id = self.docs_round(&title, &format!("Docs for the {area} area, drafted from its code. Reviewed on the Docs screen."), &key)?;
        self.run_docs_agent(&id, self.repo().to_string_lossy().into_owned(), prompt::gap(&ask), false)?;
        self.docs_view()
    }

    /// Drafts a first README and overview for a repository with no docs, from its code and map.
    pub fn start_docs(&self) -> AppResult<DocsView> {
        self.start_docs_with(false)?;
        self.docs_view()
    }

    /// `auto` collects the drafts straight into the docs feature, ready to ship.
    fn start_docs_with(&self, auto: bool) -> AppResult<()> {
        if self.updating("") {
            return Err(AppError::Rejected(t!("Starter docs are already being drafted.", "시작 문서를 이미 만들고 있어요.")));
        }
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        let existing = self.inner.ports.docs.list(self.repo(), &self.scan_scope());
        let text = prompt::starter(&map, &existing);
        let id = self.docs_round(&t!("Write starter docs", "시작 문서 쓰기"), "A README, an overview and a page for each map area, drafted from the code and the map.", "")?;
        self.run_docs_agent(&id, self.repo().to_string_lossy().into_owned(), text, auto)
    }
}

pub(crate) fn kind_label(kind: DocKind) -> String {
    kind.label()
}

/// The id a heading gets on the Docs screen (GitHub style), so a search hit can scroll to it.
fn slug(text: &str) -> String {
    text.trim().to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '_' || *c == '-').map(|c| if c.is_whitespace() { '-' } else { c }).collect()
}

fn no_docs() -> String {
    t!("There are no Markdown docs in this repository yet.", "이 저장소에는 아직 마크다운 문서가 없어요.")
}
