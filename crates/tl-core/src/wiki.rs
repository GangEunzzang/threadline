use crate::domains::{Assembled, CallKind, Endpoint, ExternalCall, Job, Table, TableUse};
use crate::map::FeatureMap;
use crate::reference::{ReferenceScan, END, START};
use crate::t;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The folder wiki pages live in, inside the repository's record.
pub const DIR: &str = "threadline/wiki";
pub const OVERVIEW: &str = "threadline/wiki/index.md";
pub const TOUR: &str = "threadline/wiki/tour.md";
pub const PROSE_START: &str = "<!-- threadline:prose:start · drafted by the agent and reviewed; edit freely -->";
pub const PROSE_END: &str = "<!-- threadline:prose:end -->";

const MAX_ENTRY: usize = 40;
const MAX_NODES: usize = 18;
const MAX_ER: usize = 14;
const MAX_COLUMNS: usize = 8;
const MAX_LISTED: usize = 30;
const MAX_HOPS: usize = 4;
pub const MAX_SOURCES: usize = 4_000;
pub const MAX_SOURCE_BYTES: usize = 200 * 1024;

pub fn is_wiki_path(path: &str) -> bool {
    path.strip_prefix(DIR).is_some_and(|r| r.starts_with('/') && crate::docs::is_markdown(r))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WikiKind {
    Overview,
    Tour,
    Area,
}

/// A wiki page as the Docs screen lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WikiPageView {
    pub path: String,
    pub title: String,
    pub kind: WikiKind,
    /// The group an area page sits under: the domain map's area, or empty.
    pub group: String,
    /// The agent's (or a person's) text above the generated part is there.
    pub has_prose: bool,
    /// The file is there without markers: someone wrote it by hand, so it is left alone.
    pub by_hand: bool,
    /// Its prose is being drafted now.
    pub drafting: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WikiScreen {
    pub name: String,
    pub route: String,
    pub file: Option<String>,
    pub journeys: Vec<String>,
}

/// What a wiki page is about, which is also the word its counts and headings use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WikiPart {
    Domain,
    /// An area of the screen map.
    Area,
    #[default]
    Folder,
}

/// One part of the code a page is about: a map area, a backend domain, or a folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WikiArea {
    pub slug: String,
    pub name: String,
    pub part: WikiPart,
    pub group: String,
    /// Folders and files that make it up.
    pub dirs: Vec<String>,
    pub screens: Vec<WikiScreen>,
    pub endpoints: Vec<Endpoint>,
    pub tables: Vec<Table>,
    pub jobs: Vec<Job>,
    pub calls: Vec<ExternalCall>,
    pub tests: Vec<String>,
    pub tests_total: u32,
    pub uses: Vec<TableUse>,
    /// Docs about it, as path and title.
    pub docs: Vec<(String, String)>,
}

impl WikiArea {
    pub fn path(&self) -> String {
        format!("{DIR}/{}.md", self.slug)
    }

    fn owns(&self, file: &str) -> Option<usize> {
        self.dirs.iter().filter(|d| under(file, d)).map(|d| d.len()).max()
    }
}

/// A doc the wiki may link to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WikiDoc {
    pub path: String,
    pub title: String,
    pub areas: Vec<String>,
    pub refs: Vec<String>,
    pub tutorial: bool,
    pub generated: bool,
}

fn under(path: &str, dir: &str) -> bool {
    let dir = dir.trim_end_matches('/');
    path == dir || path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() || out == "index" || out == "tour" { format!("area-{out}").trim_end_matches('-').to_string() } else { out }
}

const CODE: &[&str] = &["py", "ts", "tsx", "js", "jsx", "mjs", "cjs", "go", "rs", "rb", "java", "kt", "swift", "php", "cs", "ex", "dart", "vue", "svelte"];

pub fn is_code(path: &str) -> bool {
    !path.starts_with("threadline/") && path.rsplit_once('.').is_some_and(|(_, e)| CODE.contains(&e))
}

fn is_test(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    lower.split('/').any(|p| matches!(p, "tests" | "test" | "__tests__" | "e2e" | "spec")) || name.starts_with("test_") || name.contains(".test.") || name.contains(".spec.") || name.contains("_test.")
}

fn docs_for(name: &str, dirs: &[String], docs: &[WikiDoc]) -> Vec<(String, String)> {
    docs.iter()
        .filter(|d| !d.generated && (d.areas.iter().any(|a| a == name) || dirs.iter().any(|dir| under(&d.path, dir) || d.refs.iter().any(|r| under(r, dir)))))
        .map(|d| (d.path.clone(), d.title.clone()))
        .take(MAX_LISTED)
        .collect()
}

/// The parts of the code the wiki gets a page for: the backend's domains and the map's areas, else the code's folders.
pub fn areas(map: &FeatureMap, domains: Option<&Assembled>, files: &[String], docs: &[WikiDoc]) -> Vec<WikiArea> {
    let mut out: Vec<WikiArea> = Vec::new();
    let mut taken: HashSet<String> = HashSet::new();
    fn name_it(name: &str, taken: &mut HashSet<String>) -> String {
        let base = slug(name);
        let mut s = base.clone();
        let mut n = 2;
        while !taken.insert(s.clone()) {
            s = format!("{base}-{n}");
            n += 1;
        }
        s
    }
    if let Some(found) = domains.filter(|d| !d.map.is_empty()) {
        for (area, d) in found.map.domains() {
            let detail = found.detail(&d.id).cloned().unwrap_or_default();
            out.push(WikiArea {
                slug: name_it(&d.name, &mut taken),
                name: d.name.clone(),
                part: WikiPart::Domain,
                group: area.name.clone(),
                dirs: d.dirs.clone(),
                endpoints: detail.endpoints,
                tables: detail.tables,
                jobs: detail.jobs,
                calls: detail.calls,
                tests_total: detail.tests_total.max(detail.tests.len() as u32),
                tests: detail.tests,
                uses: detail.uses,
                docs: docs_for(&d.name, &d.dirs, docs),
                ..Default::default()
            });
        }
    }
    let both = !out.is_empty();
    for a in &map.areas {
        let mut dirs: Vec<String> = Vec::new();
        for f in a.screens.iter().flat_map(|s| s.files.iter()) {
            if !dirs.contains(f) {
                dirs.push(f.clone());
            }
        }
        let tests: Vec<String> = files.iter().filter(|f| is_test(f) && dirs.iter().any(|d| under(f, d) || under(f, d.rsplit_once('/').map(|(p, _)| p).unwrap_or(d)) && d.contains('/'))).take(MAX_LISTED).cloned().collect();
        out.push(WikiArea {
            slug: name_it(&a.name, &mut taken),
            name: a.name.clone(),
            part: WikiPart::Area,
            group: if both { "Screens".into() } else { String::new() },
            screens: a.screens.iter().map(|s| WikiScreen { name: s.name.clone(), route: s.route.clone(), file: s.files.first().cloned(), journeys: s.journeys.iter().map(|j| j.name.clone()).collect() }).collect(),
            docs: docs_for(&a.name, &dirs, docs),
            tests_total: tests.len() as u32,
            tests,
            dirs,
            ..Default::default()
        });
    }
    if out.is_empty() {
        for a in crate::doc_health::code_areas(files) {
            let tests: Vec<String> = files.iter().filter(|f| is_test(f) && a.dirs.iter().any(|d| under(f, d))).take(MAX_LISTED).cloned().collect();
            out.push(WikiArea { slug: name_it(&a.name, &mut taken), name: a.name.clone(), docs: docs_for(&a.name, &a.dirs, docs), tests_total: tests.len() as u32, tests, dirs: a.dirs, ..Default::default() });
        }
    }
    out
}

