//! Puts the repositories of one project side by side: which of them calls which, and which others seem to belong.

use crate::repos::Repos;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_app::api_links::{linked_view, meet, Side};
use tl_core::api_links::{kinship, LinkSuggestion, LinksView};
use tl_core::domains::assemble;
use tl_core::ports::{FeatureMaps, Vcs};
use tl_core::t;

const CANDIDATES: usize = 10;

fn local(path: &str) -> bool {
    tl_core::remote::split_key(path).is_none() && Path::new(path).join(".git").exists()
}

/// A look at repositories that are not open, kept while each stays at the same commit.
#[derive(Default)]
pub struct Suggester {
    sides: Mutex<HashMap<String, (String, Side)>>,
    found: Mutex<HashMap<String, Vec<LinkSuggestion>>>,
    busy: Mutex<Vec<String>>,
}

impl Suggester {
    fn side(&self, maps: &tl_project::LocalMaps, path: &str) -> Side {
        let head = tl_git::GitCli.head(Path::new(path)).unwrap_or_default();
        if let Some(hit) = self.sides.lock().ok().and_then(|s| s.get(path).filter(|(h, _)| *h == head).map(|(_, side)| side.clone())) {
            return hit;
        }
        let dir = Path::new(path);
        let scope = tl_core::ScanScope::default();
        let scan = maps.scan_domains(dir, &scope);
        let map = maps.read(dir).ok().flatten().filter(|m| !m.areas.is_empty()).unwrap_or_else(|| maps.draft(dir, None, &scope));
        let calls = maps.scan_calls(dir, &scope, &map);
        let side = Side {
            name: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path: path.to_string(),
            found: Some(Arc::new(assemble(maps.read_domains(dir).ok().flatten().as_ref(), &scan))),
            calls: Some(Arc::new(calls)),
            screens: Arc::default(),
            scanning: false,
        };
        if let Ok(mut sides) = self.sides.lock() {
            sides.insert(path.to_string(), (head, side.clone()));
        }
        side
    }
}

fn suggestion(own: &Side, other: &Side) -> Option<LinkSuggestion> {
    let vcs = tl_git::GitCli;
    let remote = |p: &str| vcs.remote_url(Path::new(p));
    let (mine, theirs) = (remote(&own.path), remote(&other.path));
    let mut reasons = Vec::new();
    let (to_me, _) = meet(own, other);
    let (to_them, _) = meet(other, own);
    let name = &other.name;
    if to_me > 0 {
        let calls = other.call_count();
        reasons.push(t!("{to_me} of {name}’s {calls} API calls reach this repository’s endpoints", "{name}의 API 호출 {calls}개 중 {to_me}개가 이 저장소의 API로 와요"));
    }
    if to_them > 0 {
        let calls = own.call_count();
        reasons.push(t!("{to_them} of this repository’s {calls} API calls reach {name}’s endpoints", "이 저장소의 API 호출 {calls}개 중 {to_them}개가 {name}의 API로 가요"));
    }
    let kin = kinship((&own.name, mine.as_deref()), (name, theirs.as_deref()));
    let matched = to_me + to_them;
    let enough = if kin.is_empty() { matched >= 3 } else { matched >= 1 };
    reasons.extend(kin);
    enough.then(|| LinkSuggestion { path: other.path.clone(), name: name.clone(), reasons, matched, calls: if to_me > 0 { other.call_count() } else { own.call_count() } })
}

fn members(repos: &Repos, repo: &str) -> Vec<String> {
    let projects = repos.projects.list();
    tl_core::project::of_repo(&projects, repo).map(|p| p.repos.iter().filter(|r| r.as_str() != repo).cloned().collect()).unwrap_or_default()
}

/// The other repositories of the project that are on this Mac, opened so their code is read and followed.
pub fn peers(repos: &Repos, repo: &str) -> Vec<Side> {
    members(repos, repo).iter().filter(|p| local(p)).filter_map(|p| repos.get(p).ok()).map(|app| app.link_side()).collect()
}

pub fn view(repos: &Repos, repo: &str) -> Result<LinksView, String> {
    let app = repos.get(repo)?;
    let own = app.link_side();
    let projects = repos.projects.list();
    let project = tl_core::project::of_repo(&projects, repo).cloned();
    let linked: Vec<_> = members(repos, repo)
        .iter()
        .map(|p| match local(p).then(|| repos.get(p).ok()).flatten() {
            Some(peer) => linked_view(&own, &peer.link_side(), true),
            None => tl_core::api_links::LinkedRepoView { path: p.clone(), name: p.rsplit('/').next().unwrap_or(p).to_string(), ..Default::default() },
        })
        .collect();
    let taken: Vec<String> = projects.iter().flat_map(|p| p.repos.iter().cloned()).collect();
    let candidates: Vec<String> = repos.recent().into_iter().map(|r| r.path).filter(|p| p != repo && local(p) && !taken.contains(p)).take(CANDIDATES).collect();
    let suggester = repos.suggester.clone();
    let key = format!("{repo}|{}|{}", own.scanning, candidates.join("|"));
    let known = suggester.found.lock().ok().and_then(|f| f.get(&key).cloned());
    let suggesting = known.is_none() && !candidates.is_empty();
    let waiting = own.scanning && !candidates.is_empty();
    if suggesting && !own.scanning && suggester.busy.lock().map(|mut b| if b.contains(&key) { false } else { b.push(key.clone()); true }).unwrap_or(false) {
        let (maps, own) = (repos.maps(), own.clone());
        std::thread::spawn(move || {
            let found: Vec<LinkSuggestion> = candidates.iter().filter_map(|p| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| suggestion(&own, &suggester.side(&maps, p)))).ok().flatten()).collect();
            if let Ok(mut f) = suggester.found.lock() {
                f.insert(key.clone(), found);
            }
            if let Ok(mut b) = suggester.busy.lock() {
                b.retain(|k| *k != key);
            }
        });
    }
    Ok(LinksView { project, own: linked_view(&Side::default(), &own, true), repos: linked, suggestions: known.unwrap_or_default(), suggesting: suggesting || waiting })
}
