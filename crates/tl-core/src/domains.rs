use crate::living::ChangeCause;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Domain {
    pub id: String,
    pub name: String,
    /// Folders and files that make up the domain: code under them belongs to it.
    #[serde(default)]
    pub dirs: Vec<String>,
    /// A person named, placed, merged or split it; drafting again keeps its name, area and folders.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl Domain {
    pub fn touches(&self, path: &str) -> bool {
        self.dirs.iter().any(|d| under(path, d))
    }
}

/// How many letters must change, come or go to turn `a` into `b`.
fn edits(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (last + usize::from(ca != cb)).min(row[j] + 1).min(row[j + 1] + 1);
            last = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

fn under(path: &str, dir: &str) -> bool {
    let dir = dir.trim_end_matches('/');
    path == dir || path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainArea {
    pub name: String,
    pub domains: Vec<Domain>,
}

/// Shared by the team as `threadline/domains.json`: which folders make up which domain.
/// Endpoints, tables and jobs are read from the code, so the file stays small.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainMap {
    #[serde(default)]
    pub areas: Vec<DomainArea>,
}

impl DomainMap {
    pub fn domains(&self) -> impl Iterator<Item = (&DomainArea, &Domain)> {
        self.areas.iter().flat_map(|a| a.domains.iter().map(move |d| (a, d)))
    }

    pub fn find(&self, id: &str) -> Option<(&DomainArea, &Domain)> {
        self.domains().find(|(_, d)| d.id == id)
    }

    /// The domain a person means by `asked`: its id, or its id, name or folder written with other separators or in another case (`order_items` for `order-items`).
    pub fn resolve(&self, asked: &str) -> Option<(&DomainArea, &Domain)> {
        let key = crate::doc_index::name_key(asked);
        self.find(asked)
            .or_else(|| self.domains().find(|(_, d)| crate::doc_index::name_key(&d.id) == key))
            .or_else(|| self.domains().find(|(_, d)| crate::doc_index::name_key(&d.name) == key))
            .or_else(|| self.domains().find(|(_, d)| d.dirs.iter().any(|dir| dir.trim_end_matches('/') == asked.trim_end_matches('/') || crate::doc_index::name_key(dir.trim_end_matches('/').rsplit('/').next().unwrap_or(dir)) == key)))
    }

    /// Up to `max` ids close to `asked`: sharing a word with it, or a few letters off.
    pub fn closest(&self, asked: &str, max: usize) -> Vec<String> {
        let key = crate::doc_index::name_key(asked);
        let words: Vec<&str> = key.split(' ').filter(|w| w.len() >= 3).collect();
        let mut scored: Vec<(usize, &str)> = self
            .domains()
            .filter_map(|(_, d)| {
                let id = crate::doc_index::name_key(&d.id);
                let shared = words.iter().filter(|w| id.split(' ').any(|x| x == **w || x.starts_with(**w) || (w.starts_with(x) && x.len() >= 3))).count();
                let off = edits(&key, &id);
                if shared > 0 {
                    Some((off.min(9) + 10 * (words.len() - shared), d.id.as_str()))
                } else {
                    (off <= 2.max(key.chars().count() / 4)).then_some((off + 20, d.id.as_str()))
                }
            })
            .collect();
        scored.sort();
        scored.into_iter().take(max).map(|(_, id)| id.to_string()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.areas.iter().all(|a| a.domains.is_empty())
    }
}

/// How an endpoint stands against the repository's OpenAPI file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SpecState {
    /// The repository has no OpenAPI file.
    #[default]
    None,
    Listed,
    /// In the code, missing from the OpenAPI file.
    Unlisted,
    /// In the OpenAPI file with no handler found in the code.
    SpecOnly,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Endpoint {
    pub method: String,
    /// The full path, with every router prefix above it.
    pub path: String,
    pub file: String,
    pub line: u32,
    #[serde(default)]
    pub handler: String,
    /// What guards it, as the code names it: a dependency, guard, permission class or middleware.
    #[serde(default)]
    pub auth: Vec<String>,
    #[serde(default)]
    pub request: Option<String>,
    #[serde(default)]
    pub response: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub spec: SpecState,
}

impl Endpoint {
    pub fn key(&self) -> String {
        format!("{} {}", self.method, self.path)
    }

    fn shape(&self) -> (&str, &Option<String>, &Option<String>, &[String]) {
        (&self.handler, &self.request, &self.response, &self.auth)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    #[default]
    BelongsTo,
    HasMany,
    HasOne,
    ManyToMany,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Relation {
    /// The other entity or table, as the code names it.
    pub to: String,
    pub kind: RelationKind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Table {
    pub name: String,
    /// The class or struct that maps it.
    pub entity: String,
    pub file: String,
    pub line: u32,
    #[serde(default)]
    pub columns: u32,
    #[serde(default)]
    pub relations: Vec<Relation>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    #[default]
    Task,
    Cron,
    Consumer,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Job {
    pub name: String,
    pub kind: JobKind,
    /// A cron line, an interval or the queue it reads, when the code says.
    #[serde(default)]
    pub schedule: Option<String>,
    pub file: String,
    pub line: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CallKind {
    #[default]
    Http,
    Queue,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ExternalCall {
    pub kind: CallKind,
    /// The client library or class the call goes through.
    pub via: String,
    /// A host or queue name, when it is written in the code.
    #[serde(default)]
    pub target: Option<String>,
    pub file: String,
    pub line: u32,
}

/// What reading the code found, before it is grouped into domains. Kept on this Mac, never in the repository.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DomainScan {
    /// The commit that was read.
    #[serde(default)]
    pub head: Option<String>,
    #[serde(default)]
    pub frameworks: Vec<String>,
    #[serde(default)]
    pub endpoints: Vec<Endpoint>,
    #[serde(default)]
    pub tables: Vec<Table>,
    #[serde(default)]
    pub jobs: Vec<Job>,
    #[serde(default)]
    pub calls: Vec<ExternalCall>,
    /// Source files in each folder.
    #[serde(default)]
    pub folders: BTreeMap<String, u32>,
    #[serde(default)]
    pub tests: Vec<String>,
    /// Entities named by the files of a folder.
    #[serde(default)]
    pub refs: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub specs: Vec<String>,
    /// The screen drafter found screens in the same code.
    #[serde(default)]
    pub screens: u32,
    /// A cap was reached, so some endpoints or tables were left out.
    #[serde(default)]
    pub truncated: bool,
    #[serde(default)]
    pub scanned_ms: i64,
    #[serde(default)]
    pub took_ms: u32,
}

impl DomainScan {
    pub fn is_backend(&self) -> bool {
        !self.endpoints.is_empty() || !self.tables.is_empty()
    }
}

pub const MAX_ENDPOINTS: usize = 20_000;
pub const MAX_TABLES: usize = 5_000;
pub const MAX_JOBS: usize = 2_000;
pub const MAX_CALLS: usize = 2_000;
pub const MAX_TESTS: usize = 6_000;
const MAX_DIRS: usize = 16;
const MAX_USES: usize = 60;
const SHOWN_TESTS: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RepoKind {
    #[default]
    Unknown,
    Ui,
    Backend,
    Both,
}

impl RepoKind {
    pub fn of(screens: bool, backend: bool) -> Self {
        match (screens, backend) {
            (true, true) => RepoKind::Both,
            (true, false) => RepoKind::Ui,
            (false, true) => RepoKind::Backend,
            (false, false) => RepoKind::Unknown,
        }
    }
}

/// A domain a feature's changed files belong to, with how much of it they touch.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TouchedDomain {
    pub id: String,
    pub name: String,
    pub files: u32,
    /// Endpoints defined in the changed files.
    pub endpoints: u32,
}

/// The domains that own the changed files, most files first. Files under no domain are left out.
pub fn touched(found: &Assembled, changed: &[String]) -> Vec<TouchedDomain> {
    let owners = Owners::of(&found.map);
    let mut out: Vec<TouchedDomain> = Vec::new();
    for file in changed {
        let Some(id) = owners.owner(file) else { continue };
        let at = out.iter().position(|d| d.id == id).unwrap_or_else(|| {
            let name = found.map.find(id).map(|(_, d)| d.name.clone()).unwrap_or_else(|| id.to_string());
            out.push(TouchedDomain { id: id.to_string(), name, ..TouchedDomain::default() });
            out.len() - 1
        });
        out[at].files += 1;
        out[at].endpoints += found.detail(id).map_or(0, |d| d.endpoints.iter().filter(|e| &e.file == file).count() as u32);
    }
    out.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Another domain's table that this domain's code names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TableUse {
    pub table: String,
    pub entity: String,
    pub domain: String,
}

/// One domain's part of the code.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DomainDetail {
    pub id: String,
    pub endpoints: Vec<Endpoint>,
    pub tables: Vec<Table>,
    pub jobs: Vec<Job>,
    pub calls: Vec<ExternalCall>,
    pub tests: Vec<String>,
    pub tests_total: u32,
    pub files: u32,
    pub uses: Vec<TableUse>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Assembled {
    pub map: DomainMap,
    pub details: Vec<DomainDetail>,
}

impl Assembled {
    pub fn detail(&self, id: &str) -> Option<&DomainDetail> {
        self.details.iter().find(|d| d.id == id)
    }
}

const CONTAINERS: &[&str] = &[
    "src", "app", "apps", "api", "apis", "lib", "libs", "pkg", "internal", "cmd", "server", "backend", "services", "service", "modules", "module", "domain", "domains", "features", "feature", "packages", "routers", "router", "routes", "route", "controllers",
    "controller", "handlers", "handler", "views", "view", "endpoints", "endpoint", "resources", "resource", "rest", "web", "http", "main", "java", "kotlin", "com", "org", "io", "net", "dev", "kr", "co", "models", "model", "entities", "entity", "schemas", "schema",
    "repositories", "repository", "dto", "dtos", "v1", "v2", "v3", "v4", "tasks", "jobs", "workers", "worker", "consumers", "cron", "prisma", "db", "database", "persistence", "orm",
];
/// Folders that hold several services side by side.
const WORKSPACES: &[&str] = &["apps", "services", "packages", "backend"];
/// Folders that hold a service's own code: `billing/src/invoices` is the invoices of billing.
const STRUCTURAL: &[&str] = &["src", "app", "apps", "api", "internal", "pkg", "lib", "cmd", "server", "modules", "domains", "features", "packages"];
const STEM_SUFFIXES: &[&str] = &["controller", "controllers", "router", "routers", "routes", "route", "views", "view", "viewset", "viewsets", "handler", "handlers", "api", "endpoints", "endpoint", "resource", "service", "module", "entity", "model", "models", "repository", "rest", "urls", "blueprint", "bp", "job", "jobs", "task", "tasks", "worker", "consumer"];
const GENERIC_STEMS: &[&str] = &["main", "app", "application", "server", "index", "init", "routes", "router", "routers", "urls", "api", "views", "handlers", "handler", "models", "model", "entities", "entity", "schema", "schemas", "wsgi", "asgi", "manage", "config", "settings", "base", "mod", "lib", "tables", "db", "database", "openapi", "swagger"];
const ACRONYMS: &[&str] = &["api", "ai", "id", "ui", "url", "sms", "hr", "crm", "erp", "acl", "db", "qa", "faq", "sso", "pdf", "csv", "kpi", "seo", "cms", "iot", "llm"];

/// `OrderItem`, `order_item` and `order-item` → `order-item`.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if c.is_uppercase() && prev_lower && !out.ends_with('-') {
                out.push('-');
            }
            prev_lower = c.is_lowercase() || c.is_ascii_digit();
            out.extend(c.to_lowercase());
        } else {
            prev_lower = false;
            if !out.is_empty() && !out.ends_with('-') {
                out.push('-');
            }
        }
    }
    out.trim_matches('-').to_string()
}

/// `order-management` → `Order management`, `ai-usage` → `AI usage`.
pub fn readable(key: &str) -> String {
    let words: Vec<String> = key
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .enumerate()
        .map(|(i, w)| {
            if ACRONYMS.contains(&w) {
                w.to_uppercase()
            } else if i == 0 {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            } else {
                w.to_string()
            }
        })
        .collect();
    words.join(" ")
}

fn singular(word: &str) -> String {
    if word.len() > 4 && word.ends_with("ies") {
        format!("{}y", &word[..word.len() - 3])
    } else if word.len() > 3 && word.ends_with('s') && !word.ends_with("ss") && !word.ends_with("us") {
        word[..word.len() - 1].to_string()
    } else {
        word.to_string()
    }
}

fn canon(key: &str) -> String {
    key.split('-').map(singular).collect::<Vec<_>>().join("-")
}

fn stem_key(file: &str) -> Option<String> {
    let stem = file.split('.').next().unwrap_or(file);
    let slugged = slug(stem);
    let mut tokens: Vec<&str> = slugged.split('-').filter(|t| !t.is_empty()).collect();
    while tokens.len() > 1 && tokens.first().is_some_and(|t| *t == "test") {
        tokens.remove(0);
    }
    while tokens.len() > 1 && tokens.last().is_some_and(|t| STEM_SUFFIXES.contains(t)) {
        tokens.pop();
    }
    let key = tokens.join("-");
    (!key.is_empty() && !GENERIC_STEMS.contains(&key.as_str()) && !STEM_SUFFIXES.contains(&key.as_str())).then_some(key)
}

/// Where a file sits: the domain its folders name, the folder or file that is the domain's root, and the service above it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Place {
    key: Option<String>,
    root: String,
    area: Option<String>,
    /// The key came from a folder, not from the file's own name.
    from_dir: bool,
}

fn place(path: &str, base: &str) -> Place {
    let rel = if base.is_empty() { path } else { path.strip_prefix(base).map(|r| r.trim_start_matches('/')).unwrap_or(path) };
    let segs: Vec<&str> = rel.split('/').collect();
    let (file, dirs) = segs.split_last().map(|(f, d)| (*f, d)).unwrap_or((rel, &[]));
    let is = |list: &[&str], s: &str| list.contains(&s.to_ascii_lowercase().as_str());
    let join = |n: usize| {
        let head = dirs[..n].join("/");
        if base.is_empty() { head } else { format!("{base}/{head}") }
    };
    let workspaces = |n: usize| dirs[..n].iter().all(|d| is(WORKSPACES, d));
    let mut i = 0;
    // `internal/user` is Go's private code, `api/internal` is a domain of its own.
    while i < dirs.len() && is(CONTAINERS, dirs[i]) && (!dirs[i].eq_ignore_ascii_case("internal") || workspaces(i)) {
        i += 1;
    }
    if i >= dirs.len() {
        return Place { key: stem_key(file), root: path.to_string(), area: None, from_dir: false };
    }
    if workspaces(i) && dirs.get(i + 1).is_some_and(|d| is(STRUCTURAL, d)) {
        let mut k = i + 1;
        while k < dirs.len() && is(CONTAINERS, dirs[k]) {
            k += 1;
        }
        if k < dirs.len() {
            return Place { key: Some(slug(dirs[k])), root: join(k + 1), area: Some(slug(dirs[i])), from_dir: true };
        }
    }
    Place { key: Some(slug(dirs[i])), root: join(i + 1), area: None, from_dir: true }
}

/// The deepest folder that has items in two or more of its sub-folders, so a package prefix or a project folder drops out.
fn common_base(files: &[&str]) -> String {
    let Some(first) = files.first() else { return String::new() };
    let mut base: Vec<&str> = first.split('/').collect();
    base.pop();
    for f in files {
        let dirs: Vec<&str> = f.split('/').collect();
        let same = base.iter().zip(&dirs[..dirs.len().saturating_sub(1)]).take_while(|(a, b)| a == b).count();
        base.truncate(same);
    }
    loop {
        let prefix = base.join("/");
        let children: BTreeSet<&str> = files
            .iter()
            .filter_map(|f| if prefix.is_empty() { Some(*f) } else { f.strip_prefix(&prefix).map(|r| r.trim_start_matches('/')) })
            .filter_map(|r| r.split_once('/').map(|(d, _)| d))
            .collect();
        if base.is_empty() || children.len() >= 2 {
            return prefix;
        }
        base.pop();
    }
}

fn url_key(path: &str) -> Option<String> {
    path.split('/')
        .filter(|s| !s.is_empty() && !s.starts_with(['{', ':', '<', '*', '[']))
        .map(slug)
        .find(|s| !s.is_empty() && !["api", "rest", "v1", "v2", "v3", "v4"].contains(&s.as_str()))
}

/// The existing key a name belongs to: the same word, its plural, or the longest key its words start with.
fn match_key<'a>(name: &str, keys: impl Iterator<Item = &'a String>) -> Option<String> {
    let want: Vec<String> = name.split('-').map(singular).collect();
    let mut best: Option<(usize, &String)> = None;
    for k in keys {
        let have: Vec<String> = k.split('-').map(singular).collect();
        if have.len() <= want.len() && have.iter().zip(&want).all(|(a, b)| a == b) && have.iter().map(String::len).sum::<usize>() >= 3 && best.is_none_or(|(n, _)| have.len() > n) {
            best = Some((have.len(), k));
        }
    }
    best.map(|(_, k)| k.clone())
}

const AREA_WORDS: &[(&str, &[&str])] = &[
    ("Accounts and access", &["auth", "acl", "user", "account", "session", "permission", "role", "login", "oauth", "sso", "identity", "profile", "member", "token", "access", "policy"]),
    ("Messaging", &["notification", "chat", "message", "mail", "email", "sms", "push", "notice", "board", "comment", "inbox", "alert", "announcement", "feed"]),
    ("Billing and sales", &["payment", "billing", "order", "invoice", "customer", "credit", "sale", "subscription", "cart", "checkout", "pricing", "price", "product", "catalog", "coupon", "refund", "wallet", "plan", "ledger", "royalty", "commission", "settlement", "payout", "fee", "tax", "loyalty", "point", "reward", "discount"]),
    ("Scheduling", &["schedule", "calendar", "todo", "task", "event", "booking", "appointment", "attendance", "timetable", "reservation", "shift"]),
    ("Content", &["document", "file", "upload", "media", "image", "book", "post", "article", "page", "blog", "content", "asset"]),
    ("Inventory and delivery", &["inventory", "stock", "warehouse", "delivery", "shipment", "shipping", "logistic", "fulfillment", "supplier", "carrier", "courier", "parcel"]),
    ("Insights", &["report", "stat", "statistic", "analytic", "dashboard", "metric", "log", "audit", "search", "export", "usage", "history", "tracking", "insight", "kpi"]),
    ("People", &["staff", "employee", "hr", "hrm", "director", "manager", "teacher", "tutor", "instructor", "student", "parent", "guardian", "team", "department", "organization", "company", "branch", "facility", "office", "store", "contact", "payroll", "salary"]),
    ("Marketing", &["marketing", "campaign", "landing", "popup", "banner", "promotion", "referral", "refer", "lead", "survey", "newsletter", "seo"]),
    ("Learning", &["course", "class", "lesson", "lecture", "grade", "exam", "quiz", "curriculum", "roadmap", "homework", "assignment", "enrollment", "school", "term", "semester", "career", "study", "learning", "training"]),
    ("Support", &["support", "ticket", "helpdesk", "counsel", "advice", "consult", "inquiry", "faq", "complaint", "feedback", "voc"]),
    ("Data", &["db", "database", "dataset", "data", "etl", "sync", "import", "migration", "backup", "replica"]),
    ("Platform", &["common", "core", "shared", "health", "internal", "external", "config", "setting", "admin", "system", "util", "webhook", "integration", "worker", "job", "cron", "batch", "queue", "scheduler", "doc", "openapi", "swagger", "gateway", "proxy", "monitoring", "flag", "device"]),
];
const OTHER: &str = "Other";
const ONE: &str = "Domains";
const ONE_AREA: usize = 5;
/// How many domains share a first word before the word is an area of its own even though a well-known group fits.
const OWN_AREA: u32 = 4;
/// The shortest word a longer one may grow from and still be the same family: `counsel` and `counseling`.
const STEM: usize = 5;
/// How much of a domain's reading of other domains' tables must point at one area for it to join that area.
const PULL: f32 = 0.5;

fn same_family(short: &str, long: &str) -> bool {
    short == long || (short.len() >= STEM && long.starts_with(short))
}

fn known_area(key: &str) -> Option<&'static str> {
    let words: Vec<String> = key.split('-').map(singular).collect();
    AREA_WORDS.iter().find(|(_, list)| words.iter().any(|w| list.iter().any(|l| same_family(l, w) || same_family(w, l)))).map(|(name, _)| *name)
}

