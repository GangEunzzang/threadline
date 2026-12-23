use crate::ids::FeatureId;
use crate::map::{FeatureMap, MapArea, MapScreen};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A commit on the repository, or a feature that shipped, that changed the app's files.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ChangeCause {
    /// A short commit id, when the change came as a commit.
    pub commit: Option<String>,
    pub feature: Option<FeatureId>,
    pub title: String,
    /// When Threadline saw the change; a run started later checked it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

impl ChangeCause {
    fn same(&self, other: &ChangeCause) -> bool {
        (self.commit.is_some() && self.commit == other.commit) || (self.feature.is_some() && self.feature == other.feature)
    }
}

/// `FEAT-12: Cart coupons` or `Merge FEAT-12: …` → FEAT-12, the subjects Threadline's own ship writes.
pub fn feature_in_subject(subject: &str) -> Option<FeatureId> {
    let s = subject.trim();
    let s = s.strip_prefix("Merge ").unwrap_or(s);
    let (id, _) = s.split_once(':')?;
    let n: u32 = id.strip_prefix("FEAT-")?.parse().ok()?;
    Some(FeatureId::from_number(n))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MapChangeKind {
    Added,
    Removed,
    OutOfDate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapChange {
    pub kind: MapChangeKind,
    pub screen: String,
    pub name: String,
    pub route: String,
    pub area: String,
    pub causes: Vec<ChangeCause>,
}

/// One time the map followed the code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MapUpdate {
    pub id: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    /// What moved: commits on the branch, or a feature that shipped.
    pub causes: Vec<ChangeCause>,
    pub changes: Vec<MapChange>,
    pub undone: bool,
    /// The person closed its note.
    pub seen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RepairState {
    /// The agent is updating the journey in its feature folder.
    Building,
    /// The journey runs again in the feature folder.
    Checking,
    /// The updated journey passes; the fix waits in its feature to ship.
    Passed,
    /// Still failing, or the agent stopped: left for a person to review.
    Failed,
}

/// An agent asked to update a journey that broke after the app changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct JourneyRepair {
    pub screen: String,
    pub feature: FeatureId,
    /// The failing run that started it.
    pub failed_run: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    pub state: RepairState,
    /// The run of the updated journey.
    pub run: Option<String>,
    pub auto: bool,
}

/// What this Mac remembers about the map following the code. Kept out of the repository.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LivingMap {
    /// The commit the map last followed.
    #[serde(default)]
    pub head: Option<String>,
    /// Routes the last draft found, so a route that disappears can be told from one never drafted.
    #[serde(default)]
    pub routes: Vec<String>,
    /// The files the last draft found behind each route, so a screen follows its file when it moves.
    #[serde(default)]
    pub drawn: BTreeMap<String, Vec<String>>,
    /// Oldest first.
    #[serde(default)]
    pub updates: Vec<MapUpdate>,
    #[serde(default)]
    pub stale: BTreeMap<String, Vec<ChangeCause>>,
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub repairs: Vec<JourneyRepair>,
    /// With one map for every branch: screens the code checked out doesn't have, whole, until a branch has them again.
    #[serde(default)]
    pub aside: Vec<Aside>,
    /// Commits that changed something and are on another branch than the one checked out.
    #[serde(default)]
    pub away: Vec<String>,
    /// Screens a person kept though their route is gone.
    #[serde(default)]
    pub kept: Vec<String>,
    /// Routes a person took off the map again by undoing the update that added them.
    #[serde(default)]
    pub left_out: Vec<String>,
}

/// A screen set aside, with where it was: its area, its place in it, and the screens that hang under it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Aside {
    pub area: String,
    /// The area's place among the areas.
    pub area_at: usize,
    pub at: usize,
    pub screen: MapScreen,
    #[serde(default)]
    pub children: Vec<String>,
}

/// Whether every one of these commits was already looked at in an earlier update.
pub fn seen_before<'a>(causes: &[ChangeCause], earlier: impl Iterator<Item = &'a [ChangeCause]>) -> bool {
    let known: std::collections::HashSet<&str> = earlier.flatten().filter_map(|c| c.commit.as_deref()).collect();
    !causes.is_empty() && causes.iter().all(|c| c.commit.as_deref().is_some_and(|id| known.contains(id)))
}

/// Whether these commits include every one of an earlier update's, as merging a branch looked at before does.
pub fn covers(causes: &[ChangeCause], earlier: &[ChangeCause]) -> bool {
    !earlier.is_empty() && earlier.iter().all(|c| c.commit.is_some() && causes.iter().any(|x| x.commit == c.commit))
}

/// Whether what is said to come from these causes is on another branch: each is a commit, and none is checked out.
pub fn all_away(causes: &[ChangeCause], away: &[String]) -> bool {
    !causes.is_empty() && causes.iter().all(|c| c.commit.as_ref().is_some_and(|id| away.contains(id)))
}

