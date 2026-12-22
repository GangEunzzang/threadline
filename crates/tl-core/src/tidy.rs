use crate::doc_index::{text_hash, DocIndex, DocKind, IndexEntry, Placed};
use crate::docs::DocEntry;
use crate::domains::{check_edit, DomainEdit, DomainMap};
use crate::map::{FeatureMap, MapArea, MapScreen, ScreenKind};
use serde::{Deserialize, Serialize};

/// One clean-up of the map or the docs index an agent can propose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum TidyChange {
    RenameScreen { screen: String, name: String },
    RenameArea { area: String, name: String },
    MoveScreen { screen: String, area: String },
    NestScreen { screen: String, parent: String },
    MergeAreas { from: String, into: String },
    SplitArea { area: String, name: String, screens: Vec<String> },
    RetypeDoc { path: String, kind: DocKind },
    MarkDuplicate { path: String, of: String },
    MoveDoc { path: String, area: String },
    ObsoleteDoc { path: String },
    RepurposeDoc { path: String, purpose: crate::doc_health::Purpose },
    RenameDomain { domain: String, name: String },
    /// Regroups a domain under an area, new or existing.
    MoveDomain { domain: String, area: String },
    MergeDomains { from: String, into: String },
    /// `dirs` of `domain` become a domain of their own called `name`.
    SplitDomain { domain: String, name: String, dirs: Vec<String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TidyGroup {
    Map,
    Domains,
    Docs,
}

impl TidyChange {
    pub fn group(&self) -> TidyGroup {
        match self {
            TidyChange::RetypeDoc { .. } | TidyChange::MarkDuplicate { .. } | TidyChange::MoveDoc { .. } | TidyChange::ObsoleteDoc { .. } | TidyChange::RepurposeDoc { .. } => TidyGroup::Docs,
            TidyChange::RenameDomain { .. } | TidyChange::MoveDomain { .. } | TidyChange::MergeDomains { .. } | TidyChange::SplitDomain { .. } => TidyGroup::Domains,
            _ => TidyGroup::Map,
        }
    }

    /// The edit of the domain map this change is, when it is one.
    pub fn domain_edit(&self) -> Option<DomainEdit> {
        Some(match self {
            TidyChange::RenameDomain { domain, name } => DomainEdit::Rename { domain: domain.clone(), name: name.clone() },
            TidyChange::MoveDomain { domain, area } => DomainEdit::Move { domain: domain.clone(), area: area.clone() },
            TidyChange::MergeDomains { from, into } => DomainEdit::Merge { from: from.clone(), into: into.clone() },
            TidyChange::SplitDomain { domain, name, dirs } => DomainEdit::Split { domain: domain.clone(), name: name.clone(), dirs: dirs.clone() },
            _ => return None,
        })
    }

    /// The same change always gets the same id, so a rejected one is known when it comes back.
    pub fn key(&self) -> String {
        text_hash(&serde_json::to_string(self).unwrap_or_default())
    }
}

/// A proposal as shown for review: what it changes, from what to what, and why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TidyProposal {
    pub id: String,
    pub group: TidyGroup,
    pub change: TidyChange,
    pub reason: String,
    /// The screen, area or doc it is about, by name.
    pub subject: String,
    pub before: String,
    pub after: String,
    /// Screens a split moves.
    #[serde(default)]
    pub also: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TidyView {
    pub proposals: Vec<TidyProposal>,
    pub running: bool,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ran_ms: Option<i64>,
    /// Why the last run gave nothing to review, when it failed.
    pub note: Option<String>,
    pub has_map: bool,
    pub has_docs: bool,
    /// The repository's agent is installed here.
    pub agent_ready: bool,
}

/// What accepting proposals did.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TidyApplied {
    pub applied: u32,
    /// Proposals that no longer fit the map or docs and were left out.
    pub skipped: u32,
    pub view: TidyView,
}

/// What the agent proposed, kept until accepted or rejected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub id: String,
    pub change: TidyChange,
    pub reason: String,
}

/// What this Mac keeps about tidying a repository.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TidyState {
    #[serde(default)]
    pub pending: Vec<Pending>,
    #[serde(default)]
    pub rejected: Vec<String>,
    /// The map and docs index (by `fingerprint`) the last run looked at.
    #[serde(default)]
    pub seen: Option<String>,
    #[serde(default)]
    pub ran_ms: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
}

const KEEP_REJECTED: usize = 500;
const MOST: usize = 40;
const NAME: usize = 80;
const REASON: usize = 160;

