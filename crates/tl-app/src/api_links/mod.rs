//! Which screens of a client app call which endpoint of a backend, across the repositories of one project.

use crate::{App, AppResult};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tl_core::api_links::{self, BackendSide, ClientScan, ClientSide, ImpactView, LinkedRepoView, Matcher, ScreenUses, Verdict};
use tl_core::domains::{assemble, Assembled, Endpoint, EndpointCaller};
use tl_core::map::FeatureMap;
use tl_core::FeatureId;

const IMPACT_FRESH: std::time::Duration = std::time::Duration::from_secs(20);
const CLIENT_CODE: &[&str] = &["ts", "tsx", "js", "jsx", "mjs", "vue", "svelte"];

fn client_code(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    CLIENT_CODE.contains(&name.rsplit('.').next().unwrap_or_default()) || name.starts_with(".env") || path == "threadline/map.json"
}

#[derive(Default)]
pub(crate) struct CallsCache {
    scan: Option<Arc<ClientScan>>,
    loaded: bool,
    scanning: bool,
    /// Endpoints as they were at a commit, for the last few commits asked about.
    before: Vec<(String, Arc<Vec<Endpoint>>)>,
    impacts: HashMap<String, (Instant, ImpactView)>,
}

/// One repository as the links between repositories see it.
#[derive(Clone, Default)]
pub struct Side {
    pub name: String,
    pub path: String,
    pub found: Option<Arc<Assembled>>,
    pub calls: Option<Arc<ClientScan>>,
    /// Screen names by id.
    pub screens: Arc<HashMap<String, String>>,
    pub scanning: bool,
}

impl Side {
    pub fn endpoints(&self) -> u32 {
        self.found.as_ref().map_or(0, |f| f.details.iter().map(|d| d.endpoints.len() as u32).sum())
    }

    pub fn call_count(&self) -> u32 {
        self.calls.as_ref().map_or(0, |c| c.calls.len() as u32)
    }

    fn client(&self) -> Option<ClientSide<'_>> {
        self.calls.as_ref().filter(|c| !c.calls.is_empty()).map(|scan| ClientSide { name: &self.name, path: &self.path, scan, screens: &self.screens })
    }

    fn backend(&self) -> Option<BackendSide<'_>> {
        self.found.as_ref().filter(|_| self.endpoints() > 0).map(|found| BackendSide { name: &self.name, path: &self.path, found })
    }
}

fn clients(peers: &[Side]) -> Vec<ClientSide<'_>> {
    peers.iter().filter_map(Side::client).collect()
}

fn backends(peers: &[Side]) -> Vec<BackendSide<'_>> {
    peers.iter().filter_map(Side::backend).collect()
}

/// How many of a client's calls a backend answers, and how many it should but doesn't.
pub fn meet(backend: &Side, client: &Side) -> (u32, u32) {
    let (Some(found), Some(scan)) = (&backend.found, &client.calls) else { return (0, 0) };
    let endpoints = api_links::flat(found);
    if endpoints.is_empty() || scan.calls.is_empty() {
        return (0, 0);
    }
    let list: Vec<&Endpoint> = endpoints.iter().map(|(e, _)| *e).collect();
    let verdicts = Matcher::new(&list).join(&scan.calls);
    (verdicts.iter().filter(|v| matches!(v, Verdict::Endpoint(_))).count() as u32, verdicts.iter().filter(|v| **v == Verdict::Missing).count() as u32)
}

/// What calls an endpoint from the other repositories of the project.
pub fn endpoint_callers(endpoint: &Endpoint, backend: &Side, peers: &[Side]) -> Vec<EndpointCaller> {
    let Some(found) = &backend.found else { return Vec::new() };
    api_links::callers(found, &clients(peers)).remove(&endpoint.key()).unwrap_or_default()
}

