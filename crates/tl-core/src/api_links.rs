//! Links between the repositories of one project: which screens of a client app call which endpoint of a backend.

use crate::domains::{path_key, Assembled, Endpoint, EndpointCaller};
use crate::t;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const MAX_CALLS: usize = 20_000;

/// One request a client app's code makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientCall {
    /// Upper case, or `ANY` when the code picks it at run time.
    pub method: String,
    /// The path as written, with each parameter as `{name}`.
    pub path: String,
    /// The path part of the base URL it goes to, when the code or an env file says.
    pub base: Option<String>,
    /// A host the URL names outright, other than this machine.
    pub host: Option<String>,
    pub file: String,
    pub line: u32,
    /// Ids of the screens whose code reaches the call.
    pub screens: Vec<String>,
}

impl ClientCall {
    /// The path the request goes to, with the base URL's own part.
    pub fn sent(&self) -> String {
        format!("{}{}", self.base.as_deref().unwrap_or_default().trim_end_matches('/'), self.path)
    }
}

/// What reading a client app's code found. Kept on this Mac, never in the repository.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientScan {
    pub head: Option<String>,
    pub calls: Vec<ClientCall>,
    /// Base URLs the code or env files name, as written.
    pub bases: Vec<String>,
    pub truncated: bool,
    pub scanned_ms: i64,
    pub took_ms: u32,
}

type PackedCall = (u32, u32, String, String, Option<String>, Option<String>, Vec<u32>);

/// `ClientScan` as it is saved: each file and screen once, a call as a short row.
#[derive(Default, Serialize, Deserialize)]
struct Packed {
    #[serde(default)]
    h: Option<String>,
    #[serde(default)]
    f: Vec<String>,
    #[serde(default)]
    s: Vec<String>,
    #[serde(default)]
    b: Vec<String>,
    /// file, line, method, path, base, host, screens.
    #[serde(default)]
    c: Vec<PackedCall>,
    #[serde(default)]
    t: bool,
    #[serde(default)]
    at: i64,
    #[serde(default)]
    ms: u32,
}

impl Serialize for ClientScan {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut files: Vec<String> = Vec::new();
        let mut screens: Vec<String> = Vec::new();
        let mut file_at: HashMap<&str, u32> = HashMap::new();
        let mut screen_at: HashMap<&str, u32> = HashMap::new();
        let mut rows = Vec::with_capacity(self.calls.len());
        for c in &self.calls {
            let f = *file_at.entry(c.file.as_str()).or_insert_with(|| {
                files.push(c.file.clone());
                files.len() as u32 - 1
            });
            let on: Vec<u32> = c
                .screens
                .iter()
                .map(|id| {
                    *screen_at.entry(id.as_str()).or_insert_with(|| {
                        screens.push(id.clone());
                        screens.len() as u32 - 1
                    })
                })
                .collect();
            rows.push((f, c.line, c.method.clone(), c.path.clone(), c.base.clone(), c.host.clone(), on));
        }
        Packed { h: self.head.clone(), f: files, s: screens, b: self.bases.clone(), c: rows, t: self.truncated, at: self.scanned_ms, ms: self.took_ms }.serialize(s)
    }
}

impl<'de> Deserialize<'de> for ClientScan {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let p = Packed::deserialize(d)?;
        let name = |list: &[String], i: u32| list.get(i as usize).cloned().unwrap_or_default();
        let calls = p.c.into_iter().map(|(f, line, method, path, base, host, on)| ClientCall { method, path, base, host, file: name(&p.f, f), line, screens: on.into_iter().map(|i| name(&p.s, i)).collect() }).collect();
        Ok(ClientScan { head: p.h, calls, bases: p.b, truncated: p.t, scanned_ms: p.at, took_ms: p.ms })
    }
}

/// A client path as written, tidied: no query or fragment, one slash between parts, a leading slash, `:id` and `${id}` as `{id}`.
pub fn tidy_path(written: &str) -> String {
    let cut = written.find(['?', '#']).unwrap_or(written.len());
    let parts: Vec<String> = written[..cut]
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| match s.strip_prefix(':') {
            Some(name) if !name.is_empty() => format!("{{{name}}}"),
            _ => s.to_string(),
        })
        .collect();
    format!("/{}", parts.join("/"))
}

/// The path part of a base URL: `https://api.acme.dev/api/v1/` → `/api/v1`, and the host when it isn't this machine.
pub fn split_base(base: &str) -> (String, Option<String>) {
    let base = base.trim();
    let (host, path) = match base.split_once("://") {
        Some((_, rest)) => match rest.find('/') {
            Some(i) => (Some(&rest[..i]), &rest[i..]),
            None => (Some(rest), ""),
        },
        None => (None, base),
    };
    let local = |h: &str| {
        let name = h.rsplit_once('@').map_or(h, |(_, n)| n);
        let name = name.split(':').next().unwrap_or(name);
        name.is_empty() || name == "localhost" || name == "0.0.0.0" || name == "host.docker.internal" || name.starts_with("127.") || name.starts_with("10.") || name.starts_with("192.168.") || name.starts_with('$') || name.starts_with('{')
    };
    let path = tidy_path(path);
    (if path == "/" { String::new() } else { path }, host.filter(|h| !local(h)).map(String::from))
}

