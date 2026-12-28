mod browser;
mod capture;
mod vault;
mod design_system;
mod stacks;

pub use browser::LocalBrowser;
pub use capture::ChromeCaptures;
pub use vault::LocalVault;
pub use design_system::{presets as design_presets, LocalDesignSystems};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tl_core::ports::Project;
use tl_core::{DesignSources, Preview, ScanScope};

const SKIP: &[&str] = &["node_modules", ".git", "target", "dist", "build", ".next", ".threadline", "coverage", "vendor"];
const COMPONENT_DIRS: &[&str] = &["src/components", "src/ui", "src/shared/ui", "components", "app/components", "src/lib/components", "ui"];

pub struct LocalProject {
    records: std::sync::Arc<dyn tl_core::ports::Records>,
}

impl LocalProject {
    pub fn new(records: std::sync::Arc<dyn tl_core::ports::Records>) -> Self {
        Self { records }
    }

    /// A repository path, with `threadline/…` ones looked up where the record is kept.
    fn at(&self, dir: &Path, path: &str) -> PathBuf {
        if tl_core::record::is_record_path(path) { self.records.path(dir, path) } else { dir.join(path) }
    }
}

impl Default for LocalProject {
    fn default() -> Self {
        Self::new(tl_core::ports::in_repo())
    }
}


impl Project for LocalProject {
    fn preview(&self, dir: &Path) -> Option<Preview> {
        preview(dir)
    }

    fn design_sources(&self, dir: &Path, scope: &ScanScope) -> DesignSources {
        design_sources_at(dir, scope, &design_system::default_tokens_css(self.records.as_ref(), dir))
    }

    fn stacks(&self, dir: &Path, scope: &ScanScope) -> tl_core::StackHints {
        stacks::stacks_at(dir, scope, &self.records.path(dir, "threadline/journeys/maestro"))
    }

    fn has_file(&self, dir: &Path, path: &str) -> bool {
        self.at(dir, path).exists()
    }

    fn package_tool(&self, dir: &Path, tool: &str) -> bool {
        packages::provides(dir, tool)
    }

    fn share(&self, from: &Path, to: &Path, link: bool) -> tl_core::ports::PortResult<tl_core::machine::Shared> {
        share(from, to, link)
    }

    fn write_file(&self, dir: &Path, path: &str, body: &str, executable: bool) -> tl_core::ports::PortResult<()> {
        let err = |e: std::io::Error| tl_core::ports::PortError(e.to_string());
        let target = self.at(dir, path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(err)?;
        }
        fs::write(&target, body).map_err(err)?;
        #[cfg(unix)]
        if executable {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).map_err(err)?;
        }
        #[cfg(not(unix))]
        let _ = executable;
        Ok(())
    }
}

fn runner(dir: &Path) -> &'static str {
    if dir.join("pnpm-lock.yaml").exists() {
        "pnpm"
    } else if dir.join("yarn.lock").exists() {
        "yarn"
    } else if dir.join("bun.lockb").exists() || dir.join("bun.lock").exists() {
        "bun run"
    } else {
        "npm run"
    }
}

pub fn preview(dir: &Path) -> Option<Preview> {
    let pkg: Value = serde_json::from_str(&fs::read_to_string(dir.join("package.json")).ok()?).ok()?;
    let script = ["dev", "start", "serve"].into_iter().find(|s| pkg.pointer(&format!("/scripts/{s}")).is_some())?;
    let has = |dep: &str| ["dependencies", "devDependencies"].iter().any(|k| pkg.pointer(&format!("/{k}/{dep}")).is_some());
    let line = pkg.pointer(&format!("/scripts/{script}")).and_then(Value::as_str).unwrap_or_default();
    let named = port_in(line).or_else(|| {
        let file = line.split_whitespace().skip_while(|w| *w != "node").nth(1)?;
        port_in(&fs::read_to_string(dir.join(file)).ok()?)
    });
    let port = if let Some(p) = named {
        p
    } else if has("vite") {
        5173
    } else if has("astro") {
        4321
    } else if has("@angular/core") {
        4200
    } else if has("nuxt") || has("next") || has("react-scripts") {
        3000
    } else {
        8080
    };
    let run = runner(dir);
    let command = format!("{run} {script}");
    Some(Preview { command, url: format!("http://localhost:{port}") })
}

