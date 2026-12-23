use super::routes::{app_root, is_test, rel};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const PER_SCREEN: usize = 12;

pub(crate) struct TestFile {
    pub path: String,
    pub names: Vec<String>,
    pub imports: BTreeSet<String>,
    pub text: String,
}

fn strip_ext(p: &str) -> &str {
    match p.rsplit_once('.') {
        Some((s, e)) if !s.ends_with('/') && !e.contains('/') => s,
        _ => p,
    }
}

fn normalize(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    out.join("/")
}

/// Files by path without extension, and folders by their index file, to resolve import specifiers.
pub(crate) struct Index {
    by_stem: HashMap<String, String>,
    packages: Vec<String>,
}

impl Index {
    pub fn new(files: &[String], packages: &[String]) -> Self {
        let mut by_stem = HashMap::new();
        for f in files {
            let s = strip_ext(f).to_string();
            if let Some(dir) = s.strip_suffix("/index") {
                by_stem.entry(dir.to_string()).or_insert_with(|| f.clone());
            }
            by_stem.insert(s, f.clone());
        }
        Index { by_stem, packages: packages.to_vec() }
    }

    /// The file a module path means from another file.
    pub fn resolve(&self, file: &str, spec: &str) -> Option<String> {
        let dir = file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let join = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { format!("{a}/{b}") };
        let candidates: Vec<String> = if spec.starts_with("./") || spec.starts_with("../") || spec == "." || spec == ".." {
            vec![normalize(&join(dir, spec))]
        } else {
            let rest = spec.strip_prefix("@/").or_else(|| spec.strip_prefix("~/"))?;
            let app = app_root(file, &self.packages);
            ["src", "app", ""].iter().map(|base| normalize(&join(&join(&app, base), rest))).collect()
        };
        candidates.iter().find_map(|c| self.by_stem.get(strip_ext(c)).or_else(|| self.by_stem.get(c))).cloned()
    }

    /// The repository files a file imports: relative paths and the `@/` and `~/` aliases.
    pub fn imports(&self, file: &str, text: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for marker in ["from '", "from \"", "import('", "import(\"", "require('", "require(\"", "import '", "import \""] {
            for (i, _) in text.match_indices(marker) {
                let rest = &text[i + marker.len()..];
                let Some(end) = rest.find(['\'', '"']) else { continue };
                out.extend(self.resolve(file, &rest[..end]));
            }
        }
        out
    }
}

/// Test names from `it("…")` and `test("…")`, by file, with what each file imports.
pub(crate) fn tests(repo: &Path, files: &[PathBuf], index: &Index) -> Vec<TestFile> {
    let mut out = Vec::new();
    for f in files {
        let path = rel(repo, f);
        if !is_test(&path) || path.contains("node_modules") || !matches!(path.rsplit('.').next(), Some("ts" | "tsx" | "js" | "jsx" | "mjs")) {
            continue;
        }
        let Ok(text) = fs::read_to_string(f) else { continue };
        let mut found = Vec::new();
        for marker in ["it(\"", "it('", "test(\"", "test('", "it(`", "test(`"] {
            for (i, _) in text.match_indices(marker) {
                if i > 0 && text.as_bytes()[i - 1].is_ascii_alphanumeric() {
                    continue;
                }
                let rest = &text[i + marker.len()..];
                let quote = marker.chars().last().unwrap_or('"');
                if let Some(end) = rest.find(quote) {
                    let name = rest[..end].trim();
                    if !name.is_empty() && !name.contains("${") && name.len() <= 120 {
                        found.push((i, name.to_string()));
                    }
                }
            }
        }
        found.sort();
        let mut names: Vec<String> = Vec::new();
        for (_, n) in found {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        if !names.is_empty() {
            let imports = index.imports(&path, &text);
            out.push(TestFile { path, names, imports, text });
        }
    }
    out
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

/// How an end-to-end test names a visit to the route: `"/settings"`, or `` `/t/${team}/documents/${id}` `` for one with parameters.
struct Needle {
    text: String,
    before: &'static [char],
    after: &'static [char],
}

const QUOTES: &[char] = &['"', '\'', '`'];
const ENDS: &[char] = &['"', '\'', '`', '?', '#'];

impl Needle {
    fn found_in(&self, hay: &str) -> bool {
        hay.match_indices(&self.text).any(|(i, _)| {
            let prev = hay[..i].chars().next_back();
            let next = hay[i + self.text.len()..].chars().next();
            prev.is_some_and(|c| self.before.contains(&c)) && (self.after.is_empty() || next.is_some_and(|c| self.after.contains(&c)))
        })
    }
}

fn visit_needle(route: &str) -> Option<Needle> {
    let parts: Vec<&str> = route.split('/').filter(|p| !p.is_empty() && !(p.starts_with('(') && p.ends_with(')'))).collect();
    let param = |p: &str| p.starts_with(':') || p.starts_with('[') || p.starts_with('{') || p == "*";
    if parts.is_empty() {
        return None;
    }
    if !parts.iter().any(|p| param(p)) {
        return Some(Needle { text: format!("/{}", parts.join("/")), before: QUOTES, after: ENDS });
    }
    let ends_with_param = param(parts[parts.len() - 1]);
    let upto = if ends_with_param { parts.len() - 1 } else { parts.len() };
    let start = parts[..upto].iter().rposition(|p| param(p)).map(|i| i + 1).unwrap_or(0);
    let run = &parts[start..upto];
    if run.is_empty() || !run.iter().any(|p| p.len() >= 3) {
        return None;
    }
    let before: &'static [char] = if start == 0 { QUOTES } else { &['}'] };
    let text = format!("/{}", run.join("/"));
    Some(if ends_with_param { Needle { text: format!("{text}/${{"), before, after: &[] } } else { Needle { text, before, after: ENDS } })
}

fn is_e2e(path: &str) -> bool {
    let p = format!("/{path}");
    ["/e2e/", "/playwright/", "/cypress/", "/maestro/", "/.maestro/", ".spec."].iter().any(|m| p.contains(m))
}

fn test_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split(['.']).next().unwrap_or(name)
}

