//! Loads `corpus/*.txtar` and lays what the readers found and what a person expected side by side.
#![allow(dead_code)]

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use tl_core::ScanScope;
use tl_core::api_links::ClientScan;
use tl_core::domains::{CallKind, DomainScan, JobKind};
use tl_core::map::FeatureMap;
use tl_core::ports::FeatureMaps;

pub struct Repo(pub PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

pub fn repo(files: &[(String, String)]) -> Repo {
    let dir = std::env::temp_dir().join(format!("tl-corpus-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    for (path, text) in files {
        let at = dir.join(path);
        fs::create_dir_all(at.parent().expect("a folder")).expect("folder");
        fs::write(at, text).expect("file");
    }
    Repo(dir)
}

/// One line of what a repository holds. `GET /orders | app/orders.py | read | auth=user` or `table orders | Order | app/models.py | users`.
#[derive(Clone, Debug, PartialEq)]
pub struct Expect {
    pub key: String,
    /// Compared as part of what the line is; an empty column in the corpus asks nothing.
    pub columns: Vec<String>,
    /// Compared once the line was found, so the report says what differs.
    pub attrs: Vec<(String, String)>,
}

const ATTRS: &[&str] = &["auth", "req", "res"];

impl Expect {
    fn parse(line: &str) -> Self {
        let mut parts = line.split(" | ").map(str::trim);
        let key = parts.next().unwrap_or_default().trim_end_matches(" |").to_string();
        let mut columns = Vec::new();
        let mut attrs = Vec::new();
        for p in parts {
            let p = p.trim_matches('|').trim();
            match p.split_once('=').filter(|(k, _)| ATTRS.contains(k)) {
                Some((k, v)) => attrs.push((k.to_string(), v.to_string())),
                None => columns.push(p.to_string()),
            }
        }
        Self { key, columns, attrs }
    }

    pub fn group(&self) -> &str {
        match self.key.split(' ').next().unwrap_or_default() {
            word @ ("table" | "job" | "call" | "screen" | "client" | "domain") => word,
            _ => "endpoint",
        }
    }

    pub fn attr(&self, key: &str) -> String {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default()
    }

    pub fn same(&self, want: &Expect) -> bool {
        let relations = |s: &str| {
            let mut names: Vec<&str> = s.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
            names.sort();
            names.join(", ")
        };
        self.key == want.key
            && want.columns.iter().enumerate().all(|(i, w)| {
                let got = self.columns.get(i).map(String::as_str).unwrap_or_default();
                // A table with no relations is a claim; an endpoint with no handler column is not.
                if self.group() == "table" && i == 2 { relations(got) == relations(w) } else { w.is_empty() || got == w }
            })
    }
}

impl fmt::Display for Expect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.key)?;
        for c in &self.columns {
            write!(f, " | {c}")?;
        }
        for (k, v) in self.attrs.iter().filter(|(_, v)| !v.is_empty()) {
            write!(f, " | {k}={v}")?;
        }
        Ok(())
    }
}

pub struct Case {
    pub name: String,
    pub files: Vec<(String, String)>,
    pub frameworks: Option<String>,
    pub expect: Vec<Expect>,
}

impl Case {
    fn parse(name: &str, text: &str) -> Self {
        let mut files: Vec<(String, String)> = Vec::new();
        for line in text.split_inclusive('\n') {
            let head = line.trim_end().strip_prefix("-- ").and_then(|l| l.strip_suffix(" --"));
            match (head, files.last_mut()) {
                (Some(path), _) => files.push((path.to_string(), String::new())),
                (None, Some((_, body))) => body.push_str(line),
                (None, None) => {}
            }
        }
        let at = files.iter().position(|(p, _)| p == "expect").unwrap_or_else(|| panic!("{name} has no -- expect --"));
        let (_, expect) = files.remove(at);
        let lines: Vec<&str> = expect.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        Self {
            name: name.to_string(),
            files,
            frameworks: lines.iter().find_map(|l| l.strip_prefix("frameworks").map(|f| f.trim().to_string())),
            expect: lines.iter().filter(|l| !l.starts_with("frameworks")).map(|l| Expect::parse(l)).collect(),
        }
    }