const KEEP_UPDATES: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ScreenMark {
    New,
    Removed,
}

/// How the map follows the code here: its updates and the journey repairs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LivingView {
    /// Whether the map follows the code in this repository.
    pub follows: bool,
    /// Updates not undone, newest first.
    pub updates: Vec<MapUpdate>,
    /// Journey repairs, newest first.
    pub repairs: Vec<JourneyRepair>,
    /// Repairs start by themselves when an out-of-date screen fails.
    pub auto_repair: bool,
}

pub fn normal_route(route: &str) -> String {
    let r = route.trim();
    if r.len() > 1 { r.trim_end_matches('/').to_string() } else { r.to_string() }
}

/// The saved map with what the new draft found merged in, and what changed. Hand-written screens and journeys stay.
pub struct Merged {
    pub map: FeatureMap,
    pub changes: Vec<MapChange>,
    pub routes: Vec<String>,
    pub drawn: BTreeMap<String, Vec<String>>,
}

/// The routes of a draft and the files behind each.
pub fn drawn(drafted: &FeatureMap) -> BTreeMap<String, Vec<String>> {
    drafted.areas.iter().flat_map(|a| &a.screens).map(|s| (normal_route(&s.route), s.files.clone())).collect()
}

/// The files of a saved screen after its page moved: what the last draft found gives way to what this one found, and
/// files a person added stay. With no last draft to tell them apart, a screen nobody wrote on takes the draft's.
fn refiled(s: &MapScreen, was: Option<&Vec<String>>, now: &[String]) -> Option<Vec<String>> {
    let by_hand = s.locked || s.journeys.iter().any(|j| !j.steps.is_empty());
    let files = match was {
        Some(was) if was.as_slice() != now && was.iter().any(|f| s.files.contains(f)) => now.iter().chain(s.files.iter().filter(|f| !was.contains(f) && !now.contains(f))).cloned().collect(),
        None if !by_hand => now.to_vec(),
        _ => return None,
    };
    (files != s.files).then_some(files)
}

/// `before` are the routes the last draft found; with none, this draft only becomes the starting point. `was` are the
/// files it found behind them. `changed` pairs each cause with the files it touched.
pub fn merge(saved: &FeatureMap, drafted: &FeatureMap, before: &[String], was: &BTreeMap<String, Vec<String>>, changed: &[(ChangeCause, Vec<String>)]) -> Merged {
    let mut map = saved.clone();
    let mut changes = Vec::new();
    let mut routes: Vec<String> = drafted.areas.iter().flat_map(|a| &a.screens).map(|s| normal_route(&s.route)).collect();
    routes.sort();
    routes.dedup();
    let now = drawn(drafted);
    let mut left: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in map.areas.iter_mut().flat_map(|a| a.screens.iter_mut()) {
        let route = normal_route(&s.route);
        if let Some(files) = now.get(&route).and_then(|n| refiled(s, was.get(&route), n)) {
            left.insert(s.id.clone(), std::mem::replace(&mut s.files, files));
        }
    }
    let saved_route = |m: &FeatureMap, r: &str| m.areas.iter().flat_map(|a| &a.screens).any(|s| normal_route(&s.route) == r);
    let mut added: Vec<String> = Vec::new();
    if !before.is_empty() {
        for area in &drafted.areas {
            for s in &area.screens {
                let r = normal_route(&s.route);
                if before.contains(&r) || saved_route(&map, &r) {
                    continue;
                }
                let mut screen = s.clone();
                let taken = |id: &str| map.areas.iter().flat_map(|a| &a.screens).any(|x| x.id == id);
                if taken(&screen.id) {
                    let base = screen.id.clone();
                    screen.id = (2..).map(|n| format!("{base}-{n}")).find(|id| !taken(id)).unwrap_or(base);
                }
                let causes = causes_for(&screen, changed);
                let parent_route = s.parent.as_ref().and_then(|p| drafted.areas.iter().flat_map(|a| &a.screens).find(|x| &x.id == p)).map(|x| normal_route(&x.route));
                screen.parent = parent_route.and_then(|pr| map.areas.iter().flat_map(|a| &a.screens).find(|x| normal_route(&x.route) == pr).map(|x| x.id.clone()));
                let home = area_for(&map, &r, screen.parent.as_deref()).unwrap_or_else(|| area.name.clone());
                changes.push(MapChange { kind: MapChangeKind::Added, screen: screen.id.clone(), name: screen.name.clone(), route: screen.route.clone(), area: home.clone(), causes });
                added.push(screen.id.clone());
                match map.areas.iter_mut().find(|a| a.name == home) {
                    Some(a) => a.screens.push(screen),
                    None => map.areas.push(MapArea { name: home, screens: vec![screen] }),
                }
            }
        }
        for area in &map.areas {
            for s in &area.screens {
                let r = normal_route(&s.route);
                if before.contains(&r) && !routes.contains(&r) {
                    changes.push(MapChange { kind: MapChangeKind::Removed, screen: s.id.clone(), name: s.name.clone(), route: s.route.clone(), area: area.name.clone(), causes: causes_for(s, changed) });
                }
            }
        }
    }
    for area in &map.areas {
        for s in &area.screens {
            if added.contains(&s.id) || changes.iter().any(|c| c.screen == s.id) {
                continue;
            }
            // A file that moved away changed the screen as much as the one it moved to; a router's own file, which a
            // screen no longer names, did not.
            let mut whole = s.clone();
            whole.files.extend(left.get(&s.id).into_iter().flatten().filter(|_| was.contains_key(&normal_route(&s.route))).cloned());
            let causes = causes_for(&whole, changed);
            if !causes.is_empty() {
                changes.push(MapChange { kind: MapChangeKind::OutOfDate, screen: s.id.clone(), name: s.name.clone(), route: s.route.clone(), area: area.name.clone(), causes });
            }
        }
    }
    Merged { map, changes, routes, drawn: now }
}

