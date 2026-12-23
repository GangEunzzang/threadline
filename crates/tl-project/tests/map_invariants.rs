//! What holds for every map whatever the repository: each figure is the length of its list, everything found is in one
//! place, nothing points at something that isn't there, and no text makes a reader panic. Checked on every repository
//! of the corpus and every committed fixture, as they are and damaged.

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use support::{Repo, cases, repo};
use tl_core::ScanScope;
use tl_core::domains::{
    Assembled, DomainHitKind, DomainMap, DomainScan, Owners, assemble, page, search,
};
use tl_core::map::FeatureMap;
use tl_core::ports::FeatureMaps;

type Files = Vec<(String, String)>;

fn fixture_files(dir: &Path, base: &Path, out: &mut Files) {
    let mut entries: Vec<_> = fs::read_dir(dir).expect("fixture").flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if !path.ends_with("node_modules") {
                fixture_files(&path, base, out);
            }
        } else if let Ok(text) = fs::read_to_string(&path) {
            out.push((path.strip_prefix(base).expect("inside").to_string_lossy().into_owned(), text));
        }
    }
}

fn repositories() -> Vec<(String, Files)> {
    let mut out: Vec<(String, Files)> = cases().into_iter().map(|c| (c.name, c.files)).collect();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/e2e/fixtures");
    for name in ["api", "ledger", "ledger-web", "messy", "parcel", "pocket", "shop"] {
        let mut files = Vec::new();
        fixture_files(&fixtures.join(name), &fixtures.join(name), &mut files);
        out.push((name.to_string(), files));
    }
    out
}

struct Seen {
    scan: DomainScan,
    found: Assembled,
    screens: FeatureMap,
}

fn read(at: &Repo) -> Seen {
    let maps = tl_project::LocalMaps::default();
    let scope = ScanScope::default();
    let screens = maps.draft(&at.0, Some("npm test"), &scope);
    let _ = maps.scan_calls(&at.0, &scope, &screens);
    let scan = maps.scan_domains(&at.0, &scope);
    Seen { found: assemble(None, &scan), scan, screens }
}

/// Every endpoint, table and job of a map with the domain it is in.
fn placed(found: &Assembled) -> BTreeSet<(String, String)> {
    found
        .details
        .iter()
        .flat_map(|d| {
            let parts = d.endpoints.iter().map(|e| format!("{} {}", e.key(), e.file)).chain(d.tables.iter().map(|t| format!("table {} {} {}", t.name, t.entity, t.file))).chain(d.jobs.iter().map(|j| format!("job {} {}", j.name, j.file)));
            parts.map(|p| (p, d.id.clone())).collect::<Vec<_>>()
        })
        .collect()
}

