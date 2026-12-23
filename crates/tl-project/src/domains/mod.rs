//! Reads a backend's code without running it: endpoints with their full paths, tables, jobs and outside calls.
//! `tl_core::domains::assemble` groups what this finds into domains.

mod django;
mod golang;
mod jvm;
mod nest;
pub(crate) mod node;
mod openapi;
mod pydata;
mod python;
mod rails;
pub(crate) mod text;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use tl_core::domains::{DomainScan, Endpoint, ExternalCall, Job, Table, MAX_CALLS, MAX_ENDPOINTS, MAX_JOBS, MAX_TABLES, MAX_TESTS};
use tl_core::ScanScope;

const SKIP: &[&str] = &[
    "node_modules", "target", "dist", "build", "out", "coverage", "vendor", "venv", "env", "__pycache__", "site-packages", "migrations", "versions", "threadline", "Pods", "tmp", "log", "logs", "static", "assets", "public", "bin", "obj", "storage", "generated", "__generated__",
];
const CODE: &[&str] = &["py", "js", "ts", "mjs", "cjs", "java", "kt", "rb", "go", "tsx", "jsx", "php", "cs", "rs"];
const DEPTH: usize = 14;
const MAX_FILES: usize = 80_000;
const MAX_FILE: u64 = 700_000;
const MAX_SPEC: u64 = 4_000_000;
const MAX_REFS: usize = 40;

/// The files the drafters read, by path from the repository root.
pub(crate) struct Sources {
    files: Vec<(String, String)>,
    index: HashMap<String, usize>,
    /// Python files as written, for the docstrings their code was read without.
    written: HashMap<String, String>,
}

impl Sources {
    fn new(files: Vec<(String, String)>, written: HashMap<String, String>) -> Self {
        let index = files.iter().enumerate().map(|(i, (rel, _))| (rel.clone(), i)).collect();
        Self { files, index, written }
    }

    /// A file with its comments and docstrings, at the same offsets.
    pub(crate) fn written(&self, rel: &str) -> Option<&str> {
        self.written.get(rel).map(String::as_str).or_else(|| self.get(rel))
    }

    /// Files with one of the extensions, in path order.
    pub(crate) fn of<'a>(&'a self, exts: &'a [&'a str]) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.files.iter().filter(move |(rel, _)| exts.contains(&ext(rel))).map(|(rel, text)| (rel.as_str(), text.as_str()))
    }

    pub(crate) fn get(&self, rel: &str) -> Option<&str> {
        self.index.get(rel).map(|i| self.files[*i].1.as_str())
    }

    pub(crate) fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.files.iter().filter(move |(rel, _)| file_name(rel) == name).map(|(rel, text)| (rel.as_str(), text.as_str()))
    }
}

#[derive(Default)]
pub(crate) struct Found {
    pub endpoints: Vec<Endpoint>,
    pub tables: Vec<Table>,
    pub jobs: Vec<Job>,
    pub calls: Vec<ExternalCall>,
    pub frameworks: BTreeSet<&'static str>,
    pub specs: Vec<String>,
}

impl Found {
    /// One outside call per file and client is enough to know the file reaches out.
    pub(crate) fn call(&mut self, call: ExternalCall) {
        if !self.calls.iter().rev().take(40).any(|c| c.file == call.file && c.via == call.via) {
            self.calls.push(call);
        }
    }
}

pub(crate) fn ext(path: &str) -> &str {
    let name = file_name(path);
    name.rsplit_once('.').map(|(_, e)| e).unwrap_or("")
}

pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub(crate) fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

pub(crate) fn is_test(path: &str) -> bool {
    let p = format!("/{path}");
    let name = file_name(path);
    let stem = name.split('.').next().unwrap_or(name);
    ["/tests/", "/test/", "/__tests__/", "/__mocks__/", "/spec/", "/specs/", "/e2e/", "/fixtures/", "/testdata/", "/src/test/", "/cypress/", "/playwright/", "/features/steps/"].iter().any(|m| p.contains(m))
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains(".e2e-spec.")
        || stem.starts_with("test_")
        || stem.ends_with("_test")
        || stem.ends_with("_spec")
        || stem == "conftest"
        || (["java", "kt", "cs"].contains(&ext(path)) && (stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("IT")))
}

/// A Python file named like a test is one only when it holds tests: `api/exam/test_taking.py` can be a router.
pub(crate) fn test_code(rel: &str, text: &str) -> bool {
    if !is_test(rel) {
        return false;
    }
    let in_folder = { let p = format!("/{rel}"); ["/tests/", "/test/", "/e2e/", "/fixtures/", "/features/steps/"].iter().any(|m| p.contains(m)) };
    ext(rel) != "py" || in_folder || ["import pytest", "from pytest", "@pytest.", "unittest"].iter().any(|m| text.contains(m))
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    if depth == 0 || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            if !name.starts_with('.') && !SKIP.contains(&name.as_str()) {
                walk(&entry.path(), depth - 1, out);
            }
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
}