/// An area for every key: the service it sits in, the word several domains start with, a well-known group, the area
/// whose tables it reads most, or Other. `links` weighs how much two domains read each other's tables.
fn auto_areas(keys: &[(String, Option<String>)], links: &HashMap<String, Vec<(String, f32)>>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let services: BTreeSet<&String> = keys.iter().filter_map(|(_, a)| a.as_ref()).collect();
    if services.len() >= 2 {
        for (k, a) in keys {
            if let Some(a) = a {
                out.insert(k.clone(), readable(a));
            }
        }
    }
    if keys.len() <= ONE_AREA && out.is_empty() {
        return keys.iter().map(|(k, _)| (k.clone(), ONE.to_string())).collect();
    }
    let first_of = |k: &str| singular(k.split('-').next().unwrap_or(k));
    let firsts: BTreeSet<String> = keys.iter().filter(|(k, _)| !out.contains_key(k)).map(|(k, _)| first_of(k)).collect();
    let stem_of = |first: &str| firsts.iter().filter(|f| same_family(f, first)).min_by_key(|f| f.len()).cloned().unwrap_or_else(|| first.to_string());
    let mut families: BTreeMap<String, u32> = BTreeMap::new();
    for (k, _) in keys.iter().filter(|(k, _)| !out.contains_key(k)) {
        *families.entry(stem_of(&first_of(k))).or_default() += 1;
    }
    for (k, _) in keys {
        if out.contains_key(k) {
            continue;
        }
        let stem = stem_of(&first_of(k));
        let family = if stem.len() >= 3 { families.get(&stem).copied().unwrap_or(0) } else { 0 };
        // A family of two or three is too small to be an area of its own when a well-known group fits it.
        let area = match family {
            0 | 1 => known_area(k).unwrap_or(OTHER).to_string(),
            n if n < OWN_AREA => known_area(&stem).map_or_else(|| readable(&stem), str::to_string),
            _ => readable(&stem),
        };
        out.insert(k.clone(), area);
    }
    // An area of one domain says nothing: it joins Other, unless it is a service of its own.
    let mut sizes: HashMap<String, u32> = HashMap::new();
    for area in out.values() {
        *sizes.entry(area.clone()).or_default() += 1;
    }
    let free = |hint: &Option<String>| hint.is_none() || services.len() < 2;
    for (k, hint) in keys {
        if free(hint) {
            let area = out.entry(k.clone()).or_default();
            if sizes.get(area.as_str()).copied().unwrap_or(0) < 2 {
                *area = OTHER.to_string();
            }
        }
    }
    // What is left joins the area whose tables it reads, or that reads its tables, clearly more than any other.
    let settled = out.clone();
    for (k, hint) in keys {
        if !free(hint) || settled.get(k).map(String::as_str) != Some(OTHER) {
            continue;
        }
        let mut pull: BTreeMap<&str, f32> = BTreeMap::new();
        for (other, weight) in links.get(k).map(Vec::as_slice).unwrap_or_default() {
            if let Some(area) = settled.get(other).filter(|a| a.as_str() != OTHER) {
                *pull.entry(area.as_str()).or_default() += weight;
            }
        }
        let mut ranked: Vec<(&str, f32)> = pull.into_iter().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        if let Some((area, best)) = ranked.first().copied()
            && best >= PULL
            && ranked.get(1).is_none_or(|(_, next)| best >= next * 1.5)
        {
            out.insert(k.clone(), area.to_string());
        }
    }
    out
}

