use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use tl_core::ports::{PortError, PortResult, Records};
use tl_core::record::{gh_accounts, RecordMode, DIR};

const MARKER: &str = "record.json";

/// Records in the repository, or under `records/` in the app data for repositories that keep theirs on this Mac.
pub struct LocalRecords {
    dir: PathBuf,
    modes: Mutex<HashMap<PathBuf, RecordMode>>,
}

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(format!("record: {e}"))
}

/// A folder name for a repository's data on this Mac: its name, then a stable hash of its path.
pub(crate) fn repo_folder(repo: &Path) -> String {
    tl_core::record::repo_folder(repo)
}

fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The repository a checkout belongs to: itself, or for a feature folder (a linked worktree) the one it was made from.
pub fn main_checkout(checkout: &Path) -> PathBuf {
    let own = || checkout.to_path_buf();
    let Ok(text) = fs::read_to_string(checkout.join(".git")) else { return own() };
    let Some(git_dir) = text.lines().find_map(|l| l.strip_prefix("gitdir:")).map(str::trim) else { return own() };
    let git_dir = if Path::new(git_dir).is_absolute() { PathBuf::from(git_dir) } else { checkout.join(git_dir) };
    let Ok(common) = fs::read_to_string(git_dir.join("commondir")) else { return own() };
    let common = lexical(&git_dir.join(common.trim()));
    match (common.file_name(), common.parent()) {
        (Some(name), Some(parent)) if name == ".git" => parent.to_path_buf(),
        _ => own(),
    }
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            walk(base, &path, out);
        } else if let Ok(rel) = path.strip_prefix(base) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

impl LocalRecords {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("records"), modes: Mutex::default() }
    }

    fn base(&self, repo: &Path, place: RecordMode) -> PathBuf {
        match place {
            RecordMode::Repo => repo.to_path_buf(),
            RecordMode::Private => self.private_root(repo),
        }
    }

    fn read_mode(&self, repo: &Path) -> RecordMode {
        let marker = self.private_root(repo).join(MARKER);
        fs::read_to_string(marker)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| serde_json::from_value(v.get("mode")?.clone()).ok())
            .unwrap_or_default()
    }

    fn write_marker(&self, repo: &Path, mode: RecordMode) -> PortResult<()> {
        let root = self.private_root(repo);
        fs::create_dir_all(&root).map_err(err)?;
        let text = serde_json::to_string_pretty(&serde_json::json!({ "repo": repo.to_string_lossy(), "mode": mode })).map_err(err)?;
        fs::write(root.join(MARKER), format!("{text}\n")).map_err(err)
    }
}

impl Records for LocalRecords {
    fn mode(&self, repo: &Path) -> RecordMode {
        let main = main_checkout(repo);
        if let Some(mode) = self.modes.lock().ok().and_then(|m| m.get(&main).copied()) {
            return mode;
        }
        let mode = self.read_mode(&main);
        if let Ok(mut modes) = self.modes.lock() {
            modes.insert(main, mode);
        }
        mode
    }

    fn path(&self, checkout: &Path, rel: &str) -> PathBuf {
        let main = main_checkout(checkout);
        match self.mode(&main) {
            RecordMode::Private => self.private_root(&main).join(rel),
            RecordMode::Repo => checkout.join(rel),
        }
    }

    fn private_root(&self, repo: &Path) -> PathBuf {
        self.dir.join(repo_folder(repo))
    }

    fn read_text(&self, checkout: &Path, rel: &str) -> Option<String> {
        fs::read_to_string(self.path(checkout, rel)).ok()
    }

    fn write_text(&self, checkout: &Path, rel: &str, text: &str) -> PortResult<()> {
        let path = self.path(checkout, rel);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        fs::write(&path, text).map_err(err)
    }

    fn set_mode(&self, repo: &Path, mode: RecordMode) -> PortResult<()> {
        if mode == RecordMode::Private || self.private_root(repo).is_dir() {
            self.write_marker(repo, mode)?;
        }
        if let Ok(mut modes) = self.modes.lock() {
            modes.insert(repo.to_path_buf(), mode);
        }
        Ok(())
    }

    fn files(&self, repo: &Path, place: RecordMode) -> Vec<String> {
        let base = self.base(repo, place);
        let mut out = Vec::new();
        walk(&base, &base.join(DIR), &mut out);
        out.sort();
        out
    }

