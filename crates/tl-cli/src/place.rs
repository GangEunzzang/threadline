use std::path::{Path, PathBuf};
use std::process::Command;
use tl_core::FeatureId;

/// `FEAT-3`, `feat-3` or `3`.
pub fn feature_id(raw: &str) -> Option<FeatureId> {
    let raw = raw.trim();
    let n = raw.get(..5).filter(|p| p.eq_ignore_ascii_case("feat-")).map(|_| &raw[5..]).unwrap_or(raw);
    n.parse::<u32>().ok().filter(|n| *n > 0).map(FeatureId::from_number)
}

/// The feature folder a path is in, from `.threadline/worktrees/FEAT-n`.
pub fn feature_of_path(path: &Path) -> Option<FeatureId> {
    let parts: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    parts.windows(3).find(|w| w[0] == ".threadline" && w[1] == "worktrees").and_then(|w| feature_id(&w[2]))
}

/// The main repository for the current folder, also from inside a feature folder.
pub fn repo(flag: Option<&str>) -> Result<String, String> {
    if let Some(r) = flag.map(str::to_string).or_else(|| std::env::var("THREADLINE_REPO").ok()).filter(|r| !r.is_empty()) {
        return Ok(absolute(Path::new(&r)).to_string_lossy().into_owned());
    }
    let out = Command::new("git").args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).output().map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err("Not inside a git repository. Run this from your repository, or pass --repo <path>.".into());
    }
    let common = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let root = if common.file_name().is_some_and(|n| n == ".git") { common.parent().map(Path::to_path_buf) } else { None };
    match root {
        Some(r) => Ok(r.to_string_lossy().into_owned()),
        None => {
            let out = Command::new("git").args(["rev-parse", "--show-toplevel"]).output().map_err(|e| format!("git: {e}"))?;
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        }
    }
}

/// The branch checked out in the current folder; none when it isn't on one.
pub fn branch() -> Option<String> {
    let out = Command::new("git").args(["rev-parse", "--abbrev-ref", "HEAD"]).output().ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !name.is_empty() && name != "HEAD").then_some(name)
}

fn absolute(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The named feature, else this run's feature, else the feature folder we are in.
pub fn feature(raw: Option<&str>) -> Result<FeatureId, String> {
    if let Some(raw) = raw {
        return feature_id(raw).ok_or_else(|| format!("{raw} isn't a feature. Use an id like FEAT-3."));
    }
    std::env::var("THREADLINE_FEATURE")
        .ok()
        .and_then(|f| feature_id(&f))
        .or_else(|| std::env::current_dir().ok().and_then(|d| feature_of_path(&d)))
        .ok_or_else(|| "Name a feature, like FEAT-3.".to_string())
}

/// `claude` and `codex` as the daemon names them.
pub fn agent(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude-code" | "claude_code" => Ok("claude_code".into()),
        "codex" => Ok("codex".into()),
        other => Err(format!("Unknown agent {other}. Use claude or codex.")),
    }
}

/// The feature folder's changes against `base` as one patch, new files included.
pub fn diff(folder: &str, base: &str) -> Result<String, String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let out = Command::new("git").arg("-C").arg(folder).args(args).output().map_err(|e| format!("git: {e}"))?;
        // `git diff --no-index` exits 1 when the files differ.
        if !out.status.success() && out.status.code() != Some(1) {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let mut patch = git(&["diff", "--binary", base])?;
    for file in git(&["ls-files", "--others", "--exclude-standard"])?.lines().filter(|l| !l.is_empty()) {
        patch.push_str(&git(&["diff", "--binary", "--no-index", "--", "/dev/null", file])?);
    }
    Ok(patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_feature_ids_and_folders() {
        assert_eq!(feature_id("FEAT-3"), Some(FeatureId::from_number(3)));
        assert_eq!(feature_id("feat-12"), Some(FeatureId::from_number(12)));
        assert_eq!(feature_id("7"), Some(FeatureId::from_number(7)));
        assert_eq!(feature_id("FEAT-x"), None);
        assert_eq!(feature_id("0"), None);
        assert_eq!(feature_of_path(Path::new("/r/.threadline/worktrees/FEAT-4/src")), Some(FeatureId::from_number(4)));
        assert_eq!(feature_of_path(Path::new("/r/src")), None);
        assert_eq!(agent("Claude").as_deref(), Ok("claude_code"));
        assert!(agent("gemini").is_err());
    }
}
