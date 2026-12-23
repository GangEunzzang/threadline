//! Notion for a repository: reading picked pages in as docs and publishing docs out, on top of the connector.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tl_app::App;
use tl_core::notion::{
    blocks_path, database_path, file_name, is_notion_path, mine_path, names_path, text_hash, NotionCreated, NotionCrumb, NotionDatabase, NotionDiff, NotionDoc, NotionFound, NotionIssue, NotionKind, NotionKindView, NotionPage, NotionPlace, NotionRead,
    NotionResolve, NotionShared, NotionState, NotionSync, NotionView, PlanAction, PublishKind, PublishPlan, DIR,
};
use tl_core::ports::Clock;
use tl_core::t;
use tl_integrations::notion::auth::Notion;
use tl_integrations::notion::publish::{self, LocalDoc};
use tl_integrations::notion::sync::{self, theirs_path, Shelf};
use tl_integrations::notion::{md, page_title, view, write, Fail, SHARED_LIMIT};

pub struct NotionDesk {
    pub link: Notion,
    busy: Mutex<HashSet<String>>,
    /// Repositories whose list of sources changed while a sync was reading the old one; that sync reads once more when it ends.
    again: Mutex<HashSet<String>>,
    /// Held while what a repository remembers about Notion is read, changed and written back by an edit or a send.
    writing: Mutex<()>,
}

struct RepoShelf<'a> {
    app: &'a App,
    in_repo: bool,
}

impl Shelf for RepoShelf<'_> {
    fn read(&self, path: &str) -> Option<String> {
        self.app.notion_read(path, self.in_repo)
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.app.notion_write(path, text, self.in_repo)
    }
    fn remove(&self, path: &str) {
        if is_notion_path(path) || path.ends_with(".theirs") || path.ends_with(".blocks") {
            self.app.notion_remove(path);
        }
    }
}

fn now() -> i64 {
    crate::repos::SystemClock.now_ms()
}

/// A page id out of what was typed: an id, or a Notion link ending in one.
fn page_id(target: &str) -> Option<String> {
    let tail = target.trim().split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let last = tail.rsplit('/').next().unwrap_or_default();
    let hex: String = last.chars().filter(|c| *c != '-').collect();
    let id: String = hex.chars().rev().take(32).collect::<Vec<_>>().into_iter().rev().collect();
    (id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]))
}

impl NotionDesk {
    pub fn system() -> Self {
        Self { link: Notion::system(), busy: Mutex::default(), again: Mutex::default(), writing: Mutex::default() }
    }

    fn key(app: &App, what: &str) -> String {
        format!("{what}:{}", app.repo().display())
    }

    fn is_busy(&self, app: &App, what: &str) -> bool {
        self.busy.lock().is_ok_and(|b| b.contains(&Self::key(app, what)))
    }

    fn begin(&self, app: &App, what: &str) -> bool {
        self.busy.lock().is_ok_and(|mut b| b.insert(Self::key(app, what)))
    }

    fn end(&self, app: &App, what: &str) {
        if let Ok(mut b) = self.busy.lock() {
            b.remove(&Self::key(app, what));
        }
    }

    fn issue_of(&self, fail: &Fail) -> NotionIssue {
        self.link.note(fail);
        fail.issue(None)
    }

