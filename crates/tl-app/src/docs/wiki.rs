use super::prompt;
use crate::{App, AppError, AppResult};
use tl_core::docs::DocsView;
use tl_core::reference::ReferenceScan;
use tl_core::t;
use tl_core::wiki::{self, WikiDoc, WikiInputs, WikiKind, WikiPageView};

impl App {
    fn wiki_docs(&self) -> Vec<WikiDoc> {
        let cached = self.inner.docs_cache.lock().ok().and_then(|c| c.as_ref().map(|c| c.built.docs.clone()));
        let docs = cached.unwrap_or_else(|| self.inner.ports.docs.list(self.repo(), &self.scan_scope()));
        docs.into_iter()
            .filter(|d| !d.obsolete && !wiki::is_wiki_path(&d.path))
            .map(|d| WikiDoc { tutorial: d.purpose == Some(tl_core::doc_health::Purpose::Tutorial), generated: d.generated || tl_core::reference::is_generated_path(&d.path), path: d.path, title: d.title, areas: d.areas, refs: d.refs })
            .collect()
    }

    /// The wiki pages the code has something for, as they would be written now.
    pub(crate) fn wiki_pages(&self, scan: &ReferenceScan) -> Vec<wiki::WikiPage> {
        let ports = &self.inner.ports;
        let root = self.repo();
        let map = ports.maps.read(root).ok().flatten().unwrap_or_default();
        let domains = self.domains_at_head();
        let files = ports.files.index(root).unwrap_or_default();
        let docs = self.wiki_docs();
        let areas = wiki::areas(&map, domains.as_deref(), &files, &docs);
        let edges = wiki::edges(&files, &|path| ports.files.read(root, path).ok().filter(|c| !c.truncated).and_then(|c| c.body).filter(|b| !b.starts_with("data:")));
        let frameworks = self.domain_frameworks();
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        wiki::render(&WikiInputs { name: &name, areas: &areas, files: &files, edges: &edges, scan, docs: &docs, frameworks: &frameworks })
    }

    /// The wiki as it stands for this code. A page is a file in `threadline/wiki/` only once it has text someone reviewed or wrote:
    /// those are rewritten in place, keeping prose and anything outside the markers. The rest are kept here, so the repository stays clean.
    pub(crate) fn write_wiki(&self, scan: &ReferenceScan) -> (Vec<WikiPageView>, Vec<(String, String)>) {
        let ports = &self.inner.ports;
        let mut out = Vec::new();
        let mut kept = Vec::new();
        for page in self.wiki_pages(scan) {
            let old = ports.docs.read(self.repo(), &page.path).ok().flatten();
            let by_hand = old.as_deref().is_some_and(|o| !o.contains(tl_core::reference::START));
            match (&old, wiki::merge(old.as_deref(), &page)) {
                (Some(_), Some(text)) if !by_hand => {
                    let _ = ports.docs.write(self.repo(), &page.path, &text);
                }
                (None, Some(text)) => kept.push((page.path.clone(), text)),
                _ => {}
            }
            out.push(WikiPageView { path: page.path, title: page.title, kind: page.kind, group: page.group, has_prose: false, by_hand, drafting: false });
        }
        (out, kept)
    }

    /// A wiki page that isn't a file yet, as it would be written.
    pub(crate) fn wiki_text(&self, path: &str) -> Option<String> {
        self.inner.reference.lock().ok()?.wiki_texts.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone())
    }

    /// Wiki pages that aren't files yet, as path, title and text.
    pub(crate) fn unsaved_wiki(&self) -> Vec<(String, String, String)> {
        let Ok(state) = self.inner.reference.lock() else { return Vec::new() };
        state.wiki_texts.iter().map(|(p, t)| (p.clone(), state.wiki.iter().find(|w| w.path == *p).map(|w| w.title.clone()).unwrap_or_default(), t.clone())).collect()
    }

    /// The wiki page of an area, when it has one.
    pub(crate) fn wiki_page_of(&self, area: &str) -> Option<String> {
        self.inner.reference.lock().ok()?.wiki.iter().find(|p| p.kind == WikiKind::Area && p.title == area && !p.by_hand).map(|p| p.path.clone())
    }

    /// Drafts the prose of one wiki page from the code it lists; the draft is reviewed on the Docs screen before it is saved.
    pub fn draft_wiki(&self, path: &str) -> AppResult<DocsView> {
        let page = self.inner.reference.lock().ok().and_then(|s| s.wiki.iter().find(|p| p.path == path).cloned());
        let Some(page) = page.filter(|p| !p.by_hand) else {
            return Err(AppError::Rejected(t!("{path} isn't a wiki page Threadline keeps.", "{path}은(는) Threadline이 관리하는 위키 문서가 아니에요.")));
        };
        if self.updating(path) {
            return Err(AppError::Rejected(t!("The text of {title} is already being drafted.", "{title} 글을 이미 만들고 있어요.", title = page.title)));
        }
        let text = self.read_doc(path)?;
        let ask = prompt::wiki(&page, path, &text);
        let id = self.docs_round(&t!("Write the {title} wiki page", "{title} 위키 글 쓰기", title = page.title), &format!("The prose of {path}, drafted from the code the page lists. Reviewed on the Docs screen."), path)?;
        self.run_docs_agent(&id, self.repo().to_string_lossy().into_owned(), ask, false)?;
        self.docs_view()
    }
}

/// What the agent wrote for a wiki page, as prose only: no title, no markers of its own.
pub(crate) fn prose_of(proposal: &tl_core::docs::ProposedDoc) -> Option<String> {
    let raw = match proposal.content.as_deref().filter(|c| !c.trim().is_empty()) {
        Some(c) => c.to_string(),
        None => proposal.edits.iter().map(|e| e.replace.as_str()).collect::<Vec<_>>().join("\n\n"),
    };
    let raw = wiki::prose(&raw).map(str::to_string).unwrap_or(raw);
    let kept: Vec<&str> = raw.lines().filter(|l| !l.trim_start().starts_with("<!-- threadline:")).collect();
    let mut text = kept.join("\n").trim().to_string();
    if text.starts_with("# ") {
        text = text.split_once('\n').map(|(_, rest)| rest.trim().to_string()).unwrap_or_default();
    }
    (!text.is_empty()).then_some(text)
}
