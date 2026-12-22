//! What the Confluence integration needs from a repository: its remembered state and where pages read from Confluence are kept.
//! They stay on this Mac: a page is its team's, not the repository's, until someone copies it in.

use crate::{App, AppResult};
use std::path::PathBuf;
use tl_core::confluence::{self, ConfluenceState, STATE_KEY};
use tl_core::ports::{load_local, save_local};

impl App {
    pub fn confluence_state(&self) -> ConfluenceState {
        load_local(self.inner.ports.store.as_ref(), STATE_KEY)
    }

    pub fn set_confluence_state(&self, state: &ConfluenceState) -> AppResult<()> {
        Ok(save_local(self.inner.ports.store.as_ref(), STATE_KEY, state)?)
    }

    pub fn confluence_changed(&self) {
        self.forget_doc_index();
    }

    /// Where downloaded attachments are kept, one folder per page.
    pub fn confluence_files(&self, page: &str) -> PathBuf {
        let safe: String = page.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        self.inner.ports.records.private_root(self.repo()).join("threadline/confluence-files").join(safe)
    }

    fn confluence_file(&self, path: &str) -> Option<PathBuf> {
        let here = self.inner.ports.records.private_root(self.repo());
        if let Some(doc) = path.strip_suffix(".adf") {
            return Some(here.join("threadline/confluence-adf").join(format!("{}.json", doc.replace('/', "__"))));
        }
        confluence::is_confluence_path(path).then(|| here.join(path))
    }

    pub fn confluence_read(&self, path: &str) -> Option<String> {
        match self.confluence_file(path) {
            Some(file) => std::fs::read_to_string(file).ok(),
            None => self.inner.ports.docs.read(self.repo(), path).ok().flatten(),
        }
    }

    pub fn confluence_write(&self, path: &str, text: &str) -> Result<(), String> {
        let file = self.confluence_file(path).ok_or_else(|| format!("{path} is not a Confluence page"))?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(file, text).map_err(|e| e.to_string())
    }

    pub fn confluence_remove(&self, path: &str) {
        if let Some(file) = self.confluence_file(path) {
            let _ = std::fs::remove_file(file);
        }
    }
}
