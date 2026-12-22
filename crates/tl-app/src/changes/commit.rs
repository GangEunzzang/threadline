use crate::{App, AppError, AppResult};
use std::path::{Path, PathBuf};
use tl_core::commit::{branch_name, draft_body, draft_subject, render_recipe, subject_style, RecipeVars, DEFAULT_RECIPE};
use tl_core::{t, CommitStatus, EventKind, FeatureId, FeatureView, HeadCommit, RunState, WorkFile};

impl App {
    fn work_folder(&self, id: &FeatureId) -> AppResult<(FeatureView, RunState, PathBuf)> {
        let feature = self.load(id)?;
        let run = feature
            .last_run
            .clone()
            .ok_or_else(|| AppError::Rejected(t!("Nothing has been built yet, so there's nothing to commit.", "아직 빌드한 게 없어서 커밋할 게 없어요.")))?;
        let dir = PathBuf::from(&run.worktree);
        if !dir.exists() {
            return Err(AppError::Rejected(t!("The feature folder was removed. Ask the agent to continue to bring it back.", "기능 폴더가 지워졌어요. 에이전트에게 이어서 작업을 맡기면 다시 생겨요.")));
        }
        Ok((feature, run, dir))
    }

    fn idle_folder(&self, id: &FeatureId) -> AppResult<(FeatureView, RunState, PathBuf)> {
        let (feature, run, dir) = self.work_folder(id)?;
        if run.running {
            return Err(AppError::Rejected(t!("The agent is still working. Wait for it to finish first.", "에이전트가 아직 작업 중이에요. 끝날 때까지 기다려 주세요.")));
        }
        Ok((feature, run, dir))
    }

    pub fn commit_status(&self, id: &FeatureId) -> AppResult<CommitStatus> {
        let (_, run, dir) = self.work_folder(id)?;
        let vcs = &self.inner.ports.vcs;
        let files = vcs.work_status(&dir)?;
        let head = vcs.head(&dir)?;
        let own = head != run.base && !vcs.is_ancestor(&dir, &head, &run.base);
        let head = if own { Some(HeadCommit { subject: vcs.subject(&dir, &head)?, pushed: vcs.on_remote(&dir, &head), sha: head }) } else { None };
        Ok(CommitStatus { branch: run.branch, files, head })
    }

    pub fn commit_diff(&self, id: &FeatureId, path: &str, staged: bool) -> AppResult<String> {
        let (_, _, dir) = self.work_folder(id)?;
        self.known_paths(&dir, &[path.to_string()])?;
        Ok(self.inner.ports.vcs.work_diff(&dir, path, staged)?)
    }

    fn known_paths(&self, dir: &Path, paths: &[String]) -> AppResult<()> {
        let files = self.inner.ports.vcs.work_status(dir)?;
        if let Some(p) = paths.iter().find(|p| !files.iter().any(|f| &f.path == *p)) {
            return Err(AppError::Rejected(t!("{p} has no uncommitted changes.", "{p}에는 커밋하지 않은 변경이 없어요.")));
        }
        Ok(())
    }

    pub fn stage(&self, id: &FeatureId, paths: &[String]) -> AppResult<CommitStatus> {
        let (_, _, dir) = self.idle_folder(id)?;
        if !paths.is_empty() {
            self.known_paths(&dir, paths)?;
            self.inner.ports.vcs.stage(&dir, paths)?;
        }
        self.commit_status(id)
    }

    pub fn unstage(&self, id: &FeatureId, paths: &[String]) -> AppResult<CommitStatus> {
        let (_, _, dir) = self.idle_folder(id)?;
        if !paths.is_empty() {
            self.known_paths(&dir, paths)?;
            self.inner.ports.vcs.unstage(&dir, paths)?;
        }
        self.commit_status(id)
    }

    /// Stages part of a file (or takes it back out with `unstage`), given as a patch of its chosen parts.
    pub fn stage_part(&self, id: &FeatureId, patch: &str, unstage: bool) -> AppResult<CommitStatus> {
        let (_, _, dir) = self.idle_folder(id)?;
        let paths: Vec<String> = patch.lines().filter_map(|l| l.strip_prefix("+++ b/").or_else(|| l.strip_prefix("--- a/"))).map(str::to_string).collect();
        if paths.is_empty() {
            return Err(AppError::Rejected(t!("That part couldn't be read.", "그 부분을 읽지 못했어요.")));
        }
        self.known_paths(&dir, &paths)?;
        self.inner.ports.vcs.apply_to_index(&dir, patch, unstage).map_err(|e| {
            AppError::Rejected(t!("The file changed since it was shown. Look again and retry. ({e})", "보여 준 뒤에 파일이 바뀌었어요. 다시 확인하고 시도해 주세요. ({e})"))
        })?;
        self.commit_status(id)
    }

