use crate::{App, AppError, AppResult};
use std::path::PathBuf;
use tl_core::files::{self, FileContent, FileDir, FileHit, FileRoot, FileTrashed, FileWrite};
use tl_core::{t, EventKind, FeatureId};

const SEARCH_LIMIT: usize = 50;

struct Scope {
    root: PathBuf,
    editable: bool,
    base: Option<String>,
}

fn read_only() -> AppError {
    AppError::Rejected(t!(
        "This feature has no folder yet, so its files are read-only.",
        "아직 기능 폴더가 없어 파일을 고칠 수 없어요."
    ))
}

impl App {
    /// The feature's folder when it exists; otherwise the repository, read-only.
    fn file_scope(&self, id: Option<&FeatureId>) -> AppResult<Scope> {
        let repo = Scope { root: self.repo().to_path_buf(), editable: false, base: None };
        let Some(id) = id else { return Ok(repo) };
        let feature = self.load(id)?;
        let folder = self.worktree_path(id, &feature);
        if !self.inner.ports.files.is_folder(&folder) {
            return Ok(repo);
        }
        Ok(Scope { root: folder, editable: true, base: feature.last_run.map(|r| r.base) })
    }

    pub fn list_files(&self, id: &FeatureId, dir: &str) -> AppResult<FileDir> {
        let scope = self.file_scope(Some(id))?;
        let ports = &self.inner.ports;
        let index = ports.files.index(&scope.root)?;
        let changes = ports.files.changes(&scope.root, scope.base.as_deref());
        let dir = dir.trim_matches('/');
        Ok(FileDir {
            root: FileRoot { root: scope.root.to_string_lossy().into_owned(), editable: scope.editable, total: index.len() as u64 },
            dir: dir.to_string(),
            entries: files::children(&index, dir, &changes, &ports.files.empty_dirs(&scope.root, dir)),
            changes: if dir.is_empty() { changes } else { Vec::new() },
        })
    }

    pub fn read_file(&self, id: &FeatureId, path: &str) -> AppResult<FileContent> {
        let scope = self.file_scope(Some(id))?;
        let mut content = self.inner.ports.files.read(&scope.root, path)?;
        content.read_only |= !scope.editable;
        Ok(content)
    }

    /// Saves an edit unless the file changed since it was read; the feature's changed files follow.
    pub fn write_file(&self, id: &FeatureId, path: &str, text: &str, version: &str) -> AppResult<FileWrite> {
        let scope = self.editable_scope(id)?;
        if text.len() as u64 > files::EDIT_LIMIT {
            return Err(AppError::Rejected(t!("Files over 1 MB open read-only.", "1MB가 넘는 파일은 읽기 전용이에요.")));
        }
        let written = self.inner.ports.files.write(&scope.root, path, text, version)?;
        if matches!(written, FileWrite::Saved { .. }) {
            self.refresh_changed_files(id);
        }
        Ok(written)
    }

    fn editable_scope(&self, id: &FeatureId) -> AppResult<Scope> {
        let scope = self.file_scope(Some(id))?;
        if !scope.editable {
            return Err(read_only());
        }
        Ok(scope)
    }

    fn trash_bin(&self) -> PathBuf {
        self.repo().join(".threadline").join("trash")
    }

    pub fn create_file(&self, id: &FeatureId, path: &str, dir: bool) -> AppResult<()> {
        let scope = self.editable_scope(id)?;
        self.inner.ports.files.create(&scope.root, path, dir)?;
        self.refresh_changed_files(id);
        Ok(())
    }

    pub fn rename_file(&self, id: &FeatureId, from: &str, to: &str) -> AppResult<()> {
        let scope = self.editable_scope(id)?;
        self.inner.ports.files.rename(&scope.root, from, to)?;
        self.refresh_changed_files(id);
        Ok(())
    }

    /// Moves a file or folder aside instead of erasing it, so the person can undo for a while.
    pub fn delete_file(&self, id: &FeatureId, path: &str) -> AppResult<FileTrashed> {
        let scope = self.editable_scope(id)?;
        let trashed = self.inner.ports.files.trash(&scope.root, path, &self.trash_bin())?;
        self.refresh_changed_files(id);
        Ok(trashed)
    }

    /// Deletes from this feature's folder that can still be put back.
    pub fn trashed_files(&self, id: &FeatureId) -> AppResult<Vec<FileTrashed>> {
        let scope = self.file_scope(Some(id))?;
        Ok(if scope.editable { self.inner.ports.files.trashed(&scope.root, &self.trash_bin()) } else { Vec::new() })
    }

    /// Copies files dropped from Finder into a folder of the feature.
    pub fn import_files(&self, id: &FeatureId, paths: &[String], dir: &str) -> AppResult<Vec<String>> {
        let scope = self.editable_scope(id)?;
        let sources: Vec<PathBuf> = paths.iter().map(PathBuf::from).filter(|p| p.is_absolute()).collect();
        let added = self.inner.ports.files.import(&scope.root, &sources, dir.trim_matches('/'))?;
        self.refresh_changed_files(id);
        Ok(added)
    }

    pub fn restore_file(&self, id: &FeatureId, token: &str) -> AppResult<String> {
        let scope = self.editable_scope(id)?;
        let path = self.inner.ports.files.restore(&scope.root, &self.trash_bin(), token)?;
        self.refresh_changed_files(id);
        Ok(path)
    }

    /// The file as it was when the feature started, for comparing changed images.
    pub fn base_file(&self, id: &FeatureId, path: &str) -> AppResult<Option<FileContent>> {
        let scope = self.file_scope(Some(id))?;
        Ok(self.inner.ports.files.read_base(&scope.root, scope.base.as_deref(), path)?)
    }

    fn refresh_changed_files(&self, id: &FeatureId) {
        let Ok(feature) = self.load(id) else { return };
        let Some(run) = feature.last_run.filter(|r| !r.running) else { return };
        let Ok(files) = self.inner.ports.vcs.changed_files(std::path::Path::new(&run.worktree), &run.base) else { return };
        if files != feature.files {
            let _ = self.record(id, EventKind::FilesChanged { run_id: run.run_id, files });
        }
    }

    /// Fuzzy file search over the feature's folder, or the repository when `id` is None.
    pub fn search_files(&self, id: Option<&FeatureId>, query: &str, limit: Option<u32>) -> AppResult<Vec<FileHit>> {
        let scope = self.file_scope(id)?;
        let ports = &self.inner.ports;
        let index = ports.files.index(&scope.root)?;
        let changes = ports.files.changes(&scope.root, scope.base.as_deref());
        let limit = limit.map(|l| l as usize).unwrap_or(SEARCH_LIMIT).clamp(1, 200);
        let hits = files::search(&index, query, limit, &changes);
        Ok(hits)
    }
}