/// The module a source file names in an import, as written.
pub fn imports(path: &str, text: &str) -> Vec<String> {
    let ext = path.rsplit('.').next().unwrap_or("");
    let mut out: Vec<String> = Vec::new();
    let quoted = |s: &str| -> Option<String> {
        let at = s.find(['"', '\''])?;
        let q = s[at..].chars().next()?;
        let rest = &s[at + 1..];
        rest.find(q).map(|e| rest[..e].to_string())
    };
    for line in text.lines().take(4_000) {
        let t = line.trim();
        match ext {
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "vue" | "svelte" => {
                if (t.starts_with("import ") || t.starts_with("export ")) && t.contains(" from ") {
                    out.extend(t.rsplit_once(" from ").and_then(|(_, s)| quoted(s)));
                } else if t.starts_with("import ") && !t.contains('(') {
                    out.extend(quoted(t));
                } else if let Some(at) = t.find("require(").or_else(|| t.find("import(")) {
                    out.extend(quoted(&t[at..]));
                } else if t.starts_with("} from ") {
                    out.extend(quoted(t));
                }
            }
            "py" => {
                if let Some(rest) = t.strip_prefix("from ") {
                    if let Some((module, names)) = rest.split_once(" import ") {
                        let module = module.trim();
                        out.push(module.to_string());
                        for n in names.trim_matches(['(', ')']).split(',').map(|n| n.split(" as ").next().unwrap_or("").trim()).filter(|n| !n.is_empty() && *n != "*") {
                            out.push(if module.ends_with('.') { format!("{module}{n}") } else { format!("{module}.{n}") });
                        }
                    }
                } else if let Some(rest) = t.strip_prefix("import ") {
                    out.extend(rest.split(',').map(|m| m.split(" as ").next().unwrap_or("").trim().to_string()).filter(|m| !m.is_empty()));
                }
            }
            "rs" => {
                if let Some(rest) = t.strip_prefix("use ").or_else(|| t.strip_prefix("pub use ")).or_else(|| t.strip_prefix("pub(crate) use ")) {
                    let rest = rest.trim_end_matches(';');
                    let head = rest.split(['{', ' ']).next().unwrap_or(rest).trim_end_matches("::");
                    if head.starts_with("crate::") || head.starts_with("super::") {
                        out.push(head.to_string());
                    }
                }
            }
            "java" | "kt" => {
                if let Some(rest) = t.strip_prefix("import ") {
                    out.push(rest.trim_start_matches("static ").trim_end_matches(';').trim().to_string());
                }
            }
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The repository's files by every tail of their path, so `a/b.py` finds `src/a/b.py`.
pub struct Resolver<'a> {
    files: HashSet<&'a str>,
    tails: HashMap<&'a str, &'a str>,
}

const JS_EXT: &[&str] = &["", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".vue", ".svelte", "/index.ts", "/index.tsx", "/index.js", "/index.jsx"];

fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

impl<'a> Resolver<'a> {
    pub fn new(files: &'a [String]) -> Self {
        let mut tails: HashMap<&str, &str> = HashMap::new();
        for f in files {
            let mut rest = f.as_str();
            while let Some((_, tail)) = rest.split_once('/') {
                tails.entry(tail).or_insert(f.as_str());
                rest = tail;
            }
        }
        Self { files: files.iter().map(String::as_str).collect(), tails }
    }

    fn has(&self, path: &str) -> Option<String> {
        self.files.get(path).map(|f| f.to_string())
    }

    fn tail(&self, path: &str) -> Option<String> {
        self.has(path).or_else(|| self.tails.get(path).map(|f| f.to_string()))
    }

    /// The repository file an import in `from` names, when it is one.
    pub fn resolve(&self, from: &str, spec: &str) -> Option<String> {
        let dir = from.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let ext = from.rsplit('.').next().unwrap_or("");
        let found = match ext {
            "py" => {
                let dots = spec.chars().take_while(|c| *c == '.').count();
                let rel = spec[dots..].replace('.', "/");
                if dots > 0 {
                    let mut base: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
                    for _ in 1..dots {
                        base.pop();
                    }
                    let base = base.join("/");
                    let at = if rel.is_empty() { base } else if base.is_empty() { rel } else { format!("{base}/{rel}") };
                    self.has(&format!("{at}.py")).or_else(|| self.has(&format!("{at}/__init__.py")))
                } else {
                    self.tail(&format!("{rel}.py")).or_else(|| self.tail(&format!("{rel}/__init__.py")))
                }
            }
            "rs" => {
                let root = from.rfind("/src/").map(|i| &from[..i + 4]).or_else(|| from.starts_with("src/").then_some("src"))?;
                let (base, rest) = if let Some(r) = spec.strip_prefix("crate::") {
                    (root.to_string(), r)
                } else {
                    let mut r = spec;
                    let stem = from.rsplit('/').next().unwrap_or("");
                    let mut base: Vec<&str> = dir.split('/').collect();
                    if !matches!(stem, "mod.rs" | "lib.rs" | "main.rs") {
                        base.push(stem.trim_end_matches(".rs"));
                    }
                    while let Some(x) = r.strip_prefix("super::") {
                        base.pop();
                        r = x;
                    }
                    (base.join("/"), r)
                };
                let parts: Vec<&str> = rest.split("::").collect();
                (1..=parts.len()).rev().find_map(|n| {
                    let p = format!("{base}/{}", parts[..n].join("/"));
                    self.has(&format!("{p}.rs")).or_else(|| self.has(&format!("{p}/mod.rs")))
                })
            }
            "java" | "kt" => {
                let p = spec.replace('.', "/");
                self.tail(&format!("{p}.java")).or_else(|| self.tail(&format!("{p}.kt")))
            }
            _ => {
                let base = if spec.starts_with('.') {
                    normalize(&format!("{dir}/{spec}"))
                } else {
                    let rest = spec.strip_prefix("@/").or_else(|| spec.strip_prefix("~/"))?;
                    let root = from.find("src/").map(|i| &from[..i + 3]).unwrap_or("src");
                    format!("{root}/{rest}")
                };
                JS_EXT.iter().find_map(|e| self.has(&format!("{base}{e}")))
            }
        };
        found.filter(|f| f != from)
    }
}

/// Which file imports which, from the text of each source file.
pub fn edges(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let resolver = Resolver::new(files);
    let mut out: Vec<(String, String)> = Vec::new();
    for f in files.iter().filter(|f| is_code(f)).take(MAX_SOURCES) {
        let Some(text) = read(f).filter(|t| t.len() <= MAX_SOURCE_BYTES) else { continue };
        for spec in imports(f, &text) {
            if let Some(to) = resolver.resolve(f, &spec)
                && !out.iter().rev().take(40).any(|(a, b)| a == f && *b == to)
            {
                out.push((f.clone(), to));
            }
        }
    }
    out
}

pub struct WikiInputs<'a> {
    /// The repository's name.
    pub name: &'a str,
    pub areas: &'a [WikiArea],
    pub files: &'a [String],
    /// File imports file.
    pub edges: &'a [(String, String)],
    pub scan: &'a ReferenceScan,
    pub docs: &'a [WikiDoc],
    pub frameworks: &'a [String],
}

/// A page as it lands in the repository: the text that goes between the markers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WikiPage {
    pub path: String,
    pub title: String,
    pub kind: WikiKind,
    pub group: String,
    pub body: String,
}

/// How one area leans on another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub imports: u32,
    pub tables: Vec<String>,
}

fn owner(areas: &[WikiArea], file: &str) -> Option<usize> {
    areas.iter().enumerate().filter_map(|(i, a)| a.owns(file).map(|n| (n, i))).max_by_key(|(n, i)| (*n, std::cmp::Reverse(*i))).map(|(_, i)| i)
}

/// Area depends on area: its files import the other's, or its code names the other's tables.
pub fn area_links(areas: &[WikiArea], edges: &[(String, String)]) -> BTreeMap<(usize, usize), Link> {
    let mut owners: HashMap<&str, Option<usize>> = HashMap::new();
    let mut out: BTreeMap<(usize, usize), Link> = BTreeMap::new();
    for (a, b) in edges {
        let x = *owners.entry(a.as_str()).or_insert_with(|| owner(areas, a));
        let y = *owners.entry(b.as_str()).or_insert_with(|| owner(areas, b));
        if let (Some(x), Some(y)) = (x, y)
            && x != y
        {
            out.entry((x, y)).or_default().imports += 1;
        }
    }
    for (i, a) in areas.iter().enumerate() {
        for u in &a.uses {
            if let Some(j) = areas.iter().position(|o| o.name == u.domain || o.slug == u.domain || o.tables.iter().any(|t| t.name == u.table)).filter(|j| *j != i) {
                let l = out.entry((i, j)).or_default();
                if !l.tables.contains(&u.table) {
                    l.tables.push(u.table.clone());
                }
            }
        }
    }
    out
}

fn label(s: &str) -> String {
    s.replace('"', "#quot;").replace('\n', " ")
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ").trim().to_string()
}

fn code(s: &str) -> String {
    format!("`{}`", s.replace('`', "'"))
}

fn ident(s: &str) -> String {
    let out: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if out.chars().next().is_none_or(|c| !c.is_ascii_alphabetic()) { format!("t_{out}") } else { out }
}

fn short(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() <= 2 { path.to_string() } else { parts[parts.len() - 2..].join("/") }
}