    pub fn view(&self, app: &App) -> NotionView {
        // Asked before the state is read: a run that ends in between then shows as still running, and the next look has what it wrote.
        let (syncing, publishing, pushing) = (self.is_busy(app, "sync"), self.is_busy(app, "publish"), self.is_busy(app, "push"));
        let mut state = app.notion_state();
        let in_repo = state.in_repo;
        publish::settle(&mut state, &|p| app.notion_read(p, in_repo));
        let mut docs: Vec<_> = state.docs.values().cloned().collect();
        for d in docs.iter_mut().filter(|d| !matches!(d.state, NotionSync::ChangedInNotion | NotionSync::Gone)) {
            d.state = match app.notion_read(&d.path, in_repo) {
                Some(t) if text_hash(&t) == d.hash => NotionSync::Current,
                _ => NotionSync::ChangedHere,
            };
        }
        docs.sort_by_key(|d| d.title.to_lowercase());
        let kinds_of = app.notion_doc_kinds().unwrap_or_default();
        let kinds = PublishKind::ALL
            .into_iter()
            .map(|kind| {
                let setting = state.kinds.get(&kind).cloned().unwrap_or_default();
                let of_kind: Vec<&String> = kinds_of.iter().filter(|(p, k)| *k == kind && !is_notion_path(p)).map(|(p, _)| p).collect();
                let docs = if kind == PublishKind::Reports { 1 } else { of_kind.len() as u32 };
                let published = state.published.keys().filter(|p| of_kind.contains(p) || (kind == PublishKind::Reports && p.starts_with("threadline/reports/"))).count() as u32;
                NotionKindView { kind, on: setting.on, place: setting.place, docs, published }
            })
            .collect();
        let published: Vec<_> = state.published.values().cloned().collect();
        let waiting = if state.keep_in_sync { published.iter().filter(|p| p.state == NotionSync::ChangedHere && p.published_ms > 0).map(|p| p.path.clone()).collect() } else { Vec::new() };
        NotionView {
            connection: self.link.connection(),
            sources: state.sources,
            docs,
            synced_ms: state.synced_ms,
            syncing,
            issue: state.issue,
            in_repo,
            kinds,
            published,
            keep_in_sync: state.keep_in_sync,
            waiting,
            publishing,
            last_publish: state.last_publish,
            databases: state.databases.into_values().collect(),
            pushing,
            skipped: state.skipped,
        }
    }

    /// The pages and databases above `parent`, outermost first.
    fn crumbs(state: &NotionState, parent: Option<&str>) -> Vec<NotionCrumb> {
        let mut out = Vec::new();
        let mut at = parent.map(String::from);
        while let Some(id) = at.take().filter(|_| out.len() < 12) {
            if let Some(ds) = id.strip_prefix("db:") {
                let Some(db) = state.databases.get(ds) else { break };
                out.push(NotionCrumb { title: db.title.clone(), icon: db.icon.clone(), path: None, database: Some(db.id.clone()) });
                at = db.parent.clone();
            } else {
                let Some(doc) = state.docs.get(&id) else { break };
                out.push(NotionCrumb { title: doc.title.clone(), icon: doc.icon.clone(), path: Some(doc.path.clone()), database: None });
                at = doc.parent.clone();
            }
        }
        out.reverse();
        out
    }

