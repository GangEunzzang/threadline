use crate::repos::Repos;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tl_core::session_search::{IndexProgress, SessionChunk, SessionFile, SessionSearchPage, SessionSearchQuery};
use tl_core::t;
use tl_store::SessionIndex;

/// How long one search may spend reading session files before it answers with what the index has.
const BUDGET: Duration = Duration::from_millis(2500);
/// Bytes of one file read per step, so a huge session never holds a search up.
const STEP: u64 = 8 * 1024 * 1024;

/// Search over every agent session on this Mac. The index lives in the app data (`search/sessions.db`), never in a repository.
pub struct SessionSearch {
    file: PathBuf,
    index: OnceLock<Result<SessionIndex, String>>,
    refreshing: Mutex<()>,
}

impl SessionSearch {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: data_dir.join("search").join("sessions.db"), index: OnceLock::new(), refreshing: Mutex::new(()) }
    }

    fn index(&self) -> Result<&SessionIndex, String> {
        self.index
            .get_or_init(|| SessionIndex::open(&self.file).map_err(|e| e.to_string()))
            .as_ref()
            .map_err(|e| t!("The session search index couldn’t be opened: {e}", "세션 검색 색인을 열지 못했어요: {e}"))
    }

    pub fn reindex(&self) -> Result<(), String> {
        let _guard = self.refreshing.lock().map_err(|e| e.to_string())?;
        self.index()?.clear().map_err(|e| e.to_string())
    }

    pub fn search(&self, repos: &Repos, mut q: SessionSearchQuery) -> Result<SessionSearchPage, String> {
        let index = self.index()?;
        if q.repos.is_empty() {
            q.repos = repos.recent().into_iter().map(|r| r.path).collect();
        }
        let local: Vec<String> = q.repos.iter().filter(|r| tl_core::remote::split_key(r).is_none()).cloned().collect();
        let indexing = {
            let _guard = self.refreshing.lock().map_err(|e| e.to_string())?;
            refresh(index, repos, &local, Instant::now() + BUDGET)
        };
        let mut page = index.search(&q, &local).map_err(|e| e.to_string())?;
        page.indexing = indexing;
        let mut owners: HashMap<String, Owners> = HashMap::new();
        for hit in &mut page.hits {
            let own = owners.entry(hit.repo.clone()).or_insert_with(|| Owners::of(repos, &hit.repo));
            hit.repo_name = own.name.clone();
            if let Some((id, title)) = own.features.get(&hit.id) {
                hit.feature = Some(id.clone());
                hit.system = None;
                hit.feature_title = Some(title.clone());
            } else {
                hit.thread = own.threads.get(&hit.id).cloned();
            }
        }
        page.hits = tl_core::session_search::fold_feature_sessions(std::mem::take(&mut page.hits));
        Ok(page)
    }
}

struct Owners {
    name: String,
    features: HashMap<String, (tl_core::FeatureId, String)>,
    threads: HashMap<String, String>,
}

impl Owners {
    fn of(repos: &Repos, repo: &str) -> Self {
        let name = Path::new(repo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| repo.to_string());
        match repos.get(repo) {
            Ok(app) => Self { name, features: app.session_features(), threads: app.session_threads() },
            Err(_) => Self { name, features: HashMap::new(), threads: HashMap::new() },
        }
    }
}

fn stale(index: &SessionIndex, file: &SessionFile) -> bool {
    index.state(&file.path).is_none_or(|s| s.size != file.size || s.mtime_ms != file.mtime_ms || s.offset < file.size)
}

/// Reads new and grown session files of these repositories into the index until `until`; what is left is reported and read by the next search.
fn refresh(index: &SessionIndex, repos: &Repos, paths: &[String], until: Instant) -> Option<IndexProgress> {
    let mut work: Vec<(String, Vec<String>, SessionFile)> = Vec::new();
    let mut total = 0;
    for repo in paths {
        let Ok(app) = repos.get(repo) else { continue };
        let folders = app.session_folders();
        let files = tl_agents::sessions::session_files(&folders, &|p| index.cwd(p));
        total += files.len();
        let present: HashSet<String> = files.iter().map(|f| f.path.clone()).collect();
        let _ = index.forget_missing(repo, &present);
        for file in files {
            let elsewhere = index.place(&file.path).is_some_and(|(owner, cwd)| owner.is_empty() && !cwd.is_empty() && tl_agents::sessions::in_folders(&cwd, &folders));
            if elsewhere || stale(index, &file) {
                work.push((repo.clone(), folders.clone(), file));
            }
        }
    }
    work.sort_by_key(|(_, _, f)| std::cmp::Reverse(f.mtime_ms));
    let mut left = work.len();
    for (repo, folders, file) in work {
        if Instant::now() >= until {
            break;
        }
        if take_in(index, &repo, &folders, &file, until) {
            left -= 1;
        }
    }
    let _ = index.trim(tl_store::SESSION_INDEX_MAX_MESSAGES);
    (left > 0).then(|| IndexProgress { done: (total - left) as u32, total: total as u32 })
}

/// True once the whole file is in the index.
fn take_in(index: &SessionIndex, repo: &str, folders: &[String], file: &SessionFile, until: Instant) -> bool {
    let path = Path::new(&file.path);
    let state = index.state(&file.path);
    let place = index.place(&file.path);
    let misfiled = place.as_ref().is_some_and(|(owner, cwd)| owner.is_empty() && tl_agents::sessions::in_folders(cwd, folders));
    let mut reset = state.is_none_or(|s| file.size < s.offset) || misfiled;
    let mut from = if reset { 0 } else { state.map_or(0, |s| s.offset) };
    let mut known_cwd = place.map(|(_, cwd)| cwd).filter(|c| !c.is_empty());
    loop {
        let Some(chunk) = tl_agents::sessions::read_chunk(&file.agent, path, from, STEP) else { return true };
        let cwd = chunk.cwd.clone().or(known_cwd.clone());
        if cwd.as_deref().is_some_and(|c| !tl_agents::sessions::in_folders(c, folders)) {
            let skipped = SessionChunk { cwd, end: file.size, ..SessionChunk::default() };
            let _ = index.apply(file, "", &skipped, true);
            return true;
        }
        known_cwd = cwd;
        let end = chunk.end;
        if index.apply(file, repo, &chunk, reset).is_err() {
            return true;
        }
        reset = false;
        if end == from || end >= file.size {
            return true;
        }
        from = end;
        if Instant::now() >= until {
            return false;
        }
    }
}
