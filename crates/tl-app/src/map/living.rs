use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::living::{covers, drawn, normal_route, seen_before, MapChange, changelog_entry, feature_doc, feature_in_subject, journey_changes, merge, splice_doc, ChangeCause, LivingMap, LivingView, MapChangeKind, UndoError};
use tl_core::map::MapView;
use tl_core::{t, FeatureId, FeatureView};

const CHANGELOG: &str = "threadline/map-changelog.md";
const DOCS_INDEX: &str = "threadline/docs.json";
const SUMMARY: usize = 800;

impl App {
    pub(crate) fn living(&self) -> LivingMap {
        self.inner.ports.store.map_living().unwrap_or_default()
    }

    fn save_living(&self, life: &LivingMap) {
        let _ = self.inner.ports.store.set_map_living(life);
    }

    /// Whether the map follows the code here: on unless the team turned it off.
    fn follows(&self) -> bool {
        !self.repo_config().ok().flatten().is_some_and(|c| c.manual_map)
    }

    pub(crate) fn living_view(&self, life: &LivingMap) -> LivingView {
        let auto = self.repo_config().ok().flatten().is_some_and(|c| c.auto_repair);
        life.view(self.follows(), auto)
    }

    /// Looks at where the repository is now; when it moved, the map takes in new and removed routes and marks changed screens.
    pub fn follow_code(&self) -> AppResult<LivingView> {
        let _guard = self.inner.living.lock();
        let mut life = self.living();
        if !self.follows() {
            return Ok(self.living_view(&life));
        }
        if self.inner.ports.maps.read(self.repo())?.is_none() {
            self.draft_first_map(&mut life)?;
            return Ok(self.living_view(&life));
        }
        let ports = &self.inner.ports;
        let head = ports.vcs.head(self.repo())?;
        match life.head.clone() {
            Some(old) if old == head => {}
            Some(old) => {
                let now = ports.clock.now_ms();
                match ports.vcs.commits_since(self.repo(), &old) {
                    Ok(commits) => {
                        let changed = commits.into_iter().map(|c| (ChangeCause { feature: feature_in_subject(&c.subject), commit: Some(c.id), title: c.subject, at_ms: now }, c.files)).collect();
                        self.take_in(&mut life, self.repo(), changed, true)?;
                    }
                    // Another branch was checked out, or history was written anew: what this code adds joins the map,
                    // and what it lacks isn't called gone.
                    Err(_) => self.take_in(&mut life, self.repo(), Vec::new(), true)?,
                }
                life.head = Some(ports.vcs.head(self.repo()).unwrap_or(head));
                life.away = self.on_other_branches(life.updates.iter().flat_map(|u| &u.causes).chain(life.stale.values().flatten()));
            }
            None => {
                self.note_routes(&mut life, &self.draft_at(self.repo()));
                life.head = Some(head);
            }
        }
        self.save_living(&life);
        Ok(self.living_view(&life))
    }

    /// A set-up repository with screens and no map gets one drafted and committed, the way map updates are.
    fn draft_first_map(&self, life: &mut LivingMap) -> AppResult<()> {
        if self.repo_config().ok().flatten().is_none() {
            return Ok(());
        }
        let drafted = self.draft_at(self.repo());
        if drafted.areas.iter().all(|a| a.screens.is_empty()) {
            return Ok(());
        }
        let ports = &self.inner.ports;
        ports.maps.write(self.repo(), &drafted)?;
        self.note_routes(life, &drafted);
        life.head = None;
        if !self.record_private() {
            let _ = ports.vcs.track(self.repo(), super::MAP_FILE);
        }
        self.commit_map(life, "Draft the map");
        life.head = ports.vcs.head(self.repo()).ok();
        self.save_living(life);
        self.tidy_map_soon();
        Ok(())
    }

