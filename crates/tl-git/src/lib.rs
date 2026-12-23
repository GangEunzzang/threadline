pub mod rule_hooks;
use tl_core::t;
use std::path::Path;
use std::process::Command;
use tl_core::ports::{PortError, PortResult, SnapshotChange, SnapshotChangeKind, Vcs};
use tl_core::FileChange;

mod work;

pub struct GitCli;

fn git(cwd: &Path, args: &[&str]) -> PortResult<String> {
    // Background reads like `git status` must not take the index lock a person's own commit needs.
    // Paths come as they are named: quoted, a Korean file name matches no file of the repository.
    let out = Command::new("git")
        .args(["-c", "core.quotepath=off"])
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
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
    static NEXT_SNAPSHOT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT_SNAPSHOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let scratch = path(&format!("threadline-snapshot-{}-{seq}.index", std::process::id()))?;
    if index.exists() {
        work::copy_index(&index, &scratch).map_err(|e| PortError::new(e.to_string()))?;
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

fn parse_log(out: &str) -> Vec<tl_core::ports::CommitFiles> {
    out.split('\u{1e}')
        .filter_map(|block| {
            let mut lines = block.lines();
            let (id, subject) = lines.next()?.split_once('\u{1f}')?;
            let files = lines.map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
            Some(tl_core::ports::CommitFiles { id: id.trim().to_string(), subject: subject.trim().to_string(), files })
        })
        .collect()
}

fn restore_changes(worktree: &Path, snapshot: &str, changes: Vec<SnapshotChange>) -> PortResult<Vec<SnapshotChange>> {
    for c in changes.iter().filter(|c| c.kind == SnapshotChangeKind::Added) {
        std::fs::remove_file(worktree.join(&c.path)).map_err(|e| PortError::new(format!("{}: {e}", c.path)))?;
    }
    let back: Vec<&str> = changes.iter().filter(|c| c.kind != SnapshotChangeKind::Added).map(|c| c.path.as_str()).collect();
    let source = format!("--source={snapshot}");
    for chunk in back.chunks(200) {
        let mut args = vec!["restore", source.as_str(), "--worktree", "--"];
        args.extend(chunk.iter().copied());
        git_env(worktree, &[("GIT_LITERAL_PATHSPECS", "1")], &args)?;
    }
    Ok(changes)
}

impl Vcs for GitCli {
    fn head(&self, repo: &Path) -> PortResult<String> {
        git(repo, &["rev-parse", "HEAD"])
    }

    fn checkout_paths(&self, repo: &Path) -> PortResult<Vec<String>> {
        Ok(git(repo, &["worktree", "list", "--porcelain", "-z"])?
            .split('\0')
            .filter_map(|part| part.strip_prefix("worktree "))
            .filter(|path| Path::new(path).is_dir())
            .map(str::to_string)
            .collect())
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

    fn recent_subjects(&self, dir: &Path, from: &str, count: u32) -> PortResult<Vec<String>> {
        let out = git(dir, &["log", "-n", &count.to_string(), "--no-merges", "--format=%s", from])?;
        Ok(out.lines().map(str::to_string).collect())
    }

    fn message(&self, dir: &Path, commit: &str) -> PortResult<String> {
        git(dir, &["log", "-1", "--format=%B", commit])
    }

    fn last_tag(&self, dir: &Path) -> Option<(String, i64)> {
        let tag = git(dir, &["describe", "--tags", "--abbrev=0"]).ok().filter(|t| !t.is_empty())?;
        let at = self.commit_time(dir, &tag)?;
        Some((tag, at))
    }

    fn commit_time(&self, dir: &Path, rev: &str) -> Option<i64> {
        let commit = format!("{rev}^{{commit}}");
        git(dir, &["log", "-1", "--format=%ct", &commit]).ok()?.trim().parse::<i64>().ok().map(|s| s * 1000)
    }

    fn on_another_branch(&self, dir: &Path, commit: &str) -> bool {
        !self.is_ancestor(dir, commit, "HEAD") && git(dir, &["for-each-ref", "--count=1", "--contains", commit, "refs/heads", "refs/remotes"]).is_ok_and(|out| !out.is_empty())
    }

    fn commits_since(&self, dir: &Path, since: &str) -> PortResult<Vec<tl_core::ports::CommitFiles>> {
        if !self.is_ancestor(dir, since, "HEAD") {
            return Err(PortError::new(format!("{since} isn't behind HEAD")));
        }
        let range = format!("{since}..HEAD");
        let out = git(dir, &["log", "--reverse", "-n", "300", "--name-only", "--format=%x1e%h%x1f%s", &range])?;
        Ok(parse_log(&out))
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
        // Threadline rewrites its docs index as the code moves; that alone doesn't make a checkout dirty.
        Ok(!git(repo, &["status", "--porcelain", "--untracked-files=no", "--", ".", ":(exclude)threadline/docs.json", ":(exclude)threadline/reference"])?.is_empty())
    }

    fn rule_changes(&self, dir: &Path, base: &str) -> Vec<tl_core::rule_checks::Changed> {
        rule_hooks::working(dir, base)
    }

    fn messages_since(&self, dir: &Path, base: &str) -> Vec<String> {
        rule_hooks::since(dir, base).1
    }

    fn rule_hooks(&self, repo: &Path) -> tl_core::rule_checks::HooksView {
        rule_hooks::status(repo)
    }

    fn set_rule_hooks(&self, repo: &Path, cli: Option<&str>, on: bool) -> PortResult<tl_core::rule_checks::HooksView> {
        if on { rule_hooks::install(repo, cli) } else { rule_hooks::remove(repo) }.map_err(PortError::new)
    }

    fn check_log(&self, repo: &Path) -> Vec<tl_core::rule_checks::CheckEvent> {
        rule_hooks::read_log(repo)
    }

    fn log_checks(&self, repo: &Path, events: &[tl_core::rule_checks::CheckEvent]) {
        rule_hooks::log(repo, events);
    }

    fn commit_all_with(&self, worktree: &Path, message: &str, env: &[(&str, &str)]) -> PortResult<()> {
        git(worktree, &["add", "-A"])?;
        if git(worktree, &["diff", "--cached", "--quiet"]).is_ok() {
            return Ok(());
        }
        git_env(worktree, env, &["commit", "--quiet", "-m", message]).map(|_| ())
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

    fn add_origin(&self, repo: &Path, url: &str) -> PortResult<()> {
        let url = url.trim();
        if url.is_empty() || url.starts_with('-') {
            return Err(PortError::new(t!("That doesn't look like a repository address.", "저장소 주소가 아닌 것 같아요.")));
        }
        git(repo, &["remote", "add", "origin", url])?;
        if git(repo, &["symbolic-ref", "-q", "HEAD"]).is_err() {
            return Ok(());
        }
        git(repo, &["push", "--quiet", "-u", "origin", "HEAD"])
            .map(|_| ())
            .map_err(|e| PortError::new(t!("Added origin, but couldn't push to it: {e}", "origin을 추가했지만 푸시하지 못했어요: {e}")))
    }

    fn commit_paths(&self, repo: &Path, paths: &[&str], message: &str) -> PortResult<bool> {
        if git(repo, &["symbolic-ref", "-q", "HEAD"]).is_err() || git(repo, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok() {
            return Ok(false);
        }
        let tracked: Vec<&str> = paths.iter().copied().filter(|p| git(repo, &["ls-files", "--error-unmatch", "--", p]).is_ok()).collect();
        if tracked.is_empty() {
            return Ok(false);
        }
        let status: Vec<&str> = ["status", "--porcelain", "--"].into_iter().chain(tracked.iter().copied()).collect();
        if git(repo, &status)?.is_empty() {
            return Ok(false);
        }
        let named = git(repo, &["config", "user.email"]).is_ok_and(|e| !e.is_empty());
        let who: &[&str] = if named { &[] } else { &["-c", "user.name=Threadline", "-c", "user.email=threadline@localhost"] };
        let args: Vec<&str> = who.iter().copied().chain(["commit", "--quiet", "--only", "-m", message, "--"]).chain(tracked.iter().copied()).collect();
        git(repo, &args).map(|_| true)
    }

    fn track(&self, repo: &Path, path: &str) -> PortResult<()> {
        if git(repo, &["check-ignore", "-q", "--", path]).is_ok() || git(repo, &["ls-files", "--error-unmatch", "--", path]).is_ok() {
            return Ok(());
        }
        git(repo, &["add", "--intent-to-add", "--", path]).map(|_| ())
    }

    fn push(&self, worktree: &Path, branch: &str) -> PortResult<()> {
        git(worktree, &["push", "--quiet", "-u", "origin", branch]).map(|_| ())
    }

    fn remove_worktree(&self, repo: &Path, path: &Path) -> PortResult<()> {
        git(repo, &["worktree", "remove", "--force", &path.to_string_lossy()])?;
        git(repo, &["worktree", "prune"]).map(|_| ())
    }

    fn create_partial_worktree(&self, repo: &Path, path: &Path, branch: &str, base: &str, folders: &[String]) -> PortResult<()> {
        if folders.is_empty() {
            return self.create_worktree(repo, path, branch, base);
        }
        let p = path.to_string_lossy();
        git(repo, &["worktree", "add", "--no-checkout", "-B", branch, &p, base])?;
        let filled = self.set_partial(path, folders).and_then(|_| git(path, &["read-tree", "-mu", "HEAD"]));
        if let Err(e) = filled {
            let _ = git(repo, &["worktree", "remove", "--force", &p]);
            return Err(e);
        }
        Ok(())
    }

    fn set_partial(&self, worktree: &Path, folders: &[String]) -> PortResult<()> {
        if folders.is_empty() {
            return git(worktree, &["sparse-checkout", "disable"]).map(|_| ());
        }
        let mut args = vec!["sparse-checkout", "set", "--cone", "--"];
        args.extend(folders.iter().map(String::as_str));
        git(worktree, &args).map(|_| ())
    }

    fn layout(&self, repo: &Path) -> PortResult<tl_core::setup::RepoLayout> {
        let out = git(repo, &["ls-files", "-z"])?;
        let large_from = std::env::var("THREADLINE_LARGE_REPO_FILES").ok().and_then(|v| v.parse().ok()).unwrap_or(tl_core::setup::LARGE_REPO_FILES);
        Ok(tl_core::setup::layout_of(out.split('\0').filter(|p| !p.is_empty()), large_from))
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
        let out = git(worktree, &["diff-tree", "-z", "-r", "--no-renames", "--name-status", snapshot, &tree])?;
        let mut fields = out.split_terminator('\0');
        let mut changes = Vec::new();
        while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
            let kind = match status {
                "A" => SnapshotChangeKind::Added,
                "D" => SnapshotChangeKind::Deleted,
                _ => SnapshotChangeKind::Changed,
            };
            changes.push(SnapshotChange { path: path.into(), kind });
        }
        Ok(changes)
    }

    fn restore_snapshot(&self, worktree: &Path, snapshot: &str) -> PortResult<Vec<SnapshotChange>> {
        let changes = self.snapshot_changes(worktree, snapshot)?;
        restore_changes(worktree, snapshot, changes)
    }

    fn snapshot_patch(&self, worktree: &Path, base: &str, snapshot: &str) -> PortResult<Vec<u8>> {
        let out = Command::new("git")
            .args(["diff", "--binary", "--no-ext-diff", "--no-textconv", "--full-index", base, snapshot, "--"])
            .current_dir(worktree)
            .output()
            .map_err(|e| PortError::new(e.to_string()))?;
        if !out.status.success() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(out.stdout)
    }

    fn apply_reviewed_patch(&self, worktree: &Path, patch: &[u8]) -> PortResult<()> {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = Command::new("git")
            .args(["apply", "--whitespace=nowarn", "-"])
            .current_dir(worktree)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|e| PortError::new(e.to_string()))?;
        let mut stdin = child.stdin.take().ok_or_else(|| PortError::new("git apply has no input"))?;
        let (out, written) = std::thread::scope(|scope| {
            let writer = scope.spawn(move || stdin.write_all(patch));
            (child.wait_with_output(), writer.join())
        });
        let out = out.map_err(|e| PortError::new(e.to_string()))?;
        if !out.status.success() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        written.map_err(|_| PortError::new("git apply input failed"))?.map_err(|e| PortError::new(e.to_string()))
    }

    fn restore_snapshot_paths(&self, worktree: &Path, snapshot: &str, paths: &[String]) -> PortResult<Vec<SnapshotChange>> {
        let changes = self.snapshot_changes(worktree, snapshot)?;
        let chosen = changes.into_iter().filter(|change| paths.contains(&change.path)).collect();
        restore_changes(worktree, snapshot, chosen)
    }

    fn bundle(&self, worktree: &Path, commit: &str, name: &str, since: Option<&str>) -> PortResult<Vec<u8>> {
        git(worktree, &["update-ref", name, commit])?;
        let out = worktree.join(git(worktree, &["rev-parse", "--git-path", "threadline-cloud.bundle"])?);
        let out_s = out.to_string_lossy().into_owned();
        let not = since.filter(|s| *s != commit).map(|s| format!("^{s}"));
        let mut args = vec!["bundle", "create", "--quiet", out_s.as_str(), name];
        args.extend(not.as_deref());
        git(worktree, &args)?;
        let bytes = std::fs::read(&out).map_err(|e| PortError::new(e.to_string()));
        let _ = std::fs::remove_file(&out);
        bytes
    }

    fn apply_patch(&self, worktree: &Path, patch: &[u8]) -> PortResult<Vec<String>> {
        if patch.iter().all(u8::is_ascii_whitespace) {
            return Ok(Vec::new());
        }
        let file = worktree.join(git(worktree, &["rev-parse", "--git-path", "threadline-cloud.patch"])?);
        std::fs::write(&file, patch).map_err(|e| PortError::new(e.to_string()))?;
        let f = file.to_string_lossy().into_owned();
        let touched = git(worktree, &["apply", "--numstat", f.as_str()])
            .map(|out| out.lines().filter_map(|l| l.split('\t').nth(2)).map(str::to_string).collect::<Vec<_>>());
        let applied = git(worktree, &["apply", "--whitespace=nowarn", f.as_str()]).or_else(|_| git(worktree, &["apply", "--3way", "--whitespace=nowarn", f.as_str()]));
        if applied.is_ok() {
            let _ = std::fs::remove_file(&file);
        }
        applied.map_err(|e| {
            PortError::new(t!(
                "The changes from the cloud machine didn’t apply: {e}. The patch is kept at {f}.",
                "클라우드 머신의 변경을 적용하지 못했어요: {e}. 패치는 {f}에 남겨 뒀어요."
            ))
        })?;
        touched
    }

    fn fetch(&self, repo: &Path, branch: Option<&str>) -> PortResult<()> {
        let mut args = vec!["fetch", "--quiet", "--no-tags", "origin"];
        args.extend(branch);
        fetch_with_timeout(repo, &args, std::time::Duration::from_secs(30))
    }

    fn fetch_quick(&self, repo: &Path, branch: Option<&str>) -> PortResult<()> {
        let mut args = vec!["fetch", "--quiet", "--no-tags", "origin"];
        args.extend(branch);
        fetch_with_timeout(repo, &args, std::time::Duration::from_secs(8))
    }

    fn upstream(&self, dir: &Path) -> Option<String> {
        git(dir, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]).ok().filter(|u| !u.is_empty())
    }

    fn update_to(&self, dir: &Path, to: &str, detach: bool) -> PortResult<()> {
        if detach {
            git(dir, &["checkout", "--quiet", "--detach", to]).map(|_| ())
        } else {
            git(dir, &["merge", "--ff-only", "--quiet", to]).map(|_| ())
        }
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
        let merge: Vec<&str> = signature(dir).iter().copied().chain(["merge", "--no-ff", "--no-edit", "--quiet", "-m", message, git_ref]).collect();
        if git(dir, &merge).is_ok() {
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
        let rebase: Vec<&str> = signature(dir).iter().copied().chain(["-c", "core.editor=true", "rebase", "--quiet", "--onto", onto, old_base]).collect();
        if git(dir, &rebase).is_ok() {
            return Ok(tl_core::MergeIn::Merged);
        }
        let conflicts: Vec<String> = git(dir, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default().lines().map(str::to_string).collect();
        git(dir, &["rebase", "--abort"])?;
        Ok(tl_core::MergeIn::Conflicts(conflicts))
    }

    fn force_push(&self, worktree: &Path, branch: &str) -> PortResult<()> {
        git(worktree, &["push", "--quiet", "--force-with-lease", "-u", "origin", branch]).map(|_| ())
    }

    fn merge_base_of(&self, repo: &Path, a: &str, b: &str) -> PortResult<String> {
        git(repo, &["merge-base", a, b])
    }

    fn changed_between(&self, repo: &Path, base: &str, head: &str) -> PortResult<Vec<String>> {
        Ok(git(repo, &["diff", "--name-only", base, head])?.lines().map(String::from).collect())
    }

    fn export_tree(&self, repo: &Path, git_ref: &str, into: &Path) -> PortResult<()> {
        use std::process::Stdio;
        std::fs::create_dir_all(into).map_err(|e| PortError::new(e.to_string()))?;
        let mut archive = Command::new("git").args(["archive", "--format=tar", git_ref]).current_dir(repo).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| PortError::new(format!("git: {e}")))?;
        let out = archive.stdout.take().ok_or_else(|| PortError::new("git archive: no output"))?;
        let unpacked = Command::new("tar").args(["-x", "-f", "-"]).current_dir(into).stdin(out).stderr(Stdio::null()).status();
        let archived = archive.wait();
        match (archived, unpacked) {
            (Ok(a), Ok(t)) if a.success() && t.success() => Ok(()),
            _ => Err(PortError::new(format!("git archive {git_ref}: couldn't write the files"))),
        }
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

    fn unignore_locally(&self, repo: &Path, pattern: &str) -> PortResult<()> {
        let git_dir = git(repo, &["rev-parse", "--git-common-dir"])?;
        let file = repo.join(git_dir).join("info").join("exclude");
        let Ok(current) = std::fs::read_to_string(&file) else { return Ok(()) };
        if !current.lines().any(|l| l.trim() == pattern) {
            return Ok(());
        }
        let kept: String = current.lines().filter(|l| l.trim() != pattern).map(|l| format!("{l}\n")).collect();
        std::fs::write(&file, kept).map_err(|e| PortError::new(e.to_string()))
    }

    fn author(&self, repo: &Path) -> Option<String> {
        git(repo, &["config", "user.name"]).ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
    }

    fn remote_url(&self, repo: &Path) -> Option<String> {
        git(repo, &["remote", "get-url", "origin"]).ok().filter(|u| !u.is_empty())
    }

    fn tracked(&self, repo: &Path, dir: &str) -> Vec<String> {
        git(repo, &["ls-tree", "-r", "--name-only", "HEAD", "--", dir]).map(|out| out.lines().map(str::to_string).collect()).unwrap_or_default()
    }

    fn restore_dir(&self, repo: &Path, dir: &str) -> PortResult<()> {
        git(repo, &["reset", "--quiet", "HEAD", "--", dir])?;
        if self.tracked(repo, dir).is_empty() {
            return Ok(());
        }
        git(repo, &["checkout", "--quiet", "HEAD", "--", dir]).map(|_| ())
    }

    fn history(&self, repo: &Path, days: u32) -> PortResult<tl_core::capture::History> {
        let local = |b: &str| git(repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{b}")]).is_ok();
        let default_branch = self.default_branch(repo).or_else(|| ["main", "master"].into_iter().find(|b| local(b)).map(str::to_string)).or_else(|| current_branch(repo).ok()).unwrap_or_default();
        let since = format!("--since={days}.days");
        let log = git(repo, &["log", "--branches", "--remotes", "--date-order", &since, "--name-only", "--format=%x1e%H%x1f%P%x1f%an%x1f%ct%x1f%s%x1f%b%x1d"])?;
        let refs = git(repo, &["for-each-ref", "--format=%(refname)%09%(objectname)", "refs/heads", "refs/remotes"]).unwrap_or_default();
        Ok(parse_history(&log, &refs, default_branch))
    }

    fn remove_committed(&self, repo: &Path, paths: &[String], message: &str) -> PortResult<bool> {
        if paths.is_empty() || git(repo, &["symbolic-ref", "-q", "HEAD"]).is_err() || git(repo, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok() {
            return Ok(false);
        }
        let named = git(repo, &["config", "user.email"]).is_ok_and(|e| !e.is_empty());
        let who: &[&str] = if named { &[] } else { &["-c", "user.name=Threadline", "-c", "user.email=threadline@localhost"] };
        let rm: Vec<&str> = ["rm", "--quiet", "-f", "--"].into_iter().chain(paths.iter().map(String::as_str)).collect();
        git(repo, &rm)?;
        let commit: Vec<&str> = who.iter().copied().chain(["commit", "--quiet", "--only", "-m", message, "--"]).chain(paths.iter().map(String::as_str)).collect();
        git(repo, &commit).map(|_| true)
    }
}

/// Who a commit Threadline makes is by when git has no name for the user: without one git refuses to write a merge or a rebased commit.
fn signature(dir: &Path) -> &'static [&'static str] {
    if git(dir, &["config", "user.email"]).is_ok_and(|e| !e.is_empty()) { &[] } else { &["-c", "user.name=Threadline", "-c", "user.email=threadline@localhost"] }
}

/// `log` is `git log --name-only` with `%x1e%H%x1f%P%x1f%an%x1f%ct%x1f%s%x1f%b%x1d`; `refs` is `for-each-ref` with name and tip.
pub fn parse_history(log: &str, refs: &str, default_branch: String) -> tl_core::capture::History {
    let commits = log
        .split('\u{1e}')
        .filter_map(|record| {
            let (head, files) = record.split_once('\u{1d}')?;
            let mut f = head.split('\u{1f}');
            let sha = f.next()?.trim().to_string();
            let parents = f.next()?.split_whitespace().map(str::to_string).collect();
            let author = f.next()?.to_string();
            let at_ms = f.next()?.trim().parse::<i64>().ok()? * 1000;
            let subject = f.next()?.to_string();
            let body = f.next().unwrap_or("").lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
            let files = files.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
            (!sha.is_empty()).then_some(tl_core::capture::CommitInfo { sha, parents, subject, body, author, at_ms, files })
        })
        .collect();
    let mut default_tips = Vec::new();
    let mut branches: Vec<(String, String)> = Vec::new();
    let mut remote: Vec<(String, String)> = Vec::new();
    for line in refs.lines() {
        let Some((name, sha)) = line.split_once('\t') else { continue };
        let (short, is_local) = match name.strip_prefix("refs/heads/") {
            Some(n) => (n, true),
            None => match name.strip_prefix("refs/remotes/").and_then(|n| n.split_once('/')) {
                Some((_, n)) if n != "HEAD" => (n, false),
                _ => continue,
            },
        };
        if short == default_branch {
            default_tips.push(sha.to_string());
        } else if is_local {
            branches.push((short.to_string(), sha.to_string()));
        } else {
            remote.push((short.to_string(), sha.to_string()));
        }
    }
    for (name, sha) in remote {
        if !branches.iter().any(|(n, _)| *n == name) {
            branches.push((name, sha));
        }
    }
    tl_core::capture::History { commits, default_branch, default_tips, branches }
}

pub fn init_repo(dir: &Path, message: &str) -> PortResult<()> {
    git(dir, &["init", "--quiet", "-b", "main"])?;
    git(dir, &["add", "-A"])?;
    git(dir, &["-c", "user.name=Threadline", "-c", "user.email=sample@threadline.dev", "commit", "--quiet", "-m", message]).map(|_| ())
}

/// Makes a plain folder, or a repository without commits, into one that can be opened: `git init` when needed, then a first commit of what is there.
pub fn start_repo(dir: &Path) -> PortResult<()> {
    match repo_root(dir) {
        Err(_) => {
            git(dir, &["init", "--quiet", "-b", "main"])?;
        }
        Ok(root) if Path::new(&root).canonicalize().ok() != dir.canonicalize().ok() => {
            return Err(PortError::new(t!("That folder is inside another repository: {}", "그 폴더는 다른 저장소 안에 있어요: {}", root)));
        }
        Ok(_) if git(dir, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok() => return Ok(()),
        Ok(_) => {}
    }
    git(dir, &["add", "-A"])?;
    let named = git(dir, &["config", "user.email"]).is_ok_and(|e| !e.is_empty());
    let who: &[&str] = if named { &[] } else { &["-c", "user.name=Threadline", "-c", "user.email=threadline@localhost"] };
    let args: Vec<&str> = who.iter().copied().chain(["commit", "--quiet", "--allow-empty", "-m", "First commit"]).collect();
    git(dir, &args).map(|_| ())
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

/// The checked-out branch, or the short commit of a detached checkout; None before the first commit.
pub fn head_label(repo: &Path) -> Option<String> {
    match current_branch(repo).ok()?.as_str() {
        "HEAD" => git(repo, &["rev-parse", "--short", "HEAD"]).ok(),
        branch => Some(branch.to_string()),
    }
}

/// More than one commit on the current checkout.
pub fn has_history(repo: &Path) -> bool {
    git(repo, &["rev-list", "--max-count=2", "--count", "HEAD"]).is_ok_and(|n| n.trim() == "2")
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn reads_recent_history_with_merges_and_branch_tips() {
        let dir = std::env::temp_dir().join(format!("tl-git-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).expect("dir");
        std::fs::write(dir.join("app/a.py"), "a\n").expect("write");
        init_repo(&dir, "Start").expect("init");
        let me = ["-c", "user.name=Mina", "-c", "user.email=mina@example.com"];
        let run = |args: &[&str]| git(&dir, &me.iter().copied().chain(args.iter().copied()).collect::<Vec<_>>()).expect("git");
        run(&["checkout", "--quiet", "-b", "feature/ENG-7-export"]);
        std::fs::write(dir.join("app/export.py"), "x\n").expect("write");
        run(&["add", "-A"]);
        run(&["commit", "--quiet", "-m", "export rows"]);
        run(&["checkout", "--quiet", "main"]);
        run(&["merge", "--quiet", "--no-ff", "-m", "Merge pull request #5 from acme/feature/ENG-7-export\n\nENG-7 Export rows", "feature/ENG-7-export"]);
        run(&["checkout", "--quiet", "-b", "spike"]);
        std::fs::write(dir.join("app/한글.py"), "y\n").expect("write");
        run(&["add", "-A"]);
        run(&["commit", "--quiet", "-m", "try it"]);
        let h = GitCli.history(&dir, 30).expect("history");
        assert_eq!(h.default_branch, "main");
        assert_eq!(h.commits.len(), 4);
        let merge = h.commits.iter().find(|c| c.parents.len() == 2).expect("the merge");
        assert_eq!((merge.subject.as_str(), merge.body.as_str()), ("Merge pull request #5 from acme/feature/ENG-7-export", "ENG-7 Export rows"));
        assert_eq!(h.default_tips.iter().map(String::as_str).collect::<Vec<_>>(), [merge.sha.as_str()]);
        let spike = h.commits.iter().find(|c| c.subject == "try it").expect("the spike");
        assert_eq!((spike.author.as_str(), spike.files.as_slice()), ("Mina", &["app/한글.py".to_string()][..]));
        assert!(h.branches.iter().any(|(n, sha)| n == "spike" && *sha == spike.sha) && h.branches.iter().any(|(n, _)| n == "feature/ENG-7-export"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_record_can_leave_a_repository_without_touching_other_work() {
        let dir = std::env::temp_dir().join(format!("tl-git-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("threadline")).expect("dir");
        std::fs::write(dir.join("threadline/map.json"), "{}\n").expect("write");
        std::fs::write(dir.join("app.txt"), "one\n").expect("write");
        init_repo(&dir, "init").expect("init");
        git(&dir, &["remote", "add", "origin", "git@github.com:acme/api.git"]).expect("remote");
        let vcs = GitCli;
        assert_eq!(vcs.remote_url(&dir).as_deref(), Some("git@github.com:acme/api.git"));
        std::fs::write(dir.join("threadline/docs.json"), "{}\n").expect("write");
        assert_eq!(vcs.tracked(&dir, "threadline"), ["threadline/map.json"], "only committed files count");
        std::fs::write(dir.join("threadline/map.json"), "{\"areas\":[]}\n").expect("write");
        vcs.track(&dir, "threadline/docs.json").expect("tracks");
        assert_eq!(vcs.tracked(&dir, "threadline"), ["threadline/map.json"], "a file only marked to be added isn't committed");
        vcs.restore_dir(&dir, "threadline").expect("restores");
        assert_eq!(std::fs::read_to_string(dir.join("threadline/map.json")).expect("read"), "{}\n");
        assert!(git(&dir, &["status", "--porcelain"]).expect("status").contains("?? threadline/docs.json"), "uncommitted files stay, unmarked");
        std::fs::write(dir.join("app.txt"), "two\n").expect("write");
        git(&dir, &["add", "app.txt"]).expect("stage");
        assert!(vcs.remove_committed(&dir, &["threadline/map.json".to_string()], "Remove the record").expect("commits"));
        assert!(!dir.join("threadline/map.json").exists());
        assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).expect("show"), "threadline/map.json");
        assert!(git(&dir, &["status", "--porcelain"]).expect("status").contains("M  app.txt"), "staged work stays staged");
        vcs.ignore_locally(&dir, "/threadline/").expect("ignores");
        assert!(git(&dir, &["status", "--porcelain"]).expect("status").lines().all(|l| !l.contains("threadline/")));
        vcs.unignore_locally(&dir, "/threadline/").expect("takes it back");
        assert!(git(&dir, &["status", "--porcelain"]).expect("status").contains("threadline/"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn commits_only_the_named_tracked_paths() {
        let dir = std::env::temp_dir().join(format!("tl-git-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("threadline")).expect("dir");
        std::fs::write(dir.join("threadline/map.json"), "{}\n").expect("write");
        std::fs::write(dir.join("app.js"), "1\n").expect("write");
        start_repo(&dir).expect("starts");
        let vcs = GitCli;
        assert!(!vcs.commit_paths(&dir, &["threadline/map.json"], "Update the map").expect("runs"), "nothing changed");
        std::fs::write(dir.join("threadline/map.json"), "{\"areas\":[]}\n").expect("write");
        std::fs::write(dir.join("app.js"), "2\n").expect("write");
        git(&dir, &["add", "app.js"]).expect("stage");
        assert!(vcs.commit_paths(&dir, &["threadline/map.json", "threadline/map-changelog.md"], "Update the map").expect("runs"));
        assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).expect("log"), "Update the map");
        assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).expect("show"), "threadline/map.json");
        assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]).expect("staged"), "app.js", "the person's staged work stays staged");
        std::fs::write(dir.join("threadline/flows.json"), "{}\n").expect("write");
        vcs.track(&dir, "threadline/flows.json").expect("tracks");
        assert!(vcs.commit_paths(&dir, &["threadline/flows.json"], "Draft the map").expect("runs"), "a newly tracked file commits");
        assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).expect("show"), "threadline/flows.json");
        assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]).expect("staged"), "app.js");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn origin_is_added_and_the_branch_pushed() {
        let dir = std::env::temp_dir().join(format!("tl-git-origin-{}", std::process::id()));
        let bare = std::env::temp_dir().join(format!("tl-git-origin-bare-{}.git", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("a.txt"), "a\n").expect("write");
        start_repo(&dir).expect("starts");
        git(&std::env::temp_dir(), &["init", "--quiet", "--bare", &bare.to_string_lossy()]).expect("bare");
        let vcs = GitCli;
        assert!(vcs.add_origin(&dir, "--upload-pack=x").is_err());
        vcs.add_origin(&dir, &bare.to_string_lossy()).expect("adds");
        assert!(vcs.has_remote(&dir));
        assert_eq!(git(&bare, &["rev-parse", "main"]).expect("pushed"), git(&dir, &["rev-parse", "HEAD"]).expect("head"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn a_detached_checkout_is_named_by_its_short_commit() {
        let dir = std::env::temp_dir().join(format!("tl-git-head-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("a.txt"), "a\n").expect("write");
        start_repo(&dir).expect("starts");
        assert_eq!(head_label(&dir).as_deref(), Some("main"));
        assert!(!has_history(&dir));
        std::fs::write(dir.join("a.txt"), "b\n").expect("write");
        git(&dir, &["-c", "user.name=T", "-c", "user.email=t@localhost", "commit", "-qam", "Second"]).expect("commit");
        assert!(has_history(&dir));
        git(&dir, &["checkout", "-q", "--detach"]).expect("detach");
        let short = git(&dir, &["rev-parse", "--short", "HEAD"]).expect("short");
        assert_eq!(head_label(&dir), Some(short));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_folder_becomes_a_repository_with_one_commit() {
        let dir = std::env::temp_dir().join(format!("tl-git-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("notes")).expect("dir");
        std::fs::write(dir.join("notes/a.md"), "hi\n").expect("write");
        start_repo(&dir).expect("starts");
        assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]).expect("count"), "1");
        assert_eq!(git(&dir, &["ls-files"]).expect("files"), "notes/a.md");
        start_repo(&dir).expect("a repository with commits is left alone");
        assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]).expect("count"), "1");
        assert!(start_repo(&dir.join("notes")).is_err(), "a folder inside a repository isn't made into another one");
        let _ = std::fs::remove_dir_all(&dir);
    }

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
        let at_once: Vec<(String, SnapshotChangeKind)> = GitCli.snapshot_changes(&dir, &snap).expect("changes").into_iter().map(|c| (c.path, c.kind)).collect();
        assert_eq!(at_once, [], "nothing changed since the snapshot was taken");

        write("a.txt", "three\n");
        write("new.txt", "made later\n");
        write("ignored.log", "left alone\n");
        std::fs::remove_file(dir.join("b.txt")).expect("rm");
        let mut changes = GitCli.snapshot_changes(&dir, &snap).expect("changes");
        changes.sort_by(|x, y| x.path.cmp(&y.path));
        let kinds: Vec<(&str, SnapshotChangeKind)> = changes.iter().map(|c| (c.path.as_str(), c.kind)).collect();
        assert_eq!(kinds, vec![("a.txt", SnapshotChangeKind::Changed), ("b.txt", SnapshotChangeKind::Deleted), ("new.txt", SnapshotChangeKind::Added)]);

        GitCli.restore_snapshot_paths(&dir, &snap, &["a.txt".into()]).expect("restore selected file");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).expect("restored"), "two\n");
        assert!(!dir.join("b.txt").exists());
        assert!(dir.join("new.txt").exists());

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
    fn lists_commits_since_a_point_with_their_files() {
        let dir = scratch("log");
        init_repo_with(&dir, "a.txt", "one\n");
        let start = GitCli.head(&dir).expect("head");
        assert!(GitCli.commits_since(&dir, &start).expect("log").is_empty());
        commit(&dir, "b.txt", "two\n", "FEAT-2: Add b");
        commit(&dir, "a.txt", "three\n", "Change a");
        let log = GitCli.commits_since(&dir, &start).expect("log");
        assert_eq!(log.iter().map(|c| (c.subject.as_str(), c.files.clone())).collect::<Vec<_>>(), vec![("FEAT-2: Add b", vec!["b.txt".to_string()]), ("Change a", vec!["a.txt".to_string()])]);
        assert!(log.iter().all(|c| c.id.len() >= 7));
        git(&dir, &["checkout", "-q", "-b", "other", &start]).expect("branch");
        commit(&dir, "c.txt", "four\n", "Elsewhere");
        let tip = GitCli.head(&dir).expect("head");
        git(&dir, &["checkout", "-q", "main"]).expect("back");
        assert!(GitCli.commits_since(&dir, &tip).is_err(), "a commit on another branch isn't a point to follow from");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_checkout_behind_its_remote_moves_up_fast_forward_or_detached() {
        let root = scratch("behind");
        let origin = root.join("origin");
        std::fs::create_dir_all(&origin).expect("dir");
        init_repo_with(&origin, "a.txt", "one\n");
        let clone = root.join("clone");
        git(&root, &["clone", "--quiet", origin.to_str().expect("path"), "clone"]).expect("clone");
        assert_eq!(GitCli.upstream(&clone).as_deref(), Some("origin/main"));
        commit(&origin, "b.txt", "two\n", "Two");
        commit(&origin, "c.txt", "three\n", "Three");
        GitCli.fetch_quick(&clone, Some("main")).expect("fetch");
        assert_eq!(GitCli.behind(&clone, "origin/main").expect("behind"), 2);
        GitCli.update_to(&clone, "origin/main", false).expect("fast-forward");
        assert_eq!(GitCli.behind(&clone, "origin/main").expect("behind"), 0);
        assert_eq!(current_branch(&clone).expect("branch"), "main");

        git(&clone, &["checkout", "--quiet", "--detach", "HEAD~2"]).expect("detach");
        assert_eq!(current_branch(&clone).expect("branch"), "HEAD");
        GitCli.update_to(&clone, "origin/main", true).expect("detached checkout");
        assert_eq!(GitCli.behind(&clone, "origin/main").expect("behind"), 0);
        assert_eq!(current_branch(&clone).expect("branch"), "HEAD", "it stays detached");
        let _ = std::fs::remove_dir_all(&root);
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
    fn a_partial_checkout_has_only_the_picked_folders_and_can_grow_back() {
        let root = scratch("partial");
        let repo = root.join("repo");
        for f in ["apps/web/page.tsx", "apps/api/main.py", "docs/guide.md", "README.md"] {
            std::fs::create_dir_all(repo.join(f).parent().expect("parent")).expect("dir");
            std::fs::write(repo.join(f), "x\n").expect("write");
        }
        init_repo(&repo, "init").expect("init");
        let vcs = GitCli;
        let layout = vcs.layout(&repo).expect("layout");
        assert_eq!(layout.files, 4);
        assert!(layout.folders.iter().any(|f| f.path == "apps/web" && f.files == 1));
        let main = vcs.head(&repo).expect("head");
        let tree = root.join("tree");
        vcs.create_partial_worktree(&repo, &tree, "thread/feat-1", &main, &["apps/web".into()]).expect("partial");
        assert!(tree.join("apps/web/page.tsx").is_file() && tree.join("README.md").is_file());
        assert!(!tree.join("apps/api").exists() && !tree.join("docs").exists());
        assert!(!vcs.has_uncommitted(&tree).expect("status"), "the folders left out don't read as deleted");
        assert!(repo.join("docs/guide.md").is_file(), "the main checkout keeps everything");
        vcs.set_partial(&tree, &[]).expect("everything");
        assert!(tree.join("docs/guide.md").is_file());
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

