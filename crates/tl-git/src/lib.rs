use tl_core::t;
use std::path::Path;
use std::process::Command;
use tl_core::ports::{PortError, PortResult, Vcs};
use tl_core::FileChange;

pub struct GitCli;

fn git(cwd: &Path, args: &[&str]) -> PortResult<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| PortError::new(format!("git: {e}")))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(PortError::new(format!("git {}: {msg}", args.join(" "))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A fetch never asks for a password and gives up after `limit`, so an unreachable remote can't hold up a run.
fn fetch_with_timeout(cwd: &Path, args: &[&str], limit: std::time::Duration) -> PortResult<()> {
    let mut child = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", std::env::var("GIT_SSH_COMMAND").unwrap_or_else(|_| "ssh -o BatchMode=yes -o ConnectTimeout=10".into()))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| PortError::new(format!("git: {e}")))?;
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => {
                let mut err = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut stderr, &mut err);
                }
                return Err(PortError::new(format!("git {}: {}", args.join(" "), err.trim())));
            }
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(PortError::new(t!("The remote didn't answer in time.", "원격 저장소가 제때 응답하지 않았어요.")));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Err(PortError::new(format!("git: {e}"))),
        }
    }
}

pub fn repo_root(path: &Path) -> PortResult<String> {
    git(path, &["rev-parse", "--show-toplevel"])
}

pub fn parse_numstat(out: &str) -> Vec<FileChange> {
    out.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let added = parts.next()?.parse().unwrap_or(0);
            let removed = parts.next()?.parse().unwrap_or(0);
            let path = parts.next()?.to_string();
            Some(FileChange { path, added, removed })
        })
        .collect()
}

impl Vcs for GitCli {
    fn head(&self, repo: &Path) -> PortResult<String> {
        git(repo, &["rev-parse", "HEAD"])
    }

    fn create_worktree(&self, repo: &Path, path: &Path, branch: &str, base: &str) -> PortResult<()> {
        let p = path.to_string_lossy();
        git(repo, &["worktree", "add", "-B", branch, &p, base]).map(|_| ())
    }

    fn changed_files(&self, worktree: &Path, base: &str) -> PortResult<Vec<FileChange>> {
        git(worktree, &["add", "-A"])?;
        let out = git(worktree, &["diff", "--cached", "--numstat", base])?;
        Ok(parse_numstat(&out))
    }

    fn file_diff(&self, worktree: &Path, base: &str, path: &str) -> PortResult<String> {
        git(worktree, &["add", "-A"])?;
        git(worktree, &["diff", "--cached", "--no-color", "--no-ext-diff", base, "--", path])
    }

    fn current_branch(&self, repo: &Path) -> PortResult<String> {
        current_branch(repo)
    }

    fn has_uncommitted(&self, repo: &Path) -> PortResult<bool> {
        Ok(!git(repo, &["status", "--porcelain", "--untracked-files=no"])?.is_empty())
    }

    fn commit_all(&self, worktree: &Path, message: &str) -> PortResult<()> {
        git(worktree, &["add", "-A"])?;
        if git(worktree, &["diff", "--cached", "--quiet"]).is_ok() {
            return Ok(());
        }
        git(worktree, &["commit", "--quiet", "-m", message]).map(|_| ())
    }

    fn merge(&self, repo: &Path, branch: &str, message: &str) -> PortResult<String> {
        if let Err(e) = git(repo, &["merge", "--no-ff", "--quiet", "-m", message, branch]) {
            let _ = git(repo, &["merge", "--abort"]);
            return Err(e);
        }
        git(repo, &["rev-parse", "HEAD"])
    }

    fn has_remote(&self, repo: &Path) -> bool {
        git(repo, &["remote"]).is_ok_and(|r| r.lines().any(|l| l == "origin"))
    }

    fn push(&self, worktree: &Path, branch: &str) -> PortResult<()> {
        git(worktree, &["push", "--quiet", "-u", "origin", branch]).map(|_| ())
    }

    fn remove_worktree(&self, repo: &Path, path: &Path) -> PortResult<()> {
        git(repo, &["worktree", "remove", "--force", &path.to_string_lossy()])?;
        git(repo, &["worktree", "prune"]).map(|_| ())
    }

