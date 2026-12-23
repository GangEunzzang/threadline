use super::config::{router_file, Routers};
use super::journeys::Index;
use crate::domains::node::path_consts;
use crate::domains::text::without_comments;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// A route found in the code and what the code says about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Found {
    pub route: String,
    pub file: String,
    pub app: String,
    /// The innermost route group or pathless layout around it: `(tabs)` → `tabs`, `_authenticated+` → `authenticated`.
    pub group: Option<String>,
    pub tabs: bool,
    pub modal: bool,
    /// The title its layout gives it, such as a tab's label.
    pub title: Option<String>,
}

pub(crate) fn rel(repo: &Path, p: &Path) -> String {
    p.strip_prefix(repo).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

const CODE: &[&str] = &["tsx", "jsx", "ts", "js", "mjs", "vue", "svelte", "mdx"];

fn ext(path: &str) -> &str {
    path.rsplit_once('.').map(|(_, e)| e).unwrap_or("")
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn stem(path: &str) -> &str {
    let n = file_name(path);
    n.rsplit_once('.').map(|(s, _)| s).unwrap_or(n)
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

pub(crate) fn is_test(path: &str) -> bool {
    let p = format!("/{path}");
    [".test.", ".spec.", ".stories.", ".story.", "/__tests__/", "/__mocks__/", "/e2e/", "/test/", "/tests/", "/fixtures/", "/playwright/", "/cypress/", "/.maestro/", "/maestro/"]
        .iter()
        .any(|m| p.contains(m))
}

/// The folder of the nearest `package.json` above the file, `""` for the repository root.
pub(crate) fn app_root(file: &str, packages: &[String]) -> String {
    let mut best = String::new();
    for p in packages {
        if (p.is_empty() || file.starts_with(&format!("{p}/"))) && p.len() >= best.len() {
            best = p.clone();
        }
    }
    best
}

fn is_group(part: &str) -> bool {
    part.starts_with('(') && part.ends_with(')') && !part.starts_with("(.")
}

fn group_name(part: &str) -> String {
    part.trim_start_matches(['(', '_']).trim_end_matches([')', '+']).to_string()
}

/// Only redirects somewhere else: a page that calls a redirect and renders nothing.
fn redirect_only(text: &str) -> bool {
    text.to_lowercase().contains("redirect") && !text.contains("</") && !text.contains("/>")
}

#[derive(Default)]
struct Layout {
    tabs: bool,
    titles: HashMap<String, String>,
    modals: Vec<String>,
}

/// `<Tabs.Screen name="index" options={{ title: 'Feed' }} />` → index is titled Feed; `presentation: 'modal'` makes it a modal.
fn read_layout(text: &str) -> Layout {
    let mut l = Layout { tabs: text.contains("<Tabs") || text.contains("Tabs.Screen"), ..Layout::default() };
    for chunk in text.split(".Screen").skip(1) {
        let chunk = chunk.split(".Screen").next().unwrap_or(chunk);
        let Some(name) = quoted_after(chunk, "name=") else { continue };
        if let Some(title) = quoted_after(chunk, "title:") {
            l.titles.insert(name.clone(), title);
        }
        if chunk.contains("presentation: 'modal'") || chunk.contains("presentation: \"modal\"") || chunk.contains("presentation: 'formSheet'") {
            l.modals.push(name);
        }
    }
    l
}

fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let i = text.find(marker)?;
    let rest = text[i + marker.len()..].trim_start();
    let rest = rest.strip_prefix('{').unwrap_or(rest).trim_start();
    let q = rest.chars().next().filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let body = &rest[1..];
    let end = body.find(q)?;
    let s = &body[..end];
    (!s.trim().is_empty() && s.len() < 60 && !s.contains("${")).then(|| s.to_string())
}

/// Folders holding an Expo Router `app/`: packages whose package.json depends on `expo-router`.
fn expo_app_dirs(packages: &BTreeMap<String, String>) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for (pkg, text) in packages {
        if text.contains("\"expo-router\"") {
            for d in ["src/app", "app"] {
                dirs.push(if pkg.is_empty() { format!("{d}/") } else { format!("{pkg}/{d}/") });
            }
        }
    }
    dirs
}

/// `(tabs)/budget.tsx` → `/budget`, `history/index.tsx` → `/history`, `[id].tsx` stays `/[id]`.
fn expo_route(inside: &str) -> Option<String> {
    let (path, ext) = inside.rsplit_once('.')?;
    if !matches!(ext, "tsx" | "jsx" | "ts" | "js") || path.contains('.') || path.contains("+api") {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let last = *parts.last()?;
    if last.starts_with('_') || last.starts_with('+') || parts.iter().any(|p| p.starts_with("__")) {
        return None;
    }
    let mut segs: Vec<&str> = parts.into_iter().filter(|p| !is_group(p)).collect();
    if segs.last() == Some(&"index") {
        segs.pop();
    }
    if segs.len() == 1 && segs[0].starts_with("[...") {
        return None;
    }
    Some(format!("/{}", segs.join("/")))
}

/// `app/(marketing)/blog/[slug]/page.tsx` → `/blog/[slug]`; private, parallel and intercepting folders are left out.
fn next_app_route(inside: &str) -> Option<(String, Option<String>)> {
    let dir = dir_of(inside);
    let parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    if parts.iter().any(|p| p.starts_with('_') || p.starts_with('@') || p.starts_with("(.")) {
        return None;
    }
    let group = parts.iter().rev().find(|p| is_group(p)).map(|p| group_name(p));
    let segs: Vec<&str> = parts.into_iter().filter(|p| !is_group(p)).collect();
    Some((format!("/{}", segs.join("/")), group))
}

fn next_pages_route(inside: &str) -> Option<String> {
    let route = inside.rsplit_once('.').map(|(r, _)| r)?;
    if route.split('/').any(|p| p.starts_with('_')) || route.starts_with("api/") || matches!(route, "404" | "500") {
        return None;
    }
    let route = route.strip_suffix("/index").or_else(|| (route == "index").then_some("")).unwrap_or(route);
    Some(format!("/{route}"))
}

/// Remix and React Router file routes, including remix-flat-routes' `+` folders:
/// `_authenticated+/t.$teamUrl+/documents.$id._index.tsx` → `/t/:teamUrl/documents/:id`, group `authenticated`.
fn flat_route(inside: &str) -> Option<(String, Option<String>)> {
    let mut parts: Vec<&str> = inside.split('/').collect();
    let file = parts.pop()?;
    let fstem = file.rsplit_once('.').map(|(s, _)| s)?;
    if fstem.contains(".server") || fstem.contains(".client") || fstem.starts_with('.') {
        return None;
    }
    let mut pieces: Vec<&str> = Vec::new();
    let mut folder_route = false;
    for (i, d) in parts.iter().enumerate() {
        if let Some(d) = d.strip_suffix('+') {
            pieces.extend(d.split('.'));
        } else if i + 1 == parts.len() && matches!(fstem, "route" | "index" | "_index" | "page") {
            pieces.extend(d.split('.'));
            folder_route = true;
        } else if !d.contains('.') && !inside.contains('+') {
            pieces.push(d);
        } else {
            return None;
        }
    }
    if !folder_route {
        pieces.extend(fstem.split('.'));
    }
    let mut segs: Vec<String> = Vec::new();
    let mut group = None;
    for (i, p) in pieces.iter().enumerate() {
        let last = i + 1 == pieces.len();
        match *p {
            "_layout" | "layout" | "root" if last => return None,
            "_index" | "index" | "route" | "page" if last => {}
            "$" => segs.push("*".into()),
            _ if p.starts_with("__") || p.starts_with("[__") => return None,
            // `_auth.tsx` is drawn around the routes under it and has no path of its own.
            _ if last && p.starts_with('_') => return None,
            _ if p.starts_with('_') => group = Some(group_name(p)),
            _ => {
                let p = p.strip_suffix('_').unwrap_or(p);
                let p = p.trim_start_matches('(').trim_end_matches(')');
                if p.is_empty() {
                    continue;
                }
                segs.push(match p.strip_prefix('$') {
                    Some(name) => format!(":{name}"),
                    None => p.trim_start_matches('[').trim_end_matches(']').to_string(),
                });
            }
        }
    }
    if segs.iter().any(|s| s == "api") || segs == ["*"] {
        return None;
    }
    Some((format!("/{}", segs.join("/")), group))
}

/// React Router 7 `app/routes.ts`: `route("teams/:id", "routes/team.tsx")`, `index(…)`, `prefix(…, [...])`, `layout(…, [...])`.
fn config_routes(text: &str) -> Vec<(String, String)> {
    let text = &without_comments(text);
    let mut out = Vec::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut depth = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0;
    let joined = |stack: &[(usize, String)], extra: &str| {
        let mut parts: Vec<String> = stack.iter().map(|(_, p)| p.clone()).collect();
        parts.push(extra.to_string());
        let path: Vec<&str> = parts.iter().flat_map(|p| p.split('/')).filter(|p| !p.is_empty()).collect();
        format!("/{}", path.join("/"))
    };
    while i < bytes.len() {
        let c = bytes[i] as char;
        let word_start = i == 0 || !(bytes[i - 1] as char).is_ascii_alphanumeric() && bytes[i - 1] != b'_';
        let call = ["route(", "index(", "prefix(", "layout("].into_iter().find(|w| word_start && bytes[i..].starts_with(w.as_bytes()));
        if let Some(w) = call {
            let args = strings(&text[i + w.len()..], 2);
            match w {
                "route(" if args.len() == 2 => {
                    out.push((joined(&stack, &args[0]), args[1].clone()));
                    stack.push((depth + 1, args[0].clone()));
                }
                "index(" if !args.is_empty() => out.push((joined(&stack, ""), args[0].clone())),
                "prefix(" if !args.is_empty() => stack.push((depth + 1, args[0].clone())),
                _ => {}
            }
            i += w.len() - 1;
            continue;
        }
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            while stack.last().is_some_and(|(d, _)| *d == depth) {
                stack.pop();
            }
            depth = depth.saturating_sub(1);
        }
        i += 1;
    }
    out
}

/// The first `n` string literals of a call, stopping at its first nested call or closing parenthesis.
fn strings(args: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = args.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' | '\'' | '`' => {
                let body = &args[i + 1..];
                let Some(end) = body.find(c) else { break };
                out.push(body[..end].to_string());
                for _ in 0..end + 1 {
                    chars.next();
                }
                if out.len() == n {
                    break;
                }
            }
            ')' | '[' | '(' => break,
            _ => {}
        }
    }
    out
}