/// The endpoints a screen's code requests, placed in the backends of the project.
pub fn screen_uses(own: &Side, screen: &str, peers: &[Side]) -> ScreenUses {
    let mut all: Vec<Side> = peers.to_vec();
    all.push(own.clone());
    let backends = backends(&all);
    let uses = own.calls.as_ref().map(|c| api_links::screen_uses(screen, &c.calls, &backends)).unwrap_or_default();
    ScreenUses { backends: backends.iter().filter(|b| b.path != own.path).count() as u32, scanning: own.scanning || own.calls.is_none() || peers.iter().any(|p| p.scanning), uses }
}

/// A connected repository with how its calls and endpoints meet this one's.
pub fn linked_view(own: &Side, peer: &Side, available: bool) -> LinkedRepoView {
    let (a, b) = (meet(own, peer), meet(peer, own));
    let screens = peer.calls.as_ref().map_or(0, |c| c.calls.iter().flat_map(|c| &c.screens).collect::<std::collections::BTreeSet<_>>().len() as u32);
    LinkedRepoView { path: peer.path.clone(), name: peer.name.clone(), available, scanning: peer.scanning, endpoints: peer.endpoints(), calls: peer.call_count(), matched: a.0 + b.0, missing: a.1 + b.1, screens }
}

/// What a change is looked at for.
#[derive(Clone, Debug)]
pub enum ImpactTarget {
    Feature(FeatureId),
    /// A thread of work collected outside Threadline.
    Thread(String),
    /// A branch, commit or `base..head`; the working folder when none.
    Ref(Option<String>),
}

struct Change {
    /// A folder holding the code after the change.
    dir: PathBuf,
    /// The folder is a copy made for this and is removed afterwards.
    temp: bool,
    base: String,
    changed: Vec<String>,
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::env::temp_dir().join(format!("threadline-impact-{}-{tag}-{nanos}", std::process::id()))
}

impl App {
    fn calls_cache<T>(&self, with: impl FnOnce(&mut CallsCache) -> T) -> Option<T> {
        self.inner.calls.lock().ok().map(|mut c| with(&mut c))
    }

    fn client_map(&self) -> FeatureMap {
        let maps = &self.inner.ports.maps;
        maps.read(self.repo()).ok().flatten().filter(|m| m.areas.iter().any(|a| !a.screens.is_empty())).unwrap_or_else(|| maps.draft(self.repo(), None, &self.scan_scope()))
    }

    /// The requests this repository's code makes, from memory or from what this Mac saved. A first look starts reading.
    pub fn client_calls(&self) -> Option<Arc<ClientScan>> {
        if let Some(Some(scan)) = self.calls_cache(|c| c.loaded.then(|| c.scan.clone())) {
            if scan.is_none() {
                self.start_call_scan();
            }
            return scan;
        }
        let saved = self.inner.ports.store.client_scan().ok().flatten().map(Arc::new);
        let scan = self
            .calls_cache(|c| {
                c.loaded = true;
                if c.scan.is_none() {
                    c.scan = saved;
                }
                c.scan.clone()
            })
            .flatten();
        if scan.is_none() {
            self.start_call_scan();
        }
        scan
    }

