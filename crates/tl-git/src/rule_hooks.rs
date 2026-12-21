//! Git hooks that run the repository's rule checks, merged into whatever hooks are already there, and what the checks look at.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use tl_core::rule_checks::{parse_diff, Added, CheckEvent, Changed, HookFile, HookManager, HooksState, HooksView, HOOKS, LOG};

const BEGIN: &str = "# >>> threadline rule checks >>>";
const END: &str = "# <<< threadline rule checks <<<";
const MADE: &str = "# Made by Threadline: turning its rule checks off removes this file.";
const CHAINED: &str = ".threadline-chained";
/// Untracked files bigger than this are left out of what the checks read.
const MAX_NEW_FILE: u64 = 512 * 1024;

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(["-c", "core.quotepath=off"]).args(args).env("GIT_OPTIONAL_LOCKS", "0").current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The lines Threadline adds to a hook.
pub fn block(hook: &str, cli: Option<&str>) -> String {
    let find = match cli {
        Some(c) => format!("tl={}; [ -x \"$tl\" ] || tl=\"$(command -v threadline 2>/dev/null)\"", quote(c)),
        None => "tl=\"$(command -v threadline 2>/dev/null)\"".to_string(),
    };
    format!("{BEGIN}\n{find}\nif [ -n \"$tl\" ]; then \"$tl\" check-rules --hook {hook} \"$@\" || exit $?; fi\n{END}\n")
}

#[derive(Debug, PartialEq)]
pub enum Merged {
    Text(String),
    /// The hook isn't a shell script: it moves aside and a new one runs the checks, then it.
    Chain,
}

fn shell(first: &str) -> bool {
    let Some(rest) = first.strip_prefix("#!") else { return true };
    let prog = rest.split_whitespace().map(|p| p.rsplit('/').next().unwrap_or(p)).find(|p| *p != "env" && !p.starts_with('-')).unwrap_or("");
    matches!(prog, "sh" | "bash" | "zsh" | "dash" | "ksh")
}

/// `existing` with Threadline's block in it: replaced where it was, else right after the first line.
pub fn merge(existing: Option<&str>, block: &str) -> Merged {
    let Some(text) = existing else { return Merged::Text(format!("#!/bin/sh\n{MADE}\n{block}")) };
    if let (Some(a), Some(b)) = (text.find(BEGIN), text.find(END)) {
        let end = b + END.len() + usize::from(text[b + END.len()..].starts_with('\n'));
        return Merged::Text(format!("{}{block}{}", &text[..a], &text[end..]));
    }
    let first = text.lines().next().unwrap_or("");
    if !shell(first) {
        return Merged::Chain;
    }
    if first.starts_with("#!") {
        let at = text.find('\n').map(|i| i + 1).unwrap_or(text.len());
        let head = if at == text.len() && !text.ends_with('\n') { format!("{text}\n") } else { text[..at].to_string() };
        Merged::Text(format!("{head}{block}{}", &text[at..]))
    } else {
        Merged::Text(format!("{block}{text}"))
    }
}

/// `text` without Threadline's block; None when nothing of the person's own is left and Threadline made the file.
pub fn strip(text: &str) -> Option<String> {
    let mut out = text.to_string();
    if let (Some(a), Some(b)) = (out.find(BEGIN), out.find(END)) {
        let end = b + END.len() + usize::from(out[b + END.len()..].starts_with('\n'));
        out.replace_range(a..end, "");
    }
    if out.contains(MADE) {
        out = out.replace(&format!("{MADE}\n"), "").replace(MADE, "");
        if out.lines().all(|l| l.trim().is_empty() || l.starts_with("#!")) {
            return None;
        }
    }
    Some(out)
}

fn abs(repo: &Path, p: &str) -> PathBuf {
    let p = Path::new(p.trim());
    if p.is_absolute() { p.to_path_buf() } else { repo.join(p) }
}

