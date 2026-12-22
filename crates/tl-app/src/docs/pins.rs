use super::{prompt, Built};
use crate::{App, AppError, AppResult};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tl_core::doc_check::{self, CheckReport};
use tl_core::doc_index::DocKind;
use tl_core::doc_pins::{self, Code, DocPin, DocPins, PinOp, PinSuggestion, PinView, Route};
use tl_core::docs::DocsView;
use tl_core::{t, FeatureId};

/// The repository's files as pins read them, through the files port, each read once.
pub(crate) struct PortCode<'a> {
    app: &'a App,
    root: PathBuf,
    files: Arc<Vec<String>>,
    seen: RefCell<HashMap<String, Option<String>>>,
}

impl<'a> PortCode<'a> {
    pub(crate) fn new(app: &'a App, root: &Path) -> Self {
        let files = app.inner.ports.files.index(root).unwrap_or_default();
        PortCode { app, root: root.to_path_buf(), files, seen: RefCell::new(HashMap::new()) }
    }
}

impl Code for PortCode<'_> {
    fn read(&self, path: &str) -> Option<String> {
        if let Some(t) = self.seen.borrow().get(path) {
            return t.clone();
        }
        let text = self.app.inner.ports.files.read(&self.root, path).ok().filter(|c| !c.truncated).and_then(|c| c.body).filter(|b| !b.starts_with("data:"));
        self.seen.borrow_mut().insert(path.to_string(), text.clone());
        text
    }

    fn files(&self) -> &[String] {
        &self.files
    }
}

fn pinnable(kind: DocKind) -> bool {
    !matches!(kind, DocKind::Changelog | DocKind::Agent | DocKind::Meta)
}

pub(crate) fn routes(scan: &tl_core::reference::ReferenceScan) -> Vec<Route<'_>> {
    scan.api.iter().map(|o| Route { method: &o.method, path: &o.path, file: &o.file, line: o.line }).collect()
}

/// Every doc's pins and suggestions; pins whose paragraph was edited or whose code moved are settled first.
pub(crate) fn all_pins(app: &App, built_docs: &[tl_core::DocEntry], texts: &[(String, String)], saved: Option<&tl_core::doc_index::DocIndex>, scan: &tl_core::reference::ReferenceScan) -> (Vec<DocPins>, Option<tl_core::doc_index::DocIndex>) {
    let code = PortCode::new(app, app.repo());
    let files = code.files.clone();
    let index = tl_core::doc_index::RepoIndex::new(&files);
    let routes = routes(scan);
    let mut out = Vec::new();
    let mut settled = saved.cloned();
    let mut changed = false;
    for (d, (_, text)) in built_docs.iter().zip(texts) {
        let wiki = tl_core::wiki::is_wiki_path(&d.path);
        if !pinnable(d.kind) || d.generated && !wiki || d.obsolete {
            continue;
        }
        let own = wiki.then(|| tl_core::wiki::without_generated(text));
        let text = own.as_ref().unwrap_or(text);
        let blocks = doc_pins::blocks(text);
        let mut pins: Vec<DocPin> = saved.and_then(|i| i.docs.iter().find(|e| e.path == d.path)).map(|e| e.pins.clone()).unwrap_or_default();
        for p in pins.iter_mut() {
            changed |= doc_pins::settle(p, &blocks, &code);
        }
        // A wiki page's prose is pinned to the code it names without asking, so it is flagged when that code changes.
        if wiki && saved.is_some_and(|i| i.docs.iter().any(|e| e.path == d.path)) {
            for s in doc_pins::suggest(&d.path, text, &pins, &routes, &code, &index) {
                let lines = s.symbol.is_none().then_some((s.start, s.end));
                if let Some(p) = blocks.iter().find(|b| b.text == s.block).and_then(|b| doc_pins::pin(b, &s.file, s.symbol.as_deref(), lines, &code)) {
                    pins.push(p);
                    changed = true;
                }
            }
        }
        if let Some(index) = settled.as_mut()
            && let Some(e) = index.docs.iter_mut().find(|e| e.path == d.path)
        {
            e.pins = pins.clone();
        }
        let views: Vec<PinView> = pins.iter().map(|p| doc_pins::view(p, &blocks, &code)).collect();
        let suggested = if d.refs.is_empty() && !text.contains('`') { Vec::new() } else { doc_pins::suggest(&d.path, text, &pins, &routes, &code, &index) };
        if !views.is_empty() || !suggested.is_empty() {
            out.push(DocPins { path: d.path.clone(), pins: views, suggested });
        }
    }
    (out, settled.filter(|_| changed))
}