/// A port the start script or the server file it runs names: `--port 4000`, `PORT=4000`, `PORT ?? 4173`, `.listen(8000`.
fn port_in(text: &str) -> Option<u16> {
    const AFTER: [&str; 9] = ["--port=", "--port ", "-p ", "PORT=", "PORT ?? ", "PORT || ", ".listen(", "port: ", "port = "];
    AFTER.iter().find_map(|marker| {
        text.match_indices(marker).find_map(|(i, _)| {
            let digits: String = text[i + marker.len()..].chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u16>().ok().filter(|p| *p >= 1024)
        })
    })
}

pub(crate) fn walk_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !SKIP.contains(&name.as_str()) && !name.starts_with('.') {
                walk_files(&path, depth - 1, out);
            }
        } else {
            out.push(path);
        }
    }
}

/// Files under the app folder (or the whole repository), minus the ignored paths. Paths stay absolute.
pub(crate) fn scan_files(repo: &Path, scope: &ScanScope, depth: usize) -> Vec<PathBuf> {
    let root = scope.app.as_deref().map(|a| repo.join(a)).filter(|p| p.is_dir()).unwrap_or_else(|| repo.to_path_buf());
    let mut files = Vec::new();
    walk_files(&root, depth, &mut files);
    files.retain(|f| f.strip_prefix(repo).map(|r| !scope.ignores(&r.to_string_lossy())).unwrap_or(true));
    files
}

fn defines_tokens(text: &str) -> bool {
    text.matches("--").count() >= 3 && design_system::parse_token_blocks(text).len() >= 3
}

pub fn design_sources(dir: &Path, scope: &ScanScope) -> DesignSources {
    design_sources_at(dir, scope, &design_system::default_tokens_css(&tl_core::ports::InRepo, dir))
}

/// `managed` is the repository's own token file, which may be kept outside it.
pub fn design_sources_at(dir: &Path, scope: &ScanScope, managed: &Path) -> DesignSources {
    let files = scan_files(dir, scope, 5);
    let mut tokens: Vec<String> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "css" || e == "scss"))
        .filter(|p| fs::read_to_string(p).is_ok_and(|t| defines_tokens(&t)))
        .filter_map(|p| p.strip_prefix(dir).ok().map(|r| r.to_string_lossy().into_owned()))
        .collect();
    tokens.sort();
    // Sets Threadline keeps are not token files of the code: only the default one is listed, first.
    tokens.retain(|t| !t.starts_with("threadline/design-sets/") && !t.starts_with("threadline/design-system/"));
    if managed.exists() {
        let shown = managed.strip_prefix(dir).map_or_else(|_| managed.to_string_lossy().into_owned(), |r| r.to_string_lossy().into_owned());
        tokens.retain(|t| *t != shown);
        tokens.insert(0, shown);
    }
    tokens.truncate(8);
    let app = scope.app.as_deref().map(|a| dir.join(a)).filter(|d| d.is_dir());
    let mut libraries = app.as_deref().map(ui_libraries).unwrap_or_default();
    libraries.extend(ui_libraries(dir).into_iter().filter(|l| !libraries.contains(l)).collect::<Vec<_>>());
    libraries.truncate(6);
    let guides = design_guides(dir, &libraries);
    DesignSources { tokens, components: components_dir(dir, scope), libraries, guides }
}

fn component_count(dir: &Path) -> usize {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (stem, ext) = name.rsplit_once('.').unwrap_or((&name, ""));
            ["tsx", "jsx", "vue", "svelte"].contains(&ext) && !stem.contains('.') && stem.starts_with(|c: char| c.is_ascii_uppercase())
        })
        .count()
}

