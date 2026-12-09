use tl_core::t;
use std::path::Path;
use std::process::Command;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests, Vcs};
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

    fn current_branch(&self, repo: &Path) -> PortResult<String> {
        current_branch(repo)
    }

    fn list_files(&self, dir: &Path) -> PortResult<Vec<String>> {
        let out = git(dir, &["ls-files", "--cached", "--others", "--exclude-standard", "-z"])?;
        let mut files: Vec<String> = out.split('\0').filter(|p| !p.is_empty() && !p.starts_with(".threadline/")).map(str::to_string).collect();
        files.dedup();
        Ok(files)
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

pub struct GhCli;

impl PullRequests for GhCli {
    fn unavailable_reason(&self) -> Option<String> {
        match Command::new("gh").args(["auth", "status"]).output() {
            Err(_) => Some(t!("Install the GitHub CLI (gh) to open pull requests from here.", "여기서 PR을 열려면 GitHub CLI(gh)를 설치해 주세요.")),
            Ok(out) if !out.status.success() => Some(t!("Sign in to the GitHub CLI first: run gh auth login.", "먼저 GitHub CLI에 로그인해 주세요. gh auth login을 실행하면 돼요.")),
            Ok(_) => None,
        }
    }

    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        let out = Command::new("gh")
            .args(["pr", "create", "--head", pr.branch, "--base", pr.base, "--title", pr.title, "--body", pr.body])
            .current_dir(pr.dir)
            .output()
            .map_err(|e| PortError::new(format!("gh: {e}")))?;
        let text = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        text.lines()
            .rev()
            .find(|l| l.starts_with("http"))
            .map(str::to_string)
            .ok_or_else(|| PortError::new("gh did not return a pull request link"))
    }

    fn status(&self, dir: &Path, url: &str) -> PortResult<tl_core::PrStatus> {
        let view = gh_json(dir, &["pr", "view", url, "--json", "state,statusCheckRollup,reviews,comments"])?;
        let mut status = parse_status(url, &view);
        if let Some(api) = review_comments_path(url)
            && let Ok(lines) = gh_json(dir, &["api", &api])
        {
            status.comments.extend(parse_line_comments(&lines));
        }
        Ok(status)
    }
}

fn gh_json(dir: &Path, args: &[&str]) -> PortResult<serde_json::Value> {
    let out = Command::new("gh").args(args).current_dir(dir).output().map_err(|e| PortError::new(format!("gh: {e}")))?;
    if !out.status.success() {
        return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| PortError::new(format!("gh returned something unexpected: {e}")))
}

/// `https://github.com/o/r/pull/7` → `repos/o/r/pulls/7/comments`
fn review_comments_path(url: &str) -> Option<String> {
    let rest = url.split("github.com/").nth(1)?;
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [owner, repo, "pull", n, ..] => Some(format!("repos/{owner}/{repo}/pulls/{n}/comments")),
        _ => None,
    }
}

fn text(v: &serde_json::Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn parse_status(url: &str, v: &serde_json::Value) -> tl_core::PrStatus {
    use tl_core::{CheckState, PrCheck, PrComment};
    let checks = v["statusCheckRollup"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|c| {
                    let name = if c.get("name").is_some() { text(c, "name") } else { text(c, "context") };
                    let verdict = if c.get("conclusion").is_some() { text(c, "conclusion") } else { text(c, "state") };
                    let state = match verdict.to_ascii_uppercase().as_str() {
                        "SUCCESS" | "NEUTRAL" => CheckState::Pass,
                        "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => CheckState::Fail,
                        "SKIPPED" => CheckState::Skipped,
                        _ => CheckState::Pending,
                    };
                    let link = if c.get("detailsUrl").is_some() { text(c, "detailsUrl") } else { text(c, "targetUrl") };
                    PrCheck { name, state, url: (!link.is_empty()).then_some(link) }
                })
                .collect()
        })
        .unwrap_or_default();
    let mut comments = Vec::new();
    for key in ["reviews", "comments"] {
        for c in v[key].as_array().into_iter().flatten() {
            let body = text(c, "body");
            if body.trim().is_empty() {
                continue;
            }
            comments.push(PrComment { author: text(&c["author"], "login"), body, path: None, line: None });
        }
    }
    tl_core::PrStatus { url: url.into(), state: text(v, "state"), checks, comments }
}

fn parse_line_comments(v: &serde_json::Value) -> Vec<tl_core::PrComment> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|c| tl_core::PrComment {
            author: text(&c["user"], "login"),
            body: text(c, "body"),
            path: c.get("path").and_then(|p| p.as_str()).map(String::from),
            line: c.get("line").and_then(|l| l.as_u64()).map(|l| l as u32),
        })
        .collect()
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

    #[test]
    fn reads_pr_checks_and_comments() {
        let view = serde_json::json!({
            "state": "OPEN",
            "statusCheckRollup": [
                {"__typename": "CheckRun", "name": "rust", "conclusion": "FAILURE", "detailsUrl": "https://ci/1"},
                {"__typename": "CheckRun", "name": "web", "conclusion": "", "status": "IN_PROGRESS"},
                {"__typename": "StatusContext", "context": "deploy", "state": "SUCCESS", "targetUrl": ""}
            ],
            "reviews": [{"author": {"login": "ana"}, "body": "Looks close", "state": "COMMENTED"}, {"author": {"login": "bo"}, "body": "", "state": "APPROVED"}],
            "comments": []
        });
        let s = parse_status("https://github.com/o/r/pull/7", &view);
        assert_eq!(s.checks.iter().map(|c| c.state).collect::<Vec<_>>(), vec![tl_core::CheckState::Fail, tl_core::CheckState::Pending, tl_core::CheckState::Pass]);
        assert_eq!(s.comments.len(), 1);
        assert_eq!(review_comments_path("https://github.com/o/r/pull/7").as_deref(), Some("repos/o/r/pulls/7/comments"));
        let lines = parse_line_comments(&serde_json::json!([{"user": {"login": "cy"}, "body": "Nit", "path": "a.rs", "line": 4}]));
        assert_eq!(lines[0].line, Some(4));
    }

    #[test]
    fn parses_numstat_including_binary_files() {
        let files = parse_numstat("3\t1\tsrc/a.rs\n-\t-\tlogo.png\n");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], FileChange { path: "src/a.rs".into(), added: 3, removed: 1 });
        assert_eq!(files[1].added, 0);
    }
}