    /// A feature's pull request merged on the host: its folder holds the code the branch now has.
    pub(crate) fn follow_feature(&self, id: &FeatureId) {
        if !self.follows() || !self.inner.ports.maps.read(self.repo()).is_ok_and(|m| m.is_some()) {
            return;
        }
        let Ok(feature) = self.load(id) else { return };
        let _guard = self.inner.living.lock();
        let mut life = self.living();
        if life.head.is_none() {
            return;
        }
        let cause = ChangeCause { commit: None, feature: Some(id.clone()), title: feature.title.clone(), at_ms: self.inner.ports.clock.now_ms() };
        let files = feature.files.iter().map(|f| f.path.clone()).collect();
        let folder = feature.last_run.as_ref().map(|r| std::path::PathBuf::from(&r.worktree)).filter(|p| self.inner.ports.files.is_folder(p));
        let dir = folder.unwrap_or_else(|| self.repo().to_path_buf());
        if self.take_in(&mut life, &dir, vec![(cause, files)], false).is_ok() {
            self.save_living(&life);
        }
    }

    /// The commits among these that are on another branch than the one checked out.
    pub(crate) fn on_other_branches<'a>(&self, causes: impl Iterator<Item = &'a ChangeCause>) -> Vec<String> {
        let commits: std::collections::BTreeSet<&String> = causes.filter_map(|c| c.commit.as_ref()).collect();
        commits.into_iter().filter(|c| self.inner.ports.vcs.on_another_branch(self.repo(), c)).cloned().collect()
    }

    /// What the next draft is compared with.
    fn note_routes(&self, life: &mut LivingMap, drafted: &tl_core::map::FeatureMap) {
        life.drawn = tl_core::living::drawn(drafted);
        life.routes = life.drawn.keys().cloned().collect();
    }

    fn draft_at(&self, dir: &Path) -> tl_core::map::FeatureMap {
        let checks = self.inner.ports.config.read(self.repo()).ok().flatten().and_then(|c| c.checks).or_else(|| self.inner.ports.checks.suggest(self.repo()));
        self.inner.ports.maps.draft(dir, checks.as_deref(), &self.scan_scope())
    }

    /// `keep_routes`: the draft is of the main checkout, so its routes become the ones the next draft compares with.
    fn take_in(&self, life: &mut LivingMap, dir: &Path, changed: Vec<(ChangeCause, Vec<String>)>, keep_routes: bool) -> AppResult<()> {
        let ports = &self.inner.ports;
        let saved = ports.maps.read(self.repo())?.unwrap_or_default();
        let mut drafted = self.draft_at(dir);
        let here = drawn(&drafted);
        // A record kept on this Mac has one map for every branch: it takes the shape of the code checked out, and what
        // another branch has waits aside, as the person left it.
        let mut map = saved.clone();
        let mut back = Vec::new();
        if keep_routes && self.record_private() {
            back = life.bring_back(&mut map, &here);
            if changed.is_empty() {
                life.set_aside(&mut map, &here);
            }
        }
        let on_map = |r: &str| map.areas.iter().flat_map(|a| &a.screens).any(|s| normal_route(&s.route) == r);
        life.left_out.retain(|r| !on_map(r));
        for a in drafted.areas.iter_mut() {
            a.screens.retain(|s| !life.left_out.contains(&normal_route(&s.route)));
        }
        let mut merged = merge(&map, &drafted, &life.routes, &life.drawn, &changed);
        merged.routes = here.keys().cloned().collect();
        merged.drawn = here;
        merged.changes.retain(|c| c.kind != MapChangeKind::Removed || !changed.is_empty() && !life.removed.contains(&c.screen));
        for (area, s) in merged.map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a, s))).filter(|(_, s)| back.contains(&s.id)) {
            merged.changes.retain(|c| c.screen != s.id);
            if !changed.is_empty() {
                merged.changes.push(MapChange { kind: MapChangeKind::Added, screen: s.id.clone(), name: s.name.clone(), route: s.route.clone(), area: area.name.clone(), causes: changed.iter().filter(|(_, files)| files.iter().any(|f| s.touches(f))).map(|(c, _)| c.clone()).collect() });
            }
        }
        // A route that came back is not gone.
        life.removed.retain(|id| merged.map.areas.iter().flat_map(|a| &a.screens).any(|s| s.id == *id && !merged.drawn.contains_key(&tl_core::living::normal_route(&s.route))));
        if keep_routes || life.routes.is_empty() {
            life.routes = merged.routes;
            life.drawn = merged.drawn;
        }
        if merged.map != saved {
            ports.maps.write(self.repo(), &merged.map)?;
        }
        let added = merged.changes.iter().any(|c| c.kind == MapChangeKind::Added);
        let causes: Vec<ChangeCause> = changed.into_iter().map(|(c, _)| c).collect();
        let now = ports.clock.now_ms();
        // Going back to a branch walks the same commits again: they were noted, and what was closed or passed stays so.
        let again = seen_before(&causes, life.updates.iter().map(|u| u.causes.as_slice()));
        let gone: Vec<String> = merged.changes.iter().filter(|c| c.kind == MapChangeKind::Removed).map(|c| c.screen.clone()).collect();
        // Merging a branch whose note is still open says the same thing: that note is enough.
        let told = life.updates.iter().any(|u| !u.seen && !u.undone && covers(&causes, &u.causes) && u.changes.iter().map(|c| (c.kind, &c.screen)).eq(merged.changes.iter().map(|c| (c.kind, &c.screen))));
        let update = if again || told {
            life.removed.extend(gone.into_iter().filter(|id| !life.kept.contains(id)));
            None
        } else {
            life.kept.retain(|id| !gone.contains(id));
            life.record(now, causes, merged.changes).cloned()
        };
        if let Some(update) = &update {
            self.log_map_change(update);
        }
        // An update that only marks screens still wrote the changelog.
        if update.is_some() || merged.map != saved {
            self.commit_map(life, "Update the map");
        }
        if added {
            self.tidy_map_soon();
        }
        Ok(())
    }

    /// Map updates go in a commit of their own, so they never read as the person's uncommitted work or block a merge.
    /// The changelog is a doc, so the docs index takes it in first and goes in the same commit.
    fn commit_map(&self, life: &mut LivingMap, message: &str) {
        if self.record_private() {
            return;
        }
        let vcs = &self.inner.ports.vcs;
        let before = vcs.head(self.repo()).ok();
        self.reindex_docs();
        let mut paths: Vec<String> = [super::MAP_FILE, CHANGELOG, DOCS_INDEX].iter().map(|p| p.to_string()).collect();
        for page in tl_core::reference::RefPage::ALL {
            let p = page.path();
            if self.repo().join(&p).is_file() && vcs.track(self.repo(), &p).is_ok() {
                paths.push(p);
            }
            let parts = page.parts_dir();
            if self.repo().join(&parts).is_dir() && vcs.track(self.repo(), &parts).is_ok() {
                paths.push(parts);
            }
        }
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        if vcs.commit_paths(self.repo(), &paths, message).unwrap_or(false) && life.head.is_some() && life.head == before {
            life.head = vcs.head(self.repo()).ok();
        }
    }

    /// Accepted clean-ups go in a commit of their own, like map updates.
    pub(crate) fn commit_tidy(&self, message: &str) {
        if self.record_private() {
            return;
        }
        let _guard = self.inner.living.lock();
        let mut life = self.living();
        let vcs = &self.inner.ports.vcs;
        let before = vcs.head(self.repo()).ok();
        for p in [super::MAP_FILE, DOCS_INDEX] {
            let _ = vcs.track(self.repo(), p);
        }
        if vcs.commit_paths(self.repo(), &[super::MAP_FILE, DOCS_INDEX], message).unwrap_or(false) && life.head.is_some() && life.head == before {
            life.head = vcs.head(self.repo()).ok();
            self.save_living(&life);
        }
    }

    fn log_map_change(&self, update: &tl_core::living::MapUpdate) {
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

    /// Takes a map update back.
    pub fn undo_map_update(&self, id: u32) -> AppResult<MapView> {
        {
            let _guard = self.inner.living.lock();
            let mut life = self.living();
            let mut map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
            let before = map.clone();
            let update = life.undo(id, &mut map).map_err(|e| match e {
                UndoError::Gone => AppError::Rejected(t!("That map update is too old to undo.", "되돌리기엔 너무 오래된 갱신")),
                UndoError::Already => AppError::Rejected(t!("That map update was already undone.", "이미 되돌린 갱신")),
            })?;
            if map != before {
                self.inner.ports.maps.write(self.repo(), &map)?;
            }
            self.save_living(&life);
            self.log_map_change(&tl_core::living::MapUpdate { at_ms: self.inner.ports.clock.now_ms(), undone: true, ..update });
            self.commit_map(&mut life, "Undo a map update");
            self.save_living(&life);
        }
        self.feature_map()
    }

    /// Closes the note of a map update; its new screens stop being marked new.
    pub fn seen_map_update(&self, id: u32) -> AppResult<MapView> {
        {
            let _guard = self.inner.living.lock();
            let mut life = self.living();
            if let Some(u) = life.updates.iter_mut().find(|u| u.id == id) {
                u.seen = true;
                let added: Vec<String> = u.changes.iter().filter(|c| c.kind == MapChangeKind::Added).map(|c| c.screen.clone()).collect();
                life.added.retain(|s| !added.contains(s));
            }
            self.save_living(&life);
        }
        self.feature_map()
    }

    /// A screen whose route is gone: take it off the map, or keep it and drop the flag.
    pub fn resolve_removed(&self, screen: &str, remove: bool) -> AppResult<MapView> {
        {
            let _guard = self.inner.living.lock();
            let mut life = self.living();
            if remove {
                let mut map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
                self.screen(&map, screen)?;
                if self.record_private() {
                    // Another branch may still have it.
                    life.put_aside(&mut map, screen);
                } else {
                    for a in map.areas.iter_mut() {
                        a.screens.retain(|s| s.id != screen);
                    }
                    map.areas.retain(|a| !a.screens.is_empty());
                }
                self.inner.ports.maps.write(self.repo(), &map)?;
                life.forget(screen);
            } else {
                life.removed.retain(|s| s != screen);
                life.kept.push(screen.to_string());
            }
            self.save_living(&life);
        }
        self.feature_map()
    }

    /// The per-feature doc, written into the feature's folder right before its ship commit.
    pub(crate) fn write_feature_doc(&self, id: &FeatureId, feature: &FeatureView, worktree: &Path) {
        let Some(dir) = self.repo_config().ok().flatten().unwrap_or_default().feature_docs() else { return };
        let ports = &self.inner.ports;
        let repo_map = ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        let screens: Vec<(String, String)> = super::changed_screens(&repo_map, feature).into_iter().map(|s| (s.name, s.route)).collect();
        let journeys = ports.maps.read(worktree).ok().flatten().map(|m| journey_changes(&repo_map, &m)).unwrap_or_default();
        let summary = self.build_summary(id).unwrap_or_default();
        let summary: String = if summary.chars().count() > SUMMARY { format!("{}…", summary.chars().take(SUMMARY).collect::<String>().trim_end()) } else { summary };
        let path = format!("{dir}/{id}.md");
        let generated = feature_doc(feature, ports.clock.now_ms(), &summary, &screens, &journeys, tl_core::i18n::korean());
        let existing = ports.docs.read(worktree, &path).ok().flatten();
        let _ = ports.docs.write(worktree, &path, &splice_doc(existing.as_deref(), &generated));
    }
}