fn segments(path: &str) -> Vec<String> {
    path_key(path).split('/').filter(|s| !s.is_empty()).map(String::from).collect()
}

fn joined(parts: &[String]) -> String {
    format!("/{}", parts.join("/"))
}

fn fixed(seg: &str) -> bool {
    seg != "{}"
}

/// Where a client call lands in a backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The endpoint at this index of the list that was matched against.
    Endpoint(usize),
    /// It asks this backend for a path or method no handler answers.
    Missing,
    /// Nothing says it is meant for this backend.
    Elsewhere,
}

/// How a client's paths differ from the backend's: a prefix the client leaves to its base URL, or one a proxy takes off.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Shape {
    Add(Vec<String>),
    Strip(Vec<String>),
}

impl Shape {
    fn apply(&self, call: &[String]) -> Option<Vec<String>> {
        match self {
            Shape::Add(prefix) => Some(prefix.iter().chain(call).cloned().collect()),
            Shape::Strip(prefix) => call.strip_prefix(prefix.as_slice()).filter(|rest| !rest.is_empty()).map(<[String]>::to_vec),
        }
    }
}

/// A backend's endpoints, indexed for matching client calls.
pub struct Matcher {
    methods: Vec<String>,
    by_key: HashMap<String, Vec<usize>>,
    /// For each proper ending of an endpoint path, the fixed prefixes found in front of it.
    endings: HashMap<String, BTreeSet<Vec<String>>>,
    /// Every leading run of segments some endpoint has.
    heads: HashSet<String>,
    /// The segments every endpoint (or nearly every one) starts with, such as `/api/v1`.
    common: Vec<String>,
}

const MAX_STRIP: usize = 3;

impl Matcher {
    pub fn new(endpoints: &[&Endpoint]) -> Self {
        let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
        let mut endings: HashMap<String, BTreeSet<Vec<String>>> = HashMap::new();
        let mut heads = HashSet::new();
        let mut firsts: BTreeMap<Vec<String>, usize> = BTreeMap::new();
        let all: Vec<Vec<String>> = endpoints.iter().map(|e| segments(&e.path)).collect();
        for (i, segs) in all.iter().enumerate() {
            by_key.entry(joined(segs)).or_default().push(i);
            for k in 1..=segs.len() {
                heads.insert(joined(&segs[..k]));
                if k < segs.len() && segs[..k].iter().all(|s| fixed(s)) {
                    endings.entry(joined(&segs[k..])).or_default().insert(segs[..k].to_vec());
                    *firsts.entry(segs[..k].to_vec()).or_default() += 1;
                }
            }
        }
        let needed = (all.len() * 8).div_ceil(10).max(2);
        let common = firsts.into_iter().filter(|(_, n)| *n >= needed).map(|(p, _)| p).max_by_key(Vec::len).unwrap_or_default();
        Matcher { methods: endpoints.iter().map(|e| e.method.to_ascii_uppercase()).collect(), by_key, endings, heads, common }
    }

    fn at(&self, segs: &[String], method: &str) -> Option<Result<usize, ()>> {
        let hits = self.by_key.get(&joined(segs))?;
        Some(hits.iter().copied().find(|i| method == "ANY" || self.methods[*i] == method || self.methods[*i] == "ANY").ok_or(()))
    }

    fn written(call: &ClientCall) -> Vec<Vec<String>> {
        let own = segments(&call.path);
        match call.base.as_deref().filter(|b| !b.is_empty()) {
            Some(base) => vec![segments(base).into_iter().chain(own.iter().cloned()).collect(), own],
            None => vec![own],
        }
    }

    fn shapes_for(&self, call: &[String]) -> Vec<Shape> {
        let mut out: Vec<Shape> = self.endings.get(&joined(call)).into_iter().flatten().map(|p| Shape::Add(p.clone())).collect();
        for n in 1..=MAX_STRIP.min(call.len().saturating_sub(1)) {
            if call[..n].iter().all(|s| fixed(s)) && self.by_key.contains_key(&joined(&call[n..])) {
                out.push(Shape::Strip(call[..n].to_vec()));
            }
        }
        out
    }

