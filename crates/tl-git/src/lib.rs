use tl_core::t;
use std::path::Path;
use std::process::Command;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests, SnapshotChange, SnapshotChangeKind, Vcs};
use tl_core::FileChange;

mod work;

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

fn git_env(cwd: &Path, env: &[(&str, &str)], args: &[&str]) -> PortResult<String> {
    let out = Command::new("git")
        .args(args)
        .envs(env.iter().copied())
        .current_dir(cwd)
        .output()
        .map_err(|e| PortError::new(format!("git: {e}")))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(PortError::new(format!("git {}: {msg}", args.join(" "))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The folder's files as a tree, written through a copy of the index so the real one is left alone.
fn worktree_tree(worktree: &Path) -> PortResult<String> {
    let path = |name: &str| git(worktree, &["rev-parse", "--git-path", name]).map(|p| worktree.join(p));
    let index = path("index")?;
    let scratch = path("threadline-snapshot.index")?;
    if index.exists() {
        std::fs::copy(&index, &scratch).map_err(|e| PortError::new(e.to_string()))?;
    }
    let file = scratch.to_string_lossy().into_owned();
    let env = [("GIT_INDEX_FILE", file.as_str())];
    let tree = git_env(worktree, &env, &["add", "-A"]).and_then(|_| git_env(worktree, &env, &["write-tree"]));
    let _ = std::fs::remove_file(&scratch);
    tree
}

pub fn parse_name_status(out: &str) -> Vec<SnapshotChange> {
    out.lines()
        .filter_map(|line| {
            let (status, path) = line.split_once('\t')?;
            let kind = match status.chars().next()? {
                'A' => SnapshotChangeKind::Added,
                'D' => SnapshotChangeKind::Deleted,
                _ => SnapshotChangeKind::Changed,
            };
            Some(SnapshotChange { path: path.to_string(), kind })
        })
        .collect()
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
        work::changed_files(worktree, base)
    }

    fn file_diff(&self, worktree: &Path, base: &str, path: &str) -> PortResult<String> {
        work::file_diff(worktree, base, path, tl_core::ports::DiffOptions::default())
    }

    fn file_diff_with(&self, worktree: &Path, base: &str, path: &str, options: tl_core::ports::DiffOptions) -> PortResult<String> {
        work::file_diff(worktree, base, path, options)
    }

    fn change_kinds(&self, worktree: &Path, base: &str) -> PortResult<Vec<(String, tl_core::ChangeKind)>> {
        work::change_kinds(worktree, base)
    }

    fn work_status(&self, dir: &Path) -> PortResult<Vec<tl_core::WorkFile>> {
        work::status(dir)
    }

    fn work_diff(&self, dir: &Path, path: &str, staged: bool) -> PortResult<String> {
        work::work_diff(dir, path, staged)
    }

    fn stage(&self, dir: &Path, paths: &[String]) -> PortResult<()> {
        work::stage(dir, paths)
    }

    fn unstage(&self, dir: &Path, paths: &[String]) -> PortResult<()> {
        work::unstage(dir, paths)
    }

    fn apply_to_index(&self, dir: &Path, patch: &str, reverse: bool) -> PortResult<()> {
        work::apply_to_index(dir, patch, reverse)
    }

    fn commit_staged(&self, dir: &Path, message: &str, amend: bool) -> PortResult<String> {
        work::commit_staged(dir, message, amend)
    }

    fn subject(&self, dir: &Path, commit: &str) -> PortResult<String> {
        git(dir, &["log", "-1", "--format=%s", commit])
    }

    fn on_remote(&self, dir: &Path, commit: &str) -> bool {
        git(dir, &["branch", "-r", "--contains", commit]).is_ok_and(|out| !out.is_empty())
    }

    fn rename_branch(&self, dir: &Path, from: &str, to: &str) -> PortResult<()> {
        git(dir, &["branch", "-m", from, to]).map(|_| ())
    }

    fn review_snapshot(&self, dir: &Path, reference: &str) -> PortResult<String> {
        work::snapshot(dir, reference)
    }

    fn changes_since(&self, dir: &Path, point: &str) -> PortResult<Vec<FileChange>> {
        work::changes_since(dir, point)
    }

    fn diff_since(&self, dir: &Path, point: &str, path: &str, options: tl_core::ports::DiffOptions) -> PortResult<String> {
        work::diff_since(dir, point, path, options)
    }

    fn file_bytes(&self, dir: &Path, rev: Option<&str>, path: &str) -> PortResult<Option<Vec<u8>>> {
        work::file_bytes(dir, rev, path)
    }

    fn branch_pushed(&self, dir: &Path, branch: &str) -> bool {
        git(dir, &["rev-parse", "--verify", "--quiet", &format!("refs/remotes/origin/{branch}")]).is_ok()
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

    fn snapshot(&self, worktree: &Path) -> PortResult<String> {
        let tree = worktree_tree(worktree)?;
        let head = git(worktree, &["rev-parse", "HEAD"])?;
        let who = [
            ("GIT_AUTHOR_NAME", "Threadline"),
            ("GIT_AUTHOR_EMAIL", "threadline@localhost"),
            ("GIT_COMMITTER_NAME", "Threadline"),
            ("GIT_COMMITTER_EMAIL", "threadline@localhost"),
        ];
        let commit = git_env(worktree, &who, &["commit-tree", &tree, "-p", &head, "-m", "Threadline snapshot"])?;
        // A ref keeps the commit from being garbage-collected while the thread can still go back to it.
        git(worktree, &["update-ref", &format!("refs/threadline/snapshots/{commit}"), &commit])?;
        Ok(commit)
    }

    fn snapshot_changes(&self, worktree: &Path, snapshot: &str) -> PortResult<Vec<SnapshotChange>> {
        let tree = worktree_tree(worktree)?;
        let out = git(worktree, &["diff-tree", "-r", "--no-renames", "--name-status", snapshot, &tree])?;
        Ok(parse_name_status(&out))
    }

    fn restore_snapshot(&self, worktree: &Path, snapshot: &str) -> PortResult<Vec<SnapshotChange>> {
        let changes = self.snapshot_changes(worktree, snapshot)?;
        for c in changes.iter().filter(|c| c.kind == SnapshotChangeKind::Added) {
            std::fs::remove_file(worktree.join(&c.path)).map_err(|e| PortError::new(format!("{}: {e}", c.path)))?;
        }
        let back: Vec<&str> = changes.iter().filter(|c| c.kind != SnapshotChangeKind::Added).map(|c| c.path.as_str()).collect();
        let source = format!("--source={snapshot}");
        for chunk in back.chunks(200) {
            let mut args = vec!["restore", source.as_str(), "--worktree", "--"];
            args.extend(chunk.iter().copied());
            git(worktree, &args)?;
        }
        Ok(changes)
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
        let mut args = vec!["pr", "create", "--head", pr.branch, "--base", pr.base, "--title", pr.title, "--body", pr.body];
        if pr.draft {
            args.push("--draft");
        }
        let out = Command::new("gh")
            .args(&args)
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
        let view = gh_json(dir, &["pr", "view", url, "--json", "state,statusCheckRollup,reviews,comments,isDraft,headRefOid,baseRefName,mergeStateStatus,autoMergeRequest"])?;
        let mut status = parse_status(url, &view);
        if let Some(api) = review_comments_path(url)
            && let Ok(lines) = gh_json(dir, &["api", &api])
        {
            status.comments.extend(parse_line_comments(&lines));
        }
        if let Some((methods, auto)) = repo_merge_settings(dir, url) {
            status.methods = methods;
            status.auto_merge_allowed = auto;
        }
        Ok(status)
    }

    fn merge(&self, dir: &Path, url: &str, style: tl_core::MergeStyle, auto: bool) -> PortResult<()> {
        let mut args = vec!["pr", "merge", url, style.flag()];
        if auto {
            args.push("--auto");
        }
        gh(dir, &args)
    }

    fn cancel_auto_merge(&self, dir: &Path, url: &str) -> PortResult<()> {
        gh(dir, &["pr", "merge", url, "--disable-auto"])
    }

    fn mark_ready(&self, dir: &Path, url: &str) -> PortResult<()> {
        gh(dir, &["pr", "ready", url])
    }
}

fn gh(dir: &Path, args: &[&str]) -> PortResult<()> {
    let out = Command::new("gh").args(args).current_dir(dir).output().map_err(|e| PortError::new(format!("gh: {e}")))?;
    if !out.status.success() {
        return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    Ok(())
}

type MergeSettings = (Vec<tl_core::MergeStyle>, bool);

/// The repository's allowed merge methods change rarely, so they're asked for at most every 10 minutes.
fn repo_merge_settings(dir: &Path, url: &str) -> Option<MergeSettings> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, MergeSettings)>>> = OnceLock::new();
    let repo = repo_path(url)?;
    let cache = CACHE.get_or_init(Default::default);
    if let Some((at, s)) = cache.lock().ok()?.get(&repo)
        && at.elapsed() < Duration::from_secs(600)
    {
        return Some(s.clone());
    }
    let v = gh_json(dir, &["api", &repo]).ok()?;
    let settings = parse_merge_settings(&v);
    cache.lock().ok()?.insert(repo, (Instant::now(), settings.clone()));
    Some(settings)
}

fn parse_merge_settings(v: &serde_json::Value) -> MergeSettings {
    use tl_core::MergeStyle;
    let on = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(true);
    let methods = [("allow_squash_merge", MergeStyle::Squash), ("allow_merge_commit", MergeStyle::Merge), ("allow_rebase_merge", MergeStyle::Rebase)]
        .into_iter()
        .filter(|(k, _)| on(k))
        .map(|(_, m)| m)
        .collect();
    (methods, v.get("allow_auto_merge").and_then(|x| x.as_bool()).unwrap_or(false))
}

/// `https://github.com/o/r/pull/7` → `repos/o/r`
fn repo_path(url: &str) -> Option<String> {
    let rest = url.split("github.com/").nth(1)?;
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [owner, repo, ..] if !owner.is_empty() && !repo.is_empty() => Some(format!("repos/{owner}/{repo}")),
        _ => None,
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
    let auto_merge = match v["autoMergeRequest"]["mergeMethod"].as_str().map(str::to_ascii_uppercase).as_deref() {
        Some("SQUASH") => Some(tl_core::MergeStyle::Squash),
        Some("REBASE") => Some(tl_core::MergeStyle::Rebase),
        Some(_) => Some(tl_core::MergeStyle::Merge),
        None => None,
    };
    tl_core::PrStatus {
        url: url.into(),
        state: text(v, "state"),
        checks,
        comments,
        draft: v["isDraft"].as_bool().unwrap_or(false),
        head: text(v, "headRefOid"),
        base: text(v, "baseRefName"),
        merge_state: text(v, "mergeStateStatus"),
        auto_merge,
        methods: Vec::new(),
        auto_merge_allowed: false,
    }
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
    fn a_snapshot_puts_changed_new_and_deleted_files_back() {
        let dir = std::env::temp_dir().join(format!("tl-git-snap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let write = |name: &str, body: &str| std::fs::write(dir.join(name), body).expect("write");
        write("a.txt", "one\n");
        write("b.txt", "keep\n");
        write(".gitignore", "ignored.log\n");
        init_repo(&dir, "start").expect("init");
        write("a.txt", "two\n");
        write("draft.txt", "untracked but saved\n");
        let snap = GitCli.snapshot(&dir).expect("snapshot");
        assert!(GitCli.snapshot_changes(&dir, &snap).expect("changes").is_empty());

        write("a.txt", "three\n");
        write("new.txt", "made later\n");
        write("ignored.log", "left alone\n");
        std::fs::remove_file(dir.join("b.txt")).expect("rm");
        let mut changes = GitCli.snapshot_changes(&dir, &snap).expect("changes");
        changes.sort_by(|x, y| x.path.cmp(&y.path));
        let kinds: Vec<(&str, SnapshotChangeKind)> = changes.iter().map(|c| (c.path.as_str(), c.kind)).collect();
        assert_eq!(kinds, vec![("a.txt", SnapshotChangeKind::Changed), ("b.txt", SnapshotChangeKind::Deleted), ("new.txt", SnapshotChangeKind::Added)]);

        GitCli.restore_snapshot(&dir, &snap).expect("restore");
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        assert_eq!(read("a.txt").as_deref(), Some("two\n"));
        assert_eq!(read("b.txt").as_deref(), Some("keep\n"));
        assert_eq!(read("draft.txt").as_deref(), Some("untracked but saved\n"));
        assert_eq!(read("new.txt"), None);
        assert_eq!(read("ignored.log").as_deref(), Some("left alone\n"));
        assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]).expect("count"), "1", "no commit lands on the branch");
        let _ = std::fs::remove_dir_all(&dir);
    }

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

    fn init_repo_with(dir: &Path, file: &str, body: &str) {
        std::fs::write(dir.join(file), body).expect("write");
        git(dir, &["init", "--quiet", "-b", "main"]).expect("init");
        git(dir, &["add", "-A"]).expect("add");
        git(dir, &["-c", "user.name=T", "-c", "user.email=t@t", "commit", "--quiet", "-m", "first"]).expect("commit");
    }

    #[test]
    fn reads_merge_settings_and_auto_merge() {
        let (methods, auto) = parse_merge_settings(&serde_json::json!({"allow_squash_merge": true, "allow_merge_commit": false, "allow_rebase_merge": true, "allow_auto_merge": true}));
        assert_eq!(methods, vec![tl_core::MergeStyle::Squash, tl_core::MergeStyle::Rebase]);
        assert!(auto);
        assert_eq!(repo_path("https://github.com/o/r/pull/7").as_deref(), Some("repos/o/r"));
        let s = parse_status("u", &serde_json::json!({"state": "OPEN", "isDraft": true, "headRefOid": "abc", "autoMergeRequest": {"mergeMethod": "SQUASH"}, "mergeStateStatus": "BLOCKED"}));
        assert!(s.draft && s.head == "abc" && s.auto_merge == Some(tl_core::MergeStyle::Squash) && s.merge_state == "BLOCKED");
        assert_eq!(parse_status("u", &serde_json::json!({"state": "OPEN", "autoMergeRequest": null})).auto_merge, None);
    }

    #[test]
    fn parses_numstat_including_binary_files() {
        let files = parse_numstat("3\t1\tsrc/a.rs\n-\t-\tlogo.png\n");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], FileChange { path: "src/a.rs".into(), added: 3, removed: 1 });
        assert_eq!(files[1].added, 0);
    }
}