    pub fn load(path: &Path) -> Self {
        Self::parse(&path.file_stem().unwrap_or_default().to_string_lossy(), &fs::read_to_string(path).expect("case"))
    }

    pub fn write(&self) -> Repo {
        repo(&self.files)
    }
}

pub fn cases() -> Vec<Case> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut paths: Vec<PathBuf> = fs::read_dir(dir).expect("corpus").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txtar")).collect();
    paths.sort();
    paths.iter().map(|p| Case::load(p)).collect()
}

pub struct Read {
    pub domains: DomainScan,
    pub map: FeatureMap,
    pub calls: ClientScan,
}

pub fn read(repo: &Repo) -> Read {
    let maps = tl_project::LocalMaps::default();
    let scope = ScanScope::default();
    let map = maps.draft(&repo.0, None, &scope);
    let calls = maps.scan_calls(&repo.0, &scope, &map);
    Read { domains: maps.scan_domains(&repo.0, &scope), map, calls }
}

/// What was found, one line each, in the corpus's own words.
pub fn rows(found: &Read) -> Vec<Expect> {
    let mut out = Vec::new();
    let line = |key: String, columns: Vec<String>, attrs: Vec<(&str, String)>| Expect { key, columns, attrs: attrs.into_iter().map(|(k, v)| (k.to_string(), v)).collect() };
    for e in &found.domains.endpoints {
        out.push(line(e.key(), vec![e.file.clone(), e.handler.clone()], vec![("auth", e.auth.join(", ")), ("req", e.request.clone().unwrap_or_default()), ("res", e.response.clone().unwrap_or_default())]));
    }
    for t in &found.domains.tables {
        out.push(line(format!("table {}", t.name), vec![t.entity.clone(), t.file.clone(), t.relations.iter().map(|r| r.to.as_str()).collect::<Vec<_>>().join(", ")], vec![]));
    }
    for j in &found.domains.jobs {
        let kind = match j.kind {
            JobKind::Task => "task",
            JobKind::Cron => "cron",
            JobKind::Consumer => "consumer",
        };
        out.push(line(format!("job {kind} {}", j.name), vec![j.file.clone(), j.schedule.clone().unwrap_or_default()], vec![]));
    }
    for d in &tl_core::domains::assemble(None, &found.domains).details {
        let read: std::collections::BTreeSet<&str> = d.uses.iter().map(|u| u.table.as_str()).collect();
        let read = if read.is_empty() { "nothing".to_string() } else { read.into_iter().collect::<Vec<_>>().join(", ") };
        out.push(line(format!("domain {}", d.id), vec![format!("{} endpoints, {} tables, {} jobs", d.endpoints.len(), d.tables.len(), d.jobs.len()), format!("reads {read}")], vec![]));
    }
    for c in &found.domains.calls {
        let kind = if c.kind == CallKind::Http { "http" } else { "queue" };
        out.push(line(format!("call {kind} {}", c.via), vec![c.target.clone().unwrap_or_default(), c.file.clone()], vec![]));
    }
    for (area, s) in found.map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (&a.name, s))) {
        let parent = s.parent.as_ref().and_then(|p| found.map.areas.iter().flat_map(|a| &a.screens).find(|x| x.id == *p)).map(|x| x.route.clone()).unwrap_or_default();
        out.push(line(format!("screen {}", s.route), vec![s.files.join(", "), s.name.clone(), area.clone(), parent], vec![]));
    }
    let route = |id: &str| found.map.areas.iter().flat_map(|a| &a.screens).find(|s| s.id == id).map(|s| s.route.clone()).unwrap_or_else(|| id.to_string());
    for c in &found.calls.calls {
        let on: Vec<String> = c.screens.iter().map(|id| route(id)).collect();
        out.push(line(format!("client {} {}{}", c.method, c.base.as_deref().unwrap_or_default(), c.path), vec![c.file.clone(), if on.is_empty() { "none".to_string() } else { on.join(", ") }], vec![]));
    }
    out
}