fn mentions(repo: &Path, rels: &[&String], words: &[&str]) -> bool {
    rels.iter().any(|rel| fs::read_to_string(repo.join(rel)).is_ok_and(|t| words.iter().any(|w| t.to_lowercase().contains(w))))
}

fn is_spec_name(rel: &str) -> bool {
    let name = file_name(rel).to_ascii_lowercase();
    let e = ext(&name);
    ["json", "yaml", "yml"].contains(&e) && (name.starts_with("openapi") || name.starts_with("swagger") || name.contains(".openapi.") || name.starts_with("api-docs") || name.starts_with("apispec"))
}

/// What to read: only the languages whose build files name a backend framework, so a UI repository costs almost nothing.
fn wanted(repo: &Path, rels: &[String]) -> impl Fn(&str) -> bool {
    let named = |names: &[&str]| -> Vec<&String> { rels.iter().filter(|r| names.contains(&file_name(r))).collect() };
    let py_manifests: Vec<&String> = rels.iter().filter(|r| ["pyproject.toml", "Pipfile", "setup.py", "setup.cfg"].contains(&file_name(r)) || (file_name(r).starts_with("requirements") && r.ends_with(".txt"))).collect();
    let python = if py_manifests.is_empty() { true } else { mentions(repo, &py_manifests, &["fastapi", "starlette", "flask", "django", "sqlalchemy", "sqlmodel", "celery", "quart", "sanic"]) };
    let node_roots: Vec<String> = named(&["package.json"])
        .into_iter()
        .filter(|rel| fs::read_to_string(repo.join(rel)).is_ok_and(|t| ["\"express\"", "\"fastify\"", "\"koa\"", "\"@koa/router\"", "\"koa-router\"", "\"@nestjs/core\"", "\"typeorm\"", "\"@prisma/client\"", "\"prisma\""].iter().any(|w| t.contains(w))))
        .map(|rel| dir_of(rel).to_string())
        .collect();
    let all_node_roots: Vec<String> = named(&["package.json"]).into_iter().map(|rel| dir_of(rel).to_string()).collect();
    let jvm = mentions(repo, &named(&["pom.xml", "build.gradle", "build.gradle.kts"]), &["spring", "jakarta.ws.rs", "javax.ws.rs", "quarkus", "micronaut", "jpa", "hibernate"]);
    let rails: Vec<String> = rels.iter().filter(|r| r.ends_with("config/routes.rb")).map(|r| r.trim_end_matches("config/routes.rb").trim_end_matches('/').to_string()).collect();
    let go = rels.iter().any(|r| file_name(r) == "go.mod");
    let under = |file: &str, root: &str| root.is_empty() || file.starts_with(&format!("{root}/"));
    move |rel: &str| match ext(rel) {
        "py" => python,
        "js" | "ts" | "mjs" | "cjs" => {
            if rel.ends_with(".d.ts") || rel.contains(".min.") {
                return false;
            }
            let nearest = all_node_roots.iter().filter(|r| under(rel, r)).max_by_key(|r| r.len());
            nearest.is_some_and(|n| node_roots.contains(n))
        }
        "java" | "kt" => jvm,
        "rb" => rails.iter().any(|r| under(rel, r)),
        "go" => go,
        "prisma" => true,
        "properties" | "yml" | "yaml" | "json" => is_spec_name(rel) || (jvm && file_name(rel).starts_with("application")),
        _ => false,
    }
}

/// Folders whose files name an entity of the data model, so a domain knows whose tables it touches.
fn entity_refs(src: &Sources, tables: &[Table]) -> BTreeMap<String, Vec<String>> {
    let names: HashSet<&str> = tables.iter().map(|t| t.entity.as_str()).filter(|e| e.len() >= 3 && e.starts_with(|c: char| c.is_ascii_uppercase())).collect();
    let owners: HashSet<(&str, &str)> = tables.iter().map(|t| (t.file.as_str(), t.entity.as_str())).collect();
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    if names.is_empty() {
        return BTreeMap::new();
    }
    for (rel, text) in &src.files {
        if is_test(rel) || !CODE.contains(&ext(rel)) {
            continue;
        }
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                if b.is_ascii_uppercase()
                    && let Some(name) = names.get(&text[start..i])
                    && !owners.contains(&(rel.as_str(), *name))
                {
                    out.entry(dir_of(rel).to_string()).or_default().insert(name.to_string());
                }
            } else {
                i += 1;
            }
        }
    }
    out.into_iter().map(|(dir, set)| (dir, set.into_iter().take(MAX_REFS).collect())).collect()
}

