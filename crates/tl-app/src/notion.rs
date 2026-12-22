//! What the Notion integration needs from a repository: its remembered state, where pages read from Notion are kept, and its docs.

use crate::{App, AppResult};
use std::path::PathBuf;
use tl_core::doc_index::{Commit, DocKind};
use tl_core::docs::DocEntry;
use tl_core::notion::{self, NotionState, PublishKind, STATE_KEY};
use tl_core::ports::{load_local, save_local};

impl App {
    pub fn notion_state(&self) -> NotionState {
        load_local(self.inner.ports.store.as_ref(), STATE_KEY)
    }

    pub fn set_notion_state(&self, state: &NotionState) -> AppResult<()> {
        Ok(save_local(self.inner.ports.store.as_ref(), STATE_KEY, state)?)
    }

    /// The docs list is read again, after pages came in or went.
    pub fn notion_changed(&self) {
        self.forget_doc_index();
    }

    pub fn notion_head(&self) -> String {
        self.inner.ports.vcs.head(self.repo()).unwrap_or_default()
    }

    /// Where a Notion-side file lives. Notion's version of a doc, kept while the two differ, and the block trees are always on this Mac;
    /// pages read in are too, unless the repository keeps them.
    fn notion_file(&self, path: &str, in_repo: bool) -> Option<PathBuf> {
        let records = &self.inner.ports.records;
        let here = records.private_root(self.repo());
        if let Some(doc) = path.strip_suffix(".theirs") {
            return Some(here.join("threadline/notion-theirs").join(format!("{}.md", doc.replace('/', "__"))));
        }
        if let Some(doc) = path.strip_suffix(".blocks") {
            return Some(here.join("threadline/notion-blocks").join(format!("{}.json", doc.replace(['/', ':'], "__"))));
        }
        notion::is_notion_path(path).then(|| if in_repo { records.path(self.repo(), path) } else { here.join(path) })
    }

    pub fn notion_read(&self, path: &str, in_repo: bool) -> Option<String> {
        match self.notion_file(path, in_repo) {
            Some(file) => std::fs::read_to_string(&file).ok().or_else(|| self.notion_file(path, !in_repo).and_then(|f| std::fs::read_to_string(f).ok())),
            None => self.inner.ports.docs.read(self.repo(), path).ok().flatten(),
        }
    }

    pub fn notion_write(&self, path: &str, text: &str, in_repo: bool) -> Result<(), String> {
        let done = match self.notion_file(path, in_repo) {
            Some(file) => {
                if let Some(dir) = file.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                if let Some(other) = self.notion_file(path, !in_repo).filter(|o| *o != file) {
                    let _ = std::fs::remove_file(other);
                }
                std::fs::write(file, text).map_err(|e| e.to_string())
            }
            None => self.inner.ports.docs.write(self.repo(), path, text).map_err(|e| e.0),
        };
        self.forget_doc_index();
        done
    }

    pub fn notion_remove(&self, path: &str) {
        for in_repo in [false, true] {
            if let Some(file) = self.notion_file(path, in_repo) {
                let _ = std::fs::remove_file(file);
            }
        }
        self.forget_doc_index();
    }

    /// Moves the pages read from Notion between this Mac and the repository's `threadline/notion/`.
    pub fn notion_move(&self, paths: &[String], in_repo: bool) {
        for path in paths {
            if let Some(text) = self.notion_read(path, !in_repo) {
                let _ = self.notion_write(path, &text, in_repo);
            }
        }
    }

    /// Every doc that could go to Notion, with the kind it is published as.
    pub fn notion_doc_kinds(&self) -> AppResult<Vec<(String, PublishKind)>> {
        let view = self.docs_view()?;
        let mut out = Vec::new();
        for d in view.docs.iter().filter(|d| !d.obsolete) {
            let kind = match notion::publish_kind(&d.path, "") {
                Some(PublishKind::Docs) if d.kind == DocKind::Decision => PublishKind::Decisions,
                Some(PublishKind::Docs) if matches!(d.kind, DocKind::Agent | DocKind::Meta | DocKind::Changelog) => continue,
                Some(k) => k,
                None => PublishKind::Docs,
            };
            out.push((d.path.clone(), kind));
        }
        Ok(out)
    }

    /// This week's report as a doc, for the Reports kind.
    pub fn notion_report(&self) -> (String, String) {
        let report = self.report(tl_core::report::Period::ThisWeek);
        let day = report.from_ms.div_euclid(86_400_000);
        (format!("threadline/reports/week-{day}.md"), format!("# {}\n\n{}", report.title, report.markdown))
    }

    /// A page read from Notion has no commit of its own, so it is out of date when the code it points at changed after it was read.
    pub(crate) fn flag_notion_docs(&self, docs: &mut [DocEntry], history: &[Commit]) {
        if !docs.iter().any(|d| tl_core::external::is_external_path(&d.path)) {
            return;
        }
        let (state, other) = (self.notion_state(), self.confluence_state());
        for d in docs.iter_mut().filter(|d| tl_core::external::is_external_path(&d.path)) {
            let head = state.docs.values().find(|n| n.path == d.path).map(|n| n.head.clone()).or_else(|| other.docs.values().find(|n| n.path == d.path).map(|n| n.head.clone())).unwrap_or_default();
            let read_at = (!head.is_empty() && history.iter().any(|c| c.sha.starts_with(&head) || head.starts_with(&c.sha))).then_some(head);
            d.stale = match read_at {
                Some(sha) => tl_core::doc_index::staleness(&d.path, &d.refs, history, Some(&sha), false),
                None => None,
            };
        }
    }
}
