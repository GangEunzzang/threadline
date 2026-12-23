use crate::{App, AppError, AppResult};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use tl_core::capture::CommitInfo;
use tl_core::domains::{
    self, apply_edit, assemble, changelog_entry, diff, doc_belongs, doc_words, fold_work, mentioned, model_name, path_key, pr_in_subject, Assembled, Domain, DomainAreaView, DomainCard, DomainDetail, DomainDoc, DomainEdit, DomainHit, DomainLiving, DomainMap, DomainMark, DomainPage,
    DomainScan, DomainThread, DomainUpdate, DomainWork, DomainsView, EndpointDetail, ModelRef, Owners, RepoKind, TableUse,
};
use tl_core::living::{covers, feature_in_subject, seen_before, ChangeCause};
use tl_core::t;
use tl_core::DocEntry;

pub(crate) const DOMAINS_FILE: &str = "threadline/domains.json";
const CHANGELOG: &str = "threadline/map-changelog.md";
const DOCS_INDEX: &str = "threadline/docs.json";
const DAYS: u32 = 30;
const HISTORY_FRESH: std::time::Duration = std::time::Duration::from_secs(60);
/// What a commit's work is called: a merge commit goes by the pull request's title in its body.
fn work_title(c: &CommitInfo) -> &str {
    if c.subject.starts_with("Merge pull request") && !c.body.is_empty() { &c.body } else { &c.subject }
}

const WORK_SHOWN: usize = 200;
const DOCS_READ: usize = 400;
const PAGE: usize = 100;
const RULES_SHOWN: usize = 12;
const MODEL_FILES: usize = 400;

type Words = HashMap<String, Arc<BTreeSet<String>>>;

/// Tables with each relation pointing at a table by name, once: code names the same link by entity and by key.
fn named_relations(found: &Assembled, tables: &[tl_core::domains::Table]) -> Vec<tl_core::domains::Table> {
    let by_entity: HashMap<&str, &str> = found.details.iter().flat_map(|d| d.tables.iter().map(|t| (t.entity.as_str(), t.name.as_str()))).collect();
    tables
        .iter()
        .map(|t| {
            let mut relations: Vec<tl_core::domains::Relation> = Vec::new();
            for r in &t.relations {
                let to = by_entity.get(r.to.as_str()).map(|n| n.to_string()).unwrap_or_else(|| r.to.clone());
                if !relations.iter().any(|x| x.to == to) {
                    relations.push(tl_core::domains::Relation { to, kind: r.kind });
                }
            }
            tl_core::domains::Table { relations, ..t.clone() }
        })
        .collect()
}

/// What is kept between requests about a repository's domains.
#[derive(Default)]
pub(crate) struct DomainsCache {
    scan: Option<Arc<DomainScan>>,
    /// The store was asked for the last reading.
    loaded: bool,
    scanning: bool,
    /// The code is being read; false again while what was read is saved and committed.
    reading: bool,
    /// The reading grouped with the saved map it was grouped under.
    assembled: Option<(Option<DomainMap>, Arc<Assembled>)>,
    history: Option<(String, std::time::Instant, Arc<Vec<CommitInfo>>)>,
    /// The words of each doc, by the doc's path and text hash.
    words: HashMap<(String, String), Arc<BTreeSet<String>>>,
}

impl App {
    /// Docs people wrote: generated reference pages list every domain and say nothing about one.
    fn prose_docs(&self) -> Vec<tl_core::DocEntry> {
        self.doc_entries().unwrap_or_default().into_iter().filter(|d| !d.generated).collect()
    }

    fn domains_cache<T>(&self, with: impl FnOnce(&mut DomainsCache) -> T) -> Option<T> {
        self.inner.domains.lock().ok().map(|mut c| with(&mut c))
    }

    fn domains_follow(&self) -> bool {
        !self.repo_config().ok().flatten().is_some_and(|c| c.manual_map)
    }

    /// The last reading of the code, from memory or from what this Mac saved.
    fn domain_scan(&self) -> Option<Arc<DomainScan>> {
        if let Some(Some(scan)) = self.domains_cache(|c| c.loaded.then(|| c.scan.clone())) {
            return scan;
        }
        let saved = self.inner.ports.store.domain_scan().ok().flatten().map(Arc::new);
        self.domains_cache(|c| {
            c.loaded = true;
            if c.scan.is_none() {
                c.scan = saved;
            }
            c.scan.clone()
        })
        .flatten()
    }