fn check_domains(name: &str, seen: &Seen, files: &Files) {
    let Seen { scan, found, .. } = seen;
    let ids: Vec<&str> = found.map.domains().map(|(_, d)| d.id.as_str()).collect();
    let once: BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(ids.len(), once.len(), "{name}: a domain sits in two areas: {ids:?}");
    let detailed: BTreeSet<&str> = found.details.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(once, detailed, "{name}: the areas and the domains' pages list the same domains");
    assert!(found.map.areas.iter().all(|a| !a.domains.is_empty() && !a.name.trim().is_empty()), "{name}: an area is empty or has no name");
    let areas: BTreeSet<&str> = found.map.areas.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(areas.len(), found.map.areas.len(), "{name}: two areas share a name");

    let on_map = placed(found);
    let of = |kind: &str| on_map.iter().filter(|(p, _)| p.starts_with(kind)).count();
    let distinct: BTreeSet<String> = scan.endpoints.iter().map(|e| format!("{} {}", e.key(), e.file)).collect();
    let shown: BTreeSet<String> = on_map.iter().filter(|(p, _)| !p.starts_with("table ") && !p.starts_with("job ")).map(|(p, _)| p.clone()).collect();
    let lost: Vec<&String> = distinct.difference(&shown).collect();
    let doubled: BTreeMap<String, usize> = scan.endpoints.iter().fold(BTreeMap::new(), |mut m, e| {
        *m.entry(e.key()).or_default() += 1;
        m
    });
    assert!(lost.iter().all(|l| doubled.iter().any(|(k, n)| *n > 1 && l.starts_with(k.as_str()))), "{name}: read from the code and on no domain: {lost:?}");
    assert_eq!(of("table "), scan.tables.iter().map(|t| (&t.name, &t.entity, &t.file)).collect::<BTreeSet<_>>().len(), "{name}: tables");
    assert_eq!(found.details.iter().map(|d| d.jobs.len()).sum::<usize>(), scan.jobs.len(), "{name}: jobs");

    let path = |p: &str| files.iter().any(|(f, _)| f == p);
    let owners = Owners::of(&found.map);
    for d in &found.details {
        assert!(d.tables.iter().all(|t| !t.name.trim().is_empty()) && d.jobs.iter().all(|j| !j.name.trim().is_empty()) && d.endpoints.iter().all(|e| e.path.starts_with('/')), "{name}: something on {} has no name", d.id);
        let whole = page(&d.endpoints, "", None, 0, 500, Vec::new());
        assert_eq!((whole.total as usize, whole.matching as usize), (d.endpoints.len(), d.endpoints.len()), "{name}: {}", d.id);
        assert_eq!(whole.methods.iter().map(|m| m.count as usize).sum::<usize>(), d.endpoints.len(), "{name}: the method tabs of {} add up", d.id);
        for m in &whole.methods {
            assert_eq!(page(&d.endpoints, "", Some(&m.method), 0, 500, Vec::new()).items.len(), m.count as usize, "{name}: {} {}", d.id, m.method);
        }
        assert!(d.tests.len() <= d.tests_total as usize, "{name}: {}", d.id);
        assert!(d.uses.iter().all(|u| u.domain != d.id && found.detail(&u.domain).is_some_and(|o| o.tables.iter().any(|t| t.name == u.table))), "{name}: {} reads a table nobody has: {:?}", d.id, d.uses);
        for (file, line) in d.endpoints.iter().map(|e| (&e.file, e.line)).chain(d.tables.iter().map(|t| (&t.file, t.line))).chain(d.jobs.iter().map(|j| (&j.file, j.line))) {
            let lines = files.iter().find(|(f, _)| f == file).map_or(0, |(_, t)| t.lines().count());
            assert!(path(file) && line >= 1 && line as usize <= lines, "{name}: {file}:{line} isn't a line of the repository");
        }
    }
    for (_, d) in found.map.domains() {
        for dir in &d.dirs {
            assert!(files.iter().any(|(f, _)| f == dir || f.starts_with(&format!("{dir}/"))), "{name}: {} is made of {dir}, which isn't there", d.id);
            assert_eq!(owners.owner(dir), Some(d.id.as_str()), "{name}: {dir} is claimed by two domains");
        }
    }
}

fn check_search(name: &str, found: &Assembled) {
    let words = found.map.domains().map(|(_, d)| d.name.clone()).chain(found.details.iter().flat_map(|d| d.endpoints.iter().take(40).map(|e| e.path.clone()).chain(d.tables.iter().take(40).map(|t| t.name.clone()))));
    for word in words.collect::<Vec<_>>() {
        let hits = search(found, &word, 50);
        assert!(!hits.is_empty() || word == "/", "{name}: {word} is on the map and the search doesn't find it");
        for h in hits {
            let Some(d) = found.detail(&h.domain) else { panic!("{name}: {word} finds {} in {}, which isn't on the map", h.label, h.domain) };
            let opens = match h.kind {
                DomainHitKind::Domain => found.map.find(&h.domain).is_some_and(|(_, x)| x.name == h.label),
                DomainHitKind::Endpoint => d.endpoints.iter().any(|e| e.key() == h.label && Some(&e.file) == h.file.as_ref() && e.line == h.line),
                DomainHitKind::Table => d.tables.iter().any(|t| t.name == h.label && Some(&t.file) == h.file.as_ref()),
            };
            assert!(opens, "{name}: {word} finds {} {:?}, which opens nothing", h.label, h.file);
        }
    }
}

fn check_screens(name: &str, map: &FeatureMap, files: &Files) {
    let all: Vec<_> = map.areas.iter().flat_map(|a| &a.screens).collect();
    let ids: BTreeSet<&str> = all.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids.len(), all.len(), "{name}: two screens share an id");
    let names: BTreeSet<String> = all.iter().map(|s| s.name.to_lowercase()).collect();
    assert_eq!(names.len(), all.len(), "{name}: two screens share a name: {:?}", all.iter().map(|s| &s.name).collect::<Vec<_>>());
    for s in &all {
        assert!(!s.name.trim().is_empty() && s.route.starts_with('/'), "{name}: {} {}", s.name, s.route);
        assert!(s.parent.as_ref().is_none_or(|p| p != &s.id && ids.contains(p.as_str())), "{name}: {} hangs under {:?}", s.id, s.parent);
        assert!(!s.files.is_empty() && s.files.iter().all(|f| files.iter().any(|(p, _)| p == f)), "{name}: {} is drawn by {:?}", s.id, s.files);
        for j in &s.journeys {
            let test = j.pass_when.strip_prefix("The test in ").and_then(|t| t.strip_suffix(" passes"));
            assert!(!j.name.is_empty() && test.is_none_or(|t| files.iter().any(|(p, _)| p == t)), "{name}: {} · {}", s.id, j.pass_when);
        }
    }
    assert!(map.areas.iter().all(|a| !a.screens.is_empty()), "{name}: an area holds no screen");
}