impl TidyState {
    pub fn reject(&mut self, id: &str) {
        self.pending.retain(|p| p.id != id);
        if !self.rejected.iter().any(|r| r == id) {
            self.rejected.push(id.to_string());
        }
        if self.rejected.len() > KEEP_REJECTED {
            let extra = self.rejected.len() - KEEP_REJECTED;
            self.rejected.drain(..extra);
        }
    }
}

/// A hash of what tidying looks at, so an automatic run happens only when something changed.
pub fn fingerprint(map: &FeatureMap, docs: &[DocEntry], domains: &DomainMap) -> String {
    let mut text = String::new();
    for (a, d) in domains.domains() {
        text.push_str(&format!("{}|{}|{}|{}|{}\n", a.name, d.id, d.name, d.dirs.join(","), d.locked));
    }
    for a in &map.areas {
        text.push_str(&format!("#{}\n", a.name));
        for s in &a.screens {
            text.push_str(&format!("{}|{}|{:?}|{:?}|{}\n", s.id, s.name, s.parent, s.kind, s.locked));
        }
    }
    for d in docs {
        text.push_str(&format!("{}|{:?}|{:?}|{:?}|{:?}|{}|{:?}\n", d.path, d.kind, d.areas.first(), d.dup_of, d.placed, d.obsolete, d.purpose));
    }
    text_hash(&text)
}

/// The agent ends its reply with a ```tidy block holding a JSON array; entries it got wrong are skipped.
pub fn tidy_block(text: &str) -> Option<Vec<(TidyChange, String)>> {
    let open = "```tidy";
    let start = text.rfind(open)? + open.len();
    let items = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Vec<serde_json::Value>>().next()?.ok()?;
    Some(
        items
            .into_iter()
            .filter_map(|mut v| {
                let reason = v.get("reason").and_then(|r| r.as_str()).unwrap_or_default().to_string();
                if let Some(k) = v.get("kind").and_then(|k| k.as_str()).map(String::from) {
                    v["kind"] = serde_json::to_value(DocKind::parse(&k).or_else(|| DocKind::parse(k.trim_end_matches('s')))?).ok()?;
                }
                if let Some(k) = v.get("purpose").and_then(|k| k.as_str()).map(String::from) {
                    v["purpose"] = serde_json::to_value(crate::doc_health::Purpose::parse(&k)?).ok()?;
                }
                serde_json::from_value::<TidyChange>(v).ok().map(|c| (c, reason))
            })
            .collect(),
    )
}

fn one_line(s: &str, max: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    format!("{}…", s.chars().take(max).collect::<String>().trim_end())
}

fn screens(map: &FeatureMap) -> impl Iterator<Item = (&MapArea, &MapScreen)> {
    map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a, s)))
}

fn screen<'a>(map: &'a FeatureMap, id: &str) -> Option<(&'a MapArea, &'a MapScreen)> {
    screens(map).find(|(_, s)| s.id == id)
}

fn area<'a>(map: &'a FeatureMap, name: &str) -> Option<&'a MapArea> {
    map.areas.iter().find(|a| a.name == name).or_else(|| map.areas.iter().find(|a| a.name.eq_ignore_ascii_case(name.trim())))
}

fn doc<'a>(docs: &'a [DocEntry], path: &str) -> Option<&'a DocEntry> {
    docs.iter().find(|d| d.path == path.trim().trim_start_matches("./"))
}

