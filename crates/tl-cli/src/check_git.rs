//! The git reads `check-rules` needs, run here so the command works without the background service.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tl_core::rule_checks::{parse_diff, CheckEvent, Changed, LOG};

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(["-c", "core.quotepath=off"]).args(args).env("GIT_OPTIONAL_LOCKS", "0").current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn trimmed(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

const DIFF: &[&str] = &["diff", "-U0", "--no-color", "--no-ext-diff", "--no-renames"];

pub fn top(dir: &Path) -> Option<PathBuf> {
    trimmed(git(dir, &["rev-parse", "--show-toplevel"])).map(PathBuf::from)
}

pub fn common_dir(dir: &Path) -> Option<PathBuf> {
    let p = PathBuf::from(trimmed(git(dir, &["rev-parse", "--git-common-dir"]))?);
    Some(if p.is_absolute() { p } else { dir.join(p) })
}

pub fn branch(dir: &Path) -> Option<String> {
    trimmed(git(dir, &["symbolic-ref", "--short", "-q", "HEAD"]))
}

pub fn staged(dir: &Path) -> Vec<Changed> {
    let mut args = DIFF.to_vec();
    args.push("--cached");
    git(dir, &args).map(|d| parse_diff(&d)).unwrap_or_default()
}

pub fn since(dir: &Path, base: &str) -> (Vec<Changed>, Vec<String>) {
    let range = format!("{base}...HEAD");
    let mut args = DIFF.to_vec();
    args.push(&range);
    let changes = git(dir, &args).map(|d| parse_diff(&d)).unwrap_or_default();
    let log_range = format!("{base}..HEAD");
    let messages = git(dir, &["log", "--format=%B%x00", &log_range]).map(|s| s.split('\0').map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect()).unwrap_or_default();
    (changes, messages)
}

pub fn push_base(dir: &Path) -> Option<String> {
    trimmed(git(dir, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"])).or_else(|| trimmed(git(dir, &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"])))
}

pub fn log(dir: &Path, events: &[CheckEvent]) {
    use std::io::Write;
    let Some(file) = common_dir(dir).map(|c| c.join(LOG)) else { return };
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
