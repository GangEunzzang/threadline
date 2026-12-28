mod calls;
mod config;
mod journeys;
mod routes;
mod runner;
mod shape;

use crate::scan_files;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use tl_core::map::{FeatureMap, Journey, MapArea, MapScreen};
#[cfg(test)]
use tl_core::map::ScreenKind;
use tl_core::ScanScope;
use std::sync::Arc;
use tl_core::ports::{FeatureMaps, PortError, PortResult, Records};

const FILE: &str = "threadline/map.json";
const DOMAINS_FILE: &str = "threadline/domains.json";

pub struct LocalMaps {
    records: Arc<dyn Records>,
}

impl LocalMaps {
    pub fn new(records: Arc<dyn Records>) -> Self {
        Self { records }
    }
}

impl Default for LocalMaps {
    fn default() -> Self {
        Self::new(tl_core::ports::in_repo())
    }
}

/// `/settings/[id]` → `settings-id`.
fn screen_id(route: &str) -> String {
    let route = route.strip_suffix(".html").unwrap_or(route);
    let mut id = String::new();
    for c in route.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.ends_with('-') {
            id.push('-');
        }
    }
    let id = id.trim_matches('-').to_string();
    if id.is_empty() { "home".into() } else { id }
}

fn area_rank(name: &str) -> u8 {
    match name {
        "Home" | "Tabs" => 0,
        "Sign in" => 2,
        "Other" => 3,
        _ => 1,
    }
}

pub(crate) fn draft(repo: &Path, test_command: Option<&str>, scope: &ScanScope) -> FeatureMap {
    let files = scan_files(repo, scope, 9);
    let scan = routes::routes(repo, &files);
    let found = scan.found;
    let index = scan.index;
    let texts: Vec<String> = found.iter().map(|f| fs::read_to_string(repo.join(&f.file)).unwrap_or_default()).collect();
    let components: Vec<Option<String>> = texts.iter().map(|t| shape::component_name(t)).collect();
    let shaped = shape::shape(&found, &components);
    let imports: Vec<BTreeSet<String>> = found
        .iter()
        .zip(&texts)
        .map(|(f, t)| {
            let first = index.imports(&f.file, t);
            let mut all = first.clone();
            for dep in &first {
                if let Ok(text) = fs::read_to_string(repo.join(dep)) {
                    all.extend(index.imports(dep, &text));
                }
            }
            all.remove(&f.file);
            all
        })
        .collect();
    let tests = journeys::tests(repo, &files, &index);
    let pairs: Vec<(String, String)> = found.iter().map(|f| (f.route.clone(), f.file.clone())).collect();
    let linked = journeys::link(&pairs, &imports, &tests);
    let runner = test_command.and_then(|c| runner::Runner::new(repo, c));
    let mut ids: Vec<String> = Vec::new();
    for f in &found {
        let base = screen_id(&f.route);
        let id = if ids.contains(&base) { (2..).map(|n| format!("{base}-{n}")).find(|c| !ids.contains(c)).unwrap_or(base) } else { base };
        ids.push(id);
    }
    let mut areas: Vec<MapArea> = Vec::new();
    let mut order: Vec<usize> = (0..found.len()).collect();
    let depth = |mut i: usize| {
        let mut d = 0;
        while let Some(p) = shaped[i].parent {
            i = p;
            d += 1;
            if d > 8 {
                break;
            }
        }
        d
    };
    let root_route = |mut i: usize| {
        let mut hops = 0;
        while let Some(p) = shaped[i].parent {
            i = p;
            hops += 1;
            if hops > 8 {
                break;
            }
        }
        found[i].route.clone()
    };
    order.sort_by_key(|&i| (root_route(i), depth(i), found[i].route.clone()));
    for i in order {
        let f = &found[i];
        let sh = &shaped[i];
        let journeys = linked[i]
            .iter()
            .map(|(name, path)| Journey { name: name.clone(), steps: vec![], pass_when: runner::pass_when(path), watch_out: String::new(), command: runner.as_ref().map(|r| r.command(path)).or_else(|| test_command.map(String::from)) })
            .collect();
        let screen = MapScreen { id: ids[i].clone(), name: sh.name.clone(), route: f.route.clone(), files: vec![f.file.clone()], journeys, parent: sh.parent.map(|p| ids[p].clone()), kind: sh.kind, locked: false };
        match areas.iter_mut().find(|a| a.name == sh.area) {
            Some(a) => a.screens.push(screen),
            None => areas.push(MapArea { name: sh.area.clone(), screens: vec![screen] }),
        }
    }
    areas.sort_by_key(|a| (area_rank(&a.name), a.name.clone()));
    FeatureMap { areas }
}