/// How strongly two domains are tied by one reading the other's tables. A table everyone reads ties nobody.
fn table_links(uses: &BTreeMap<String, BTreeSet<(String, String, String)>>) -> HashMap<String, Vec<(String, f32)>> {
    let mut readers: HashMap<(&str, &str), u32> = HashMap::new();
    for tables in uses.values() {
        for (table, _, owner) in tables {
            *readers.entry((owner.as_str(), table.as_str())).or_default() += 1;
        }
    }
    let mut out: HashMap<String, Vec<(String, f32)>> = HashMap::new();
    for (reader, tables) in uses {
        for (table, _, owner) in tables {
            let weight = 1.0 / readers.get(&(owner.as_str(), table.as_str())).copied().unwrap_or(1) as f32;
            out.entry(reader.clone()).or_default().push((owner.clone(), weight));
            out.entry(owner.clone()).or_default().push((reader.clone(), weight));
        }
    }
    out
}

fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

/// The owner of a path: the longest root above it.
fn owner_of<'a>(path: &str, roots: &'a HashMap<String, String>) -> Option<&'a String> {
    let mut at = path;
    loop {
        if let Some(k) = roots.get(at) {
            return Some(k);
        }
        match at.rsplit_once('/') {
            Some((up, _)) => at = up,
            None => return None,
        }
    }
}

#[derive(Default)]
struct Bucket {
    endpoints: Vec<Endpoint>,
    tables: Vec<Table>,
    jobs: Vec<Job>,
    calls: Vec<ExternalCall>,
    roots: BTreeSet<String>,
    area: Option<String>,
}

/// Groups what the scan found into domains. Folders a person locked to a domain keep their code; the rest goes by
/// folder, then by router or OpenAPI tag, then by the path's first word.
pub fn assemble(saved: Option<&DomainMap>, scan: &DomainScan) -> Assembled {
    let locked: Vec<&Domain> = saved.map(|m| m.domains().map(|(_, d)| d).filter(|d| d.locked).collect()).unwrap_or_default();
    let mut roots: HashMap<String, String> = HashMap::new();
    for d in &locked {
        for dir in &d.dirs {
            roots.insert(dir.trim_end_matches('/').to_string(), d.id.clone());
        }
    }
    let located: Vec<&str> = scan.endpoints.iter().filter(|e| e.spec != SpecState::SpecOnly).map(|e| e.file.as_str()).chain(scan.tables.iter().map(|t| t.file.as_str())).collect();
    let base = common_base(&located);
    let mut buckets: BTreeMap<String, Bucket> = BTreeMap::new();
    for d in &locked {
        buckets.entry(d.id.clone()).or_default();
    }
    let mut auto_roots: HashMap<String, String> = HashMap::new();
    let mut loose_endpoints: Vec<&Endpoint> = Vec::new();
    for e in &scan.endpoints {
        if let Some(k) = owner_of(&e.file, &roots) {
            buckets.entry(k.clone()).or_default().endpoints.push(e.clone());
            continue;
        }
        let p = if e.spec == SpecState::SpecOnly { Place::default() } else { place(&e.file, &base) };
        match p.key {
            Some(k) => {
                let b = buckets.entry(k.clone()).or_default();
                b.endpoints.push(e.clone());
                b.roots.insert(p.root.clone());
                b.area = b.area.take().or(p.area);
                auto_roots.insert(p.root, k);
            }
            None => loose_endpoints.push(e),
        }
    }
    let mut loose_tables: Vec<(&Table, Place)> = Vec::new();
    for t in &scan.tables {
        if let Some(k) = owner_of(&t.file, &roots) {
            buckets.entry(k.clone()).or_default().tables.push(t.clone());
            continue;
        }
        let p = place(&t.file, &base);
        match (&p.key, p.from_dir) {
            (Some(k), true) => {
                let b = buckets.entry(k.clone()).or_default();
                b.tables.push(t.clone());
                b.roots.insert(p.root.clone());
                b.area = b.area.take().or(p.area.clone());
                auto_roots.insert(p.root.clone(), k.clone());
            }
            _ => loose_tables.push((t, p)),
        }
    }
    // Files whose routes and tables were placed by tag, path or name: a file that went to one domain belongs to it.
    let mut loose_files: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in loose_endpoints {
        let key = e.tags.first().map(|t| slug(t)).filter(|t| !t.is_empty()).or_else(|| url_key(&e.path)).unwrap_or_else(|| "general".to_string());
        let key = match_key(&key, buckets.keys()).unwrap_or(key);
        if e.spec != SpecState::SpecOnly {
            loose_files.entry(e.file.clone()).or_default().insert(key.clone());
        }
        buckets.entry(key).or_default().endpoints.push(e.clone());
    }
    for (t, p) in loose_tables {
        let own = slug(&t.entity);
        let named = p.key.clone().and_then(|k| match_key(&k, buckets.keys())).or_else(|| match_key(&own, buckets.keys()));
        let key = named.unwrap_or_else(|| {
            let folder = folder_of(&t.file).rsplit('/').next().filter(|f| !f.is_empty()).map(slug);
            folder.or_else(|| t.file.rsplit('/').next().and_then(|f| f.split('.').next()).map(slug)).filter(|k| !k.is_empty()).unwrap_or_else(|| "models".to_string())
        });
        let b = buckets.entry(key.clone()).or_default();
        b.tables.push(t.clone());
        if p.key.is_some() && !p.from_dir {
            b.roots.insert(t.file.clone());
            auto_roots.insert(t.file.clone(), key);
        } else {
            loose_files.entry(t.file.clone()).or_default().insert(key);
        }
    }
    for (file, keys) in loose_files {
        if keys.len() != 1 {
            continue;
        }
        let Some(key) = keys.into_iter().next().filter(|k| buckets.contains_key(k)) else { continue };
        let folder = folder_of(&file);
        let named = folder.rsplit('/').next().is_some_and(|last| !last.is_empty() && canon(&slug(last)) == canon(&key));
        let root = if named { folder.to_string() } else { file };
        if owner_of(&root, &roots).is_none() && owner_of(&root, &auto_roots).is_none_or(|k| *k == key) {
            if let Some(b) = buckets.get_mut(&key) {
                b.roots.insert(root.clone());
            }
            auto_roots.insert(root, key);
        }
    }
    let mut merged: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for k in buckets.keys() {
        merged.entry(canon(k)).or_default().push(k.clone());
    }
    for group in merged.values().filter(|g| g.len() > 1) {
        let keep = group.iter().filter(|k| locked.iter().any(|d| d.id == **k)).chain(group.iter()).max_by_key(|k| (locked.iter().any(|d| d.id == **k), buckets.get(*k).map_or(0, |b| b.endpoints.len()), k.len())).cloned().unwrap_or_default();
        for k in group.iter().filter(|k| **k != keep && !locked.iter().any(|d| d.id == **k)) {
            if let Some(from) = buckets.remove(k) {
                for r in &from.roots {
                    auto_roots.insert(r.clone(), keep.clone());
                }
                let into = buckets.entry(keep.clone()).or_default();
                into.endpoints.extend(from.endpoints);
                into.tables.extend(from.tables);
                into.roots.extend(from.roots);
                into.area = into.area.take().or(from.area);
            }
        }
    }
    for (root, key) in &auto_roots {
        roots.entry(root.clone()).or_insert_with(|| key.clone());
    }
    // A folder that only holds jobs becomes a root after every job found its domain by name.
    let mut job_roots: Vec<(String, String)> = Vec::new();
    for j in &scan.jobs {
        let key = owner_of(&j.file, &roots).cloned().or_else(|| {
            let p = place(&j.file, &base);
            let named = p.key.as_ref().and_then(|k| match_key(k, buckets.keys())).or_else(|| match_key(&slug(&j.name), buckets.keys()));
            named.or_else(|| p.key.filter(|_| p.from_dir)).or_else(|| j.file.split('/').next().filter(|s| j.file.contains('/') && !s.is_empty()).map(slug))
        });
        let key = key.unwrap_or_else(|| "jobs".to_string());
        let fresh = !buckets.contains_key(&key);
        let b = buckets.entry(key.clone()).or_default();
        b.jobs.push(j.clone());
        if fresh {
            let root = j.file.split('/').next().filter(|_| j.file.contains('/')).unwrap_or(&j.file).to_string();
            b.roots.insert(root.clone());
            job_roots.push((root, key));
        }
    }
    for (root, key) in job_roots {
        roots.entry(root).or_insert(key);
    }
    for c in &scan.calls {
        if let Some(k) = owner_of(&c.file, &roots)
            && let Some(b) = buckets.get_mut(k)
        {
            b.calls.push(c.clone());
        }
    }

    let entity_owner: HashMap<&str, (&str, &str)> = buckets.iter().flat_map(|(k, b)| b.tables.iter().map(move |t| (t.entity.as_str(), (k.as_str(), t.name.as_str())))).collect();
    let mut uses: BTreeMap<String, BTreeSet<(String, String, String)>> = BTreeMap::new();
    for (folder, entities) in &scan.refs {
        let Some(k) = owner_of(folder, &roots) else { continue };
        for e in entities {
            if let Some((owner, table)) = entity_owner.get(e.as_str())
                && *owner != k.as_str()
            {
                uses.entry(k.clone()).or_default().insert((table.to_string(), e.clone(), owner.to_string()));
            }
        }
    }
    let mut files: HashMap<String, u32> = HashMap::new();
    for (folder, n) in &scan.folders {
        if let Some(k) = owner_of(folder, &roots) {
            *files.entry(k.clone()).or_default() += n;
        }
    }
    for (root, key) in &roots {
        let is_file = root.rsplit('/').next().is_some_and(|name| name.contains('.'));
        if is_file && owner_of(folder_of(root), &roots) != Some(key) {
            *files.entry(key.clone()).or_default() += 1;
        }
    }
    let mut tests: HashMap<String, Vec<String>> = HashMap::new();
    let wanted: HashMap<String, &String> = buckets.keys().map(|k| (canon(k), k)).collect();
    for t in &scan.tests {
        let owner = owner_of(t, &roots).or_else(|| {
            let mut segs: Vec<&str> = t.split('/').collect();
            let file = segs.pop().unwrap_or_default();
            segs.iter().rev().filter_map(|s| wanted.get(&canon(&slug(s))).copied()).next().or_else(|| stem_key(file).and_then(|k| wanted.get(&canon(&k)).copied().or_else(|| match_key(&k, buckets.keys()).and_then(|m| buckets.get_key_value(&m).map(|(key, _)| key)))))
        });
        if let Some(k) = owner {
            tests.entry(k.clone()).or_default().push(t.clone());
        }
    }

    let keys: Vec<(String, Option<String>)> = buckets.iter().filter(|(k, _)| !locked.iter().any(|d| d.id == **k)).map(|(k, b)| (k.clone(), b.area.clone())).collect();
    let areas = auto_areas(&keys, &table_links(&uses));
    let mut map = DomainMap::default();
    let mut details = Vec::new();
    for (key, mut b) in buckets {
        let saved_domain = saved.and_then(|m| m.find(&key)).filter(|(_, d)| d.locked);
        let (area, domain) = match saved_domain {
            Some((a, d)) => (a.name.clone(), d.clone()),
            None => {
                let mut dirs: Vec<String> = b.roots.iter().filter(|r| !b.roots.iter().any(|o| o != *r && under(r, o))).cloned().collect();
                dirs.truncate(MAX_DIRS);
                (areas.get(&key).cloned().unwrap_or_else(|| OTHER.to_string()), Domain { id: key.clone(), name: readable(&key), dirs, locked: false })
            }
        };
        b.endpoints.sort_by(|x, y| (x.path.as_str(), method_rank(&x.method), x.method.as_str()).cmp(&(y.path.as_str(), method_rank(&y.method), y.method.as_str())).then_with(|| (&x.file, x.line).cmp(&(&y.file, y.line))));
        b.endpoints.dedup_by(|x, y| x.method == y.method && x.path == y.path && x.file == y.file);
        b.tables.sort_by(|x, y| x.name.cmp(&y.name));
        b.jobs.sort_by(|x, y| x.name.cmp(&y.name));
        b.calls.sort_by(|x, y| (&x.via, &x.file, x.line).cmp(&(&y.via, &y.file, y.line)));
        let mut mine = tests.remove(&key).unwrap_or_default();
        mine.sort();
        let tests_total = mine.len() as u32;
        mine.truncate(SHOWN_TESTS);
        let used: Vec<TableUse> = uses.remove(&key).unwrap_or_default().into_iter().take(MAX_USES).map(|(table, entity, domain)| TableUse { table, entity, domain }).collect();
        details.push(DomainDetail { id: key.clone(), endpoints: b.endpoints, tables: b.tables, jobs: b.jobs, calls: b.calls, tests: mine, tests_total, files: files.get(&key).copied().unwrap_or(0), uses: used });
        match map.areas.iter_mut().find(|a| a.name == area) {
            Some(a) => a.domains.push(domain),
            None => map.areas.push(DomainArea { name: area, domains: vec![domain] }),
        }
    }
    for a in map.areas.iter_mut() {
        a.domains.sort_by_key(|x| x.name.to_lowercase());
    }
    map.areas.sort_by_key(|x| (x.name == OTHER, x.name.to_lowercase()));
    Assembled { map, details }
}

