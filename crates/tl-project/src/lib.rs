mod capture;
mod design_system;

pub use capture::ChromeCaptures;
pub use design_system::{presets as design_presets, LocalDesignSystems};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tl_core::ports::Project;
use tl_core::{DesignSources, Preview};

const SKIP: &[&str] = &["node_modules", ".git", "target", "dist", "build", ".next", ".threadline", "coverage", "vendor"];
const COMPONENT_DIRS: &[&str] = &["src/components", "src/ui", "components", "app/components", "src/lib/components", "ui"];

pub struct LocalProject;

impl Project for LocalProject {
    fn preview(&self, dir: &Path) -> Option<Preview> {
        preview(dir)
    }

    fn design_sources(&self, dir: &Path) -> DesignSources {
        design_sources(dir)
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
    let port = if has("vite") {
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

fn defines_tokens(text: &str) -> bool {
    text.lines().filter(|l| l.trim_start().starts_with("--") && l.contains(':')).count() >= 3
}

pub fn design_sources(dir: &Path) -> DesignSources {
    let mut files = Vec::new();
    walk_files(dir, 5, &mut files);
    let managed = dir.join("threadline/design-system/tokens.css");
    let mut tokens: Vec<String> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "css" || e == "scss"))
        .filter(|p| fs::read_to_string(p).is_ok_and(|t| defines_tokens(&t)))
        .filter_map(|p| p.strip_prefix(dir).ok().map(|r| r.to_string_lossy().into_owned()))
        .collect();
    tokens.sort();
    if managed.exists() {
        tokens.retain(|t| t != "threadline/design-system/tokens.css");
        tokens.insert(0, "threadline/design-system/tokens.css".into());
    }
    tokens.truncate(8);
    let components = COMPONENT_DIRS.iter().find(|d| dir.join(d).is_dir()).map(|d| d.to_string());
    DesignSources { tokens, components, libraries: ui_libraries(dir) }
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
        let found = design_sources(&d);
        assert_eq!(found.libraries, vec!["@acme/ui-web", "@mui/material", "tailwindcss"]);
        assert_eq!(found.tokens, vec!["src/styles/tokens.css".to_string()]);
        assert_eq!(found.components.as_deref(), Some("src/components"));

        fs::create_dir_all(d.join("threadline/design-system")).expect("dir");
        fs::write(d.join("threadline/design-system/tokens.css"), ":root {\n  --a: 1;\n  --b: 2;\n  --c: 3;\n}\n").expect("write");
        assert_eq!(design_sources(&d).tokens[0], "threadline/design-system/tokens.css", "a forked system comes first for agents");
    }
}
mod issues;
pub use issues::Trackers;
mod map;
pub use map::LocalMaps;