impl FeatureMaps for LocalMaps {
    fn read(&self, repo: &Path) -> PortResult<Option<FeatureMap>> {
        match fs::read_to_string(self.records.path(repo, FILE)) {
            Ok(text) => {
                let mut map: FeatureMap = serde_json::from_str(&text).map_err(|e| PortError(format!("{FILE}: {e}")))?;
                runner::narrow(repo, &mut map);
                Ok(Some(map))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(PortError(e.to_string())),
        }
    }

    fn write(&self, repo: &Path, map: &FeatureMap) -> PortResult<()> {
        let path = self.records.path(repo, FILE);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError(e.to_string()))?;
        }
        let text = serde_json::to_string_pretty(map).map_err(|e| PortError(e.to_string()))?;
        fs::write(path, format!("{text}\n")).map_err(|e| PortError(e.to_string()))
    }

    fn draft(&self, repo: &Path, test_command: Option<&str>, scope: &ScanScope) -> FeatureMap {
        draft(repo, test_command, scope)
    }

    fn read_domains(&self, repo: &Path) -> PortResult<Option<tl_core::domains::DomainMap>> {
        match fs::read_to_string(self.records.path(repo, DOMAINS_FILE)) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| PortError(format!("{DOMAINS_FILE}: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(PortError(e.to_string())),
        }
    }

    fn write_domains(&self, repo: &Path, map: &tl_core::domains::DomainMap) -> PortResult<()> {
        let path = self.records.path(repo, DOMAINS_FILE);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError(e.to_string()))?;
        }
        let text = serde_json::to_string_pretty(map).map_err(|e| PortError(e.to_string()))?;
        fs::write(path, format!("{text}\n")).map_err(|e| PortError(e.to_string()))
    }

    fn scan_calls(&self, repo: &Path, scope: &ScanScope, map: &FeatureMap) -> tl_core::api_links::ClientScan {
        calls::scan(repo, scope, map)
    }

    fn scan_domains(&self, repo: &Path, scope: &ScanScope) -> tl_core::domains::DomainScan {
        let mut scan = crate::domains::scan(repo, scope);
        if scan.is_backend() {
            scan.screens = draft(repo, None, scope).areas.iter().map(|a| a.screens.len() as u32).sum();
        }
        scan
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
        assert!(screens.contains(&("Orders", "Order", "/orders/:id")));
        let billing = map.areas.iter().flat_map(|a| &a.screens).find(|s| s.route == "/settings/billing").expect("billing");
        assert_eq!(billing.journeys.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["changes the card", "shows invoices"]);
        assert_eq!(billing.journeys[0].command.as_deref(), Some("npx playwright test"));
        LocalMaps::default().write(&d, &map).expect("writes");
        assert_eq!(LocalMaps::default().read(&d).expect("reads"), Some(map));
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
        assert_eq!(screens, vec![("Home", "home", "Home", "/"), ("Gift cards", "gift-cards", "Gift cards", "/gift-cards.html"), ("Wishlist", "wishlist", "Wishlist", "/wishlist.html")]);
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

    fn fixture(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tl-map-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (f, text) in files {
            let p = d.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, text).expect("w");
        }
        d
    }

    type Row = (String, String, String, Option<String>, ScreenKind);

    fn rows(map: &FeatureMap) -> Vec<Row> {
        map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| (a.name.clone(), s.name.clone(), s.route.clone(), s.parent.clone(), s.kind))).collect()
    }

    fn row(area: &str, name: &str, route: &str, parent: Option<&str>, kind: ScreenKind) -> Row {
        (area.into(), name.into(), route.into(), parent.map(String::from), kind)
    }

    const PAGE: &str = "export default function Page() { return <main /> }";

    #[test]
    fn a_remix_monorepo_like_documenso_keeps_ui_routes_only() {
        let routes = "apps/remix/app/routes";
        let mut files: Vec<(String, String)> = vec![
            ("apps/remix/package.json".into(), r#"{"dependencies":{"react-router":"7","remix-flat-routes":"0.8"}}"#.into()),
            ("apps/remix/app/routes.ts".into(), "import { flatRoutes } from 'remix-flat-routes'; export default flatRoutes('routes')".into()),
            ("apps/docs/package.json".into(), r#"{"dependencies":{"next":"15"}}"#.into()),
            ("apps/docs/src/app/docs/[[...slug]]/page.tsx".into(), PAGE.into()),
            ("apps/openpage-api/package.json".into(), "{}".into()),
            ("apps/openpage-api/app/growth/route.ts".into(), "export const GET = () => {}".into()),
            ("packages/trpc/package.json".into(), "{}".into()),
            ("packages/trpc/server/folder-router/router.ts".into(), "procedure.meta({ openapi: { path: '/folder/create' } })".into()),
            ("packages/api/package.json".into(), "{}".into()),
            ("packages/api/v1/contract.ts".into(), "path: '/api/v1/documents/:id'".into()),
            ("packages/lib/package.json".into(), "{}".into()),
            ("packages/lib/utils/settings-nav.ts".into(), "[{ path: '/settings/profile' }]".into()),
            ("packages/lib/utils/settings-nav.test.ts".into(), "it('flat', () => { expect(x({ path: '/flat' })) })".into()),
            ("packages/app-tests/package.json".into(), "{}".into()),
            ("packages/app-tests/e2e/document.spec.ts".into(), "test('signs a document', async () => { await page.goto(`/t/${team}/documents/${id}`) }); test('signs a document', () => {})".into()),
            (format!("{routes}/_index.tsx"), "export default function Index() { return <div/> }".into()),
            (format!("{routes}/$.tsx"), PAGE.into()),
            (format!("{routes}/api+/health.ts"), "export const loader = () => {}".into()),
            (format!("{routes}/_redirects+/ingest.$.tsx"), "export const loader = () => { throw redirect('/') }".into()),
            (format!("{routes}/_authenticated+/_layout.tsx"), PAGE.into()),
            (format!("{routes}/_authenticated+/t.$teamUrl+/_layout.tsx"), PAGE.into()),
            (format!("{routes}/_authenticated+/t.$teamUrl+/documents._index.tsx"), PAGE.into()),
            (format!("{routes}/_authenticated+/t.$teamUrl+/documents.$id._index.tsx"), PAGE.into()),
            (format!("{routes}/_authenticated+/t.$teamUrl+/documents.$id.edit.tsx"), PAGE.into()),
            (format!("{routes}/_authenticated+/t.$teamUrl+/settings.general.tsx"), PAGE.into()),
            (format!("{routes}/_authenticated+/o.$orgUrl.settings.general.tsx"), PAGE.into()),
            (format!("{routes}/_authenticated+/settings+/profile.tsx"), PAGE.into()),
            (format!("{routes}/_unauthenticated+/signin.tsx"), PAGE.into()),
            (format!("{routes}/_unauthenticated+/signup.tsx"), PAGE.into()),
            (format!("{routes}/_recipient+/sign.$token+/_index.tsx"), "export default function SigningPage() { return <div/> }".into()),
            (format!("{routes}/_recipient+/sign.$token+/complete.tsx"), PAGE.into()),
        ];
        files.sort();
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let d = fixture("documenso", &refs);
        let map = draft(&d, None, &ScanScope::default());
        let got = rows(&map);
        let routes: Vec<&str> = got.iter().map(|r| r.2.as_str()).collect();
        assert!(!routes.iter().any(|r| r.contains("api") || r.contains("folder") || r.contains("settings/profile") && false || *r == "/flat" || *r == "/*" || r.contains("ingest") || r.contains("docs")), "{routes:?}");
        assert!(got.contains(&row("Documents", "Documents", "/t/:teamUrl/documents", None, ScreenKind::Page)), "{got:#?}");
        assert!(got.contains(&row("Documents", "Document", "/t/:teamUrl/documents/:id", Some("t-teamurl-documents"), ScreenKind::Detail)), "{got:#?}");
        assert!(got.contains(&row("Documents", "Edit document", "/t/:teamUrl/documents/:id/edit", Some("t-teamurl-documents-id"), ScreenKind::Page)), "{got:#?}");
        assert!(got.contains(&row("Settings", "General (team)", "/t/:teamUrl/settings/general", None, ScreenKind::Page)), "{got:#?}");
        assert!(got.contains(&row("Settings", "General (org)", "/o/:orgUrl/settings/general", None, ScreenKind::Page)), "{got:#?}");
        assert!(got.contains(&row("Sign", "Signing", "/sign/:token", None, ScreenKind::Detail)), "{got:#?}");
        assert!(got.contains(&row("Sign", "Sign complete", "/sign/:token/complete", Some("sign-token"), ScreenKind::Page)), "{got:#?}");
        let detail = map.areas.iter().flat_map(|a| &a.screens).find(|s| s.route == "/t/:teamUrl/documents/:id").expect("detail");
        assert_eq!(detail.journeys.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["signs a document"], "one journey, visited by route");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn next_route_groups_become_areas_and_redirects_drop_out() {
        let d = fixture(
            "taxonomy",
            &[
                ("package.json", r#"{"dependencies":{"next":"14"}}"#),
                ("app/(marketing)/page.tsx", PAGE),
                ("app/(marketing)/blog/page.tsx", PAGE),
                ("app/(marketing)/blog/[...slug]/page.tsx", PAGE),
                ("app/(marketing)/pricing/page.tsx", PAGE),
                ("app/(auth)/login/page.tsx", PAGE),
                ("app/(auth)/register/page.tsx", PAGE),
                ("app/(dashboard)/dashboard/page.tsx", PAGE),
                ("app/(dashboard)/dashboard/billing/page.tsx", PAGE),
                ("app/(dashboard)/dashboard/settings/page.tsx", PAGE),
                ("app/(editor)/editor/[postId]/page.tsx", PAGE),
                ("app/(redirects)/stats/page.tsx", "export default async function P() { await redirectToEmailAccountPath('/stats') }"),
                ("app/old/page.tsx", "import { redirect } from 'next/navigation'; export default function P() { redirect('/new') }"),
                ("app/api/users/route.ts", "export const GET = () => {}"),
                ("app/@modal/(.)photo/[id]/page.tsx", PAGE),
            ],
        );
        let got = rows(&draft(&d, None, &ScanScope::default()));
        assert_eq!(
            got,
            vec![
                row("Blog", "Blog", "/blog", None, ScreenKind::Page),
                row("Blog", "Blog page", "/blog/[...slug]", Some("blog"), ScreenKind::Detail),
                row("Dashboard", "Dashboard", "/dashboard", None, ScreenKind::Page),
                row("Dashboard", "Billing", "/dashboard/billing", None, ScreenKind::Page),
                row("Dashboard", "Settings", "/dashboard/settings", None, ScreenKind::Page),
                row("Editor", "Post", "/editor/[postId]", None, ScreenKind::Detail),
                row("Marketing", "Home", "/", None, ScreenKind::Page),
                row("Marketing", "Pricing", "/pricing", None, ScreenKind::Page),
                row("Sign in", "Login", "/login", None, ScreenKind::Page),
                row("Sign in", "Register", "/register", None, ScreenKind::Page),
            ]
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_expo_app_like_obytes_groups_its_tabs() {
        let layout = "<Tabs><Tabs.Screen name=\"index\" options={{ title: 'Feed' }} /><Tabs.Screen name=\"style\" options={{ title: 'Style' }} /><Tabs.Screen name=\"settings\" options={{ title: 'Settings' }} /></Tabs>";
        let d = fixture(
            "obytes",
            &[
                ("package.json", r#"{"dependencies":{"expo-router":"4"}}"#),
                ("src/app/_layout.tsx", "<Stack><Stack.Screen name=\"feed/add-post\" options={{ presentation: 'modal' }} /></Stack>"),
                ("src/app/(app)/_layout.tsx", layout),
                ("src/app/(app)/index.tsx", PAGE),
                ("src/app/(app)/style.tsx", PAGE),
                ("src/app/(app)/settings.tsx", PAGE),
                ("src/app/feed/[id].tsx", "export default function Post() { return <View/> }"),
                ("src/app/feed/add-post.tsx", PAGE),
                ("src/app/login.tsx", PAGE),
                ("src/app/onboarding.tsx", PAGE),
                ("src/app/[...messing].tsx", PAGE),
                ("src/app/+html.tsx", PAGE),
                ("src/features/feed/post.tsx", "export function PostCard() {}"),
                ("src/app/feed/[id].test.tsx", "import P from './[id]'; it('shows the post', () => {})"),
            ],
        );
        let got = rows(&draft(&d, None, &ScanScope::default()));
        assert_eq!(
            got,
            vec![
                row("Tabs", "Feed", "/", None, ScreenKind::Tab),
                row("Tabs", "Settings", "/settings", None, ScreenKind::Tab),
                row("Tabs", "Style", "/style", None, ScreenKind::Tab),
                row("Feed", "Post", "/feed/[id]", None, ScreenKind::Detail),
                row("Feed", "Add post", "/feed/add-post", None, ScreenKind::Modal),
                row("Sign in", "Login", "/login", None, ScreenKind::Page),
                row("Sign in", "Onboarding", "/onboarding", None, ScreenKind::Page),
            ]
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn one_screen_areas_fold_into_groups_people_expect() {
        let mut files = vec![("mobile/package.json", r#"{"dependencies":{"expo-router":"6"}}"#), ("mobile/src/app/(tabs)/_layout.tsx", "<Tabs />")];
        let screens = ["(tabs)/index", "(tabs)/history", "(tabs)/stats", "(tabs)/settings", "add", "budget", "budget-setup", "categories/index", "invest/index", "invest/allocation", "legal/terms", "login", "missions/index", "onboarding", "payment-methods", "profile", "recurring/index", "transaction/[id]", "transaction/history"];
        let paths: Vec<String> = screens.iter().map(|s| format!("mobile/src/app/{s}.tsx")).collect();
        for p in &paths {
            files.push((p.as_str(), PAGE));
        }
        let d = fixture("pocket", &files);
        let map = draft(&d, None, &ScanScope::default());
        let areas: Vec<(&str, usize)> = map.areas.iter().map(|a| (a.name.as_str(), a.screens.len())).collect();
        assert_eq!(areas, vec![("Tabs", 4), ("Budget", 2), ("Invest", 2), ("Settings", 3), ("Transaction", 2), ("Sign in", 2), ("Other", 4)]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_next_app_like_inbox_zero_stays_small() {
        let mut files: Vec<(String, String)> = vec![("apps/web/package.json".into(), r#"{"dependencies":{"next":"15"}}"#.into()), ("apps/desktop/package.json".into(), "{}".into())];
        for p in ["stats", "mail", "automation", "assistant", "settings", "clean", "debug", "debug/rules", "assistant/rule/[ruleId]", "assistant/rule/create"] {
            files.push((format!("apps/web/app/(app)/[emailAccountId]/{p}/page.tsx"), PAGE.into()));
        }
        files.push(("apps/web/app/(app)/[emailAccountId]/stats/StatsChart.tsx".into(), "export function StatsChart() {}".into()));
        files.push(("apps/web/app/(app)/[emailAccountId]/stats/page.tsx".into(), "import { StatsChart } from './StatsChart'; export default function P() { return <StatsChart/> }".into()));
        for n in 0..60 {
            files.push((format!("apps/web/utils/ai/case{n}.test.ts"), format!("import {{ x }} from '@/utils/id'; it('handles id {n}', () => {{}}); it('handles id {n}', () => {{}})")));
        }
        files.push(("apps/web/utils/id.ts".into(), "export const x = 1".into()));
        files.push(("apps/web/app/(app)/[emailAccountId]/stats/StatsChart.test.tsx".into(), "import { StatsChart } from './StatsChart'; it('draws the chart', () => {})".into()));
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let d = fixture("inbox", &refs);
        let map = draft(&d, Some("pnpm test"), &ScanScope::default());
        let all: Vec<&MapScreen> = map.areas.iter().flat_map(|a| &a.screens).collect();
        assert_eq!(all.len(), 10);
        assert!(map.areas.iter().all(|a| !a.name.contains("Email")), "{:?}", map.areas.iter().map(|a| &a.name).collect::<Vec<_>>());
        let journeys: usize = all.iter().map(|s| s.journeys.len()).sum();
        assert_eq!(journeys, 1, "only the chart's test belongs to a screen");
        let rule = all.iter().find(|s| s.route.ends_with("[ruleId]")).expect("rule");
        assert_eq!((rule.name.as_str(), rule.parent.as_deref()), ("Rule", Some("emailaccountid-assistant")));
        let create = all.iter().find(|s| s.route.ends_with("create")).expect("create");
        assert_eq!(create.name, "Create rule");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn react_router_7_config_routes_are_screens() {
        let d = fixture(
            "rr7",
            &[
                ("package.json", r#"{"dependencies":{"react-router":"7","@react-router/dev":"7"}}"#),
                ("app/routes.ts", r#"import { index, route, prefix } from "@react-router/dev/routes"; export default [index("routes/home.tsx"), route("projects", "routes/projects.tsx"), route("projects/:projectId", "routes/project.tsx"), ...prefix("account", [route("billing", "routes/billing.tsx")])];"#),
                ("app/routes/home.tsx", PAGE),
                ("app/routes/projects.tsx", PAGE),
                ("app/routes/project.tsx", PAGE),
                ("app/routes/billing.tsx", PAGE),
            ],
        );
        let got = rows(&draft(&d, None, &ScanScope::default()));
        assert_eq!(
            got,
            vec![
                row("Home", "Home", "/", None, ScreenKind::Page),
                row("Account", "Billing", "/account/billing", None, ScreenKind::Page),
                row("Projects", "Projects", "/projects", None, ScreenKind::Page),
                row("Projects", "Project", "/projects/:projectId", Some("projects"), ScreenKind::Detail),
            ]
        );
        let _ = fs::remove_dir_all(&d);
    }
}