pub fn scan(repo: &Path, scope: &ScanScope) -> DomainScan {
    let started = std::time::Instant::now();
    let root = scope.app.as_deref().map(|a| repo.join(a)).filter(|p| p.is_dir()).unwrap_or_else(|| repo.to_path_buf());
    let mut found_files = Vec::new();
    walk(&root, DEPTH, &mut found_files);
    let mut truncated = found_files.len() >= MAX_FILES;
    let rels: Vec<String> = found_files.iter().filter_map(|f| f.strip_prefix(repo).ok()).map(|r| r.to_string_lossy().replace('\\', "/")).filter(|r| !scope.ignores(r)).collect();
    let want = wanted(repo, &rels);
    let mut folders: BTreeMap<String, u32> = BTreeMap::new();
    let mut tests = Vec::new();
    let mut files = Vec::new();
    let mut written = HashMap::new();
    for rel in &rels {
        let code = CODE.contains(&ext(rel));
        if code && is_test(rel) {
            if tests.len() < MAX_TESTS {
                tests.push(rel.clone());
            }
        } else if code {
            *folders.entry(dir_of(rel).to_string()).or_default() += 1;
        }
        if !want(rel) {
            continue;
        }
        let path = repo.join(rel);
        let limit = if is_spec_name(rel) { MAX_SPEC } else { MAX_FILE };
        if fs::metadata(&path).is_ok_and(|m| m.len() <= limit)
            && let Ok(text) = fs::read_to_string(&path)
        {
            let code = match ext(rel) {
                "js" | "ts" | "mjs" | "cjs" | "java" | "kt" | "go" => text::without_comments(&text),
                "py" => {
                    let code = text::python_code(&text);
                    if code != text {
                        written.insert(rel.clone(), text);
                    }
                    code
                }
                _ => text,
            };
            files.push((rel.clone(), code));
        }
    }
    let src = Sources::new(files, written);
    let mut found = Found::default();
    python::draft(&src, &mut found);
    django::draft(&src, &mut found);
    pydata::draft(&src, &mut found);
    node::draft(&src, &mut found);
    nest::draft(&src, &mut found);
    jvm::draft(&src, &mut found);
    rails::draft(&src, &mut found);
    golang::draft(&src, &mut found);
    for e in &mut found.endpoints {
        e.path = text::plain_params(&e.path);
    }
    openapi::reconcile(&src, &mut found);
    // Half-written code names things `""`.
    found.tables.retain(|t| !t.name.trim().is_empty());
    found.jobs.retain(|j| !j.name.trim().is_empty());
    let cap = |len: usize, max: usize, truncated: &mut bool| {
        *truncated |= len > max;
        max
    };
    let n = cap(found.endpoints.len(), MAX_ENDPOINTS, &mut truncated);
    found.endpoints.truncate(n);
    let n = cap(found.tables.len(), MAX_TABLES, &mut truncated);
    found.tables.truncate(n);
    found.jobs.truncate(MAX_JOBS);
    found.calls.truncate(MAX_CALLS);
    let refs = entity_refs(&src, &found.tables);
    DomainScan {
        head: None,
        frameworks: found.frameworks.iter().map(|f| f.to_string()).collect(),
        endpoints: found.endpoints,
        tables: found.tables,
        jobs: found.jobs,
        calls: found.calls,
        folders,
        tests,
        refs,
        specs: found.specs,
        screens: 0,
        truncated,
        scanned_ms: 0,
        took_ms: started.elapsed().as_millis() as u32,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    pub(crate) fn scan(files: &[(&str, &str)]) -> DomainScan {
        let d = std::env::temp_dir().join(format!("tl-domains-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&d);
        for (f, text) in files {
            let p = d.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, text).expect("write");
        }
        let found = super::scan(&d, &ScanScope::default());
        let _ = fs::remove_dir_all(&d);
        found
    }

    #[test]
    fn a_ui_repository_is_left_unread_and_tests_are_listed_not_drafted() {
        let found = scan(&[
            ("package.json", r#"{"dependencies":{"react":"19","vite":"6"}}"#),
            ("src/App.tsx", "export function App() { router.get('/x', () => {}) }"),
            ("src/api.ts", "const app = express(); app.get('/nope', h)"),
            ("src/api.test.ts", "it('x', () => {})"),
        ]);
        assert!(found.endpoints.is_empty() && !found.is_backend(), "{:?}", found.endpoints);
        assert_eq!(found.tests, vec!["src/api.test.ts"]);
        assert_eq!(found.folders.get("src"), Some(&2));
        assert!(is_test("tests/app/users/test_api.py") && is_test("src/users/users.controller.spec.ts") && is_test("src/test/java/a/OrderTest.java") && is_test("internal/user/handler_test.go"));
        assert!(!is_test("app/attest/service.py") && !is_test("src/latest/index.ts"));
    }

    #[test]
    fn folders_that_name_an_entity_are_remembered() {
        let found = scan(&[
            ("requirements.txt", "fastapi\nsqlalchemy\n"),
            ("app/orders/entity.py", "class Order(Base):\n    __tablename__ = \"orders\"\n    id = Column(Integer, primary_key=True)\n"),
            ("app/billing/service.py", "from app.orders.entity import Order\n\ndef total(o: Order): ...\n"),
            ("app/users/service.py", "def order(): ...\n"),
        ]);
        assert_eq!(found.refs.get("app/billing"), Some(&vec!["Order".to_string()]));
        assert!(!found.refs.contains_key("app/orders") && !found.refs.contains_key("app/users"));
    }
}
