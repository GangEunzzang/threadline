use std::fs;
use std::path::{Path, PathBuf};
use tl_core::ports::{PortError, PortResult, ReleaseStore};
use tl_core::release::Release;

/// Releases as `.threadline/releases/<id>/release.json`, which Threadline keeps out of git.
pub struct LocalReleases;

const RECORD: &str = "release.json";

fn root(repo: &Path) -> PathBuf {
    repo.join(".threadline").join("releases")
}

impl ReleaseStore for LocalReleases {
    fn list(&self, repo: &Path) -> Vec<Release> {
        let Ok(entries) = fs::read_dir(root(repo)) else { return Vec::new() };
        let mut releases: Vec<Release> = entries
            .flatten()
            .filter_map(|e| fs::read_to_string(e.path().join(RECORD)).ok())
            .filter_map(|text| serde_json::from_str::<Release>(&text).ok())
            .collect();
        releases.sort_by_key(|r| std::cmp::Reverse(r.id));
        releases
    }

    fn save(&self, repo: &Path, release: &Release) -> PortResult<()> {
        let dir = root(repo).join(release.id.to_string());
        fs::create_dir_all(&dir).map_err(|e| PortError(e.to_string()))?;
        let json = serde_json::to_string_pretty(release).map_err(|e| PortError(e.to_string()))?;
        let tmp = dir.join(format!("{RECORD}.tmp"));
        fs::write(&tmp, json).map_err(|e| PortError(e.to_string()))?;
        fs::rename(&tmp, dir.join(RECORD)).map_err(|e| PortError(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_releases_newest_first() {
        let repo = std::env::temp_dir().join(format!("tl-releases-{}", std::process::id()));
        let _ = fs::remove_dir_all(&repo);
        assert!(LocalReleases.list(&repo).is_empty());
        for id in [2, 10, 1] {
            LocalReleases.save(&repo, &Release { id, note: format!("n{id}"), ..Release::default() }).expect("save");
        }
        LocalReleases.save(&repo, &Release { id: 2, note: "edited".into(), ..Release::default() }).expect("save");
        let list = LocalReleases.list(&repo);
        assert_eq!(list.iter().map(|r| r.id).collect::<Vec<_>>(), vec![10, 2, 1]);
        assert_eq!(list[1].note, "edited");
        let _ = fs::remove_dir_all(&repo);
    }
}