    fn saved_domains(&self) -> Option<DomainMap> {
        self.inner.ports.maps.read_domains(self.repo()).ok().flatten()
    }

    fn assembled(&self) -> Option<Arc<Assembled>> {
        let scan = self.domain_scan()?;
        let saved = self.saved_domains();
        if let Some(Some(hit)) = self.domains_cache(|c| c.assembled.as_ref().filter(|(with, _)| *with == saved).map(|(_, a)| a.clone())) {
            return Some(hit);
        }
        let built = Arc::new(assemble(saved.as_ref(), &scan));
        self.domains_cache(|c| c.assembled = Some((saved, built.clone())));
        Some(built)
    }

    /// Reads the code again in the background. `changed` are the commits since the last reading, when they are known:
    /// what they added, removed or changed is recorded as an update.
    fn start_domain_scan(&self, changed: Option<Vec<(ChangeCause, Vec<String>)>>) {
        if self.domains_cache(|c| std::mem::replace(&mut c.scanning, true)) != Some(false) {
            return;
        }
        self.domains_cache(|c| c.reading = true);
        let app = self.clone();
        std::thread::spawn(move || {
            // Code Threadline has never seen must not stop it reading: after a failed reading the last one stays, at this commit.
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.scan_domains_now(changed))).is_err() {
                let last = app.domain_scan().map(|s| (*s).clone()).unwrap_or_default();
                let unread = DomainScan { head: app.inner.ports.vcs.head(app.repo()).ok(), scanned_ms: app.inner.ports.clock.now_ms(), ..last };
                let _ = app.inner.ports.store.set_domain_scan(&unread);
                app.domains_cache(|c| {
                    c.scan = Some(Arc::new(unread));
                    c.loaded = true;
                    c.assembled = None;
                });
            }
            app.domains_cache(|c| {
                c.scanning = false;
                c.reading = false;
            });
        });
    }

    fn scan_domains_now(&self, changed: Option<Vec<(ChangeCause, Vec<String>)>>) {
        let ports = &self.inner.ports;
        let head = ports.vcs.head(self.repo()).ok();
        let before = self.assembled();
        let was_at = self.domain_scan().and_then(|s| s.head.clone());
        let mut scan = ports.maps.scan_domains(self.repo(), &self.scan_scope());
        scan.head = head.clone();
        scan.scanned_ms = ports.clock.now_ms();
        let _ = ports.store.set_domain_scan(&scan);
        self.domains_cache(|c| {
            c.scan = Some(Arc::new(scan));
            c.loaded = true;
            c.assembled = None;
            c.reading = false;
        });
        let mut life = ports.store.domain_living().unwrap_or_default();
        if self.record_private() {
            self.domains_of_this_branch(&mut life, before.as_deref(), changed.is_none() && was_at.is_some() && was_at != head);
        }
        let Some(after) = self.assembled() else { return };
        if let (Some(before), Some(changed)) = (before, changed) {
            let causes: Vec<ChangeCause> = changed.iter().map(|(c, _)| c.clone()).collect();
            let changes = diff(&before, &after, &changed);
            let told = life.updates.iter().any(|u| !u.seen && covers(&causes, &u.causes) && u.changes.iter().map(|c| (c.kind, &c.domain, &c.label)).eq(changes.iter().map(|c| (c.kind, &c.domain, &c.label))));
            if !told
                && !seen_before(&causes, life.updates.iter().map(|u| u.causes.as_slice()))
                && let Some(update) = life.record(ports.clock.now_ms(), causes, changes).cloned()
            {
                self.log_domain_update(&update);
            }
        }
        life.away = self.on_other_branches(life.updates.iter().flat_map(|u| &u.causes));
        life.head = head;
        self.keep_domain_map(&mut life, &after.map, "Update the domain map");
        let _ = ports.store.set_domain_living(&life);
    }

    /// A record kept on this Mac has one map for every branch: a domain a person named whose code is on another branch
    /// waits aside, as they left it, and comes back with its code.
    fn domains_of_this_branch(&self, life: &mut DomainLiving, before: Option<&Assembled>, moved: bool) {
        let (Some(mut map), Some(scan)) = (self.saved_domains(), self.domain_scan()) else { return };
        let saved = map.clone();
        let here = |d: &Domain| scan.endpoints.iter().map(|e| &e.file).chain(scan.tables.iter().map(|t| &t.file)).chain(scan.jobs.iter().map(|j| &j.file)).any(|f| d.touches(f));
        let (back, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut life.aside).into_iter().partition(|(_, d)| here(d));
        life.aside = rest;
        for (area, d) in back.into_iter().filter(|(_, d)| map.find(&d.id).is_none_or(|(_, on)| !on.locked)).collect::<Vec<_>>() {
            map.areas.iter_mut().for_each(|a| a.domains.retain(|x| x.id != d.id));
            match map.areas.iter_mut().find(|a| a.name == area) {
                Some(a) => a.domains.push(d),
                None => map.areas.push(tl_core::domains::DomainArea { name: area, domains: vec![d] }),
            }
        }
        if moved {
            let held = |id: &str| before.and_then(|b| b.detail(id)).is_some_and(|d| !d.endpoints.is_empty() || !d.tables.is_empty() || !d.jobs.is_empty());
            for a in map.areas.iter_mut() {
                let (stay, leave): (Vec<Domain>, Vec<Domain>) = std::mem::take(&mut a.domains).into_iter().partition(|d| !d.locked || here(d) || !held(&d.id));
                a.domains = stay;
                life.aside.extend(leave.into_iter().map(|d| (a.name.clone(), d)));
            }
        }
        map.areas.retain(|a| !a.domains.is_empty());
        if map != saved && self.inner.ports.maps.write_domains(self.repo(), &map).is_ok() {
            self.domains_cache(|c| c.assembled = None);
        }
    }

    /// Writes `threadline/domains.json` when the repository is set up and the map moved, in a commit of its own.
    fn keep_domain_map(&self, life: &mut DomainLiving, map: &DomainMap, message: &str) {
        let ports = &self.inner.ports;
        let saved = self.saved_domains();
        let set_up = self.repo_config().ok().flatten().is_some();
        if !set_up || !self.domains_follow() || (map.is_empty() && saved.is_none()) {
            return;
        }
        let first = saved.is_none();
        if saved.as_ref() != Some(map) && ports.maps.write_domains(self.repo(), map).is_err() {
            return;
        }
        self.domains_cache(|c| c.assembled = None);
        if self.record_private() {
            return;
        }
        let before = ports.vcs.head(self.repo()).ok();
        let _ = ports.vcs.track(self.repo(), DOMAINS_FILE);
        if ports.docs.read(self.repo(), CHANGELOG).ok().flatten().is_some() {
            let _ = ports.vcs.track(self.repo(), CHANGELOG);
        }
        self.reindex_docs();
        let message = if first { "Draft the domain map" } else { message };
        if !ports.vcs.commit_paths(self.repo(), &[DOMAINS_FILE, CHANGELOG, DOCS_INDEX], message).unwrap_or(false) {
            return;
        }
        // Threadline's own commit isn't a change to follow, for this map or the screen map.
        let after = ports.vcs.head(self.repo()).ok();
        if life.head == before {
            life.head = after.clone();
            if let Some(Some(scan)) = self.domains_cache(|c| c.scan.clone()) {
                let moved = DomainScan { head: after.clone(), ..(*scan).clone() };
                let _ = ports.store.set_domain_scan(&moved);
                self.domains_cache(|c| c.scan = Some(Arc::new(moved)));
            }
        }
        let _guard = self.inner.living.lock();
        let mut screens = self.living();
        if screens.head.is_some() && screens.head == before {
            screens.head = after;
            let _ = ports.store.set_map_living(&screens);
        }
    }

    fn log_domain_update(&self, update: &DomainUpdate) {
        if self.repo_config().ok().flatten().is_some_and(|c| c.feature_docs().is_none()) {
            return;
        }
        let docs = &self.inner.ports.docs;
        let entry = changelog_entry(update, tl_core::i18n::korean());
        let head = t!("# Map changelog\n\n", "# 지도 변경 기록\n\n");
        let text = match docs.read(self.repo(), CHANGELOG).ok().flatten() {
            Some(old) if old.starts_with("# ") => match old.find("\n\n") {
                Some(i) => format!("{}\n\n{entry}{}", &old[..i], &old[i + 2..]),
                None => format!("{old}\n\n{entry}"),
            },
            Some(old) => format!("{head}{entry}{old}"),
            None => format!("{head}{entry}"),
        };
        let _ = docs.write(self.repo(), CHANGELOG, &format!("{}\n", text.trim_end()));
    }

    /// Whether the code is being read, or what was read is being saved.
    pub fn reading_domains(&self) -> bool {
        self.domains_cache(|c| c.scanning).unwrap_or(false)
    }

    /// Looks at where the repository is now. A first look reads the code; after that, commits that touched source
    /// are read again and what they added, removed or changed becomes an update.
    pub fn follow_domains(&self) {
        // A reading that is going writes down the commit it read; the next look goes on from there.
        if !self.domains_follow() || self.reading_domains() {
            return;
        }
        let ports = &self.inner.ports;
        let Ok(head) = ports.vcs.head(self.repo()) else { return };
        let Some(scan) = self.domain_scan() else {
            self.start_domain_scan(None);
            return;
        };
        if scan.head.as_deref() == Some(head.as_str()) {
            return;
        }
        let now = ports.clock.now_ms();
        let changed: Option<Vec<(ChangeCause, Vec<String>)>> =
            scan.head.as_ref().and_then(|old| ports.vcs.commits_since(self.repo(), old).ok()).map(|commits| commits.into_iter().map(|c| (ChangeCause { feature: feature_in_subject(&c.subject), commit: Some(c.id), title: c.subject, at_ms: now }, c.files)).collect());
        if changed.as_ref().is_some_and(|c| !c.iter().any(|(_, files)| files.iter().any(|f| domains::is_source(f)))) {
            let moved = DomainScan { head: Some(head.clone()), ..(*scan).clone() };
            let _ = ports.store.set_domain_scan(&moved);
            self.domains_cache(|c| c.scan = Some(Arc::new(moved)));
            let mut life = ports.store.domain_living().unwrap_or_default();
            life.away = self.on_other_branches(life.updates.iter().flat_map(|u| &u.causes));
            life.head = Some(head);
            let _ = ports.store.set_domain_living(&life);
            return;
        }
        self.start_domain_scan(changed);
    }

    /// Reads the code again now, whatever was read before.
    pub fn rescan_domains(&self) -> AppResult<DomainsView> {
        self.start_domain_scan(None);
        self.domains_view()
    }

    fn domain_history(&self) -> Arc<Vec<CommitInfo>> {
        let ports = &self.inner.ports;
        let head = ports.vcs.head(self.repo()).unwrap_or_default();
        if let Some(Some(hit)) = self.domains_cache(|c| c.history.as_ref().filter(|(h, at, _)| *h == head && at.elapsed() < HISTORY_FRESH).map(|(_, _, list)| list.clone())) {
            return hit;
        }
        let commits: Vec<CommitInfo> = ports.vcs.history(self.repo(), DAYS).map(|h| h.commits).unwrap_or_default().into_iter().filter(|c| c.parents.len() < 2).collect();
        let list = Arc::new(commits);
        self.domains_cache(|c| c.history = Some((head, std::time::Instant::now(), list.clone())));
        list
    }

    /// The words of each doc's text, read once per version of the doc.
    fn domain_doc_words(&self, docs: &[DocEntry]) -> Words {
        let mut out: Words = HashMap::new();
        for d in docs.iter().filter(|d| !d.obsolete).take(DOCS_READ) {
            let key = (d.path.clone(), d.hash.clone());
            let words = match self.domains_cache(|c| c.words.get(&key).cloned()).flatten() {
                Some(w) => w,
                None => {
                    let text = self.inner.ports.docs.read(self.repo(), &d.path).ok().flatten().unwrap_or_default();
                    let w = Arc::new(doc_words(&text));
                    self.domains_cache(|c| {
                        c.words.retain(|(path, _), _| *path != d.path);
                        c.words.insert(key, w.clone());
                    });
                    w
                }
            };
            out.insert(d.path.clone(), words);
        }
        out
    }

    /// Rule files about a domain (their scope covers one of its folders, or they name it), and how many more apply everywhere.
    fn domain_rules(&self, area: &str, domain: &Domain) -> (Vec<tl_core::rules::RuleHere>, u32) {
        let (everywhere, here): (Vec<_>, Vec<_>) = tl_core::rules::rules_for(&self.rules_built().files, &domain.dirs, Some(area)).into_iter().partition(|r| r.fit == tl_core::rules::Fit::Everywhere);
        (here.into_iter().take(RULES_SHOWN).collect(), everywhere.len() as u32)
    }

    fn domain_docs(&self, domain: &Domain, detail: &DomainDetail, docs: &[DocEntry], words: &Words) -> Vec<DomainDoc> {
        docs.iter()
            .filter(|d| !d.obsolete && doc_belongs(domain, &d.path, &d.refs))
            .map(|d| DomainDoc { path: d.path.clone(), title: d.title.clone(), kind: d.kind, stale: d.stale.is_some(), changed_ms: d.changed_ms, mentions: words.get(&d.path).map_or(0, |w| mentioned(detail, w)) })
            .collect()
    }

    fn card(area: &str, domain: &Domain, detail: &DomainDetail, docs: &[DomainDoc], words: &Words, commits: (u32, Option<i64>), life: &DomainLiving) -> DomainCard {
        let mut all: BTreeSet<String> = BTreeSet::new();
        for d in docs {
            if let Some(w) = words.get(&d.path) {
                all.extend(w.iter().cloned());
            }
        }
        let parts = (detail.endpoints.len() + detail.tables.len()) as u32;
        let empty = domain.locked && parts == 0 && detail.jobs.is_empty();
        DomainCard {
            id: domain.id.clone(),
            name: domain.name.clone(),
            area: area.to_string(),
            dirs: domain.dirs.clone(),
            locked: domain.locked,
            endpoints: detail.endpoints.len() as u32,
            tables: detail.tables.len() as u32,
            jobs: detail.jobs.len() as u32,
            files: detail.files,
            tests: detail.tests_total,
            docs: docs.len() as u32,
            docs_stale: docs.iter().filter(|d| d.stale).count() as u32,
            covered: if docs.is_empty() { 0 } else { mentioned(detail, &all) },
            coverable: parts,
            commits: commits.0,
            changed_ms: commits.1,
            mark: if empty { Some(DomainMark::Empty) } else if life.is_new(&domain.id) { Some(DomainMark::New) } else { None },
            fresh: life.fresh(&domain.id).len() as u32,
        }
    }

    /// Commits of the last 30 days per domain: how many, and when the newest was.
    fn commits_by_domain(&self, map: &DomainMap) -> HashMap<String, (u32, Option<i64>)> {
        let owners = Owners::of(map);
        let history = self.domain_history();
        let mut titles: HashMap<&str, (Vec<&str>, Option<i64>)> = HashMap::new();
        for c in history.iter() {
            let touched: BTreeSet<&str> = c.files.iter().filter_map(|f| owners.owner(f)).collect();
            for id in touched {
                let entry = titles.entry(id).or_default();
                entry.0.push(work_title(c));
                entry.1 = entry.1.max(Some(c.at_ms));
            }
        }
        titles.into_iter().map(|(id, (titles, newest))| (id.to_string(), (domains::work_rows(titles.into_iter()), newest))).collect()
    }

    /// Whether the repository has screens, backend code, or both. Setup, the Design step and a feature's
    /// "what this changed" all ask here. `Unknown` until the code has been read once.
    pub fn repo_kind(&self) -> RepoKind {
        let Some(scan) = self.domain_scan() else {
            self.start_domain_scan(None);
            return RepoKind::Unknown;
        };
        let screens = scan.screens > 0 || self.inner.ports.maps.read(self.repo()).ok().flatten().is_some_and(|m| m.areas.iter().any(|a| !a.screens.is_empty()));
        RepoKind::of(screens, self.assembled().is_some_and(|found| !found.map.is_empty()))
    }

    pub fn domains_view(&self) -> AppResult<DomainsView> {
        let scanning = self.domains_cache(|c| c.reading).unwrap_or(false);
        let follows = self.domains_follow();
        let Some(scan) = self.domain_scan() else {
            self.start_domain_scan(None);
            return Ok(DomainsView { scanning: true, follows, ..DomainsView::default() });
        };
        let Some(found) = self.assembled() else { return Ok(DomainsView { scanning, follows, ..DomainsView::default() }) };
        let saved = self.saved_domains();
        let exists = !found.map.is_empty();
        let life = self.inner.ports.store.domain_living().unwrap_or_default();
        let (docs, words, commits) = if exists {
            let docs = self.prose_docs();
            let words = self.domain_doc_words(&docs);
            (docs, words, self.commits_by_domain(&found.map))
        } else {
            Default::default()
        };
        let empty = DomainDetail::default();
        let areas = found
            .map
            .areas
            .iter()
            .map(|a| DomainAreaView {
                name: a.name.clone(),
                domains: a
                    .domains
                    .iter()
                    .map(|d| {
                        let detail = found.detail(&d.id).unwrap_or(&empty);
                        let mine = self.domain_docs(d, detail, &docs, &words);
                        Self::card(&a.name, d, detail, &mine, &words, commits.get(&d.id).copied().unwrap_or_default(), &life)
                    })
                    .collect(),
            })
            .collect();
        Ok(DomainsView {
            kind: self.repo_kind(),
            exists,
            saved: saved.is_some(),
            scanning,
            frameworks: scan.frameworks.clone(),
            areas,
            endpoints: found.details.iter().map(|d| d.endpoints.len() as u32).sum(),
            tables: found.details.iter().map(|d| d.tables.len() as u32).sum(),
            jobs: found.details.iter().map(|d| d.jobs.len() as u32).sum(),
            specs: scan.specs.clone(),
            truncated: scan.truncated,
            updates: life.open().rev().cloned().collect(),
            follows,
            scanned_ms: Some(scan.scanned_ms).filter(|ms| *ms > 0),
            took_ms: scan.took_ms,
        })
    }

    fn found_domain(&self, id: &str) -> AppResult<(Arc<Assembled>, String, Domain)> {
        let found = self.assembled().ok_or_else(|| AppError::Rejected(t!("The code hasn't been read yet.", "아직 코드를 읽지 않았어요.")))?;
        let (area, domain) = found.map.resolve(id).map(|(a, d)| (a.name.clone(), d.clone())).ok_or_else(|| {
            let near = found.map.closest(id, 3).join(", ");
            AppError::Rejected(if near.is_empty() { t!("There is no domain {id}.", "{id} 도메인이 없어요.") } else { t!("There is no domain {id}. Close ones: {near}.", "{id} 도메인이 없어요. 비슷한 것: {near}.") })
        })?;
        Ok((found, area, domain))
    }

    /// One domain with a page of its endpoints. `query` filters by path, handler or file; `method` by HTTP method.
    pub fn domain_page(&self, id: &str, query: &str, method: Option<&str>, offset: u32) -> AppResult<DomainPage> {
        let (found, area, domain) = self.found_domain(id)?;
        let id = domain.id.as_str();
        let empty = DomainDetail::default();
        let detail = found.detail(id).unwrap_or(&empty);
        let docs = self.prose_docs();
        let words = self.domain_doc_words(&docs);
        let mine = self.domain_docs(&domain, detail, &docs, &words);
        let life = self.inner.ports.store.domain_living().unwrap_or_default();
        let owners = Owners::of(&found.map);
        let mut work: Vec<DomainWork> = Vec::new();
        let mut newest = None;
        for c in self.domain_history().iter() {
            let files = c.files.iter().filter(|f| owners.owner(f) == Some(id)).count() as u32;
            if files == 0 {
                continue;
            }
            newest = newest.max(Some(c.at_ms));
            let title = work_title(c).to_string();
            work.push(DomainWork { commit: c.sha.chars().take(7).collect(), pr: pr_in_subject(&c.subject), feature: feature_in_subject(&c.subject), title, at_ms: c.at_ms, author: c.author.clone(), files });
        }
        let mut work = fold_work(work);
        let work_total = work.len() as u32;
        work.truncate(WORK_SHOWN);
        let (rules, rules_everywhere) = self.domain_rules(&area, &domain);
        let threads: Vec<DomainThread> = self
            .work_threads()
            .into_iter()
            .filter(|t| t.areas.iter().any(|a| domain.touches(&a.dir) || domain.dirs.iter().any(|d| d == &a.dir || d.starts_with(&format!("{}/", a.dir)))))
            .take(WORK_SHOWN)
            .map(|t| DomainThread { id: t.id, title: t.title, prs: t.prs.len() as u32, commits: t.commits, updated_ms: t.updated_ms })
            .collect();
        let used_by: Vec<TableUse> = found.details.iter().filter(|d| d.id != id).flat_map(|d| d.uses.iter().filter(|u| u.domain == id).map(|u| TableUse { table: u.table.clone(), entity: u.entity.clone(), domain: d.id.clone() })).take(80).collect();
        let fresh: Vec<String> = life.fresh(id).into_iter().map(String::from).collect();
        Ok(DomainPage {
            card: Self::card(&area, &domain, detail, &mine, &words, (work_total, newest), &life),
            endpoints: domains::page(&detail.endpoints, query, method.filter(|m| !m.is_empty()), offset as usize, PAGE, fresh),
            tables: named_relations(&found, &detail.tables),
            uses: detail.uses.clone(),
            used_by,
            jobs: detail.jobs.clone(),
            calls: detail.calls.clone(),
            docs: mine,
            rules,
            rules_everywhere,
            work,
            work_total,
            threads,
            tests: detail.tests.clone(),
            tests_total: detail.tests_total,
        })
    }

    /// Where a model is defined: a file of the domain that declares a class, interface, struct or record of that name.
    fn find_model(&self, domain: &Domain, handler: &str, name: &str) -> (Option<String>, u32) {
        let ports = &self.inner.ports;
        let Ok(index) = ports.files.index(self.repo()) else { return (None, 0) };
        let code = |f: &&String| ["py", "ts", "js", "java", "kt", "go", "rb"].contains(&f.rsplit('.').next().unwrap_or_default());
        let wanted = name.to_lowercase();
        let squash = |f: &str| f.rsplit('/').next().unwrap_or(f).to_lowercase().replace(['_', '-', '.'], "");
        let mut candidates: Vec<&String> = index.iter().filter(code).filter(|f| *f == handler || domain.touches(f)).collect();
        candidates.sort_by_key(|f| (*f != handler, !wanted.contains(squash(f).trim_end_matches("py").trim_end_matches("ts")) && !squash(f).contains(&wanted), f.len()));
        let declares = |line: &str| {
            let t = line.trim_start();
            ["class ", "export class ", "export interface ", "interface ", "export type ", "type ", "data class ", "public class ", "public record ", "record ", "struct ", "export abstract class "].iter().any(|k| t.strip_prefix(k).is_some_and(|rest| rest.strip_prefix(name).is_some_and(|after| !after.starts_with(|c: char| c.is_alphanumeric() || c == '_'))))
        };
        for file in candidates.into_iter().take(MODEL_FILES) {
            let Some(text) = ports.files.read(self.repo(), file).ok().and_then(|c| c.body) else { continue };
            if let Some(line) = text.lines().position(declares) {
                return (Some(file.clone()), line as u32 + 1);
            }
        }
        (None, 0)
    }

    /// One endpoint by method and full path. Two services, or two files, of one repository may answer the same one:
    /// `domain` and `file` say which.
    pub fn endpoint_detail(&self, method: &str, path: &str, domain: Option<&str>, file: Option<&str>) -> AppResult<EndpointDetail> {
        let found = self.assembled().ok_or_else(|| AppError::Rejected(t!("The code hasn't been read yet.", "아직 코드를 읽지 않았어요.")))?;
        let key = path_key(path);
        let all: Vec<(&DomainDetail, &tl_core::domains::Endpoint)> = found.details.iter().flat_map(|d| d.endpoints.iter().map(move |e| (d, e))).filter(|(_, e)| e.method.eq_ignore_ascii_case(method) && path_key(&e.path) == key).collect();
        let hit = all.into_iter().max_by_key(|(d, e)| (e.path == path, domain == Some(d.id.as_str()), file == Some(e.file.as_str()), std::cmp::Reverse((d.id.as_str(), e.line))));
        let (detail, endpoint) = hit.ok_or_else(|| AppError::Rejected(t!("No endpoint answers {method} {path}.", "{method} {path}에 응답하는 API가 없어요.")))?;
        let domain = found.map.find(&detail.id).map(|(_, d)| d.clone()).unwrap_or_default();
        let mut models = Vec::new();
        for (role, written) in [("request", &endpoint.request), ("response", &endpoint.response)] {
            if let Some(written) = written {
                let name = model_name(written);
                let (file, line) = self.find_model(&domain, &endpoint.file, name);
                models.push(ModelRef { name: written.clone(), role: role.to_string(), file, line });
            }
        }
        let docs = self.prose_docs();
        let words = self.domain_doc_words(&docs);
        let mentions: Vec<DomainDoc> = docs.iter().filter(|d| !d.obsolete && words.get(&d.path).is_some_and(|w| w.contains(&key))).map(|d| DomainDoc { path: d.path.clone(), title: d.title.clone(), kind: d.kind, stale: d.stale.is_some(), changed_ms: d.changed_ms, mentions: 1 }).take(12).collect();
        Ok(EndpointDetail {
            endpoint: endpoint.clone(),
            domain: detail.id.clone(),
            domain_name: domain.name.clone(),
            models,
            docs: mentions,
            callers: Vec::new(),
            siblings: detail.endpoints.iter().filter(|e| e.file == endpoint.file).count().saturating_sub(1) as u32,
        })
    }

    /// The source around a handler, table or job, read from the repository's own checkout.
    pub fn domain_source(&self, path: &str, line: u32) -> AppResult<domains::SourceExcerpt> {
        if !tl_core::docs::safe_path(path) {
            return Err(AppError::Rejected(t!("{path} isn't a file of this repository.", "{path}은(는) 이 저장소의 파일이 아니에요.")));
        }
        let content = self.inner.ports.files.read(self.repo(), path)?;
        let text = content.body.ok_or_else(|| AppError::Rejected(t!("{path} can't be shown as text.", "{path}은(는) 텍스트로 볼 수 없어요.")))?;
        Ok(domains::excerpt(path, &text, line))
    }

    /// Domains by name, endpoints by path and tables by name.
    pub fn search_domains(&self, query: &str, limit: u32) -> Vec<DomainHit> {
        self.assembled().map(|found| domains::search(&found, query, limit.clamp(1, 100) as usize)).unwrap_or_default()
    }

    /// The map as drafted now, for saving by hand or for an agent to read.
    pub fn domain_map(&self) -> DomainMap {
        self.assembled().map(|f| f.map.clone()).unwrap_or_default()
    }

    /// The domains as read at the current commit: a reading that is due is started, and one going is waited for.
    pub(crate) fn domains_at_head(&self) -> Option<Arc<Assembled>> {
        if self.domain_scan().is_none() {
            self.start_domain_scan(None);
        } else {
            self.follow_domains();
        }
        let until = std::time::Instant::now() + std::time::Duration::from_secs(90);
        while self.domains_cache(|c| c.scanning) == Some(true) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        self.assembled()
    }

    pub(crate) fn domain_frameworks(&self) -> Vec<String> {
        self.domain_scan().map(|s| s.frameworks.clone()).unwrap_or_default()
    }

    pub fn domain_details(&self) -> Option<Arc<Assembled>> {
        self.assembled()
    }

    /// Applies edits to the map and saves it. `by_hand` lets a person change what is locked.
    pub(crate) fn apply_domain_edits(&self, edits: &[DomainEdit], by_hand: bool, message: &str) -> AppResult<u32> {
        let scan = self.domain_scan().ok_or_else(|| AppError::Rejected(t!("The code hasn't been read yet.", "아직 코드를 읽지 않았어요.")))?;
        let mut map = self.domain_map();
        let mut applied = 0;
        for edit in edits {
            if apply_edit(&mut map, edit, by_hand) {
                applied += 1;
                map = assemble(Some(&map), &scan).map;
            }
        }
        if applied > 0 {
            self.inner.ports.maps.write_domains(self.repo(), &map)?;
            self.domains_cache(|c| c.assembled = None);
            if !self.record_private() {
                let vcs = &self.inner.ports.vcs;
                let before = vcs.head(self.repo()).ok();
                let _ = vcs.track(self.repo(), DOMAINS_FILE);
                if vcs.commit_paths(self.repo(), &[DOMAINS_FILE], message).unwrap_or(false) {
                    let after = vcs.head(self.repo()).ok();
                    if let Some(Some(scan)) = self.domains_cache(|c| c.scan.clone()).filter(|s| s.as_ref().is_some_and(|s| s.head == before)) {
                        let moved = DomainScan { head: after.clone(), ..(*scan).clone() };
                        let _ = self.inner.ports.store.set_domain_scan(&moved);
                        self.domains_cache(|c| c.scan = Some(Arc::new(moved)));
                    }
                    let mut life = self.inner.ports.store.domain_living().unwrap_or_default();
                    if life.head == before {
                        life.head = after.clone();
                        let _ = self.inner.ports.store.set_domain_living(&life);
                    }
                    let _guard = self.inner.living.lock();
                    let mut screens = self.living();
                    if screens.head.is_some() && screens.head == before {
                        screens.head = after;
                        let _ = self.inner.ports.store.set_map_living(&screens);
                    }
                }
            }
        }
        Ok(applied)
    }

    /// Renames, moves, merges or splits a domain by hand. What it touches is locked, so reading the code again keeps it.
    pub fn edit_domains(&self, edit: &DomainEdit) -> AppResult<DomainsView> {
        if self.apply_domain_edits(std::slice::from_ref(edit), true, "Edit the domain map")? == 0 {
            return Err(AppError::Rejected(t!("That change doesn't fit the map as it is now.", "지금 지도에는 적용할 수 없는 변경이에요.")));
        }
        self.domains_view()
    }

    /// Closes the note of an update; what it added stops being marked new.
    pub fn seen_domain_update(&self, id: u32) -> AppResult<DomainsView> {
        let store = &self.inner.ports.store;
        let mut life = store.domain_living().unwrap_or_default();
        for u in life.updates.iter_mut().filter(|u| u.id == id || id == 0) {
            u.seen = true;
        }
        store.set_domain_living(&life)?;
        self.domains_view()
    }
}
