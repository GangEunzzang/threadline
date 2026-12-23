//! Confluence for a repository: reading picked spaces and pages in as docs, on top of the connector.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tl_app::App;
use tl_core::confluence::{adf_path, is_confluence_path, ConfluenceChild, ConfluenceComment, ConfluencePublish, ConfluenceReply, ConfluenceConflict, ConfluenceDoc, ConfluenceSaved, ConfluenceFile, ConfluenceFound, ConfluenceIssue, ConfluencePage, ConfluencePlace, ConfluenceRead, ConfluenceState, ConfluenceView};
use tl_core::notion::NotionCrumb;
use tl_core::ports::Clock;
use tl_core::t;
use tl_integrations::confluence::auth::Confluence;
use tl_integrations::confluence::sync::{self, From};
use tl_integrations::confluence::{adf, cql_for, Fail, Shelf};

pub struct ConfluenceDesk {
    pub link: Confluence,
    busy: Mutex<HashSet<String>>,
    /// A page's attachments by page id and version, so opening it again asks nothing.
    files: Mutex<HashMap<String, Vec<ConfluenceFile>>>,
}

struct RepoShelf<'a>(&'a App);

impl Shelf for RepoShelf<'_> {
    fn read(&self, path: &str) -> Option<String> {
        self.0.confluence_read(path)
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.confluence_write(path, text)
    }
    fn remove(&self, path: &str) {
        if is_confluence_path(path) || path.ends_with(".adf") {
            self.0.confluence_remove(path);
        }
    }
}

fn now() -> i64 {
    crate::repos::SystemClock.now_ms()
}

/// A page id out of what was typed: an id, or a Confluence link with `/pages/<id>` or `pageId=<id>` in it.
pub fn page_id(target: &str) -> Option<String> {
    let t = target.trim();
    let digits = |s: &str| -> Option<String> {
        let d: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        (!d.is_empty()).then_some(d)
    };
    if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
        return Some(t.to_string());
    }
    t.split_once("/pages/").and_then(|(_, r)| digits(r)).or_else(|| t.split_once("pageId=").and_then(|(_, r)| digits(r)))
}

