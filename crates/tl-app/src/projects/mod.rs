use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::project::{LinkedRepo, LinkedStatus};
use tl_core::{t, EventKind, FeatureId, FeatureView};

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
        let vcs = &self.inner.ports.vcs;
        let root = std::path::PathBuf::from(other);
        if !root.is_dir() {
            return Err(AppError::Rejected(t!("That repository's folder is gone.", "그 저장소 폴더가 없어요.")));
        }
        vcs.head(&root).map_err(|_| AppError::Rejected(t!("That folder isn't a git repository with commits.", "커밋이 있는 git 저장소가 아니에요.")))?;
        let (branch, _, _, _) = self.ensure_worktree_for(id, &feature)?;
        let folder = tl_core::project::linked_folder(&root, &self.home_name(), id.as_str());
        let base = vcs
            .default_branch(&root)
            .filter(|_| vcs.has_remote(&root))
            .and_then(|b| {
                let _ = vcs.fetch(&root, Some(&b));
                vcs.resolve(&root, &format!("origin/{b}")).ok()
            })
            .map_or_else(|| vcs.head(&root), Ok)?;
        if !folder.exists() {
            vcs.create_worktree(&root, &folder, &branch, &base)?;
            self.prepare_folder(&root, &folder);
        }
        self.record(
            id,
            EventKind::RepoLinked { repo: other.to_string(), name: repo_name(&root), folder: folder.to_string_lossy().into_owned(), branch, base },
        )?;
        self.load(id)
    }

    /// Takes a repository out of the feature. Its folder and branch stay, so nothing is lost.
    pub fn unlink_repo(&self, id: &FeatureId, other: &str) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        self.linked(&feature, other)?;
        self.record(id, EventKind::RepoUnlinked { repo: other.to_string() })?;
        self.load(id)
    }

    /// Each linked repository with what changed in its folder.
    pub fn linked_status(&self, id: &FeatureId) -> AppResult<Vec<LinkedStatus>> {
        let feature = self.load(id)?;
        let ports = &self.inner.ports;
        Ok(feature
            .linked
            .into_iter()
            .map(|link| {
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
                LinkedStatus { link, files, error, check_command }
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
                            let base = ports.vcs.default_branch(Path::new(&l.repo)).unwrap_or_else(|| "main".into());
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

    /// Merges the open pull requests of the linked repositories with the same style as the feature's own.
    pub(crate) fn merge_linked_prs(&self, feature: &FeatureView, style: tl_core::MergeStyle, auto: bool) -> AppResult<()> {
        for l in &feature.linked {
            if let Some(url) = l.shipped.as_ref().and_then(|s| s.url.as_deref()) {
                self.inner.ports.prs.merge(Path::new(&l.repo), url, style, auto).map_err(|e| AppError::Rejected(t!("{}: {e}", "{}: {e}", l.name)))?;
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