/// Where the hooks Threadline edits live, and which tool owns them.
pub fn hooks_dir(repo: &Path) -> (PathBuf, HookManager) {
    let custom = git(repo, &["config", "--get", "core.hooksPath"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(c) = custom {
        let dir = abs(repo, &c);
        let parts: Vec<String> = dir.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let n = parts.len();
        if n >= 2 && parts[n - 1] == "_" && parts[n - 2] == ".husky" {
            return (dir.parent().map(Path::to_path_buf).unwrap_or(dir), HookManager::Husky);
        }
        if parts.last().is_some_and(|p| p == ".husky") {
            return (dir, HookManager::Husky);
        }
        return (dir, HookManager::Custom);
    }
    let hooks = git(repo, &["rev-parse", "--git-path", "hooks"]).map(|s| abs(repo, &s)).unwrap_or_else(|| repo.join(".git/hooks"));
    let lefthook = ["lefthook.yml", "lefthook.yaml", ".lefthook.yml", ".lefthook.yaml"].iter().any(|f| repo.join(f).is_file());
    (hooks, if lefthook { HookManager::Lefthook } else { HookManager::Git })
}

fn shown(repo: &Path, p: &Path) -> String {
    p.strip_prefix(repo).map(|r| r.to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string_lossy().into_owned())
}

pub fn status(repo: &Path) -> HooksView {
    let (dir, manager) = hooks_dir(repo);
    let tracked: Vec<String> = git(repo, &["ls-files", "--", &shown(repo, &dir)]).map(|s| s.lines().map(String::from).collect()).unwrap_or_default();
    let files: Vec<HookFile> = HOOKS
        .iter()
        .map(|name| {
            let path = dir.join(name);
            let text = fs::read(&path).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
            let rel = shown(repo, &path);
            HookFile { name: name.to_string(), exists: text.is_some(), ours: text.as_deref().is_some_and(|t| t.contains(BEGIN)), chained: dir.join(format!("{name}{CHAINED}")).is_file(), tracked: tracked.contains(&rel), path: rel }
        })
        .collect();
    let ours = files.iter().filter(|f| f.ours).count();
    let state = match ours {
        0 if files.iter().any(|f| f.chained) => HooksState::Partial,
        0 => HooksState::Off,
        n if n == files.len() => HooksState::On,
        _ => HooksState::Partial,
    };
    HooksView { state, manager, dir: shown(repo, &dir), files }
}

fn write_exec(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut perm = fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    perm.set_mode(perm.mode() | 0o755);
    fs::set_permissions(path, perm).map_err(|e| format!("{}: {e}", path.display()))
}

/// Adds the checks to each hook, keeping what every hook already does.
pub fn install(repo: &Path, cli: Option<&str>) -> Result<HooksView, String> {
    let (dir, _) = hooks_dir(repo);
    for name in HOOKS {
        let path = dir.join(name);
        let block = block(name, cli);
        let existing = match fs::read(&path) {
            Ok(bytes) => Some(String::from_utf8(bytes).ok()),
            Err(_) => None,
        };
        let merged = match &existing {
            None => merge(None, &block),
            Some(None) => Merged::Chain,
            Some(Some(t)) => merge(Some(t), &block),
        };
        match merged {
            Merged::Text(t) => write_exec(&path, &t)?,
            Merged::Chain => {
                let aside = dir.join(format!("{name}{CHAINED}"));
                fs::rename(&path, &aside).map_err(|e| format!("{}: {e}", path.display()))?;
                write_exec(&path, &format!("#!/bin/sh\n{MADE}\n{block}exec \"$(dirname \"$0\")/{name}{CHAINED}\" \"$@\"\n"))?;
            }
        }
    }
    Ok(status(repo))
}

/// Takes the checks out of each hook and puts back any hook that was moved aside.
pub fn remove(repo: &Path) -> Result<HooksView, String> {
    let (dir, _) = hooks_dir(repo);
    for name in HOOKS {
        let path = dir.join(name);
        let aside = dir.join(format!("{name}{CHAINED}"));
        if aside.is_file() {
            fs::rename(&aside, &path).map_err(|e| format!("{}: {e}", aside.display()))?;
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        match strip(&text) {
            None => fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?,
            Some(t) if t != text => fs::write(&path, t).map_err(|e| format!("{}: {e}", path.display()))?,
            Some(_) => {}
        }
    }
    Ok(status(repo))
}

/// The branch checked out, None when detached.
pub fn branch(dir: &Path) -> Option<String> {
    git(dir, &["symbolic-ref", "--short", "-q", "HEAD"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

const DIFF: &[&str] = &["diff", "-U0", "--no-color", "--no-ext-diff", "--no-renames"];

/// What the next commit adds: the staged changes.
pub fn staged(dir: &Path) -> Vec<Changed> {
    let mut args = DIFF.to_vec();
    args.push("--cached");
    git(dir, &args).map(|d| parse_diff(&d)).unwrap_or_default()
}

/// Commits since `base` on this branch: what they change and their messages.
pub fn since(dir: &Path, base: &str) -> (Vec<Changed>, Vec<String>) {
    let range = format!("{base}...HEAD");
    let mut args = DIFF.to_vec();
    args.push(&range);
    let changes = git(dir, &args).map(|d| parse_diff(&d)).unwrap_or_default();
    let log_range = format!("{base}..HEAD");
    let messages = git(dir, &["log", "--format=%B%x00", &log_range]).map(|s| s.split('\0').map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect()).unwrap_or_default();
    (changes, messages)
}

/// Everything in the folder that differs from `base`, untracked files included: what a ship is about to commit.
pub fn working(dir: &Path, base: &str) -> Vec<Changed> {
    let mut args = DIFF.to_vec();
    args.push(base);
    let mut changes = git(dir, &args).map(|d| parse_diff(&d)).unwrap_or_default();
    for path in git(dir, &["ls-files", "--others", "--exclude-standard"]).unwrap_or_default().lines().filter(|l| !l.is_empty()) {
        let file = dir.join(path);
        if fs::metadata(&file).map(|m| m.len() > MAX_NEW_FILE).unwrap_or(true) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let added = text.lines().enumerate().map(|(i, t)| Added { line: i as u32 + 1, text: t.to_string() }).collect();
        changes.push(Changed { path: path.to_string(), added, new: true, deleted: false });
    }
    changes
}

/// Where a push starts from: the branch's upstream, else the remote's default branch.
pub fn push_base(dir: &Path) -> Option<String> {
    let up = git(dir, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    up.or_else(|| git(dir, &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
}

/// The repository's top folder, and the git folder shared by all its worktrees.
pub fn top(dir: &Path) -> Option<PathBuf> {
    git(dir, &["rev-parse", "--show-toplevel"]).map(|s| PathBuf::from(s.trim()))
}

pub fn common_dir(dir: &Path) -> Option<PathBuf> {
    git(dir, &["rev-parse", "--git-common-dir"]).map(|s| abs(dir, &s))
}

fn log_file(dir: &Path) -> Option<PathBuf> {
    common_dir(dir).map(|c| c.join(LOG))
}

pub fn log(dir: &Path, events: &[CheckEvent]) {
    use std::io::Write;
    let Some(file) = log_file(dir) else { return };
    if let Some(d) = file.parent() {
        let _ = fs::create_dir_all(d);
    }
    let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&file) else { return };
    for e in events {
        if let Ok(line) = serde_json::to_string(e) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Logged blocks and overrides, oldest first.
pub fn read_log(dir: &Path) -> Vec<CheckEvent> {
    let Some(text) = log_file(dir).and_then(|f| fs::read_to_string(f).ok()) else { return Vec::new() };
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-hooks-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        fs::create_dir_all(&dir).expect("dir");
        let run = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&dir).output().expect("git").status.success(), "git {args:?}");
        run(&["init", "-q", "-b", "main"]);
        run(&["config", "user.email", "e2e@threadline.invalid"]);
        run(&["config", "user.name", "Threadline"]);
        dir
    }

    fn hook(dir: &Path, name: &str) -> String {
        fs::read_to_string(hooks_dir(dir).0.join(name)).unwrap_or_default()
    }

    #[test]
    fn installs_into_empty_hooks_and_removes_without_a_trace() {
        let r = repo();
        let v = install(&r, Some("/opt/tl/threadline")).expect("install");
        assert_eq!(v.state, HooksState::On);
        assert_eq!(v.manager, HookManager::Git);
        let text = hook(&r, "pre-commit");
        assert!(text.starts_with("#!/bin/sh\n") && text.contains("check-rules --hook pre-commit") && text.contains("'/opt/tl/threadline'"), "{text}");
        assert!(fs::metadata(hooks_dir(&r).0.join("pre-commit")).expect("meta").permissions().mode() & 0o111 != 0);
        install(&r, Some("/opt/tl/threadline")).expect("again");
        assert_eq!(hook(&r, "pre-commit").matches(BEGIN).count(), 1, "installing twice keeps one block");
        let v = remove(&r).expect("remove");
        assert_eq!(v.state, HooksState::Off);
        assert!(!hooks_dir(&r).0.join("pre-commit").exists());
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn keeps_an_existing_shell_hook_and_puts_it_back() {
        let r = repo();
        let (dir, _) = hooks_dir(&r);
        fs::create_dir_all(&dir).expect("dir");
        let mine = "#!/usr/bin/env bash\nset -e\nmake lint\n";
        fs::write(dir.join("pre-commit"), mine).expect("write");
        install(&r, None).expect("install");
        let text = hook(&r, "pre-commit");
        assert!(text.starts_with("#!/usr/bin/env bash\n# >>> threadline") && text.ends_with("set -e\nmake lint\n"), "{text}");
        remove(&r).expect("remove");
        assert_eq!(hook(&r, "pre-commit"), mine);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn chains_a_hook_that_isnt_a_shell_script() {
        let r = repo();
        let (dir, _) = hooks_dir(&r);
        fs::create_dir_all(&dir).expect("dir");
        let node = "#!/usr/bin/env node\nprocess.exit(0)\n";
        fs::write(dir.join("commit-msg"), node).expect("write");
        let v = install(&r, None).expect("install");
        assert!(v.files.iter().any(|f| f.name == "commit-msg" && f.chained && f.ours));
        assert!(hook(&r, "commit-msg").contains("commit-msg.threadline-chained"));
        remove(&r).expect("remove");
        assert_eq!(hook(&r, "commit-msg"), node);
        assert!(!dir.join("commit-msg.threadline-chained").exists());
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn husky_hooks_go_in_the_scripts_husky_runs() {
        let r = repo();
        fs::create_dir_all(r.join(".husky/_")).expect("dir");
        fs::write(r.join(".husky/pre-commit"), "npx lint-staged\n").expect("write");
        assert!(Command::new("git").args(["config", "core.hooksPath", ".husky/_"]).current_dir(&r).status().expect("git").success());
        let v = install(&r, None).expect("install");
        assert_eq!((v.manager, v.dir.as_str()), (HookManager::Husky, ".husky"));
        let text = fs::read_to_string(r.join(".husky/pre-commit")).expect("read");
        assert!(text.starts_with(BEGIN) && text.ends_with("npx lint-staged\n"), "{text}");
        assert!(!r.join(".husky/_/pre-commit").exists(), "husky's own stubs stay untouched");
        remove(&r).expect("remove");
        assert_eq!(fs::read_to_string(r.join(".husky/pre-commit")).expect("read"), "npx lint-staged\n");
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn a_rewritten_hook_shows_as_partial() {
        let r = repo();
        install(&r, None).expect("install");
        fs::write(hooks_dir(&r).0.join("pre-push"), "#!/bin/sh\nlefthook run pre-push\n").expect("rewrite");
        assert_eq!(status(&r).state, HooksState::Partial);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn merge_replaces_its_own_block_in_place() {
        let old = block("pre-commit", Some("/old/threadline"));
        let text = format!("#!/bin/sh\necho before\n{old}echo after\n");
        let Merged::Text(out) = merge(Some(&text), &block("pre-commit", Some("/new/threadline"))) else { panic!("merged") };
        assert!(out.contains("/new/threadline") && !out.contains("/old/threadline") && out.ends_with("echo after\n") && out.contains("echo before\n# >>>"), "{out}");
        assert_eq!(strip(&out).as_deref(), Some("#!/bin/sh\necho before\necho after\n"));
    }

    #[test]
    fn reads_staged_changes_and_commits_since_a_base() {
        let r = repo();
        let run = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&r).output().expect("git").status.success());
        fs::write(r.join("a.py"), "x = 1\n").expect("write");
        run(&["add", "."]);
        run(&["commit", "-q", "-m", "first"]);
        run(&["checkout", "-q", "-b", "feat/x"]);
        fs::write(r.join("a.py"), "x = 1\n# why\ny = 2\n").expect("write");
        run(&["commit", "-q", "-am", "second\n\nCo-Authored-By: Claude <noreply@anthropic.com>"]);
        fs::write(r.join("b.ts"), "const a = 1;\n").expect("write");
        run(&["add", "b.ts"]);
        let s = staged(&r);
        assert_eq!((s.len(), s[0].path.as_str(), s[0].new), (1, "b.ts", true));
        let (changes, messages) = since(&r, "main");
        assert_eq!(changes[0].added.iter().map(|a| a.line).collect::<Vec<_>>(), [2, 3]);
        assert!(messages[0].contains("Co-Authored-By: Claude"));
        fs::write(r.join("c.md"), "# new\n").expect("write");
        let w = working(&r, "main");
        assert!(w.iter().any(|c| c.path == "c.md" && c.new) && w.iter().any(|c| c.path == "b.ts"));
        assert_eq!(branch(&r).as_deref(), Some("feat/x"));
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn the_log_lives_in_the_git_folder() {
        let r = repo();
        let e = CheckEvent { at_ms: 1, stage: tl_core::rule_checks::Stage::PreCommit, check: "main".into(), rule: "No commits on main".into(), file: "AGENTS.md".into(), reason: "x".into(), overridden: false, agent: true };
        log(&r, std::slice::from_ref(&e));
        assert_eq!(read_log(&r), [e]);
        assert!(r.join(".git").join(LOG).is_file());
        let _ = fs::remove_dir_all(&r);
    }
}