fn check(name: &str, files: &Files) -> Seen {
    let at = repo(files);
    let seen = read(&at);
    check_domains(name, &seen, files);
    check_search(name, &seen.found);
    check_screens(name, &seen.screens, files);
    seen
}

#[test]
fn every_figure_is_its_list_and_nothing_dangles() {
    let mut endpoints = 0;
    for (name, files) in repositories() {
        endpoints += check(&name, &files).scan.endpoints.len();
    }
    assert!(endpoints > 100, "the repositories hold {endpoints} endpoints");
}

#[test]
fn reading_the_same_code_again_changes_nothing() {
    for (name, files) in repositories() {
        let (first, second) = (repo(&files), repo(&files));
        let (a, b) = (read(&first), read(&second));
        assert_eq!(a.screens, b.screens, "{name}: screens");
        let bare = |s: &DomainScan| DomainScan { took_ms: 0, ..s.clone() };
        assert_eq!(bare(&a.scan), bare(&b.scan), "{name}: the order files are read in shows");
        assert_eq!(assemble(Some(&a.found.map), &a.scan), a.found, "{name}: the saved map moves when nothing did");
        assert!(tl_core::domains::diff(&a.found, &b.found, &[]).is_empty(), "{name}");
        assert_eq!(tl_core::living::redraft(&a.screens, &a.screens), a.screens, "{name}: drafting over the saved map moves it");
    }
}

/// A person who names a domain expects what is in it to stay in it.
#[test]
fn locking_every_domain_moves_nothing() {
    for (name, files) in repositories() {
        let seen = read(&repo(&files));
        let mut locked: DomainMap = seen.found.map.clone();
        locked.areas.iter_mut().flat_map(|a| a.domains.iter_mut()).for_each(|d| d.locked = true);
        let again = assemble(Some(&locked), &seen.scan);
        assert_eq!(again.map, locked, "{name}");
        assert_eq!(placed(&again), placed(&seen.found), "{name}");
    }
}

/// xorshift: the same damage on every machine.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }
}

const PIECES: &[&str] = &["요", "😀", "e\u{301}", "\u{feff}", "\u{2028}", "\u{0}", "\"", "'", "`", "\"\"\"", "(", ")", "{", "}", "[", "]", "/*", "*/", "//", "#", "\\", "\r\n", "<Route path=", "@", "${", "=>", "-- "];

/// Text cut short, with pieces put in, taken out and doubled, always at character boundaries, as an editor would leave it.
fn damaged(text: &str, dice: &mut Dice) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for _ in 0..1 + dice.roll(6) {
        let at = dice.roll(chars.len() + 1);
        match dice.roll(5) {
            0 => chars.truncate(at),
            1 => {
                let end = (at + dice.roll(40)).min(chars.len());
                chars.drain(at..end);
            }
            2 => {
                let end = (at + dice.roll(200)).min(chars.len());
                let copy: Vec<char> = chars[at..end].to_vec();
                chars.splice(at..at, copy);
            }
            _ => {
                chars.splice(at..at, PIECES[dice.roll(PIECES.len())].chars());
            }
        }
    }
    chars.into_iter().collect()
}

#[test]
fn no_text_makes_a_reader_panic_or_a_map_contradict_itself() {
    let repositories = repositories();
    // `SEEDS=200 cargo test …` looks further after a reader changed.
    let seeds = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(6u64);
    for seed in 1..=seeds {
        for (n, (name, files)) in repositories.iter().enumerate() {
            let mut dice = Dice(seed * 7919 + n as u64 + 1);
            let broken: Files = files
                .iter()
                .map(|(path, text)| {
                    let kept = path.ends_with("package.json") || path.ends_with("requirements.txt") || dice.roll(3) == 0;
                    (path.clone(), if kept { text.clone() } else { damaged(text, &mut dice) })
                })
                .collect();
            let case = format!("{name} damaged with seed {seed}");
            let found = std::panic::catch_unwind(|| check(&case, &broken));
            assert!(found.is_ok(), "{case}: see the panic above");
        }
    }
}