/// The repository root first. In a monorepo (`mobile/`, `web/` …) the package folder with the most components wins.
fn components_dir(dir: &Path, scope: &ScanScope) -> Option<String> {
    if let Some(app) = scope.app.as_deref().filter(|a| dir.join(a).is_dir()) {
        let inner = ScanScope { app: None, ignore: Vec::new(), docs_ignore: Vec::new() };
        return components_dir(&dir.join(app), &inner).map(|d| format!("{app}/{d}"));
    }
    if let Some(d) = COMPONENT_DIRS.iter().find(|d| dir.join(d).is_dir() && !scope.ignores(d)) {
        return Some(d.to_string());
    }
    let mut found: Vec<(usize, String)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !SKIP.contains(&n.as_str()) && !n.starts_with('.') && n != "threadline")
        .flat_map(|p| COMPONENT_DIRS.iter().map(move |d| format!("{p}/{d}")))
        .filter(|rel| dir.join(rel).is_dir() && !scope.ignores(rel))
        .map(|rel| (component_count(&dir.join(&rel)), rel))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().next().map(|(_, rel)| rel)
}

const KNOWN_UI: &[&str] = &[
    "@mui/material", "@mui/joy", "antd", "@chakra-ui/react", "@mantine/core", "react-bootstrap", "bootstrap", "@radix-ui/themes",
    "@headlessui/react", "@nextui-org/react", "@heroui/react", "@fluentui/react-components", "@blueprintjs/core", "primereact",
    "semantic-ui-react", "vuetify", "element-plus", "naive-ui", "quasar", "@angular/material", "devextreme-react", "tailwindcss",
];