impl App {
    /// Pins, unpins, keeps or rewrites a paragraph's pin.
    pub fn pin_doc(&self, path: &str, op: PinOp) -> AppResult<DocsView> {
        let built = self.doc_index()?;
        let Some(doc) = built.docs.iter().find(|d| d.path == path) else {
            return Err(AppError::Rejected(t!("{path} isn't in the repository anymore.", "{path} 문서가 저장소에 더 이상 없어요.")));
        };
        let text = built.texts.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone()).unwrap_or_default();
        let text = if tl_core::wiki::is_wiki_path(path) { tl_core::wiki::without_generated(&text) } else { text };
        let code = PortCode::new(self, self.repo());
        let blocks = doc_pins::blocks(&text);
        let mut pins: Vec<DocPin> = built.saved.as_ref().and_then(|i| i.docs.iter().find(|e| e.path == path)).map(|e| e.pins.clone()).unwrap_or_default();
        let gone = || AppError::Rejected(t!("That pin is gone. The doc may have changed.", "그 고정은 없어요. 문서가 바뀌었을 수 있어요."));
        match &op {
            PinOp::Add { .. } | PinOp::AddAll => {
                let files = code.files.clone();
                let index = tl_core::doc_index::RepoIndex::new(&files);
                let suggested = doc_pins::suggest(path, &text, &pins, &routes(&built.scan), &code, &index);
                let picked: Vec<&PinSuggestion> = suggested.iter().filter(|s| matches!(&op, PinOp::AddAll) || matches!(&op, PinOp::Add { id: want } if *want == s.id)).collect();
                if picked.is_empty() {
                    return Err(gone());
                }
                for s in picked {
                    let Some(b) = blocks.iter().find(|b| b.text == s.block) else { continue };
                    let lines = s.symbol.is_none().then_some((s.start, s.end));
                    if let Some(p) = doc_pins::pin(b, &s.file, s.symbol.as_deref(), lines, &code) {
                        pins.push(p);
                    }
                }
            }
            PinOp::Remove { id } => {
                let before = pins.len();
                pins.retain(|p| p.id != *id);
                if pins.len() == before {
                    return Err(gone());
                }
            }
            PinOp::Keep { id } => {
                let p = pins.iter_mut().find(|p| p.id == *id).ok_or_else(gone)?;
                if !doc_pins::keep(p, &code) {
                    return Err(AppError::Rejected(t!("The code this paragraph is pinned to is gone. Unpin it instead.", "이 문단이 묶인 코드가 없어요. 고정을 풀어 주세요.")));
                }
            }
            PinOp::Rewrite { id } => {
                let p = pins.iter().find(|p| p.id == *id).ok_or_else(gone)?;
                let v = doc_pins::view(p, &blocks, &code);
                if self.updating(path) {
                    return Err(AppError::Rejected(t!("An update of {path} is already being drafted.", "{path} 문서 수정을 이미 만들고 있어요.")));
                }
                let text = prompt::rewrite(doc, &v);
                let feature = self.docs_round(&t!("Rewrite a paragraph of {title}", "{title} 문단 고치기", title = doc.title), &format!("Bring one paragraph of {path} in line with the code it is pinned to."), path)?;
                self.run_docs_agent(&feature, self.repo().to_string_lossy().into_owned(), text, false)?;
                return self.docs_view();
            }
        }
        self.edit_doc_index(|_, index| {
            if let Some(e) = index.docs.iter_mut().find(|e| e.path == path) {
                e.pins = pins;
            }
        })?;
        self.docs_view()
    }

    /// Stale pinned paragraphs, broken links and anchors, references to files and symbols that are gone, and the style rules.
    pub fn check_docs(&self) -> AppResult<CheckReport> {
        self.forget_doc_index();
        let built = self.doc_index()?;
        let code = PortCode::new(self, self.repo());
        let style = self.repo_config().ok().flatten().and_then(|c| c.docs_style);
        Ok(report(&built, &code, style.as_ref(), None))
    }

    /// The docs check as a feature's change leaves it: its pinned code and the docs it touches, read from its folder.
    pub fn check_feature_docs(&self, id: &FeatureId) -> AppResult<CheckReport> {
        let feature = self.load(id)?;
        let built = self.doc_index()?;
        let root = self.worktree_path(id, &feature);
        if !root.is_dir() {
            return Ok(CheckReport::default());
        }
        let changed: Vec<String> = feature.files.iter().map(|f| f.path.clone()).collect();
        let code = PortCode::new(self, &root);
        let style = self.repo_config().ok().flatten().and_then(|c| c.docs_style);
        Ok(report(&built, &code, style.as_ref(), Some(&changed)))
    }
}

/// The check over every doc, or, with `changed`, over pins on those files and the docs among them.
fn report(built: &Built, code: &dyn Code, style: Option<&doc_check::DocStyle>, changed: Option<&[String]>) -> CheckReport {
    let mut findings = Vec::new();
    let (mut docs, mut pins) = (0u32, 0u32);
    let files = code.files().to_vec();
    let index = tl_core::doc_index::RepoIndex::new(&files);
    let touched = |p: &str| changed.is_none_or(|c| c.iter().any(|x| x == p));
    for (d, (_, saved_text)) in built.docs.iter().zip(&built.texts) {
        let wiki = tl_core::wiki::is_wiki_path(&d.path);
        if !pinnable(d.kind) || d.generated && !wiki || d.obsolete {
            continue;
        }
        let text = if changed.is_some() && touched(&d.path) { code.read(&d.path).unwrap_or_else(|| saved_text.clone()) } else { saved_text.clone() };
        let text = if wiki { tl_core::wiki::without_generated(&text) } else { text };
        let blocks = doc_pins::blocks(&text);
        let own: Vec<DocPin> = built.saved.as_ref().and_then(|i| i.docs.iter().find(|e| e.path == d.path)).map(|e| e.pins.clone()).unwrap_or_default();
        let mine: Vec<&DocPin> = own.iter().filter(|p| changed.is_none_or(|c| c.contains(&p.file))).collect();
        let doc_counts = touched(&d.path) || !mine.is_empty();
        if !doc_counts {
            continue;
        }
        docs += 1;
        pins += mine.len() as u32;
        let views: Vec<PinView> = mine.iter().map(|p| doc_pins::view(p, &blocks, code)).collect();
        findings.extend(doc_check::pin_findings(&d.path, &views));
        if touched(&d.path) {
            findings.extend(doc_check::ref_findings(&d.path, &text, code, &index));
            if let Some(s) = style {
                findings.extend(doc_check::style(&d.path, &text, s));
            }
        }
    }
    findings.extend(doc_check::link_findings(&built.score.broken.iter().filter(|b| touched(&b.doc)).cloned().collect::<Vec<_>>()));
    CheckReport::new(findings, docs, pins)
}
