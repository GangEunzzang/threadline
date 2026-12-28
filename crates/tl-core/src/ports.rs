use crate::event::{Event, EventKind, FileChange};
use crate::ids::FeatureId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PortError(pub String);

impl PortError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

pub type PortResult<T> = Result<T, PortError>;

pub trait EventStore: Send + Sync {
    fn append(&self, feature: &FeatureId, kind: EventKind, at_ms: i64) -> PortResult<Event>;
    /// Appends only while `after` is still the feature's newest event; `None` when something was written since.
    fn append_after(&self, feature: &FeatureId, kind: EventKind, at_ms: i64, after: i64) -> PortResult<Option<Event>>;
    fn events(&self, feature: &FeatureId) -> PortResult<Vec<Event>>;
    fn feature_ids(&self) -> PortResult<Vec<FeatureId>>;
    /// Features pinned to the sidebar, in the order shown. Private to this machine.
    fn pins(&self) -> PortResult<Vec<FeatureId>>;
    fn set_pins(&self, ids: &[FeatureId]) -> PortResult<()>;
    /// Prompts saved for this repository, in the order they were saved. Private to this machine.
    fn prompts(&self) -> PortResult<Vec<crate::prompts::SavedPrompt>> {
        Ok(Vec::new())
    }
    fn set_prompts(&self, _prompts: &[crate::prompts::SavedPrompt]) -> PortResult<()> {
        Err(PortError::new("saved prompts aren't kept here"))
    }
    /// Terminal commands saved for this repository. Private to this machine.
    fn quick_commands(&self) -> PortResult<Vec<crate::quick::QuickCommand>> {
        Ok(Vec::new())
    }
    fn set_quick_commands(&self, _commands: &[crate::quick::QuickCommand]) -> PortResult<()> {
        Err(PortError::new("saved commands aren't kept here"))
    }
    /// A feature's terminal tabs. Private to this machine.
    fn term_layout(&self, _feature: &FeatureId) -> PortResult<Option<crate::terminal::TermLayout>> {
        Ok(None)
    }
    fn set_term_layout(&self, _feature: &FeatureId, _layout: &crate::terminal::TermLayout) -> PortResult<()> {
        Ok(())
    }
    /// What this Mac keeps about the repository's automations.
    fn automation_local(&self) -> PortResult<crate::automation::AutomationLocal> {
        Ok(Default::default())
    }
    fn set_automation_local(&self, _local: &crate::automation::AutomationLocal) -> PortResult<()> {
        Ok(())
    }
    /// Parts put to sleep while idle. Private to this machine.
    fn asleep(&self) -> PortResult<Vec<crate::resources::AsleepPart>> {
        Ok(Vec::new())
    }
    fn set_asleep(&self, _parts: &[crate::resources::AsleepPart]) -> PortResult<()> {
        Ok(())
    }
    fn ready_settings(&self) -> PortResult<crate::ready::ReadySettings> {
        Ok(Default::default())
    }
    fn set_ready_settings(&self, _settings: &crate::ready::ReadySettings) -> PortResult<()> {
        Ok(())
    }
    fn storage_settings(&self) -> PortResult<crate::storage::StorageSettings> {
        Ok(Default::default())
    }
    fn set_storage_settings(&self, _settings: &crate::storage::StorageSettings) -> PortResult<()> {
        Ok(())
    }
    /// What this Mac keeps about the map following the code.
    fn map_living(&self) -> PortResult<crate::living::LivingMap> {
        Ok(Default::default())
    }
    fn set_map_living(&self, _living: &crate::living::LivingMap) -> PortResult<()> {
        Ok(())
    }
    /// Clean-up proposals waiting for review and the ones turned down.
    /// A value this Mac keeps for the repository under `key`: settings and state that aren't part of any feature.
    fn local(&self, _key: &str) -> PortResult<Option<String>> {
        Ok(None)
    }
    fn set_local(&self, _key: &str, _value: &str) -> PortResult<()> {
        Ok(())
    }

    fn tidy(&self) -> PortResult<crate::tidy::TidyState> {
        Ok(Default::default())
    }
    fn set_tidy(&self, _state: &crate::tidy::TidyState) -> PortResult<()> {
        Ok(())
    }
    /// What reading the backend's code last found.
    fn domain_scan(&self) -> PortResult<Option<crate::domains::DomainScan>> {
        Ok(None)
    }
    fn set_domain_scan(&self, _scan: &crate::domains::DomainScan) -> PortResult<()> {
        Ok(())
    }
    /// What reading the code found about the requests it makes to backends.
    fn client_scan(&self) -> PortResult<Option<crate::api_links::ClientScan>> {
        Ok(None)
    }
    fn set_client_scan(&self, _scan: &crate::api_links::ClientScan) -> PortResult<()> {
        Ok(())
    }
    fn domain_living(&self) -> PortResult<crate::domains::DomainLiving> {
        Ok(Default::default())
    }
    fn set_domain_living(&self, _living: &crate::domains::DomainLiving) -> PortResult<()> {
        Ok(())
    }
    /// What the person allowed and dismissed on the Rules screen. Private to this machine.
    fn rules_local(&self) -> PortResult<crate::rules::RulesLocal> {
        Ok(Default::default())
    }
    fn set_rules_local(&self, _local: &crate::rules::RulesLocal) -> PortResult<()> {
        Ok(())
    }
}