pub fn method_rank(method: &str) -> u8 {
    match method {
        "GET" => 0,
        "POST" => 1,
        "PUT" => 2,
        "PATCH" => 3,
        "DELETE" => 4,
        _ => 5,
    }
}

/// A path with every parameter as `{}` and no trailing slash, so `/users/:id`, `/users/{user_id}/` and `/users/<int:pk>` meet.
pub fn path_key(path: &str) -> String {
    let p: Vec<String> = path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| if s.starts_with([':', '{', '<', '[', '$', '*']) { "{}".to_string() } else { s.to_ascii_lowercase() })
        .collect();
    format!("/{}", p.join("/"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DomainChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DomainPart {
    Domain,
    Endpoint,
    Table,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainChange {
    pub kind: DomainChangeKind,
    pub part: DomainPart,
    pub domain: String,
    pub domain_name: String,
    /// `GET /orders/{id}`, a table's name, or the domain's name.
    pub label: String,
    pub causes: Vec<ChangeCause>,
}

/// One time the domain map followed the code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainUpdate {
    pub id: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub causes: Vec<ChangeCause>,
    pub changes: Vec<DomainChange>,
    /// Changes left out of `changes` because there were too many to list.
    pub more: u32,
    pub seen: bool,
}

/// What this Mac remembers about the domain map following the code. Kept out of the repository.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DomainLiving {
    #[serde(default)]
    pub head: Option<String>,
    /// Oldest first.
    #[serde(default)]
    pub updates: Vec<DomainUpdate>,
    /// With one map for every branch: domains a person named whose code this branch doesn't have, with their areas.
    #[serde(default)]
    pub aside: Vec<(String, Domain)>,
    /// Commits of `updates` that are on another branch than the one checked out.
    #[serde(default)]
    pub away: Vec<String>,
}

const KEEP_UPDATES: usize = 30;
const MAX_CHANGES: usize = 200;

fn causes_for(file: &str, changed: &[(ChangeCause, Vec<String>)]) -> Vec<ChangeCause> {
    changed.iter().filter(|(_, files)| files.iter().any(|f| f == file)).map(|(c, _)| c.clone()).collect()
}

/// What moved between two readings of the code: domains, endpoints and tables that came, went or changed shape.
pub fn diff(before: &Assembled, after: &Assembled, changed: &[(ChangeCause, Vec<String>)]) -> Vec<DomainChange> {
    let name = |a: &Assembled, id: &str| a.map.find(id).map(|(_, d)| d.name.clone()).unwrap_or_else(|| readable(id));
    let mut out = Vec::new();
    for d in &after.details {
        let Some(old) = before.detail(&d.id) else {
            let causes = d.endpoints.first().map(|e| causes_for(&e.file, changed)).unwrap_or_default();
            out.push(DomainChange { kind: DomainChangeKind::Added, part: DomainPart::Domain, domain: d.id.clone(), domain_name: name(after, &d.id), label: name(after, &d.id), causes });
            continue;
        };
        // Two files may answer one path. Each is matched with itself first, then with one that moved.
        let mut left: Vec<&Endpoint> = old.endpoints.iter().collect();
        let mut pairs: Vec<(&Endpoint, Option<&Endpoint>)> = d.endpoints.iter().map(|e| (e, None)).collect();
        for same_file in [true, false] {
            for (e, was) in pairs.iter_mut().filter(|(_, was)| was.is_none()) {
                *was = left.iter().position(|o| o.method == e.method && o.path == e.path && (!same_file || o.file == e.file)).map(|i| left.remove(i));
            }
        }
        let mut push = |kind, part, label: String, file: &str| out.push(DomainChange { kind, part, domain: d.id.clone(), domain_name: name(after, &d.id), label, causes: causes_for(file, changed) });
        for (e, was) in pairs {
            match was {
                None => push(DomainChangeKind::Added, DomainPart::Endpoint, e.key(), &e.file),
                Some(o) if o.shape() != e.shape() => push(DomainChangeKind::Changed, DomainPart::Endpoint, e.key(), &e.file),
                Some(_) => {}
            }
        }
        for e in left {
            push(DomainChangeKind::Removed, DomainPart::Endpoint, e.key(), &e.file);
        }
        for t in &d.tables {
            match old.tables.iter().find(|o| o.name == t.name) {
                None => push(DomainChangeKind::Added, DomainPart::Table, t.name.clone(), &t.file),
                Some(o) if o.relations != t.relations || o.columns != t.columns => push(DomainChangeKind::Changed, DomainPart::Table, t.name.clone(), &t.file),
                Some(_) => {}
            }
        }
        for t in old.tables.iter().filter(|o| !d.tables.iter().any(|t| t.name == o.name)) {
            push(DomainChangeKind::Removed, DomainPart::Table, t.name.clone(), &t.file);
        }
    }
    for d in before.details.iter().filter(|d| after.detail(&d.id).is_none()) {
        out.push(DomainChange { kind: DomainChangeKind::Removed, part: DomainPart::Domain, domain: d.id.clone(), domain_name: name(before, &d.id), label: name(before, &d.id), causes: Vec::new() });
    }
    out
}

impl DomainLiving {
    pub fn record(&mut self, at_ms: i64, causes: Vec<ChangeCause>, mut changes: Vec<DomainChange>) -> Option<&DomainUpdate> {
        if changes.is_empty() {
            return None;
        }
        let more = changes.len().saturating_sub(MAX_CHANGES) as u32;
        changes.truncate(MAX_CHANGES);
        let id = self.updates.last().map_or(1, |u| u.id + 1);
        self.updates.push(DomainUpdate { id, at_ms, causes, changes, more, seen: false });
        if self.updates.len() > KEEP_UPDATES {
            let extra = self.updates.len() - KEEP_UPDATES;
            self.updates.drain(..extra);
        }
        self.updates.last()
    }

    /// Updates nobody closed yet that are about the code checked out, oldest first.
    pub fn open(&self) -> impl DoubleEndedIterator<Item = &DomainUpdate> {
        self.updates.iter().filter(|u| !u.seen && !crate::living::all_away(&u.causes, &self.away))
    }

    /// Endpoints and tables added to a domain by updates nobody closed yet.
    pub fn fresh(&self, domain: &str) -> Vec<&str> {
        self.open().flat_map(|u| &u.changes).filter(|c| c.domain == domain && c.kind == DomainChangeKind::Added && c.part != DomainPart::Domain).map(|c| c.label.as_str()).collect()
    }

    pub fn is_new(&self, domain: &str) -> bool {
        self.open().flat_map(|u| &u.changes).any(|c| c.domain == domain && c.kind == DomainChangeKind::Added && c.part == DomainPart::Domain)
    }
}

/// One entry of `threadline/map-changelog.md`.
pub fn changelog_entry(u: &DomainUpdate, korean: bool) -> String {
    let (y, m, d) = crate::automation::civil(u.at_ms.div_euclid(86_400_000));
    let mut out = format!("## {y}-{m:02}-{d:02} · {}\n\n", if korean { "도메인 지도 갱신" } else { "Domain map updated" });
    if !u.causes.is_empty() {
        let list: Vec<String> = u.causes.iter().take(8).map(|c| c.commit.as_ref().map(|s| format!("`{s}` {}", c.title)).unwrap_or_else(|| c.title.clone())).collect();
        let more = u.causes.len().saturating_sub(8);
        out.push_str(&format!("{} {}{}\n\n", if korean { "원인:" } else { "From" }, list.join(", "), if more > 0 { format!(" +{more}") } else { String::new() }));
    }
    const LISTED: usize = 30;
    for c in u.changes.iter().take(LISTED) {
        let what = match (c.part, korean) {
            (DomainPart::Domain, false) => "domain",
            (DomainPart::Domain, true) => "도메인",
            (DomainPart::Endpoint, false) => "endpoint",
            (DomainPart::Endpoint, true) => "API",
            (DomainPart::Table, false) => "table",
            (DomainPart::Table, true) => "테이블",
        };
        let how = match (c.kind, korean) {
            (DomainChangeKind::Added, false) => "New",
            (DomainChangeKind::Added, true) => "새",
            (DomainChangeKind::Removed, false) => "Removed",
            (DomainChangeKind::Removed, true) => "사라진",
            (DomainChangeKind::Changed, false) => "Changed",
            (DomainChangeKind::Changed, true) => "바뀐",
        };
        if c.part == DomainPart::Domain {
            out.push_str(&format!("- {how} {what}: {}\n", c.label));
        } else {
            out.push_str(&format!("- {how} {what}: `{}` ({})\n", c.label, c.domain_name));
        }
    }
    let rest = u.changes.len().saturating_sub(LISTED) as u32 + u.more;
    if rest > 0 {
        out.push_str(&format!("- +{rest}\n"));
    }
    out.push('\n');
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DomainMark {
    New,
    /// Locked by a person, and its folders hold no endpoints or tables anymore.
    Empty,
}

/// A commit that changed a domain's files.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainWork {
    pub commit: String,
    pub title: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub author: String,
    /// The pull request the subject names, such as `(#3045)`.
    pub pr: Option<u32>,
    pub feature: Option<crate::ids::FeatureId>,
    /// Files of this domain the commit changed.
    pub files: u32,
}

/// `Add bulk sends (#3045)` or `Merge pull request #3045 from …` → 3045.
pub fn pr_in_subject(subject: &str) -> Option<u32> {
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().ok();
    if let Some(rest) = subject.strip_prefix("Merge pull request #") {
        return digits(rest);
    }
    let at = subject.rfind("(#")?;
    let rest = &subject[at + 2..];
    rest.find(')').filter(|end| rest[..*end].chars().all(|c| c.is_ascii_digit())).and_then(|_| digits(rest))
}

/// A subject without the pull request it ends in: `Add bulk sends (#3045)` → `Add bulk sends`.
fn bare_subject(title: &str) -> &str {
    let title = title.trim();
    match title.rfind("(#") {
        Some(at) if title.ends_with(')') && title[at + 2..title.len() - 1].chars().all(|c| c.is_ascii_digit()) && at + 3 < title.len() => title[..at].trim_end(),
        _ => title,
    }
}

/// How many rows `fold_work` makes of these titles: the one count of a domain's work, for its card, its page and the list.
pub fn work_rows<'a>(titles: impl Iterator<Item = &'a str>) -> u32 {
    titles.map(bare_subject).collect::<BTreeSet<_>>().len() as u32
}