/// The change with its names written the way the map and docs write them, so the same change always looks the same.
pub fn canonical(change: &TidyChange, map: &FeatureMap, docs: &[DocEntry]) -> TidyChange {
    let a = |n: &str| area(map, n).map(|a| a.name.clone()).unwrap_or_else(|| one_line(n, NAME));
    let p = |n: &str| doc(docs, n).map(|d| d.path.clone()).unwrap_or_else(|| n.trim().to_string());
    let s = |n: &str| n.trim().to_string();
    match change {
        TidyChange::RenameScreen { screen, name } => TidyChange::RenameScreen { screen: s(screen), name: one_line(name, NAME) },
        TidyChange::RenameArea { area, name } => TidyChange::RenameArea { area: a(area), name: one_line(name, NAME) },
        TidyChange::MoveScreen { screen, area } => TidyChange::MoveScreen { screen: s(screen), area: a(area) },
        TidyChange::NestScreen { screen, parent } => TidyChange::NestScreen { screen: s(screen), parent: s(parent) },
        TidyChange::MergeAreas { from, into } => TidyChange::MergeAreas { from: a(from), into: a(into) },
        TidyChange::SplitArea { area, name, screens } => {
            let mut ids: Vec<String> = Vec::new();
            for id in screens.iter().map(|x| s(x)) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            ids.sort();
            TidyChange::SplitArea { area: a(area), name: one_line(name, NAME), screens: ids }
        }
        TidyChange::RetypeDoc { path, kind } => TidyChange::RetypeDoc { path: p(path), kind: *kind },
        TidyChange::MarkDuplicate { path, of } => TidyChange::MarkDuplicate { path: p(path), of: p(of) },
        TidyChange::MoveDoc { path, area } => TidyChange::MoveDoc { path: p(path), area: a(area) },
        TidyChange::ObsoleteDoc { path } => TidyChange::ObsoleteDoc { path: p(path) },
        TidyChange::RepurposeDoc { path, purpose } => TidyChange::RepurposeDoc { path: p(path), purpose: *purpose },
        TidyChange::RenameDomain { domain, name } => TidyChange::RenameDomain { domain: s(domain), name: one_line(name, NAME) },
        TidyChange::MoveDomain { domain, area } => TidyChange::MoveDomain { domain: s(domain), area: one_line(area, NAME) },
        TidyChange::MergeDomains { from, into } => TidyChange::MergeDomains { from: s(from), into: s(into) },
        TidyChange::SplitDomain { domain, name, dirs } => {
            let mut dirs: Vec<String> = dirs.iter().map(|d| d.trim().trim_start_matches("./").trim_end_matches('/').to_string()).filter(|d| !d.is_empty()).collect();
            dirs.sort();
            dirs.dedup();
            TidyChange::SplitDomain { domain: s(domain), name: one_line(name, NAME), dirs }
        }
    }
}

/// What the change looks like on the map and docs as they are now, or None when it can't apply:
/// something it names is gone, a person locked or filed it by hand, or it is already so.
pub fn check(change: &TidyChange, map: &FeatureMap, docs: &[DocEntry]) -> Option<(String, String, String, Vec<String>)> {
    check_in(change, map, docs, &DomainMap::default())
}

/// `check`, with the domain map for changes to domains. A clean-up never touches a domain a person locked.
pub fn check_in(change: &TidyChange, map: &FeatureMap, docs: &[DocEntry], domains: &DomainMap) -> Option<(String, String, String, Vec<String>)> {
    if let Some(edit) = change.domain_edit() {
        return check_edit(&edit, domains, false);
    }
    check_screens(change, map, docs)
}