    fn copy(&self, repo: &Path, from: RecordMode) -> PortResult<Vec<String>> {
        let to = match from {
            RecordMode::Repo => RecordMode::Private,
            RecordMode::Private => RecordMode::Repo,
        };
        let (src, dst) = (self.base(repo, from), self.base(repo, to));
        let aside = self.private_root(repo).join("replaced").join(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).to_string());
        let files = self.files(repo, from);
        for rel in &files {
            let (a, b) = (src.join(rel), dst.join(rel));
            let new = fs::read(&a).map_err(err)?;
            if let Ok(old) = fs::read(&b) {
                if old == new {
                    continue;
                }
                let keep = aside.join(rel);
                if let Some(dir) = keep.parent() {
                    fs::create_dir_all(dir).map_err(err)?;
                }
                fs::write(keep, old).map_err(err)?;
            }
            if let Some(dir) = b.parent() {
                fs::create_dir_all(dir).map_err(err)?;
            }
            fs::copy(&a, &b).map_err(err)?;
        }
        Ok(files)
    }

    fn remove(&self, repo: &Path, place: RecordMode, files: &[String]) -> PortResult<()> {
        let base = self.base(repo, place);
        let top = base.join(DIR);
        for rel in files.iter().filter(|f| tl_core::record::is_record_path(f) && !f.contains("..")) {
            let file = base.join(rel);
            match fs::remove_file(&file) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(err(e)),
            }
            let mut dir = file.parent();
            while let Some(d) = dir.filter(|d| d.starts_with(&top)) {
                if fs::remove_dir(d).is_err() {
                    break;
                }
                dir = d.parent();
            }
        }
        Ok(())
    }

    fn accounts(&self) -> Vec<String> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let dir = std::env::var_os("GH_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(|x| PathBuf::from(x).join("gh")))
            .or_else(|| home.map(|h| h.join(".config").join("gh")));
        dir.and_then(|d| fs::read_to_string(d.join("hosts.yml")).ok()).map(|t| gh_accounts(&t)).unwrap_or_default()
    }

    fn moved(&self, from: &Path, to: &Path) {
        let (old, new) = (self.private_root(from), self.private_root(to));
        if old == new || !old.is_dir() || new.exists() {
            return;
        }
        let mode = self.read_mode(from);
        if fs::rename(&old, &new).is_ok() {
            let _ = self.write_marker(to, mode);
        }
        if let Ok(mut modes) = self.modes.lock() {
            modes.remove(from);
            modes.remove(to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tl-records-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        d
    }

    #[test]
    fn a_private_record_lives_in_the_app_data_and_moves_both_ways() {
        let d = scratch("modes");
        let (repo, data) = (d.join("api"), d.join("data"));
        fs::create_dir_all(repo.join("threadline/specs")).expect("dir");
        fs::create_dir_all(repo.join(".git")).expect("dir");
        fs::write(repo.join("threadline/map.json"), "{}\n").expect("write");
        fs::write(repo.join("threadline/specs/FEAT-1.md"), "spec\n").expect("write");
        let records = LocalRecords::new(&data);
        assert_eq!(records.mode(&repo), RecordMode::Repo);
        assert_eq!(records.path(&repo, "threadline/map.json"), repo.join("threadline/map.json"));
        assert_eq!(records.files(&repo, RecordMode::Repo), ["threadline/map.json", "threadline/specs/FEAT-1.md"]);

        let copied = records.copy(&repo, RecordMode::Repo).expect("copies");
        records.set_mode(&repo, RecordMode::Private).expect("switches");
        records.remove(&repo, RecordMode::Repo, &copied).expect("clears the repository");
        assert!(!repo.join("threadline").exists(), "the emptied folder goes too");
        let home = records.private_root(&repo);
        assert!(home.starts_with(data.join("records")) && home.file_name().is_some_and(|n| n.to_string_lossy().starts_with("api-")));
        assert_eq!(records.path(&repo, "threadline/map.json"), home.join("threadline/map.json"));
        assert_eq!(fs::read_to_string(home.join("threadline/specs/FEAT-1.md")).expect("read"), "spec\n");
        assert_eq!(LocalRecords::new(&data).mode(&repo), RecordMode::Private, "the choice outlives the service");

        fs::write(home.join("threadline/map.json"), "{\"areas\":[]}\n").expect("write");
        fs::create_dir_all(repo.join("threadline")).expect("dir");
        fs::write(repo.join("threadline/map.json"), "theirs\n").expect("write");
        let back = records.copy(&repo, RecordMode::Private).expect("copies back");
        records.set_mode(&repo, RecordMode::Repo).expect("switches");
        records.remove(&repo, RecordMode::Private, &back).expect("clears this Mac's copy");
        assert_eq!(fs::read_to_string(repo.join("threadline/map.json")).expect("read"), "{\"areas\":[]}\n");
        let mut kept = Vec::new();
        walk(&home, &home.join("replaced"), &mut kept);
        assert_eq!(kept.len(), 1, "a file that different text replaced is saved aside: {kept:?}");
        assert_eq!(fs::read_to_string(home.join(&kept[0])).expect("read"), "theirs\n");
        assert_eq!(records.path(&repo, "threadline/map.json"), repo.join("threadline/map.json"));
        assert!(records.files(&repo, RecordMode::Private).is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_feature_folder_shares_its_repositorys_private_record() {
        let d = scratch("worktree");
        let (repo, data) = (d.join("api"), d.join("data"));
        let tree = repo.join(".threadline/worktrees/FEAT-1");
        fs::create_dir_all(repo.join(".git/worktrees/FEAT-1")).expect("dir");
        fs::create_dir_all(&tree).expect("dir");
        fs::write(tree.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/FEAT-1").display())).expect("write");
        fs::write(repo.join(".git/worktrees/FEAT-1/commondir"), "../..\n").expect("write");
        assert_eq!(main_checkout(&tree), repo);
        assert_eq!(main_checkout(&repo), repo);
        let records = LocalRecords::new(&data);
        assert_eq!(records.path(&tree, "threadline/specs/FEAT-1.md"), tree.join("threadline/specs/FEAT-1.md"));
        records.set_mode(&repo, RecordMode::Private).expect("switches");
        assert_eq!(records.mode(&tree), RecordMode::Private);
        assert_eq!(records.path(&tree, "threadline/specs/FEAT-1.md"), records.private_root(&repo).join("threadline/specs/FEAT-1.md"));

        let moved = d.join("api-moved");
        fs::rename(&repo, &moved).expect("moves");
        records.moved(&repo, &moved);
        assert_eq!(records.mode(&moved), RecordMode::Private);
        assert!(!records.private_root(&repo).exists());
        let _ = fs::remove_dir_all(&d);
    }
}
