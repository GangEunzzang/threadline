use crate::scan_files;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tl_core::map::{FeatureMap, Journey, MapArea, MapScreen};
use tl_core::ScanScope;
use tl_core::ports::{FeatureMaps, PortError, PortResult};

const FILE: &str = "threadline/map.json";

pub struct LocalMaps;

fn rel(repo: &Path, p: &Path) -> String {
    p.strip_prefix(repo).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

fn title_case(s: &str) -> String {
    let words: Vec<String> = s
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect();
    if words.is_empty() { "Home".into() } else { words.join(" ") }
}

/// `/wishlist.html` → `/wishlist`: the page, without the file extension a static site serves it with.
fn page_path(route: &str) -> &str {
    route.strip_suffix(".html").unwrap_or(route)
}

/// `/settings/billing` → area "Settings", screen "Billing".
fn names(route: &str) -> (String, String) {
    let parts: Vec<&str> = page_path(route).split('/').filter(|p| !p.is_empty() && !p.starts_with('(')).collect();
    let clean = |p: &str| p.trim_start_matches('[').trim_end_matches(']').trim_start_matches(':').to_string();
    match parts.as_slice() {
        [] => ("Home".into(), "Home".into()),
        [one] => (title_case(&clean(one)), title_case(&clean(one))),
        [first, .., last] => (title_case(&clean(first)), title_case(&clean(last))),
    }
}

/// Folders holding an Expo Router `app/`: packages whose package.json depends on `expo-router`.
fn expo_app_dirs(repo: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut dirs: Vec<String> = files
        .iter()
        .filter(|f| f.file_name().is_some_and(|n| n == "package.json"))
        .filter(|f| fs::read_to_string(f).is_ok_and(|t| t.contains("\"expo-router\"")))
        .filter_map(|f| f.parent())
        .flat_map(|pkg| [pkg.join("src/app"), pkg.join("app")])
        .filter(|d| d.is_dir())
        .map(|d| format!("{}/", rel(repo, &d).trim_start_matches('/')))
        .collect();
    dirs.sort();
    dirs.dedup();
    dirs
}

/// `(tabs)/budget.tsx` → `/budget`, `history/index.tsx` → `/history`, `[id].tsx` stays `/[id]`.
fn expo_route(inside: &str) -> Option<String> {
    let (path, ext) = inside.rsplit_once('.')?;
    if !matches!(ext, "tsx" | "jsx" | "ts" | "js") || path.contains('.') {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let last = *parts.last()?;
    if last.starts_with('_') || last.starts_with('+') || parts.iter().any(|p| p.starts_with("__")) {
        return None;
    }
    let mut segs: Vec<&str> = parts.into_iter().filter(|p| !(p.starts_with('(') && p.ends_with(')'))).collect();
    if segs.last() == Some(&"index") {
        segs.pop();
    }
    Some(format!("/{}", segs.join("/")))
}

/// Routes found in the code, with the file that defines each.
pub(crate) fn routes(repo: &Path, files: &[PathBuf]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let expo = expo_app_dirs(repo, files);
    let mut add = |route: String, file: String| {
        if !out.iter().any(|(r, _)| *r == route) {
            out.push((route, file));
        }
    };
    for f in files {
        let path = rel(repo, f);
        if path.starts_with("threadline/") {
            continue;
        }
        let name = f.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let stem = name.split('.').next().unwrap_or_default();
        let ext = name.rsplit('.').next().unwrap_or_default();
        let code = matches!(ext, "tsx" | "jsx" | "ts" | "js" | "vue" | "svelte");
        if let Some(route) = expo.iter().find(|d| path.starts_with(d.as_str())).and_then(|d| expo_route(&path[d.len()..])) {
            if !path.contains(".test.") && !path.contains(".spec.") {
                add(route, path.clone());
            }
        } else if let Some(i) = path.find("app/").filter(|_| code && stem == "page") {
            let dir = path[i + 4..].rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            add(format!("/{dir}"), path.clone());
        } else if let Some(i) = path.find("pages/").filter(|_| code && !stem.starts_with('_') && !path.contains("pages/api/")) {
            let route = path[i + 6..].rsplit_once('.').map(|(r, _)| r).unwrap_or("");
            let route = route.strip_suffix("/index").or_else(|| (route == "index").then_some("")).unwrap_or(route);
            add(format!("/{route}"), path.clone());
        } else if ext == "html" && !path.contains('/') {
            add(if stem == "index" { "/".into() } else { format!("/{name}") }, path.clone());
        }
        if code && !path.contains("node_modules") {
            let Ok(text) = fs::read_to_string(f) else { continue };
            for marker in ["path: \"", "path: '", "path=\"", "path='"] {
                for (i, _) in text.match_indices(marker) {
                    let rest = &text[i + marker.len()..];
                    let end = rest.find(['"', '\'']).unwrap_or(0);
                    let route = &rest[..end];
                    if route.starts_with('/') && !route.contains("://") && route.len() < 80 {
                        add(route.to_string(), path.clone());
                    }
                }
            }
        }
    }
    out.sort();
    out
}

/// Test names from `it("…")` and `test("…")`, by file.
pub(crate) fn tests(repo: &Path, files: &[PathBuf]) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for f in files {
        let path = rel(repo, f);
        let is_test = path.contains(".test.") || path.contains(".spec.") || path.contains("e2e/") || path.contains("__tests__/");
        if !is_test {
            continue;
        }
        let Ok(text) = fs::read_to_string(f) else { continue };
        let mut found = Vec::new();
        for marker in ["it(\"", "it('", "test(\"", "test('", "it(`", "test(`"] {
            for (i, _) in text.match_indices(marker) {
                let rest = &text[i + marker.len()..];
                let quote = marker.chars().last().unwrap_or('"');
                if let Some(end) = rest.find(quote) {
                    found.push((i, rest[..end].to_string()));
                }
            }
        }
        found.sort();
        let names: Vec<String> = found.into_iter().map(|(_, n)| n).collect();
        if !names.is_empty() {
            out.push((path, names));
        }
    }
    out
}

pub(crate) fn draft(repo: &Path, test_command: Option<&str>, scope: &ScanScope) -> FeatureMap {
    let files = scan_files(repo, scope, 8);
    let found = routes(repo, &files);
    let tests = tests(repo, &files);
    let mut areas: BTreeMap<String, Vec<MapScreen>> = BTreeMap::new();
    for (route, file) in &found {
        let (area, name) = names(route);
        let id = if route == "/" { "home".to_string() } else { page_path(route).trim_matches('/').replace(['/', '[', ']', ':', '.'], "-") };
        let journeys = tests
            .iter()
            .filter(|(path, _)| found.len() == 1 || path.to_lowercase().contains(&name.to_lowercase().replace(' ', "-")) || path.to_lowercase().contains(&id))
            .flat_map(|(path, names)| {
                names.iter().map(move |n| Journey {
                    name: n.clone(),
                    steps: vec![],
                    pass_when: format!("The test in {path} passes"),
                    watch_out: String::new(),
                    command: test_command.map(String::from),
                })
            })
            .collect();
        areas.entry(area).or_default().push(MapScreen { id, name, route: route.clone(), files: vec![file.clone()], journeys });
    }
    FeatureMap { areas: areas.into_iter().map(|(name, screens)| MapArea { name, screens }).collect() }
}

impl FeatureMaps for LocalMaps {
    fn read(&self, repo: &Path) -> PortResult<Option<FeatureMap>> {
        match fs::read_to_string(repo.join(FILE)) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| PortError(format!("{FILE}: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(PortError(e.to_string())),
        }
    }

    fn write(&self, repo: &Path, map: &FeatureMap) -> PortResult<()> {
        let path = repo.join(FILE);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError(e.to_string()))?;
        }
        let text = serde_json::to_string_pretty(map).map_err(|e| PortError(e.to_string()))?;
        fs::write(path, format!("{text}\n")).map_err(|e| PortError(e.to_string()))
    }

    fn draft(&self, repo: &Path, test_command: Option<&str>, scope: &ScanScope) -> FeatureMap {
        draft(repo, test_command, scope)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_screens_from_routes_and_journeys_from_tests() {
        let d = std::env::temp_dir().join(format!("tl-map-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("src/app/settings/billing")).expect("dir");
        fs::write(d.join("src/app/page.tsx"), "export default function Home() {}").expect("w");
        fs::write(d.join("src/app/settings/billing/page.tsx"), "x").expect("w");
        fs::create_dir_all(d.join("src/router")).expect("dir");
        fs::write(d.join("src/router/index.ts"), "const routes = [{ path: '/orders/:id', component: Order }]").expect("w");
        fs::create_dir_all(d.join("e2e")).expect("dir");
        fs::write(d.join("e2e/billing.spec.ts"), "test('changes the card', async () => {}); test(\"shows invoices\", () => {})").expect("w");
        let map = draft(&d, Some("npx playwright test"), &ScanScope::default());
        let screens: Vec<(&str, &str, &str)> = map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a.name.as_str(), s.name.as_str(), s.route.as_str()))).collect();
        assert!(screens.contains(&("Home", "Home", "/")));
        assert!(screens.contains(&("Settings", "Billing", "/settings/billing")));
        assert!(screens.contains(&("Orders", "Id", "/orders/:id")));
        let billing = map.areas.iter().flat_map(|a| &a.screens).find(|s| s.route == "/settings/billing").expect("billing");
        assert_eq!(billing.journeys.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["changes the card", "shows invoices"]);
        assert_eq!(billing.journeys[0].command.as_deref(), Some("npx playwright test"));
        LocalMaps.write(&d, &map).expect("writes");
        assert_eq!(LocalMaps.read(&d).expect("reads"), Some(map));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_root_html_page_is_named_without_its_extension() {
        let d = std::env::temp_dir().join(format!("tl-map-html-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        for f in ["index.html", "wishlist.html", "gift-cards.html"] {
            fs::write(d.join(f), "<!doctype html>").expect("w");
        }
        let map = draft(&d, None, &ScanScope::default());
        let screens: Vec<(&str, &str, &str, &str)> = map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a.name.as_str(), s.id.as_str(), s.name.as_str(), s.route.as_str()))).collect();
        assert_eq!(screens, vec![("Gift Cards", "gift-cards", "Gift Cards", "/gift-cards.html"), ("Home", "home", "Home", "/"), ("Wishlist", "wishlist", "Wishlist", "/wishlist.html")]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn drafts_screens_from_expo_router_files() {
        let d = std::env::temp_dir().join(format!("tl-map-expo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for f in ["mobile/src/app/(tabs)/index.tsx", "mobile/src/app/(tabs)/history.tsx", "mobile/src/app/_layout.tsx", "mobile/src/app/+not-found.tsx", "mobile/src/app/transaction/[id].tsx", "mobile/src/app/stats/index.tsx"] {
            let p = d.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, "export default function S() {}").expect("w");
        }
        fs::write(d.join("mobile/package.json"), r#"{"dependencies":{"expo-router":"6"}}"#).expect("w");
        let routes: Vec<String> = draft(&d, None, &ScanScope::default()).areas.iter().flat_map(|a| a.screens.iter().map(|s| s.route.clone())).collect();
        let mut routes = routes;
        routes.sort();
        assert_eq!(routes, vec!["/", "/history", "/stats", "/transaction/[id]"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_app_folder_keeps_other_apps_out_of_the_draft() {
        let d = std::env::temp_dir().join(format!("tl-map-scope-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for f in ["mobile/src/app/(tabs)/index.tsx", "mobile/src/app/budget.tsx", "frontend/src/views/Budget.vue", "frontend/src/router/index.js"] {
            let p = d.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, "export default {}").expect("w");
        }
        fs::write(d.join("mobile/package.json"), r#"{"dependencies":{"expo-router":"6"}}"#).expect("w");
        fs::write(d.join("frontend/src/router/index.js"), "export default [{ path: '/login' }, { path: '/budget' }]").expect("w");
        let files = |scope: &ScanScope| -> Vec<String> {
            let mut f: Vec<String> = draft(&d, None, scope).areas.iter().flat_map(|a| a.screens.iter().flat_map(|s| s.files.clone())).collect();
            f.sort();
            f
        };
        assert!(files(&ScanScope::default()).iter().any(|f| f.starts_with("frontend/")), "without a setting the web app mixes in");
        let app = files(&ScanScope { app: Some("mobile".into()), ignore: vec![], docs_ignore: Vec::new() });
        assert_eq!(app, vec!["mobile/src/app/(tabs)/index.tsx", "mobile/src/app/budget.tsx"]);
        let ignored = files(&ScanScope { app: None, ignore: vec!["frontend/**".into()], docs_ignore: Vec::new() });
        assert_eq!(ignored, app);
        let _ = fs::remove_dir_all(&d);
    }
}