fn check_screens(change: &TidyChange, map: &FeatureMap, docs: &[DocEntry]) -> Option<(String, String, String, Vec<String>)> {
    let free = |a: &MapArea| a.screens.iter().all(|s| !s.locked);
    let named = |n: &str| !n.trim().is_empty();
    match change {
        TidyChange::RenameScreen { screen: id, name } => {
            let (a, s) = screen(map, id)?;
            let taken = a.screens.iter().any(|x| x.id != s.id && x.name == *name);
            (!s.locked && named(name) && *name != s.name && !taken).then(|| (s.name.clone(), s.name.clone(), name.clone(), Vec::new()))
        }
        TidyChange::RenameArea { area: from, name } => {
            let a = area(map, from)?;
            let taken = map.areas.iter().any(|x| x.name.eq_ignore_ascii_case(name) && x.name != a.name);
            (named(name) && *name != a.name && !taken).then(|| (a.name.clone(), a.name.clone(), name.clone(), Vec::new()))
        }
        TidyChange::MoveScreen { screen: id, area: to } => {
            let (a, s) = screen(map, id)?;
            (!s.locked && named(to) && a.name != *to).then(|| (s.name.clone(), a.name.clone(), to.clone(), Vec::new()))
        }
        TidyChange::NestScreen { screen: id, parent } => {
            let (_, s) = screen(map, id)?;
            let (_, p) = screen(map, parent)?;
            if s.locked || s.id == p.id || s.parent.as_deref() == Some(p.id.as_str()) {
                return None;
            }
            let mut up = p.parent.clone();
            let mut hops = 0;
            while let Some(u) = up {
                if u == s.id || hops > 32 {
                    return None;
                }
                up = screen(map, &u).and_then(|(_, x)| x.parent.clone());
                hops += 1;
            }
            let before = s.parent.as_deref().and_then(|x| screen(map, x)).map(|(_, x)| x.name.clone()).unwrap_or_else(|| crate::t!("Top level", "최상위"));
            Some((s.name.clone(), before, crate::t!("Under {}", "{} 아래", p.name), Vec::new()))
        }
        TidyChange::MergeAreas { from, into } => {
            let f = area(map, from)?;
            let i = area(map, into)?;
            (f.name != i.name && free(f)).then(|| (f.name.clone(), f.name.clone(), i.name.clone(), f.screens.iter().map(|s| s.name.clone()).collect()))
        }
        TidyChange::SplitArea { area: from, name, screens: ids } => {
            let a = area(map, from)?;
            let moving: Vec<&MapScreen> = a.screens.iter().filter(|s| ids.contains(&s.id)).collect();
            let fits = !ids.is_empty() && moving.len() == ids.len() && moving.len() < a.screens.len() && moving.iter().all(|s| !s.locked);
            (fits && named(name) && area(map, name).is_none()).then(|| (a.name.clone(), a.name.clone(), name.clone(), moving.iter().map(|s| s.name.clone()).collect()))
        }
        TidyChange::RetypeDoc { path, kind } => {
            let d = doc(docs, path)?;
            (d.placed != Placed::Hand && (d.kind != *kind || d.placed == Placed::Guess)).then(|| (d.title.clone(), if d.placed == Placed::Guess { crate::t!("Unsorted", "미분류") } else { d.kind.label() }, kind.label(), Vec::new()))
        }
        TidyChange::MarkDuplicate { path, of } => {
            let d = doc(docs, path)?;
            let o = doc(docs, of)?;
            (d.path != o.path && d.dup_of.as_deref() != Some(o.path.as_str()) && o.dup_of.as_deref() != Some(d.path.as_str()) && !d.obsolete)
                .then(|| (d.title.clone(), d.dup_of.as_deref().and_then(|x| doc(docs, x)).map(|x| x.title.clone()).unwrap_or_else(|| crate::t!("Not a copy", "사본 아님")), crate::t!("Repeats {}", "{} 반복", o.title), Vec::new()))
        }
        TidyChange::MoveDoc { path, area: to } => {
            let d = doc(docs, path)?;
            let a = area(map, to)?;
            (d.placed != Placed::Hand && d.areas.first() != Some(&a.name)).then(|| (d.title.clone(), d.areas.first().cloned().unwrap_or_else(|| crate::t!("No area", "영역 없음")), a.name.clone(), Vec::new()))
        }
        TidyChange::ObsoleteDoc { path } => {
            let d = doc(docs, path)?;
            (d.placed != Placed::Hand && !d.obsolete).then(|| (d.title.clone(), crate::t!("Current", "현재 문서"), crate::t!("Obsolete", "더 이상 맞지 않음"), Vec::new()))
        }
        TidyChange::RepurposeDoc { path, purpose } => {
            let d = doc(docs, path)?;
            (d.purpose_placed != Placed::Hand && crate::doc_health::has_purpose(d.kind) && d.purpose != Some(*purpose))
                .then(|| (d.title.clone(), d.purpose.map(|p| p.label()).unwrap_or_else(|| crate::t!("No purpose", "목적 없음")), purpose.label(), Vec::new()))
        }
        TidyChange::RenameDomain { .. } | TidyChange::MoveDomain { .. } | TidyChange::MergeDomains { .. } | TidyChange::SplitDomain { .. } => None,
    }
}

/// The proposals worth showing from what the agent said: known ids only, nothing locked, already so, rejected or already waiting.
pub fn propose(said: &[(TidyChange, String)], map: &FeatureMap, docs: &[DocEntry], domains: &DomainMap, state: &TidyState) -> Vec<Pending> {
    let mut out: Vec<Pending> = Vec::new();
    for (change, reason) in said {
        let change = canonical(change, map, docs);
        let id = change.key();
        if state.rejected.contains(&id) || state.pending.iter().chain(out.iter()).any(|p| p.id == id) || check_in(&change, map, docs, domains).is_none() {
            continue;
        }
        out.push(Pending { id, change, reason: one_line(reason, REASON) });
        if out.len() >= MOST {
            break;
        }
    }
    out
}

/// The waiting proposals that still apply, as shown for review, map first.
pub fn view(pending: &[Pending], map: &FeatureMap, docs: &[DocEntry], domains: &DomainMap) -> Vec<TidyProposal> {
    let mut out: Vec<TidyProposal> = pending
        .iter()
        .filter_map(|p| {
            let (subject, before, after, also) = check_in(&p.change, map, docs, domains)?;
            Some(TidyProposal { id: p.id.clone(), group: p.change.group(), change: p.change.clone(), reason: p.reason.clone(), subject, before, after, also })
        })
        .collect();
    out.sort_by_key(|p| match p.group {
        TidyGroup::Map => 0,
        TidyGroup::Domains => 1,
        TidyGroup::Docs => 2,
    });
    out
}

