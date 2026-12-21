use crate::records::repo_folder;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tl_core::capture::{Backfill, CaptureSettings, OutsideSession, Stored};
use tl_core::ports::{CaptureStore, PortError, PortResult};
use tl_core::FeatureId;

const SETTINGS: &str = "settings.json";
const BACKFILL: &str = "backfill.json";
const ADOPTED: &str = "adopted.json";
const SESSIONS: &str = "sessions";
/// Repositories that are collected, for the agents' hook to check without asking the background service.
pub const REPOS: &str = "repos.json";
/// Hook calls made while the background service wasn't running.
pub const SPOOL: &str = "spool.jsonl";

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(format!("capture: {e}"))
}

#[derive(Default)]
struct Cache {
    sessions: HashMap<PathBuf, Arc<Vec<OutsideSession>>>,
    backfill: HashMap<PathBuf, Option<Arc<Backfill>>>,
}

/// Collected work as plain JSON files under `capture/` in the app data.
pub struct LocalCapture {
    dir: PathBuf,
    cache: Mutex<Cache>,
}

fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(file).ok()?).ok()
}

fn write<T: serde::Serialize>(file: &Path, value: &T) -> PortResult<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(err)?;
    }
    let tmp = file.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, serde_json::to_string(value).map_err(err)?).map_err(err)?;
    fs::rename(&tmp, file).map_err(err)
}

fn file_name(session: &OutsideSession) -> String {
    let safe: String = format!("{}-{}", session.agent, session.id).chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).take(120).collect();
    format!("{safe}.json")
}

impl LocalCapture {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("capture"), cache: Mutex::default() }
    }

    fn home(&self, repo: &Path) -> PathBuf {
        self.dir.join(repo_folder(repo))
    }

    /// Repositories whose work is collected.
    pub fn collected(&self) -> Vec<PathBuf> {
        read::<Vec<String>>(&self.dir.join(REPOS)).unwrap_or_default().into_iter().map(PathBuf::from).collect()
    }

    /// Takes the hook calls left while the background service was away.
    pub fn take_spool(&self) -> Vec<String> {
        let file = self.dir.join(SPOOL);
        let taken = self.dir.join(format!("spool-{}.taken", std::process::id()));
        if fs::rename(&file, &taken).is_err() {
            return Vec::new();
        }
        let lines = fs::read_to_string(&taken).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default();
        let _ = fs::remove_file(taken);
        lines
    }

    fn register(&self, repo: &Path, on: bool) -> PortResult<()> {
        let path = repo.to_string_lossy().into_owned();
        let mut list: Vec<String> = read(&self.dir.join(REPOS)).unwrap_or_default();
        list.retain(|r| *r != path);
        if on {
            list.push(path);
        }
        write(&self.dir.join(REPOS), &list)
    }
}

impl CaptureStore for LocalCapture {
    fn settings(&self, repo: &Path) -> CaptureSettings {
        read(&self.home(repo).join(SETTINGS)).unwrap_or_default()
    }

    fn save_settings(&self, repo: &Path, settings: &CaptureSettings) -> PortResult<()> {
        write(&self.home(repo).join(SETTINGS), settings)?;
        self.register(repo, settings.on)
    }

    fn sessions(&self, repo: &Path) -> Arc<Vec<OutsideSession>> {
        if let Some(hit) = self.cache.lock().ok().and_then(|c| c.sessions.get(repo).cloned()) {
            return hit;
        }
        let mut all: Vec<OutsideSession> = fs::read_dir(self.home(repo).join(SESSIONS)).into_iter().flatten().flatten().filter_map(|e| read(&e.path())).collect();
        all.sort_by_key(|s| std::cmp::Reverse(s.updated_ms));
        let all = Arc::new(all);
        if let Ok(mut c) = self.cache.lock() {
            c.sessions.insert(repo.to_path_buf(), all.clone());
        }
        all
    }

    fn save_session(&self, repo: &Path, session: &OutsideSession) -> PortResult<()> {
        write(&self.home(repo).join(SESSIONS).join(file_name(session)), session)?;
        let mut all: Vec<OutsideSession> = self.sessions(repo).iter().filter(|s| !(s.id == session.id && s.agent == session.agent)).cloned().collect();
        all.insert(0, session.clone());
        all.sort_by_key(|s| std::cmp::Reverse(s.updated_ms));
        if let Ok(mut c) = self.cache.lock() {
            c.sessions.insert(repo.to_path_buf(), Arc::new(all));
        }
        Ok(())
    }

