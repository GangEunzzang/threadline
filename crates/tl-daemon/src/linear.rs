//! Linear for the Issues screen: the workspace kept in app data, read again in small steps, and every write passed straight on.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::linear::{
    auto_move, LinearAuto, LinearAutoMove, LinearCache, LinearComment, LinearDraft, LinearIssue, LinearIssuePage, LinearLink, LinearPatch, LinearProblem, LinearRead, LinearRelationKind, LinearRepo, LinearSignal, LinearTemplate, LinearView,
    META_MS, POLL_MS,
};
use tl_core::report::{IssuePlace, Places};
use tl_core::ports::Clock;
use tl_integrations::linear::{Fail, Linear};

const KEY_SEEN_FOR: Duration = Duration::from_secs(5);
/// Work is looked at for status moves no more often than this.
const FOLLOW_MS: i64 = 60_000;
const MOVES_KEPT: usize = 20;

/// What the work on an issue says, by issue key.
pub type Facts = Vec<(String, LinearSignal)>;

/// What a repository's features and collected threads say about their issues: a pull request is open, or all of them merged.
pub fn facts(app: &tl_app::App) -> Facts {
    use tl_core::capture::PrState;
    let mut by_key: BTreeMap<String, Vec<PrState>> = BTreeMap::new();
    for thread in app.work_threads() {
        if let Some(key) = &thread.issue_key {
            by_key.entry(key.to_uppercase()).or_default().extend(thread.prs.iter().map(|p| p.state));
        }
    }
    for feature in app.list_features().unwrap_or_default() {
        let (Some(issue), Some(shipped)) = (&feature.issue, &feature.shipped) else { continue };
        if issue.source != tl_core::IssueSource::Linear || shipped.url.is_none() {
            continue;
        }
        let state = if shipped.merged_ms.is_some() {
            PrState::Merged
        } else if shipped.closed {
            PrState::Closed
        } else {
            PrState::Open
        };
        by_key.entry(issue.key.to_uppercase()).or_default().push(state);
    }
    by_key.into_iter().filter_map(|(key, states)| LinearSignal::of(states).map(|s| (key, s))).collect()
}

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
    followed: Mutex<BTreeMap<String, i64>>,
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
            followed: Mutex::default(),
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
        let settings = self.settings(repo);
        let picked = settings.teams;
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
            auto: settings.auto,
            moves: settings.moves,
        }
    }

    /// Switches a team's own status moves. What the work says right now is taken as seen, so only what happens from here on moves an issue.
    pub fn set_auto(&self, repo: &str, team: &str, auto: LinearAuto, facts: &Facts) -> LinearView {
        let cache = self.cache();
        if let Ok(mut repos) = self.repos.lock() {
            let settings = repos.entry(repo.to_string()).or_default();
            settings.auto.insert(team.to_string(), auto);
            for (key, signal) in facts {
                if let Some(issue) = cache.find(key).filter(|i| i.team == team) {
                    let seen = settings.applied.entry(issue.id.clone()).or_insert(*signal);
                    *seen = (*seen).max(*signal);
                }
            }
            save(&self.dir.join("repos.json"), &*repos);
        }
        self.view(repo)
    }

    /// Moves issues whose work just opened a pull request or merged, for the teams that have that move switched on. Each signal moves an issue once.
    pub fn follow(&self, repo: &str, facts: impl FnOnce() -> Facts, force: bool) {
        let settings = self.settings(repo);
        if !settings.auto.values().any(LinearAuto::any) || !self.connected() || self.revoked.load(Ordering::SeqCst) || now() < self.hold_until_ms.load(Ordering::SeqCst) {
            return;
        }
        {
            let Ok(mut followed) = self.followed.lock() else { return };
            let last = followed.get(repo).copied().unwrap_or(0);
            if !force && now() - last < FOLLOW_MS {
                return;
            }
            followed.insert(repo.to_string(), now());
        }
        let cache = self.cache();
        for (key, signal) in facts() {
            let Some(issue) = cache.find(&key) else { continue };
            let (Some(team), Some(auto)) = (cache.team(&issue.team), settings.auto.get(&issue.team)) else { continue };
            let applied = self.settings(repo).applied.get(&issue.id).copied();
            if applied.is_some_and(|a| a >= signal) {
                continue;
            }
            let moved = match auto_move(auto, team, issue, signal, applied) {
                Some(state) => match self.link.update(&issue.id, &LinearPatch { state: Some(state.clone()), ..Default::default() }) {
                    Ok((saved, _)) => {
                        self.edit(|c| c.put(saved));
                        team.states.iter().find(|s| s.id == state).map(|s| s.name.clone())
                    }
                    Err(f) => {
                        self.note(&f);
                        return;
                    }
                },
                None => None,
            };
            if let Ok(mut repos) = self.repos.lock() {
                let s = repos.entry(repo.to_string()).or_default();
                s.applied.insert(issue.id.clone(), signal);
                if let Some(to) = moved {
                    s.moves.insert(0, LinearAutoMove { key: issue.key.clone(), title: issue.title.clone(), to, signal, at_ms: now() });
                    s.moves.truncate(MOVES_KEPT);
                }
                save(&self.dir.join("repos.json"), &*repos);
            }
        }
    }

    /// Each issue's cycle and project by name, for a report grouped by them.
    pub fn places(&self) -> Places {
        let cache = self.cache();
        let cycles: BTreeMap<&str, String> = cache.teams.iter().flat_map(|t| t.cycles.iter()).map(|c| (c.id.as_str(), c.name.clone().unwrap_or_else(|| tl_core::t!("Cycle {}", "사이클 {}", c.number)))).collect();
        let projects: BTreeMap<&str, &str> = cache.projects.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect();
        cache
            .issues
            .values()
            .map(|i| {
                let place = IssuePlace { cycle: i.cycle.as_deref().and_then(|c| cycles.get(c).cloned()), project: i.project.as_deref().and_then(|p| projects.get(p).map(|n| n.to_string())) };
                (i.key.to_uppercase(), place)
            })
            .collect()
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