fn take(map: &mut FeatureMap, id: &str) -> Option<(String, MapScreen)> {
    for a in map.areas.iter_mut() {
        if let Some(i) = a.screens.iter().position(|s| s.id == id) {
            return Some((a.name.clone(), a.screens.remove(i)));
        }
    }
    None
}

fn put(map: &mut FeatureMap, area: &str, after: Option<&str>, screen: MapScreen) {
    match map.areas.iter_mut().find(|a| a.name == area) {
        Some(a) => a.screens.push(screen),
        None => {
            let at = after.and_then(|n| map.areas.iter().position(|a| a.name == n)).map(|i| i + 1).unwrap_or(map.areas.len());
            map.areas.insert(at, MapArea { name: area.to_string(), screens: vec![screen] });
        }
    }
}

/// Applies a map change the way the map editor does: every screen it renames or moves is locked, so drafting again keeps it.
/// False when it doesn't apply to this map.
pub fn apply_map(map: &mut FeatureMap, change: &TidyChange) -> bool {
    if check(change, map, &[]).is_none() {
        return false;
    }
    match change {
        TidyChange::RenameScreen { screen, name } => {
            if let Some(s) = map.areas.iter_mut().flat_map(|a| a.screens.iter_mut()).find(|s| s.id == *screen) {
                s.name = name.clone();
                s.locked = true;
            }
        }
        TidyChange::RenameArea { area: from, name } => {
            let from = area(map, from).map(|a| a.name.clone()).unwrap_or_default();
            if let Some(a) = map.areas.iter_mut().find(|a| a.name == from) {
                a.name = name.clone();
                a.screens.iter_mut().for_each(|s| s.locked = true);
            }
        }
        TidyChange::MoveScreen { screen, area: to } => {
            let to = area(map, to).map(|a| a.name.clone()).unwrap_or_else(|| to.clone());
            if let Some((from, mut s)) = take(map, screen) {
                s.locked = true;
                put(map, &to, Some(&from), s);
            }
        }
        TidyChange::NestScreen { screen, parent } => {
            let home = screens(map).find(|(_, s)| s.id == *parent).map(|(a, _)| a.name.clone()).unwrap_or_default();
            if let Some((from, mut s)) = take(map, screen) {
                s.parent = Some(parent.clone());
                if s.kind == ScreenKind::Page {
                    s.kind = ScreenKind::Detail;
                }
                s.locked = true;
                put(map, &home, Some(&from), s);
            }
        }
        TidyChange::MergeAreas { from, into } => {
            let from = area(map, from).map(|a| a.name.clone()).unwrap_or_default();
            let into = area(map, into).map(|a| a.name.clone()).unwrap_or_default();
            if let Some(i) = map.areas.iter().position(|a| a.name == from) {
                let moved = map.areas.remove(i);
                for mut s in moved.screens {
                    s.locked = true;
                    put(map, &into, None, s);
                }
            }
        }
        TidyChange::SplitArea { area: from, name, screens: ids } => {
            let from = area(map, from).map(|a| a.name.clone()).unwrap_or_default();
            for id in ids {
                if let Some((_, mut s)) = take(map, id) {
                    s.locked = true;
                    put(map, name, Some(&from), s);
                }
            }
        }
        _ => return false,
    }
    map.areas.retain(|a| !a.screens.is_empty());
    true
}

/// Applies a docs change to the index the way filing a doc by hand does. False when it doesn't apply to these docs.
pub fn apply_docs(index: &mut DocIndex, docs: &[DocEntry], map: &FeatureMap, change: &TidyChange) -> bool {
    if check(change, map, docs).is_none() {
        return false;
    }
    let path = match change {
        TidyChange::RetypeDoc { path, .. } | TidyChange::MarkDuplicate { path, .. } | TidyChange::MoveDoc { path, .. } | TidyChange::ObsoleteDoc { path } | TidyChange::RepurposeDoc { path, .. } => path,
        _ => return false,
    };
    let Some(e) = index.docs.iter_mut().find(|e| e.path == *path) else { return false };
    edit(e, change, map);
    true
}