    /// A commit message from the spec and the diff: the subject in the repository's own style, then what the feature is for and what the staged files change.
    /// What the agent last said is left out; a reply to a later question isn't a description of the change.
    pub fn commit_draft(&self, id: &FeatureId) -> AppResult<String> {
        let (feature, run, dir) = self.work_folder(id)?;
        let vcs = &self.inner.ports.vcs;
        let all = vcs.work_status(&dir)?;
        let staged: Vec<WorkFile> = all.iter().filter(|f| f.staged.is_some()).cloned().collect();
        let files = if staged.is_empty() { all } else { staged.clone() };
        let paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
        let staged: Vec<String> = staged.into_iter().map(|f| f.path).collect();
        let recipe = self.inner.ports.config.read(&self.inner.repo).ok().flatten().and_then(|c| c.commit_message).filter(|r| !r.trim().is_empty());
        let summary = draft_body(&feature.spec, &feature.title, &files);
        let issue = feature.issue.as_ref().map(|i| i.closing_line()).unwrap_or_default();
        let subject = match recipe {
            Some(_) => feature.title.clone(),
            None => draft_subject(&feature.title, &paths, subject_style(&vcs.recent_subjects(&dir, &run.base, 30).unwrap_or_default())),
        };
        let vars = RecipeVars { id: id.as_str(), title: &subject, summary: &summary, files: &staged, issue: &issue };
        Ok(render_recipe(recipe.as_deref().unwrap_or(DEFAULT_RECIPE), &vars))
    }

    pub fn commit(&self, id: &FeatureId, message: &str, amend: bool) -> AppResult<CommitStatus> {
        if message.trim().is_empty() {
            return Err(AppError::Rejected(t!("Write a commit message first.", "먼저 커밋 메시지를 적어 주세요.")));
        }
        let (feature, _, _) = self.idle_folder(id)?;
        if amend && feature.shipped.is_some() {
            return Err(AppError::Rejected(t!("This feature has shipped, so its commits can't be amended. Make a new commit instead.", "출시한 기능이라 커밋을 고칠 수 없어요. 새 커밋으로 만들어 주세요.")));
        }
        if amend {
            match self.commit_status(id)?.head {
                None => return Err(AppError::Rejected(t!("This branch has no commit of its own to amend yet.", "이 브랜치에는 아직 고칠 자기 커밋이 없어요."))),
                Some(h) if h.pushed => {
                    return Err(AppError::Rejected(t!(
                        "“{}” is already pushed. Make a new commit instead; amending would need a force push.",
                        "“{}” 커밋은 이미 푸시됐어요. 고치려면 강제 푸시가 필요하니 새 커밋으로 만들어 주세요.",
                        h.subject
                    )))
                }
                Some(_) => {}
            }
        }
        self.name_branch(id)?;
        let (_, _, dir) = self.idle_folder(id)?;
        let commit = self.inner.ports.vcs.commit_staged(&dir, message.trim(), amend)?;
        let subject = message.trim().lines().next().unwrap_or_default().to_string();
        self.record(id, EventKind::Committed { commit, subject, amend })?;
        self.commit_status(id)
    }

    /// Renames a branch that hasn't left this machine to match the feature title and the repository's branch setting.
    pub(crate) fn name_branch(&self, id: &FeatureId) -> AppResult<()> {
        let feature = self.load(id)?;
        let Some(run) = feature.last_run.as_ref() else { return Ok(()) };
        let dir = Path::new(&run.worktree);
        if run.running || feature.shipped.is_some() || !run.branch.starts_with("thread/") || !dir.exists() {
            return Ok(());
        }
        let wanted = branch_name(id.as_str(), &feature.title, !self.plain_branches());
        let vcs = &self.inner.ports.vcs;
        if wanted == run.branch || vcs.branch_pushed(dir, &run.branch) || vcs.rename_branch(dir, &run.branch, &wanted).is_err() {
            return Ok(());
        }
        self.record(id, EventKind::BranchRenamed { from: run.branch.clone(), to: wanted })?;
        Ok(())
    }

    pub(crate) fn plain_branches(&self) -> bool {
        self.inner.ports.config.read(&self.inner.repo).ok().flatten().is_some_and(|c| c.plain_branches)
    }
}
