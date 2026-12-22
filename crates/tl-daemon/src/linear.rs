//! Linear for the Issues screen: the workspace kept in app data, read again in small steps, and every write passed straight on.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::linear::{
    LinearCache, LinearComment, LinearDraft, LinearIssue, LinearIssuePage, LinearLink, LinearPatch, LinearProblem, LinearRead, LinearRelationKind, LinearRepo, LinearTemplate, LinearView, META_MS, POLL_MS,
};
use tl_core::ports::Clock;
use tl_integrations::linear::{Fail, Linear};

const KEY_SEEN_FOR: Duration = Duration::from_secs(5);

pub struct LinearDesk {
    pub link: Linear,
    dir: PathBuf,
    cache: Mutex<LinearCache>,
    repos: Mutex<BTreeMap<String, LinearRepo>>,
    problem: Mutex<Option<LinearProblem>>,
    key_seen: Mutex<Option<(Instant, bool)>>,
    busy: AtomicBool,
    revoked: AtomicBool,
    asked_ms: AtomicI64,
    hold_until_ms: AtomicI64,
}

fn now() -> i64 {
    crate::repos::SystemClock.now_ms()
}

fn load<T: serde::de::DeserializeOwned + Default>(file: &Path) -> T {
    std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save<T: serde::Serialize>(file: &Path, value: &T) {
    let Ok(json) = serde_json::to_string(value) else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = file.with_extension("tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, file);
    }
}

impl LinearDesk {
    pub fn system(data_dir: &Path) -> Self {
        Self::new(Linear::system(), data_dir)
    }

    pub fn new(link: Linear, data_dir: &Path) -> Self {
        let dir = data_dir.join("linear");
        Self {
            link,
            cache: Mutex::new(load(&dir.join("cache.json"))),
            repos: Mutex::new(load(&dir.join("repos.json"))),
            dir,
            problem: Mutex::default(),
            key_seen: Mutex::default(),
            busy: AtomicBool::new(false),
            revoked: AtomicBool::new(false),
            asked_ms: AtomicI64::new(0),
            hold_until_ms: AtomicI64::new(0),
        }
    }

    fn cache(&self) -> LinearCache {
        self.cache.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn edit<T>(&self, f: impl FnOnce(&mut LinearCache) -> T) -> Option<T> {
        let mut cache = self.cache.lock().ok()?;
        let out = f(&mut cache);
        save(&self.dir.join("cache.json"), &*cache);
        Some(out)
    }

    fn connected(&self) -> bool {
        if let Some((at, seen)) = self.key_seen.lock().ok().and_then(|k| *k)
            && at.elapsed() < KEY_SEEN_FOR
        {
            return seen;
        }
        let seen = self.link.has_key();
        if let Ok(mut k) = self.key_seen.lock() {
            *k = Some((Instant::now(), seen));
        }
        seen
    }

    fn forget_key(&self) {
        if let Ok(mut k) = self.key_seen.lock() {
            *k = None;
        }
    }

    fn settings(&self, repo: &str) -> LinearRepo {
        self.repos.lock().ok().and_then(|r| r.get(repo).cloned()).unwrap_or_default()
    }

    /// Every team some repository shows.
    fn wanted(&self) -> Vec<String> {
        let mut teams: Vec<String> = self.repos.lock().map(|r| r.values().flat_map(|s| s.teams.clone()).collect()).unwrap_or_default();
        teams.sort();
        teams.dedup();
        teams
    }

    fn note(&self, fail: &Fail) {
        match fail {
            Fail::Revoked => self.revoked.store(true, Ordering::SeqCst),
            Fail::RateLimited(wait) => self.hold_until_ms.store(now() + i64::from(wait.unwrap_or(60)) * 1000, Ordering::SeqCst),
            _ => {}
        }
        if let Ok(mut p) = self.problem.lock() {
            *p = Some(fail.problem());
        }
    }

    fn fail(&self, fail: Fail) -> String {
        self.note(&fail);
        fail.message()
    }

    pub fn view(&self, repo: &str) -> LinearView {
        let connected = self.connected();
        if !connected {
            return LinearView::default();
        }
        let cache = self.cache();
        let picked = self.settings(repo).teams;
        let mut issues: Vec<LinearIssue> = cache.issues.values().filter(|i| !i.archived && picked.contains(&i.team)).cloned().collect();
        issues.sort_by(|a, b| a.sort_order.total_cmp(&b.sort_order).then(b.number.cmp(&a.number)));
        LinearView {
            link: if self.revoked.load(Ordering::SeqCst) { LinearLink::Revoked } else { LinearLink::Connected },
            workspace: cache.workspace,
            people: cache.people,
            teams: cache.teams,
            picked,
            labels: cache.labels,
            projects: cache.projects,
            issues,
            synced_ms: cache.synced_ms,
            syncing: self.busy.load(Ordering::SeqCst),
            problem: self.problem.lock().ok().and_then(|p| p.clone()),
            github: cache.github,
        }
    }

    /// Checks a pasted key, keeps it in the keychain and reads the workspace.
    pub fn connect(self: &Arc<Self>, repo: &str, key: &str) -> Result<LinearView, String> {
        self.link.connect(key).map_err(|f| f.message())?;
        self.forget_key();
        self.revoked.store(false, Ordering::SeqCst);
        self.hold_until_ms.store(0, Ordering::SeqCst);
        Ok(self.sync(repo, true))
    }

    /// Forgets the key and everything read with it.
    pub fn disconnect(&self, repo: &str) -> Result<LinearView, String> {
        self.link.disconnect().map_err(|f| f.message())?;
        self.forget_key();
        self.revoked.store(false, Ordering::SeqCst);
        self.edit(|c| *c = LinearCache::default());
        if let Ok(mut p) = self.problem.lock() {
            *p = None;
        }
        Ok(self.view(repo))
    }

    /// Sets the teams a repository shows and reads them.
    pub fn pick(self: &Arc<Self>, repo: &str, teams: Vec<String>) -> Result<LinearView, String> {
        self.set_teams(repo, teams);
        let wanted = self.wanted();
        self.edit(|c| c.keep_teams(&wanted));
        Ok(self.sync(repo, true))
    }

    /// Reads what changed, in the background, unless a read is running, one just ran or Linear asked to wait.
    pub fn sync(self: &Arc<Self>, repo: &str, force: bool) -> LinearView {
        let at = now();
        let due = force || at - self.asked_ms.load(Ordering::SeqCst) >= POLL_MS;
        let held = at < self.hold_until_ms.load(Ordering::SeqCst);
        if self.connected() && due && !held && !self.busy.swap(true, Ordering::SeqCst) {
            self.asked_ms.store(at, Ordering::SeqCst);
            let (me, repo) = (self.clone(), repo.to_string());
            std::thread::spawn(move || {
                let run = me.sync_now(&repo);
                match run {
                    Ok(()) => {
                        me.revoked.store(false, Ordering::SeqCst);
                        if let Ok(mut p) = me.problem.lock() {
                            *p = None;
                        }
                    }
                    Err(f) => me.note(&f),
                }
                me.busy.store(false, Ordering::SeqCst);
            });
        }
        self.view(repo)
    }

    fn sync_now(&self, repo: &str) -> Result<(), Fail> {
        let before = self.cache();
        let at = now();
        if before.workspace.is_none() || at - before.meta_ms >= META_MS || self.wanted().iter().any(|t| before.team(t).is_none_or(|t| t.states.is_empty())) {
            let meta = self.link.meta(&self.wanted())?;
            if meta.teams.len() == 1 && self.settings(repo).teams.is_empty() {
                self.set_teams(repo, vec![meta.teams[0].id.clone()]);
            }
            self.edit(|c| {
                c.workspace = Some(meta.workspace);
                c.teams = meta.teams;
                c.people = meta.shared.people;
                c.labels = meta.shared.labels;
                c.projects = meta.shared.projects;
                c.github = meta.shared.github;
                c.meta_ms = at;
            });
        }
        for team in self.wanted() {
            let since = self.cache().cursors.get(&team).cloned();
            let read: Vec<LinearRead> = self.link.changes(&team, since.as_deref())?;
            self.edit(|c| c.merge(&team, read));
        }
        self.edit(|c| c.synced_ms = Some(now()));
        Ok(())
    }

    fn set_teams(&self, repo: &str, teams: Vec<String>) {
        if let Ok(mut repos) = self.repos.lock() {
            repos.entry(repo.to_string()).or_default().teams = teams;
            save(&self.dir.join("repos.json"), &*repos);
        }
    }

    fn id_of(&self, id_or_key: &str) -> String {
        self.cache().find(id_or_key).map(|i| i.id.clone()).unwrap_or_else(|| id_or_key.to_string())
    }

    pub fn issue(&self, id: &str) -> Result<LinearIssuePage, String> {
        let page = self.link.issue(&self.id_of(id)).map_err(|f| self.fail(f))?;
        self.edit(|c| c.put(page.issue.clone()));
        Ok(page)
    }

    pub fn update(&self, id: &str, patch: &LinearPatch) -> Result<LinearIssue, String> {
        let (issue, _) = self.link.update(&self.id_of(id), patch).map_err(|f| self.fail(f))?;
        self.edit(|c| c.put(issue.clone()));
        Ok(issue)
    }

    pub fn create(&self, draft: &LinearDraft) -> Result<LinearIssue, String> {
        let (issue, _) = self.link.create(draft).map_err(|f| self.fail(f))?;
        self.edit(|c| c.put(issue.clone()));
        Ok(issue)
    }

    pub fn comment(&self, issue: &str, body: &str, parent: Option<&str>) -> Result<LinearComment, String> {
        self.link.comment(&self.id_of(issue), body, parent).map_err(|f| self.fail(f))
    }

    pub fn edit_comment(&self, id: &str, body: &str) -> Result<LinearComment, String> {
        self.link.edit_comment(id, body).map_err(|f| self.fail(f))
    }

    pub fn delete_comment(&self, id: &str) -> Result<(), String> {
        self.link.delete_comment(id).map_err(|f| self.fail(f))
    }

    pub fn relate(&self, issue: &str, other: &str, kind: LinearRelationKind) -> Result<LinearIssuePage, String> {
        let id = self.id_of(issue);
        self.link.relate(&id, &self.id_of(other), kind).map_err(|f| self.fail(f))?;
        self.issue(&id)
    }

    pub fn unrelate(&self, issue: &str, relation: &str) -> Result<LinearIssuePage, String> {
        self.link.unrelate(relation).map_err(|f| self.fail(f))?;
        self.issue(issue)
    }

    pub fn add_link(&self, issue: &str, url: &str, title: Option<&str>) -> Result<LinearIssuePage, String> {
        let id = self.id_of(issue);
        self.link.add_link(&id, url, title).map_err(|f| self.fail(f))?;
        self.issue(&id)
    }

    pub fn remove_link(&self, issue: &str, attachment: &str) -> Result<LinearIssuePage, String> {
        self.link.remove_link(attachment).map_err(|f| self.fail(f))?;
        self.issue(issue)
    }

    pub fn templates(&self) -> Result<Vec<LinearTemplate>, String> {
        self.link.templates().map_err(|f| self.fail(f))
    }
}