fn edit(e: &mut IndexEntry, change: &TidyChange, map: &FeatureMap) {
    match change {
        TidyChange::RetypeDoc { kind, .. } => {
            e.kind = *kind;
            e.placed = Placed::Hand;
        }
        TidyChange::MarkDuplicate { of, .. } => {
            e.same_as = Some(of.clone());
            e.dup_of = Some(of.clone());
        }
        TidyChange::MoveDoc { area: to, .. } => {
            let to = area(map, to).map(|a| a.name.clone()).unwrap_or_else(|| to.clone());
            e.areas.retain(|a| *a != to);
            e.areas.insert(0, to);
            e.placed = Placed::Hand;
        }
        TidyChange::ObsoleteDoc { .. } => e.obsolete = true,
        TidyChange::RepurposeDoc { purpose, .. } => {
            e.purpose = Some(*purpose);
            e.purpose_by = Some(Placed::Agent);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str, name: &str) -> MapScreen {
        MapScreen { id: id.into(), name: name.into(), route: format!("/{id}"), ..MapScreen::default() }
    }

    fn map() -> FeatureMap {
        let mut locked = s("login", "Login");
        locked.locked = true;
        FeatureMap {
            areas: vec![
                MapArea { name: "Documents".into(), screens: vec![s("docs", "Documents"), s("doc-id", "Id"), s("doc-edit", "Edit"), s("templates", "Templates")] },
                MapArea { name: "Misc".into(), screens: vec![s("billing", "Billing")] },
                MapArea { name: "Settings".into(), screens: vec![s("profile", "Profile")] },
                MapArea { name: "Auth".into(), screens: vec![locked] },
            ],
        }
    }

    fn docs() -> Vec<DocEntry> {
        let d = |path: &str, title: &str, kind: DocKind, placed: Placed| DocEntry { path: path.into(), title: title.into(), kind, placed, ..DocEntry::default() };
        vec![
            d("README.md", "Readme", DocKind::Guide, Placed::Rules),
            d("docs/notes.md", "Notes", DocKind::Guide, Placed::Guess),
            d("docs/notes-old.md", "Old notes", DocKind::Guide, Placed::Rules),
            d("docs/mine.md", "Mine", DocKind::Spec, Placed::Hand),
        ]
    }

    fn said(json: &str) -> Vec<(TidyChange, String)> {
        tidy_block(&format!("Here.\n```tidy\n{json}\n```")).expect("parses")
    }

    #[test]
    fn reads_the_agents_block_and_skips_what_it_got_wrong() {
        let got = said(r#"[{"op": "rename_screen", "screen": "doc-id", "name": "Document", "reason": "Id says nothing"},
            {"op": "retype_doc", "path": "docs/notes.md", "kind": "runbooks", "reason": "Steps to restore"},
            {"op": "paint_it", "screen": "docs"},
            {"op": "retype_doc", "path": "docs/notes.md", "kind": "poem"}]"#);
        assert_eq!(got.len(), 2);
        assert_eq!(got[1].0, TidyChange::RetypeDoc { path: "docs/notes.md".into(), kind: DocKind::Runbook });
        assert!(tidy_block("no block").is_none());
    }

    #[test]
    fn drops_unknown_ids_locked_items_hand_filed_docs_and_no_ops() {
        let got = said(r#"[
            {"op": "rename_screen", "screen": "nope", "name": "X"},
            {"op": "rename_screen", "screen": "login", "name": "Sign in"},
            {"op": "rename_screen", "screen": "docs", "name": "Documents"},
            {"op": "rename_screen", "screen": "doc-id", "name": "Edit"},
                        {"op": "rename_area", "area": "Misc", "name": "settings"},
            {"op": "merge_areas", "from": "Auth", "into": "Settings"},
            {"op": "merge_areas", "from": "Misc", "into": "Misc"},
            {"op": "move_screen", "screen": "billing", "area": "Misc"},
            {"op": "nest_screen", "screen": "docs", "parent": "docs"},
            {"op": "split_area", "area": "Documents", "name": "Templates", "screens": ["templates", "ghost"]},
            {"op": "split_area", "area": "Misc", "name": "Pay", "screens": ["billing"]},
            {"op": "retype_doc", "path": "docs/mine.md", "kind": "guide"},
            {"op": "retype_doc", "path": "README.md", "kind": "guide"},
            {"op": "move_doc", "path": "docs/notes.md", "area": "Nowhere"},
            {"op": "mark_duplicate", "path": "docs/notes.md", "of": "docs/notes.md"},
            {"op": "obsolete_doc", "path": "docs/gone.md"}
        ]"#);
        assert_eq!(propose(&got, &map(), &docs(), &DomainMap::default(), &TidyState::default()), Vec::new());
    }

    #[test]
    fn keeps_valid_ones_once_and_never_brings_back_a_rejected_one() {
        let got = said(r#"[
            {"op": "nest_screen", "screen": "doc-id", "parent": "docs", "reason": "A document's page"},
            {"op": "nest_screen", "screen": " doc-id ", "parent": "docs", "reason": "Twice"},
            {"op": "merge_areas", "from": "misc", "into": "Settings", "reason": "One screen"},
            {"op": "obsolete_doc", "path": "./docs/notes-old.md", "reason": "Replaced by notes"}
        ]"#);
        let mut state = TidyState::default();
        let first = propose(&got, &map(), &docs(), &DomainMap::default(), &state);
        assert_eq!(first.iter().map(|p| p.reason.as_str()).collect::<Vec<_>>(), vec!["A document's page", "One screen", "Replaced by notes"]);
        assert_eq!(first[1].change, TidyChange::MergeAreas { from: "Misc".into(), into: "Settings".into() });
        state.pending = first.clone();
        assert!(propose(&got, &map(), &docs(), &DomainMap::default(), &state).is_empty(), "the same proposals again add nothing");
        state.reject(&first[0].id);
        state.pending.clear();
        assert_eq!(propose(&got, &map(), &docs(), &DomainMap::default(), &state).len(), 2, "the rejected one stays away");
    }

    #[test]
    fn shows_before_and_after_and_drops_what_no_longer_applies() {
        let pending = propose(&said(r#"[{"op": "nest_screen", "screen": "doc-id", "parent": "docs"}, {"op": "retype_doc", "path": "docs/notes.md", "kind": "runbook"}, {"op": "move_screen", "screen": "billing", "area": "Settings"}]"#), &map(), &docs(), &DomainMap::default(), &TidyState::default());
        let shown = crate::i18n::in_language(false, || view(&pending, &map(), &docs(), &DomainMap::default()));
        assert_eq!(shown.iter().map(|p| (p.group, p.subject.as_str(), p.before.as_str(), p.after.as_str())).collect::<Vec<_>>(), vec![
            (TidyGroup::Map, "Id", "Top level", "Under Documents"),
            (TidyGroup::Map, "Billing", "Misc", "Settings"),
            (TidyGroup::Docs, "Notes", "Unsorted", "Runbook"),
        ]);
        let mut moved = map();
        assert!(apply_map(&mut moved, &pending[2].change));
        assert_eq!(view(&pending, &moved, &docs(), &DomainMap::default()).len(), 2, "applied by hand: gone from the list");
    }

    #[test]
    fn applies_map_changes_and_locks_what_they_touch() {
        let mut m = map();
        assert!(apply_map(&mut m, &TidyChange::NestScreen { screen: "doc-edit".into(), parent: "docs".into() }));
        assert!(apply_map(&mut m, &TidyChange::SplitArea { area: "Documents".into(), name: "Templates".into(), screens: vec!["templates".into()] }));
        assert!(apply_map(&mut m, &TidyChange::MergeAreas { from: "Misc".into(), into: "Settings".into() }));
        assert!(apply_map(&mut m, &TidyChange::RenameArea { area: "Settings".into(), name: "Account".into() }));
        assert!(apply_map(&mut m, &TidyChange::MoveScreen { screen: "doc-id".into(), area: "Account".into() }));
        assert!(!apply_map(&mut m, &TidyChange::RenameScreen { screen: "doc-id".into(), name: "Doc".into() }), "moved, so locked");
        type Row = (String, Option<String>, ScreenKind, bool);
        let rows: Vec<(String, Vec<Row>)> = m.areas.iter().map(|a| (a.name.clone(), a.screens.iter().map(|s| (s.id.clone(), s.parent.clone(), s.kind, s.locked)).collect())).collect();
        assert_eq!(rows, vec![
            ("Documents".into(), vec![("docs".into(), None, ScreenKind::Page, false), ("doc-edit".into(), Some("docs".into()), ScreenKind::Detail, true)]),
            ("Templates".into(), vec![("templates".into(), None, ScreenKind::Page, true)]),
            ("Account".into(), vec![("profile".into(), None, ScreenKind::Page, true), ("billing".into(), None, ScreenKind::Page, true), ("doc-id".into(), None, ScreenKind::Page, true)]),
            ("Auth".into(), vec![("login".into(), None, ScreenKind::Page, true)]),
        ]);
        assert!(!apply_map(&mut m, &TidyChange::MergeAreas { from: "Auth".into(), into: "Account".into() }), "locked screens stay put");
    }

    #[test]
    fn nesting_never_makes_a_loop() {
        let mut m = map();
        assert!(apply_map(&mut m, &TidyChange::NestScreen { screen: "doc-id".into(), parent: "docs".into() }));
        assert!(check(&TidyChange::NestScreen { screen: "docs".into(), parent: "doc-id".into() }, &m, &[]).is_none());
    }

    #[test]
    fn applies_docs_changes_to_the_index() {
        let docs = docs();
        let mut index = crate::doc_index::index_of(&docs, None);
        let m = map();
        assert!(apply_docs(&mut index, &docs, &m, &TidyChange::RetypeDoc { path: "docs/notes.md".into(), kind: DocKind::Runbook }));
        assert!(apply_docs(&mut index, &docs, &m, &TidyChange::MoveDoc { path: "docs/notes.md".into(), area: "documents".into() }));
        assert!(apply_docs(&mut index, &docs, &m, &TidyChange::MarkDuplicate { path: "docs/notes-old.md".into(), of: "docs/notes.md".into() }));
        assert!(apply_docs(&mut index, &docs, &m, &TidyChange::ObsoleteDoc { path: "README.md".into() }));
        assert!(!apply_docs(&mut index, &docs, &m, &TidyChange::ObsoleteDoc { path: "docs/mine.md".into() }), "filed by hand");
        assert!(!apply_docs(&mut index, &docs, &m, &TidyChange::RenameArea { area: "Misc".into(), name: "X".into() }));
        let e = |p: &str| index.docs.iter().find(|e| e.path == p).expect("entry").clone();
        assert_eq!((e("docs/notes.md").kind, e("docs/notes.md").placed, e("docs/notes.md").areas), (DocKind::Runbook, Placed::Hand, vec!["Documents".to_string()]));
        assert_eq!(e("docs/notes-old.md").same_as.as_deref(), Some("docs/notes.md"));
        assert!(e("README.md").obsolete);
    }

    #[test]
    fn the_fingerprint_moves_only_with_what_tidying_reads() {
        let m = map();
        let d = docs();
        let mut later = d.clone();
        later[0].summary = "Changed summary".into();
        let none = DomainMap::default();
        assert_eq!(fingerprint(&m, &d, &none), fingerprint(&m, &later, &none));
        later[0].kind = DocKind::Reference;
        assert_ne!(fingerprint(&m, &d, &none), fingerprint(&m, &later, &none));
    }

    #[test]
    fn domain_clean_ups_are_checked_against_the_domain_map_and_leave_locked_domains_alone() {
        use crate::domains::{Domain, DomainArea};
        let d = |id: &str, dirs: &[&str], locked: bool| Domain { id: id.into(), name: crate::domains::readable(id), dirs: dirs.iter().map(|x| x.to_string()).collect(), locked };
        let domains = DomainMap { areas: vec![DomainArea { name: "Other".into(), domains: vec![d("orders", &["api/orders", "app/orders"], false), d("order-notes", &["api/order_notes"], false), d("billing", &["api/billing"], true)] }] };
        let got = said(r#"[
            {"op": "rename_domain", "domain": "orders", "name": "Purchases", "reason": "What the team calls it"},
            {"op": "move_domain", "domain": "orders", "area": "Sales", "reason": "Sells things"},
            {"op": "merge_domains", "from": "order-notes", "into": "orders", "reason": "Notes are part of an order"},
            {"op": "split_domain", "domain": "orders", "name": "Order API", "dirs": ["./api/orders/"], "reason": "Own router folder"},
            {"op": "rename_domain", "domain": "billing", "name": "Money"},
            {"op": "merge_domains", "from": "billing", "into": "orders"},
            {"op": "split_domain", "domain": "orders", "name": "Elsewhere", "dirs": ["api/billing"]},
            {"op": "move_domain", "domain": "ghost", "area": "Sales"}
        ]"#);
        let pending = propose(&got, &FeatureMap::default(), &[], &domains, &TidyState::default());
        let shown = view(&pending, &FeatureMap::default(), &[], &domains);
        assert_eq!(shown.iter().map(|p| (p.group, p.subject.as_str(), p.before.as_str(), p.after.as_str())).collect::<Vec<_>>(), vec![
            (TidyGroup::Domains, "Orders", "Orders", "Purchases"),
            (TidyGroup::Domains, "Orders", "Other", "Sales"),
            (TidyGroup::Domains, "Order notes", "Order notes", "Orders"),
            (TidyGroup::Domains, "Orders", "Orders", "Order API"),
        ]);
        assert_eq!(shown[3].also, vec!["api/orders"], "paths are written the way the map writes them");
        assert!(propose(&got, &FeatureMap::default(), &[], &DomainMap::default(), &TidyState::default()).is_empty(), "without a domain map there is nothing to change");
        assert_ne!(fingerprint(&FeatureMap::default(), &[], &domains), fingerprint(&FeatureMap::default(), &[], &DomainMap::default()));
    }
}