    /// Matches every call. A prefix is trusted when two calls agree on it, or when one call's path is long enough to be no coincidence.
    pub fn join(&self, calls: &[ClientCall]) -> Vec<Verdict> {
        let mut out: Vec<Option<Verdict>> = vec![None; calls.len()];
        let mut votes: BTreeMap<Shape, (usize, bool)> = BTreeMap::new();
        for (i, call) in calls.iter().enumerate() {
            let method = call.method.to_ascii_uppercase();
            let forms = Self::written(call);
            if let Some(hit) = forms.iter().find_map(|f| self.at(f, &method)) {
                out[i] = Some(hit.map_or(Verdict::Missing, Verdict::Endpoint));
                continue;
            }
            let own = forms.last().cloned().unwrap_or_default();
            let sure = own.iter().filter(|s| fixed(s)).count() >= 2;
            for shape in self.shapes_for(&own) {
                let entry = votes.entry(shape).or_default();
                entry.0 += 1;
                entry.1 |= sure;
            }
        }
        let mut trusted: Vec<(Shape, usize)> = votes.into_iter().filter(|(_, (n, sure))| *n >= 2 || *sure).map(|(s, (n, _))| (s, n)).collect();
        trusted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let any = out.iter().any(|v| matches!(v, Some(Verdict::Endpoint(_)))) || !trusted.is_empty();
        for (i, call) in calls.iter().enumerate() {
            if out[i].is_some() {
                continue;
            }
            let method = call.method.to_ascii_uppercase();
            let forms = Self::written(call);
            let own = forms.last().cloned().unwrap_or_default();
            let shaped = trusted.iter().filter_map(|(s, _)| s.apply(&own).map(|segs| (s, segs)));
            let mut verdict = None;
            let mut wrong_method = false;
            for (_, segs) in shaped.clone() {
                match self.at(&segs, &method) {
                    Some(Ok(e)) => {
                        verdict = Some(Verdict::Endpoint(e));
                        break;
                    }
                    Some(Err(())) => wrong_method = true,
                    None => {}
                }
            }
            out[i] = Some(verdict.unwrap_or_else(|| {
                if wrong_method {
                    return Verdict::Missing;
                }
                if call.host.is_some() || !any {
                    return Verdict::Elsewhere;
                }
                let family = |segs: &[String], lead: usize| segs.len() > lead && fixed(&segs[lead]) && self.heads.contains(&joined(&segs[..=lead]));
                let plain = forms.iter().any(|f| f.starts_with(&self.common) && family(f, self.common.len()));
                let moved = shaped.clone().any(|(s, segs)| match s {
                    Shape::Add(prefix) => family(&segs, prefix.len()),
                    Shape::Strip(_) => family(&segs, self.common.len()),
                });
                if plain || moved {
                    Verdict::Missing
                } else {
                    Verdict::Elsewhere
                }
            }));
        }
        out.into_iter().map(|v| v.unwrap_or(Verdict::Elsewhere)).collect()
    }
}

/// A backend's endpoints in one list, each with the id of its domain.
pub fn flat(found: &Assembled) -> Vec<(&Endpoint, &str)> {
    found.details.iter().flat_map(|d| d.endpoints.iter().map(move |e| (e, d.id.as_str()))).collect()
}

/// A client app as the links see it.
pub struct ClientSide<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub scan: &'a ClientScan,
    /// Screen names by id.
    pub screens: &'a HashMap<String, String>,
}

/// A backend as the links see it.
pub struct BackendSide<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub found: &'a Assembled,
}

fn module_name(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    let stem = name.split('.').next().unwrap_or(name);
    if stem == "index" {
        file.rsplit('/').nth(1).unwrap_or(stem).to_string()
    } else {
        stem.to_string()
    }
}

fn callers_of(client: &ClientSide, call: &ClientCall) -> Vec<EndpointCaller> {
    let one = |screen: Option<&String>| EndpointCaller {
        repo: client.name.to_string(),
        repo_path: client.path.to_string(),
        name: screen.map(|id| client.screens.get(id).cloned().unwrap_or_else(|| id.clone())).unwrap_or_else(|| module_name(&call.file)),
        screen: screen.cloned(),
        file: call.file.clone(),
        line: call.line,
    };
    if call.screens.is_empty() {
        vec![one(None)]
    } else {
        call.screens.iter().map(|s| one(Some(s))).collect()
    }
}