    /// A page read from Notion with its blocks as Notion keeps them. Pictures Notion hosts are asked for again once their links ran out.
    pub fn page(&self, app: &App, path: &str) -> Result<NotionPage, String> {
        let state = app.notion_state();
        let doc = state.docs.values().find(|d| d.path == path).ok_or_else(|| t!("{path} wasn't read from Notion.", "{path}는 Notion에서 가져온 문서가 아니에요."))?;
        let file = blocks_path(&doc.path);
        let mine: Option<serde_json::Value> = app.notion_read(&mine_path(&doc.path), false).and_then(|t| serde_json::from_str(&t).ok());
        let mut kept: serde_json::Value = app.notion_read(&file, false).and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| t!("{} hasn't been read with its blocks yet. Sync again.", "{} 문서의 블록을 아직 읽지 않았어요. 다시 동기화해 주세요.", doc.title))?;
        if view::expired(&kept["blocks"], now())
            && let Ok(blocks) = self.link.with(|client| client.tree(&doc.page))
        {
            kept["blocks"] = serde_json::Value::Array(blocks);
            let _ = app.notion_write(&file, &kept.to_string(), false);
        }
        let pages = doc.children.iter().filter_map(|c| state.docs.get(c)).map(|d| (d.page.clone(), d.path.clone())).collect();
        let databases = state.databases.values().filter(|db| db.parent.as_deref() == Some(doc.page.as_str()) || doc.children.contains(&format!("db:{}", db.database))).map(|db| (db.database.clone(), db.id.clone())).collect();
        Ok(NotionPage {
            path: doc.path.clone(),
            page: doc.page.clone(),
            title: doc.title.clone(),
            icon: view::icon_of(&kept["page"]),
            cover: view::cover_of(&kept["page"]),
            url: doc.url.clone(),
            edited: doc.edited.clone(),
            blocks: mine.map(|mut m| m["blocks"].take()).unwrap_or_else(|| kept["blocks"].take()),
            crumbs: Self::crumbs(&state, doc.parent.as_deref()),
            props: view::props(&kept["page"]),
            pages,
            databases,
        })
    }

    /// A database read from Notion as a table: its properties as columns, its pages as rows.
    pub fn database(&self, app: &App, id: &str) -> Result<NotionDatabase, String> {
        let state = app.notion_state();
        let db = state.databases.get(id).ok_or_else(|| t!("That database hasn't been read from Notion.", "그 데이터베이스는 Notion에서 가져오지 않았어요."))?;
        let kept: serde_json::Value = app.notion_read(&database_path(id), false).and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| t!("{} hasn't been read yet. Sync again.", "{} 데이터베이스를 아직 읽지 않았어요. 다시 동기화해 주세요.", db.title))?;
        let rows = kept["rows"].as_array().cloned().unwrap_or_default();
        Ok(NotionDatabase {
            id: db.id.clone(),
            title: db.title.clone(),
            icon: db.icon.clone(),
            url: kept["source"]["url"].as_str().unwrap_or_default().to_string(),
            columns: view::columns(&kept["source"], &rows),
            rows: rows.iter().map(|r| view::row(r, state.docs.get(r["id"].as_str().unwrap_or_default()).map(|d| d.path.clone()))).collect(),
            crumbs: Self::crumbs(&state, db.parent.as_deref()),
        })
    }

    pub fn search(&self, query: &str, cursor: Option<&str>) -> NotionFound {
        match self.link.search(query, cursor) {
            Ok((items, next)) => NotionFound { items, next, issue: None },
            Err(f) => NotionFound { issue: Some(f.issue(None)), ..NotionFound::default() },
        }
    }

    pub fn set_sources(self: &Arc<Self>, app: &App, sources: Vec<NotionPlace>) -> Result<NotionView, String> {
        let mut state = app.notion_state();
        state.sources = sources;
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        if self.is_busy(app, "sync")
            && let Ok(mut again) = self.again.lock()
        {
            again.insert(Self::key(app, "sync"));
        }
        self.sync(app, false)
    }

    /// Everything shared with the integration as a tree, with what this repository reads ticked.
    pub fn shared(&self, app: &App) -> NotionShared {
        match self.link.shared(SHARED_LIMIT) {
            Ok((shared, more)) => NotionShared { items: sync::shared_tree(&shared, &app.notion_state()), more, issue: None },
            Err(f) => NotionShared { issue: Some(f.issue(None)), ..NotionShared::default() },
        }
    }

    /// Reads the ticked pages and databases of that tree, and nothing else that is shared.
    pub fn pick(self: &Arc<Self>, app: &App, ticked: &[String]) -> Result<NotionView, String> {
        let (shared, _) = self.link.shared(SHARED_LIMIT).map_err(|f| f.text())?;
        let (sources, excluded) = sync::pick(&shared, ticked);
        if sources.is_empty() {
            return Err(t!("Tick at least one page or database to read.", "읽을 문서나 데이터베이스를 하나 이상 선택해 주세요."));
        }
        let mut state = app.notion_state();
        state.excluded = excluded;
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        self.set_sources(app, sources)
    }

    /// Reads the picked sources again in the background; the view says when it is done.
    pub fn sync(self: &Arc<Self>, app: &App, full: bool) -> Result<NotionView, String> {
        if self.is_busy(app, "publish") || self.is_busy(app, "push") || !self.begin(app, "sync") {
            return Ok(self.view(app));
        }
        let (me, app2) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            let asked_again = |me: &Self| me.again.lock().is_ok_and(|mut again| again.remove(&Self::key(&app2, "sync")));
            me.sync_now(&app2, full);
            while asked_again(&me) {
                me.sync_now(&app2, false);
            }
            me.end(&app2, "sync");
            if asked_again(&me) {
                let _ = me.sync(&app2, false);
            }
        });
        Ok(self.view(app))
    }

    fn sync_now(&self, app: &App, full: bool) {
        let mut state = app.notion_state();
        let shelf = RepoShelf { app, in_repo: state.in_repo };
        let run = self.link.with(|client| {
            let read = if full { sync::sync_all } else { sync::sync };
            read(client, &mut state, &shelf, &app.notion_head(), now())?;
            publish::check_published(client, &mut state, &shelf, now())
        });
        let issue = match run {
            Ok(_) => state.issue.clone(),
            Err(f) => {
                self.link.note(&f);
                Some(f.issue(state.at.as_deref()))
            }
        };
        // The log says what a sync did and what it left, so a page that didn't come in can be traced.
        let repo = app.repo().display().to_string();
        eprintln!("threadline-daemon: notion: {repo}: {} sync read {} pages and {} databases from {} sources", if full { "full" } else { "quick" }, state.docs.len(), state.databases.len(), state.sources.len());
        for s in &state.skipped {
            eprintln!("threadline-daemon: notion: {repo}: not read: {}", s.line());
        }
        if let Some(i) = &issue {
            eprintln!("threadline-daemon: notion: {repo}: stopped{}: {}", i.about.as_deref().map(|a| format!(" at {a}")).unwrap_or_default(), i.message);
        }
        let mut saved = app.notion_state();
        saved.skipped = state.skipped;
        saved.docs = state.docs;
        saved.databases = state.databases;
        saved.published = state.published;
        saved.synced_ms = state.synced_ms.or(saved.synced_ms);
        saved.issue = issue;
        let _ = app.set_notion_state(&saved);
        app.notion_changed();
    }

    pub fn settings(&self, app: &App, in_repo: Option<bool>, keep_in_sync: Option<bool>) -> Result<NotionView, String> {
        let mut state = app.notion_state();
        if let Some(on) = in_repo.filter(|on| *on != state.in_repo) {
            let paths: Vec<String> = state.docs.values().map(|d| d.path.clone()).collect();
            app.notion_move(&paths, on);
            state.in_repo = on;
        }
        if let Some(on) = keep_in_sync {
            state.keep_in_sync = on;
        }
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        Ok(self.view(app))
    }

    pub fn set_kind(&self, app: &App, kind: PublishKind, on: bool, place: Option<NotionPlace>) -> Result<NotionView, String> {
        let mut state = app.notion_state();
        let setting = state.kinds.entry(kind).or_default();
        setting.on = on;
        if place.is_some() {
            setting.place = place;
        }
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        Ok(self.view(app))
    }

    fn local_docs(&self, app: &App, state: &NotionState, only: Option<&[String]>) -> Result<Vec<LocalDoc>, String> {
        let mut out = Vec::new();
        for (path, kind) in app.notion_doc_kinds().map_err(|e| e.to_string())? {
            let wanted = match only {
                Some(o) => o.contains(&path),
                None => state.published.contains_key(&path) || state.kinds.get(&kind).is_some_and(|s| s.on),
            };
            if wanted && let Some(text) = app.notion_read(&path, state.in_repo) {
                out.push(LocalDoc { path, kind, text });
            }
        }
        if state.kinds.get(&PublishKind::Reports).is_some_and(|s| s.on) || only.is_some_and(|o| o.iter().any(|p| p.starts_with("threadline/reports/"))) {
            let (path, text) = app.notion_report();
            if only.is_none_or(|o| o.contains(&path)) {
                out.push(LocalDoc { path, kind: PublishKind::Reports, text });
            }
        }
        Ok(out)
    }

    /// What publishing would do, without writing anything.
    pub fn plan(&self, app: &App, only: Option<&[String]>) -> Result<PublishPlan, String> {
        let state = app.notion_state();
        let docs = self.local_docs(app, &state, only)?;
        let revoked = |plan: &PublishPlan| plan.issue.as_ref().is_some_and(|i| i.kind == tl_core::notion::NotionProblem::Revoked);
        Ok(match self.link.client() {
            Ok(client) => {
                let mut plan = publish::plan(Some(&client), &state, &docs, only);
                if revoked(&plan)
                    && self.link.renew()
                    && let Ok(renewed) = self.link.client()
                {
                    plan = publish::plan(Some(&renewed), &state, &docs, only);
                }
                if revoked(&plan) {
                    self.link.note(&Fail::Unauthorized);
                }
                plan
            }
            Err(f) => PublishPlan { issue: Some(f.issue(None)), ..publish::plan(None, &state, &docs, only) },
        })
    }

    /// Publishes the named docs in the background, as the plan said. Nothing goes out without `confirm`.
    pub fn publish(self: &Arc<Self>, app: &App, paths: Vec<String>, confirm: bool) -> Result<NotionView, String> {
        if !confirm {
            return Err(t!("Publishing to Notion needs a confirmation. Look at the plan first, then publish with confirm.", "Notion에 게시하려면 확인이 필요해요. 먼저 계획을 보고, 확인과 함께 게시해 주세요."));
        }
        if paths.is_empty() {
            return Err(t!("Nothing was picked to publish.", "게시할 문서를 고르지 않았어요."));
        }
        self.link.client().map_err(|f| f.text())?;
        if !self.begin(app, "publish") {
            return Ok(self.view(app));
        }
        let (me, app2) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            me.after_sync(&app2);
            me.publish_now(&app2, &paths);
            me.end(&app2, "publish");
        });
        Ok(self.view(app))
    }

    /// Publishes and waits, for agents and the command line.
    pub fn publish_wait(&self, app: &App, paths: &[String]) -> Result<NotionView, String> {
        self.link.client().map_err(|f| f.text())?;
        if !self.begin(app, "publish") {
            return Err(t!("A publish is already running.", "이미 게시하고 있어요."));
        }
        self.after_sync(app);
        self.publish_now(app, paths);
        self.end(app, "publish");
        Ok(self.view(app))
    }

    /// A sync and a publish both rewrite what the repository remembers, so a publish lets a running sync finish first.
    fn after_sync(&self, app: &App) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while self.is_busy(app, "sync") && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    fn publish_now(&self, app: &App, paths: &[String]) {
        let mut state = app.notion_state();
        let shelf = RepoShelf { app, in_repo: state.in_repo };
        let run = self.local_docs(app, &state, Some(paths)).map_err(Fail::Other).and_then(|docs| {
            let wanted: Vec<String> = publish::plan(None, &state, &docs, Some(paths)).items.into_iter().filter(|i| matches!(i.action, PlanAction::Create | PlanAction::Update)).map(|i| i.path).collect();
            self.link.with(|client| publish::publish(client, &mut state, &docs, &wanted, &shelf, now()))
        });
        let issue = run.err().map(|f| self.issue_of(&f));
        let mut saved = app.notion_state();
        saved.docs = state.docs;
        saved.published = state.published;
        saved.last_publish = state.last_publish;
        saved.issue = issue;
        let _ = app.set_notion_state(&saved);
    }

    pub fn diff(&self, app: &App, path: &str) -> Result<NotionDiff, String> {
        let state = app.notion_state();
        sync::diff(&state, &RepoShelf { app, in_repo: state.in_repo }, path).ok_or_else(|| t!("{path} has no version from Notion waiting.", "{path}에는 기다리는 Notion 버전이 없어요."))
    }

    pub fn resolve(self: &Arc<Self>, app: &App, path: &str, how: NotionResolve) -> Result<NotionView, String> {
        let mut state = app.notion_state();
        let shelf = RepoShelf { app, in_repo: state.in_repo };
        sync::resolve(&mut state, &shelf, path, how, &app.notion_head())?;
        let waiting = app.notion_read(&mine_path(path), false).is_some();
        if let Some(d) = state.docs.values_mut().find(|d| d.path == path) {
            match how {
                // Their version replaces what was typed here, so nothing is left to send.
                NotionResolve::Theirs => {
                    app.notion_remove(&mine_path(path));
                    app.notion_remove(&names_path(path));
                    d.pending_ms = None;
                    d.push_note = None;
                    d.force = false;
                }
                NotionResolve::Mine => d.force = waiting,
            }
        }
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        if how == NotionResolve::Mine && waiting {
            self.push(app);
        }
        Ok(self.view(app))
    }

    /// Links a doc to a page that exists already; the next publish replaces that page's content.
    pub fn link_page(&self, app: &App, path: &str, page: &str) -> Result<NotionView, String> {
        let id = page_id(page).unwrap_or_else(|| page.trim().to_string());
        let mut state = app.notion_state();
        self.link.with(|client| publish::link(client, &mut state, path, &id)).map_err(|f| f.text())?;
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        Ok(self.view(app))
    }

    /// Forgets that a doc is in Notion. The page there stays as it is.
    pub fn unlink(&self, app: &App, path: &str) -> Result<NotionView, String> {
        let mut state = app.notion_state();
        state.published.remove(path);
        app.notion_remove(&theirs_path(path));
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        Ok(self.view(app))
    }

    /// Keeps a page as it was just edited here and sends the difference to Notion in the background.
    /// The copy here changes at once, so nothing typed is lost while Notion can't be reached.
    pub fn save_page(self: &Arc<Self>, app: &App, path: &str, blocks: serde_json::Value) -> Result<NotionView, String> {
        if !blocks.is_array() {
            return Err(t!("A page's blocks must be a list.", "문서의 블록은 목록이어야 해요."));
        }
        {
            let _held = self.writing.lock().map_err(|e| e.to_string())?;
            let mut state = app.notion_state();
            let doc = state.docs.values_mut().find(|d| d.path == path).ok_or_else(|| t!("{path} wasn't read from Notion.", "{path}는 Notion에서 가져온 문서가 아니에요."))?;
            let kept: serde_json::Value = app.notion_read(&blocks_path(path), false).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            app.notion_write(&mine_path(path), &serde_json::json!({ "blocks": blocks }).to_string(), false)?;
            app.notion_write(path, &md::page_markdown(&kept["page"], blocks.as_array().map(Vec::as_slice).unwrap_or(&[])), state.in_repo)?;
            doc.pending_ms.get_or_insert(now());
            doc.push_note = None;
            app.set_notion_state(&state).map_err(|e| e.to_string())?;
        }
        self.push(app);
        Ok(self.view(app))
    }

    /// Sends what waits to Notion now, in the background; a run already going picks up what was added.
    pub fn push(self: &Arc<Self>, app: &App) {
        if !self.begin(app, "push") {
            return;
        }
        let (me, app2) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            me.after_sync(&app2);
            me.push_all(&app2);
            me.end(&app2, "push");
            app2.notion_changed();
        });
    }

    /// Tries every waiting page, then again after a pause while Notion can't be reached or asks to slow down.
    fn push_all(&self, app: &App) {
        const WAITS: [u64; 7] = [1, 2, 5, 15, 30, 60, 120];
        for (attempt, wait) in WAITS.iter().enumerate() {
            let paths: Vec<String> = app.notion_state().docs.values().filter(|d| d.pending_ms.is_some() && d.state != NotionSync::ChangedInNotion).map(|d| d.path.clone()).filter(|p| app.notion_read(&mine_path(p), false).is_some()).collect();
            let mut later = None;
            for path in paths {
                match self.push_page(app, &path) {
                    Ok(()) => {}
                    Err(Fail::RateLimited(s)) => later = Some(u64::from(s).min(120)),
                    Err(Fail::Other(_)) => later = later.or(Some(*wait)),
                    // A person has to fix these; the page keeps waiting with the card that says how.
                    Err(_) => {}
                }
            }
            match later {
                Some(secs) if attempt + 1 < WAITS.len() => std::thread::sleep(std::time::Duration::from_secs(if tl_integrations::notion::base() == tl_integrations::notion::API { secs } else { 1 })),
                _ => return,
            }
        }
    }

    fn note_push(&self, app: &App, path: &str, fail: &Fail) {
        let Ok(_held) = self.writing.lock() else { return };
        let mut state = app.notion_state();
        if let Some(d) = state.docs.values_mut().find(|d| d.path == path) {
            d.push_note = Some(fail.text());
        }
        state.issue = matches!(fail, Fail::ReadOnly | Fail::Unauthorized | Fail::NotConnected).then(|| self.issue_of(fail));
        let _ = app.set_notion_state(&state);
    }

    /// One page: checks nobody edited it in Notion meanwhile, then updates, adds and removes only the blocks that differ.
    fn push_page(&self, app: &App, path: &str) -> Result<(), Fail> {
        let state = app.notion_state();
        let Some(doc) = state.docs.values().find(|d| d.path == path).cloned() else { return Ok(()) };
        let read = |file: &str| -> Option<serde_json::Value> { app.notion_read(file, false).and_then(|t| serde_json::from_str(&t).ok()) };
        let Some(sent_text) = app.notion_read(&mine_path(path), false) else { return Ok(()) };
        let mine: serde_json::Value = serde_json::from_str(&sent_text).unwrap_or_default();
        let kept = read(&blocks_path(path)).unwrap_or_default();
        let mut names: std::collections::BTreeMap<String, String> = read(&names_path(path)).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        let base: Vec<serde_json::Value> = kept["blocks"].as_array().cloned().unwrap_or_default();
        let run = self.link.with(|client| {
            let page = client.page(&doc.page)?;
            let mut base = base.clone();
            if page["last_edited_time"].as_str() != Some(doc.edited.as_str()) || !sync::settled(&doc.edited, doc.synced_ms) {
                let remote = client.tree(&doc.page)?;
                if write::tree_sig(&remote) != write::tree_sig(&base) && !doc.force {
                    return Ok(Err((page, remote)));
                }
                base = remote;
            }
            let wanted = write::renamed(mine["blocks"].as_array().map(Vec::as_slice).unwrap_or(&[]), &names);
            let (_, made) = write::apply(client, &write::plan(&doc.page, &base, &wanted))?;
            Ok(Ok((made, wanted, client.tree(&doc.page)?, client.page(&doc.page)?)))
        });
        let done = match run {
            Ok(d) => d,
            Err(f) => {
                self.note_push(app, path, &f);
                return Err(f);
            }
        };
        let _held = self.writing.lock().map_err(|e| Fail::Other(e.to_string()))?;
        let mut state = app.notion_state();
        let in_repo = state.in_repo;
        let Some(d) = state.docs.values_mut().find(|d| d.path == path) else { return Ok(()) };
        match done {
            // Someone edited the page in Notion: their version waits beside what was typed here until one is picked.
            Err((page, remote)) => {
                app.notion_write(&sync::theirs_path(path), &md::page_markdown(&page, &remote), false).map_err(Fail::Other)?;
                app.notion_write(&blocks_path(path), &serde_json::json!({ "page": page, "blocks": remote }).to_string(), false).map_err(Fail::Other)?;
                d.edited = page["last_edited_time"].as_str().unwrap_or_default().to_string();
                d.synced_ms = now();
                d.state = NotionSync::ChangedInNotion;
            }
            Ok((made, wanted, fresh, page)) => {
                names.extend(made);
                write::learn(&wanted, &fresh, &mut names);
                write::prune(&mut names, &fresh);
                app.notion_write(&names_path(path), &serde_json::json!(names).to_string(), false).map_err(Fail::Other)?;
                app.notion_write(&blocks_path(path), &serde_json::json!({ "page": page, "blocks": fresh }).to_string(), false).map_err(Fail::Other)?;
                d.edited = page["last_edited_time"].as_str().unwrap_or_default().to_string();
                d.synced_ms = now();
                d.pushed_ms = Some(now());
                d.push_note = None;
                d.force = false;
                let (inside, links) = sync::edges(&fresh);
                d.children = inside.into_iter().chain(links.iter().cloned()).collect();
                d.links = links;
                // Typed again while this was on its way: that newer text stays waiting and goes next.
                if app.notion_read(&mine_path(path), false).as_deref() == Some(sent_text.as_str()) {
                    let text = md::page_markdown(&page, &fresh);
                    app.notion_write(path, &text, in_repo).map_err(Fail::Other)?;
                    app.notion_remove(&mine_path(path));
                    app.notion_remove(&sync::theirs_path(path));
                    d.hash = text_hash(&text);
                    d.state = NotionSync::Current;
                    d.pending_ms = None;
                } else {
                    d.pending_ms = Some(now());
                }
            }
        }
        let again = d.pending_ms.is_some() && d.state != NotionSync::ChangedInNotion;
        state.issue = None;
        app.set_notion_state(&state).map_err(|e| Fail::Other(e.to_string()))?;
        drop(_held);
        if again { self.push_page(app, path) } else { Ok(()) }
    }

    /// A new page in Notion under `parent`, with `markdown` as its content, read in as a doc here right away.
    pub fn create_page(&self, app: &App, parent: &NotionPlace, title: &str, markdown: &str) -> Result<NotionCreated, String> {
        let title = if title.trim().is_empty() { t!("Untitled", "제목 없음") } else { title.trim().to_string() };
        let (_, blocks) = md::titled("page.md", &format!("# {title}\n\n{}", tl_core::docs::frontmatter(markdown).1));
        let (page, tree) = self
            .link
            .with(|client| {
                let made = publish::create(client, parent, &title)?;
                let id = made["id"].as_str().unwrap_or_default().to_string();
                publish::append_tree(client, &id, &blocks, None)?;
                Ok((client.page(&id)?, client.tree(&id)?))
            })
            .map_err(|f| {
                self.link.note(&f);
                f.text()
            })?;
        let _held = self.writing.lock().map_err(|e| e.to_string())?;
        let mut state = app.notion_state();
        let id = page["id"].as_str().unwrap_or_default().to_string();
        let url = page["url"].as_str().unwrap_or_default().to_string();
        let path = format!("{DIR}/{}", file_name(&title, &id));
        let text = md::page_markdown(&page, &tree);
        app.notion_write(&path, &text, state.in_repo)?;
        app.notion_write(&blocks_path(&path), &serde_json::json!({ "page": page, "blocks": tree }).to_string(), false)?;
        // Under a page or database already read, it joins that tree; anywhere else it becomes a source of its own, so later syncs keep it.
        let above = match parent.kind {
            NotionKind::Page => state.docs.get(&parent.id).map(|d| (d.source.clone(), parent.id.clone())),
            NotionKind::Database => state.databases.get(&parent.id).map(|db| (db.source.clone(), format!("db:{}", db.id))),
        };
        let (source, parent_ref) = match above {
            Some((source, r)) => (source, Some(r)),
            None => {
                state.sources.push(NotionPlace { id: id.clone(), kind: NotionKind::Page, title: title.clone(), url: url.clone() });
                (id.clone(), None)
            }
        };
        if let Some(up) = state.docs.get_mut(&parent.id).filter(|_| parent.kind == NotionKind::Page) {
            up.children.push(id.clone());
        }
        if let Some(db) = state.databases.get_mut(&parent.id).filter(|_| parent.kind == NotionKind::Database) {
            db.rows += 1;
        }
        let doc = NotionDoc {
            path: path.clone(),
            page: id.clone(),
            title,
            url: url.clone(),
            source,
            edited: page["last_edited_time"].as_str().unwrap_or_default().to_string(),
            synced_ms: now(),
            hash: text_hash(&text),
            state: NotionSync::Current,
            head: app.notion_head(),
            icon: view::icon_of(&page),
            parent: parent_ref,
            pushed_ms: Some(now()),
            walk: tl_core::notion::WALK,
            ..NotionDoc::default()
        };
        state.docs.insert(id, doc);
        app.set_notion_state(&state).map_err(|e| e.to_string())?;
        drop(_held);
        app.notion_changed();
        Ok(NotionCreated { path, url, view: self.view(app) })
    }

    /// A page as Markdown: the copy kept here when it was read in, else straight from Notion.
    pub fn read(&self, app: Option<&App>, target: &str) -> Result<NotionRead, String> {
        if let Some(app) = app {
            let state = app.notion_state();
            let id = page_id(target);
            let known = state.docs.values().find(|d| d.path == target || id.as_deref().is_some_and(|i| d.page == i) || d.title.eq_ignore_ascii_case(target.trim()));
            if let Some(d) = known
                && let Some(markdown) = app.notion_read(&d.path, state.in_repo)
            {
                return Ok(NotionRead { title: d.title.clone(), url: d.url.clone(), path: Some(d.path.clone()), markdown });
            }
        }
        let id = page_id(target).ok_or_else(|| t!("Name a doc read from Notion, a page id or a Notion link.", "Notion에서 가져온 문서, 문서 ID 또는 Notion 링크를 지정해 주세요."))?;
        let (blocks, page) = self.link.with(|client| client.page(&id).and_then(|page| Ok((client.tree(&id)?, page)))).map_err(|f| f.text())?;
        Ok(NotionRead { title: page_title(&page), url: page["url"].as_str().unwrap_or_default().to_string(), path: None, markdown: md::page_markdown(&page, &blocks) })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_page_id_out_of_a_link() {
        let id = "1f2e3d4c-5b6a-7988-1f2e-3d4c5b6a7988";
        assert_eq!(super::page_id("https://www.notion.so/acme/Order-flow-1f2e3d4c5b6a79881f2e3d4c5b6a7988?pvs=4").as_deref(), Some(id));
        assert_eq!(super::page_id(id).as_deref(), Some(id));
        assert_eq!(super::page_id("docs/guide.md"), None);
    }
}