    fn restore_worktree(&self, repo: &Path, path: &Path, branch: &str) -> PortResult<()> {
        let _ = git(repo, &["worktree", "prune"]);
        git(repo, &["worktree", "add", &path.to_string_lossy(), branch]).map(|_| ())
    }

    fn fetch(&self, repo: &Path, branch: Option<&str>) -> PortResult<()> {
        let mut args = vec!["fetch", "--quiet", "--no-tags", "origin"];
        args.extend(branch);
        fetch_with_timeout(repo, &args, std::time::Duration::from_secs(30))
    }

    fn default_branch(&self, repo: &Path) -> Option<String> {
        if let Ok(head) = git(repo, &["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]) {
            return head.strip_prefix("origin/").map(str::to_string);
        }
        ["main", "master"].into_iter().find(|b| git(repo, &["rev-parse", "--verify", "--quiet", &format!("refs/remotes/origin/{b}")]).is_ok()).map(str::to_string)
    }

    fn resolve(&self, repo: &Path, git_ref: &str) -> PortResult<String> {
        git(repo, &["rev-parse", "--verify", "--quiet", &format!("{git_ref}^{{commit}}")])
            .map_err(|_| PortError::new(t!("There's no branch called {git_ref}.", "{git_ref} 브랜치가 없어요.")))
    }

    fn branches(&self, repo: &Path) -> PortResult<tl_core::BranchList> {
        let local = git(repo, &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads/"])?;
        let remote = git(repo, &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/remotes/origin/"]).unwrap_or_default();
        let default = match self.default_branch(repo) {
            Some(b) if self.has_remote(repo) => format!("origin/{b}"),
            _ => current_branch(repo)?,
        };
        Ok(tl_core::BranchList {
            default,
            local: local.lines().filter(|b| !b.starts_with("thread/")).map(str::to_string).collect(),
            remote: remote.lines().filter(|b| *b != "origin/HEAD" && *b != "origin" && !b.starts_with("origin/thread/")).map(str::to_string).collect(),
        })
    }

    fn behind(&self, dir: &Path, upstream: &str) -> PortResult<u32> {
        let n = git(dir, &["rev-list", "--count", &format!("HEAD..{upstream}")])?;
        n.parse().map_err(|_| PortError::new(format!("git rev-list returned {n}")))
    }

    fn merge_in(&self, dir: &Path, git_ref: &str, message: &str) -> PortResult<tl_core::MergeIn> {
        if git(dir, &["merge", "--no-ff", "--no-edit", "--quiet", "-m", message, git_ref]).is_ok() {
            return Ok(tl_core::MergeIn::Merged);
        }
        let conflicts: Vec<String> = git(dir, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default().lines().map(str::to_string).collect();
        let undone = git(dir, &["merge", "--abort"]);
        if conflicts.is_empty() {
            return Err(PortError::new(t!("Couldn't merge {git_ref}. Commit or discard the changes in the feature folder, then try again.", "{git_ref} 브랜치를 병합하지 못했어요. 기능 폴더의 변경을 커밋하거나 버린 뒤 다시 시도해 주세요.")));
        }
        undone?;
        Ok(tl_core::MergeIn::Conflicts(conflicts))
    }

    fn rebase_onto(&self, dir: &Path, onto: &str, old_base: &str) -> PortResult<tl_core::MergeIn> {
        if git(dir, &["-c", "core.editor=true", "rebase", "--quiet", "--onto", onto, old_base]).is_ok() {
            return Ok(tl_core::MergeIn::Merged);
        }
        let conflicts: Vec<String> = git(dir, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default().lines().map(str::to_string).collect();
        git(dir, &["rebase", "--abort"])?;
        Ok(tl_core::MergeIn::Conflicts(conflicts))
    }

    fn force_push(&self, worktree: &Path, branch: &str) -> PortResult<()> {
        git(worktree, &["push", "--quiet", "--force-with-lease", "-u", "origin", branch]).map(|_| ())
    }

    fn merge_base(&self, dir: &Path, upstream: &str) -> PortResult<String> {
        git(dir, &["merge-base", "HEAD", upstream])
    }

    fn is_ancestor(&self, dir: &Path, ancestor: &str, of: &str) -> bool {
        git(dir, &["merge-base", "--is-ancestor", ancestor, of]).is_ok()
    }

    fn ignore_locally(&self, repo: &Path, pattern: &str) -> PortResult<()> {
        let git_dir = git(repo, &["rev-parse", "--git-common-dir"])?;
        let info = repo.join(git_dir).join("info");
        std::fs::create_dir_all(&info).map_err(|e| PortError::new(e.to_string()))?;
        let file = info.join("exclude");
        let current = std::fs::read_to_string(&file).unwrap_or_default();
        if current.lines().any(|l| l.trim() == pattern) {
            return Ok(());
        }
        let sep = if current.is_empty() || current.ends_with('\n') { "" } else { "\n" };
        std::fs::write(&file, format!("{current}{sep}{pattern}\n")).map_err(|e| PortError::new(e.to_string()))
    }
}

pub fn init_repo(dir: &Path, message: &str) -> PortResult<()> {
    git(dir, &["init", "--quiet", "-b", "main"])?;
    git(dir, &["add", "-A"])?;
    git(dir, &["-c", "user.name=Threadline", "-c", "user.email=sample@threadline.dev", "commit", "--quiet", "-m", message]).map(|_| ())
}

/// Clones into `parent/<name>` and returns the new folder.
pub fn clone_repo(url: &str, parent: &Path) -> PortResult<std::path::PathBuf> {
    let url = url.trim();
    let shorthand = !url.contains("://") && !url.starts_with("git@") && url.split('/').count() == 2;
    let name = url.trim_end_matches('/').trim_end_matches(".git").rsplit(['/', ':']).next().unwrap_or_default().to_string();
    if name.is_empty() {
        return Err(PortError::new(t!("That doesn't look like a repository address.", "저장소 주소가 아닌 것 같아요.")));
    }
    let target = parent.join(&name);
    if target.exists() {
        return Err(PortError::new(t!("{} already exists. Open it instead, or pick another folder.", "{} 폴더가 이미 있어요. 그 폴더를 열거나 다른 폴더를 골라 주세요.", target.display())));
    }
    let source = if shorthand { format!("https://github.com/{url}.git") } else { url.to_string() };
    git(parent, &["clone", "--quiet", &source, &target.to_string_lossy()])?;
    Ok(target)
}

pub fn current_branch(repo: &Path) -> PortResult<String> {
    git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-git-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    fn commit(dir: &Path, file: &str, body: &str, message: &str) {
        std::fs::write(dir.join(file), body).expect("write");
        git(dir, &["add", "-A"]).expect("add");
        git(dir, &["-c", "user.name=T", "-c", "user.email=t@t", "commit", "--quiet", "-m", message]).expect("commit");
    }

    #[test]
    fn starts_from_the_fetched_default_branch_and_merges_it_in_later() {
        let root = scratch("fresh");
        let origin = root.join("origin");
        std::fs::create_dir_all(&origin).expect("dir");
        init_repo_with(&origin, "a.txt", "one\n");
        let clone = root.join("clone");
        git(&root, &["clone", "--quiet", &origin.to_string_lossy(), &clone.to_string_lossy()]).expect("clone");
        commit(&origin, "b.txt", "two\n", "upstream moves on");
        let vcs = GitCli;
        assert_eq!(vcs.default_branch(&clone).as_deref(), Some("main"));
        let stale = vcs.resolve(&clone, "origin/main").expect("ref");
        vcs.fetch(&clone, Some("main")).expect("fetch");
        let fresh = vcs.resolve(&clone, "origin/main").expect("ref");
        assert_ne!(stale, fresh, "the fetch brought the new commit");
        assert_eq!(vcs.resolve(&clone, &fresh[..7]).expect("short sha"), fresh);
        assert!(vcs.resolve(&clone, "0000000").is_err());
        assert_eq!(vcs.head(&clone).expect("head"), stale, "the main checkout itself stays where it was");
        let list = vcs.branches(&clone).expect("branches");
        assert_eq!(list.default, "origin/main");
        assert!(list.local.contains(&"main".to_string()) && list.remote.contains(&"origin/main".to_string()));

        let tree = root.join("tree");
        vcs.create_worktree(&clone, &tree, "thread/feat-1", &stale).expect("worktree");
        commit(&tree, "c.txt", "mine\n", "feature work");
        assert_eq!(vcs.behind(&tree, "origin/main").expect("behind"), 1);
        assert_eq!(vcs.merge_in(&tree, "origin/main", "Update from main").expect("merge"), tl_core::MergeIn::Merged);
        assert_eq!(vcs.behind(&tree, "origin/main").expect("behind"), 0);
        assert_eq!(vcs.merge_base(&tree, "origin/main").expect("base"), fresh);
        assert!(vcs.is_ancestor(&tree, &stale, &fresh) && !vcs.is_ancestor(&tree, &fresh, &stale));

        commit(&origin, "a.txt", "upstream\n", "upstream edits a");
        vcs.fetch(&clone, None).expect("fetch");
        commit(&tree, "a.txt", "feature\n", "feature edits a");
        let before = vcs.head(&tree).expect("head");
        assert_eq!(vcs.merge_in(&tree, "origin/main", "Update").expect("merge"), tl_core::MergeIn::Conflicts(vec!["a.txt".into()]));
        assert_eq!(vcs.head(&tree).expect("head"), before, "a conflicted merge is undone");
        assert!(!vcs.has_uncommitted(&tree).expect("status"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn moves_a_stacked_branch_onto_main_after_its_parent_was_squashed() {
        let root = scratch("stack");
        let repo = root.join("repo");
        std::fs::create_dir_all(&repo).expect("dir");
        init_repo_with(&repo, "a.txt", "one\n");
        let vcs = GitCli;
        let main = vcs.head(&repo).expect("head");
        let parent = root.join("parent");
        vcs.create_worktree(&repo, &parent, "thread/feat-1", &main).expect("parent");
        commit(&parent, "a.txt", "one\nparent\n", "parent work");
        let parent_tip = vcs.head(&parent).expect("tip");
        let child = root.join("child");
        vcs.create_worktree(&repo, &child, "thread/feat-2", &parent_tip).expect("child");
        commit(&child, "a.txt", "one\nparent\nchild\n", "child work");
        git(&repo, &["merge", "--squash", "--quiet", "thread/feat-1"]).expect("squash");
        git(&repo, &["-c", "user.name=T", "-c", "user.email=t@t", "commit", "--quiet", "-m", "squashed parent"]).expect("commit");
        assert_eq!(vcs.rebase_onto(&child, "main", &parent_tip).expect("rebase"), tl_core::MergeIn::Merged);
        assert_eq!(git(&child, &["rev-list", "--count", "main..HEAD"]).expect("count"), "1", "only the child's own commit is left on top of main");
        assert_eq!(std::fs::read_to_string(child.join("a.txt")).expect("read"), "one\nparent\nchild\n");

        commit(&repo, "a.txt", "changed on main\n", "main edits a");
        let before = vcs.head(&child).expect("head");
        assert_eq!(vcs.rebase_onto(&child, "main", "main~1").expect("rebase"), tl_core::MergeIn::Conflicts(vec!["a.txt".into()]));
        assert_eq!(vcs.head(&child).expect("head"), before, "a conflicted rebase is undone");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn init_repo_with(dir: &Path, file: &str, body: &str) {
        std::fs::write(dir.join(file), body).expect("write");
        git(dir, &["init", "--quiet", "-b", "main"]).expect("init");
        git(dir, &["add", "-A"]).expect("add");
        git(dir, &["-c", "user.name=T", "-c", "user.email=t@t", "commit", "--quiet", "-m", "first"]).expect("commit");
    }

    #[test]
    fn parses_numstat_including_binary_files() {
        let files = parse_numstat("3\t1\tsrc/a.rs\n-\t-\tlogo.png\n");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], FileChange { path: "src/a.rs".into(), added: 3, removed: 1 });
        assert_eq!(files[1].added, 0);
    }
}