/// What calls each endpoint (by `METHOD /path`) from the client apps.
pub fn callers(backend: &Assembled, clients: &[ClientSide]) -> HashMap<String, Vec<EndpointCaller>> {
    let endpoints = flat(backend);
    let list: Vec<&Endpoint> = endpoints.iter().map(|(e, _)| *e).collect();
    let matcher = Matcher::new(&list);
    let mut out: HashMap<String, Vec<EndpointCaller>> = HashMap::new();
    for client in clients {
        for (call, verdict) in client.scan.calls.iter().zip(matcher.join(&client.scan.calls)) {
            if let Verdict::Endpoint(i) = verdict {
                out.entry(list[i].key()).or_default().extend(callers_of(client, call));
            }
        }
    }
    for list in out.values_mut() {
        list.sort_by(|a, b| (&a.repo, a.screen.is_none(), &a.name, &a.file, a.line).cmp(&(&b.repo, b.screen.is_none(), &b.name, &b.file, b.line)));
        list.dedup();
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UseState {
    /// A handler of a connected backend answers it.
    Known,
    /// It asks a connected backend for something no handler answers.
    Missing,
    /// It goes somewhere else, or no backend is connected.
    #[default]
    Elsewhere,
}

/// One request a screen's code makes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreenUse {
    pub method: String,
    /// The endpoint's full path when one answers, else the path as the client wrote it.
    pub path: String,
    pub file: String,
    pub line: u32,
    pub state: UseState,
    /// The backend that answers it, or the one it seems meant for.
    pub repo: Option<String>,
    pub repo_path: Option<String>,
    pub domain: Option<String>,
    pub domain_name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreenUses {
    /// Backends of the same project.
    pub backends: u32,
    /// The code is being read.
    pub scanning: bool,
    pub uses: Vec<ScreenUse>,
}

/// Every call of a client matched against the backends: the first backend that answers wins, then one it seems meant for.
pub fn placed(calls: &[ClientCall], backends: &[BackendSide]) -> Vec<ScreenUse> {
    let mut out: Vec<ScreenUse> = calls.iter().map(|c| ScreenUse { method: c.method.clone(), path: c.sent(), file: c.file.clone(), line: c.line, ..ScreenUse::default() }).collect();
    for backend in backends {
        let endpoints = flat(backend.found);
        let list: Vec<&Endpoint> = endpoints.iter().map(|(e, _)| *e).collect();
        for (i, verdict) in Matcher::new(&list).join(calls).into_iter().enumerate() {
            let u = &mut out[i];
            match verdict {
                Verdict::Endpoint(e) if u.state != UseState::Known => {
                    let (endpoint, domain) = endpoints[e];
                    *u = ScreenUse {
                        method: endpoint.method.clone(),
                        path: endpoint.path.clone(),
                        state: UseState::Known,
                        repo: Some(backend.name.to_string()),
                        repo_path: Some(backend.path.to_string()),
                        domain: Some(domain.to_string()),
                        domain_name: backend.found.map.find(domain).map(|(_, d)| d.name.clone()),
                        ..u.clone()
                    };
                }
                Verdict::Missing if u.state == UseState::Elsewhere => {
                    u.state = UseState::Missing;
                    u.repo = Some(backend.name.to_string());
                    u.repo_path = Some(backend.path.to_string());
                }
                _ => {}
            }
        }
    }
    out
}

/// What one screen requests, endpoints that answer first.
pub fn screen_uses(screen: &str, calls: &[ClientCall], backends: &[BackendSide]) -> Vec<ScreenUse> {
    let mut uses: Vec<ScreenUse> = placed(calls, backends).into_iter().zip(calls).filter(|(_, c)| c.screens.iter().any(|s| s == screen)).map(|(u, _)| u).collect();
    let rank = |s: UseState| match s {
        UseState::Missing => 0,
        UseState::Known => 1,
        UseState::Elsewhere => 2,
    };
    uses.sort_by(|a, b| (rank(a.state), &a.path, crate::domains::method_rank(&a.method), &a.file, a.line).cmp(&(rank(b.state), &b.path, crate::domains::method_rank(&b.method), &b.file, b.line)));
    uses.dedup_by(|a, b| a.method == b.method && a.path == b.path && a.state == b.state && a.repo_path == b.repo_path);
    uses
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ImpactKind {
    Removed,
    /// The same handler now answers another path or method.
    Moved,
    /// What it takes, returns or who may call it changed.
    Changed,
}

/// An endpoint a change touches, with what calls it today.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ImpactChange {
    pub kind: ImpactKind,
    pub method: String,
    /// The path before the change.
    pub path: String,
    /// Where it moved, or what changed about it.
    pub detail: Option<String>,
    pub file: String,
    pub line: u32,
    pub callers: Vec<EndpointCaller>,
}

/// A client call no handler answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BrokenCall {
    pub method: String,
    pub path: String,
    /// The backend it seems meant for.
    pub backend: String,
    pub caller: EndpointCaller,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ImpactView {
    /// What the change was compared with, as a short commit.
    pub base: Option<String>,
    /// Endpoints that were removed, moved or changed.
    pub changes: Vec<ImpactChange>,
    /// Calls that reach no endpoint and are not explained by `changes`.
    pub broken: Vec<BrokenCall>,
    /// Screens across the connected apps that call a touched endpoint.
    pub screens: u32,
    /// Names of the connected repositories that were checked.
    pub checked: Vec<String>,
    /// Connected repositories whose code is still being read.
    pub scanning: bool,
    /// This repository has endpoints or calls a backend, so a change here can reach another repository.
    pub applies: bool,
}

fn key_of(e: &Endpoint) -> String {
    format!("{} {}", e.method.to_ascii_uppercase(), path_key(&e.path))
}

fn differs(before: &Endpoint, after: &Endpoint) -> Option<String> {
    let mut parts = Vec::new();
    let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "–".to_string());
    if before.request != after.request {
        parts.push(format!("request {} → {}", show(&before.request), show(&after.request)));
    }
    if before.response != after.response {
        parts.push(format!("response {} → {}", show(&before.response), show(&after.response)));
    }
    if before.auth != after.auth {
        let list = |a: &[String]| if a.is_empty() { "–".to_string() } else { a.join(", ") };
        parts.push(format!("guard {} → {}", list(&before.auth), list(&after.auth)));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Endpoints that were removed, moved or changed between two readings of a backend.
pub fn endpoint_changes(before: &[Endpoint], after: &[Endpoint]) -> Vec<(ImpactKind, Endpoint, Option<String>)> {
    let now: HashMap<String, &Endpoint> = after.iter().map(|e| (key_of(e), e)).collect();
    let was: HashSet<String> = before.iter().map(key_of).collect();
    let mut added: Vec<&Endpoint> = after.iter().filter(|e| !was.contains(&key_of(e))).collect();
    let mut out = Vec::new();
    for e in before {
        match now.get(&key_of(e)) {
            Some(same) => {
                if let Some(detail) = differs(e, same) {
                    out.push((ImpactKind::Changed, e.clone(), Some(detail)));
                }
            }
            None => {
                let twin = added.iter().position(|a| !e.handler.is_empty() && a.handler == e.handler && a.file == e.file).or_else(|| added.iter().position(|a| !e.handler.is_empty() && a.handler == e.handler && a.method == e.method));
                match twin {
                    Some(i) => {
                        let to = added.remove(i);
                        out.push((ImpactKind::Moved, e.clone(), Some(to.key())));
                    }
                    None => out.push((ImpactKind::Removed, e.clone(), None)),
                }
            }
        }
    }
    out.sort_by(|a, b| (&a.1.path, crate::domains::method_rank(&a.1.method)).cmp(&(&b.1.path, crate::domains::method_rank(&b.1.method))));
    out
}

/// What a backend change does to the client apps: who calls each touched endpoint today, and calls that already reach nothing.
pub fn backend_impact(before: &[Endpoint], after: &Assembled, backend: &str, clients: &[ClientSide]) -> (Vec<ImpactChange>, Vec<BrokenCall>) {
    let changed = endpoint_changes(before, &flat(after).into_iter().map(|(e, _)| e.clone()).collect::<Vec<_>>());
    let old: Vec<&Endpoint> = before.iter().collect();
    let old_matcher = Matcher::new(&old);
    let now = flat(after);
    let now_list: Vec<&Endpoint> = now.iter().map(|(e, _)| *e).collect();
    let now_matcher = Matcher::new(&now_list);
    let mut by_key: HashMap<String, Vec<EndpointCaller>> = HashMap::new();
    let mut broken = Vec::new();
    for client in clients {
        let was = old_matcher.join(&client.scan.calls);
        let is = now_matcher.join(&client.scan.calls);
        for (i, call) in client.scan.calls.iter().enumerate() {
            if let Verdict::Endpoint(e) = was[i] {
                by_key.entry(key_of(old[e])).or_default().extend(callers_of(client, call));
            } else if is[i] == Verdict::Missing {
                broken.extend(callers_of(client, call).into_iter().map(|caller| BrokenCall { method: call.method.clone(), path: call.sent(), backend: backend.to_string(), caller }));
            }
        }
    }
    let changes = changed
        .into_iter()
        .map(|(kind, e, detail)| {
            let mut callers = by_key.get(&key_of(&e)).cloned().unwrap_or_default();
            callers.sort_by(|a, b| (&a.repo, a.screen.is_none(), &a.name, &a.file, a.line).cmp(&(&b.repo, b.screen.is_none(), &b.name, &b.file, b.line)));
            callers.dedup();
            ImpactChange { kind, method: e.method, path: e.path, detail, file: e.file, line: e.line, callers }
        })
        .collect();
    (changes, broken)
}

/// Calls in the changed files of a client app that no connected backend answers.
pub fn client_impact(client: &ClientSide, changed: &[String], backends: &[BackendSide]) -> Vec<BrokenCall> {
    let files: HashSet<&str> = changed.iter().map(String::as_str).collect();
    placed(&client.scan.calls, backends)
        .into_iter()
        .zip(&client.scan.calls)
        .filter(|(u, c)| u.state == UseState::Missing && files.contains(c.file.as_str()))
        .flat_map(|(u, c)| callers_of(client, c).into_iter().map(move |caller| BrokenCall { method: c.method.clone(), path: c.sent(), backend: u.repo.clone().unwrap_or_default(), caller }))
        .collect()
}

/// How many screens a set of changes and broken calls reach, across repositories.
pub fn screens_reached(changes: &[ImpactChange], broken: &[BrokenCall]) -> u32 {
    let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for c in changes.iter().flat_map(|c| &c.callers).chain(broken.iter().map(|b| &b.caller)) {
        if let Some(screen) = &c.screen {
            seen.insert((&c.repo_path, screen));
        }
    }
    seen.len() as u32
}

/// A connected repository and how its calls and endpoints meet this one's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedRepoView {
    pub path: String,
    pub name: String,
    /// The folder is on this Mac and can be read.
    pub available: bool,
    pub scanning: bool,
    pub endpoints: u32,
    pub calls: u32,
    /// Calls between it and this repository that an endpoint answers.
    pub matched: u32,
    /// Calls between it and this repository that no handler answers.
    pub missing: u32,
    pub screens: u32,
}

/// A repository that seems to belong with this one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkSuggestion {
    pub path: String,
    pub name: String,
    pub reasons: Vec<String>,
    pub matched: u32,
    pub calls: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinksView {
    pub project: Option<crate::project::Project>,
    /// This repository's own side.
    pub own: LinkedRepoView,
    pub repos: Vec<LinkedRepoView>,
    pub suggestions: Vec<LinkSuggestion>,
    /// Other repositories are still being looked at.
    pub suggesting: bool,
}

/// The account or organization a remote belongs to: `git@github.com:acme/shop-api.git` → `acme`.
pub fn remote_owner(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/').map(|(_, p)| p)?,
        None => url.split_once(':').map(|(_, p)| p)?,
    };
    let mut parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    parts.pop()?;
    (!parts.is_empty()).then(|| parts.join("/").to_lowercase())
}

const ROLES: &[&str] = &["api", "backend", "back", "server", "service", "services", "web", "frontend", "front", "client", "mobile", "app", "apps", "admin", "ios", "android", "ui", "native", "rn", "site", "dashboard", "be", "fe"];

/// A repository's name without the word that says which part of the product it is: `shop-api` and `shop-web` → `shop`.
pub fn name_stem(name: &str) -> String {
    let words: Vec<String> = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
    let kept: Vec<&str> = words.iter().map(String::as_str).filter(|w| !ROLES.contains(w)).collect();
    kept.join("-")
}

/// Whether two repositories look like parts of one product by name and remote alone. Returns the reasons.
pub fn kinship(a: (&str, Option<&str>), b: (&str, Option<&str>)) -> Vec<String> {
    let mut reasons = Vec::new();
    let owners = (a.1.and_then(remote_owner), b.1.and_then(remote_owner));
    if let (Some(x), Some(y)) = &owners
        && x == y
    {
        reasons.push(t!("Same owner on the git host: {x}", "git 호스트의 소유자가 같아요: {x}"));
    }
    let (x, y) = (name_stem(a.0), name_stem(b.0));
    if !x.is_empty() && x == y && a.0 != b.0 {
        reasons.push(t!("Both are named {x}", "둘 다 이름이 {x}예요"));
    }
    reasons
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::{assemble, DomainScan};

    fn endpoint(method: &str, path: &str, handler: &str) -> Endpoint {
        Endpoint { method: method.into(), path: path.into(), file: format!("api/{}.py", handler.split('_').next_back().unwrap_or(handler)), line: 3, handler: handler.into(), ..Endpoint::default() }
    }

    fn call(method: &str, path: &str) -> ClientCall {
        ClientCall { method: method.into(), path: tidy_path(path), file: "src/api.ts".into(), line: 1, ..ClientCall::default() }
    }

    fn backend() -> Vec<Endpoint> {
        vec![
            endpoint("GET", "/api/v1/staff/invoices", "list_invoices"),
            endpoint("POST", "/api/v1/staff/invoices", "create_invoice"),
            endpoint("GET", "/api/v1/staff/invoices/{invoice_id}", "get_invoice"),
            endpoint("POST", "/api/v1/staff/invoices/{invoice_id}/send", "send_invoice"),
            endpoint("GET", "/api/v1/staff/customers", "list_customers"),
            endpoint("POST", "/api/v1/auth/login", "login"),
            endpoint("POST", "/webhooks/card-gateway", "webhook"),
        ]
    }

    fn verdicts(calls: &[ClientCall]) -> Vec<Verdict> {
        let endpoints = backend();
        let list: Vec<&Endpoint> = endpoints.iter().collect();
        Matcher::new(&list).join(calls)
    }

    #[test]
    fn paths_are_tidied_to_one_template_form() {
        assert_eq!(tidy_path("/users/:id/posts?page=1"), "/users/{id}/posts");
        assert_eq!(tidy_path("users//{id}/#top"), "/users/{id}");
        assert_eq!(tidy_path(""), "/");
    }

    #[test]
    fn a_base_url_gives_its_path_and_a_host_that_is_not_this_machine() {
        assert_eq!(split_base("http://localhost:8000/api/v1/"), ("/api/v1".into(), None));
        assert_eq!(split_base("https://api.acme.dev"), (String::new(), Some("api.acme.dev".into())));
        assert_eq!(split_base("/api"), ("/api".into(), None));
        assert_eq!(split_base("http://10.0.2.2:3000/v2"), ("/v2".into(), None));
    }

    #[test]
    fn template_parameters_meet_whatever_they_are_called() {
        let got = verdicts(&[call("GET", "/api/v1/staff/invoices/{id}"), call("POST", "/api/v1/staff/invoices/:invoiceId/send"), call("GET", "/api/v1/staff/invoices/{}")]);
        assert_eq!(got, vec![Verdict::Endpoint(2), Verdict::Endpoint(3), Verdict::Endpoint(2)]);
    }

    #[test]
    fn a_base_url_from_the_code_is_joined_before_matching() {
        let mut c = call("GET", "/staff/customers");
        c.base = Some("/api/v1".into());
        assert_eq!(verdicts(&[c]), vec![Verdict::Endpoint(4)]);
    }

    #[test]
    fn a_prefix_two_calls_agree_on_is_trusted() {
        let got = verdicts(&[call("GET", "/staff/invoices"), call("GET", "/staff/customers"), call("POST", "/auth/login")]);
        assert_eq!(got, vec![Verdict::Endpoint(0), Verdict::Endpoint(4), Verdict::Endpoint(5)]);
    }

    #[test]
    fn one_short_call_alone_is_not_enough_to_guess_a_prefix() {
        let endpoints = [endpoint("GET", "/internal/health", "health"), endpoint("GET", "/internal/users", "users")];
        let list: Vec<&Endpoint> = endpoints.iter().collect();
        assert_eq!(Matcher::new(&list).join(&[call("GET", "/health")]), vec![Verdict::Elsewhere]);
    }

    #[test]
    fn a_proxy_prefix_on_the_client_is_taken_off() {
        let endpoints = [endpoint("GET", "/articles", "list"), endpoint("GET", "/articles/{slug}", "get"), endpoint("GET", "/tags", "tags")];
        let list: Vec<&Endpoint> = endpoints.iter().collect();
        let got = Matcher::new(&list).join(&[call("GET", "/api/articles"), call("GET", "/api/tags"), call("GET", "/api/articles/{slug}")]);
        assert_eq!(got, vec![Verdict::Endpoint(0), Verdict::Endpoint(2), Verdict::Endpoint(1)]);
    }

    #[test]
    fn the_method_has_to_match_and_any_matches_all() {
        let got = verdicts(&[call("DELETE", "/api/v1/staff/customers"), call("ANY", "/api/v1/staff/customers")]);
        assert_eq!(got, vec![Verdict::Missing, Verdict::Endpoint(4)]);
    }

    #[test]
    fn a_call_into_the_backends_paths_with_no_handler_is_missing_and_others_go_elsewhere() {
        let mut outside = call("GET", "/v1/charges");
        outside.host = Some("api.cards.example".into());
        let got = verdicts(&[call("GET", "/staff/invoices"), call("GET", "/staff/customers"), call("POST", "/staff/invoices/{id}/archive"), call("GET", "/session"), outside, call("GET", "/api/v1/staff/reports/revenue")]);
        assert_eq!(got, vec![Verdict::Endpoint(0), Verdict::Endpoint(4), Verdict::Missing, Verdict::Elsewhere, Verdict::Elsewhere, Verdict::Missing]);
    }

    #[test]
    fn a_client_that_matches_nothing_is_not_told_its_calls_are_missing() {
        assert_eq!(verdicts(&[call("GET", "/api/v1/staff/payroll")]), vec![Verdict::Elsewhere]);
        assert_eq!(verdicts(&[call("GET", "/staff/payroll")]), vec![Verdict::Elsewhere]);
    }

    fn found(endpoints: Vec<Endpoint>) -> Assembled {
        assemble(None, &DomainScan { endpoints, ..DomainScan::default() })
    }

    fn client_scan() -> ClientScan {
        let mut list = call("GET", "/staff/invoices");
        list.screens = vec!["invoices".into(), "dashboard".into()];
        list.file = "src/api/invoices.ts".into();
        list.line = 8;
        let mut send = call("POST", "/staff/invoices/{id}/send");
        send.screens = vec!["invoice".into()];
        send.file = "src/api/invoices.ts".into();
        send.line = 20;
        let mut customers = call("GET", "/staff/customers");
        customers.file = "src/jobs/sync.ts".into();
        ClientScan { calls: vec![list, send, customers], ..ClientScan::default() }
    }

    fn names() -> HashMap<String, String> {
        HashMap::from([("invoices".to_string(), "Invoices".to_string()), ("invoice".to_string(), "Invoice".to_string()), ("dashboard".to_string(), "Dashboard".to_string())])
    }

    #[test]
    fn an_endpoint_lists_the_screens_that_call_it_and_modules_no_screen_reaches() {
        let found = found(backend());
        let (scan, screens) = (client_scan(), names());
        let by = callers(&found, &[ClientSide { name: "web", path: "/c/web", scan: &scan, screens: &screens }]);
        let list: Vec<(&str, Option<&str>, u32)> = by["GET /api/v1/staff/invoices"].iter().map(|c| (c.name.as_str(), c.screen.as_deref(), c.line)).collect();
        assert_eq!(list, vec![("Dashboard", Some("dashboard"), 8), ("Invoices", Some("invoices"), 8)]);
        let module = &by["GET /api/v1/staff/customers"][0];
        assert_eq!((module.name.as_str(), module.screen.as_deref(), module.repo.as_str()), ("sync", None, "web"));
    }

    #[test]
    fn a_screen_lists_the_endpoints_it_uses_with_their_domain() {
        let found = found(backend());
        let scan = client_scan();
        let uses = screen_uses("invoice", &scan.calls, &[BackendSide { name: "ledger", path: "/c/ledger", found: &found }]);
        assert_eq!(uses.len(), 1);
        assert_eq!((uses[0].method.as_str(), uses[0].path.as_str(), uses[0].state), ("POST", "/api/v1/staff/invoices/{invoice_id}/send", UseState::Known));
        assert_eq!(uses[0].repo.as_deref(), Some("ledger"));
        assert!(uses[0].domain.is_some() && uses[0].domain_name.is_some());
        let alone = screen_uses("invoice", &scan.calls, &[]);
        assert_eq!((alone[0].state, alone[0].path.as_str()), (UseState::Elsewhere, "/staff/invoices/{id}/send"));
    }

    #[test]
    fn removed_moved_and_changed_endpoints_are_told_apart() {
        let before = backend();
        let mut after = backend();
        after.retain(|e| e.handler != "list_customers");
        after.iter_mut().find(|e| e.handler == "send_invoice").expect("send").path = "/api/v1/staff/invoices/{invoice_id}/deliver".into();
        after.iter_mut().find(|e| e.handler == "create_invoice").expect("create").request = Some("InvoiceCreateV2".into());
        after.iter_mut().find(|e| e.handler == "get_invoice").expect("get").path = "/api/v1/staff/invoices/{id}".into();
        let got: Vec<(ImpactKind, String, Option<String>)> = endpoint_changes(&before, &after).into_iter().map(|(k, e, d)| (k, e.key(), d)).collect();
        assert_eq!(
            got,
            vec![
                (ImpactKind::Removed, "GET /api/v1/staff/customers".to_string(), None),
                (ImpactKind::Changed, "POST /api/v1/staff/invoices".to_string(), Some("request – → InvoiceCreateV2".to_string())),
                (ImpactKind::Moved, "POST /api/v1/staff/invoices/{invoice_id}/send".to_string(), Some("POST /api/v1/staff/invoices/{invoice_id}/deliver".to_string())),
            ]
        );
    }

    #[test]
    fn a_backend_change_names_the_screens_it_reaches() {
        let before = backend();
        let mut after = backend();
        after.retain(|e| e.handler != "send_invoice" && e.handler != "list_customers");
        let after = found(after);
        let (mut scan, screens) = (client_scan(), names());
        let mut stale = call("GET", "/staff/payroll");
        stale.screens = vec!["dashboard".into()];
        scan.calls.push(stale);
        let (changes, broken) = backend_impact(&before, &after, "ledger", &[ClientSide { name: "web", path: "/c/web", scan: &scan, screens: &screens }]);
        let rows: Vec<(ImpactKind, &str, Vec<&str>)> = changes.iter().map(|c| (c.kind, c.path.as_str(), c.callers.iter().map(|x| x.name.as_str()).collect())).collect();
        assert_eq!(rows, vec![(ImpactKind::Removed, "/api/v1/staff/customers", vec!["sync"]), (ImpactKind::Removed, "/api/v1/staff/invoices/{invoice_id}/send", vec!["Invoice"])]);
        assert_eq!(broken.len(), 1, "a call that had no handler before the change either");
        assert_eq!((broken[0].path.as_str(), broken[0].caller.name.as_str()), ("/staff/payroll", "Dashboard"));
        assert_eq!(screens_reached(&changes, &broken), 2);
    }

    #[test]
    fn a_client_change_flags_new_calls_no_backend_answers() {
        let found = found(backend());
        let (mut scan, screens) = (client_scan(), names());
        let mut new = call("PUT", "/staff/invoices/{id}/archive");
        new.file = "src/screens/Invoice.tsx".into();
        new.screens = vec!["invoice".into()];
        scan.calls.push(new);
        let client = ClientSide { name: "web", path: "/c/web", scan: &scan, screens: &screens };
        let backends = [BackendSide { name: "ledger", path: "/c/ledger", found: &found }];
        assert!(client_impact(&client, &["src/api/invoices.ts".to_string()], &backends).is_empty());
        let broken = client_impact(&client, &["src/screens/Invoice.tsx".to_string()], &backends);
        assert_eq!(broken.len(), 1);
        assert_eq!((broken[0].backend.as_str(), broken[0].caller.screen.as_deref()), ("ledger", Some("invoice")));
    }

    #[test]
    fn a_scan_is_saved_with_each_file_and_screen_once() {
        let scan = ClientScan { head: Some("abc".into()), bases: vec!["http://localhost:8000/api/v1".into()], ..client_scan() };
        let text = serde_json::to_string(&scan).expect("json");
        assert_eq!(text.matches("src/api/invoices.ts").count(), 1);
        assert_eq!(serde_json::from_str::<ClientScan>(&text).expect("back"), scan);
    }

    #[test]
    fn owners_and_names_say_which_repositories_belong_together() {
        assert_eq!(remote_owner("git@github.com:acme/shop-api.git").as_deref(), Some("acme"));
        assert_eq!(remote_owner("https://gitlab.com/acme/platform/shop-web").as_deref(), Some("acme/platform"));
        assert_eq!(remote_owner("/srv/git/shop.git"), None);
        assert_eq!(name_stem("shop-api"), name_stem("Shop_Web"));
        let reasons = kinship(("shop-api", Some("git@github.com:acme/shop-api.git")), ("shop-web", Some("https://github.com/acme/shop-web")));
        assert_eq!(reasons, vec!["Same owner on the git host: acme", "Both are named shop"]);
        assert!(kinship(("shop-api", None), ("notes", None)).is_empty());
    }
}