fn link_note(l: &Link) -> String {
    let mut bits = Vec::new();
    if l.imports > 0 {
        bits.push(if l.imports == 1 { "1 import".to_string() } else { format!("{} imports", l.imports) });
    }
    if !l.tables.is_empty() {
        bits.push(format!("reads {}", l.tables.iter().take(3).cloned().collect::<Vec<_>>().join(", ")));
    }
    bits.join(" · ")
}

/// A flowchart of the areas in `show` and the links between them.
fn areas_chart(areas: &[WikiArea], links: &BTreeMap<(usize, usize), Link>, show: &BTreeSet<usize>, focus: Option<usize>) -> Option<String> {
    let shown: Vec<(&(usize, usize), &Link)> = links.iter().filter(|((a, b), _)| show.contains(a) && show.contains(b) && focus.is_none_or(|f| *a == f || *b == f)).collect();
    if shown.is_empty() {
        return None;
    }
    let mut out = String::from("```mermaid\nflowchart LR\n");
    let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for i in show.iter().filter(|i| shown.iter().any(|((a, b), _)| a == *i || b == *i)) {
        groups.entry(areas[*i].group.as_str()).or_default().push(*i);
    }
    let grouped = groups.len() > 1 && focus.is_none();
    for (n, (group, members)) in groups.iter().enumerate() {
        if grouped && !group.is_empty() {
            out.push_str(&format!("  subgraph g{n} [\"{}\"]\n", label(&group_label(group))));
        }
        for i in members {
            out.push_str(&format!("  {}a{i}[\"{}\"]\n", if grouped && !group.is_empty() { "  " } else { "" }, label(&areas[*i].name)));
        }
        if grouped && !group.is_empty() {
            out.push_str("  end\n");
        }
    }
    for ((a, b), l) in shown {
        let note = link_note(l);
        out.push_str(&if focus.is_some() && !note.is_empty() { format!("  a{a} -->|\"{}\"| a{b}\n", label(&note)) } else { format!("  a{a} --> a{b}\n") });
    }
    out.push_str("```\n");
    Some(out)
}

fn area_files<'a>(area: &WikiArea, areas: &[WikiArea], index: usize, files: &'a [String]) -> Vec<&'a String> {
    files.iter().filter(|f| owner(areas, f) == Some(index) && area.owns(f).is_some()).collect()
}

/// The files of one area and the imports among them, the most connected first.
fn modules_chart(mine: &HashSet<&str>, edges: &[(String, String)]) -> Option<String> {
    let inner: Vec<&(String, String)> = edges.iter().filter(|(a, b)| mine.contains(a.as_str()) && mine.contains(b.as_str())).collect();
    if inner.is_empty() {
        return None;
    }
    let mut degree: BTreeMap<&str, u32> = BTreeMap::new();
    for (a, b) in &inner {
        *degree.entry(a.as_str()).or_default() += 1;
        *degree.entry(b.as_str()).or_default() += 1;
    }
    let mut top: Vec<(&str, u32)> = degree.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    top.truncate(MAX_NODES);
    let ids: HashMap<&str, usize> = top.iter().enumerate().map(|(i, (f, _))| (*f, i)).collect();
    let mut out = String::from("```mermaid\nflowchart LR\n");
    let mut shown: Vec<&str> = top.iter().map(|(f, _)| *f).collect();
    shown.sort();
    for f in &shown {
        out.push_str(&format!("  m{}[\"{}\"]\n", ids[f], label(&short(f))));
    }
    let mut drawn = 0;
    for (a, b) in inner {
        if let (Some(x), Some(y)) = (ids.get(a.as_str()), ids.get(b.as_str())) {
            out.push_str(&format!("  m{x} --> m{y}\n"));
            drawn += 1;
        }
    }
    out.push_str("```\n");
    (drawn > 0).then_some(out)
}

/// The files a request or a screen passes through, entry first: each one imports the next.
pub fn flow(entry: &str, edges: &[(String, String)], prefer: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut chain = vec![entry.to_string()];
    let mut at = entry.to_string();
    for _ in 0..MAX_HOPS {
        let mut next: Vec<&String> = edges.iter().filter(|(a, b)| *a == at && !chain.contains(b) && !is_test(b)).map(|(_, b)| b).collect();
        next.sort_by_key(|b| (!prefer(b), edges.iter().filter(|(a, _)| a == *b).count() == 0, (*b).clone()));
        let Some(n) = next.first() else { break };
        chain.push((*n).clone());
        at = (*n).clone();
    }
    chain
}

fn stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let s = name.rsplit_once('.').map(|(n, _)| n).unwrap_or(name);
    if matches!(s, "index" | "mod" | "__init__" | "main" | "page" | "route") { short(path) } else { s.to_string() }
}

fn sequence(area: &WikiArea, mine: &HashSet<&str>, edges: &[(String, String)]) -> Option<(String, String)> {
    let (actor, first, entry, what) = if let Some(e) = area.endpoints.iter().find(|e| e.method != "GET").or(area.endpoints.first()) {
        ("Client", format!("{} {}", e.method, e.path), e.file.clone(), format!("{} {}", e.method, e.path))
    } else {
        let s = area.screens.iter().find(|s| s.file.is_some())?;
        ("User", format!("opens {}", if s.route.is_empty() { &s.name } else { &s.route }), s.file.clone().unwrap_or_default(), s.name.clone())
    };
    let chain: Vec<String> = flow(&entry, edges, &|f| mine.contains(f)).into_iter().enumerate().take_while(|(i, f)| *i == 0 || mine.contains(f.as_str())).map(|(_, f)| f).collect();
    if chain.len() < 2 && area.tables.is_empty() && area.calls.is_empty() {
        return None;
    }
    let mut out = String::from("```mermaid\nsequenceDiagram\n");
    out.push_str(&format!("  actor c as {actor}\n"));
    for (i, f) in chain.iter().enumerate() {
        out.push_str(&format!("  participant p{i} as {}\n", label(&stem(f)).replace([';', ':'], " ")));
    }
    let last = chain.len() - 1;
    let table = area.tables.first();
    let call = area.calls.first();
    if table.is_some() {
        out.push_str("  participant db as Database\n");
    }
    if let Some(c) = call {
        out.push_str(&format!("  participant ext as {}\n", label(c.target.as_deref().unwrap_or(&c.via)).replace([';', ':'], " ")));
    }
    out.push_str(&format!("  c->>p0: {}\n", first.replace(';', "#59;")));
    for i in 0..last {
        out.push_str(&format!("  p{i}->>p{}: uses\n", i + 1));
    }
    if let Some(t) = table {
        out.push_str(&format!("  p{last}->>db: {}\n  db-->>p{last}: rows\n", ident(&t.name)));
    }
    if let Some(c) = call {
        out.push_str(&format!("  p{last}->>ext: {}\n", match c.kind {
            CallKind::Http => "HTTP call",
            CallKind::Queue => "message",
        }));
    }
    for i in (0..last).rev() {
        out.push_str(&format!("  p{}-->>p{i}: result\n", i + 1));
    }
    out.push_str("  p0-->>c: response\n```\n");
    Some((what, out))
}

fn er(tables: &[&Table], scan: &ReferenceScan) -> Option<String> {
    if tables.is_empty() {
        return None;
    }
    let shown: Vec<&&Table> = tables.iter().take(MAX_ER).collect();
    let name_of = |to: &str| shown.iter().find(|t| t.name == to || t.entity == to).map(|t| ident(&t.name));
    let mut out = String::from("```mermaid\nerDiagram\n");
    for t in &shown {
        let cols = scan.tables.iter().find(|x| x.name == t.name).map(|x| x.columns.as_slice()).unwrap_or(&[]);
        if cols.is_empty() {
            out.push_str(&format!("  {} {{\n  }}\n", ident(&t.name)));
            continue;
        }
        out.push_str(&format!("  {} {{\n", ident(&t.name)));
        for c in cols.iter().take(MAX_COLUMNS) {
            let kind = ident(if c.kind.is_empty() { "value" } else { &c.kind });
            let key = if c.primary { " PK" } else if c.references.is_some() { " FK" } else { "" };
            out.push_str(&format!("    {kind} {}{key}\n", ident(&c.name)));
        }
        out.push_str("  }\n");
    }
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for t in &shown {
        for r in &t.relations {
            let Some(to) = name_of(&r.to) else { continue };
            let from = ident(&t.name);
            if from == to || !seen.insert((from.clone().min(to.clone()), from.clone().max(to.clone()))) {
                continue;
            }
            use crate::domains::RelationKind::*;
            let (mark, word) = match r.kind {
                BelongsTo => ("}o--||", "belongs to"),
                HasMany => ("||--o{", "has many"),
                HasOne => ("||--o|", "has one"),
                ManyToMany => ("}o--o{", "many to many"),
            };
            out.push_str(&format!("  {from} {mark} {to} : \"{word}\"\n"));
        }
    }
    out.push_str("```\n");
    Some(out)
}

