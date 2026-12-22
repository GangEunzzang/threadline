//! Uncommitted work in a feature folder: what is staged, partial staging, hand-made commits.
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use tl_core::ports::{DiffOptions, PortError, PortResult};
use tl_core::{ChangeKind, FileChange, LineCount, WorkFile};

use crate::git;

/// Runs git and keeps stdout as it is; `ok_codes` lists the exit codes that aren't failures.
fn git_raw(cwd: &Path, args: &[&str], ok_codes: &[i32], input: Option<&str>) -> PortResult<String> {
    let mut child = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| PortError::new(format!("git: {e}")))?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes()).map_err(|e| PortError::new(format!("git: {e}")))?;
    }
    let out = child.wait_with_output().map_err(|e| PortError::new(format!("git: {e}")))?;
    let code = out.status.code().unwrap_or(-1);
    if !out.status.success() && !ok_codes.contains(&code) {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if msg.is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { msg };
        return Err(PortError::new(format!("git {}: {msg}", args.first().copied().unwrap_or_default())));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn untracked(dir: &Path) -> PortResult<Vec<String>> {
    let out = git_raw(dir, &["ls-files", "--others", "--exclude-standard", "-z"], &[], None)?;
    Ok(out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
}

fn is_untracked(dir: &Path, path: &str) -> bool {
    git_raw(dir, &["ls-files", "--others", "--exclude-standard", "-z", "--", path], &[], None).is_ok_and(|o| !o.is_empty())
}

/// Lines in a new file; binary files count as none, like `git diff --numstat`.
fn line_count(file: &Path) -> u32 {
    let Ok(bytes) = std::fs::read(file) else { return 0 };
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return 0;
    }
    let lines = bytes.iter().filter(|b| **b == b'\n').count();
    let tail = usize::from(bytes.last().is_some_and(|b| *b != b'\n'));
    u32::try_from(lines + tail).unwrap_or(u32::MAX)
}

fn numstat_z(out: &str) -> Vec<(String, LineCount)> {
    out.split('\0')
        .filter_map(|entry| {
            let mut parts = entry.splitn(3, '\t');
            let added = parts.next()?.parse().unwrap_or(0);
            let removed = parts.next()?.parse().unwrap_or(0);
            let path = parts.next()?.to_string();
            (!path.is_empty()).then_some((path, LineCount { added, removed }))
        })
        .collect()
}

fn kind_of(status: &str) -> ChangeKind {
    match status.chars().next() {
        Some('A') => ChangeKind::Added,
        Some('D') => ChangeKind::Deleted,
        _ => ChangeKind::Modified,
    }
}

fn name_status_z(out: &str) -> Vec<(String, ChangeKind)> {
    let mut parts = out.split('\0').filter(|p| !p.is_empty());
    let mut list = Vec::new();
    while let (Some(status), Some(path)) = (parts.next(), parts.next()) {
        list.push((path.to_string(), kind_of(status)));
    }
    list
}

pub(crate) fn changed_files(dir: &Path, base: &str) -> PortResult<Vec<FileChange>> {
    let out = git_raw(dir, &["diff", "--numstat", "--no-renames", "-z", base], &[], None)?;
    let mut files: Vec<FileChange> = numstat_z(&out).into_iter().map(|(path, n)| FileChange { path, added: n.added, removed: n.removed }).collect();
    for path in untracked(dir)? {
        let added = line_count(&dir.join(&path));
        files.push(FileChange { path, added, removed: 0 });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    Ok(files)
}

pub(crate) fn change_kinds(dir: &Path, base: &str) -> PortResult<Vec<(String, ChangeKind)>> {
    let out = git_raw(dir, &["diff", "--name-status", "--no-renames", "-z", base], &[], None)?;
    let mut list = name_status_z(&out);
    list.extend(untracked(dir)?.into_iter().map(|p| (p, ChangeKind::Added)));
    Ok(list)
}

fn context_arg(options: DiffOptions) -> Option<&'static str> {
    options.full.then_some("--unified=1000000")
}

fn untracked_diff(dir: &Path, path: &str, options: DiffOptions) -> PortResult<String> {
    let mut args = vec!["diff", "--no-index", "--no-color", "--no-ext-diff"];
    args.extend(context_arg(options));
    args.extend(["--", "/dev/null", path]);
    git_raw(dir, &args, &[1], None)
}

pub(crate) fn file_diff(dir: &Path, base: &str, path: &str, options: DiffOptions) -> PortResult<String> {
    if is_untracked(dir, path) {
        return untracked_diff(dir, path, options);
    }
    let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-renames"];
    if options.ignore_whitespace {
        args.push("-w");
    }
    args.extend(context_arg(options));
    args.extend([base, "--", path]);
    git_raw(dir, &args, &[], None)
}

pub(crate) fn status(dir: &Path) -> PortResult<Vec<WorkFile>> {
    let mut files: BTreeMap<String, WorkFile> = BTreeMap::new();
    let entry = |files: &mut BTreeMap<String, WorkFile>, path: &str, kind: ChangeKind| {
        files.entry(path.to_string()).or_insert_with(|| WorkFile { path: path.to_string(), kind, staged: None, unstaged: None });
    };
    for (path, kind) in name_status_z(&git_raw(dir, &["diff", "--cached", "--name-status", "--no-renames", "-z"], &[], None)?) {
        entry(&mut files, &path, kind);
    }
    for (path, n) in numstat_z(&git_raw(dir, &["diff", "--cached", "--numstat", "--no-renames", "-z"], &[], None)?) {
        entry(&mut files, &path, ChangeKind::Modified);
        if let Some(f) = files.get_mut(&path) {
            f.staged = Some(n);
        }
    }
    for (path, kind) in name_status_z(&git_raw(dir, &["diff", "--name-status", "--no-renames", "-z"], &[], None)?) {
        entry(&mut files, &path, kind);
    }
    for (path, n) in numstat_z(&git_raw(dir, &["diff", "--numstat", "--no-renames", "-z"], &[], None)?) {
        entry(&mut files, &path, ChangeKind::Modified);
        if let Some(f) = files.get_mut(&path) {
            f.unstaged = Some(n);
        }
    }
    for path in untracked(dir)? {
        let added = line_count(&dir.join(&path));
        files.insert(path.clone(), WorkFile { path, kind: ChangeKind::Added, staged: None, unstaged: Some(LineCount { added, removed: 0 }) });
    }
    Ok(files.into_values().collect())
}

pub(crate) fn work_diff(dir: &Path, path: &str, staged: bool) -> PortResult<String> {
    if staged {
        return git_raw(dir, &["diff", "--cached", "--no-color", "--no-ext-diff", "--no-renames", "--", path], &[], None);
    }
    if is_untracked(dir, path) {
        return untracked_diff(dir, path, DiffOptions::default());
    }
    git_raw(dir, &["diff", "--no-color", "--no-ext-diff", "--no-renames", "--", path], &[], None)
}

pub(crate) fn stage(dir: &Path, paths: &[String]) -> PortResult<()> {
    let mut args = vec!["add", "-A", "--"];
    args.extend(paths.iter().map(String::as_str));
    git(dir, &args).map(|_| ())
}

pub(crate) fn unstage(dir: &Path, paths: &[String]) -> PortResult<()> {
    let mut args = vec!["reset", "--quiet", "--"];
    args.extend(paths.iter().map(String::as_str));
    git_raw(dir, &args, &[], None).map(|_| ())
}

pub(crate) fn apply_to_index(dir: &Path, patch: &str, reverse: bool) -> PortResult<()> {
    let mut args = vec!["apply", "--cached", "--whitespace=nowarn"];
    if reverse {
        args.push("--reverse");
    }
    args.push("-");
    let patch = if patch.ends_with('\n') { patch.to_string() } else { format!("{patch}\n") };
    git_raw(dir, &args, &[], Some(&patch)).map(|_| ())
}

pub(crate) fn commit_staged(dir: &Path, message: &str, amend: bool) -> PortResult<String> {
    if !amend && git(dir, &["diff", "--cached", "--quiet"]).is_ok() {
        return Err(PortError::new(tl_core::t!("Nothing is staged to commit.", "커밋할 스테이징된 변경이 없어요.")));
    }
    let mut args = vec!["commit", "--quiet", "--file=-"];
    if amend {
        args.push("--amend");
    }
    git_raw(dir, &args, &[], Some(message))?;
    git(dir, &["rev-parse", "HEAD"])
}

/// Runs git with a scratch index and Threadline's name on new commits, so the real index stays as the person left it.
fn with_index(dir: &Path, index: &Path, args: &[&str]) -> PortResult<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_INDEX_FILE", index)
        .env("GIT_AUTHOR_NAME", "Threadline")
        .env("GIT_AUTHOR_EMAIL", "review@threadline.dev")
        .env("GIT_COMMITTER_NAME", "Threadline")
        .env("GIT_COMMITTER_EMAIL", "review@threadline.dev")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| PortError::new(format!("git: {e}")))?;
    if !out.status.success() {
        return Err(PortError::new(format!("git {}: {}", args.first().copied().unwrap_or_default(), String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Copies git's index and keeps its time. Git trusts what the index says of a file only when the file is older than the index;
/// a copy stamped now would look newer than an edit made just after the real one was written, and that edit would be missed.
pub(crate) fn copy_index(real: &Path, copy: &Path) -> std::io::Result<()> {
    let written = std::fs::metadata(real)?.modified()?;
    std::fs::copy(real, copy)?;
    std::fs::OpenOptions::new().write(true).open(copy)?.set_modified(written)
}

/// The folder as it is now, untracked files included, as a tree object.
fn tree_now(dir: &Path) -> PortResult<String> {
    // The clock alone repeats within a microsecond on macOS, and two folders are often read at once.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let index = std::env::temp_dir().join(format!("tl-index-{}-{n}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    let real = git(dir, &["rev-parse", "--path-format=absolute", "--git-path", "index"])?;
    let made = (|| {
        // Starting from a copy of the real index keeps git's file-stat cache, so unchanged files aren't read again.
        if copy_index(Path::new(&real), &index).is_err() {
            with_index(dir, &index, &["read-tree", "HEAD"])?;
        }
        with_index(dir, &index, &["add", "-A"])?;
        with_index(dir, &index, &["write-tree"])
    })();
    let _ = std::fs::remove_file(&index);
    made
}

pub(crate) fn snapshot(dir: &Path, reference: &str) -> PortResult<String> {
    let tree = tree_now(dir)?;
    let commit = with_index(dir, Path::new("/nonexistent-threadline-index"), &["commit-tree", &tree, "-p", "HEAD", "-m", "Threadline review point"])?;
    git(dir, &["update-ref", reference, &commit])?;
    Ok(commit)
}

pub(crate) fn changes_since(dir: &Path, point: &str) -> PortResult<Vec<FileChange>> {
    let tree = tree_now(dir)?;
    let out = git_raw(dir, &["diff", "--numstat", "--no-renames", "-z", point, &tree], &[], None)?;
    Ok(numstat_z(&out).into_iter().map(|(path, n)| FileChange { path, added: n.added, removed: n.removed }).collect())
}

pub(crate) fn diff_since(dir: &Path, point: &str, path: &str, options: DiffOptions) -> PortResult<String> {
    let tree = tree_now(dir)?;
    let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-renames"];
    if options.ignore_whitespace {
        args.push("-w");
    }
    args.extend(context_arg(options));
    args.extend([point, tree.as_str(), "--", path]);
    git_raw(dir, &args, &[], None)
}

const MAX_BYTES: u64 = 10 * 1024 * 1024;

pub(crate) fn file_bytes(dir: &Path, rev: Option<&str>, path: &str) -> PortResult<Option<Vec<u8>>> {
    let Some(rev) = rev else {
        let file = dir.join(path);
        return match std::fs::metadata(&file) {
            Ok(m) if m.len() > MAX_BYTES => Err(PortError::new(tl_core::t!("The file is too big to show.", "파일이 너무 커서 보여 줄 수 없어요."))),
            Ok(_) => std::fs::read(&file).map(Some).map_err(|e| PortError::new(e.to_string())),
            Err(_) => Ok(None),
        };
    };
    let spec = format!("{rev}:{path}");
    let size = Command::new("git").args(["cat-file", "-s", &spec]).current_dir(dir).output().map_err(|e| PortError::new(format!("git: {e}")))?;
    if !size.status.success() {
        return Ok(None);
    }
    if String::from_utf8_lossy(&size.stdout).trim().parse::<u64>().unwrap_or(0) > MAX_BYTES {
        return Err(PortError::new(tl_core::t!("The file is too big to show.", "파일이 너무 커서 보여 줄 수 없어요.")));
    }
    let out = Command::new("git").args(["cat-file", "blob", &spec]).current_dir(dir).output().map_err(|e| PortError::new(format!("git: {e}")))?;
    Ok(out.status.success().then_some(out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GitCli;
    use tl_core::ports::Vcs;

    fn repo(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-git-work-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        git(&dir, &["init", "--quiet", "-b", "main"]).expect("init");
        git(&dir, &["config", "user.name", "T"]).expect("name");
        git(&dir, &["config", "user.email", "t@t"]).expect("email");
        std::fs::write(dir.join("a.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n").expect("write");
        std::fs::write(dir.join("gone.txt"), "bye\n").expect("write");
        git(&dir, &["add", "-A"]).expect("add");
        git(&dir, &["commit", "--quiet", "-m", "first"]).expect("commit");
        dir
    }

    #[test]
    fn lists_changes_without_staging_them() {
        let dir = repo("list");
        let base = git(&dir, &["rev-parse", "HEAD"]).expect("head");
        std::fs::write(dir.join("a.txt"), "one\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\ntwelve\n").expect("write");
        std::fs::write(dir.join("new.txt"), "x\ny\n").expect("write");
        std::fs::remove_file(dir.join("gone.txt")).expect("rm");
        let vcs = GitCli;
        let files = vcs.changed_files(&dir, &base).expect("files");
        assert_eq!(files.iter().map(|f| (f.path.as_str(), f.added, f.removed)).collect::<Vec<_>>(), vec![("a.txt", 2, 2), ("gone.txt", 0, 1), ("new.txt", 2, 0)]);
        assert!(git(&dir, &["diff", "--cached", "--quiet"]).is_ok(), "listing leaves the index alone");
        let kinds = vcs.change_kinds(&dir, &base).expect("kinds");
        assert!(kinds.contains(&("new.txt".into(), ChangeKind::Added)) && kinds.contains(&("gone.txt".into(), ChangeKind::Deleted)));
        assert!(vcs.file_diff(&dir, &base, "new.txt").expect("diff").contains("+x"));
        let full = vcs.file_diff_with(&dir, &base, "a.txt", DiffOptions { full: true, ..DiffOptions::default() }).expect("diff");
        assert!(full.contains(" 6\n"), "the whole file is context");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stages_files_and_parts_then_commits_and_amends() {
        let dir = repo("stage");
        std::fs::write(dir.join("a.txt"), "one\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\ntwelve\n").expect("write");
        std::fs::write(dir.join("new.txt"), "x\n").expect("write");
        let vcs = GitCli;
        let status = vcs.work_status(&dir).expect("status");
        assert_eq!(status.len(), 2);
        assert!(status.iter().all(|f| f.staged.is_none()));

        let patch = vcs.work_diff(&dir, "a.txt", false).expect("diff");
        let first_hunk: String = {
            let mut out = String::new();
            let mut hunks = 0;
            for line in patch.lines() {
                if line.starts_with("@@") {
                    hunks += 1;
                }
                if hunks <= 1 {
                    out.push_str(line);
                    out.push('\n');
                }
            }
            out
        };
        assert!(patch.matches("@@ ").count() >= 2, "two separate parts");
        vcs.apply_to_index(&dir, &first_hunk, false).expect("stage part");
        let a = vcs.work_status(&dir).expect("status").into_iter().find(|f| f.path == "a.txt").expect("a");
        assert_eq!(a.staged, Some(LineCount { added: 1, removed: 1 }));
        assert_eq!(a.unstaged, Some(LineCount { added: 1, removed: 1 }));

        let staged = vcs.work_diff(&dir, "a.txt", true).expect("staged");
        vcs.apply_to_index(&dir, &staged, true).expect("unstage part");
        assert!(vcs.work_status(&dir).expect("status").iter().all(|f| f.staged.is_none()));

        vcs.stage(&dir, &["new.txt".into()]).expect("stage");
        let sha = vcs.commit_staged(&dir, "Add new\n\nBody", false).expect("commit");
        assert_eq!(vcs.subject(&dir, &sha).expect("subject"), "Add new");
        assert!(vcs.work_status(&dir).expect("status").iter().all(|f| f.path != "new.txt"));
        assert!(vcs.commit_staged(&dir, "again", false).is_err(), "nothing staged");

        vcs.stage(&dir, &["a.txt".into()]).expect("stage");
        let amended = vcs.commit_staged(&dir, "Add new and edit a", true).expect("amend");
        assert_ne!(amended, sha);
        assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]).expect("count"), "2", "amend replaces the commit");

        vcs.rename_branch(&dir, "main", "thread/feat-1-x").expect("rename");
        assert_eq!(vcs.current_branch(&dir).expect("branch"), "thread/feat-1-x");
        assert!(!vcs.branch_pushed(&dir, "thread/feat-1-x") && !vcs.on_remote(&dir, &amended));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn review_points_hold_the_folder_and_diffs_start_from_them() {
        let dir = repo("review");
        std::fs::write(dir.join("a.txt"), "one\n").expect("write");
        std::fs::write(dir.join("new.txt"), "first\n").expect("write");
        let vcs = GitCli;
        let point = vcs.review_snapshot(&dir, "refs/threadline/reviews/FEAT-1").expect("snapshot");
        assert!(git(&dir, &["diff", "--cached", "--quiet"]).is_ok(), "the index is untouched");
        assert_eq!(git(&dir, &["rev-parse", "refs/threadline/reviews/FEAT-1"]).expect("ref"), point);
        assert!(vcs.changes_since(&dir, &point).expect("files").is_empty(), "nothing changed since the point");
        std::fs::write(dir.join("new.txt"), "first\nsecond\n").expect("write");
        std::fs::write(dir.join("later.txt"), "x\n").expect("write");
        let files = vcs.changes_since(&dir, &point).expect("files");
        assert_eq!(files.iter().map(|f| (f.path.as_str(), f.added)).collect::<Vec<_>>(), vec![("later.txt", 1), ("new.txt", 1)]);
        assert!(vcs.diff_since(&dir, &point, "new.txt", DiffOptions::default()).expect("diff").contains("+second"));
        assert!(git(&dir, &["diff", "--cached", "--quiet"]).is_ok(), "still untouched");
        assert_eq!(vcs.file_bytes(&dir, Some(&point), "new.txt").expect("old"), Some(b"first\n".to_vec()));
        assert_eq!(vcs.file_bytes(&dir, None, "new.txt").expect("new"), Some(b"first\nsecond\n".to_vec()));
        assert_eq!(vcs.file_bytes(&dir, Some("HEAD"), "new.txt").expect("missing"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
