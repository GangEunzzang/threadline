use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::domains::RepoKind;
use tl_core::project::{merge_order, LinkedRepo, LinkedStatus, MergeQueue, PlannedRepo, RepoPick};
use tl_core::{t, EventKind, FeatureId, FeatureView, MergeStyle};

const OUTPUT_TAIL: usize = 4000;

/// A pull request of a feature that spans repositories, and the folder `gh` runs in for it.
pub(crate) struct OpenedPr {
    pub name: String,
    pub url: String,
    pub dir: std::path::PathBuf,
}

fn repo_name(root: &Path) -> String {
    root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn tail(text: &str) -> String {
    let start = text.char_indices().rev().nth(OUTPUT_TAIL).map(|(i, _)| i).unwrap_or(0);
    text[start..].to_string()
}

impl App {
    pub(crate) fn home_name(&self) -> String {
        repo_name(self.repo())
    }

    fn linked(&self, feature: &FeatureView, repo: &str) -> AppResult<LinkedRepo> {
        feature
            .linked
            .iter()
            .find(|l| l.repo == repo)
            .cloned()
            .ok_or_else(|| AppError::Rejected(t!("That repository isn't part of this feature.", "이 기능에 들어 있지 않은 저장소예요.")))
    }

    /// Adds another repository to the feature: a folder of its own on the feature's branch, which the agent works in too.
    pub fn link_repo(&self, id: &FeatureId, other: &str) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        let home = self.repo().to_string_lossy().into_owned();
        tl_core::project::can_link(&home, other).map_err(AppError::Rejected)?;
        if feature.linked.iter().any(|l| l.repo == other) {
            return Ok(feature);
        }
        if feature.shipped.as_ref().is_some_and(|s| s.landed()) {
            return Err(AppError::Rejected(t!("This feature has shipped.", "이미 출시된 기능이에요.")));
        }
        let from = feature.planned.iter().find(|p| p.repo == other).and_then(|p| p.from.clone());
        let plan = self.plan_repo(other, from)?;
        let (branch, _, _, _) = self.ensure_worktree_for(id, &feature)?;
        self.join_repo(id, &plan, &branch, false)?;
        self.load(id)
    }

    /// Checks that a repository can take part in a feature of this one, before anything is made.
    fn plan_repo(&self, other: &str, from: Option<String>) -> AppResult<PlannedRepo> {
        let home = self.repo().to_string_lossy().into_owned();
        tl_core::project::can_link(&home, other).map_err(AppError::Rejected)?;
        let vcs = &self.inner.ports.vcs;
        let root = Path::new(other);
        let name = repo_name(root);
        if !root.is_dir() {
            return Err(AppError::Rejected(t!("{name}'s folder is gone.", "{name} 저장소 폴더가 없어요.")));
        }
        vcs.head(root).map_err(|_| AppError::Rejected(t!("{name} isn't a git repository with commits.", "{name}은(는) 커밋이 있는 git 저장소가 아니에요.")))?;
        let from = from.map(|f| f.trim().to_string()).filter(|f| !f.is_empty());
        if let Some(from) = &from {
            vcs.resolve(root, from).map_err(|e| AppError::Rejected(format!("{name}: {e}")))?;
        }
        Ok(PlannedRepo { repo: other.to_string(), name, from })
    }

    /// Checks the repositories picked for a new feature. Call before the feature is made, so a bad pick makes nothing.
    pub fn check_picks(&self, picks: Vec<RepoPick>) -> AppResult<Vec<PlannedRepo>> {
        let mut plans: Vec<PlannedRepo> = Vec::new();
        for pick in picks {
            if !plans.iter().any(|p| p.repo == pick.repo) {
                plans.push(self.plan_repo(&pick.repo, pick.from)?);
            }
        }
        Ok(plans)
    }

    pub fn plan_repos(&self, id: &FeatureId, plans: Vec<PlannedRepo>) -> AppResult<FeatureView> {
        for PlannedRepo { repo, name, from } in plans {
            self.record(id, EventKind::RepoPlanned { repo, name, from })?;
        }
        self.load(id)
    }

    /// Makes the folders of the picked repositories. With `reading`, their setup commands run on in the background: a run that only reads doesn't need them.
    pub(crate) fn join_planned(&self, id: &FeatureId, feature: &FeatureView, branch: &str, reading: bool) -> AppResult<FeatureView> {
        for plan in &feature.planned {
            self.join_repo(id, plan, branch, reading).map_err(|e| AppError::Rejected(format!("{}: {e}", plan.name)))?;
        }
        self.load(id)
    }

    fn join_repo(&self, id: &FeatureId, plan: &PlannedRepo, branch: &str, reading: bool) -> AppResult<()> {
        let vcs = &self.inner.ports.vcs;
        let root = std::path::PathBuf::from(&plan.repo);
        let folder = tl_core::project::linked_folder(&root, &self.home_name(), id.as_str());
        let base = match &plan.from {
            Some(from) => {
                if let Some(b) = from.strip_prefix("origin/") {
                    let _ = vcs.fetch(&root, Some(b));
                }
                vcs.resolve(&root, from)?
            }
            None => vcs
                .default_branch(&root)
                .filter(|_| vcs.has_remote(&root))
                .and_then(|b| {
                    let _ = vcs.fetch(&root, Some(&b));
                    vcs.resolve(&root, &format!("origin/{b}")).ok()
                })
                .map_or_else(|| vcs.head(&root), Ok)?,
        };
        if !folder.exists() {
            vcs.create_worktree(&root, &folder, branch, &base)?;
            if reading {
                let (app, root, folder) = (self.clone(), root.clone(), folder.clone());
                std::thread::spawn(move || app.prepare_folder(&root, &folder));
            } else {
                self.prepare_folder(&root, &folder);
            }
        }
        let kind = self.kind_of(&root);
        self.record(
            id,
            EventKind::RepoLinked { repo: plan.repo.clone(), name: plan.name.clone(), folder: folder.to_string_lossy().into_owned(), branch: branch.to_string(), base, from: plan.from.clone(), kind },
        )?;
        Ok(())
    }

    fn kind_of(&self, root: &Path) -> RepoKind {
        let ports = &self.inner.ports;
        let scope = ports.config.read(root).ok().flatten().map(|c| c.scope()).unwrap_or_default();
        let scan = ports.maps.scan_domains(root, &scope);
        let map = tl_core::domains::assemble(ports.maps.read_domains(root).ok().flatten().as_ref(), &scan).map;
        RepoKind::of(scan.screens > 0, !map.is_empty())
    }

    /// Takes a repository out of the feature. Its folder and branch stay, so nothing is lost.
    pub fn unlink_repo(&self, id: &FeatureId, other: &str) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        if !feature.planned.iter().any(|p| p.repo == other) {
            self.linked(&feature, other)?;
        }
        self.record(id, EventKind::RepoUnlinked { repo: other.to_string() })?;
        self.load(id)
    }

    /// Each linked repository with what changed in its folder.
    pub fn linked_status(&self, id: &FeatureId) -> AppResult<Vec<LinkedStatus>> {
        let feature = self.load(id)?;
        let ports = &self.inner.ports;
        let order: Vec<Option<String>> = merge_order(self.repo_kind(), &feature.linked).into_iter().map(|l| l.map(|l| l.repo.clone())).collect();
        Ok(feature
            .linked
            .into_iter()
            .map(|link| {
                let place = order.iter().position(|r| r.as_deref() == Some(link.repo.as_str())).map_or(0, |i| i as u32 + 1);
                let folder = Path::new(&link.folder);
                let (files, error) = if folder.exists() {
                    match ports.vcs.changed_files(folder, &link.base) {
                        Ok(files) => (files, None),
                        Err(e) => (Vec::new(), Some(e.to_string())),
                    }
                } else {
                    (Vec::new(), Some(t!("The folder was removed. Add the repository again to make it.", "폴더가 지워졌어요. 저장소를 다시 넣으면 새로 만들어요.")))
                };
                let check_command = ports.config.read(Path::new(&link.repo)).ok().flatten().and_then(|c| c.checks).filter(|c| !c.trim().is_empty());
                LinkedStatus { link, files, error, check_command, place }
            })
            .collect())
    }

    pub fn linked_diff(&self, id: &FeatureId, other: &str, path: &str) -> AppResult<String> {
        let link = self.linked(&self.load(id)?, other)?;
        Ok(self.inner.ports.vcs.file_diff(Path::new(&link.folder), &link.base, path)?)
    }

    /// Runs the linked repository's own check command in its folder.
    pub fn run_linked_checks(&self, id: &FeatureId, other: &str, command: Option<&str>) -> AppResult<FeatureView> {
        let link = self.linked(&self.load(id)?, other)?;
        let configured = self.inner.ports.config.read(Path::new(&link.repo)).ok().flatten().and_then(|c| c.checks);
        let command = command
            .or(configured.as_deref())
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_string)
            .or_else(|| self.inner.ports.checks.suggest(Path::new(&link.folder)))
            .ok_or_else(|| AppError::Rejected(t!("Set a check command in {}'s setup first.", "먼저 {} 저장소 설정에서 점검 명령을 정해 주세요.", link.name)))?;
        let outcome = self.inner.ports.checks.run(Path::new(&link.folder), &command);
        self.record(id, EventKind::LinkedChecksFinished { repo: other.to_string(), command, ok: outcome.ok, output: tail(&outcome.output) })?;
        self.load(id)
    }

    /// Shares folders, copies files and runs the setup command of `root`'s own configuration in a new folder of it.
    pub(crate) fn prepare_folder(&self, root: &Path, path: &Path) {
        let Ok(Some(config)) = self.inner.ports.config.read(root) else { return };
        for shared in &config.shared {
            let Some(folder) = tl_core::setup::clean_relative(&shared.path) else { continue };
            let from = root.join(&folder);
            let to = path.join(&folder);
            if from.is_dir() && !to.exists() {
                if let Some(dir) = to.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = self.inner.ports.project.share(&from, &to, shared.link);
            }
        }
        for file in &config.copy {
            let from = root.join(file);
            let to = path.join(file);
            if from.is_file() {
                if let Some(dir) = to.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::copy(&from, &to);
            }
        }
        if let Some(setup) = config.setup.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let _ = self.inner.ports.checks.run(path, setup);
        }
    }

    /// Linked repositories whose main checkout can't take a local merge right now.
    pub(crate) fn linked_merge_blocked(&self, feature: &FeatureView) -> Option<String> {
        let vcs = &self.inner.ports.vcs;
        feature.linked.iter().find_map(|l| {
            let root = Path::new(&l.repo);
            let target = vcs.current_branch(root).ok()?;
            if target == "HEAD" || vcs.has_uncommitted(root).unwrap_or(false) {
                Some(t!("{}'s main checkout isn't clean or isn't on a branch. Tidy it up, then merge.", "{} 저장소의 메인 작업 폴더가 깨끗하지 않거나 브랜치에 있지 않아요. 정리한 뒤 병합해 주세요.", l.name))
            } else {
                None
            }
        })
    }

    /// Commits each linked folder and merges it, or pushes it and opens its pull request. Returns each repository's name and pull request.
    pub(crate) fn ship_linked(&self, id: &FeatureId, feature: &FeatureView, method: tl_core::ShipMethod, title: &str, body: &str, as_draft: bool) -> AppResult<Vec<OpenedPr>> {
        let ports = &self.inner.ports;
        let mut prs = Vec::new();
        for l in &feature.linked {
            let folder = Path::new(&l.folder);
            if !folder.exists() {
                continue;
            }
            let changed = !ports.vcs.changed_files(folder, &l.base)?.is_empty();
            let open = l.shipped.as_ref().and_then(|s| s.url.clone());
            if !changed && open.is_none() {
                continue;
            }
            ports.vcs.commit_all(folder, &format!("{title}\n\nPart of {id} from {}.", self.home_name()))?;
            let url = match method {
                tl_core::ShipMethod::Merge => {
                    ports.vcs.merge(Path::new(&l.repo), &l.branch, &format!("Merge {title}")).map_err(|e| {
                        AppError::Rejected(t!("Couldn't merge {} in {}. ({e})", "{} 저장소에서 {} 브랜치를 병합하지 못했어요. ({e})", l.branch, l.name))
                    })?;
                    None
                }
                tl_core::ShipMethod::PullRequest => {
                    if !ports.vcs.has_remote(Path::new(&l.repo)) {
                        return Err(AppError::Rejected(t!("{} has no origin remote to push to.", "{} 저장소에는 푸시할 origin 원격이 없어요.", l.name)));
                    }
                    ports.vcs.push(folder, &l.branch)?;
                    match open {
                        Some(url) => Some(url),
                        None => {
                            let base = match l.from.as_deref().filter(|f| !tl_core::branch::is_commit(f)) {
                                Some(from) => tl_core::branch::short_name(from).to_string(),
                                None => ports.vcs.default_branch(Path::new(&l.repo)).unwrap_or_else(|| "main".into()),
                            };
                            Some(ports.prs.open(tl_core::ports::PullRequest { dir: folder, branch: &l.branch, base: &base, title, body, draft: as_draft })?)
                        }
                    }
                }
            };
            let commit = ports.vcs.head(folder)?;
            if let Some(url) = &url {
                prs.push(OpenedPr { name: l.name.clone(), url: url.clone(), dir: folder.to_path_buf() });
            }
            self.record(id, EventKind::LinkedShipped { repo: l.repo.clone(), commit, url })?;
        }
        Ok(prs)
    }

    /// Adds links to the other pull requests of the feature to each one.
    pub(crate) fn link_prs(&self, id: &FeatureId, prs: &[OpenedPr], body: &str) {
        if prs.len() < 2 {
            return;
        }
        let names: Vec<(String, String)> = prs.iter().map(|p| (p.name.clone(), p.url.clone())).collect();
        for pr in prs {
            let text = format!("{}{}", body.trim_end(), tl_core::project::pr_links(id.as_str(), &names, &pr.name));
            if let Err(e) = self.inner.ports.prs.edit_body(&pr.dir, &pr.url, &text) {
                eprintln!("threadline: couldn't link {} to the other pull requests: {e}", pr.url);
            }
        }
    }

    /// Merges the feature's open pull requests now, in order; the first that can't be merged stops the ones after it.
    pub(crate) fn merge_in_order(&self, id: &FeatureId, feature: &FeatureView, style: MergeStyle) -> AppResult<()> {
        let prs = &self.inner.ports.prs;
        for seat in merge_order(self.repo_kind(), &feature.linked) {
            match seat {
                None => {
                    if let Some(url) = feature.shipped.as_ref().and_then(|s| s.open_pr()) {
                        prs.merge(self.repo(), url, style, false).map_err(|e| AppError::Rejected(format!("{}: {e}", self.home_name())))?;
                        if let Ok(status) = prs.status(self.repo(), url) {
                            self.observe_pr(id, feature, &status);
                        }
                    }
                }
                Some(l) => {
                    if let Some(url) = l.shipped.as_ref().and_then(|s| s.open_pr()) {
                        let root = Path::new(&l.repo);
                        prs.merge(root, url, style, false).map_err(|e| AppError::Rejected(format!("{}: {e}", l.name)))?;
                        if let Ok(status) = prs.status(root, url) {
                            self.observe_linked(id, l, &status);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn queue_merges(&self, id: &FeatureId, style: MergeStyle) -> AppResult<()> {
        self.record(id, EventKind::MergeQueued { style })?;
        self.advance_merges(id);
        match self.load(id)?.merge_queue {
            Some(MergeQueue { error: Some(error), .. }) => Err(AppError::Rejected(error)),
            _ => Ok(()),
        }
    }

    /// Turns on merging for the first pull request in order that hasn't merged. Called again each time pull requests are looked at.
    pub(crate) fn advance_merges(&self, id: &FeatureId) {
        let Ok(feature) = self.load(id) else { return };
        let Some(style) = feature.merge_queue.as_ref().filter(|q| q.running).map(|q| q.style) else { return };
        let end = |error: Option<String>| {
            let _ = self.record(id, EventKind::MergeQueueEnded { error });
        };
        for seat in merge_order(self.repo_kind(), &feature.linked) {
            let (root, name, url) = match seat {
                None => {
                    let Some(s) = feature.shipped.as_ref().filter(|s| s.url.is_some()) else { continue };
                    if s.merged_ms.is_some() {
                        continue;
                    }
                    (self.repo().to_path_buf(), self.home_name(), s.url.clone().unwrap_or_default())
                }
                Some(l) => {
                    let Some(s) = l.shipped.as_ref().filter(|s| s.url.is_some() && !s.merged) else { continue };
                    (std::path::PathBuf::from(&l.repo), l.name.clone(), s.url.clone().unwrap_or_default())
                }
            };
            let Ok(status) = self.inner.ports.prs.status(&root, &url) else { return };
            match seat {
                None => self.observe_pr(id, &feature, &status),
                Some(l) => self.observe_linked(id, l, &status),
            }
            if status.merged() {
                continue;
            }
            if status.closed() {
                return end(Some(t!("{name}'s pull request was closed, so the ones after it weren't merged.", "{name}의 PR이 닫혀서 그다음 PR은 병합하지 않았어요.")));
            }
            if status.auto_merge.is_none()
                && let Err(e) = self.inner.ports.prs.merge(&root, &url, style, true)
            {
                return end(Some(format!("{name}: {e}")));
            }
            return;
        }
        end(None);
    }

    /// Stops merging in order, and turns off the pull request GitHub was told to merge.
    pub(crate) fn stop_merges(&self, id: &FeatureId, feature: &FeatureView) -> AppResult<()> {
        self.record(id, EventKind::MergeQueueEnded { error: None })?;
        let home = feature.shipped.as_ref().and_then(|s| s.open_pr()).map(|u| (self.repo().to_path_buf(), u.to_string()));
        let others = feature.linked.iter().filter_map(|l| l.shipped.as_ref().and_then(|s| s.open_pr()).map(|u| (std::path::PathBuf::from(&l.repo), u.to_string())));
        for (root, url) in home.into_iter().chain(others) {
            if self.inner.ports.prs.status(&root, &url)?.auto_merge.is_some() {
                self.inner.ports.prs.cancel_auto_merge(&root, &url)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn output_keeps_the_end() {
        let long = "x".repeat(5000) + "end";
        let t = super::tail(&long);
        assert!(t.ends_with("end"));
        assert!(t.chars().count() <= super::OUTPUT_TAIL + 1);
        assert_eq!(super::tail("short"), "short");
    }
}