fn rel(to: &str) -> String {
    let depth = DIR.split('/').count();
    format!("{}{}", "../".repeat(depth), to)
}

fn file_link(path: &str, line: u32) -> String {
    if line > 0 { format!("[`{path}:{line}`]({}#L{line})", rel(path)) } else { format!("[`{path}`]({})", rel(path)) }
}

/// Whether docs read as Korean: at least half of them are mostly Hangul. Each doc counts once, so one very long doc doesn't decide.
/// None when no doc has enough text to tell.
pub fn reads_korean<'a>(texts: impl Iterator<Item = &'a str>) -> Option<bool> {
    let (mut korean, mut docs) = (0usize, 0usize);
    for text in texts {
        let (mut hangul, mut letters) = (0usize, 0usize);
        let mut fenced = false;
        for line in text.lines() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            if fenced {
                continue;
            }
            for c in line.chars() {
                if ('가'..='힣').contains(&c) {
                    hangul += 1;
                    letters += 1;
                } else if c.is_alphabetic() {
                    letters += 1;
                }
            }
        }
        if letters >= 40 {
            docs += 1;
            korean += usize::from(hangul * 5 >= letters);
        }
    }
    (docs > 0).then_some(korean * 2 >= docs)
}

/// A group Threadline names itself, in the language of the page. A name taken from the code or typed by a person stays as written.
pub fn group_label(name: &str) -> String {
    if !crate::i18n::korean() {
        return name.to_string();
    }
    match name {
        "Accounts and access" => "계정과 권한",
        "Messaging" => "메시지와 알림",
        "Billing and sales" => "결제와 판매",
        "Scheduling" => "일정",
        "Content" => "콘텐츠",
        "Inventory and delivery" => "재고와 배송",
        "Insights" => "통계와 기록",
        "People" => "사람과 조직",
        "Marketing" => "마케팅",
        "Learning" => "학습",
        "Support" => "상담과 지원",
        "Data" => "데이터",
        "Platform" => "플랫폼",
        "Other" => "기타",
        "Domains" => "도메인",
        "Screens" => "화면",
        other => other,
    }
    .to_string()
}

/// Whether a group's name is one Threadline gives itself (and so follows the page's language), not one taken from the code.
pub fn builtin_group(name: &str) -> bool {
    matches!(name, "Accounts and access" | "Messaging" | "Billing and sales" | "Scheduling" | "Content" | "Inventory and delivery" | "Insights" | "People" | "Marketing" | "Learning" | "Support" | "Data" | "Platform" | "Other" | "Domains" | "Screens")
}

/// A group's name in a table cell: Threadline's own names as words, a name taken from the code as code.
fn group_cell(name: &str) -> String {
    if builtin_group(name) || name.contains(char::is_whitespace) { cell(&group_label(name)) } else { code(name) }
}

/// The words for what the wiki's pages are about: domains on a backend, areas of the screen map, code folders, or areas when they are mixed.
struct Words {
    /// "Domains", "도메인".
    title: String,
    /// "Domain", "도메인": a table's first column.
    column: String,
    /// "domain", "도메인".
    one: String,
    /// "domains", "도메인".
    many: String,
}

fn words(areas: &[WikiArea]) -> Words {
    let all = |p: WikiPart| !areas.is_empty() && areas.iter().all(|a| a.part == p);
    let (title, column, one, many) = if all(WikiPart::Domain) {
        (t!("Domains", "도메인"), t!("Domain", "도메인"), t!("domain", "도메인"), t!("domains", "도메인"))
    } else if all(WikiPart::Folder) {
        (t!("Code folders", "코드 폴더"), t!("Folder", "폴더"), t!("folder", "폴더"), t!("folders", "폴더"))
    } else {
        (t!("Areas", "영역"), t!("Area", "영역"), t!("area", "영역"), t!("areas", "영역"))
    };
    Words { title, column, one, many }
}

/// A Korean word with the particle its last letter takes: `josa("영역", "과", "와")` → `영역과`, `폴더와`.
fn josa(word: &str, closed: &str, open: &str) -> String {
    let last = word.chars().last().map(|c| c as u32).filter(|c| (0xAC00..=0xD7A3).contains(c));
    format!("{word}{}", if last.is_some_and(|c| (c - 0xAC00) % 28 == 0) { open } else { closed })
}

/// What the wiki covers, each kind under its own word: (label, count).
pub fn part_counts(areas: &[WikiArea]) -> Vec<(String, usize)> {
    let n = |p: WikiPart| areas.iter().filter(|a| a.part == p).count();
    let domains = n(WikiPart::Domain);
    let groups = areas.iter().filter(|a| a.part == WikiPart::Domain).map(|a| a.group.as_str()).collect::<BTreeSet<_>>().len();
    let mut out = Vec::new();
    if domains > 0 {
        out.push((t!("Domains", "도메인"), domains));
        if groups > 1 {
            out.push((t!("Areas", "영역"), groups));
        }
        out.push((t!("Screen areas", "화면 영역"), n(WikiPart::Area)));
    } else {
        out.push((t!("Areas", "영역"), n(WikiPart::Area)));
    }
    out.push((t!("Code folders", "코드 폴더"), n(WikiPart::Folder)));
    out.retain(|(_, n)| *n > 0);
    out
}