/// UI kits in package.json: well-known ones, plus scoped in-house packages named like a UI kit.
fn ui_libraries(dir: &Path) -> Vec<String> {
    let Some(pkg) = fs::read_to_string(dir.join("package.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return Vec::new() };
    let mut names: Vec<String> = ["dependencies", "devDependencies"]
        .iter()
        .filter_map(|k| pkg.get(k).and_then(Value::as_object))
        .flat_map(|deps| deps.keys().cloned())
        .filter(|name| {
            KNOWN_UI.contains(&name.as_str())
                || name.split_once('/').is_some_and(|(scope, part)| {
                    scope.starts_with('@')
                        && !KNOWN_UI.iter().any(|k| k.starts_with(scope))
                        && ["ui", "ui-web", "design-system", "ds", "components", "react-ui", "tokens"].iter().any(|w| part == *w || part.starts_with(&format!("{w}-")))
                })
        })
        .collect();
    names.sort_by_key(|n| (KNOWN_UI.contains(&n.as_str()), n.clone()));
    names.dedup();
    names.truncate(6);
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tl-project-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (f, body) in files {
            let p = d.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, body).expect("write");
        }
        d
    }

    #[test]
    fn finds_the_dev_server() {
        let vite = dir("vite", &[("package.json", r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"6"}}"#), ("pnpm-lock.yaml", "")]);
        assert_eq!(preview(&vite), Some(Preview { command: "pnpm dev".into(), url: "http://localhost:5173".into() }));
        let plain = dir("plain", &[("index.html", "")]);
        assert_eq!(preview(&plain), None);
    }

    #[test]
    fn reads_the_port_the_server_names() {
        let node = dir("node-server", &[("package.json", r#"{"scripts":{"start":"node server.mjs"}}"#), ("server.mjs", "const port = Number(process.env.PORT ?? 4173);\n")]);
        assert_eq!(preview(&node).map(|p| p.url), Some("http://localhost:4173".into()));
        let flag = dir("port-flag", &[("package.json", r#"{"scripts":{"dev":"vite --port 3100"},"devDependencies":{"vite":"6"}}"#)]);
        assert_eq!(preview(&flag).map(|p| p.url), Some("http://localhost:3100".into()));
        assert_eq!(port_in("app.listen(8000, () => {})"), Some(8000));
        assert_eq!(port_in("-p 80"), None, "privileged ports are left to the defaults");
    }

    #[test]
    fn finds_token_files_and_component_folder() {
        let d = dir(
            "design",
            &[
                ("src/styles/tokens.css", ":root {\n  --ink: #111;\n  --line: #eee;\n  --brand: #36c;\n}\n"),
                ("src/app.css", "body { color: var(--ink); }\n"),
                ("node_modules/x/theme.css", ":root{\n--a:1;\n--b:2;\n--c:3;\n}"),
                ("src/components/Button.tsx", "export function Button() {}"),
            ],
        );
        fs::write(d.join("package.json"), r#"{"dependencies":{"@acme/ui-web":"1","@acme/api":"1","@mui/material":"5","react":"19"},"devDependencies":{"tailwindcss":"4"}}"#).expect("write");
        let found = design_sources(&d, &ScanScope::default());
        assert_eq!(found.libraries, vec!["@acme/ui-web", "@mui/material", "tailwindcss"]);
        assert!(found.guides.is_empty());
        fs::create_dir_all(d.join("docs")).expect("docs");
        fs::write(d.join("docs/DESIGN-LANGUAGE.md"), "# rules").expect("write");
        fs::write(d.join("docs/notes.md"), "x").expect("write");
        assert_eq!(design_sources(&d, &ScanScope::default()).guides, vec!["docs/DESIGN-LANGUAGE.md"]);
        assert_eq!(found.tokens, vec!["src/styles/tokens.css".to_string()]);
        assert_eq!(found.components.as_deref(), Some("src/components"));

        fs::create_dir_all(d.join("threadline/design-system")).expect("dir");
        fs::write(d.join("threadline/design-system/tokens.css"), ":root {\n  --a: 1;\n  --b: 2;\n  --c: 3;\n}\n").expect("write");
        assert_eq!(design_sources(&d, &ScanScope::default()).tokens[0], "threadline/design-system/tokens.css", "a forked system comes first for agents");
    }

    #[test]
    fn finds_components_in_the_busiest_monorepo_package() {
        let d = dir(
            "mono",
            &[
                ("web/src/components/Header.vue", ""),
                ("mobile/src/shared/ui/Button.tsx", ""),
                ("mobile/src/shared/ui/Sheet.tsx", ""),
                ("mobile/src/shared/ui/index.ts", ""),
            ],
        );
        assert_eq!(design_sources(&d, &ScanScope::default()).components.as_deref(), Some("mobile/src/shared/ui"));
    }

    #[test]
    fn the_app_folder_and_ignored_paths_limit_the_scan() {
        let d = dir(
            "scoped",
            &[
                ("frontend/src/styles/tokens.css", ":root {\n  --a: 1;\n  --b: 2;\n  --c: 3;\n}\n"),
                ("frontend/src/components/Header.vue", ""),
                ("frontend/src/components/Footer.vue", ""),
                ("frontend/src/components/Nav.vue", ""),
                ("mobile/src/shared/ui/Button.tsx", ""),
                ("mobile/theme.css", ":root {\n  --ink: #111;\n  --line: #eee;\n  --brand: #36c;\n}\n"),
            ],
        );
        let whole = design_sources(&d, &ScanScope::default());
        assert_eq!(whole.components.as_deref(), Some("frontend/src/components"), "the busier package wins without a setting");

        let app = ScanScope { app: Some("mobile".into()), ignore: vec![], docs_ignore: Vec::new() };
        let scoped = design_sources(&d, &app);
        assert_eq!(scoped.tokens, vec!["mobile/theme.css".to_string()]);
        assert_eq!(scoped.components.as_deref(), Some("mobile/src/shared/ui"));

        let ignored = ScanScope { app: None, ignore: vec!["frontend/**".into()], docs_ignore: Vec::new() };
        let rest = design_sources(&d, &ignored);
        assert_eq!(rest.tokens, vec!["mobile/theme.css".to_string()]);
        assert_eq!(rest.components.as_deref(), Some("mobile/src/shared/ui"));
    }
}
mod issues;
pub use issues::Trackers;
pub mod domains;
mod map;

pub use map::LocalMaps;
mod pixels;
mod device_video;
pub use device_video::stream as device_video_stream;
mod runs;
pub use runs::LocalRuns;

fn is_guide(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.ends_with(".MD") && (upper.starts_with("DESIGN") || upper.starts_with("UX-") || upper.starts_with("UI-") || upper.contains("DESIGN-LANGUAGE"))
}

/// DESIGN*.md / UX-*.md at the root, in docs/, and in the docs of the UI kit packages.
fn design_guides(dir: &Path, libraries: &[String]) -> Vec<String> {
    let mut folders: Vec<String> = vec![String::new(), "docs".into()];
    folders.extend(libraries.iter().flat_map(|l| [format!("node_modules/{l}"), format!("node_modules/{l}/docs")]));
    let mut found: Vec<String> = folders
        .iter()
        .flat_map(|f| {
            fs::read_dir(dir.join(f))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| is_guide(n))
                .map(|n| if f.is_empty() { n } else { format!("{f}/{n}") })
                .collect::<Vec<_>>()
        })
        .collect();
    found.sort();
    found.dedup();
    found.truncate(10);
    found
}
mod docs;
pub mod reference;
pub use docs::LocalDocs;

/// APFS clones cost no space until a file changes, so each folder still owns its copy. A link is used when
/// asked, or where cloning isn't possible (another volume, another file system).
fn share(from: &Path, to: &Path, link: bool) -> tl_core::ports::PortResult<tl_core::machine::Shared> {
    use tl_core::machine::Shared;
    let cloned = !link
        && std::process::Command::new("cp").arg("-cR").arg(from).arg(to).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
    if cloned {
        return Ok(Shared::Cloned);
    }
    if to.is_dir() {
        let _ = fs::remove_dir_all(to);
    }
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(from, to);
    #[cfg(not(unix))]
    let linked: std::io::Result<()> = Err(std::io::Error::other("folder links aren't supported here"));
    linked.map(|_| Shared::Linked).map_err(|e| tl_core::ports::PortError(e.to_string()))
}

#[cfg(test)]
mod share_tests {
    use super::*;

    #[test]
    fn a_shared_folder_is_its_own_copy() {
        let root = std::env::temp_dir().join(format!("tl-share-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let from = root.join("repo/node_modules");
        fs::create_dir_all(from.join("left-pad")).expect("test files");
        fs::write(from.join("left-pad/index.js"), "module.exports = 1").expect("test files");
        #[cfg(unix)]
        std::os::unix::fs::symlink("left-pad", from.join("alias")).expect("test files");
        let to = root.join("feature/node_modules");
        fs::create_dir_all(to.parent().expect("test files")).expect("test files");
        let how = share(&from, &to, false).expect("test files");
        assert_eq!(fs::read_to_string(to.join("left-pad/index.js")).expect("test files"), "module.exports = 1");
        if how == tl_core::machine::Shared::Cloned {
            #[cfg(unix)]
            assert_eq!(fs::read_link(to.join("alias")).expect("test files"), Path::new("left-pad"), "links inside stay links");
            fs::write(to.join("left-pad/index.js"), "changed").expect("test files");
            assert_eq!(fs::read_to_string(from.join("left-pad/index.js")).expect("test files"), "module.exports = 1");
        }
        let linked = root.join("other/node_modules");
        fs::create_dir_all(linked.parent().expect("parent")).expect("test files");
        assert_eq!(share(&from, &linked, true).expect("test files"), tl_core::machine::Shared::Linked);
        assert_eq!(fs::read_link(&linked).expect("a link"), from);
        let _ = fs::remove_dir_all(&root);
    }
}
mod files;
mod packages;
pub use files::LocalFiles;
