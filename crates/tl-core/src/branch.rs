use serde::{Deserialize, Serialize};

/// Branches a new feature can start from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BranchList {
    /// What a new feature starts from when nothing is picked: `origin/main`, or the checked-out branch without a remote.
    pub default: String,
    pub local: Vec<String>,
    /// Remote branches as `origin/<name>`.
    pub remote: Vec<String>,
}

/// How far a feature's branch is behind the branch it started from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BranchStatus {
    pub from: String,
    pub behind: u32,
    /// False when the remote couldn't be reached, so the count is from the last fetch.
    pub fetched: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BranchUpdate {
    pub feature: crate::feature::FeatureView,
    /// Files that conflicted; the merge was undone and nothing changed.
    pub conflicts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MergeIn {
    Merged,
    Conflicts(Vec<String>),
}

/// `origin/main` → `main`; a local name stays as it is.
pub fn short_name(git_ref: &str) -> &str {
    git_ref.strip_prefix("origin/").unwrap_or(git_ref)
}

/// A commit SHA (7 to 40 hex digits) rather than a branch name.
pub fn is_commit(git_ref: &str) -> bool {
    (7..=40).contains(&git_ref.len()) && git_ref.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The message that hands a merge with conflicts to the agent.
pub fn conflicts_prompt(from: &str, files: &[String]) -> String {
    let list = files.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
    format!(
        "Bring the latest `{from}` into this branch: run `git merge {from}`, resolve the conflicts, and commit the merge. \
         Keep what both sides meant; when they can't both stay, keep this feature's behaviour and tell me what you dropped.\n\n\
         These files conflicted:\n{list}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_conflict_message() {
        assert_eq!(short_name("origin/main"), "main");
        assert_eq!(short_name("feature/x"), "feature/x");
        assert!(is_commit("8c1f7e6") && is_commit("8c1f7e64261c65b62b1bce6be41e6fb7231353bb"));
        assert!(!is_commit("main") && !is_commit("abc123") && !is_commit("origin/8c1f7e6"));
        let text = conflicts_prompt("origin/main", &["src/a.rs".into(), "README.md".into()]);
        assert!(text.contains("git merge origin/main") && text.contains("- src/a.rs\n- README.md"));
    }
}