/// A count as people write it: `12,218`.
pub fn num(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn more(total: usize, shown: usize) -> String {
    if total > shown { t!("\n…and {} more.\n", "\n…외 {}개.\n", num(total - shown)) } else { String::new() }
}

fn render_area(index: usize, input: &WikiInputs, links: &BTreeMap<(usize, usize), Link>) -> String {
    let area = &input.areas[index];
    let files = area_files(area, input.areas, index, input.files);
    let mine: HashSet<&str> = files.iter().map(|f| f.as_str()).collect();
    let source = files.iter().filter(|f| is_code(f) && !is_test(f)).count();
    let mut out = String::new();

    out.push_str(&t!("## At a glance\n\n| What | Value |\n|---|---|\n", "## 한눈에 보기\n\n| 항목 | 값 |\n|---|---|\n"));
    if !area.group.is_empty() {
        out.push_str(&format!("| {} | {} |\n", t!("Group", "묶음"), group_cell(&area.group)));
    }
    out.push_str(&format!("| {} | {} |\n", t!("Code", "코드"), if area.dirs.is_empty() { "—".to_string() } else { area.dirs.iter().take(6).map(|d| code(d)).collect::<Vec<_>>().join(", ") }));
    out.push_str(&format!("| {} | {} |\n", t!("Source files", "소스 파일"), num(source)));
    for (name, n) in [(t!("Screens", "화면"), area.screens.len()), (t!("Endpoints", "엔드포인트"), area.endpoints.len()), (t!("Tables", "테이블"), area.tables.len()), (t!("Jobs", "작업"), area.jobs.len()), (t!("Tests", "테스트"), area.tests_total as usize), (t!("Docs", "문서"), area.docs.len())] {
        if n > 0 {
            out.push_str(&format!("| {name} | {} |\n", num(n)));
        }
    }

    if !area.screens.is_empty() || !area.endpoints.is_empty() || !area.jobs.is_empty() {
        out.push_str(&t!("\n## Entry points\n\n", "\n## 들어오는 곳\n\n"));
        if !area.screens.is_empty() {
            out.push_str(&t!("| Screen | Route | File |\n|---|---|---|\n", "| 화면 | 경로 | 파일 |\n|---|---|---|\n"));
            for s in area.screens.iter().take(MAX_ENTRY) {
                out.push_str(&format!("| {} | {} | {} |\n", cell(&s.name), if s.route.is_empty() { "—".into() } else { code(&s.route) }, s.file.as_deref().map(|f| file_link(f, 0)).unwrap_or_else(|| "—".into())));
            }
            out.push_str(&more(area.screens.len(), MAX_ENTRY));
        }
        if !area.endpoints.is_empty() {
            out.push_str(&t!("\n| Endpoint | Handler | Where |\n|---|---|---|\n", "\n| 엔드포인트 | 핸들러 | 위치 |\n|---|---|---|\n"));
            for e in area.endpoints.iter().take(MAX_ENTRY) {
                out.push_str(&format!("| {} | {} | {} |\n", code(&format!("{} {}", e.method, e.path)), if e.handler.is_empty() { "—".into() } else { code(&e.handler) }, file_link(&e.file, e.line)));
            }
            out.push_str(&more(area.endpoints.len(), MAX_ENTRY));
        }
        if !area.jobs.is_empty() {
            out.push_str(&t!("\n| Job | Runs | Where |\n|---|---|---|\n", "\n| 작업 | 실행 | 위치 |\n|---|---|---|\n"));
            for j in area.jobs.iter().take(MAX_ENTRY) {
                out.push_str(&format!("| {} | {} | {} |\n", code(&j.name), cell(j.schedule.as_deref().unwrap_or(&t!("on demand", "필요할 때"))), file_link(&j.file, j.line)));
            }
        }
    }

    if let Some((what, chart)) = sequence(area, &mine, input.edges) {
        out.push_str(&t!("\n## Main flow\n\nWhat {} passes through, read from the imports of its entry file.\n\n{chart}", "\n## 주요 흐름\n\n{} 요청이 거치는 파일. 진입 파일의 import를 따라 읽었어요.\n\n{chart}", code(&what)));
    }

    if !area.tables.is_empty() {
        out.push_str(&t!("\n## Data it owns\n\n| Table | Model | Where |\n|---|---|---|\n", "\n## 가진 데이터\n\n| 테이블 | 모델 | 위치 |\n|---|---|---|\n"));
        for t in area.tables.iter().take(MAX_ENTRY) {
            out.push_str(&format!("| {} | {} | {} |\n", code(&t.name), if t.entity.is_empty() { "—".into() } else { code(&t.entity) }, file_link(&t.file, t.line)));
        }
        out.push_str(&more(area.tables.len(), MAX_ENTRY));
        if let Some(chart) = er(&area.tables.iter().collect::<Vec<_>>(), input.scan) {
            out.push_str(&format!("\n{chart}"));
        }
    }

    let near: Vec<(&(usize, usize), &Link)> = links.iter().filter(|((a, b), _)| *a == index || *b == index).collect();
    let w = words(input.areas);
    out.push_str(&t!("\n## How it talks to other {}\n\n", "\n## 다른 {}의 관계\n\n", if crate::i18n::korean() { josa(&w.many, "과", "와") } else { w.many.clone() }));
    if near.is_empty() && area.calls.is_empty() {
        out.push_str(&if crate::i18n::korean() { format!("이 {0}의 코드는 다른 {1} import하지 않고, 다른 {0}도 이 {1} import하지 않아요.\n", w.one, josa(&w.one, "을", "를")) } else { format!("Nothing in its code imports another {0}, and no other {0} imports it.\n", w.one) });
    }
    if !near.is_empty() {
        out.push_str(&t!("| {} | Direction | How |\n|---|---|---|\n", "| {} | 방향 | 방식 |\n|---|---|---|\n", w.column));
        for ((a, b), l) in &near {
            let (other, dir) = if *a == index { (*b, t!("uses", "사용함")) } else { (*a, t!("used by", "사용됨")) };
            out.push_str(&format!("| [{}]({}.md) | {dir} | {} |\n", cell(&input.areas[other].name), input.areas[other].slug, cell(&link_note(l))));
        }
        let show: BTreeSet<usize> = near.iter().flat_map(|((a, b), _)| [*a, *b]).collect();
        if let Some(chart) = areas_chart(input.areas, links, &show, Some(index)) {
            out.push_str(&format!("\n{chart}"));
        }
    }
    if !area.calls.is_empty() {
        out.push_str(&t!("\n| Outside call | Through | Where |\n|---|---|---|\n", "\n| 외부 호출 | 수단 | 위치 |\n|---|---|---|\n"));
        for c in area.calls.iter().take(MAX_LISTED) {
            out.push_str(&format!("| {} | {} | {} |\n", cell(c.target.as_deref().unwrap_or(match c.kind {
                CallKind::Http => "HTTP",
                CallKind::Queue => if crate::i18n::korean() { "큐" } else { "queue" },
            })), code(&c.via), file_link(&c.file, c.line)));
        }
    }

    if let Some(chart) = modules_chart(&mine, input.edges) {
        out.push_str(&t!("\n## Modules\n\nThe most connected files and what they import.\n\n{chart}", "\n## 모듈\n\n가장 많이 연결된 파일과 그 파일이 import하는 것.\n\n{chart}"));
    }

    out.push_str(&t!("\n## Tests\n\n", "\n## 테스트\n\n"));
    if area.tests.is_empty() {
        out.push_str(&t!("No test files were found for this {}.\n", "이 {}의 테스트 파일을 찾지 못했어요.\n", w.one));
    } else {
        for t in area.tests.iter().take(MAX_LISTED) {
            out.push_str(&format!("- {}\n", file_link(t, 0)));
        }
        out.push_str(&more(area.tests_total as usize, area.tests.len().min(MAX_LISTED)));
    }
    let journeys: Vec<(&str, &str)> = area.screens.iter().flat_map(|s| s.journeys.iter().map(move |j| (s.name.as_str(), j.as_str()))).take(MAX_LISTED).collect();
    if !journeys.is_empty() {
        out.push_str(&t!("\nJourneys on the map:\n\n", "\n지도의 여정:\n\n"));
        for (s, j) in journeys {
            out.push_str(&format!("- {} — {}\n", cell(s), cell(j)));
        }
    }

    out.push_str(&t!("\n## Docs\n\n", "\n## 문서\n\n"));
    if area.docs.is_empty() {
        out.push_str(&t!("No hand-written doc covers this {} yet.\n", "아직 이 {} 다루는 직접 쓴 문서가 없어요.\n", if crate::i18n::korean() { josa(&w.one, "을", "를") } else { w.one.clone() }));
    } else {
        for (p, t) in &area.docs {
            out.push_str(&format!("- [{}]({})\n", cell(t), rel(p)));
        }
    }
    out
}

fn languages(files: &[String]) -> Vec<(&'static str, usize)> {
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for f in files {
        let lang = match f.rsplit('.').next().unwrap_or("") {
            "ts" | "tsx" => "TypeScript",
            "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
            "py" => "Python",
            "rs" => "Rust",
            "go" => "Go",
            "java" => "Java",
            "kt" => "Kotlin",
            "rb" => "Ruby",
            "swift" => "Swift",
            "php" => "PHP",
            "cs" => "C#",
            "dart" => "Dart",
            _ => continue,
        };
        *counts.entry(lang).or_default() += 1;
    }
    let mut list: Vec<(&str, usize)> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    list.truncate(4);
    list
}

fn render_overview(input: &WikiInputs, links: &BTreeMap<(usize, usize), Link>) -> String {
    let mut out = String::new();
    out.push_str(&t!("## At a glance\n\n| What | Value |\n|---|---|\n", "## 한눈에 보기\n\n| 항목 | 값 |\n|---|---|\n"));
    let langs = languages(input.files);
    if !langs.is_empty() {
        out.push_str(&format!("| {} | {} |\n", t!("Languages", "언어"), langs.iter().map(|(l, n)| t!("{l} ({} files)", "{l} (파일 {}개)", num(*n))).collect::<Vec<_>>().join(", ")));
    }
    if !input.frameworks.is_empty() {
        out.push_str(&format!("| {} | {} |\n", t!("Frameworks", "프레임워크"), cell(&input.frameworks.join(", "))));
    }
    let count = |f: &dyn Fn(&WikiArea) -> usize| input.areas.iter().map(f).sum::<usize>();
    let w = words(input.areas);
    let mut rows = part_counts(input.areas);
    rows.extend([(t!("Screens", "화면"), count(&|a| a.screens.len())), (t!("Endpoints", "엔드포인트"), count(&|a| a.endpoints.len())), (t!("Tables", "테이블"), count(&|a| a.tables.len())), (t!("Files", "파일"), input.files.len())]);
    for (name, n) in rows {
        if n > 0 {
            out.push_str(&format!("| {name} | {} |\n", num(n)));
        }
    }
    out.push_str(&t!("\nNew here? Follow [the tour](tour.md).\n\n## {}\n\n", "\n처음이라면 [코드 둘러보기](tour.md)부터 따라가 보세요.\n\n## {}\n\n", w.title));
    if input.areas.is_empty() {
        out.push_str(&t!("No areas yet: the map has no screens, and no endpoints, tables or code folders were found.\n", "아직 영역이 없어요. 지도에 화면이 없고 엔드포인트, 테이블, 코드 폴더도 찾지 못했어요.\n"));
    } else {
        out.push_str(&t!("| {} | What is in it | Code |\n|---|---|---|\n", "| {} | 들어 있는 것 | 코드 |\n|---|---|---|\n", w.column));
        let grouped = input.areas.iter().any(|a| a.group != input.areas[0].group);
        for a in input.areas {
            let mut has = Vec::new();
            for (n, one, many, ko) in [(a.screens.len(), "screen", "screens", "화면"), (a.endpoints.len(), "endpoint", "endpoints", "엔드포인트"), (a.tables.len(), "table", "tables", "테이블"), (a.jobs.len(), "job", "jobs", "작업")] {
                if n > 0 {
                    has.push(t!("{} {}", "{1} {0}개", num(n), if crate::i18n::korean() { ko } else if n == 1 { one } else { many }));
                }
            }
            let name = if a.group.is_empty() || !grouped { cell(&a.name) } else { format!("{} · {}", group_cell(&a.group), cell(&a.name)) };
            out.push_str(&format!("| [{name}]({}.md) | {} | {} |\n", a.slug, if has.is_empty() { t!("code", "코드") } else { has.join(", ") }, a.dirs.iter().take(2).map(|d| code(d)).collect::<Vec<_>>().join(", ")));
        }
    }
    let all: BTreeSet<usize> = (0..input.areas.len()).collect();
    out.push_str(&t!("\n## How the {} depend on each other\n\n", "\n## {} 사이의 의존 관계\n\n", w.many));
    match areas_chart(input.areas, links, &all, None) {
        Some(chart) => out.push_str(&if crate::i18n::korean() { format!("화살표는 import하는 {}에서 쓰이는 {} 가리켜요.\n\n{chart}", w.one, josa(&w.one, "을", "를")) } else { format!("An arrow points from the {} that imports to the one it uses.\n\n{chart}", w.one) }),
        None => out.push_str(&if crate::i18n::korean() { format!("import로 보면 다른 {} 쓰는 {} 없어요.\n", josa(&w.one, "을", "를"), josa(&w.one, "이", "가")) } else { format!("No {} imports another, as far as the imports say.\n", w.one) }),
    }
    let tables: Vec<&Table> = input.areas.iter().flat_map(|a| a.tables.iter()).collect();
    if let Some(chart) = er(&tables, input.scan) {
        out.push_str(&t!("\n## Data model\n\n{chart}{}", "\n## 데이터 모델\n\n{chart}{}", more(tables.len(), MAX_ER)));
    }
    let mut tops: BTreeMap<&str, usize> = BTreeMap::new();
    for f in input.files {
        if let Some((top, _)) = f.split_once('/') {
            *tops.entry(top).or_default() += 1;
        }
    }
    if !tops.is_empty() {
        let mut list: Vec<(&str, usize)> = tops.into_iter().filter(|(t, _)| !t.starts_with('.')).collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        out.push_str(&t!("\n## Folders\n\n| Folder | Files |\n|---|---|\n", "\n## 폴더\n\n| 폴더 | 파일 |\n|---|---|\n"));
        for (top, n) in list.iter().take(12) {
            out.push_str(&format!("| {} | {} |\n", code(top), num(*n)));
        }
    }
    out
}

/// The order to read the areas in: the ones others lean on first.
pub fn reading_order(areas: &[WikiArea], links: &BTreeMap<(usize, usize), Link>) -> Vec<usize> {
    let mut left: Vec<usize> = (0..areas.len()).collect();
    let mut out: Vec<usize> = Vec::new();
    while !left.is_empty() {
        let waiting = |i: usize, left: &[usize]| links.keys().filter(|(a, b)| *a == i && left.contains(b)).count();
        let used_by = |i: usize| links.keys().filter(|(_, b)| *b == i).count();
        let best = *left.iter().min_by_key(|i| (waiting(**i, &left), std::cmp::Reverse(used_by(**i)), areas[**i].name.to_lowercase())).unwrap_or(&left[0]);
        left.retain(|i| *i != best);
        out.push(best);
    }
    out
}

fn render_tour(input: &WikiInputs, links: &BTreeMap<(usize, usize), Link>) -> String {
    let w = words(input.areas);
    let mut steps: Vec<String> = Vec::new();
    if let Some(readme) = input.docs.iter().find(|d| d.path.to_ascii_lowercase().starts_with("readme.")) {
        steps.push(t!("**Start with the README.** [{}]({}) says what the project is for and how to run it.", "**README부터 읽어요.** [{}]({})에 이 프로젝트가 무엇을 하고 어떻게 실행하는지 있어요.", cell(&readme.title), rel(&readme.path)));
    }
    steps.push(t!("**See the whole picture.** [Architecture overview](index.md) lists the {}, how they depend on each other and the data model.", "**전체 그림을 봐요.** [아키텍처 개요](index.md)에 {} 의존 관계, 데이터 모델이 있어요.", if crate::i18n::korean() { josa(&w.many, "과", "와") } else { w.many.clone() }));
    let firsts: Vec<&WikiDoc> = input.docs.iter().filter(|d| d.tutorial && !d.generated && !d.path.to_ascii_lowercase().starts_with("readme.")).take(3).collect();
    if !firsts.is_empty() {
        steps.push(format!("**{}** {}", t!("Get it running.", "직접 실행해 봐요."), firsts.iter().map(|d| format!("[{}]({})", cell(&d.title), rel(&d.path))).collect::<Vec<_>>().join(", ")));
    }
    for i in reading_order(input.areas, links) {
        let a = &input.areas[i];
        let entry = a.endpoints.first().map(|e| file_link(&e.file, e.line)).or_else(|| a.screens.iter().find_map(|s| s.file.as_deref().map(|f| file_link(f, 0)))).or_else(|| a.dirs.first().map(|d| code(d)));
        let leans: Vec<String> = links.keys().filter(|(x, _)| *x == i).map(|(_, y)| input.areas[*y].name.clone()).collect();
        let users = links.keys().filter(|(_, y)| *y == i).count();
        let why = if !leans.is_empty() {
            t!("It builds on {}.", "{} 위에 만들어졌어요.", leans.join(", "))
        } else if users > 0 {
            t!("{users} other {} lean on it, so it comes early.", "다른 {} {users}곳이 기대고 있어서 먼저 읽어요.", if users == 1 { &w.one } else { &w.many })
        } else {
            if crate::i18n::korean() { format!("다른 {} 따로 서 있어요.", josa(&w.one, "과", "와")) } else { "It stands on its own.".to_string() }
        };
        steps.push(format!("**[{}]({}.md).** {why}{}", cell(&a.name), a.slug, entry.map(|e| t!(" Open {e} first.", " {e}부터 열어 보세요.")).unwrap_or_default()));
    }
    let refs: Vec<&WikiDoc> = input.docs.iter().filter(|d| d.generated && crate::reference::is_generated_path(&d.path) && !crate::reference::is_part_path(&d.path) && !is_wiki_path(&d.path)).collect();
    if !refs.is_empty() {
        steps.push(format!("**{}** {}", t!("Keep the reference at hand.", "레퍼런스를 곁에 둬요."), refs.iter().map(|d| format!("[{}]({})", cell(&d.title), rel(&d.path))).collect::<Vec<_>>().join(", ")));
    }
    let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
    for f in input.files.iter().filter(|f| is_test(f)) {
        *dirs.entry(f.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default()).or_default() += 1;
    }
    if !dirs.is_empty() {
        let mut list: Vec<(String, usize)> = dirs.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        steps.push(t!("**Read a test.** Tests show how the code is meant to be used: {}.", "**테스트를 하나 읽어요.** 테스트는 코드를 어떻게 쓰는지 보여 줘요: {}.", list.iter().take(3).map(|(d, n)| format!("{} ({n})", code(if d.is_empty() { "." } else { d }))).collect::<Vec<_>>().join(", ")));
    }
    let mut out = t!("A reading path for someone new to the code, in order. Each step links to what to read.\n\n", "코드가 처음인 사람을 위한 읽는 순서예요. 단계마다 읽을 것으로 가는 링크가 있어요.\n\n");
    for (i, s) in steps.iter().enumerate() {
        out.push_str(&format!("{}. {s}\n", i + 1));
    }
    out
}

/// Every wiki page the code has something for: the overview, the tour and a page per area.
pub fn render(input: &WikiInputs) -> Vec<WikiPage> {
    let links = area_links(input.areas, input.edges);
    let mut out = vec![
        WikiPage { path: OVERVIEW.into(), title: t!("{} architecture", "{} 아키텍처", input.name), kind: WikiKind::Overview, group: String::new(), body: render_overview(input, &links) },
        WikiPage { path: TOUR.into(), title: t!("Tour of the code", "코드 둘러보기"), kind: WikiKind::Tour, group: String::new(), body: render_tour(input, &links) },
    ];
    for (i, a) in input.areas.iter().enumerate() {
        out.push(WikiPage { path: a.path(), title: a.name.clone(), kind: WikiKind::Area, group: a.group.clone(), body: render_area(i, input, &links) });
    }
    out
}

fn head(page: &WikiPage) -> String {
    let kind = match page.kind {
        WikiKind::Overview => "overview",
        WikiKind::Tour => "tour",
        WikiKind::Area => "area",
    };
    format!("---\ntitle: {}\ngenerated: threadline\nsource: code structure\nwiki: {kind}\ndiataxis: explanation\n---\n\n", page.title.replace('\n', " "))
}

/// The page with its generated part replaced, keeping the prose and anything else people wrote. None when the file was written by hand (it has no markers), or nothing changed.
pub fn merge(existing: Option<&str>, page: &WikiPage) -> Option<String> {
    let block = format!("{START}\n\n{}\n{END}\n", page.body.trim_end());
    let text = match existing {
        None => format!("{}# {}\n\n{block}", head(page), page.title),
        Some(old) => {
            let (Some(s), Some(e)) = (old.find(START), old.find(END)) else { return None };
            if e < s {
                return None;
            }
            let body_start = old.strip_prefix("---\n").and_then(|rest| rest.find("\n---\n")).map(|i| i + 9).unwrap_or(0);
            let before = crate::reference::retitled(old, old[body_start..s].trim_start_matches('\n'), &page.title);
            let after = &old[e + END.len()..];
            format!("{}{before}{block}{}", head(page), after.trim_start_matches('\n'))
        }
    };
    (existing != Some(text.as_str())).then_some(text)
}

fn prose_span(text: &str) -> Option<(usize, usize)> {
    let s = text.find(PROSE_START)?;
    let e = text[s..].find(PROSE_END)? + s;
    Some((s + PROSE_START.len(), e))
}

/// The prose of a wiki page: what sits between its prose markers.
pub fn prose(text: &str) -> Option<&str> {
    prose_span(text).map(|(s, e)| text[s..e].trim()).filter(|p| !p.is_empty())
}

/// The page with `prose` between its prose markers, above the generated part. Text outside both pairs of markers stays.
pub fn with_prose(text: &str, prose: &str) -> String {
    let block = format!("{PROSE_START}\n\n{}\n\n{PROSE_END}", prose.trim());
    if let Some((s, e)) = prose_span(text) {
        return format!("{}{block}{}", &text[..s - PROSE_START.len()], &text[e + PROSE_END.len()..]);
    }
    match text.find(START) {
        Some(at) => format!("{}{block}\n\n{}", &text[..at], &text[at..]),
        None => format!("{}\n\n{block}\n", text.trim_end()),
    }
}

/// The page with its generated part blanked line for line, so only what people and the agent wrote is read for pins.
pub fn without_generated(text: &str) -> String {
    let (Some(s), Some(e)) = (text.find(START), text.find(END)) else { return text.to_string() };
    if e < s {
        return text.to_string();
    }
    let blank: String = text[s..e + END.len()].chars().filter(|c| *c == '\n').collect();
    format!("{}{blank}{}", &text[..s], &text[e + END.len()..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::{Relation, RelationKind};

    fn files(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn area(name: &str, dirs: &[&str]) -> WikiArea {
        WikiArea { slug: slug(name), name: name.into(), dirs: files(dirs), ..Default::default() }
    }

    #[test]
    fn reads_imports_in_each_language() {
        assert_eq!(imports("a.ts", "import { x } from './x';\nimport y from \"../y\";\nconst z = require('./z');\nimport './side.css';"), ["../y", "./side.css", "./x", "./z"]);
        assert_eq!(imports("a.py", "from app.orders import service, models as m\nimport os, app.db\nfrom . import util"), [".", ".util", "app.db", "app.orders", "app.orders.models", "app.orders.service", "os"]);
        assert_eq!(imports("src/a.rs", "use crate::store::Db;\nuse std::fmt;\npub use super::model::{A, B};"), ["crate::store::Db", "super::model"]);
        assert_eq!(imports("A.java", "import com.acme.orders.Order;\nimport static com.acme.Util.x;"), ["com.acme.Util.x", "com.acme.orders.Order"]);
    }

    #[test]
    fn resolves_imports_to_repository_files() {
        let all = files(&["src/cart/index.ts", "src/cart/total.ts", "src/app.tsx", "src/lib/money.ts", "backend/app/orders/service.py", "backend/app/orders/__init__.py", "backend/app/db.py", "crates/core/src/lib.rs", "crates/core/src/store/mod.rs", "crates/core/src/store/db.rs", "crates/core/src/model.rs"]);
        let r = Resolver::new(&all);
        assert_eq!(r.resolve("src/app.tsx", "./cart").as_deref(), Some("src/cart/index.ts"));
        assert_eq!(r.resolve("src/cart/index.ts", "./total").as_deref(), Some("src/cart/total.ts"));
        assert_eq!(r.resolve("src/cart/total.ts", "@/lib/money").as_deref(), Some("src/lib/money.ts"));
        assert_eq!(r.resolve("src/app.tsx", "react"), None);
        assert_eq!(r.resolve("backend/app/main.py", "app.orders.service").as_deref(), Some("backend/app/orders/service.py"));
        assert_eq!(r.resolve("backend/app/main.py", "app.orders").as_deref(), Some("backend/app/orders/__init__.py"));
        assert_eq!(r.resolve("backend/app/orders/service.py", "..db").as_deref(), Some("backend/app/db.py"));
        assert_eq!(r.resolve("crates/core/src/model.rs", "crate::store::db::Db").as_deref(), Some("crates/core/src/store/db.rs"));
        assert_eq!(r.resolve("crates/core/src/store/db.rs", "super::super::model").as_deref(), Some("crates/core/src/model.rs"));
    }

    #[test]
    fn areas_depend_on_each_other_by_imports_and_tables() {
        let mut orders = area("Orders", &["app/orders"]);
        orders.uses = vec![TableUse { table: "users".into(), entity: "User".into(), domain: "Users".into() }];
        let mut users = area("Users", &["app/users"]);
        users.tables = vec![Table { name: "users".into(), entity: "User".into(), file: "app/users/models.py".into(), line: 3, ..Default::default() }];
        let shared = area("Shared", &["app"]);
        let areas = vec![orders, users, shared];
        let edges = vec![("app/orders/service.py".to_string(), "app/users/models.py".to_string()), ("app/orders/service.py".to_string(), "app/orders/models.py".to_string()), ("app/users/service.py".to_string(), "app/db.py".to_string())];
        let links = area_links(&areas, &edges);
        assert_eq!(links.get(&(0, 1)), Some(&Link { imports: 1, tables: vec!["users".into()] }));
        assert_eq!(links.get(&(1, 2)).map(|l| l.imports), Some(1));
        assert!(!links.contains_key(&(0, 0)), "imports inside an area are not a dependency");
        assert_eq!(reading_order(&areas, &links), [2, 1, 0], "what others lean on is read first");
    }

    #[test]
    fn a_flow_follows_imports_from_the_entry_and_stays_in_the_area() {
        let edges: Vec<(String, String)> = [("o/router.py", "o/service.py"), ("o/router.py", "lib/auth.py"), ("o/service.py", "o/repo.py"), ("o/repo.py", "o/router.py")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        assert_eq!(flow("o/router.py", &edges, &|f| f.starts_with("o/")), ["o/router.py", "o/service.py", "o/repo.py"]);
    }

    fn sample() -> (Vec<WikiArea>, Vec<String>, Vec<(String, String)>) {
        let all = files(&["README.md", "app/orders/router.py", "app/orders/service.py", "app/orders/models.py", "app/users/models.py", "tests/orders/test_orders.py"]);
        let mut orders = area("Orders", &["app/orders"]);
        orders.group = "Sales and billing".into();
        orders.part = WikiPart::Domain;
        orders.endpoints = vec![Endpoint { method: "POST".into(), path: "/orders".into(), file: "app/orders/router.py".into(), line: 12, handler: "create_order".into(), ..Default::default() }];
        orders.tables = vec![Table { name: "orders".into(), entity: "Order".into(), file: "app/orders/models.py".into(), line: 5, columns: 2, relations: vec![Relation { to: "User".into(), kind: RelationKind::BelongsTo }] }];
        orders.tests = files(&["tests/orders/test_orders.py"]);
        orders.tests_total = 1;
        orders.docs = vec![("docs/orders.md".into(), "Orders | guide".into())];
        let mut users = area("Users", &["app/users"]);
        users.group = "Accounts".into();
        users.part = WikiPart::Domain;
        users.tables = vec![Table { name: "users".into(), entity: "User".into(), file: "app/users/models.py".into(), line: 3, ..Default::default() }];
        let edges = vec![("app/orders/router.py".to_string(), "app/orders/service.py".to_string()), ("app/orders/service.py".to_string(), "app/orders/models.py".to_string()), ("app/orders/models.py".to_string(), "app/users/models.py".to_string())];
        (vec![orders, users], all, edges)
    }

    #[test]
    fn renders_an_overview_a_tour_and_a_page_per_area() {
        let (areas, all, edges) = sample();
        let scan = ReferenceScan { tables: vec![crate::reference::DbTable { name: "orders".into(), entity: "Order".into(), columns: vec![crate::reference::Column { name: "id".into(), kind: "Integer".into(), primary: true, ..Default::default() }, crate::reference::Column { name: "user_id".into(), kind: "Vec<int>".into(), references: Some("users.id".into()), ..Default::default() }], file: "app/orders/models.py".into(), line: 5 }], ..Default::default() };
        let docs = vec![WikiDoc { path: "README.md".into(), title: "Acme".into(), ..Default::default() }];
        let pages = render(&WikiInputs { name: "acme", areas: &areas, files: &all, edges: &edges, scan: &scan, docs: &docs, frameworks: &["FastAPI".to_string()] });
        assert_eq!(pages.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), ["threadline/wiki/index.md", "threadline/wiki/tour.md", "threadline/wiki/orders.md", "threadline/wiki/users.md"]);
        let overview = &pages[0].body;
        assert!(overview.contains("| [Sales and billing · Orders](orders.md) | 1 endpoint, 1 table | `app/orders` |"), "{overview}");
        assert!(overview.contains("| Domains | 2 |\n| Areas | 2 |") && overview.contains("## Domains\n\n| Domain |") && overview.contains("## How the domains depend on each other"), "counts and headings name what is counted: {overview}");
        let korean = crate::i18n::in_language(true, || render_overview(&WikiInputs { name: "acme", areas: &areas, files: &all, edges: &edges, scan: &scan, docs: &docs, frameworks: &[] }, &area_links(&areas, &edges)));
        assert!(korean.contains("| 도메인 | 2 |\n| 영역 | 2 |") && korean.contains("## 도메인 사이의 의존 관계") && !korean.contains("영역 사이"), "{korean}");
        assert_eq!((josa("영역", "과", "와"), josa("폴더", "과", "와"), josa("도메인", "을", "를")), ("영역과".to_string(), "폴더와".to_string(), "도메인을".to_string()));
        assert_eq!(crate::i18n::in_language(true, || (group_cell("Platform"), group_cell("crm"))), ("플랫폼".to_string(), "`crm`".to_string()), "Threadline's own group names follow the language; a name from the code is code");
        assert!(overview.contains("flowchart LR") && overview.contains("a0 --> a1"), "{overview}");
        assert!(overview.contains("erDiagram") && overview.contains("orders }o--|| users : \"belongs to\""), "{overview}");
        let tour = &pages[1].body;
        let (users_at, orders_at) = (tour.find("[Users](users.md)").expect("present"), tour.find("[Orders](orders.md)").expect("present"));
        assert!(tour.starts_with("A reading path") && tour.contains("1. **Start with the README.** [Acme](../../README.md)") && users_at < orders_at, "{tour}");
        let page = &pages[2].body;
        assert!(page.contains("| `POST /orders` | `create_order` | [`app/orders/router.py:12`](../../app/orders/router.py#L12) |"), "{page}");
        assert!(page.contains("sequenceDiagram") && page.contains("c->>p0: POST /orders") && page.contains("p0->>p1: uses") && page.contains("p2->>db: orders"), "{page}");
        assert!(page.contains("    Integer id PK") && page.contains("    Vec_int_ user_id FK"), "{page}");
        assert!(page.contains("| [Users](users.md) | uses | 1 import |"), "{page}");
        assert!(page.contains("m0[") && page.contains("- [`tests/orders/test_orders.py`](../../tests/orders/test_orders.py)") && page.contains("- [Orders \\| guide](../../docs/orders.md)"), "{page}");
    }

    #[test]
    fn prose_and_hand_edits_survive_a_regeneration() {
        let (areas, all, edges) = sample();
        let scan = ReferenceScan::default();
        let input = WikiInputs { name: "acme", areas: &areas, files: &all, edges: &edges, scan: &scan, docs: &[], frameworks: &[] };
        let page = render(&input).remove(2);
        let first = merge(None, &page).expect("present");
        assert!(first.starts_with("---\ntitle: Orders\ngenerated: threadline\n") && crate::reference::is_generated(&first) && prose(&first).is_none());
        assert_eq!(merge(Some(&first), &page), None, "nothing changed");
        let with = with_prose(&first, "Orders take a cart and charge it. See `app/orders/service.py:1-20`.");
        assert_eq!(prose(&with), Some("Orders take a cart and charge it. See `app/orders/service.py:1-20`."));
        assert!(with.find(PROSE_START).expect("present") < with.find(START).expect("present"));
        let edited = format!("{with}\n## Notes from the team\n\nAsk before changing refunds.\n");
        let mut changed = page.clone();
        changed.body.push_str("\n## New part\n");
        let again = merge(Some(&edited), &changed).expect("present");
        assert!(again.contains("## New part") && again.contains("Orders take a cart and charge it.") && again.contains("Ask before changing refunds."), "{again}");
        let redrafted = with_prose(&again, "A new draft.");
        assert!(redrafted.contains("A new draft.") && !redrafted.contains("Orders take a cart") && redrafted.contains("Ask before changing refunds."));
        assert_eq!(merge(Some("# Orders\n\nWritten by hand.\n"), &page), None, "a page without markers is left alone");
        let only = without_generated(&again);
        assert!(!only.contains("## Entry points") && only.contains("Orders take a cart") && only.lines().count() == again.lines().count());
    }

    #[test]
    fn areas_come_from_domains_the_map_or_folders() {
        let map = FeatureMap { areas: vec![crate::map::MapArea { name: "Checkout".into(), screens: vec![crate::map::MapScreen { id: "cart".into(), name: "Cart".into(), route: "/cart".into(), files: vec!["src/cart".into()], journeys: vec![crate::map::Journey { name: "Add an item".into(), ..Default::default() }], ..Default::default() }] }] };
        let all = files(&["src/cart/index.ts", "src/cart/cart.test.ts", "src/pay/index.ts", "src/pay/card.ts"]);
        let docs = vec![WikiDoc { path: "docs/cart.md".into(), title: "Cart".into(), areas: vec!["Checkout".into()], ..Default::default() }];
        let from_map = areas(&map, None, &all, &docs);
        assert_eq!((from_map.len(), from_map[0].slug.as_str(), from_map[0].screens[0].journeys[0].as_str(), from_map[0].tests.len(), from_map[0].docs.len()), (1, "checkout", "Add an item", 1, 1));
        let from_folders = areas(&FeatureMap::default(), None, &all, &[]);
        assert_eq!(from_folders.iter().map(|a| a.dirs[0].as_str()).collect::<Vec<_>>(), ["src/cart", "src/pay"]);
        assert_eq!((slug("Index"), slug("Billing & Plans"), slug("주문")), ("area-index".to_string(), "billing-plans".to_string(), "주문".to_string()));
    }

    #[test]
    fn the_language_of_docs_is_read_from_their_prose() {
        let korean = "# 운영 가이드\n\n".to_string() + &"처음 맡은 사람이 하루 안에 따라 할 수 있도록 `app/orders/router.py` 순서대로 정리한 안내입니다.\n".repeat(8);
        let english = "# Guide\n\n".to_string() + &"Steps a new person can follow in a day, in order.\n".repeat(8);
        assert_eq!(reads_korean([korean.as_str()].into_iter()), Some(true));
        assert_eq!(reads_korean([english.as_str()].into_iter()), Some(false));
        assert_eq!(reads_korean(["# Hi\n"].into_iter()), None);
        let long = english.repeat(400);
        assert_eq!(reads_korean([korean.as_str(), korean.as_str(), long.as_str()].into_iter()), Some(true), "one long doc doesn't outvote the rest");
        assert_eq!(crate::i18n::in_language(true, || group_label("Accounts and access")), "계정과 권한");
        assert_eq!(crate::i18n::in_language(true, || group_label("orders")), "orders");
    }
}