/// A fresh draft laid over the saved map: saved ids and written journeys stay, screens a person named, placed or wrote
/// journeys for keep their name and area, and those with no route in the code stay too.
pub fn redraft(saved: &FeatureMap, drafted: &FeatureMap) -> FeatureMap {
    let saved_screens: Vec<(&str, &MapScreen)> = saved.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a.name.as_str(), s))).collect();
    let find = |route: &str| saved_screens.iter().find(|(_, s)| normal_route(&s.route) == route).copied();
    let mut ids: BTreeMap<String, String> = BTreeMap::new();
    for s in drafted.areas.iter().flat_map(|a| &a.screens) {
        if let Some((_, old)) = find(&normal_route(&s.route)) {
            ids.insert(s.id.clone(), old.id.clone());
        }
    }
    let mut out: Vec<MapArea> = Vec::new();
    let push = |out: &mut Vec<MapArea>, area: &str, screen: MapScreen| match out.iter_mut().find(|a| a.name == area) {
        Some(a) => a.screens.push(screen),
        None => out.push(MapArea { name: area.to_string(), screens: vec![screen] }),
    };
    let mut kept: Vec<String> = Vec::new();
    for area in &drafted.areas {
        for s in &area.screens {
            let mut screen = s.clone();
            screen.id = ids.get(&s.id).cloned().unwrap_or_else(|| s.id.clone());
            screen.parent = s.parent.as_ref().map(|p| ids.get(p).cloned().unwrap_or_else(|| p.clone()));
            let mut home = area.name.clone();
            if let Some((saved_area, old)) = find(&normal_route(&s.route)) {
                kept.push(old.id.clone());
                if old.journeys.iter().any(|j| !j.steps.is_empty()) || screen.journeys.is_empty() {
                    screen.journeys = old.journeys.clone();
                }
                if old.locked || old.journeys.iter().any(|j| !j.steps.is_empty()) {
                    screen.name = old.name.clone();
                    screen.locked = old.locked;
                    home = saved_area.to_string();
                }
            }
            push(&mut out, &home, screen);
        }
    }
    for (area, s) in &saved_screens {
        if !kept.contains(&s.id) && (s.locked || s.journeys.iter().any(|j| !j.steps.is_empty())) {
            push(&mut out, area, (*s).clone());
        }
    }
    let taken: Vec<String> = out.iter().flat_map(|a| a.screens.iter().map(|s| s.id.clone())).collect();
    for a in out.iter_mut() {
        for s in a.screens.iter_mut() {
            if s.parent.as_ref().is_some_and(|p| !taken.contains(p)) {
                s.parent = None;
            }
        }
    }
    FeatureMap { areas: out }
}

/// `/products/:id/reviews` → `products`; none for `/` or a route that starts with a parameter.
fn first_segment(route: &str) -> Option<&str> {
    let first = route.split('/').find(|p| !p.is_empty() && !(p.starts_with('(') && p.ends_with(')')))?;
    let first = first.strip_suffix(".html").unwrap_or(first);
    (!first.starts_with([':', '['])).then_some(first)
}

/// The saved area of the screen's parent, else the one whose screens already live under the route's first segment.
fn area_for(map: &FeatureMap, route: &str, parent: Option<&str>) -> Option<String> {
    if let Some(a) = parent.and_then(|p| map.areas.iter().find(|a| a.screens.iter().any(|s| s.id == p))) {
        return Some(a.name.clone());
    }
    let seg = first_segment(route)?;
    map.areas.iter().find(|a| a.screens.iter().any(|s| first_segment(&normal_route(&s.route)) == Some(seg))).map(|a| a.name.clone())
}

