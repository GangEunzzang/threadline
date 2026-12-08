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

pub fn current_branch(repo: &Path) -> PortResult<String> {
    git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numstat_including_binary_files() {
        let files = parse_numstat("3\t1\tsrc/a.rs\n-\t-\tlogo.png\n");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], FileChange { path: "src/a.rs".into(), added: 3, removed: 1 });
        assert_eq!(files[1].added, 0);
    }
}