fn base64(bytes: &[u8]) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= chunk.len() { CHARS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn has_files(adf: &serde_json::Value) -> bool {
    match adf {
        serde_json::Value::Object(o) => (matches!(o.get("type").and_then(|t| t.as_str()), Some("media" | "mediaInline")) && o.get("attrs").is_some_and(|a| a["type"] != "external")) || o.get("content").is_some_and(has_files),
        serde_json::Value::Array(a) => a.iter().any(has_files),
        _ => false,
    }
}

impl ConfluenceDesk {
    pub fn system() -> Self {
        Self { link: Confluence::system(), busy: Mutex::default(), files: Mutex::default() }
    }

    fn key(app: &App) -> String {
        app.repo().display().to_string()
    }

    fn is_busy(&self, app: &App) -> bool {
        self.busy.lock().is_ok_and(|b| b.contains(&Self::key(app)))
    }

    fn issue_of(&self, fail: &Fail) -> ConfluenceIssue {
        self.link.note(fail);
        fail.issue(None)
    }

    pub fn view(&self, app: &App) -> ConfluenceView {
        let syncing = self.is_busy(app);
        let state = app.confluence_state();
        let mut docs: Vec<_> = state.docs.into_values().collect();
        docs.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
        ConfluenceView { connection: self.link.connection(), sources: state.sources, docs, synced_ms: state.synced_ms, syncing, issue: state.issue }
    }

    /// The spaces this account can see and, when something was typed, the pages that match it.
    pub fn find(&self, query: &str) -> ConfluenceFound {
        let q = query.trim().to_lowercase();
        let found = self.link.with(|c| {
            let spaces = c.spaces(250)?.into_iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q) || s.key.to_lowercase().contains(&q)).collect();
            let pages = c.search(&cql_for(query), 25)?;
            Ok((spaces, pages))
        });
        match found {
            Ok((spaces, pages)) => ConfluenceFound { spaces, pages, issue: None },
            Err(f) => ConfluenceFound { issue: Some(f.issue(None)), ..ConfluenceFound::default() },
        }
    }

    pub fn set_sources(self: &Arc<Self>, app: &App, sources: Vec<ConfluencePlace>) -> Result<ConfluenceView, String> {
        let mut state = app.confluence_state();
        state.sources = sources;
        app.set_confluence_state(&state).map_err(|e| e.to_string())?;
        self.sync(app)
    }

    /// Reads the picked sources again in the background; the view says when it is done.
    pub fn sync(self: &Arc<Self>, app: &App) -> Result<ConfluenceView, String> {
        if !self.busy.lock().is_ok_and(|mut b| b.insert(Self::key(app))) {
            return Ok(self.view(app));
        }
        let (me, app2) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            me.sync_now(&app2);
            if let Ok(mut b) = me.busy.lock() {
                b.remove(&Self::key(&app2));
            }
        });
        Ok(self.view(app))
    }

    fn sync_now(&self, app: &App) {
        let mut state = app.confluence_state();
        let head = app.notion_head();
        let run = self.link.with(|client| sync::sync(client, &mut state, &RepoShelf(app), &head, now()));
        if let Err(f) = run {
            state.issue = Some(self.issue_of(&f));
        }
        let mut saved = app.confluence_state();
        saved.docs = state.docs;
        saved.people = state.people;
        saved.synced_ms = state.synced_ms.or(saved.synced_ms);
        saved.issue = state.issue;
        let _ = app.set_confluence_state(&saved);
        app.confluence_changed();
    }

    fn crumbs(state: &ConfluenceState, parent: Option<&str>) -> Vec<NotionCrumb> {
        let mut out = Vec::new();
        let mut at = parent.map(String::from);
        while let Some(doc) = at.take().filter(|_| out.len() < 12).and_then(|id| state.docs.get(&id)) {
            out.push(NotionCrumb { title: doc.title.clone(), icon: None, path: Some(doc.path.clone()), database: None });
            at = doc.parent.clone();
        }
        out.reverse();
        out
    }

    fn files_of(&self, page: &str, version: u32) -> Vec<ConfluenceFile> {
        let key = format!("{page}@{version}");
        if let Some(known) = self.files.lock().ok().and_then(|f| f.get(&key).cloned()) {
            return known;
        }
        let Ok(found) = self.link.with(|c| c.files(page)) else { return Vec::new() };
        if let Ok(mut all) = self.files.lock() {
            all.insert(key, found.clone());
        }
        found
    }

    /// A page read from Confluence with its document as Confluence keeps it.
    pub fn page(&self, app: &App, path: &str) -> Result<ConfluencePage, String> {
        let state = app.confluence_state();
        let doc = state.docs.values().find(|d| d.path == path).ok_or_else(|| t!("{path} wasn't read from Confluence.", "{path}은(는) Confluence에서 가져온 문서가 아니에요."))?;
        let adf: serde_json::Value = app.confluence_read(&adf_path(path)).and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| t!("{} hasn't been read yet. Sync again.", "{} 문서를 아직 읽지 않았어요. 다시 동기화해 주세요.", doc.title))?;
        let mut below = Vec::new();
        let mut at = vec![doc.page.clone()];
        while let Some(id) = at.pop().filter(|_| below.len() < 400) {
            let mut kids: Vec<_> = state.docs.values().filter(|d| d.parent.as_deref() == Some(id.as_str())).collect();
            kids.sort_by_key(|d| d.position);
            for k in kids {
                below.push(ConfluenceChild { page: k.page.clone(), title: k.title.clone(), path: k.path.clone(), parent: k.parent.clone() });
                at.push(k.page.clone());
            }
        }
        let files = if has_files(&adf) { self.files_of(&doc.page, doc.version) } else { Vec::new() };
        Ok(ConfluencePage {
            path: doc.path.clone(),
            page: doc.page.clone(),
            title: doc.title.clone(),
            url: doc.url.clone(),
            space: doc.space.clone(),
            version: doc.version,
            edited: doc.edited.clone(),
            editor: doc.editor.clone(),
            labels: doc.labels.clone(),
            adf,
            crumbs: Self::crumbs(&state, doc.parent.as_deref()),
            below,
            pages: state.docs.values().map(|d| (d.page.clone(), d.path.clone())).collect::<BTreeMap<_, _>>(),
            files,
        })
    }

    /// An attachment as a `data:` address the page can show, downloaded once and kept on this Mac.
    pub fn file(&self, app: &App, page: &str, id: &str) -> Result<String, String> {
        let state = app.confluence_state();
        let doc = state.docs.get(page).ok_or_else(|| t!("That page wasn't read from Confluence.", "그 페이지는 Confluence에서 가져오지 않았어요."))?;
        let file = self.files_of(page, doc.version).into_iter().find(|f| f.id == id).ok_or_else(|| t!("That file isn't attached to the page any more.", "그 파일은 더 이상 페이지에 첨부되어 있지 않아요."))?;
        let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let kept = app.confluence_files(page).join(safe);
        if !kept.is_file() {
            self.link.with(|c| c.download(&file.url, &kept).map_err(Fail::Other)).map_err(|f| f.text())?;
        }
        let bytes = std::fs::read(&kept).map_err(|e| e.to_string())?;
        Ok(format!("data:{};base64,{}", if file.media_type.is_empty() { "application/octet-stream" } else { &file.media_type }, base64(&bytes)))
    }

    fn conflict(&self, state: &ConfluenceState, doc: &ConfluenceDoc, mine: &serde_json::Value, theirs: &serde_json::Value) -> ConfluenceConflict {
        let author = theirs["version"]["authorId"].as_str().unwrap_or_default().to_string();
        let editor = match state.people.get(&author) {
            Some(name) => name.clone(),
            None => self.link.with(|c| c.people(std::slice::from_ref(&author))).ok().and_then(|p| p.get(&author).cloned()).unwrap_or_default(),
        };
        ConfluenceConflict {
            title: theirs["title"].as_str().unwrap_or(&doc.title).to_string(),
            url: doc.url.clone(),
            version: theirs["version"]["number"].as_u64().unwrap_or(0) as u32,
            editor,
            edited: theirs["version"]["createdAt"].as_str().unwrap_or_default().to_string(),
            mine: adf::to_markdown(mine),
            theirs: adf::to_markdown(&adf::of_page(theirs)),
        }
    }

    /// Keeps a page as Confluence has it now and remembers it.
    fn take(&self, app: &App, page: &serde_json::Value, source: &str, space: &str) -> Result<ConfluenceDoc, String> {
        let mut state = app.confluence_state();
        let author = page["version"]["authorId"].as_str().unwrap_or_default().to_string();
        if !author.is_empty()
            && !state.people.contains_key(&author)
            && let Ok(found) = self.link.with(|c| c.people(std::slice::from_ref(&author)))
        {
            state.people.extend(found);
        }
        let head = app.notion_head();
        let doc = self.link.with(|c| sync::keep(c, &state, &RepoShelf(app), page, From { source, space, head: &head, now: now() })).map_err(|f| f.text())?;
        state.docs.insert(doc.page.clone(), doc.clone());
        app.set_confluence_state(&state).map_err(|e| e.to_string())?;
        app.confluence_changed();
        Ok(doc)
    }

    /// Saves a page to Confluence as its next version. `base` is the version the edit was made on: when Confluence has moved past it,
    /// nothing is written and both versions come back to choose from.
    pub fn save(&self, app: &App, path: &str, adf_doc: &serde_json::Value, base: u32, title: Option<&str>) -> Result<ConfluenceSaved, String> {
        let state = app.confluence_state();
        let doc = state.docs.values().find(|d| d.path == path).cloned().ok_or_else(|| t!("{path} wasn't read from Confluence.", "{path}은(는) Confluence에서 가져온 문서가 아니에요."))?;
        if adf_doc["type"] != "doc" || !adf_doc["content"].is_array() {
            return Err(t!("That isn't a page document.", "페이지 문서가 아니에요."));
        }
        let remote = self.link.with(|c| c.page(&doc.page)).map_err(|f| f.text())?;
        let at = remote["version"]["number"].as_u64().unwrap_or(0) as u32;
        if at != base {
            return Ok(ConfluenceSaved { doc: None, conflict: Some(self.conflict(&state, &doc, adf_doc, &remote)) });
        }
        let title = title.map(str::trim).filter(|t| !t.is_empty()).unwrap_or(&doc.title).to_string();
        let page = match self.link.with(|c| c.update_page(&doc.page, &title, adf_doc, at + 1, "").and_then(|_| c.page(&doc.page))) {
            Ok(p) => p,
            Err(Fail::Conflict(_)) => {
                let newer = self.link.with(|c| c.page(&doc.page)).map_err(|f| f.text())?;
                return Ok(ConfluenceSaved { doc: None, conflict: Some(self.conflict(&state, &doc, adf_doc, &newer)) });
            }
            Err(f) => return Err(f.text()),
        };
        Ok(ConfluenceSaved { doc: Some(self.take(app, &page, &doc.source, &doc.space)?), conflict: None })
    }

    /// Reads one page again, taking Confluence's version over what is kept here.
    pub fn refresh(&self, app: &App, path: &str) -> Result<ConfluenceDoc, String> {
        let state = app.confluence_state();
        let doc = state.docs.values().find(|d| d.path == path).cloned().ok_or_else(|| t!("{path} wasn't read from Confluence.", "{path}은(는) Confluence에서 가져온 문서가 아니에요."))?;
        let page = self.link.with(|c| c.page(&doc.page)).map_err(|f| f.text())?;
        self.take(app, &page, &doc.source, &doc.space)
    }

    /// Makes a page below a page read here. Nothing is made without `confirm`.
    pub fn create(&self, app: &App, parent: &str, title: &str, adf_doc: &serde_json::Value, confirm: bool) -> Result<ConfluenceDoc, String> {
        if !confirm {
            return Err(t!("Creating a Confluence page needs a confirmation.", "Confluence 페이지를 만들려면 확인이 필요해요."));
        }
        let title = title.trim();
        if title.is_empty() {
            return Err(t!("Give the page a title.", "페이지 제목을 입력해 주세요."));
        }
        let state = app.confluence_state();
        let above = state.docs.values().find(|d| d.page == parent || d.path == parent).cloned().ok_or_else(|| t!("Pick a page read from Confluence to put it under.", "Confluence에서 가져온 페이지 중 상위 페이지를 골라 주세요."))?;
        let page = self.link.with(|c| {
            let space = c.page(&above.page)?["spaceId"].as_str().unwrap_or_default().to_string();
            let made = c.create_page(&space, Some(&above.page), title, adf_doc)?;
            c.page(made["id"].as_str().unwrap_or_default())
        });
        let page = page.map_err(|f| match f {
            Fail::Other(m) if m.to_lowercase().contains("title") => t!("Confluence already has a page called “{title}” in that space. Pick another title.", "그 스페이스에 이미 “{title}” 페이지가 있어요. 다른 제목을 골라 주세요."),
            other => other.text(),
        })?;
        self.take(app, &page, &above.source, &above.space)
    }

    /// Copies a page into the repository as a Markdown doc of its own. The page in Confluence stays as it is.
    pub fn copy_in(&self, app: &App, path: &str) -> Result<String, String> {
        let state = app.confluence_state();
        let doc = state.docs.values().find(|d| d.path == path).ok_or_else(|| t!("{path} wasn't read from Confluence.", "{path}은(는) Confluence에서 가져온 문서가 아니에요."))?;
        let text = app.confluence_read(path).ok_or_else(|| t!("{} hasn't been read yet. Sync again.", "{} 문서를 아직 읽지 않았어요. 다시 동기화해 주세요.", doc.title))?;
        let name = tl_core::notion::file_name(&doc.title, "");
        let stem = name.trim_end_matches(".md").trim_matches('-');
        let stem = if stem.is_empty() { "confluence-page" } else { stem };
        let mut to = format!("docs/{stem}.md");
        let mut n = 2;
        while app.repo().join(&to).exists() {
            to = format!("docs/{stem}-{n}.md");
            n += 1;
        }
        let file = app.repo().join(&to);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&file, format!("{}
<!-- Copied from Confluence: {} (version {}) -->
", text.trim_end(), doc.url, doc.version)).map_err(|e| e.to_string())?;
        app.confluence_changed();
        Ok(to)
    }

    fn known(&self, app: &App, target: &str) -> Result<ConfluenceDoc, String> {
        let id = page_id(target);
        app.confluence_state()
            .docs
            .into_values()
            .find(|d| d.path == target || id.as_deref() == Some(d.page.as_str()) || d.title.eq_ignore_ascii_case(target.trim()))
            .ok_or_else(|| t!("{target} isn't a page read from Confluence here. Pick it in Settings → Confluence first.", "{target}은(는) 여기로 가져온 Confluence 페이지가 아니에요. 먼저 설정 → Confluence에서 골라 주세요."))
    }

    /// The comments on a page, newest thread last: those below it and those on a piece of its text, each with its replies.
    pub fn comments(&self, app: &App, path: &str) -> Result<Vec<ConfluenceComment>, String> {
        let doc = self.known(app, path)?;
        let mut state = app.confluence_state();
        let read = self.link.with(|c| {
            let mut all = Vec::new();
            for kind in ["footer", "inline"] {
                for top in c.comments(&doc.page, kind)? {
                    let replies = c.replies(top["id"].as_str().unwrap_or_default(), kind)?;
                    all.push((kind == "inline", top, replies));
                }
            }
            Ok(all)
        });
        let all = read.map_err(|f| f.text())?;
        let author = |v: &serde_json::Value| v["version"]["authorId"].as_str().unwrap_or_default().to_string();
        let mut unknown: Vec<String> = all.iter().flat_map(|(_, top, replies)| std::iter::once(author(top)).chain(replies.iter().map(author))).filter(|a| !a.is_empty() && !state.people.contains_key(a)).collect();
        unknown.sort();
        unknown.dedup();
        if !unknown.is_empty()
            && let Ok(found) = self.link.with(|c| c.people(&unknown))
        {
            state.people.extend(found);
            let mut saved = app.confluence_state();
            saved.people = state.people.clone();
            let _ = app.set_confluence_state(&saved);
        }
        let name = |v: &serde_json::Value| state.people.get(&author(v)).cloned().unwrap_or_default();
        let text = |v: &serde_json::Value| adf::to_markdown(&adf::of_page(v));
        let when = |v: &serde_json::Value| v["version"]["createdAt"].as_str().unwrap_or_default().to_string();
        let mut out: Vec<ConfluenceComment> = all
            .iter()
            .map(|(inline, top, replies)| ConfluenceComment {
                id: top["id"].as_str().unwrap_or_default().to_string(),
                inline: *inline,
                author: name(top),
                created: when(top),
                text: text(top),
                quote: top["properties"]["inlineOriginalSelection"].as_str().or_else(|| top["properties"]["inline-original-selection"].as_str()).map(String::from),
                resolved: matches!(top["resolutionStatus"].as_str(), Some("resolved")),
                replies: replies.iter().map(|r| ConfluenceReply { id: r["id"].as_str().unwrap_or_default().to_string(), author: name(r), created: when(r), text: text(r) }).collect(),
            })
            .collect();
        out.sort_by(|a, b| a.created.cmp(&b.created));
        Ok(out)
    }

    /// Adds a comment below a page, or a reply to one of its comments. Nothing is written without `confirm`.
    pub fn comment(&self, app: &App, path: &str, text: &str, reply_to: Option<&str>, confirm: bool) -> Result<Vec<ConfluenceComment>, String> {
        if !confirm {
            return Err(t!("Commenting in Confluence needs a confirmation.", "Confluence에 댓글을 달려면 확인이 필요해요."));
        }
        if text.trim().is_empty() {
            return Err(t!("Write the comment first.", "먼저 댓글을 써 주세요."));
        }
        let doc = self.known(app, path)?;
        let kind = match reply_to {
            Some(id) => Some(if self.comments(app, path)?.iter().any(|c| c.id == id && c.inline) { "inline" } else { "footer" }),
            None => None,
        };
        let body = adf::from_markdown(text).1;
        self.link.with(|c| c.comment(&doc.page, reply_to.zip(kind), &body)).map_err(|f| f.text())?;
        self.comments(app, path)
    }

    /// Resolves or reopens a comment on a piece of the page's text. Nothing is written without `confirm`.
    pub fn resolve_comment(&self, app: &App, path: &str, id: &str, resolved: bool, confirm: bool) -> Result<Vec<ConfluenceComment>, String> {
        if !confirm {
            return Err(t!("Resolving a Confluence comment needs a confirmation.", "Confluence 댓글을 해결하려면 확인이 필요해요."));
        }
        self.link.with(|c| c.resolve(id, resolved)).map_err(|f| f.text())?;
        self.comments(app, path)
    }

    /// Publishes a repository doc to Confluence: as a new page under `parent`, or as the next version of `page`.
    /// Without `confirm` it only says what it would do.
    pub fn publish(&self, app: &App, path: &str, parent: Option<&str>, page: Option<&str>, title: Option<&str>, confirm: bool) -> Result<ConfluencePublish, String> {
        if is_confluence_path(path) {
            return Err(t!("{path} is a page read from Confluence. Publish a doc of the repository.", "{path}은(는) Confluence에서 가져온 페이지예요. 저장소의 문서를 게시해 주세요."));
        }
        let text = app.confluence_read(path).ok_or_else(|| t!("There is no doc at {path}.", "{path}에 문서가 없어요."))?;
        let (heading, doc) = adf::from_markdown(&text);
        let asked = title.is_some_and(|t| !t.trim().is_empty());
        let title = title.map(str::trim).filter(|t| !t.is_empty()).map(String::from).or(heading).unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).trim_end_matches(".md").to_string());
        let blocks = doc["content"].as_array().map(Vec::len).unwrap_or(0) as u32;
        match (page, parent) {
            (Some(target), _) => {
                let known = self.known(app, target)?;
                // A page keeps its own title unless a new one is asked for.
                let plan = ConfluencePublish { action: "update".into(), title: if asked { title.clone() } else { known.title.clone() }, place: known.title.clone(), blocks, done: false, url: Some(known.url.clone()), version: Some(known.version + 1) };
                if !confirm {
                    return Ok(plan);
                }
                let remote = self.link.with(|c| c.page(&known.page)).map_err(|f| f.text())?;
                let at = remote["version"]["number"].as_u64().unwrap_or(0) as u32;
                if at != known.version {
                    return Err(t!("“{}” is at version {at} in Confluence, newer than the version {} read here. Sync, look at what changed, then publish again.", "“{}”은(는) Confluence에서 버전 {at}(으)로, 여기서 읽은 버전 {}보다 새로워요. 동기화해서 바뀐 내용을 확인한 뒤 다시 게시해 주세요.", known.title, known.version));
                }
                let saved = self.link.with(|c| c.update_page(&known.page, &plan.title, &doc, at + 1, "").and_then(|_| c.page(&known.page))).map_err(|f| f.text())?;
                let kept = self.take(app, &saved, &known.source, &known.space)?;
                Ok(ConfluencePublish { done: true, url: Some(kept.url), version: Some(kept.version), ..plan })
            }
            (None, Some(above)) => {
                let above = self.known(app, above)?;
                let plan = ConfluencePublish { action: "create".into(), title: title.clone(), place: above.title.clone(), blocks, done: false, url: None, version: None };
                if !confirm {
                    return Ok(plan);
                }
                let made = self.create(app, &above.page, &title, &doc, true)?;
                Ok(ConfluencePublish { done: true, url: Some(made.url), version: Some(made.version), ..plan })
            }
            (None, None) => Err(t!("Say where it goes: a parent page to create it under, or the page to update.", "어디로 보낼지 알려 주세요: 아래에 만들 상위 페이지 또는 업데이트할 페이지.")),
        }
    }

    /// A page as Markdown: the copy kept here when it was read in, else straight from Confluence.
    pub fn read(&self, app: Option<&App>, target: &str) -> Result<ConfluenceRead, String> {
        let id = page_id(target);
        if let Some(app) = app {
            let state = app.confluence_state();
            let known = state.docs.values().find(|d| d.path == target || id.as_deref() == Some(d.page.as_str()) || d.title.eq_ignore_ascii_case(target.trim()));
            if let Some(d) = known
                && let Some(markdown) = app.confluence_read(&d.path)
            {
                return Ok(ConfluenceRead { title: d.title.clone(), url: d.url.clone(), version: d.version, path: Some(d.path.clone()), markdown });
            }
        }
        let id = id.ok_or_else(|| t!("Name a doc read from Confluence, a page id or a Confluence link.", "Confluence에서 가져온 문서, 페이지 ID 또는 Confluence 링크를 지정해 주세요."))?;
        let (page, url) = self.link.with(|c| c.page(&id).map(|p| (c.web(&p["_links"]), p)).map(|(u, p)| (p, u))).map_err(|f| f.text())?;
        let title = page["title"].as_str().unwrap_or_default().to_string();
        Ok(ConfluenceRead { markdown: adf::page_markdown(&title, &adf::of_page(&page)), title, url, version: page["version"]["number"].as_u64().unwrap_or(0) as u32, path: None })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_page_id_out_of_a_link() {
        assert_eq!(super::page_id("https://acme.atlassian.net/wiki/spaces/ENG/pages/123456/Order+flow").as_deref(), Some("123456"));
        assert_eq!(super::page_id("https://acme.atlassian.net/wiki/pages/viewpage.action?pageId=77").as_deref(), Some("77"));
        assert_eq!(super::page_id("98765").as_deref(), Some("98765"));
        assert_eq!(super::page_id("docs/guide.md"), None);
        assert_eq!(super::base64(b"ab"), "YWI=");
    }
}
