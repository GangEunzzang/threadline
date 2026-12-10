use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::branch::{conflicts_prompt, is_commit, short_name};
use tl_core::{t, BranchList, BranchStatus, BranchUpdate, EventKind, FeatureId, FeatureView, MergeIn};

/// How long a fetch is trusted before "behind" counts fetch again.
const FETCH_EVERY_MS: i64 = 60_000;

impl App {
    pub fn branches(&self) -> AppResult<BranchList> {
        let vcs = &self.inner.ports.vcs;
        if vcs.has_remote(&self.inner.repo) {
            self.refresh_remote(None, false);
        }
        Ok(vcs.branches(&self.inner.repo)?)
    }

    /// Checks a "Branch from" pick. None when it's the default, so the feature keeps following the default branch.
    pub fn branch_from(&self, from: Option<&str>) -> AppResult<Option<String>> {
        let Some(from) = from.map(str::trim).filter(|f| !f.is_empty()) else { return Ok(None) };
        if from == self.default_upstream() {
            return Ok(None);
        }
        if is_commit(from) {
            if self.inner.ports.vcs.has_remote(&self.inner.repo) {
                self.refresh_remote(None, true);
            }
            let commit = self
                .inner
                .ports
                .vcs
                .resolve(&self.inner.repo, from)
                .map_err(|_| AppError::Rejected(t!("There's no commit {from} in this repository, even after fetching.", "가져온 뒤에도 이 저장소에 {from} 커밋이 없어요.")))?;
            return Ok(Some(commit));
        }
        self.refresh(from, true);
        self.inner.ports.vcs.resolve(&self.inner.repo, from)?;
        Ok(Some(from.to_string()))
    }

    pub fn start_from(&self, id: &FeatureId, from: Option<String>) -> AppResult<FeatureView> {
        if let Some(from) = from {
            self.record(id, EventKind::BranchFromChosen { from })?;
        }
        self.load(id)
    }

    pub(crate) fn default_upstream(&self) -> String {
        let vcs = &self.inner.ports.vcs;
        if vcs.has_remote(&self.inner.repo)
            && let Some(branch) = vcs.default_branch(&self.inner.repo)
        {
            return format!("origin/{branch}");
        }
        vcs.current_branch(&self.inner.repo).unwrap_or_else(|_| "HEAD".into())
    }

    /// The branch a feature is kept up to date with and opens its pull request into. A feature started from a commit follows the default branch.
    pub(crate) fn upstream(&self, feature: &FeatureView) -> String {
        // A stacked feature follows its parent's branch by its current name, which a rename may have changed.
        if let Some(branch) = feature.stacked_on.as_ref().and_then(|p| self.load(p).ok()).and_then(|p| p.last_run).map(|r| r.branch) {
            return branch;
        }
        feature.branch_from.clone().filter(|f| !is_commit(f)).unwrap_or_else(|| self.default_upstream())
    }

    /// Fetches the remote branch behind `git_ref`; false when the remote couldn't be reached.
    fn refresh(&self, git_ref: &str, force: bool) -> bool {
        match git_ref.strip_prefix("origin/") {
            Some(branch) if self.inner.ports.vcs.has_remote(&self.inner.repo) => self.refresh_remote(Some(branch), force),
            _ => true,
        }
    }

    fn refresh_remote(&self, branch: Option<&str>, force: bool) -> bool {
        let key = branch.unwrap_or("*").to_string();
        let now = self.inner.ports.clock.now_ms();
        let recent = self.inner.fetched.lock().ok().and_then(|f| f.get(&key).copied()).is_some_and(|at| now - at < FETCH_EVERY_MS);
        if recent && !force {
            return true;
        }
        let ok = self.inner.ports.vcs.fetch(&self.inner.repo, branch).is_ok();
        if ok && let Ok(mut fetched) = self.inner.fetched.lock() {
            fetched.insert(key, now);
        }
        ok
    }

    /// Where a new feature folder starts: the upstream's latest commit, not whatever the main checkout has.
    pub(crate) fn fresh_base(&self, feature: &FeatureView) -> AppResult<String> {
        if let Some(commit) = feature.branch_from.as_deref().filter(|f| is_commit(f)) {
            return Ok(self.inner.ports.vcs.resolve(&self.inner.repo, commit)?);
        }
        let from = self.upstream(feature);
        self.refresh(&from, true);
        match self.inner.ports.vcs.resolve(&self.inner.repo, &from) {
            Ok(commit) => Ok(commit),
            Err(e) if feature.branch_from.is_some() => Err(e.into()),
            Err(_) => Ok(self.inner.ports.vcs.head(&self.inner.repo)?),
        }
    }

    /// None until the feature has a folder, and once it has landed.
    pub fn branch_status(&self, id: &FeatureId) -> AppResult<Option<BranchStatus>> {
        let feature = self.load(id)?;
        let Some(run) = &feature.last_run else { return Ok(None) };
        let dir = Path::new(&run.worktree);
        if !dir.exists() || feature.shipped.as_ref().is_some_and(|s| s.landed()) {
            return Ok(None);
        }
        let from = self.upstream(&feature);
        let fetched = self.refresh(&from, false);
        let behind = self.inner.ports.vcs.behind(dir, &from)?;
        Ok(Some(BranchStatus { from: short_name(&from).to_string(), behind, fetched }))
    }

    /// Commits the work so far and merges the upstream in. Conflicts undo the merge and are handed back.
    pub fn update_branch(&self, id: &FeatureId) -> AppResult<BranchUpdate> {
        let feature = self.idle(id)?;
        let run = feature.last_run.clone().ok_or_else(|| AppError::Rejected(t!("The feature has no folder yet.", "아직 기능 폴더가 없어요.")))?;
        let dir = Path::new(&run.worktree);
        let vcs = &self.inner.ports.vcs;
        let from = self.upstream(&feature);
        self.refresh(&from, true);
        let tip = vcs.resolve(dir, &from)?;
        vcs.commit_all(dir, &format!("{id}: {}", feature.title))?;
        match vcs.merge_in(dir, &from, &format!("Merge {from} into {}", run.branch))? {
            MergeIn::Conflicts(conflicts) => Ok(BranchUpdate { feature, conflicts }),
            MergeIn::Merged => {
                self.record(id, EventKind::BranchUpdated { from: short_name(&from).to_string(), commit: tip.clone() })?;
                if let Ok(files) = vcs.changed_files(dir, &tip) {
                    self.record(id, EventKind::FilesChanged { run_id: run.run_id.clone(), files })?;
                }
                Ok(BranchUpdate { feature: self.load(id)?, conflicts: Vec::new() })
            }
        }
    }

    /// Asks the agent to do the merge that conflicted.
    pub fn send_conflicts(&self, id: &FeatureId, files: &[String]) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        self.send_message(id, &conflicts_prompt(&self.upstream(&feature), files), SendOptions::default())
    }

    /// After the agent merged the upstream in itself, the feature's changes count from the new merge base.
    pub(crate) fn moved_base(&self, id: &FeatureId, worktree: &Path, base: &str) -> Option<String> {
        let feature = self.load(id).ok()?;
        let from = self.upstream(&feature);
        let vcs = &self.inner.ports.vcs;
        let newer = vcs.merge_base(worktree, &from).ok()?;
        if newer == base || !vcs.is_ancestor(worktree, base, &newer) {
            return None;
        }
        self.record(id, EventKind::BranchUpdated { from: short_name(&from).to_string(), commit: newer.clone() }).ok()?;
        Some(newer)
    }
}