/// Reads what the repository keeps on this Mac under `key`; the default when nothing was saved or it no longer parses.
pub fn load_local<T: serde::de::DeserializeOwned + Default>(store: &dyn EventStore, key: &str) -> T {
    store.local(key).ok().flatten().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub fn save_local<T: serde::Serialize>(store: &dyn EventStore, key: &str, value: &T) -> PortResult<()> {
    store.set_local(key, &serde_json::to_string(value).map_err(|e| PortError::new(e.to_string()))?)
}

/// Where a repository's record (`threadline/…`) is read and written: in the repository, or in the app data when it stays on this Mac.
/// Everything that touches those files asks here for the path, so both places behave the same.
pub trait Records: Send + Sync {
    fn mode(&self, repo: &Path) -> crate::record::RecordMode;
    /// The file behind a `threadline/…` path of this checkout (the repository or one of its feature folders).
    fn path(&self, checkout: &Path, rel: &str) -> PathBuf;
    /// The folder on this Mac that stands in for the repository while its record is kept here.
    fn private_root(&self, repo: &Path) -> PathBuf;
    fn set_mode(&self, repo: &Path, mode: crate::record::RecordMode) -> PortResult<()>;
    /// Record files at one place, as `threadline/…` paths.
    fn files(&self, repo: &Path, place: crate::record::RecordMode) -> Vec<String>;
    /// Copies the record from one place to the other. A file that different text would replace is saved aside first.
    fn copy(&self, repo: &Path, from: crate::record::RecordMode) -> PortResult<Vec<String>>;
    /// Deletes record files at one place, and the folders they leave empty.
    fn remove(&self, repo: &Path, place: crate::record::RecordMode, files: &[String]) -> PortResult<()>;
    /// Account names signed in on this Mac, to tell the person's own remotes from others'.
    fn accounts(&self) -> Vec<String> {
        Vec::new()
    }
    /// The repository's folder moved: its record on this Mac goes with it.
    fn moved(&self, _from: &Path, _to: &Path) {}
    /// A record file's text, wherever the record is kept.
    fn read_text(&self, _checkout: &Path, _rel: &str) -> Option<String> {
        None
    }
    fn write_text(&self, _checkout: &Path, _rel: &str, _text: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
}

/// Records that are always in the repository.
pub struct InRepo;

impl Records for InRepo {
    fn mode(&self, _repo: &Path) -> crate::record::RecordMode {
        crate::record::RecordMode::Repo
    }

    fn path(&self, checkout: &Path, rel: &str) -> PathBuf {
        checkout.join(rel)
    }

    fn private_root(&self, repo: &Path) -> PathBuf {
        repo.to_path_buf()
    }

    fn set_mode(&self, _repo: &Path, _mode: crate::record::RecordMode) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }

    fn files(&self, _repo: &Path, _place: crate::record::RecordMode) -> Vec<String> {
        Vec::new()
    }

    fn copy(&self, _repo: &Path, _from: crate::record::RecordMode) -> PortResult<Vec<String>> {
        Err(PortError::new("not supported"))
    }

    fn remove(&self, _repo: &Path, _place: crate::record::RecordMode, _files: &[String]) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
}

pub fn in_repo() -> Arc<dyn Records> {
    Arc::new(InRepo)
}

/// What Threadline collected about work done outside it, per repository, in the app data on this Mac.
pub trait CaptureStore: Send + Sync {
    fn settings(&self, repo: &Path) -> crate::capture::CaptureSettings;
    fn save_settings(&self, repo: &Path, settings: &crate::capture::CaptureSettings) -> PortResult<()>;
    fn sessions(&self, repo: &Path) -> Arc<Vec<crate::capture::OutsideSession>>;
    fn save_session(&self, repo: &Path, session: &crate::capture::OutsideSession) -> PortResult<()>;
    fn backfill(&self, repo: &Path) -> Option<Arc<crate::capture::Backfill>>;
    fn save_backfill(&self, repo: &Path, backfill: &crate::capture::Backfill) -> PortResult<()>;
    /// Thread ids with the feature each was adopted into.
    fn adopted(&self, repo: &Path) -> std::collections::BTreeMap<String, FeatureId>;
    fn save_adopted(&self, repo: &Path, adopted: &std::collections::BTreeMap<String, FeatureId>) -> PortResult<()>;
    /// Deletes everything collected for the repository; its settings stay.
    fn forget(&self, repo: &Path) -> PortResult<()>;
    fn stored(&self, repo: &Path) -> crate::capture::Stored;
}

pub trait SpecFiles: Send + Sync {
    fn write(&self, root: &Path, feature: &FeatureId, title: &str, body: &str) -> PortResult<()>;
}

pub trait Vcs: Send + Sync {
    fn head(&self, repo: &Path) -> PortResult<String>;
    fn checkout_paths(&self, _repo: &Path) -> PortResult<Vec<String>> {
        Ok(Vec::new())
    }
    fn create_worktree(&self, repo: &Path, path: &Path, branch: &str, base: &str) -> PortResult<()>;
    fn changed_files(&self, worktree: &Path, base: &str) -> PortResult<Vec<FileChange>>;
    fn ignore_locally(&self, repo: &Path, pattern: &str) -> PortResult<()>;
    /// Takes back a pattern `ignore_locally` added.
    fn unignore_locally(&self, _repo: &Path, _pattern: &str) -> PortResult<()> {
        Ok(())
    }
    /// The name commits made in this repository carry: yours.
    fn author(&self, _repo: &Path) -> Option<String> {
        None
    }
    /// The origin remote's address.
    fn remote_url(&self, _repo: &Path) -> Option<String> {
        None
    }
    /// Committed files under a folder, as repository paths.
    fn tracked(&self, _repo: &Path, _dir: &str) -> Vec<String> {
        Vec::new()
    }
    /// Puts a folder back as it was last committed: staged and unstaged changes to its committed files are dropped. Other files in it stay.
    fn restore_dir(&self, _repo: &Path, _dir: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Commits of the last `days` days on every branch, with the branches' tips.
    fn history(&self, _repo: &Path, _days: u32) -> PortResult<crate::capture::History> {
        Err(PortError::new("not supported"))
    }
    /// Deletes committed files in a commit of their own. False when there was nothing to commit or no branch to commit on.
    fn remove_committed(&self, _repo: &Path, _paths: &[String], _message: &str) -> PortResult<bool> {
        Err(PortError::new("not supported"))
    }
    /// What the folder changes against `base`, uncommitted and untracked files included, for rule checks.
    fn rule_changes(&self, _dir: &Path, _base: &str) -> Vec<crate::rule_checks::Changed> {
        Vec::new()
    }
    /// Messages of the commits on the folder's branch since `base`.
    fn messages_since(&self, _dir: &Path, _base: &str) -> Vec<String> {
        Vec::new()
    }
    /// The git hooks that run the rule checks.
    fn rule_hooks(&self, _repo: &Path) -> crate::rule_checks::HooksView {
        crate::rule_checks::HooksView::default()
    }
    /// Adds the rule checks to the repository's git hooks (calling `cli`), or takes them out.
    fn set_rule_hooks(&self, _repo: &Path, _cli: Option<&str>, _on: bool) -> PortResult<crate::rule_checks::HooksView> {
        Err(PortError::new("not supported"))
    }
    /// Blocks and overrides the rule checks logged, oldest first.
    fn check_log(&self, _repo: &Path) -> Vec<crate::rule_checks::CheckEvent> {
        Vec::new()
    }
    fn log_checks(&self, _repo: &Path, _events: &[crate::rule_checks::CheckEvent]) {}
    /// `commit_all` with extra environment for the commit's hooks.
    fn commit_all_with(&self, worktree: &Path, message: &str, _env: &[(&str, &str)]) -> PortResult<()> {
        self.commit_all(worktree, message)
    }
    fn file_diff(&self, worktree: &Path, base: &str, path: &str) -> PortResult<String>;
    fn current_branch(&self, repo: &Path) -> PortResult<String>;
    fn has_uncommitted(&self, repo: &Path) -> PortResult<bool>;
    fn commit_all(&self, worktree: &Path, message: &str) -> PortResult<()>;
    fn merge(&self, repo: &Path, branch: &str, message: &str) -> PortResult<String>;
    fn has_remote(&self, repo: &Path) -> bool;
    fn push(&self, worktree: &Path, branch: &str) -> PortResult<()>;
    fn remove_worktree(&self, repo: &Path, path: &Path) -> PortResult<()>;
    /// Checks an existing branch out again at `path`, after its folder was removed.
    fn restore_worktree(&self, repo: &Path, path: &Path, branch: &str) -> PortResult<()>;
    /// Sets `url` as `origin` and pushes the checked-out branch to it.
    fn add_origin(&self, _repo: &Path, _url: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Commits only `paths` that git already tracks, leaving anything else staged or changed as it is. False when there was nothing to commit.
    fn commit_paths(&self, _repo: &Path, _paths: &[&str], _message: &str) -> PortResult<bool> {
        Ok(false)
    }
    /// Starts tracking a new file unless the repository ignores it, so `commit_paths` can commit it.
    fn track(&self, _repo: &Path, _path: &str) -> PortResult<()> {
        Ok(())
    }
    /// Updates `origin/<branch>` (every branch when None) from the remote.
    fn fetch(&self, _repo: &Path, _branch: Option<&str>) -> PortResult<()> {
        Ok(())
    }
    /// Like `fetch`, giving up after a few seconds, for a check that runs before something else.
    fn fetch_quick(&self, repo: &Path, branch: Option<&str>) -> PortResult<()> {
        self.fetch(repo, branch)
    }
    /// The branch the checked-out branch tracks, such as `origin/feature`.
    fn upstream(&self, _dir: &Path) -> Option<String> {
        None
    }
    /// Moves the checkout up to `to`: a fast-forward of its branch, or a detached checkout of `to`.
    fn update_to(&self, _dir: &Path, _to: &str, _detach: bool) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// The remote's default branch name, such as `main`.
    fn default_branch(&self, _repo: &Path) -> Option<String> {
        None
    }
    /// The commit a branch or ref points at.
    fn resolve(&self, repo: &Path, _git_ref: &str) -> PortResult<String> {
        self.head(repo)
    }
    fn branches(&self, _repo: &Path) -> PortResult<crate::branch::BranchList> {
        Ok(crate::branch::BranchList::default())
    }
    /// Commits on `upstream` that the checkout at `dir` doesn't have.
    fn behind(&self, _dir: &Path, _upstream: &str) -> PortResult<u32> {
        Ok(0)
    }
    /// Merges `git_ref` into the checkout at `dir`; on conflicts the merge is undone and the files are listed.
    fn merge_in(&self, _dir: &Path, _git_ref: &str, _message: &str) -> PortResult<crate::branch::MergeIn> {
        Ok(crate::branch::MergeIn::Merged)
    }
    /// The newest commit two refs share.
    fn merge_base_of(&self, _repo: &Path, _a: &str, _b: &str) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    /// Paths that differ between two commits.
    fn changed_between(&self, _repo: &Path, _base: &str, _head: &str) -> PortResult<Vec<String>> {
        Err(PortError::new("not supported"))
    }
    /// Writes the files of a commit into an empty folder, without touching any checkout.
    fn export_tree(&self, _repo: &Path, _git_ref: &str, _into: &Path) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// The newest commit of `upstream` that the checkout at `dir` already contains.
    fn merge_base(&self, _dir: &Path, _upstream: &str) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    fn is_ancestor(&self, _dir: &Path, _ancestor: &str, _of: &str) -> bool {
        false
    }
    /// Replays the commits after `old_base` onto `onto`; on conflicts the rebase is undone and the files are listed.
    fn rebase_onto(&self, _dir: &Path, _onto: &str, _old_base: &str) -> PortResult<crate::branch::MergeIn> {
        Err(PortError::new("not supported"))
    }
    /// Pushes a branch whose history was rewritten, unless the remote moved since the last fetch.
    fn force_push(&self, worktree: &Path, branch: &str) -> PortResult<()> {
        self.push(worktree, branch)
    }
    /// What happened to each file changed since `base`, untracked files included.
    fn change_kinds(&self, _worktree: &Path, _base: &str) -> PortResult<Vec<(String, crate::ChangeKind)>> {
        Ok(Vec::new())
    }
    fn file_diff_with(&self, worktree: &Path, base: &str, path: &str, _options: DiffOptions) -> PortResult<String> {
        self.file_diff(worktree, base, path)
    }
    /// Uncommitted files, each with what is staged and what isn't.
    fn work_status(&self, _dir: &Path) -> PortResult<Vec<crate::WorkFile>> {
        Err(PortError::new("not supported"))
    }
    /// The staged (index against HEAD) or unstaged (working tree against index) patch of one file.
    fn work_diff(&self, _dir: &Path, _path: &str, _staged: bool) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    fn stage(&self, _dir: &Path, _paths: &[String]) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn unstage(&self, _dir: &Path, _paths: &[String]) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Applies a patch to the index only; `reverse` takes it back out.
    fn apply_to_index(&self, _dir: &Path, _patch: &str, _reverse: bool) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Commits what is staged and returns the new commit.
    fn commit_staged(&self, _dir: &Path, _message: &str, _amend: bool) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    /// The newest tag reachable from HEAD and when its commit was made, in milliseconds.
    fn last_tag(&self, _dir: &Path) -> Option<(String, i64)> {
        None
    }
    /// When a tag's or a commit's commit was made, in milliseconds; none when it isn't in the repository.
    fn commit_time(&self, _dir: &Path, _rev: &str) -> Option<i64> {
        None
    }
    /// Whether a commit is on another branch and not on the one checked out. One no branch has any more is on neither.
    fn on_another_branch(&self, _dir: &Path, _commit: &str) -> bool {
        false
    }
    /// Commits reachable from HEAD but not from `since`, oldest first, with the files each touched; an error when `since` isn't behind HEAD.
    fn commits_since(&self, _dir: &Path, _since: &str) -> PortResult<Vec<CommitFiles>> {
        Err(PortError::new("not supported"))
    }
    /// Subject lines of the newest commits reachable from `from`, newest first.
    fn recent_subjects(&self, _dir: &Path, _from: &str, _count: u32) -> PortResult<Vec<String>> {
        Ok(Vec::new())
    }
    /// The subject line of a commit.
    fn subject(&self, _dir: &Path, _commit: &str) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    /// The whole message of a commit.
    fn message(&self, dir: &Path, commit: &str) -> PortResult<String> {
        self.subject(dir, commit)
    }
    /// Some remote branch already has this commit.
    fn on_remote(&self, _dir: &Path, _commit: &str) -> bool {
        false
    }
    fn rename_branch(&self, _dir: &Path, _from: &str, _to: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// `origin/<branch>` exists.
    fn branch_pushed(&self, _dir: &Path, _branch: &str) -> bool {
        false
    }
    /// A commit holding the folder exactly as it is now, untracked files included, kept under `reference`; the index is left alone.
    fn review_snapshot(&self, _dir: &Path, _reference: &str) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    /// Files that differ between the commit `point` and the folder now, untracked files included.
    fn changes_since(&self, _dir: &Path, _point: &str) -> PortResult<Vec<FileChange>> {
        Err(PortError::new("not supported"))
    }
    fn diff_since(&self, _dir: &Path, _point: &str, _path: &str, _options: DiffOptions) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    /// A file's bytes at `rev`, or in the folder when `rev` is None; None when it isn't there.
    fn file_bytes(&self, _dir: &Path, _rev: Option<&str>, _path: &str) -> PortResult<Option<Vec<u8>>> {
        Err(PortError::new("not supported"))
    }
    /// Saves the folder's files as they are, tracked or not, as a commit nothing points at; returns its id.
    fn snapshot(&self, _worktree: &Path) -> PortResult<String> {
        Err(PortError::new("saving files is not supported"))
    }
    /// What putting the folder back to `snapshot` would change.
    fn snapshot_changes(&self, _worktree: &Path, _snapshot: &str) -> PortResult<Vec<SnapshotChange>> {
        Err(PortError::new("saving files is not supported"))
    }
    /// Puts the folder's files back as they were in `snapshot`, leaving commits and ignored files alone.
    fn restore_snapshot(&self, _worktree: &Path, _snapshot: &str) -> PortResult<Vec<SnapshotChange>> {
        Err(PortError::new("saving files is not supported"))
    }
    /// A bundle of `commit` under the ref `name`, leaving out what `since` already has.
    fn snapshot_patch(&self, _worktree: &Path, _base: &str, _snapshot: &str) -> PortResult<Vec<u8>> {
        Err(PortError::new("Snapshot patches are not supported"))
    }
    fn apply_reviewed_patch(&self, _worktree: &Path, _patch: &[u8]) -> PortResult<()> {
        Err(PortError::new("Snapshot patches are not supported"))
    }
    fn restore_snapshot_paths(&self, _worktree: &Path, _snapshot: &str, _paths: &[String]) -> PortResult<Vec<SnapshotChange>> {
        Err(PortError::new("Selective restore is not supported"))
    }
    /// Like `create_worktree`, but checks out only `folders` (and the files at the top).
    fn create_partial_worktree(&self, repo: &Path, path: &Path, branch: &str, base: &str, _folders: &[String]) -> PortResult<()> {
        self.create_worktree(repo, path, branch, base)
    }
    /// Limits an existing folder to `folders`; an empty list checks out everything again.
    fn set_partial(&self, _worktree: &Path, _folders: &[String]) -> PortResult<()> {
        Ok(())
    }
    /// How many files the repository tracks, and in which folders.
    fn layout(&self, _repo: &Path) -> PortResult<crate::setup::RepoLayout> {
        Ok(crate::setup::RepoLayout::default())
    }
    fn bundle(&self, _worktree: &Path, _commit: &str, _name: &str, _since: Option<&str>) -> PortResult<Vec<u8>> {
        Err(PortError::new("bundles are not supported"))
    }
    /// Applies a binary patch to the folder's files; returns the paths it touched.
    fn apply_patch(&self, _worktree: &Path, _patch: &[u8]) -> PortResult<Vec<String>> {
        Err(PortError::new("patches are not supported"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SnapshotChangeKind {
    /// The file is different now; it goes back.
    Changed,
    /// The file is new since; it is removed.
    Added,
    /// The file was deleted since; it comes back.
    Deleted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SnapshotChange {
    pub path: String,
    pub kind: SnapshotChangeKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffOptions {
    pub ignore_whitespace: bool,
    /// The whole file as context, so unchanged parts can be folded and opened in the app.
    pub full: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CheckOutcome {
    pub ok: bool,
    pub output: String,
    pub duration_ms: u64,
}

pub trait Checks: Send + Sync {
    fn suggest(&self, dir: &Path) -> Option<String>;
    fn run(&self, dir: &Path, command: &str) -> CheckOutcome;
    /// Like `run`, with extra environment variables for the command.
    fn run_with(&self, dir: &Path, command: &str, _env: &[(String, String)]) -> CheckOutcome {
        self.run(dir, command)
    }
}

pub struct PullRequest<'a> {
    pub dir: &'a Path,
    pub branch: &'a str,
    pub base: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub draft: bool,
}

pub trait PullRequests: Send + Sync {
    fn unavailable_reason(&self) -> Option<String>;
    fn open(&self, pr: PullRequest<'_>) -> PortResult<String>;
    fn status(&self, dir: &Path, url: &str) -> PortResult<crate::pr::PrStatus>;
    /// Merges now, or with `auto` once the repository's requirements pass.
    fn merge(&self, _dir: &Path, _url: &str, _style: crate::pr::MergeStyle, _auto: bool) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn cancel_auto_merge(&self, _dir: &Path, _url: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Takes a draft pull request out of draft.
    fn edit_body(&self, _dir: &Path, _url: &str, _body: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn request_review(&self, _dir: &Path, _url: &str, _reviewer: &str) -> PortResult<()> {
        Err(PortError::new("Review requests are not supported by this host"))
    }
    fn mark_ready(&self, _dir: &Path, _url: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// The repository's open pull requests, newest first.
    /// Pull requests touched in the last `days` days, in any state.
    fn recent(&self, _dir: &Path, _days: u32) -> PortResult<Vec<crate::capture::PrInfo>> {
        Err(PortError::new("not supported"))
    }
    /// The address of pull request `{number}` on the host, for ones only git knows.
    fn link(&self, _dir: &Path) -> Option<String> {
        None
    }
    fn open_list(&self, _dir: &Path) -> PortResult<Vec<crate::automation::OpenPr>> {
        Ok(Vec::new())
    }
    /// Why pull requests can't be opened for the repository at `dir`; None when they can.
    fn unavailable_at(&self, _dir: &Path) -> Option<String> {
        self.unavailable_reason()
    }
    /// Makes a new private repository named `name` on the host, sets it as `origin` of `dir` and pushes the checked-out branch. Returns its address.
    fn publish(&self, _dir: &Path, _name: &str) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    /// The host the repository at `dir` pushes to.
    fn host(&self, _dir: &Path) -> crate::pr::GitHost {
        crate::pr::GitHost::Github
    }
    /// Points the pull request at another base branch.
    fn retarget(&self, _dir: &Path, _url: &str, _base: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn threads(&self, _dir: &Path, _url: &str) -> PortResult<crate::pr::PrThreads> {
        Err(PortError::new("not supported"))
    }
    /// A pull request's title, text and branches, for starting work from its address.
    fn details(&self, _dir: &Path, _url: &str) -> PortResult<crate::links::PrDetails> {
        Err(PortError::new("not supported"))
    }
    /// Replies in a review thread, or comments on the pull request when `thread` is None.
    fn reply(&self, _dir: &Path, _url: &str, _thread: Option<&str>, _body: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn resolve(&self, _dir: &Path, _url: &str, _thread: &str, _resolved: bool) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Adds (`on`) or takes back your reaction on a comment.
    fn react(&self, _dir: &Path, _url: &str, _comment: &str, _reaction: crate::pr::Reaction, _on: bool) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Every host, whether it's connected, and what connecting it asks for.
    /// Your open pull requests with the checks on their latest commit, their review and whether the host would merge them.
    fn mine(&self, _dir: &Path) -> Result<Vec<crate::ci::PrWatch>, crate::ci::CiProblem> {
        Ok(Vec::new())
    }
    /// One pull request by number, whoever opened it.
    fn watch(&self, _dir: &Path, _number: u64) -> Result<crate::ci::PrWatch, crate::ci::CiProblem> {
        Err(crate::ci::CiProblem::Failed { message: "this host's checks can't be read".into() })
    }
    /// The log of a failed check's job, as the host prints it.
    fn failed_log(&self, _dir: &Path, _pr: &crate::ci::PrWatch, _check: &crate::ci::CiCheck) -> PortResult<String> {
        Err(PortError::new("this host's logs can't be read"))
    }
    /// Ways the repository allows merging a pull request.
    fn merge_methods(&self, _dir: &Path) -> Vec<crate::pr::MergeStyle> {
        Vec::new()
    }

    fn hosts(&self, _dir: &Path) -> Vec<crate::pr::HostStatus> {
        Vec::new()
    }
    /// Checks and saves a host's credentials in the system keychain; an empty map disconnects.
    fn connect(&self, _host: crate::pr::GitHost, _fields: &std::collections::BTreeMap<String, String>) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
}

pub trait Project: Send + Sync {
    fn preview(&self, dir: &Path) -> Option<crate::setup::Preview>;
    fn design_sources(&self, dir: &Path, scope: &crate::setup::ScanScope) -> crate::setup::DesignSources;
    /// The platforms the app in `dir` builds for, and its ids, for starter journey commands.
    fn stacks(&self, dir: &Path, scope: &crate::setup::ScanScope) -> crate::starter::StackHints;
    fn has_file(&self, dir: &Path, path: &str) -> bool;
    /// Whether `tool` comes with the packages the folder's package.json lists, so it is never a program to install on the Mac.
    fn package_tool(&self, _dir: &Path, _tool: &str) -> bool {
        false
    }
    /// Puts `from` at `to` as a copy-on-write clone (a link where cloning isn't possible), or as a link when asked.
    fn share(&self, _from: &Path, _to: &Path, _link: bool) -> PortResult<crate::machine::Shared> {
        Err(PortError::new("sharing folders isn't supported here"))
    }
    /// Writes a new file under `dir`, making its folders; `executable` sets the run bits.
    fn write_file(&self, dir: &Path, path: &str, body: &str, executable: bool) -> PortResult<()>;
}

pub trait DesignFiles: Send + Sync {
    /// Options an agent wrote under `dir` (relative to the worktree), as `<key>.html` files.
    fn variants(&self, worktree: &Path, dir: &str) -> Vec<crate::event::DesignVariant>;
    fn read(&self, worktree: &Path, path: &str) -> PortResult<String>;
    /// Saves an option's HTML at `path`, such as a revision edited by hand.
    fn write(&self, worktree: &Path, path: &str, html: &str) -> PortResult<()>;
    /// Wraps an image (a screenshot or an export from Figma) as `<dir>/<key>.html` so it can be compared and approved like any option.
    fn import_image(&self, worktree: &Path, dir: &str, key: &str, image: &Path) -> PortResult<crate::event::DesignVariant>;
    /// Real-page options the agent listed in `<dir>/options.json`.
    fn live_options(&self, worktree: &Path, dir: &str) -> Vec<crate::event::LiveOption>;
    /// Saves a screenshot of a real-page option as the HTML file at `path`, or a note when there is no screenshot.
    fn save_live(&self, worktree: &Path, path: &str, option: &crate::event::LiveOption, shot: Option<&Path>, note: &str) -> PortResult<()>;
    /// The option in one HTML file, such as a revised version, when the file exists.
    fn variant_at(&self, worktree: &Path, path: &str, key: &str) -> Option<crate::event::DesignVariant>;
    /// Every option file under `dir` right now, half-written ones included: its path and a number that changes when the file does.
    fn drafts(&self, _worktree: &Path, _dir: &str) -> Vec<(String, u64)> {
        Vec::new()
    }
    /// One option file as it is right now, when it exists.
    fn draft(&self, worktree: &Path, path: &str) -> Option<String> {
        self.read(worktree, path).ok()
    }
    /// Keeps a copy of an image a design starts from in `dir` and returns where it is; an image already there stays.
    fn keep_image(&self, image: &Path, _dir: &Path, _name: &str) -> PortResult<std::path::PathBuf> {
        Ok(image.to_path_buf())
    }
    /// An image as a `data:` URL.
    fn image_data(&self, _image: &Path) -> PortResult<String> {
        Err(PortError::new("no images here"))
    }
}

/// A page as photographed, and the address it ended up on.
pub struct PageShot {
    pub png: Vec<u8>,
    pub url: String,
    /// A password field is on the page.
    pub asks_password: bool,
}

/// Photographs pages in one browser kept open between them.
pub trait PageCamera: Send + Sync {
    fn shoot(&self, profile: &Path, url: &str) -> PortResult<PageShot>;
    /// Opens `url`, fills in the sign-in form it leads to and sends it once. The profile keeps the session.
    fn sign_in(&self, profile: &Path, url: &str, account: &crate::test_account::TestAccount) -> PortResult<()>;
    fn close(&self);
}

/// What came of photographing a map screen.
pub struct Photographed {
    /// What the page looks like, coarsely; the same for every page that led to one address.
    pub look: u64,
    /// Where the page led instead of its own address. No picture is kept then.
    pub led_to: Option<String>,
    /// The page that opened has a password field.
    pub asks_password: bool,
}

pub trait Captures: Send + Sync {
    fn capture(&self, repo: &Path, screen: &str, url: &str) -> PortResult<crate::library::Capture>;
    fn last(&self, repo: &Path, screen: &str) -> Option<crate::library::Capture>;
    /// Opens a visible browser sharing the captures' profile, so a person can sign in once for later captures.
    fn sign_in(&self, url: &str) -> PortResult<()>;
    /// Screenshots a page of the running app into a file, signed in like `capture`.
    fn capture_to(&self, url: &str, out: &Path) -> PortResult<()>;
    /// Like `capture_to`, in a window of the given size in CSS pixels; returns the PNG as base64.
    fn capture_sized(&self, url: &str, width: u32, height: u32, out: &Path) -> PortResult<String>;
    fn write_png(&self, out: &Path, png_base64: &str) -> PortResult<()>;
    /// Photographs a map screen at its own address, so what the page keeps for its origin applies.
    fn photograph(&self, _repo: &Path, _screen: &str, _url: &str) -> PortResult<Photographed> {
        Err(PortError::new("not supported"))
    }
    /// Signs in once at the form `url` leads to, for the photos that follow.
    fn sign_in_with(&self, _url: &str, _account: &crate::test_account::TestAccount) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// When a map screen was last photographed.
    fn photo_at(&self, _repo: &Path, _screen: &str) -> Option<i64> {
        None
    }
    /// A map screen's photo as a PNG, small or in full.
    fn photo(&self, _repo: &Path, _screen: &str, _full: bool) -> Option<Vec<u8>> {
        None
    }
    /// Closes the browser the photos were taken in.
    fn end_photos(&self) {}
    fn forget_photo(&self, _repo: &Path, _screen: &str) {}
    /// Closes the window `sign_in` opened: a browser profile serves one browser at a time.
    fn end_sign_in(&self) {}
}

pub trait DesignSystems: Send + Sync {
    /// The repository's default design set.
    fn read(&self, repo: &Path, scope: &crate::setup::ScanScope) -> crate::design_system::DesignSystemView;
    fn presets(&self) -> Vec<crate::design_system::PresetInfo>;
    fn fork(&self, repo: &Path, preset: &str, name: &str) -> PortResult<()>;
    fn save(&self, repo: &Path, tokens: &[crate::design_system::TokenValue]) -> PortResult<()>;
    fn import(&self, repo: &Path, file: &Path) -> PortResult<()>;
    /// Every design set of the repository. One that had a single design system before sets has that as its only set.
    fn sets(&self, repo: &Path, scope: &crate::setup::ScanScope) -> crate::design_system::DesignSetsView {
        let one = self.read(repo, scope);
        let info = crate::design_system::SetInfo { id: one.id.clone(), name: one.source.name.clone(), tokens: one.tokens.len() as u32, ..Default::default() };
        crate::design_system::DesignSetsView { default: one.id, sets: vec![info], ..Default::default() }
    }
    /// One set in full, when it exists.
    fn read_set(&self, repo: &Path, scope: &crate::setup::ScanScope, _set: &str) -> Option<crate::design_system::DesignSystemView> {
        Some(self.read(repo, scope))
    }
    /// Makes a set and returns its id.
    fn create(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _name: &str, _from: &crate::design_system::SetFrom) -> PortResult<String> {
        Err(PortError::new("not supported"))
    }
    fn rename(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _set: &str, _name: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn delete(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _set: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn set_default(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _set: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// The app folder a set belongs to, or none.
    fn set_app(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _set: &str, _app: Option<&str>) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    fn set_notes(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _set: &str, _notes: &str) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Saves one set's tokens: its own, or the values that differ in `theme`. An empty theme list removes the theme.
    fn save_set(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _set: &str, _theme: Option<&str>, _tokens: &[crate::design_system::TokenValue]) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Writes a set to `file` as design-tokens JSON.
    fn export(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _set: &str, _file: &Path) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// Remembers which token of `to` stands in for `token` of a design drawn with `from`; `None` forgets it.
    fn map_token(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _from: &str, _to: &str, _token: &str, _target: Option<&str>) -> PortResult<()> {
        Err(PortError::new("not supported"))
    }
    /// The token files an agent reads for a set: paths in the repository, or whole paths when the record is kept elsewhere.
    fn token_files(&self, repo: &Path, scope: &crate::setup::ScanScope, set: &str) -> Vec<String> {
        self.read_set(repo, scope, set).map(|v| v.files).unwrap_or_default()
    }
}

pub trait ConfigFile: Send + Sync {
    fn read(&self, root: &Path) -> PortResult<Option<crate::setup::RepoConfig>>;
    fn write(&self, root: &Path, config: &crate::setup::RepoConfig) -> PortResult<()>;
}

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    /// Local time minus UTC at that moment, for schedules written in local time.
    fn local_offset_ms(&self, _at_ms: i64) -> i64 {
        0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Detection {
    pub agent: String,
    pub label: String,
    pub installed: bool,
    pub version: Option<String>,
    /// Messages sent during a run reach it right away; otherwise they wait for the next turn.
    #[serde(default)]
    pub live_input: bool,
}

#[derive(Clone, Debug)]
pub struct RunRequest {
    pub cwd: PathBuf,
    pub prompt: String,
    pub resume_session: Option<String>,
    pub allow_commands: bool,
    pub read_only: bool,
    pub extra_dirs: Vec<PathBuf>,
    /// Continue `resume_session` only up to this message of it.
    pub resume_at: Option<String>,
    /// Continue in a copy of `resume_session`, leaving the saved one as it was.
    pub fork_session: bool,
    pub model: crate::model::ModelChoice,
    /// Tool rules allowed on top of the agent's defaults, e.g. `mcp__pencil` or `WebFetch(domain:docs.rs)`.
    pub allowed_tools: Vec<String>,
    /// Added to the agent's environment, e.g. so it can reach Threadline from the command line.
    pub env: Vec<(String, String)>,
    /// The config folder of the account to sign in with; None uses the agent's own.
    pub home: Option<PathBuf>,
    /// Run the agent on a machine elsewhere instead of this Mac; `cwd` is then only where the local end starts.
    pub remote: Option<crate::cloud::RemoteExec>,
}

/// Set in a run's environment to ask for files as the agent writes them, before they are on disk, from agents that can report that.
/// It travels there so a run request keeps the shape every caller builds.
pub const STREAM_WRITES: &str = "THREADLINE_STREAM_WRITES";

impl RunRequest {
    pub fn streams_writes(&self) -> bool {
        self.env.iter().any(|(name, _)| name == STREAM_WRITES)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProcessView {
    pub command: String,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub output: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommitFiles {
    pub id: String,
    pub subject: String,
    pub files: Vec<String>,
}

pub trait FeatureMaps: Send + Sync {
    fn read(&self, repo: &Path) -> PortResult<Option<crate::map::FeatureMap>>;
    fn write(&self, repo: &Path, map: &crate::map::FeatureMap) -> PortResult<()>;
    /// A first map from the code: routes and pages become screens, tests become journeys.
    fn draft(&self, repo: &Path, test_command: Option<&str>, scope: &crate::setup::ScanScope) -> crate::map::FeatureMap;
    /// The domain map of a backend, shared by the team as `threadline/domains.json`.
    fn read_domains(&self, _repo: &Path) -> PortResult<Option<crate::domains::DomainMap>> {
        Ok(None)
    }
    fn write_domains(&self, _repo: &Path, _map: &crate::domains::DomainMap) -> PortResult<()> {
        Ok(())
    }
    /// Reads the code without running it: endpoints with their full paths, tables, jobs and outside calls.
    fn scan_domains(&self, _repo: &Path, _scope: &crate::setup::ScanScope) -> crate::domains::DomainScan {
        crate::domains::DomainScan::default()
    }
    /// Reads a client app's code for the requests it makes, each with the screens of `map` whose code reaches it.
    fn scan_calls(&self, _repo: &Path, _scope: &crate::setup::ScanScope, _map: &crate::map::FeatureMap) -> crate::api_links::ClientScan {
        crate::api_links::ClientScan::default()
    }
}

/// Runs of map screens and the evidence their commands wrote, kept in the repository's `.threadline/runs/`.
pub trait MapRuns: Send + Sync {
    /// Makes an empty folder for a new run and returns it.
    fn folder(&self, repo: &Path, id: &str) -> PortResult<PathBuf>;
    fn save(&self, repo: &Path, run: &crate::evidence::MapRun) -> PortResult<()>;
    /// Runs of one screen, newest first.
    fn list(&self, repo: &Path, screen: &str) -> Vec<crate::evidence::MapRun>;
    /// Runs of every screen, newest first.
    fn all(&self, repo: &Path) -> Vec<crate::evidence::MapRun>;
    /// What each run folder holds on disk, folders without a run record included.
    fn disk(&self, repo: &Path) -> Vec<crate::storage::RunDisk>;
    fn remove_file(&self, repo: &Path, id: &str, name: &str);
    fn manifest(&self, repo: &Path, id: &str) -> Option<crate::evidence::Manifest>;
    /// A file inside a run's folder, as a data URL for images or text otherwise.
    fn file(&self, repo: &Path, id: &str, name: &str) -> PortResult<String>;
    /// Where a run's file is on disk, to hand to an agent.
    fn path(&self, repo: &Path, id: &str, name: &str) -> Option<PathBuf>;
    /// A run's screenshot decoded for comparing, when it is a PNG or JPEG.
    fn pixels(&self, repo: &Path, id: &str, name: &str) -> Option<crate::evidence::Pixels>;
    /// Whether two runs' files have the same bytes, for screenshots that can't be decoded.
    fn same_file(&self, repo: &Path, a: (&str, &str), b: (&str, &str)) -> bool;
    fn remove(&self, repo: &Path, id: &str);
    /// Writes an exported page, such as a prototype, wherever the person chose.
    fn export(&self, path: &Path, html: &str) -> PortResult<()>;
    /// Live video of a booted simulator or connected Android device, when this Mac can capture it.
    fn device_stream(&self, _device: &str) -> Option<crate::evidence::LiveStream> {
        None
    }
}

/// Markdown docs in a checkout (the repository or a feature folder). Paths are relative to `root`.
pub trait DocFiles: Send + Sync {
    fn list(&self, root: &Path, scope: &crate::setup::ScanScope) -> Vec<crate::docs::DocEntry>;
    /// None when the doc doesn't exist.
    fn read(&self, root: &Path, path: &str) -> PortResult<Option<String>>;
    fn write(&self, root: &Path, path: &str, text: &str) -> PortResult<()>;
    /// Removes the generated docs in `dir` that aren't in `keep`: parts of a reference page whose group is gone. Docs written by hand stay.
    fn keep_generated(&self, _root: &Path, _dir: &str, _keep: &[String]) {}
    /// An image a doc shows, as a data URL.
    fn image(&self, root: &Path, path: &str) -> PortResult<String>;
    /// Recent commits, newest first, and the paths changed but not committed yet. Empty outside git.
    fn history(&self, _root: &Path) -> (Vec<crate::doc_index::Commit>, std::collections::HashSet<String>) {
        Default::default()
    }
    /// Docs-site config files that may hold a sidebar, as path and text.
    fn site_configs(&self, _root: &Path) -> Vec<(String, String)> {
        Vec::new()
    }
    /// A number that changes when one of `paths` (or the map, the config or the docs index) changes on disk.
    fn stamp(&self, _root: &Path, _paths: &[String]) -> u64 {
        0
    }
    /// What the code at `root` says for generated reference pages: API operations, tables, environment variables and commands.
    fn reference(&self, _root: &Path, _scope: &crate::setup::ScanScope) -> crate::reference::ReferenceScan {
        Default::default()
    }
    /// Writes an exported docs site into `dir`, a folder anywhere on this Mac: each text file, and each image copied from the repository.
    /// Files already there that the export doesn't name are left alone. Returns the bytes written.
    fn export_site(&self, _root: &Path, _dir: &Path, _files: &[crate::doc_site::SiteFile], _assets: &[(String, String)]) -> PortResult<u64> {
        Err(PortError::new("not supported"))
    }
    /// `threadline/docs.json`, when the repository has one.
    fn load_index(&self, _root: &Path) -> Option<crate::doc_index::DocIndex> {
        None
    }
    fn save_index(&self, _root: &Path, _index: &crate::doc_index::DocIndex) -> PortResult<()> {
        Ok(())
    }
    /// Files that may hold agent rules, as absolute paths: the repository's (dot-folders included) and the agents' own folders under home.
    fn rule_candidates(&self, _root: &Path) -> Vec<String> {
        Vec::new()
    }
    /// The home folder rule files are shown against.
    fn rule_home(&self) -> Option<String> {
        None
    }
    /// What is at an absolute path. The rules crawl asks only about paths its policy allows.
    fn rule_stat(&self, _path: &str) -> crate::rules::Stat {
        crate::rules::Stat::Missing
    }
    fn rule_read(&self, _path: &str) -> Option<crate::rules::FileText> {
        None
    }
    fn rule_children(&self, _path: &str) -> Vec<String> {
        Vec::new()
    }
    /// When each of `paths` was last committed, however long ago. Paths changed since, untracked or outside git are left out.
    fn committed_ms(&self, _root: &Path, _paths: &[String]) -> std::collections::HashMap<String, i64> {
        Default::default()
    }
    /// The source files among `files` whose text has one of `needles`.
    fn files_naming(&self, _root: &Path, _files: &[String], _needles: &[String]) -> Vec<String> {
        Vec::new()
    }
}

/// Full text of a repository's docs and code in passages, kept on this Mac for questions asked of them.
pub trait PassageIndex: Send + Sync {
    /// The commit the index was last brought up to for a repository, and the hash each file was read at.
    fn state(&self, _repo: &str) -> (Option<String>, std::collections::HashMap<String, String>) {
        Default::default()
    }
    /// Replaces the passages of each file, all at once.
    fn put(&self, _repo: &str, _files: &[crate::ask::IndexedFile]) -> PortResult<()> {
        Ok(())
    }
    fn forget(&self, _repo: &str, _paths: &[String]) -> PortResult<()> {
        Ok(())
    }
    fn set_head(&self, _repo: &str, _head: &str) -> PortResult<()> {
        Ok(())
    }
    /// Passages naming any of the terms, best fit first.
    fn search(&self, _repo: &str, _terms: &[String], _limit: usize) -> PortResult<Vec<crate::ask::Candidate>> {
        Ok(Vec::new())
    }
}

/// An index that keeps nothing.
pub struct NoPassages;

impl PassageIndex for NoPassages {}

/// Files in a working folder, as the Files tab and file mentions see them.
pub trait WorkFiles: Send + Sync {
    fn is_folder(&self, path: &Path) -> bool;
    /// Every file git doesn't ignore, relative to `root`. Cached briefly, so repeated searches are cheap.
    fn index(&self, root: &Path) -> PortResult<Arc<Vec<String>>>;
    /// Files that differ from `base` (or from HEAD), with untracked files as added.
    fn changes(&self, root: &Path, base: Option<&str>) -> Vec<crate::files::ChangedPath>;
    fn read(&self, root: &Path, path: &str) -> PortResult<crate::files::FileContent>;
    /// Writes only when the file on disk is still `version`.
    fn write(&self, root: &Path, path: &str, text: &str, version: &str) -> PortResult<crate::files::FileWrite>;
    /// Folders inside `dir` with nothing in them, which the index can't show.
    fn empty_dirs(&self, root: &Path, dir: &str) -> Vec<String>;
    /// A new empty file or folder; fails when something is already there.
    fn create(&self, root: &Path, path: &str, dir: bool) -> PortResult<()>;
    fn rename(&self, root: &Path, from: &str, to: &str) -> PortResult<()>;
    /// Moves a file or folder into `bin`; its token puts it back.
    fn trash(&self, root: &Path, path: &str, bin: &Path) -> PortResult<crate::files::FileTrashed>;
    /// What was trashed from `root` and can still be put back, newest first.
    fn trashed(&self, root: &Path, bin: &Path) -> Vec<crate::files::FileTrashed>;
    /// Copies files or folders from elsewhere on this Mac into `dir`, never over something; returns the new paths.
    fn import(&self, root: &Path, sources: &[std::path::PathBuf], dir: &str) -> PortResult<Vec<String>>;
    /// Puts a trashed file or folder back where it was and returns its path.
    fn restore(&self, root: &Path, bin: &Path, token: &str) -> PortResult<String>;
    /// The file as it was at `base` (or HEAD); None when it didn't exist there.
    fn read_base(&self, root: &Path, base: Option<&str>, path: &str) -> PortResult<Option<crate::files::FileContent>>;
}

pub trait IssueTrackers: Send + Sync {
    fn status(&self, repo: &Path) -> Vec<crate::issues::TrackerStatus>;
    fn list(&self, repo: &Path, source: crate::issues::IssueSource, query: &str) -> PortResult<Vec<crate::issues::Issue>>;
    /// Saves credentials in the system keychain; an empty map disconnects.
    fn connect(&self, source: crate::issues::IssueSource, fields: &std::collections::BTreeMap<String, String>) -> PortResult<()>;
    /// One issue by its key (`#12`, `ABC-123`) or address. Without `source`, the connected tracker whose keys look like it.
    fn get(&self, _repo: &Path, _source: Option<crate::issues::IssueSource>, _key: &str) -> PortResult<crate::issues::Issue> {
        Err(PortError::new("not supported"))
    }
    /// The address of issue `{key}` in the connected tracker whose keys look like `sample`. May ask the tracker once.
    fn link(&self, _repo: &Path, _sample: &str) -> Option<String> {
        None
    }
}

/// Long-running commands the person starts: previews and terminal commands.
pub trait Processes: Send + Sync {
    fn start(&self, key: &str, dir: &Path, command: &str) -> PortResult<()> {
        self.start_with(key, dir, command, &[])
    }
    /// Like `start`, with extra environment variables for the command.
    fn start_with(&self, key: &str, dir: &Path, command: &str, env: &[(String, String)]) -> PortResult<()>;
    fn view(&self, key: &str) -> Option<ProcessView>;
    fn stop(&self, key: &str);
    /// Keys and process ids of the commands still running.
    fn running(&self) -> Vec<(String, u32)> {
        Vec::new()
    }
    /// True while process `pid` is a background service like this one, such as a second copy serving another data folder.
    fn service_alive(&self, _pid: u32) -> bool {
        false
    }
    /// Asks process `pid` to end, and ends it when it hasn't after a moment.
    fn terminate(&self, _pid: u32) -> PortResult<()> {
        Err(PortError::new("stopping a process isn't supported here"))
    }
    fn open_terminal(&self, dir: &Path, command: Option<&str>) -> PortResult<()>;
    /// The apps from `OpenApp::ALL` installed on this Mac.
    fn installed_apps(&self) -> Vec<crate::machine::OpenApp> {
        Vec::new()
    }
    fn open_in(&self, _app: crate::machine::OpenApp, _dir: &Path) -> PortResult<()> {
        Err(PortError::new("opening folders in other apps isn't supported here"))
    }
    /// An address that shows `upstream` with Threadline's element picker added to its pages.
    fn picker(&self, upstream: &str) -> PortResult<String> {
        Ok(upstream.to_string())
    }
    /// Like `picker`, sending the jar's cookies instead of the window's and keeping the ones the app sets.
    fn picker_with(&self, upstream: &str, _jar: Option<Arc<dyn CookieJar>>) -> PortResult<String> {
        self.picker(upstream)
    }
}

/// One browser profile's cookies, shared by the preview's proxy and screen captures.
pub trait CookieJar: Send + Sync {
    fn id(&self) -> String;
    fn header(&self, host: &str, path: &str, secure: bool) -> Option<String>;
    fn keep(&self, host: &str, path: &str, set_cookies: &[String]);
}

/// Browser profiles per repository, kept on this Mac.
pub trait Browser: Send + Sync {
    fn view(&self, repo: &Path) -> crate::browser::BrowserView;
    fn add(&self, repo: &Path, name: &str) -> PortResult<crate::browser::BrowserProfile>;
    fn rename(&self, repo: &Path, id: &str, name: &str) -> PortResult<()>;
    fn remove(&self, repo: &Path, id: &str) -> PortResult<()>;
    fn clear(&self, repo: &Path, id: &str) -> PortResult<()>;
    fn select(&self, repo: &Path, id: &str) -> PortResult<()>;
    fn jar(&self, repo: &Path, id: &str) -> Option<Arc<dyn CookieJar>>;
    /// Copies the cookies of `domain` and its subdomains from another browser (one of its profiles) into a profile. Returns how many.
    fn import(&self, repo: &Path, id: &str, source: &str, from_profile: Option<&str>, domain: &str) -> PortResult<u32>;
    /// The profile's cookies that haven't expired.
    fn cookies(&self, _repo: &Path, _id: &str) -> Vec<crate::browser::Cookie> {
        Vec::new()
    }
}

/// Environment settings, keychain secrets and the 1Password CLI.
pub trait Vault: Send + Sync {
    fn settings(&self, repo: &Path) -> crate::secrets::EnvSettings;
    fn save(&self, repo: &Path, settings: &crate::secrets::EnvSettings) -> PortResult<()>;
    fn secret(&self, repo: &Path, name: &str) -> Option<String>;
    fn set_secret(&self, repo: &Path, name: &str, value: &str) -> PortResult<()>;
    fn remove_secret(&self, repo: &Path, name: &str);
    fn one_password(&self) -> crate::secrets::ProviderStatus;
    fn op_read(&self, reference: &str) -> PortResult<String>;
    fn doppler(&self) -> crate::secrets::ProviderStatus;
    fn doppler_read(&self, reference: &str) -> PortResult<String>;
    /// `.env` files at the top of `dir`.
    fn env_files(&self, dir: &Path) -> Vec<String>;
    fn read_env_file(&self, dir: &Path, name: &str) -> Option<String>;
    /// Secret values this Mac read for a repository on an SSH host, held in memory there: keychain values by name, 1Password and Doppler values by reference.
    fn lend(&self, _repo: &Path, _keychain: &std::collections::BTreeMap<String, String>, _refs: &std::collections::BTreeMap<String, String>) -> PortResult<()> {
        Err(PortError::new(crate::t!("This service reads its own secrets.", "이 서비스는 비밀 값을 직접 읽어요.")))
    }
}

/// Output from a terminal pane, as it happens. `at` counts the pane's bytes before this chunk.
#[derive(Clone, Debug, PartialEq)]
pub enum TermOutput {
    Data { pane: String, at: u64, bytes: Vec<u8> },
    /// `asleep` when it was stopped to save memory and opens again where it left off.
    Exit { pane: String, code: Option<i32>, asleep: bool },
}

pub struct PaneSnapshot {
    pub data: Vec<u8>,
    pub end: u64,
    pub running: bool,
    pub exit_code: Option<i32>,
    /// Output the pane had before the background service restarted, if any.
    pub before: Vec<u8>,
}

/// Interactive terminals the daemon owns, so they outlive the window.
pub trait Terminals: Send + Sync {
    /// Starts `command` (or the login shell) in a new terminal, unless the pane already has one. True when it started now.
    fn open(&self, pane: &str, dir: &Path, command: Option<&str>, cols: u16, rows: u16) -> PortResult<bool>;
    fn snapshot(&self, pane: &str) -> Option<PaneSnapshot>;
    fn write(&self, pane: &str, data: &[u8]) -> PortResult<()>;
    fn resize(&self, pane: &str, cols: u16, rows: u16) -> PortResult<()>;
    /// Asks programs to draw again, for a window that comes back to a running pane.
    fn redraw(&self, _pane: &str) {}
    /// Saves every pane's output now, before the background service stops.
    fn flush(&self) {}
    fn close(&self, pane: &str);
    /// Running panes: process id and how long since anything was typed or shown.
    fn activity(&self) -> Vec<PaneActivity> {
        Vec::new()
    }
    /// Stops a pane's program but keeps its output, so opening it again shows what it had.
    fn sleep(&self, pane: &str) {
        self.close(pane);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneActivity {
    pub pane: String,
    pub pid: Option<u32>,
    pub idle_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AgentEvent {
    Session(String),
    Text(String),
    Tool { name: String, target: String },
    /// The agent asked a question it can't go on without.
    Asked(String),
    Refused { name: String, target: String, rule: String },
    Finished { ok: bool, summary: Option<String>, duration_ms: u64, cost_usd: Option<f64> },
    /// The agent's last message in its session at the end of a turn.
    Checkpoint(String),
    Compacted { before_tokens: Option<u64>, after_tokens: Option<u64>, summary: Option<String> },
    TaskStarted { id: String, handle: String, kind: crate::session::TaskKind, name: String, description: String, prompt: String },
    TaskStep { id: String, tool: String, target: String },
    TaskFinished { id: String, status: crate::session::TaskStatus, summary: Option<String>, duration_ms: u64 },
    /// Tokens in the context window after the latest reply; `window` once the agent reports it.
    Context { used: u64, window: Option<u64>, model: Option<String> },
    /// Plan limits as the agent reported them mid-run. `hit` means it stopped working because one ran out.
    Limits { windows: Vec<crate::usage::LimitWindow>, hit: bool, resets_ms: Option<i64> },
    /// Tokens this run used.
    Usage(TokenUsage),
    /// How long the prompt cache lives after this run's latest request, in seconds.
    CacheTtl(u32),
    /// A file the agent is writing, as far as it has come; it is not on disk yet.
    Draft { path: String, text: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
}

pub type AgentSink = Arc<dyn Fn(AgentEvent) + Send + Sync>;

pub trait RunHandle: Send + Sync {
    fn cancel(&self);
    fn pid(&self) -> Option<u32> {
        None
    }
    /// Hands a message to the running session. Fails when the agent can't take input mid-run or the run is ending.
    fn send(&self, _text: &str) -> PortResult<()> {
        Err(PortError::new("this agent can't take messages while it works"))
    }
    /// Stops one helper the agent started, by the handle it reported, and leaves the run going.
    fn stop_task(&self, _handle: &str) -> PortResult<()> {
        Err(PortError::new("this agent can't stop one helper on its own"))
    }
}

pub trait AgentDriver: Send + Sync {
    fn id(&self) -> &str;
    fn label(&self) -> &str;
    fn detect(&self) -> Detection;
    /// Reads image files named in a prompt, so it can work from a screenshot.
    fn sees_images(&self) -> bool {
        true
    }
    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>>;
    /// Runs can continue a saved session by id.
    fn can_resume(&self) -> bool {
        false
    }
    /// Whether the next run can go on with this session; if not, it starts a new one with a recap of the thread.
    fn resumes(&self, _session: &str) -> bool {
        true
    }
    /// Runs can continue a session from one of its messages, in a copy (rewind, fork, `/compact`).
    fn can_rewind(&self) -> bool {
        false
    }
    /// Sessions this agent saved whose folder is `root` or inside it, newest first; `query` keeps those that mention it.
    fn sessions(&self, _root: &Path, _query: &str) -> Vec<crate::session::SessionSummary> {
        Vec::new()
    }
    /// Sessions saved for a folder that were touched since `since_ms`, with what was asked and the files written.
    fn saved_sessions(&self, root: &Path, since_ms: i64) -> Vec<crate::session::SavedSession> {
        self.sessions(root, "").into_iter().filter(|s| s.updated_ms >= since_ms).filter_map(|s| self.transcript(&s.id)).map(crate::session::SavedSession::from_transcript).collect()
    }
    /// The transcript with turn `around` in it, when the newest turns alone would leave it out.
    fn transcript_around(&self, id: &str, _around: u32) -> Option<crate::session::Transcript> {
        self.transcript(id)
    }
    fn transcript(&self, _id: &str) -> Option<crate::session::Transcript> {
        None
    }
    /// Models the person can pick; empty when the agent offers no choice.
    fn models(&self) -> crate::model::AgentModels {
        crate::model::AgentModels { agent: self.id().into(), models: Vec::new(), efforts: Vec::new(), fast: false }
    }
    /// Plan limits of the account kept in `home` (the agent's own when None). None when the agent has none to report.
    fn usage(&self, _home: Option<&Path>) -> Option<UsageReading> {
        None
    }
    /// Who is signed in at `home`, from the CLI's own files.
    fn identity(&self, _home: Option<&Path>) -> crate::account::AccountIdentity {
        crate::account::AccountIdentity::default()
    }
    /// The variable that points the CLI at an account's folder, and the command that signs in there.
    fn sign_in(&self) -> Option<SignIn> {
        None
    }
    /// Makes a session started with the account at `from` resumable with the one at `to`.
    fn carry_session(&self, _session: &str, _from: Option<&Path>, _to: Option<&Path>) -> bool {
        false
    }
    /// Signs the account at `home` out, so its saved sign-in doesn't outlive it.
    fn sign_out(&self, _home: &Path) {}
    /// The shell command that picks the session up in a terminal. None for the native drivers, whose commands the terminal knows.
    fn terminal_command(&self, _session: Option<&str>) -> Option<String> {
        None
    }
}

/// The agents this Mac can run. Shared by every repository, and replaced when the person adds or removes one.
#[derive(Clone, Default)]
pub struct AgentList(Arc<std::sync::RwLock<Vec<Arc<dyn AgentDriver>>>>);

impl AgentList {
    pub fn all(&self) -> Vec<Arc<dyn AgentDriver>> {
        self.0.read().map(|l| l.clone()).unwrap_or_default()
    }

    pub fn find(&self, id: &str) -> Option<Arc<dyn AgentDriver>> {
        self.all().into_iter().find(|a| a.id() == id)
    }

    pub fn replace(&self, agents: Vec<Arc<dyn AgentDriver>>) {
        if let Ok(mut list) = self.0.write() {
            *list = agents;
        }
    }
}

impl From<Vec<Arc<dyn AgentDriver>>> for AgentList {
    fn from(agents: Vec<Arc<dyn AgentDriver>>) -> Self {
        Self(Arc::new(std::sync::RwLock::new(agents)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignIn {
    pub env: &'static str,
    pub command: &'static str,
}

/// Threadline's list of agent accounts and the folders it keeps them in, on this Mac.
pub trait AccountFiles: Send + Sync {
    fn load(&self) -> crate::account::AccountBook;
    fn save(&self, book: &crate::account::AccountBook) -> PortResult<()>;
    /// A new folder for an account to sign in to, with the person's own agent settings linked in.
    fn create_profile(&self, agent: &str, id: &str) -> PortResult<PathBuf>;
    fn remove_profile(&self, dir: &Path);
}

/// An account reading, with how long the account asked us to wait when it refused.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageReading {
    pub report: crate::usage::UsageReport,
    pub retry_after_ms: Option<i64>,
}

/// A clean copy of the code at one commit, to build and deploy from.
#[derive(Clone, Debug, PartialEq)]
pub struct Checkout {
    pub dir: PathBuf,
    pub commit: String,
    /// False when the release's folder was already there at this commit, with whatever its build left.
    pub fresh: bool,
}

pub struct StepCommand<'a> {
    pub dir: &'a Path,
    pub command: &'a str,
    pub env: &'a [(String, String)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepEnd {
    Exited(i32),
    Stopped,
    TimedOut,
}

/// Runs the person's own build and deploy commands. Threadline never hosts the app.
pub trait Deployer: Send + Sync {
    fn checkout(&self, repo: &Path, release: u32, git_ref: &str) -> PortResult<Checkout>;
    fn remove_checkout(&self, repo: &Path, release: u32);
    /// Runs one command to its end, handing over its output as it comes. `stop` returning true ends it early.
    fn run(&self, step: StepCommand<'_>, log: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> PortResult<StepEnd>;
}

/// Release history, kept in the repository's `.threadline/releases/`.
pub trait ReleaseStore: Send + Sync {
    /// Newest first.
    fn list(&self, repo: &Path) -> Vec<crate::release::Release>;
    fn save(&self, repo: &Path, release: &crate::release::Release) -> PortResult<()>;
}

/// What a command on a machine elsewhere printed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exec {
    pub ok: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// A cloud machine the provider made, as Threadline remembers it.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub name: String,
    pub dir: String,
}

/// The state a provider reports for one of its machines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineState {
    Running,
    Stopped,
    Gone,
}

/// A place to run a feature other than this Mac, through the person's own account and CLI
/// (Docker, GitHub Codespaces, Fly.io, ...). An SSH host fits the same shape.
pub trait WorkspaceProvider: Send + Sync {
    fn id(&self) -> String;
    /// Whether it can be used from `repo` now, with the machine it would make and what that costs.
    fn info(&self, repo: &Path) -> crate::cloud::CloudProvider;
    /// Makes and starts a machine called `name` with git on it; `log` gets progress lines.
    fn create(&self, repo: &Path, name: &str, feature: &str, idle_min: u32, log: &dyn Fn(&str)) -> PortResult<Machine>;
    fn state(&self, machine: &Machine) -> MachineState;
    fn start(&self, machine: &Machine) -> PortResult<()>;
    fn stop(&self, machine: &Machine) -> PortResult<()>;
    fn destroy(&self, machine: &Machine) -> PortResult<()>;
    /// Runs a `sh` script there, feeding it `input`.
    fn exec(&self, machine: &Machine, script: &str, input: &[u8]) -> PortResult<Exec>;
    /// How to start a program there with its input and output streamed through this Mac.
    fn remote(&self, machine: &Machine) -> crate::cloud::RemoteExec;
    /// A command that opens a shell there, for a terminal.
    fn shell(&self, machine: &Machine) -> String;
    fn region(&self, _machine: &Machine) -> Option<String> {
        None
    }
}

/// Every place a feature can run right now; asked each time, since remote hosts come and go.
pub type Providers = Arc<dyn Fn() -> Vec<Arc<dyn WorkspaceProvider>> + Send + Sync>;

/// Desktop apps agents may drive in this repository without asking. Private to this machine.
pub trait ComputerPrefs: Send + Sync {
    fn always(&self, repo: &Path) -> Vec<String>;
    fn set_always(&self, repo: &Path, apps: &[String]) -> PortResult<()>;
}

/// Looks at the Mac for what runs need (Docker, simulators, CLIs, ports) and keeps which fixes a repository runs without asking.
pub trait MachineProbes: Send + Sync {
    fn state(&self, probe: &crate::blocker::Probe) -> crate::blocker::ProbeState;
    fn facts(&self) -> crate::blocker::MachineFacts;
    /// Blocker ids this repository fixes without asking, kept in its git-ignored `.threadline/`.
    fn auto_fixes(&self, repo: &Path) -> Vec<String>;
    fn set_auto_fixes(&self, repo: &Path, ids: &[String]) -> PortResult<()>;
    /// Android devices the adb at this path sees.
    fn android_devices(&self, _adb: &str) -> Vec<crate::android::AndroidDevice> {
        Vec::new()
    }
    /// The program listening on `port`, with its command line and folder.
    fn port_holder(&self, _port: u16) -> Option<crate::ready::PortHolder> {
        None
    }
    /// Whether `dir` is in a checkout of the same project as `repo`: a worktree of it or a clone of the same remote.
    fn same_project(&self, _repo: &Path, _dir: &Path) -> bool {
        false
    }
    /// The Mac is short on memory, so work that can wait should.
    fn strained(&self) -> bool {
        false
    }
    /// The process table and every listening TCP socket; `None` when the tool that lists sockets wasn't found.
    fn listening(&self) -> Option<crate::listening::Reading> {
        None
    }
    /// The working folder of each of these processes that could be read.
    fn working_dirs(&self, _pids: &[u32]) -> std::collections::HashMap<u32, String> {
        std::collections::HashMap::new()
    }
}

/// One chat service a bot listens on. Every call may block on the network.
pub trait BotChannel: Send + Sync {
    fn kind(&self) -> crate::bot::BotKind;
    fn health(&self, config: &crate::bot::BotConfig) -> crate::bot::BotHealth;
    /// Messages addressed to the bot since the last call. Push services hand over what arrived; others look now.
    fn receive(&self, config: &crate::bot::BotConfig) -> PortResult<Vec<crate::bot::BotInbound>>;
    fn post(&self, place: &crate::bot::BotPlace, message: &crate::bot::BotMessage) -> PortResult<()>;
    /// Saves credentials in the system keychain and checks them; an empty map removes them.
    fn connect(&self, fields: &std::collections::BTreeMap<String, String>) -> PortResult<()>;
    /// The bot was turned off: drop any open connection.
    fn stop(&self) {}
}

/// Bot settings, the conversations tied to features, requests waiting for an OK and what bots did. Private to this machine.
pub trait BotBook: Send + Sync {
    fn settings(&self) -> crate::bot::BotSettings;
    fn save_settings(&self, settings: &crate::bot::BotSettings) -> PortResult<()>;
    fn links(&self) -> Vec<crate::bot::BotLink>;
    fn save_links(&self, links: &[crate::bot::BotLink]) -> PortResult<()>;
    fn pending(&self) -> Vec<crate::bot::BotPending>;
    fn save_pending(&self, pending: &[crate::bot::BotPending]) -> PortResult<()>;
    /// Newest first.
    fn activity(&self, limit: usize) -> Vec<crate::bot::BotActivity>;
    fn log(&self, entry: &crate::bot::BotActivity) -> PortResult<()>;
}