/// Files that configure a client-side router, the only places a `path: "/…"` is a screen.
fn router_config(path: &str, text: &str) -> bool {
    let lower = text.to_lowercase();
    if lower.contains("trpc") || lower.contains("openapi") || lower.contains("procedure") || lower.contains("fetch(") || path.contains("/server/") || path.contains("/api/") {
        return false;
    }
    let library = ["react-router", "vue-router", "@angular/router", "@tanstack/react-router", "createbrowserrouter", "createrouter(", "routermodule", "<route "].iter().any(|m| lower.contains(m));
    library || named_routes(path) && lower.contains("path")
}

fn config_paths(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for marker in ["path: \"", "path: '", "path=\"", "path='", "path: `"] {
        for (i, _) in text.match_indices(marker) {
            let rest = &text[i + marker.len()..];
            let end = rest.find(['"', '\'', '`']).unwrap_or(0);
            let route = &rest[..end];
            if route.starts_with('/') && !route.contains("://") && !route.contains("${") && !route.contains(' ') && route.len() < 80 {
                out.push(route.to_string());
            }
        }
    }
    out
}

pub(crate) struct Scan {
    pub found: Vec<Found>,
    pub index: Index,
}

/// Routes of client-side routers, from the files that set one up; in an app with none, from files that look like its
/// route list.
fn written(rels: &[String], texts: &HashMap<String, String>, index: &Index, packages: &[String]) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let candidates: Vec<&String> = rels.iter().filter(|r| texts.get(*r).is_some_and(|t| router_file(t) || router_config(r, t))).collect();
    if candidates.is_empty() {
        return out;
    }
    let consts = path_consts(texts.values().map(String::as_str));
    let routers = Routers { index, texts, consts: &consts, taken: RefCell::new(HashSet::new()) };
    let mut with_router: Vec<String> = Vec::new();
    for (sure, path) in [true, false].into_iter().flat_map(|sure| candidates.iter().map(move |p| (sure, *p))) {
        let text = &texts[path];
        let app = app_root(path, packages);
        if router_file(text) != sure || routers.taken.borrow().contains(path) || !sure && with_router.contains(&app) && !named_routes(path) {
            continue;
        }
        let whole: Vec<String> = if sure { Vec::new() } else { config_paths(text).into_iter().map(|p| p.trim_end_matches('/').to_string()).collect() };
        let shown = routers.read(path);
        if sure && !shown.is_empty() {
            with_router.push(app.clone());
        }
        // A list that isn't a router's own may be mounted anywhere, so only its absolute paths are known.
        out.extend(shown.into_iter().filter(|s| sure || whole.iter().any(|w| s.route.trim_end_matches('/') == w || s.route.starts_with(&format!("{w}/")))).map(|s| Found { route: s.route, file: s.file.unwrap_or_else(|| path.clone()), app: app.clone(), ..Found::default() }));
    }
    out
}