    fn backfill(&self, repo: &Path) -> Option<Arc<Backfill>> {
        if let Some(hit) = self.cache.lock().ok().and_then(|c| c.backfill.get(repo).cloned()) {
            return hit;
        }
        let found = read::<Backfill>(&self.home(repo).join(BACKFILL)).map(Arc::new);
        if let Ok(mut c) = self.cache.lock() {
            c.backfill.insert(repo.to_path_buf(), found.clone());
        }
        found
    }

    fn save_backfill(&self, repo: &Path, backfill: &Backfill) -> PortResult<()> {
        write(&self.home(repo).join(BACKFILL), backfill)?;
        if let Ok(mut c) = self.cache.lock() {
            c.backfill.insert(repo.to_path_buf(), Some(Arc::new(backfill.clone())));
        }
        Ok(())
    }

    fn adopted(&self, repo: &Path) -> BTreeMap<String, FeatureId> {
        read(&self.home(repo).join(ADOPTED)).unwrap_or_default()
    }

    fn save_adopted(&self, repo: &Path, adopted: &BTreeMap<String, FeatureId>) -> PortResult<()> {
        write(&self.home(repo).join(ADOPTED), adopted)
    }

    fn forget(&self, repo: &Path) -> PortResult<()> {
        let home = self.home(repo);
        for part in [SESSIONS, BACKFILL] {
            let path = home.join(part);
            let gone = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            match gone {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(err(e)),
            }
        }
        if let Ok(mut c) = self.cache.lock() {
            c.sessions.remove(repo);
            c.backfill.remove(repo);
        }
        Ok(())
    }

    fn stored(&self, repo: &Path) -> Stored {
        let home = self.home(repo);
        let sessions = self.sessions(repo);
        let mut bytes = fs::metadata(home.join(BACKFILL)).map(|m| m.len()).unwrap_or(0);
        bytes += fs::read_dir(home.join(SESSIONS)).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum::<u64>();
        Stored { dir: home.to_string_lossy().into_owned(), sessions: sessions.len() as u32, prompts: sessions.iter().map(|s| s.prompts.len() as u32).sum(), bytes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tl_core::capture::{CaptureCall, OutsideSession};
    use tl_core::term_agent::HookCall;

    #[test]
    fn keeps_settings_sessions_and_the_list_of_collected_repositories() {
        let d = std::env::temp_dir().join(format!("tl-capture-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let store = LocalCapture::new(&d);
        let repo = Path::new("/code/api");
        assert!(!store.settings(repo).on);
        assert!(store.collected().is_empty());
        store.save_settings(repo, &CaptureSettings { on: true, ..Default::default() }).expect("saves");
        assert_eq!(store.collected(), [PathBuf::from("/code/api")]);

        let call = CaptureCall { agent: "claude_code".into(), session: "abc/../1".into(), cwd: "/code/api".into(), worktree: "/code/api".into(), branch: Some("main".into()), hook: HookCall { event: "UserPromptSubmit".into(), prompt: Some("fix the login".into()), ..Default::default() }, file: None, at_ms: 5 };
        let mut s = OutsideSession::start(&call);
        s.apply(&call);
        store.save_session(repo, &s).expect("saves");
        s.updated_ms = 9;
        store.save_session(repo, &s).expect("replaces");
        assert_eq!(store.sessions(repo).len(), 1);
        let again = LocalCapture::new(&d);
        assert_eq!(again.sessions(repo)[0].updated_ms, 9, "sessions outlive the service");
        let kept = again.stored(repo);
        assert_eq!((kept.sessions, kept.prompts), (1, 1));
        assert!(kept.bytes > 0 && kept.dir.starts_with(&*d.to_string_lossy()));
        assert!(fs::read_dir(d.join("capture").join(repo_folder(repo)).join(SESSIONS)).expect("dir").flatten().all(|e| !e.file_name().to_string_lossy().contains('/')));

        fs::write(d.join("capture").join(SPOOL), "{\"a\":1}\n{\"a\":2}\n").expect("write");
        assert_eq!(again.take_spool().len(), 2);
        assert!(again.take_spool().is_empty());

        again.forget(repo).expect("forgets");
        assert!(again.sessions(repo).is_empty() && again.settings(repo).on, "what was collected goes; the choice stays");
        again.save_settings(repo, &CaptureSettings::default()).expect("off");
        assert!(again.collected().is_empty());
        let _ = fs::remove_dir_all(&d);
    }
}