/// One row per change: a squashed commit and the branch commit it came from are the same work, and the pull request is said once.
pub fn fold_work(work: Vec<DomainWork>) -> Vec<DomainWork> {
    let mut out: Vec<DomainWork> = Vec::new();
    for mut w in work {
        let bare = bare_subject(&w.title).to_string();
        if w.pr.is_some() {
            w.title = bare.clone();
        }
        match out.iter_mut().find(|o| bare_subject(&o.title) == bare) {
            Some(same) => {
                same.pr = same.pr.or(w.pr);
                same.feature = same.feature.take().or(w.feature);
                same.files = same.files.max(w.files);
                same.title = bare;
            }
            None => out.push(w),
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainCard {
    pub id: String,
    pub name: String,
    pub area: String,
    pub dirs: Vec<String>,
    pub locked: bool,
    pub endpoints: u32,
    pub tables: u32,
    pub jobs: u32,
    pub files: u32,
    pub tests: u32,
    pub docs: u32,
    pub docs_stale: u32,
    /// Endpoints and tables the domain's docs mention, out of `coverable`.
    pub covered: u32,
    pub coverable: u32,
    /// Commits in the last 30 days that changed its files.
    pub commits: u32,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub changed_ms: Option<i64>,
    pub mark: Option<DomainMark>,
    /// Endpoints and tables added by updates not closed yet.
    pub fresh: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainAreaView {
    pub name: String,
    pub domains: Vec<DomainCard>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainsView {
    pub kind: RepoKind,
    /// The code has endpoints or tables.
    pub exists: bool,
    /// `threadline/domains.json` is written.
    pub saved: bool,
    /// The code is being read now; what is shown comes from the last reading, if any.
    pub scanning: bool,
    pub frameworks: Vec<String>,
    pub areas: Vec<DomainAreaView>,
    pub endpoints: u32,
    pub tables: u32,
    pub jobs: u32,
    pub specs: Vec<String>,
    pub truncated: bool,
    /// Updates not closed yet, newest first.
    pub updates: Vec<DomainUpdate>,
    pub follows: bool,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub scanned_ms: Option<i64>,
    pub took_ms: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainDoc {
    pub path: String,
    pub title: String,
    pub kind: crate::doc_index::DocKind,
    pub stale: bool,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub changed_ms: Option<i64>,
    /// Endpoints and tables of the domain the doc mentions.
    pub mentions: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MethodCount {
    pub method: String,
    pub count: u32,
}

/// One page of a domain's endpoints.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EndpointPage {
    pub items: Vec<Endpoint>,
    pub offset: u32,
    /// How many match the search and method filter.
    pub matching: u32,
    pub total: u32,
    pub methods: Vec<MethodCount>,
    /// Keys (`GET /x`) added by updates not closed yet.
    pub fresh: Vec<String>,
}

/// A thread of work collected outside Threadline that changed a domain's folders.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainThread {
    pub id: String,
    pub title: String,
    pub prs: u32,
    pub commits: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainPage {
    pub card: DomainCard,
    pub endpoints: EndpointPage,
    pub tables: Vec<Table>,
    /// Tables of other domains this one's code names.
    pub uses: Vec<TableUse>,
    /// Domains whose code names this one's tables.
    pub used_by: Vec<TableUse>,
    pub jobs: Vec<Job>,
    pub calls: Vec<ExternalCall>,
    pub docs: Vec<DomainDoc>,
    /// Rule files about this domain: their scope covers its folders, or they name a path in it or its area. Most specific first.
    pub rules: Vec<crate::rules::RuleHere>,
    /// Rule files that apply everywhere, which the page counts but doesn't list.
    pub rules_everywhere: u32,
    pub work: Vec<DomainWork>,
    /// How many rows of work there are in all; `work` holds the newest.
    pub work_total: u32,
    pub threads: Vec<DomainThread>,
    pub tests: Vec<String>,
    pub tests_total: u32,
}

/// Something in a connected repository that calls an endpoint.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EndpointCaller {
    pub repo: String,
    #[serde(default)]
    pub repo_path: String,
    /// The screen or module that calls it.
    pub name: String,
    /// The screen's id on that repository's map, when a screen reaches the call.
    #[serde(default)]
    pub screen: Option<String>,
    pub file: String,
    pub line: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EndpointDetail {
    pub endpoint: Endpoint,
    pub domain: String,
    pub domain_name: String,
    /// Request and response models, with the file that defines each when it was found.
    pub models: Vec<ModelRef>,
    /// Docs that mention the path.
    pub docs: Vec<DomainDoc>,
    pub callers: Vec<EndpointCaller>,
    /// Other endpoints the same handler file serves.
    pub siblings: u32,
}

/// A stretch of a source file around a line, for reading a handler where it is listed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SourceExcerpt {
    pub path: String,
    /// The line number of the first line in `lines`.
    pub start: u32,
    pub lines: Vec<String>,
    /// How many lines the file has.
    pub total: u32,
}

/// The lines around `line`: a few before it and a screenful after.
pub fn excerpt(path: &str, text: &str, line: u32) -> SourceExcerpt {
    const BEFORE: u32 = 4;
    const SHOWN: usize = 60;
    let all: Vec<&str> = text.lines().collect();
    let start = line.saturating_sub(BEFORE).max(1).min(all.len().max(1) as u32);
    let lines = all.iter().skip(start as usize - 1).take(SHOWN).map(|l| l.chars().take(400).collect()).collect();
    SourceExcerpt { path: path.to_string(), start, lines, total: all.len() as u32 }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelRef {
    pub name: String,
    /// `request` or `response`.
    pub role: String,
    pub file: Option<String>,
    pub line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DomainHitKind {
    Domain,
    Endpoint,
    Table,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DomainHit {
    pub kind: DomainHitKind,
    pub domain: String,
    pub domain_name: String,
    /// The domain's name, `GET /orders/{id}` or a table's name.
    pub label: String,
    pub method: Option<String>,
    pub path: Option<String>,
    pub file: Option<String>,
    pub line: u32,
}

/// Which domain a path belongs to, by the longest folder above it.
pub struct Owners(HashMap<String, String>);

impl Owners {
    pub fn of(map: &DomainMap) -> Self {
        Owners(map.domains().flat_map(|(_, d)| d.dirs.iter().map(move |dir| (dir.trim_end_matches('/').to_string(), d.id.clone()))).collect())
    }

    pub fn owner(&self, path: &str) -> Option<&str> {
        owner_of(path, &self.0).map(String::as_str)
    }
}

/// Whether a changed file can change what the drafters find: source, a build file or an API description.
pub fn is_source(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    !path.starts_with("threadline/") && (["py", "js", "ts", "mjs", "cjs", "java", "kt", "rb", "go", "prisma", "json", "yaml", "yml", "toml", "xml", "gradle", "kts", "mod", "properties", "cfg"].contains(&ext) || name.starts_with("requirements") || ["Gemfile", "Pipfile"].contains(&name))
}

/// The model inside wrappers: `list[UserOut]`, `Page<UserDto>` and `Envelope[UserOut]` → `UserOut`.
pub fn model_name(written: &str) -> &str {
    written.split(['[', ']', '<', '>', ',', ' ', '|', '?']).rfind(|part| part.chars().next().is_some_and(char::is_uppercase) && part.chars().any(char::is_lowercase)).unwrap_or(written)
}

/// One page of endpoints, filtered by text in the path or handler and by method.
pub fn page(endpoints: &[Endpoint], query: &str, method: Option<&str>, offset: usize, limit: usize, fresh: Vec<String>) -> EndpointPage {
    let q = query.trim().to_lowercase();
    let mut counts: BTreeMap<(u8, String), u32> = BTreeMap::new();
    for e in endpoints {
        *counts.entry((method_rank(&e.method), e.method.clone())).or_default() += 1;
    }
    let hits: Vec<&Endpoint> = endpoints
        .iter()
        .filter(|e| method.is_none_or(|m| e.method.eq_ignore_ascii_case(m)))
        .filter(|e| q.is_empty() || e.path.to_lowercase().contains(&q) || e.handler.to_lowercase().contains(&q) || e.file.to_lowercase().contains(&q))
        .collect();
    EndpointPage {
        matching: hits.len() as u32,
        items: hits.into_iter().skip(offset).take(limit.clamp(1, 500)).cloned().collect(),
        offset: offset as u32,
        total: endpoints.len() as u32,
        methods: counts.into_iter().map(|((_, method), count)| MethodCount { method, count }).collect(),
        fresh,
    }
}

/// Domains by name, endpoints by path and tables by name. `GET /orders` narrows endpoints to a method.
pub fn search(found: &Assembled, query: &str, limit: usize) -> Vec<DomainHit> {
    let raw = query.trim();
    if raw.is_empty() {
        return Vec::new();
    }
    let (method, text) = match raw.split_once(' ') {
        Some((m, rest)) if ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "WS", "ANY"].contains(&m.to_ascii_uppercase().as_str()) => (Some(m.to_ascii_uppercase()), rest.trim()),
        _ => (None, raw),
    };
    let q = text.to_lowercase();
    let keyed = path_key(text);
    let name = |id: &str| found.map.find(id).map(|(_, d)| d.name.clone()).unwrap_or_else(|| readable(id));
    let mut out: Vec<(u8, DomainHit)> = Vec::new();
    if method.is_none() {
        for (_, d) in found.map.domains() {
            let n = d.name.to_lowercase();
            if n.contains(&q) || d.id.contains(&q) {
                out.push((if n == q || d.id == q { 0 } else { 2 }, DomainHit { kind: DomainHitKind::Domain, domain: d.id.clone(), domain_name: d.name.clone(), label: d.name.clone(), method: None, path: None, file: None, line: 0 }));
            }
        }
    }
    for d in &found.details {
        for e in &d.endpoints {
            if method.as_ref().is_some_and(|m| *m != e.method) {
                continue;
            }
            let path = e.path.to_lowercase();
            let exact = text.starts_with('/') && path_key(&e.path) == keyed;
            if exact || path.contains(&q) || (!q.contains('/') && e.handler.to_lowercase().contains(&q)) {
                let rank = if exact { 1 } else if path.starts_with(&q) { 3 } else { 4 };
                out.push((rank, DomainHit { kind: DomainHitKind::Endpoint, domain: d.id.clone(), domain_name: name(&d.id), label: e.key(), method: Some(e.method.clone()), path: Some(e.path.clone()), file: Some(e.file.clone()), line: e.line }));
            }
        }
        if method.is_none() {
            for t in &d.tables {
                if t.name.to_lowercase().contains(&q) || t.entity.to_lowercase().contains(&q) {
                    let rank = if t.name.to_lowercase() == q { 1 } else { 5 };
                    out.push((rank, DomainHit { kind: DomainHitKind::Table, domain: d.id.clone(), domain_name: name(&d.id), label: t.name.clone(), method: None, path: None, file: Some(t.file.clone()), line: t.line }));
                }
            }
        }
    }
    out.sort_by(|a, b| (a.0, a.1.label.len(), &a.1.label).cmp(&(b.0, b.1.label.len(), &b.1.label)));
    out.into_iter().take(limit).map(|(_, h)| h).collect()
}

/// An edit a person or an accepted clean-up makes to the saved map. Everything it touches is locked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DomainEdit {
    Rename { domain: String, name: String },
    /// To an area by name; a new name makes a new area.
    Move { domain: String, area: String },
    Merge { from: String, into: String },
    /// `dirs` leave `domain` for a new domain called `name`.
    Split { domain: String, name: String, dirs: Vec<String> },
    RenameArea { area: String, name: String },
    /// Hands a domain back to drafting.
    Unlock { domain: String },
}

fn take(map: &mut DomainMap, id: &str) -> Option<(String, Domain)> {
    for a in map.areas.iter_mut() {
        if let Some(i) = a.domains.iter().position(|d| d.id == id) {
            return Some((a.name.clone(), a.domains.remove(i)));
        }
    }
    None
}

fn put(map: &mut DomainMap, area: &str, domain: Domain) {
    match map.areas.iter_mut().find(|a| a.name == area) {
        Some(a) => a.domains.push(domain),
        None => map.areas.push(DomainArea { name: area.to_string(), domains: vec![domain] }),
    }
}

fn area_named<'a>(map: &'a DomainMap, name: &str) -> Option<&'a DomainArea> {
    map.areas.iter().find(|a| a.name == name).or_else(|| map.areas.iter().find(|a| a.name.eq_ignore_ascii_case(name.trim())))
}

/// What an edit looks like on the map as it is now (subject, before, after, also), or None when it can't apply:
/// something it names is gone, or it is already so. `by_hand` lets a person change what is locked.
pub fn check_edit(edit: &DomainEdit, map: &DomainMap, by_hand: bool) -> Option<(String, String, String, Vec<String>)> {
    let named = |n: &str| !n.trim().is_empty();
    let free = |d: &Domain| by_hand || !d.locked;
    match edit {
        DomainEdit::Rename { domain, name } => {
            let (a, d) = map.find(domain)?;
            let taken = a.domains.iter().any(|x| x.id != d.id && x.name == *name);
            (free(d) && named(name) && *name != d.name && !taken).then(|| (d.name.clone(), d.name.clone(), name.trim().to_string(), Vec::new()))
        }
        DomainEdit::Move { domain, area } => {
            let (a, d) = map.find(domain)?;
            let to = area_named(map, area).map(|x| x.name.clone()).unwrap_or_else(|| area.trim().to_string());
            (free(d) && named(area) && a.name != to).then(|| (d.name.clone(), a.name.clone(), to, Vec::new()))
        }
        DomainEdit::Merge { from, into } => {
            let (_, f) = map.find(from)?;
            let (_, i) = map.find(into)?;
            (f.id != i.id && free(f) && free(i)).then(|| (f.name.clone(), f.name.clone(), i.name.clone(), f.dirs.clone()))
        }
        DomainEdit::Split { domain, name, dirs } => {
            let (_, d) = map.find(domain)?;
            let id = slug(name);
            let inside = !dirs.is_empty() && dirs.iter().all(|x| d.touches(x)) && !dirs.iter().all(|x| d.dirs.iter().any(|own| own == x)) || (dirs.len() < d.dirs.len() && !dirs.is_empty() && dirs.iter().all(|x| d.dirs.contains(x)));
            (free(d) && named(name) && !id.is_empty() && map.find(&id).is_none() && inside).then(|| (d.name.clone(), d.name.clone(), name.trim().to_string(), dirs.clone()))
        }
        DomainEdit::RenameArea { area, name } => {
            let a = area_named(map, area)?;
            let taken = map.areas.iter().any(|x| x.name.eq_ignore_ascii_case(name.trim()) && x.name != a.name);
            (named(name) && name.trim() != a.name && !taken && (by_hand || a.domains.iter().all(|d| !d.locked))).then(|| (a.name.clone(), a.name.clone(), name.trim().to_string(), Vec::new()))
        }
        DomainEdit::Unlock { domain } => {
            let (_, d) = map.find(domain)?;
            (by_hand && d.locked).then(|| (d.name.clone(), String::new(), String::new(), Vec::new()))
        }
    }
}

/// Applies an edit and locks what it touched, so drafting again keeps it. False when it doesn't apply to this map.
pub fn apply_edit(map: &mut DomainMap, edit: &DomainEdit, by_hand: bool) -> bool {
    if check_edit(edit, map, by_hand).is_none() {
        return false;
    }
    match edit {
        DomainEdit::Rename { domain, name } => {
            if let Some(d) = map.areas.iter_mut().flat_map(|a| a.domains.iter_mut()).find(|d| d.id == *domain) {
                d.name = name.trim().to_string();
                d.locked = true;
            }
        }
        DomainEdit::Move { domain, area } => {
            let to = area_named(map, area).map(|x| x.name.clone()).unwrap_or_else(|| area.trim().to_string());
            if let Some((_, mut d)) = take(map, domain) {
                d.locked = true;
                put(map, &to, d);
            }
        }
        DomainEdit::Merge { from, into } => {
            if let Some((_, f)) = take(map, from)
                && let Some(i) = map.areas.iter_mut().flat_map(|a| a.domains.iter_mut()).find(|d| d.id == *into)
            {
                for dir in f.dirs {
                    if !i.dirs.contains(&dir) {
                        i.dirs.push(dir);
                    }
                }
                i.locked = true;
            }
        }
        DomainEdit::Split { domain, name, dirs } => {
            let Some(area) = map.find(domain).map(|(a, _)| a.name.clone()) else { return false };
            if let Some(d) = map.areas.iter_mut().flat_map(|a| a.domains.iter_mut()).find(|d| d.id == *domain) {
                d.dirs.retain(|x| !dirs.contains(x));
                d.locked = true;
            }
            put(map, &area, Domain { id: slug(name), name: name.trim().to_string(), dirs: dirs.clone(), locked: true });
        }
        DomainEdit::RenameArea { area, name } => {
            let from = area_named(map, area).map(|a| a.name.clone()).unwrap_or_default();
            if let Some(a) = map.areas.iter_mut().find(|a| a.name == from) {
                a.name = name.trim().to_string();
                a.domains.iter_mut().for_each(|d| d.locked = true);
            }
        }
        DomainEdit::Unlock { domain } => {
            if let Some(d) = map.areas.iter_mut().flat_map(|a| a.domains.iter_mut()).find(|d| d.id == *domain) {
                d.locked = false;
            }
        }
    }
    map.areas.retain(|a| !a.domains.is_empty());
    true
}

/// Path-like words and identifiers a doc's text holds, for telling which endpoints and tables it mentions.
pub fn doc_words(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut BTreeSet<String>| {
        let w = word.trim_matches(|c: char| ".,;:()'\"`".contains(c));
        if w.len() >= 3 {
            if w.contains('/') {
                let path = w.find('/').map(|i| &w[i..]).unwrap_or(w);
                out.insert(path_key(path.split('?').next().unwrap_or(path)));
            } else {
                out.insert(w.to_lowercase());
            }
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() || "/_-{}:<>.$[]".contains(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// How many of a domain's endpoints and tables the words of its docs mention.
pub fn mentioned(detail: &DomainDetail, words: &BTreeSet<String>) -> u32 {
    let endpoints = detail.endpoints.iter().filter(|e| words.contains(&path_key(&e.path))).count();
    let tables = detail.tables.iter().filter(|t| words.contains(&t.name.to_lowercase()) || words.contains(&t.entity.to_lowercase())).count();
    (endpoints + tables) as u32
}

/// Whether a doc belongs to a domain: it sits in the domain's folders or under a folder with its name, it is named
/// after it, or it points at the domain's files.
pub fn doc_belongs(domain: &Domain, path: &str, refs: &[String]) -> bool {
    if domain.touches(path) || refs.iter().any(|r| domain.touches(r)) {
        return true;
    }
    let want = canon(&domain.id);
    let mut segs: Vec<&str> = path.split('/').collect();
    let file = segs.pop().unwrap_or_default();
    let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
    segs.iter().any(|s| canon(&slug(s)) == want) || canon(&slug(stem)) == want
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(method: &str, path: &str, file: &str) -> Endpoint {
        Endpoint { method: method.into(), path: path.into(), file: file.into(), line: 1, handler: "h".into(), ..Endpoint::default() }
    }

    fn table(name: &str, entity: &str, file: &str) -> Table {
        Table { name: name.into(), entity: entity.into(), file: file.into(), line: 1, ..Table::default() }
    }

    fn ids(a: &Assembled) -> Vec<(String, String, Vec<String>)> {
        a.map.areas.iter().flat_map(|area| area.domains.iter().map(move |d| (area.name.clone(), d.id.clone(), d.dirs.clone()))).collect()
    }

    #[test]
    fn a_domain_is_found_by_its_folder_name_and_near_misses_are_suggested() {
        let d = |id: &str, dir: &str| Domain { id: id.into(), name: id.replace('-', " "), dirs: vec![dir.into()], locked: false };
        let map = DomainMap { areas: vec![DomainArea { name: "Core".into(), domains: vec![d("order-items", "app/order_items"), d("billing", "app/billing"), d("order-refunds", "app/order_refunds")] }] };
        for asked in ["order-items", "order_items", "Order Items", "ORDER_ITEMS", "app/order_items"] {
            assert_eq!(map.resolve(asked).map(|(_, d)| d.id.as_str()), Some("order-items"), "{asked}");
        }
        assert!(map.resolve("orders").is_none());
        assert_eq!(map.closest("order", 3), vec!["order-items", "order-refunds"]);
        assert_eq!(map.closest("biling", 3), vec!["billing"]);
        assert!(map.closest("zzz", 3).is_empty());
    }

    #[test]
    fn touched_domains_count_changed_files_and_their_endpoints() {
        let endpoint = |path: &str, file: &str| Endpoint { method: "GET".into(), path: path.into(), file: file.into(), line: 1, ..Endpoint::default() };
        let domain = |id: &str, name: &str, dir: &str| Domain { id: id.into(), name: name.into(), dirs: vec![dir.into()], locked: false };
        let found = Assembled {
            map: DomainMap { areas: vec![DomainArea { name: "Sales".into(), domains: vec![domain("orders", "Orders", "app/orders"), domain("customers", "Customers", "app/customers")] }] },
            details: vec![
                DomainDetail { id: "orders".into(), endpoints: vec![endpoint("/orders", "app/orders/router.py"), endpoint("/orders/{id}", "app/orders/router.py"), endpoint("/orders/export", "app/orders/export.py")], ..DomainDetail::default() },
                DomainDetail { id: "customers".into(), endpoints: vec![endpoint("/customers", "app/customers/router.py")], ..DomainDetail::default() },
            ],
        };
        let changed = ["app/orders/router.py", "app/orders/service.py", "app/customers/models.py", "README.md"].map(String::from);
        assert_eq!(
            touched(&found, &changed),
            vec![TouchedDomain { id: "orders".into(), name: "Orders".into(), files: 2, endpoints: 2 }, TouchedDomain { id: "customers".into(), name: "Customers".into(), files: 1, endpoints: 0 }]
        );
        assert!(touched(&found, &["docs/a.md".to_string()]).is_empty());
    }

    #[test]
    fn names_and_keys_read_well() {
        assert_eq!(slug("OrderItem"), "order-item");
        assert_eq!(slug("order_management"), "order-management");
        assert_eq!(slug("HTTPServer v2"), "httpserver-v2");
        assert_eq!(readable("ai-usage"), "AI usage");
        assert_eq!(readable("order-management"), "Order management");
        assert_eq!(stem_key("users.controller.ts"), Some("users".into()));
        assert_eq!(stem_key("OrderRestController.java"), Some("order".into()));
        assert_eq!(stem_key("orders_controller.rb"), Some("orders".into()));
        assert_eq!(stem_key("main.py"), None);
        assert_eq!(stem_key("__init__.py"), None);
        assert_eq!(path_key("/Users/:id/"), "/users/{}");
        assert_eq!(path_key("/users/<int:pk>"), path_key("/users/{user_id}"));
        assert_eq!(pr_in_subject("Add bulk sends (#3045)"), Some(3045));
        assert_eq!(pr_in_subject("Merge pull request #12 from a/b"), Some(12));
        assert_eq!(pr_in_subject("fix (#x)"), None);
        assert_eq!(model_name("Envelope[list[UserOut]]"), "UserOut");
        assert_eq!(model_name("Promise<UserDto[]>"), "UserDto");
        let cut = excerpt("a.py", "1\n2\n3\n4\n5\n6\n7", 6);
        assert_eq!((cut.start, cut.lines.first().map(String::as_str), cut.total), (2, Some("2"), 7));
        assert_eq!(excerpt("a.py", "", 9).start, 1);
        assert!(is_source("app/orders/api.py") && is_source("requirements.txt") && !is_source("threadline/domains.json") && !is_source("docs/orders.md"));
    }

    #[test]
    fn a_file_is_placed_by_its_folders_then_by_its_name() {
        let key = |p: &str| place(p, "").key;
        assert_eq!(key("api/billing/invoices/admin.py"), Some("billing".into()));
        assert_eq!(key("app/billing/entity/invoice.py"), Some("billing".into()));
        assert_eq!(key("src/modules/users/controllers/users.controller.ts"), Some("users".into()));
        assert_eq!(key("internal/handler/user.go"), Some("user".into()));
        assert_eq!(key("app/controllers/api/v1/orders_controller.rb"), Some("orders".into()));
        assert_eq!(key("cmd/api/main.go"), None);
        assert_eq!(key("api/internal/seed.py"), Some("internal".into()));
        assert_eq!(key("services/billing/internal/invoice/handler.go"), Some("invoice".into()));
        assert_eq!(key("polls/views.py"), Some("polls".into()));
        let service = place("billing/src/invoices/invoices.controller.ts", "");
        assert_eq!((service.key.as_deref(), service.area.as_deref(), service.root.as_str()), (Some("invoices"), Some("billing"), "billing/src/invoices"));
        assert_eq!(place("app/users/api/routes.py", "").key.as_deref(), Some("users"));
        let java = ["src/main/java/com/acme/shop/order/web/OrderController.java", "src/main/java/com/acme/shop/customer/CustomerController.java"];
        let base = common_base(&java);
        assert_eq!(base, "src/main/java/com/acme/shop");
        assert_eq!(place(java[0], &base).key.as_deref(), Some("order"));
        assert_eq!(common_base(&["app/users/routes.py", "app/users/models.py"]), "", "one domain's folder isn't a prefix to drop");
        assert_eq!(common_base(&["mysite/polls/views.py", "mysite/blog/views.py"]), "mysite");
    }

    #[test]
    fn groups_endpoints_tables_jobs_and_calls_into_domains() {
        let scan = DomainScan {
            endpoints: vec![
                ep("GET", "/staff/stock/items", "api/stock/staff.py"),
                ep("POST", "/admin/billing/invoices", "api/billing/invoices/admin.py"),
                ep("GET", "/admin/billing/invoices/{id}", "api/billing/invoices/admin.py"),
                ep("GET", "/health", "main.py"),
            ],
            tables: vec![table("invoice", "InvoiceEntity", "app/billing/entity/invoice.py"), table("stock_item", "StockItemEntity", "app/stock/entity/item.py")],
            jobs: vec![Job { name: "billing_reminder_poll".into(), kind: JobKind::Task, schedule: None, file: "worker/tasks/billing_reminder_poll.py".into(), line: 3 }, Job { name: "cleanup".into(), kind: JobKind::Cron, schedule: Some("0 3 * * *".into()), file: "worker/tasks/cleanup.py".into(), line: 9 }],
            calls: vec![ExternalCall { kind: CallKind::Http, via: "httpx".into(), target: Some("api.pay.example".into()), file: "app/billing/adapter/pay.py".into(), line: 4 }, ExternalCall { kind: CallKind::Http, via: "httpx".into(), target: None, file: "core/http.py".into(), line: 1 }],
            folders: [("api/billing/invoices", 2), ("app/billing/entity", 5), ("app/stock/entity", 1), ("core", 9)].into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            tests: vec!["tests/app/billing/service/send_test.py".into(), "tests/test_stock.py".into(), "tests/test_misc.py".into()],
            refs: [("app/stock/service".to_string(), vec!["InvoiceEntity".to_string(), "StockItemEntity".to_string()])].into_iter().collect(),
            ..DomainScan::default()
        };
        let got = assemble(None, &scan);
        let d = |id: &str| got.detail(id).unwrap_or_else(|| panic!("{id} in {:?}", ids(&got)));
        assert_eq!(got.map.find("billing").expect("billing").1.dirs, vec!["api/billing", "app/billing"]);
        assert_eq!((d("billing").endpoints.len(), d("billing").tables.len(), d("billing").jobs.len(), d("billing").calls.len(), d("billing").files), (2, 1, 1, 1, 7));
        assert_eq!(d("billing").tests, vec!["tests/app/billing/service/send_test.py"]);
        assert_eq!(d("stock").tests, vec!["tests/test_stock.py"]);
        assert_eq!(d("stock").uses, vec![TableUse { table: "invoice".into(), entity: "InvoiceEntity".into(), domain: "billing".into() }]);
        assert_eq!(d("health").endpoints[0].path, "/health", "a route in main.py goes by its path");
        assert_eq!(d("worker").jobs[0].name, "cleanup", "a job no domain is named in stays with its folder");
        assert!(got.detail("core").is_none(), "calls alone don't make a domain");
    }

    #[test]
    fn singular_and_plural_keys_are_one_domain_and_loose_tables_join_by_name() {
        let scan = DomainScan {
            endpoints: vec![ep("GET", "/orders", "app/routers/orders.py"), ep("GET", "/users", "app/routers/users.py")],
            tables: vec![table("order", "Order", "app/models/order.py"), table("order_item", "OrderItem", "app/models/order_item.py"), table("audit_log", "AuditLog", "app/models/audit_log.py"), table("user", "User", "app/models.py")],
            ..DomainScan::default()
        };
        let got = assemble(None, &scan);
        let rows: Vec<(String, usize, usize)> = got.details.iter().map(|d| (d.id.clone(), d.endpoints.len(), d.tables.len())).collect();
        assert_eq!(rows, vec![("models".to_string(), 0, 1), ("orders".to_string(), 1, 2), ("users".to_string(), 1, 1)]);
        assert_eq!(got.map.find("orders").expect("orders").1.dirs, vec!["app/models/order.py", "app/models/order_item.py", "app/routers/orders.py"]);
    }

    #[test]
    fn tags_then_paths_name_what_folders_cant() {
        let mut tagged = ep("GET", "/api/v1/whatever", "server.js");
        tagged.tags = vec!["Billing".into()];
        let scan = DomainScan { endpoints: vec![tagged, ep("GET", "/api/v1/users/:id", "server.js"), ep("GET", "/", "server.js")], ..DomainScan::default() };
        let got = assemble(None, &scan);
        assert_eq!(got.details.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), vec!["billing", "general", "users"]);
        assert_eq!(got.map.areas.len(), 1, "a handful of domains is one area");
    }

    #[test]
    fn areas_come_from_services_shared_words_and_known_groups() {
        let keys = |list: &[&str]| -> Vec<(String, Option<String>)> { list.iter().map(|k| (k.to_string(), None)).collect() };
        let got = auto_areas(&keys(&["order-management", "order-notes", "customer", "customer-report", "notification", "chat", "auth", "refund", "kiosk", "health"]), &HashMap::new());
        let area = |k: &str| got.get(k).cloned().unwrap_or_default();
        assert_eq!((area("order-notes"), area("customer")), ("Billing and sales".to_string(), "Billing and sales".to_string()), "a family of two joins the well-known group it fits");
        let many = auto_areas(&keys(&["order-list", "order-notes", "order-returns", "order-labels", "kiosk-menu", "kiosk-screen", "chat", "mail", "auth", "login", "health", "tips"]), &HashMap::new());
        assert_eq!(many["order-labels"], "Order", "four domains with one first word are an area of their own");
        assert_eq!(many["kiosk-menu"], "Kiosk", "a family no well-known group fits keeps its word");
        assert_eq!((area("chat"), area("notification")), ("Messaging".to_string(), "Messaging".to_string()));
        assert_eq!(area("auth"), "Other", "an area of one domain joins Other");
        assert_eq!(area("refund"), "Billing and sales");
        assert_eq!(area("kiosk"), "Other");
        let services: Vec<(String, Option<String>)> = vec![("invoices".into(), Some("billing".into())), ("refunds".into(), Some("billing".into())), ("profile".into(), Some("users".into()))];
        let got = auto_areas(&services, &HashMap::new());
        assert_eq!((got["invoices"].as_str(), got["profile"].as_str()), ("Billing", "Users"));
    }

    #[test]
    fn leftover_domains_join_a_word_family_a_known_group_or_the_area_they_read() {
        let keys: Vec<(String, Option<String>)> = ["order-list", "order-notes", "counsel-plan", "counseling-strategy", "staff", "hrm", "grade", "roadmap", "cross-db", "legacy-dataset", "kiosk", "locker", "tips"].iter().map(|k| (k.to_string(), None)).collect();
        let uses: BTreeMap<String, BTreeSet<(String, String, String)>> = [
            ("kiosk", vec![("orders", "Order", "order-list"), ("order_notes", "OrderNote", "order-notes"), ("staff", "Staff", "staff")]),
            ("locker", vec![("staff", "Staff", "staff")]),
            ("grade", vec![("staff", "Staff", "staff")]),
            ("roadmap", vec![("staff", "Staff", "staff")]),
            ("hrm", vec![("staff", "Staff", "staff")]),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.into_iter().map(|(t, e, o)| (t.to_string(), e.to_string(), o.to_string())).collect()))
        .collect();
        let got = auto_areas(&keys, &table_links(&uses));
        let area = |k: &str| got.get(k).cloned().unwrap_or_default();
        assert_eq!((area("counsel-plan"), area("counseling-strategy")), ("Support".to_string(), "Support".to_string()), "a longer form of the same word is the same family, and a small family joins the group its word fits");
        assert_eq!((area("staff"), area("hrm")), ("People".to_string(), "People".to_string()));
        assert_eq!((area("grade"), area("roadmap")), ("Learning".to_string(), "Learning".to_string()));
        assert_eq!((area("cross-db"), area("legacy-dataset")), ("Data".to_string(), "Data".to_string()));
        assert_eq!(area("kiosk"), "Billing and sales", "it reads the order tables nobody else reads");
        assert_eq!(area("locker"), "Other", "a table everyone reads pulls nobody");
        assert_eq!(area("tips"), "Other");
        assert_eq!(got.values().filter(|a| *a == "Other").count(), 2);
    }

    #[test]
    fn a_squashed_commit_and_its_branch_commit_are_one_row_of_work() {
        let w = |commit: &str, title: &str, pr: Option<u32>| DomainWork { commit: commit.into(), title: title.into(), pr, ..DomainWork::default() };
        let all = vec![w("aaa1111", "Add bulk export of orders (ABC-123) (#41)", Some(41)), w("bbb2222", "Add bulk export of orders (ABC-123)", None), w("ccc3333", "Fix the date column", None), w("ddd4444", "Fix the date column (#39)", Some(39))];
        assert_eq!(work_rows(all.iter().map(|w| w.title.as_str())), 2, "the count is the number of rows the list makes");
        let got = fold_work(all);
        assert_eq!(got.iter().map(|x| (x.commit.as_str(), x.title.as_str(), x.pr)).collect::<Vec<_>>(), vec![("aaa1111", "Add bulk export of orders (ABC-123)", Some(41)), ("ccc3333", "Fix the date column", Some(39))]);
    }

    fn two() -> DomainScan {
        DomainScan {
            endpoints: vec![ep("GET", "/orders", "api/orders/list.py"), ep("POST", "/orders/bulk", "api/orders/bulk/create.py"), ep("GET", "/carts", "api/carts/list.py")],
            tables: vec![table("orders", "Order", "app/orders/entity.py")],
            ..DomainScan::default()
        }
    }

    #[test]
    fn edits_lock_what_they_touch_and_drafting_again_keeps_them() {
        let scan = two();
        let mut map = assemble(None, &scan).map;
        assert!(apply_edit(&mut map, &DomainEdit::Rename { domain: "orders".into(), name: "Purchases".into() }, false));
        assert!(apply_edit(&mut map, &DomainEdit::Move { domain: "carts".into(), area: "Checkout".into() }, false));
        assert!(!apply_edit(&mut map, &DomainEdit::Rename { domain: "orders".into(), name: "Sales".into() }, false), "a clean-up never touches what a person locked");
        assert!(apply_edit(&mut map, &DomainEdit::Split { domain: "orders".into(), name: "Bulk orders".into(), dirs: vec!["api/orders/bulk".into()] }, true));
        assert!(!apply_edit(&mut map, &DomainEdit::Split { domain: "orders".into(), name: "Elsewhere".into(), dirs: vec!["api/carts".into()] }, true), "only its own folders can leave");
        let again = assemble(Some(&map), &scan);
        let rows: Vec<(String, String, String, bool, usize)> = again.map.areas.iter().flat_map(|a| a.domains.iter().map(|d| (a.name.clone(), d.id.clone(), d.name.clone(), d.locked, again.detail(&d.id).map_or(0, |x| x.endpoints.len())))).collect();
        assert_eq!(
            rows,
            vec![
                ("Checkout".into(), "carts".into(), "Carts".into(), true, 1),
                ("Domains".into(), "bulk-orders".into(), "Bulk orders".into(), true, 1),
                ("Domains".into(), "orders".into(), "Purchases".into(), true, 1),
            ]
        );
        let mut merged = again.map.clone();
        assert!(apply_edit(&mut merged, &DomainEdit::Merge { from: "bulk-orders".into(), into: "orders".into() }, true));
        let back = assemble(Some(&merged), &scan);
        assert_eq!(back.detail("orders").map(|d| (d.endpoints.len(), d.tables.len())), Some((2, 1)));
        assert!(back.detail("bulk-orders").is_none());
        let mut gone = scan.clone();
        gone.endpoints.retain(|e| !e.file.starts_with("api/carts"));
        assert!(assemble(Some(&map), &gone).map.find("carts").is_some(), "a locked domain stays when its code is gone");
        assert!(assemble(None, &gone).map.find("carts").is_none());
    }

    #[test]
    fn following_the_code_lists_what_came_went_and_changed() {
        let before = assemble(None, &two());
        let mut scan = two();
        scan.endpoints.remove(0);
        scan.endpoints.push(ep("DELETE", "/orders/{id}", "api/orders/delete.py"));
        scan.endpoints[0].response = Some("BulkResult".into());
        scan.endpoints.push(ep("GET", "/refunds", "api/refunds/list.py"));
        scan.tables.push(table("order_items", "OrderItem", "app/orders/entity.py"));
        let after = assemble(None, &scan);
        let cause = ChangeCause { commit: Some("abc1234".into()), feature: None, title: "Add refunds".into(), at_ms: 5 };
        let changes = diff(&before, &after, &[(cause, vec!["api/orders/delete.py".into()])]);
        let rows: Vec<(DomainChangeKind, DomainPart, &str, usize)> = changes.iter().map(|c| (c.kind, c.part, c.label.as_str(), c.causes.len())).collect();
        assert_eq!(
            rows,
            vec![
                (DomainChangeKind::Changed, DomainPart::Endpoint, "POST /orders/bulk", 0),
                (DomainChangeKind::Added, DomainPart::Endpoint, "DELETE /orders/{id}", 1),
                (DomainChangeKind::Removed, DomainPart::Endpoint, "GET /orders", 0),
                (DomainChangeKind::Added, DomainPart::Table, "order_items", 0),
                (DomainChangeKind::Added, DomainPart::Domain, "Refunds", 0),
            ]
        );
        let mut life = DomainLiving::default();
        assert!(life.record(1, vec![], vec![]).is_none());
        let update = life.record(86_400_000, vec![], changes).expect("recorded").clone();
        assert_eq!(life.fresh("orders"), vec!["DELETE /orders/{id}", "order_items"]);
        assert!(life.is_new("refunds") && !life.is_new("orders"));
        let text = changelog_entry(&update, false);
        assert!(text.starts_with("## 1970-01-02 · Domain map updated") && text.contains("- New endpoint: `DELETE /orders/{id}` (Orders)") && text.contains("- New domain: Refunds"), "{text}");
        life.updates[0].seen = true;
        assert!(life.fresh("orders").is_empty());
    }

    #[test]
    fn search_finds_domains_endpoints_by_path_and_tables() {
        let found = assemble(None, &two());
        let labels = |q: &str| search(&found, q, 10).into_iter().map(|h| (h.kind, h.label)).collect::<Vec<_>>();
        assert_eq!(labels("orders")[0], (DomainHitKind::Domain, "Orders".to_string()));
        assert_eq!(labels("/orders/bulk/"), vec![(DomainHitKind::Endpoint, "POST /orders/bulk".to_string())]);
        assert_eq!(labels("get /carts"), vec![(DomainHitKind::Endpoint, "GET /carts".to_string())]);
        assert!(labels("order").contains(&(DomainHitKind::Table, "orders".to_string())));
        assert!(labels("  ").is_empty());
        let p = page(&found.detail("orders").expect("orders").endpoints, "bulk", Some("post"), 0, 50, Vec::new());
        assert_eq!((p.matching, p.total, p.items[0].path.as_str()), (1, 2, "/orders/bulk"));
        assert_eq!(p.methods, vec![MethodCount { method: "GET".into(), count: 1 }, MethodCount { method: "POST".into(), count: 1 }]);
    }

    #[test]
    fn docs_belong_by_folder_name_or_reference_and_cover_what_they_mention() {
        let found = assemble(None, &two());
        let (_, orders) = found.map.find("orders").expect("orders");
        assert!(doc_belongs(orders, "docs/orders/usage.md", &[]));
        assert!(doc_belongs(orders, "docs/order.md", &[]));
        assert!(doc_belongs(orders, "docs/api.md", &["api/orders/list.py".into()]));
        assert!(!doc_belongs(orders, "docs/carts.md", &[]));
        let words = doc_words("Call `POST /orders/bulk` to queue them. Rows land in the `orders` table; see GET /orders/{order_id}.");
        assert_eq!(mentioned(found.detail("orders").expect("orders"), &words), 2);
    }
}
