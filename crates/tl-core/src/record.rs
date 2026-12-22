use serde::{Deserialize, Serialize};

/// The folder a repository's record lives in: config, map, docs index, specs, design system, journeys.
pub const DIR: &str = "threadline";

/// Where a repository's record is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RecordMode {
    /// In the repository's `threadline/` folder, shared through git.
    #[default]
    Repo,
    /// In the app data on this Mac; nothing is written into the repository.
    Private,
}

/// What happens to record files the repository has committed when the record moves to this Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Committed {
    /// They stay in the repository as they were last committed; Threadline stops reading and writing them.
    Keep,
    /// They are deleted in a commit of their own.
    Remove,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RecordView {
    pub mode: RecordMode,
    /// Where the record is, or would be, on this Mac.
    pub private_dir: String,
    /// Record files in the repository folder right now.
    pub in_repo: u32,
    /// Of those, the ones git has committed.
    pub committed: Vec<String>,
    /// Record files kept on this Mac right now.
    pub on_mac: u32,
    /// Who the origin remote belongs to, when it has one.
    #[cfg_attr(feature = "ts", ts(optional))]
    pub owner: Option<String>,
    /// The remote belongs to someone other than the accounts signed in on this Mac.
    pub suggested: bool,
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// A folder name for a repository's data on this Mac: its name, then a stable hash of its path.
pub fn repo_folder(repo: &std::path::Path) -> String {
    let name: String = repo.file_name().map(|n| n.to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')).collect()).unwrap_or_default();
    let name = if name.is_empty() { "repo".to_string() } else { name };
    format!("{name}-{:016x}", fnv(&repo.to_string_lossy()))
}

pub fn is_record_path(rel: &str) -> bool {
    rel == DIR || rel.strip_prefix(DIR).is_some_and(|r| r.starts_with('/'))
}

/// `owner` in `git@github.com:owner/repo.git`, `https://host/owner/repo` and `ssh://git@host:22/owner/repo.git`.
pub fn remote_owner(url: &str) -> Option<String> {
    let url = url.trim();
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?.1,
        None => url.split_once(':')?.1,
    };
    let mut parts = path.trim_matches('/').split('/').filter(|p| !p.is_empty());
    let owner = parts.next()?;
    parts.next()?;
    Some(owner.to_string())
}

/// Whether to offer keeping the record on this Mac: the remote's owner is known and isn't one of `mine`.
pub fn belongs_to_others(owner: Option<&str>, mine: &[String]) -> bool {
    match owner {
        Some(owner) if !mine.is_empty() => !mine.iter().any(|m| m.eq_ignore_ascii_case(owner)),
        _ => false,
    }
}

/// Account names in the GitHub CLI's `hosts.yml`, old (`user:`) and new (`users:`) layouts alike.
pub fn gh_accounts(hosts_yml: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut users_at: Option<(usize, Option<usize>)> = None;
    for line in hosts_yml.lines() {
        let indent = line.len() - line.trim_start().len();
        let text = line.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if let Some((at, child)) = users_at {
            if indent > at {
                let child = child.unwrap_or(indent);
                users_at = Some((at, Some(child)));
                if indent == child && text.ends_with(':') {
                    out.push(text.trim_end_matches(':').trim_matches('"').to_string());
                }
                continue;
            }
            users_at = None;
        }
        if text == "users:" {
            users_at = Some((indent, None));
        } else if let Some(name) = text.strip_prefix("user:") {
            out.push(name.trim().trim_matches('"').to_string());
        }
    }
    out.retain(|n| !n.is_empty());
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_name_their_owner() {
        assert_eq!(remote_owner("git@github.com:acme/api.git").as_deref(), Some("acme"));
        assert_eq!(remote_owner("https://github.com/acme/api").as_deref(), Some("acme"));
        assert_eq!(remote_owner("ssh://git@git.example.com:2222/team/sub/api.git").as_deref(), Some("team"));
        assert_eq!(remote_owner("/Users/me/code/api"), None);
        assert_eq!(remote_owner("https://example.com/api.git"), None);
    }

    #[test]
    fn a_remote_of_someone_else_suggests_keeping_the_record_here() {
        let mine = vec!["Mina".to_string()];
        assert!(belongs_to_others(Some("acme"), &mine));
        assert!(!belongs_to_others(Some("mina"), &mine));
        assert!(!belongs_to_others(None, &mine));
        assert!(!belongs_to_others(Some("acme"), &[]), "with no account known there is nothing to compare with");
    }

    #[test]
    fn reads_both_layouts_of_the_github_cli_hosts_file() {
        let new = "github.com:\n    git_protocol: https\n    users:\n        mina:\n        mina-work:\n            oauth_token: x\n    user: mina\n";
        assert_eq!(gh_accounts(new), ["mina", "mina-work"]);
        assert_eq!(gh_accounts("github.com:\n  user: \"solo\"\n  oauth_token: y\n"), ["solo"]);
        assert!(gh_accounts("").is_empty());
    }

    #[test]
    fn only_the_threadline_folder_is_the_record() {
        assert!(is_record_path("threadline/map.json") && is_record_path("threadline"));
        assert!(!is_record_path("threadline-notes/a.md") && !is_record_path(".threadline/runs/1") && !is_record_path("src/threadline/x.ts"));
    }
}