/// Which screens each test file checks: one it imports (or a file only that screen imports), one in the same folder,
/// or an end-to-end test that visits the route. Each screen keeps at most `PER_SCREEN` distinct journeys.
pub(crate) fn link(screens: &[(String, String)], screen_imports: &[BTreeSet<String>], tests: &[TestFile]) -> Vec<Vec<(String, String)>> {
    let mut importers: BTreeMap<&str, usize> = BTreeMap::new();
    for imports in screen_imports {
        for f in imports {
            *importers.entry(f.as_str()).or_default() += 1;
        }
    }
    let mut hits: Vec<Vec<(u8, usize)>> = vec![Vec::new(); screens.len()];
    let mut reach: Vec<usize> = vec![0; tests.len()];
    for (i, (route, file)) in screens.iter().enumerate() {
        let own: Vec<&str> = screen_imports[i].iter().map(String::as_str).filter(|f| importers.get(f) == Some(&1)).collect();
        let dir = dir_of(file);
        let page_like = matches!(test_stem(file), "page" | "index" | "route" | "_index");
        let needle = visit_needle(route);
        let last = route.rsplit('/').find(|p| !p.is_empty() && !p.contains([':', '[', '*', '{', '('])).unwrap_or("").to_lowercase();
        for (k, t) in tests.iter().enumerate() {
            let tdir = dir_of(&t.path);
            let tdir = tdir.strip_suffix("/__tests__").unwrap_or(tdir);
            let score = if t.imports.contains(file) || tdir == dir && (page_like || test_stem(&t.path) == test_stem(file)) {
                4
            } else if own.iter().any(|f| t.imports.contains(*f)) {
                3
            } else if last.len() >= 3 && is_e2e(&t.path) && test_stem(&t.path).to_lowercase() == last {
                2
            } else if is_e2e(&t.path) && needle.as_ref().is_some_and(|n| n.found_in(&t.text)) || screens.len() == 1 {
                1
            } else {
                continue;
            };
            hits[i].push((score, k));
            reach[k] += 1;
        }
    }
    hits.into_iter()
        .map(|mut list| {
            list.sort_by_key(|&(score, k)| (std::cmp::Reverse(score), reach[k], tests[k].path.clone()));
            let mut out: Vec<(String, String)> = Vec::new();
            for (_, k) in list {
                for n in &tests[k].names {
                    if out.len() >= PER_SCREEN {
                        return out;
                    }
                    if !out.iter().any(|(name, _)| name == n) {
                        out.push((n.clone(), tests[k].path.clone()));
                    }
                }
            }
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_resolve_relative_and_alias_paths() {
        let files: Vec<String> = ["apps/web/app/settings/page.tsx", "apps/web/components/Billing.tsx", "apps/web/utils/index.ts", "apps/web/package.json"].iter().map(|s| s.to_string()).collect();
        let index = Index::new(&files, &["apps/web".to_string()]);
        let got = index.imports("apps/web/app/settings/page.tsx", "import B from '../../components/Billing';\nimport { x } from \"@/utils\";\nimport React from 'react';");
        assert_eq!(got.into_iter().collect::<Vec<_>>(), vec!["apps/web/components/Billing.tsx", "apps/web/utils/index.ts"]);
    }

    #[test]
    fn tests_link_by_import_folder_or_visit_and_are_capped() {
        let screens = vec![("/settings".to_string(), "app/settings/page.tsx".to_string()), ("/inbox".to_string(), "app/inbox/page.tsx".to_string()), ("/documents/:id".to_string(), "routes/documents.$id.tsx".to_string())];
        let imports = vec![BTreeSet::from(["components/Billing.tsx".to_string(), "utils/cn.ts".to_string()]), BTreeSet::from(["utils/cn.ts".to_string()]), BTreeSet::new()];
        let t = |path: &str, names: &[&str], imports: &[&str], text: &str| TestFile { path: path.into(), names: names.iter().map(|s| s.to_string()).collect(), imports: imports.iter().map(|s| s.to_string()).collect(), text: text.into() };
        let many: Vec<String> = (0..30).map(|n| format!("case {n}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let tests = vec![
            t("components/Billing.test.tsx", &["charges", "charges"], &["components/Billing.tsx"], ""),
            t("utils/cn.test.ts", &["joins classes"], &["utils/cn.ts"], ""),
            t("app/inbox/__tests__/page.test.tsx", &["lists mail"], &[], ""),
            t("e2e/docs.spec.ts", &["opens a document"], &[], "await page.goto(`/documents/${id}`)"),
            t("e2e/all.spec.ts", &many, &[], "page.goto('/settings')"),
        ];
        let got = link(&screens, &imports, &tests);
        let names = |i: usize| got[i].iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>();
        assert_eq!(names(0)[..2], ["charges", "case 0"], "a component only it imports first, deduped, then a visit");
        assert_eq!(got[0].len(), PER_SCREEN);
        assert_eq!(names(1), vec!["lists mail"], "a shared util's test belongs to no screen");
        assert_eq!(names(2), vec!["opens a document"]);
    }
}