/// A folder or file called `routes` or `router`.
fn named_routes(path: &str) -> bool {
    let name = stem(path).to_lowercase();
    path.split('/').any(|p| p == "router" || p == "routes") || ["router", "routes", "routing"].iter().any(|n| name == *n || name.ends_with(&format!(".{n}")) || name.ends_with(&format!("-{n}")))
}

/// Routes found in the code, with the file that defines each, from the app or apps that have screens.
pub(crate) fn routes(repo: &Path, files: &[PathBuf]) -> Scan {
    let rels: Vec<String> = files.iter().map(|f| rel(repo, f)).collect();
    let mut packages: BTreeMap<String, String> = BTreeMap::new();
    for (f, path) in files.iter().zip(&rels) {
        if file_name(path) == "package.json" && !path.contains("node_modules") {
            packages.insert(dir_of(path).to_string(), fs::read_to_string(f).unwrap_or_default());
        }
    }
    let package_dirs: Vec<String> = packages.keys().cloned().collect();
    let expo = expo_app_dirs(&packages);
    let remix_apps: Vec<String> = packages
        .iter()
        .filter(|(_, t)| ["@remix-run/", "\"react-router\"", "@react-router/", "remix-flat-routes"].iter().any(|m| t.contains(m)))
        .map(|(p, _)| p.clone())
        .collect();
    let configured_apps: Vec<String> = remix_apps
        .iter()
        .filter(|a| {
            let t = fs::read_to_string(repo.join(if a.is_empty() { "app/routes.ts".into() } else { format!("{a}/app/routes.ts") })).unwrap_or_default();
            t.contains("@react-router/dev/routes") && !t.contains("flatRoutes(")
        })
        .cloned()
        .collect();
    let mut layouts: HashMap<String, Layout> = HashMap::new();
    let mut found: Vec<Found> = Vec::new();
    let mut configured: Vec<Found> = Vec::new();
    let mut paged: Vec<Found> = Vec::new();
    let index = Index::new(&rels, &package_dirs);
    // Code that isn't a file route, by path: where a router may be written.
    let mut rest: HashMap<String, String> = HashMap::new();
    let text_of = |i: usize| fs::read_to_string(&files[i]).unwrap_or_default();

    for (i, path) in rels.iter().enumerate() {
        if path.starts_with("threadline/") || path.contains("node_modules") || is_test(path) {
            continue;
        }
        let e = ext(path);
        let code = CODE.contains(&e);
        let app = app_root(path, &package_dirs);
        let inside_app = if app.is_empty() { path.as_str() } else { &path[app.len() + 1..] };
        if let Some(d) = expo.iter().find(|d| path.starts_with(d.as_str())) {
            let inside = &path[d.len()..];
            let Some(route) = expo_route(inside) else { continue };
            let parts: Vec<&str> = dir_of(inside).split('/').filter(|p| !p.is_empty()).collect();
            let group = parts.iter().rev().find(|p| is_group(p)).map(|p| group_name(p));
            let dir = dir_of(path).to_string();
            let mut tabs = false;
            let mut modal = false;
            let mut title = None;
            let mut ancestor = dir.clone();
            let mut tail = stem(inside).to_string();
            loop {
                let l = layouts.entry(ancestor.clone()).or_insert_with(|| {
                    let text = ["tsx", "jsx", "js", "ts"].iter().find_map(|e| fs::read_to_string(repo.join(format!("{ancestor}/_layout.{e}"))).ok());
                    text.map(|t| read_layout(&t)).unwrap_or_default()
                });
                if ancestor == dir {
                    tabs = l.tabs;
                }
                if title.is_none() {
                    title = l.titles.get(&tail).or_else(|| l.titles.get(tail.strip_suffix("/index")?)).cloned();
                }
                modal |= l.modals.contains(&tail);
                if format!("{ancestor}/").len() <= d.len() {
                    break;
                }
                let (up, name) = ancestor.rsplit_once('/').unwrap_or(("", &ancestor));
                tail = format!("{name}/{tail}");
                ancestor = up.to_string();
            }
            found.push(Found { route, file: path.clone(), app, group, tabs, modal, title });
            continue;
        }
        let parts: Vec<&str> = inside_app.split('/').collect();
        if code && matches!(stem(path), "page") && e != "ts"
            && let Some(a) = parts.iter().position(|p| *p == "app").filter(|a| *a == 0 || *a == 1 && parts[0] == "src") {
                let Some((route, group)) = next_app_route(&parts[a + 1..].join("/")) else { continue };
                if redirect_only(&text_of(i)) || group.as_deref() == Some("redirects") {
                    continue;
                }
                found.push(Found { route, file: path.clone(), app, group, ..Found::default() });
                continue;
            }
        if code && remix_apps.contains(&app) {
            if let Some(r) = parts.iter().position(|p| *p == "routes").filter(|r| *r <= 2 && parts[..*r].iter().all(|p| *p == "app" || *p == "src") && !configured_apps.contains(&app)) {
                let Some((route, group)) = flat_route(&parts[r + 1..].join("/")) else { continue };
                let text = text_of(i);
                if !text.contains("export default") || redirect_only(&text) {
                    continue;
                }
                found.push(Found { route, file: path.clone(), app, group, ..Found::default() });
                continue;
            }
            if parts.len() == 2 && parts[0] == "app" && stem(path) == "routes" {
                let text = text_of(i);
                if text.contains("@react-router/dev/routes") && !text.contains("flatRoutes(") {
                    for (route, file) in config_routes(&text) {
                        let file = if app.is_empty() { format!("app/{file}") } else { format!("{app}/app/{file}") };
                        // A name with no file behind it, such as one half renamed, leaves the screen with the file that lists it.
                        let file = if rels.contains(&file) { file } else { path.clone() };
                        configured.push(Found { route, file, app: app.clone(), ..Found::default() });
                    }
                }
                continue;
            }
        }
        if code && e != "ts" && parts.first() != Some(&"api")
            && let Some(p) = parts.iter().position(|p| *p == "pages").filter(|p| *p == 0 || *p == 1 && parts[0] == "src").filter(|_| e != "mdx")
                && let Some(route) = next_pages_route(&parts[p + 1..].join("/")) {
                    if !redirect_only(&text_of(i)) {
                        paged.push(Found { route, file: path.clone(), app, ..Found::default() });
                    }
                    continue;
                }
        if e == "html" && !path.contains('/') {
            let route = if stem(path) == "index" { "/".to_string() } else { format!("/{}", file_name(path)) };
            found.push(Found { route, file: path.clone(), app, ..Found::default() });
            continue;
        }
        if code {
            rest.insert(path.clone(), without_comments(&text_of(i)));
        }
    }
    configured.extend(written(&rels, &rest, &index, &package_dirs));
    // A page that only mounts an app with a router of its own is not a screen beside its routes.
    found.retain(|f| ext(&f.file) != "html" || !configured.iter().any(|c| c.app == f.app));
    // `src/pages` is a router in Next.js, Gatsby and Nuxt, and only a folder in an app whose router is written in code.
    let framework = |app: &str| packages.get(app).is_some_and(|t| ["\"next\"", "\"gatsby\"", "\"nuxt\""].iter().any(|f| t.contains(f)));
    found.extend(paged.into_iter().filter(|f| framework(&f.app) || !configured.iter().any(|c| c.app == f.app)));
    found.extend(configured);
    let mut per_app: BTreeMap<String, usize> = BTreeMap::new();
    for f in &found {
        *per_app.entry(f.app.clone()).or_default() += 1;
    }
    let most = per_app.values().copied().max().unwrap_or(0);
    found.retain(|f| per_app[&f.app] * 3 >= most);
    let mut seen: Vec<(String, String)> = Vec::new();
    found.retain(|f| {
        let key = (f.app.clone(), f.route.trim_end_matches('/').to_string());
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        true
    });
    Scan { found, index }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_routes_follow_remix_flat_routes() {
        let r = |p: &str| flat_route(p);
        assert_eq!(r("_authenticated+/t.$teamUrl+/documents.$id._index.tsx"), Some(("/t/:teamUrl/documents/:id".into(), Some("authenticated".into()))));
        assert_eq!(r("_authenticated+/settings+/security.passkeys.tsx"), Some(("/settings/security/passkeys".into(), Some("authenticated".into()))));
        assert_eq!(r("_authenticated+/_layout.tsx"), None);
        assert_eq!(r("_index.tsx"), Some(("/".into(), None)));
        assert_eq!(r("$.tsx"), None);
        assert_eq!(r("docs/$.tsx"), Some(("/docs/*".into(), None)));
        assert_eq!(r("api+/health.ts"), None);
        assert_eq!(r("embed+/v1+/authoring_.completed.create.tsx"), Some(("/embed/v1/authoring/completed/create".into(), None)));
        assert_eq!(r("dashboard.settings/route.tsx"), Some(("/dashboard/settings".into(), None)));
        assert_eq!(r("dashboard.settings/form.tsx"), None);
        assert_eq!(r("_internal+/[__htmltopdf]+/certificate.tsx"), None);
    }

    #[test]
    fn react_router_config_routes_nest() {
        let text = r#"import { type RouteConfig, route, index, layout, prefix } from "@react-router/dev/routes";
export default [
  index("routes/home.tsx"),
  route("about", "routes/about.tsx"),
  layout("routes/auth/layout.tsx", [route("login", "routes/auth/login.tsx")]),
  ...prefix("concerts", [index("routes/concerts/home.tsx"), route(":city", "routes/concerts/city.tsx")]),
  route("teams/:teamId", "routes/team.tsx", [route("members", "routes/team-members.tsx")]),
] satisfies RouteConfig;"#;
        let routes: Vec<String> = config_routes(text).into_iter().map(|(r, _)| r).collect();
        assert_eq!(routes, vec!["/", "/about", "/login", "/concerts", "/concerts/:city", "/teams/:teamId", "/teams/:teamId/members"]);
    }

    #[test]
    fn layouts_give_tab_titles_and_modals() {
        let l = read_layout("<Tabs><Tabs.Screen name=\"index\" options={{ title: 'Feed', tabBarIcon: x }} /><Tabs.Screen name=\"style\" options={{ title: \"Style\" }} /></Tabs><Stack.Screen name=\"add\" options={{ presentation: 'modal' }} />");
        assert!(l.tabs);
        assert_eq!(l.titles.get("index").map(String::as_str), Some("Feed"));
        assert_eq!(l.modals, vec!["add".to_string()]);
    }

    #[test]
    fn only_router_files_give_paths() {
        assert!(router_config("src/router/index.ts", "const routes = [{ path: '/orders/:id', component: Order }]"));
        assert!(router_config("src/App.tsx", "import { Route } from 'react-router-dom'; <Route path=\"/a\" />"));
        assert!(!router_config("packages/trpc/server/folder-router/router.ts", "procedure.meta({ openapi: { path: '/folder' } })"));
        assert!(!router_config("packages/lib/utils/settings-nav.ts", "export const nav = [{ path: '/settings/profile' }]"));
        assert!(!router_config("src/api/v1/contract.ts", "path: '/api/v1/documents'"));
    }
}