    fn start_call_scan(&self) {
        if self.calls_cache(|c| std::mem::replace(&mut c.scanning, true)) != Some(false) {
            return;
        }
        let app = self.clone();
        std::thread::spawn(move || {
            let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let ports = &app.inner.ports;
                let mut scan = ports.maps.scan_calls(app.repo(), &app.scan_scope(), &app.client_map());
                scan.head = ports.vcs.head(app.repo()).ok();
                scan.scanned_ms = ports.clock.now_ms();
                scan
            }));
            // Code Threadline can't read must not stop it: an empty reading at this commit stands until the code moves.
            let scan = read.unwrap_or_else(|_| ClientScan { head: app.inner.ports.vcs.head(app.repo()).ok(), scanned_ms: app.inner.ports.clock.now_ms(), ..ClientScan::default() });
            let _ = app.inner.ports.store.set_client_scan(&scan);
            app.calls_cache(|c| {
                c.scan = Some(Arc::new(scan));
                c.loaded = true;
                c.scanning = false;
                c.impacts.clear();
            });
        });
    }

    /// Reads the calls again when the repository moved to a commit that changed client code or the map.
    pub fn follow_calls(&self) {
        let ports = &self.inner.ports;
        let Some(scan) = self.calls_cache(|c| c.scan.clone()).flatten() else { return };
        let Ok(head) = ports.vcs.head(self.repo()) else { return };
        if scan.head.as_deref() == Some(head.as_str()) {
            return;
        }
        let touched = scan.head.as_ref().and_then(|old| ports.vcs.commits_since(self.repo(), old).ok()).map(|commits| commits.iter().any(|c| c.files.iter().any(|f| client_code(f))));
        if touched == Some(false) {
            let moved = ClientScan { head: Some(head), ..(*scan).clone() };
            let _ = ports.store.set_client_scan(&moved);
            self.calls_cache(|c| c.scan = Some(Arc::new(moved)));
            return;
        }
        self.start_call_scan();
    }

    /// Reads the calls again now.
    pub fn rescan_calls(&self) {
        self.start_call_scan();
    }

    pub fn link_side(&self) -> Side {
        let calls = self.client_calls();
        let found = self.domain_details();
        if found.is_none() {
            let _ = self.domains_view();
        }
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        let screens: HashMap<String, String> = map.areas.iter().flat_map(|a| a.screens.iter().map(|s| (s.id.clone(), s.name.clone()))).collect();
        let scanning = calls.is_none() || found.is_none() || self.calls_cache(|c| c.scanning).unwrap_or(false);
        Side { name: self.repo_name(), path: self.repo().to_string_lossy().into_owned(), found, calls, screens: Arc::new(screens), scanning }
    }

    fn change_for(&self, target: &ImpactTarget) -> AppResult<Option<Change>> {
        let vcs = &self.inner.ports.vcs;
        let repo = self.repo();
        let paths = |dir: &Path, base: &str| vcs.changed_files(dir, base).map(|f| f.into_iter().map(|c| c.path).collect::<Vec<_>>()).unwrap_or_default();
        let exported = |base: String, head: String| -> AppResult<Option<Change>> {
            let changed = vcs.changed_between(repo, &base, &head).unwrap_or_default();
            if changed.is_empty() {
                return Ok(None);
            }
            let dir = temp_dir("head");
            if vcs.export_tree(repo, &head, &dir).is_err() {
                let _ = std::fs::remove_dir_all(&dir);
                return Ok(None);
            }
            Ok(Some(Change { dir, temp: true, base, changed }))
        };
        match target {
            ImpactTarget::Feature(id) => {
                let Some(run) = self.load(id)?.last_run.filter(|r| Path::new(&r.worktree).exists()) else { return Ok(None) };
                let dir = PathBuf::from(&run.worktree);
                let changed = paths(&dir, &run.base);
                Ok(Some(Change { dir, temp: false, base: vcs.resolve(repo, &run.base).unwrap_or(run.base), changed }))
            }
            ImpactTarget::Ref(None) => {
                let Ok(base) = vcs.merge_base(repo, &self.default_upstream()) else { return Ok(None) };
                Ok(Some(Change { dir: repo.to_path_buf(), temp: false, changed: paths(repo, &base), base }))
            }
            ImpactTarget::Ref(Some(written)) => {
                if let Some((a, b)) = written.split_once("..") {
                    let b = if b.is_empty() { "HEAD" } else { b.trim_start_matches('.') };
                    return exported(vcs.resolve(repo, a)?, vcs.resolve(repo, b)?);
                }
                let head = vcs.resolve(repo, written)?;
                let base = vcs.merge_base_of(repo, &head, &self.default_upstream()).ok().filter(|b| *b != head);
                let base = match base {
                    Some(b) => b,
                    None => vcs.resolve(repo, &format!("{head}^"))?,
                };
                exported(base, head)
            }
            ImpactTarget::Thread(id) => {
                let detail = self.work_thread(id)?;
                let (Some(newest), Some(oldest)) = (detail.commits.first(), detail.commits.last()) else { return Ok(None) };
                let (Ok(head), Ok(base)) = (vcs.resolve(repo, &newest.sha), vcs.resolve(repo, &format!("{}^", oldest.sha))) else { return Ok(None) };
                exported(base, head)
            }
        }
    }

    /// The endpoints as they were at a commit, read from a copy of that commit's files.
    fn endpoints_at(&self, commit: &str) -> Option<Arc<Vec<Endpoint>>> {
        if let Some(Some(hit)) = self.calls_cache(|c| c.before.iter().find(|(sha, _)| sha == commit).map(|(_, e)| e.clone())) {
            return Some(hit);
        }
        let dir = temp_dir("base");
        let exported = self.inner.ports.vcs.export_tree(self.repo(), commit, &dir);
        let list = exported.ok().map(|()| Arc::new(self.inner.ports.maps.scan_domains(&dir, &self.scan_scope()).endpoints));
        let _ = std::fs::remove_dir_all(&dir);
        let list = list?;
        self.calls_cache(|c| {
            c.before.push((commit.to_string(), list.clone()));
            if c.before.len() > 4 {
                c.before.remove(0);
            }
        });
        Some(list)
    }

    /// What a change does across the project: endpoints it removes, moves or changes with the screens that call them, and
    /// calls it adds that no backend answers.
    pub fn impact(&self, target: &ImpactTarget, peers: &[Side], fresh: bool) -> AppResult<ImpactView> {
        let own = self.link_side();
        let applies = own.endpoints() > 0 || own.call_count() > 0;
        let checked: Vec<String> = peers.iter().map(|p| p.name.clone()).collect();
        let scanning = own.scanning || peers.iter().any(|p| p.scanning);
        let nothing = ImpactView { applies, checked: checked.clone(), scanning, ..ImpactView::default() };
        if !applies {
            return Ok(nothing);
        }
        let Some(change) = self.change_for(target)? else { return Ok(nothing) };
        let stamp = |s: &Side| format!("{}:{}", s.path, s.calls.as_ref().and_then(|c| c.head.clone()).unwrap_or_default());
        let key = format!("{target:?}|{}|{}|{}", change.base, change.changed.join(","), peers.iter().map(stamp).collect::<Vec<_>>().join(","));
        if !fresh
            && !change.temp
            && let Some(Some(hit)) = self.calls_cache(|c| c.impacts.get(&key).filter(|(at, _)| at.elapsed() < IMPACT_FRESH).map(|(_, v)| v.clone()))
        {
            return Ok(hit);
        }
        let ports = &self.inner.ports;
        let scope = self.scan_scope();
        let (mut changes, mut broken) = (Vec::new(), Vec::new());
        if own.endpoints() > 0 && change.changed.iter().any(|f| tl_core::domains::is_source(f)) {
            let before = self.endpoints_at(&change.base).unwrap_or_else(|| Arc::new(own.found.as_ref().map(|f| api_links::flat(f).into_iter().map(|(e, _)| e.clone()).collect()).unwrap_or_default()));
            let after = assemble(ports.maps.read_domains(self.repo()).ok().flatten().as_ref(), &ports.maps.scan_domains(&change.dir, &scope));
            (changes, broken) = api_links::backend_impact(&before, &after, &own.name, &clients(peers));
        }
        if own.call_count() > 0 && change.changed.iter().any(|f| client_code(f)) {
            let scan = ports.maps.scan_calls(&change.dir, &scope, &self.client_map());
            let client = ClientSide { name: &own.name, path: &own.path, scan: &scan, screens: &own.screens };
            broken.extend(api_links::client_impact(&client, &change.changed, &backends(peers)));
        }
        if change.temp {
            let _ = std::fs::remove_dir_all(&change.dir);
        }
        let view = ImpactView { base: Some(change.base.chars().take(7).collect()), screens: api_links::screens_reached(&changes, &broken), changes, broken, checked, scanning, applies };
        self.calls_cache(|c| {
            c.impacts.retain(|_, (at, _)| at.elapsed() < IMPACT_FRESH);
            c.impacts.insert(key, (Instant::now(), view.clone()));
        });
        Ok(view)
    }
}