fn causes_for(s: &MapScreen, changed: &[(ChangeCause, Vec<String>)]) -> Vec<ChangeCause> {
    let mut out: Vec<ChangeCause> = Vec::new();
    for (cause, files) in changed {
        if files.iter().any(|f| s.touches(f)) && !out.iter().any(|c| c.same(cause)) {
            out.push(cause.clone());
        }
    }
    out
}

impl LivingMap {
    /// Takes screens the code had and this branch doesn't off the map, whole, for when a branch has them again.
    pub fn set_aside(&mut self, map: &mut FeatureMap, now: &BTreeMap<String, Vec<String>>) {
        let gone: Vec<String> = map.areas.iter().flat_map(|a| &a.screens).filter(|s| {
            let r = normal_route(&s.route);
            self.routes.contains(&r) && !now.contains_key(&r) && !self.kept.contains(&s.id)
        }).map(|s| s.id.clone()).collect();
        for id in gone {
            self.put_aside(map, &id);
        }
        self.settle_parents(map);
    }

    /// Takes one screen off the map and keeps it.
    pub fn put_aside(&mut self, map: &mut FeatureMap, id: &str) {
        for (area_at, a) in map.areas.iter_mut().enumerate() {
            if let Some(at) = a.screens.iter().position(|s| s.id == id) {
                let screen = a.screens.remove(at);
                self.aside.retain(|x| x.screen.id != screen.id && normal_route(&x.screen.route) != normal_route(&screen.route));
                self.aside.push(Aside { area: a.name.clone(), area_at, at, screen, children: Vec::new() });
                break;
            }
        }
        map.areas.retain(|a| !a.screens.is_empty());
        self.settle_parents(map);
    }

    /// Puts back the screens this code has again, where they were and as they were. Returns their ids.
    pub fn bring_back(&mut self, map: &mut FeatureMap, now: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        let (back, rest): (Vec<Aside>, Vec<Aside>) = std::mem::take(&mut self.aside).into_iter().partition(|x| now.contains_key(&normal_route(&x.screen.route)));
        self.aside = rest;
        let mut ids = Vec::new();
        // The last one set aside goes back first, so each place still means what it did.
        for x in back.into_iter().rev() {
            let on = |m: &FeatureMap, f: &dyn Fn(&MapScreen) -> bool| m.areas.iter().flat_map(|a| &a.screens).any(f);
            if on(map, &|s| s.id == x.screen.id || normal_route(&s.route) == normal_route(&x.screen.route)) {
                continue;
            }
            ids.push(x.screen.id.clone());
            for s in map.areas.iter_mut().flat_map(|a| a.screens.iter_mut()).filter(|s| s.parent.is_none() && x.children.contains(&s.id)) {
                s.parent = Some(x.screen.id.clone());
            }
            match map.areas.iter_mut().find(|a| a.name == x.area) {
                Some(a) => a.screens.insert(x.at.min(a.screens.len()), x.screen),
                None => map.areas.insert(x.area_at.min(map.areas.len()), MapArea { name: x.area, screens: vec![x.screen] }),
            }
        }
        self.settle_parents(map);
        ids
    }

    /// A screen whose parent is set aside hangs under nothing until the parent is back.
    fn settle_parents(&mut self, map: &mut FeatureMap) {
        let ids: Vec<String> = map.areas.iter().flat_map(|a| a.screens.iter().map(|s| s.id.clone())).collect();
        for s in map.areas.iter_mut().flat_map(|a| a.screens.iter_mut()) {
            if let Some(p) = s.parent.clone().filter(|p| !ids.contains(p))
                && let Some(x) = self.aside.iter_mut().find(|x| x.screen.id == p)
            {
                if !x.children.contains(&s.id) {
                    x.children.push(s.id.clone());
                }
                s.parent = None;
            }
        }
    }

    pub fn record(&mut self, at_ms: i64, causes: Vec<ChangeCause>, changes: Vec<MapChange>) -> Option<&MapUpdate> {
        if changes.is_empty() {
            return None;
        }
        for c in &changes {
            match c.kind {
                MapChangeKind::Added => push_once(&mut self.added, &c.screen),
                MapChangeKind::Removed => push_once(&mut self.removed, &c.screen),
                MapChangeKind::OutOfDate => {}
            }
            if c.kind == MapChangeKind::OutOfDate {
                let list = self.stale.entry(c.screen.clone()).or_default();
                for cause in &c.causes {
                    if !list.iter().any(|x| x.same(cause)) {
                        list.push(ChangeCause { at_ms, ..cause.clone() });
                    }
                }
            }
        }
        let id = self.updates.last().map_or(1, |u| u.id + 1);
        self.updates.push(MapUpdate { id, at_ms, causes, changes, undone: false, seen: false });
        if self.updates.len() > KEEP_UPDATES {
            let extra = self.updates.len() - KEEP_UPDATES;
            self.updates.drain(..extra);
        }
        self.updates.last()
    }

    /// Takes an update back: its new screens leave the map, its flags and out-of-date marks go.
    pub fn undo(&mut self, id: u32, map: &mut FeatureMap) -> Result<MapUpdate, UndoError> {
        let i = self.updates.iter().position(|u| u.id == id).ok_or(UndoError::Gone)?;
        if self.updates[i].undone {
            return Err(UndoError::Already);
        }
        let update = self.updates[i].clone();
        for c in &update.changes {
            match c.kind {
                MapChangeKind::Added => {
                    for a in map.areas.iter_mut() {
                        a.screens.retain(|s| s.id != c.screen);
                    }
                    map.areas.retain(|a| !a.screens.is_empty());
                    self.added.retain(|s| s != &c.screen);
                    self.left_out.push(normal_route(&c.route));
                }
                MapChangeKind::Removed => self.removed.retain(|s| s != &c.screen),
                MapChangeKind::OutOfDate => {}
            }
            if let Some(list) = self.stale.get_mut(&c.screen) {
                list.retain(|x| !c.causes.iter().any(|cause| cause.same(x)));
                if list.is_empty() {
                    self.stale.remove(&c.screen);
                }
            }
        }
        self.updates[i].undone = true;
        self.updates[i].seen = true;
        Ok(update)
    }

    pub fn mark(&self, screen: &str) -> Option<ScreenMark> {
        if self.removed.iter().any(|s| s == screen) {
            Some(ScreenMark::Removed)
        } else if self.added.iter().any(|s| s == screen) {
            Some(ScreenMark::New)
        } else {
            None
        }
    }

    /// What changed a screen since its last passing run, which started at `passed_ms`.
    pub fn out_of_date(&self, screen: &str, passed_ms: Option<i64>) -> Vec<ChangeCause> {
        self.stale.get(screen).map(|list| list.iter().filter(|c| passed_ms.is_none_or(|p| c.at_ms > p) && !all_away(std::slice::from_ref(c), &self.away)).cloned().collect()).unwrap_or_default()
    }

    /// A passing run that started after the changes clears them, and a new screen stops being new.
    pub fn passed(&mut self, screen: &str, started_ms: i64) {
        if let Some(list) = self.stale.get_mut(screen) {
            // A pass here says nothing about a change that is on another branch.
            list.retain(|c| c.at_ms > started_ms || all_away(std::slice::from_ref(c), &self.away));
            if list.is_empty() {
                self.stale.remove(screen);
            }
        }
        self.added.retain(|s| s != screen);
    }

    /// A screen leaves the map: its marks go with it.
    pub fn forget(&mut self, screen: &str) {
        self.removed.retain(|s| s != screen);
        self.added.retain(|s| s != screen);
        self.stale.remove(screen);
    }

    pub fn repair_for(&self, screen: &str) -> Option<&JourneyRepair> {
        self.repairs.iter().rev().find(|r| r.screen == screen)
    }

    pub fn view(&self, follows: bool, auto_repair: bool) -> LivingView {
        LivingView {
            follows,
            updates: self.updates.iter().rev().filter(|u| !u.undone && !all_away(&u.causes, &self.away)).cloned().collect(),
            repairs: self.repairs.iter().rev().cloned().collect(),
            auto_repair,
        }
    }
}

/// Where the repository's own checkout stands against the branch it should be on, before map runs test it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CheckoutView {
    /// None when detached.
    pub branch: Option<String>,
    /// What it is compared with, such as `origin/main`; none when there's nothing to compare with.
    pub against: Option<String>,
    pub behind: u32,
    /// Uncommitted changes to tracked files: Threadline won't update the checkout.
    pub dirty: bool,
    /// The remote couldn't be reached; `behind` counts from the last fetch.
    pub offline: bool,
}

fn push_once(list: &mut Vec<String>, id: &str) {
    if !list.iter().any(|s| s == id) {
        list.push(id.to_string());
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum UndoError {
    Gone,
    Already,
}

fn day(ms: i64) -> String {
    let (y, m, d) = crate::automation::civil(ms.div_euclid(86_400_000));
    format!("{y}-{m:02}-{d:02}")
}

fn cause_text(c: &ChangeCause) -> String {
    match (&c.feature, &c.commit) {
        (Some(f), _) if !c.title.contains(f.as_str()) => format!("{f} {}", c.title),
        (_, Some(commit)) => format!("`{commit}` {}", c.title),
        _ => c.title.clone(),
    }
}

/// One entry of `threadline/map-changelog.md`.
pub fn changelog_entry(u: &MapUpdate, korean: bool) -> String {
    let mut out = format!("## {} · {}\n\n", day(u.at_ms), if u.undone { if korean { "되돌림" } else { "Undone" } } else if korean { "지도 갱신" } else { "Map updated" });
    if !u.causes.is_empty() {
        let list: Vec<String> = u.causes.iter().take(8).map(cause_text).collect();
        let more = u.causes.len().saturating_sub(8);
        out.push_str(&format!("{} {}{}\n\n", if korean { "원인:" } else { "From" }, list.join(", "), if more > 0 { format!(" +{more}") } else { String::new() }));
    }
    for c in &u.changes {
        let label = match (c.kind, korean) {
            (MapChangeKind::Added, false) => "New screen",
            (MapChangeKind::Added, true) => "새 화면",
            (MapChangeKind::Removed, false) => "Route gone",
            (MapChangeKind::Removed, true) => "사라진 경로",
            (MapChangeKind::OutOfDate, false) => "Out of date",
            (MapChangeKind::OutOfDate, true) => "확인 필요",
        };
        out.push_str(&format!("- {label}: {} (`{}`)\n", c.name, c.route));
    }
    out.push('\n');
    out
}

/// A journey a feature added or changed on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct JourneyNote {
    pub screen: String,
    pub journey: String,
    pub added: bool,
}

/// Journeys in `after` that are new or different from `before`.
pub fn journey_changes(before: &FeatureMap, after: &FeatureMap) -> Vec<JourneyNote> {
    let mut out = Vec::new();
    for s in after.areas.iter().flat_map(|a| &a.screens) {
        let old = before.areas.iter().flat_map(|a| &a.screens).find(|x| x.id == s.id);
        for j in &s.journeys {
            match old.and_then(|o| o.journeys.iter().find(|x| x.name == j.name)) {
                None => out.push(JourneyNote { screen: s.name.clone(), journey: j.name.clone(), added: true }),
                Some(o) if o != j => out.push(JourneyNote { screen: s.name.clone(), journey: j.name.clone(), added: false }),
                Some(_) => {}
            }
        }
    }
    out
}

pub const DOC_START: &str = "<!-- threadline:feature -->";
pub const DOC_END: &str = "<!-- /threadline:feature -->";

/// The short per-feature doc written when a feature ships: what changed, screens, decisions and journeys.
pub fn feature_doc(f: &crate::FeatureView, at_ms: i64, summary: &str, screens: &[(String, String)], journeys: &[JourneyNote], korean: bool) -> String {
    let h = |en: &str, ko: &str| if korean { ko.to_string() } else { en.to_string() };
    let mut out = format!("{DOC_START}\n# {} ({})\n\n{} {}\n\n", f.title, f.id, h("Shipped", "출시"), day(at_ms));
    let about = crate::release::summary(&f.spec, &f.title);
    let what = if summary.trim().is_empty() { about } else { summary.trim().to_string() };
    if !what.is_empty() {
        out.push_str(&format!("## {}\n\n{what}\n\n", h("What changed", "바뀐 점")));
    }
    if !f.files.is_empty() {
        let shown: Vec<String> = f.files.iter().take(12).map(|c| format!("`{}`", c.path)).collect();
        let more = f.files.len().saturating_sub(12);
        out.push_str(&format!("{}: {}{}\n\n", h("Files", "파일"), shown.join(", "), if more > 0 { format!(" +{more}") } else { String::new() }));
    }
    if !screens.is_empty() {
        out.push_str(&format!("## {}\n\n", h("Screens", "화면")));
        for (name, route) in screens {
            out.push_str(&format!("- {name} (`{route}`)\n"));
        }
        out.push('\n');
    }
    let decided = crate::release::decisions(&f.spec);
    if !decided.is_empty() {
        out.push_str(&format!("## {}\n\n", h("Decisions", "결정")));
        for d in decided {
            out.push_str(&format!("- {d}\n"));
        }
        out.push('\n');
    }
    if !journeys.is_empty() || !f.screen_checks.is_empty() {
        out.push_str(&format!("## {}\n\n", h("Journeys", "사용 흐름")));
        for j in journeys {
            out.push_str(&format!("- {} · {} ({})\n", j.screen, j.journey, if j.added { h("added", "추가") } else { h("updated", "수정") }));
        }
        for c in f.screen_checks.iter().filter(|c| !c.stale) {
            out.push_str(&format!("- {} {}: {}/{}\n", c.name, if c.passed { h("passed", "통과") } else { h("failed", "실패") }, c.steps_passed, c.steps));
        }
        out.push('\n');
    }
    out.push_str(DOC_END);
    out.push('\n');
    out
}

/// Puts the generated part into an existing doc, keeping what people wrote around it.
pub fn splice_doc(existing: Option<&str>, generated: &str) -> String {
    let Some(text) = existing.filter(|t| !t.trim().is_empty()) else { return generated.to_string() };
    match (text.find(DOC_START), text.find(DOC_END)) {
        (Some(a), Some(b)) if b > a => format!("{}{}{}", &text[..a], generated.trim_end(), &text[b + DOC_END.len()..]),
        _ => format!("{}\n\n{generated}", text.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Journey;

    fn screen(id: &str, route: &str, files: &[&str]) -> MapScreen {
        MapScreen { id: id.into(), name: id.to_uppercase(), route: route.into(), files: files.iter().map(|f| f.to_string()).collect(), journeys: vec![Journey { name: format!("{id} works"), ..Journey::default() }], ..MapScreen::default() }
    }

    fn map(screens: Vec<MapScreen>) -> FeatureMap {
        FeatureMap { areas: vec![MapArea { name: "Shop".into(), screens }] }
    }

    #[test]
    fn drafting_again_keeps_what_a_person_named_placed_or_wrote() {
        let mut renamed = screen("cart-1", "/cart", &["src/cart.tsx"]);
        renamed.name = "Basket".into();
        renamed.locked = true;
        let mut written = screen("help", "/help", &[]);
        written.journeys[0].steps = vec!["open it".into()];
        let saved = FeatureMap { areas: vec![MapArea { name: "Checkout".into(), screens: vec![renamed] }, MapArea { name: "Shop".into(), screens: vec![screen("orders", "/orders", &[]), written] }] };
        let mut detail = screen("orders-id", "/orders/:id", &[]);
        detail.parent = Some("orders".into());
        let drafted = FeatureMap {
            areas: vec![
                MapArea { name: "Cart".into(), screens: vec![MapScreen { journeys: vec![], ..screen("cart", "/cart", &["src/cart.tsx"]) }] },
                MapArea { name: "Orders".into(), screens: vec![screen("orders", "/orders", &[]), detail] },
            ],
        };
        let out = redraft(&saved, &drafted);
        let rows: Vec<(&str, &str, &str, Option<&str>, bool)> = out.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a.name.as_str(), s.id.as_str(), s.name.as_str(), s.parent.as_deref(), s.locked))).collect();
        assert_eq!(
            rows,
            vec![("Checkout", "cart-1", "Basket", None, true), ("Orders", "orders", "ORDERS", None, false), ("Orders", "orders-id", "ORDERS-ID", Some("orders"), false), ("Shop", "help", "HELP", None, false)]
        );
        assert_eq!(out.areas[0].screens[0].journeys[0].name, "cart-1 works", "a draft with no journeys keeps the saved ones");
    }

    fn cause(commit: &str, at: i64) -> ChangeCause {
        ChangeCause { commit: Some(commit.into()), feature: feature_in_subject(commit), title: format!("commit {commit}"), at_ms: at }
    }

    #[test]
    fn merges_new_routes_flags_removed_ones_and_marks_changed_screens() {
        let mut home = screen("home", "/", &["index.html"]);
        home.journeys[0].steps = vec!["by hand".into()];
        let saved = map(vec![home.clone(), screen("help", "/help.html", &["help.html"]), screen("cart", "/cart", &["src/cart.js"])]);
        let drafted = map(vec![screen("home", "/", &["index.html"]), screen("about", "/about.html/", &["about.html"]), screen("cart", "/cart", &["src/cart.js"])]);
        let first = merge(&saved, &drafted, &[], &drawn(&saved), &[]);
        assert!(first.changes.is_empty(), "the first draft is only the starting point");
        assert_eq!(first.routes, vec!["/", "/about.html", "/cart"]);

        let before = vec!["/".to_string(), "/help.html".to_string(), "/cart".to_string()];
        let changed = vec![(cause("abc1234", 5), vec!["src/cart.js".to_string(), "about.html".to_string()])];
        let m = merge(&saved, &drafted, &before, &drawn(&saved), &changed);
        let kinds: Vec<(MapChangeKind, &str)> = m.changes.iter().map(|c| (c.kind, c.screen.as_str())).collect();
        assert_eq!(kinds, vec![(MapChangeKind::Added, "about"), (MapChangeKind::Removed, "help"), (MapChangeKind::OutOfDate, "cart")]);
        assert_eq!(m.changes[0].causes.len(), 1, "the new screen knows the commit that brought it");
        assert_eq!(m.map.areas[0].screens.len(), 4, "the removed screen stays, flagged");
        assert_eq!(m.map.areas[0].screens[0], home, "hand-written journeys are kept");
    }

    #[test]
    fn a_new_screen_gets_a_free_id_and_its_own_area() {
        let saved = map(vec![screen("about", "/about", &["a.tsx"])]);
        let mut drafted = map(vec![screen("about", "/about", &["a.tsx"])]);
        drafted.areas.push(MapArea { name: "Admin".into(), screens: vec![screen("about", "/admin/about", &["b.tsx"])] });
        let m = merge(&saved, &drafted, &["/about".into()], &drawn(&saved), &[]);
        assert_eq!(m.changes.len(), 1);
        assert_eq!(m.changes[0].screen, "about-2");
        assert_eq!(m.map.areas[1].name, "Admin");
    }

    #[test]
    fn a_new_screen_joins_the_area_that_already_holds_its_route() {
        let saved = FeatureMap { areas: vec![MapArea { name: "Shop".into(), screens: vec![screen("products", "/products", &["p.tsx"]), screen("product", "/products/:id", &["d.tsx"])] }, MapArea { name: "Account".into(), screens: vec![screen("signin", "/signin", &["s.tsx"])] }] };
        let mut drafted = saved.clone();
        drafted.areas.push(MapArea { name: "Products".into(), screens: vec![screen("reviews", "/products/:id/reviews", &["r.tsx"])] });
        drafted.areas.push(MapArea { name: "Wishlist".into(), screens: vec![screen("wishlist", "/wishlist.html", &["wishlist.html"])] });
        let before = vec!["/products".to_string(), "/products/:id".to_string(), "/signin".to_string()];
        let m = merge(&saved, &drafted, &before, &drawn(&saved), &[]);
        let added: Vec<(&str, &str)> = m.changes.iter().map(|c| (c.screen.as_str(), c.area.as_str())).collect();
        assert_eq!(added, vec![("reviews", "Shop"), ("wishlist", "Wishlist")]);
        let names: Vec<&str> = m.map.areas.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["Shop", "Account", "Wishlist"]);
        assert_eq!(m.map.areas[0].screens.len(), 3);
        assert_eq!(first_segment("/(tabs)/history"), Some("history"));
        assert_eq!(first_segment("/:id"), None);
        assert_eq!(first_segment("/"), None);
    }

    #[test]
    fn records_undoes_and_clears_out_of_date_marks() {
        let saved = map(vec![screen("home", "/", &["index.html"]), screen("cart", "/cart", &["src/cart.js"])]);
        let drafted = map(vec![screen("home", "/", &["index.html"]), screen("cart", "/cart", &["src/cart.js"]), screen("about", "/about", &["about.html"])]);
        let ship = ChangeCause { commit: None, feature: Some(FeatureId::from_number(3)), title: "Coupons".into(), at_ms: 0 };
        let changed = vec![(cause("FEAT-3: Coupons", 0), vec!["src/cart.js".to_string()]), (ship, vec!["src/cart.js".to_string()])];
        let mut m = merge(&saved, &drafted, &["/".into(), "/cart".into()], &drawn(&saved), &changed);
        assert_eq!(m.changes[1].causes.len(), 1, "a commit and its feature are one change");
        let mut life = LivingMap::default();
        assert!(life.record(10, vec![], vec![]).is_none());
        let id = life.record(10, vec![], m.changes.clone()).expect("recorded").id;
        assert_eq!(life.mark("about"), Some(ScreenMark::New));
        assert_eq!(life.out_of_date("cart", None).len(), 1);
        assert_eq!(life.out_of_date("cart", Some(9)).len(), 1, "a run before the change doesn't count");
        assert!(life.out_of_date("cart", Some(11)).is_empty());
        life.passed("cart", 11);
        assert!(!life.stale.contains_key("cart"));

        let undone = life.undo(id, &mut m.map).expect("undoes");
        assert_eq!(undone.changes.len(), 2);
        assert!(m.map.areas[0].screens.iter().all(|s| s.id != "about"));
        assert_eq!(life.mark("about"), None);
        assert_eq!(life.undo(id, &mut m.map), Err(UndoError::Already));
        assert_eq!(life.undo(99, &mut m.map), Err(UndoError::Gone));
        assert!(life.view(true, false).updates.is_empty());
        assert!(changelog_entry(&undone, false).contains("New screen: ABOUT (`/about`)"));
    }

    #[test]
    fn feature_ids_come_from_ship_subjects() {
        assert_eq!(feature_in_subject("FEAT-12: Coupons"), Some(FeatureId::from_number(12)));
        assert_eq!(feature_in_subject("Merge FEAT-4: x"), Some(FeatureId::from_number(4)));
        assert_eq!(feature_in_subject("fix: FEAT-4"), None);
    }

    #[test]
    fn journeys_added_or_changed_and_docs_keep_hand_written_text() {
        let before = map(vec![screen("home", "/", &[])]);
        let mut after = before.clone();
        after.areas[0].screens[0].journeys[0].steps = vec!["new".into()];
        after.areas[0].screens[0].journeys.push(Journey { name: "pays".into(), ..Journey::default() });
        let notes = journey_changes(&before, &after);
        assert_eq!(notes, vec![JourneyNote { screen: "HOME".into(), journey: "home works".into(), added: false }, JourneyNote { screen: "HOME".into(), journey: "pays".into(), added: true }]);

        let generated = format!("{DOC_START}\nnew\n{DOC_END}\n");
        assert_eq!(splice_doc(None, &generated), generated);
        let kept = splice_doc(Some(&format!("Intro\n{DOC_START}\nold\n{DOC_END}\nNotes\n")), &generated);
        assert_eq!(kept, format!("Intro\n{DOC_START}\nnew\n{DOC_END}\nNotes\n"));
        assert!(splice_doc(Some("Hand notes"), &generated).starts_with("Hand notes\n\n<!--"));
    }
}
