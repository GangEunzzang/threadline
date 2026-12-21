use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tl_core::{ScanScope, StackHints};

const WEB_DEPS: &[&str] = &["next", "nuxt", "vite", "@angular/core", "astro", "@sveltejs/kit", "vue", "svelte", "react-scripts", "solid-js", "preact", "@remix-run/react", "gatsby"];

fn json(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn has_dep(pkg: &Value, dep: &str) -> bool {
    ["dependencies", "devDependencies"].iter().any(|k| pkg.get(k).and_then(|d| d.get(dep)).is_some())
}

fn text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Array(a) => text(a.first()),
        _ => None,
    }
}

/// Finds a file or folder ending in `suffix` within two levels of `dir`.
fn find_suffix(dir: &Path, suffix: &str, depth: usize) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut dirs = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.ends_with(suffix) {
            return Some(e.path());
        }
        if depth > 1 && e.path().is_dir() && !name.starts_with('.') && !["node_modules", "Pods", "build", "dist", "target"].contains(&name.as_str()) {
            dirs.push(e.path());
        }
    }
    dirs.iter().find_map(|d| find_suffix(d, suffix, depth - 1))
}

fn after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.trim().strip_prefix(key)?.trim_start().trim_start_matches('=').trim();
    let value = rest.trim_end_matches(';').trim().trim_matches(|c| c == '"' || c == '\'');
    (!value.is_empty() && !value.contains('$') && !value.contains(' ')).then_some(value)
}

fn bundle_id(app: &Path) -> Option<String> {
    let project = find_suffix(&app.join("ios"), ".xcodeproj", 2).or_else(|| find_suffix(app, ".xcodeproj", 2))?;
    let pbx = fs::read_to_string(project.join("project.pbxproj")).ok()?;
    pbx.lines().find_map(|l| after(l, "PRODUCT_BUNDLE_IDENTIFIER")).map(String::from)
}

fn android_package(app: &Path) -> Option<String> {
    ["android/app/build.gradle", "android/app/build.gradle.kts", "app/build.gradle", "app/build.gradle.kts"]
        .iter()
        .filter_map(|f| fs::read_to_string(app.join(f)).ok())
        .find_map(|g| g.lines().find_map(|l| after(l, "applicationId")).map(String::from))
}

struct MacApp {
    found: String,
    name: String,
    /// The same project also builds for iOS.
    ios: bool,
}

/// A macOS app: an Xcode project built for `macosx`, or a Swift package with a macOS executable.
fn mac_app(app: &Path) -> Option<MacApp> {
    if let Some(project) = find_suffix(app, ".xcodeproj", 2) {
        let pbx = fs::read_to_string(project.join("project.pbxproj")).unwrap_or_default();
        if pbx.contains("SDKROOT = macosx") {
            let stem = project.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let name = pbx.lines().find_map(|l| after(l, "PRODUCT_NAME")).map(String::from).unwrap_or(stem);
            let found = project.strip_prefix(app).map(|r| r.display().to_string()).unwrap_or_default();
            return Some(MacApp { found, name, ios: pbx.contains("SDKROOT = iphoneos") });
        }
    }
    let swift = fs::read_to_string(app.join("Package.swift")).ok()?;
    if !(swift.contains(".macOS(") && swift.contains("executableTarget")) {
        return None;
    }
    let name = swift.split("executableTarget(").nth(1).and_then(|rest| rest.split('"').nth(1)).map(String::from)?;
    Some(MacApp { found: "Package.swift".into(), name, ios: swift.contains(".iOS(") })
}

#[cfg(test)]
pub fn stacks(repo: &Path, scope: &ScanScope) -> StackHints {
    stacks_at(repo, scope, &repo.join("threadline/journeys/maestro"))
}

/// `flows` is where Threadline's own Maestro flows for this repository are kept.
pub fn stacks_at(repo: &Path, scope: &ScanScope, flows: &Path) -> StackHints {
    let app = scope.app.as_deref().map(|a| repo.join(a)).filter(|p| p.is_dir()).unwrap_or_else(|| repo.to_path_buf());
    let pkg = json(&app.join("package.json")).or_else(|| json(&repo.join("package.json"))).unwrap_or(Value::Null);
    let expo_file = ["app.json", "app.config.json"].iter().find_map(|f| json(&app.join(f)));
    let expo = expo_file.as_ref().map(|v| v.get("expo").unwrap_or(v).clone());
    let is_expo = has_dep(&pkg, "expo") || expo.is_some();
    let is_rn = is_expo || has_dep(&pkg, "react-native");
    let found = |cond: bool, why: &str| cond.then(|| why.to_string());

    let web = WEB_DEPS
        .iter()
        .find(|d| has_dep(&pkg, d))
        .map(|d| format!("package.json · {d}"))
        .or_else(|| found(!is_rn && has_dep(&pkg, "react-dom"), "package.json · react-dom"))
        .or_else(|| found(app.join("index.html").is_file(), "index.html"));
    let mac = mac_app(&app);
    let ios = found(app.join("ios").is_dir(), "ios/")
        .or_else(|| find_suffix(&app, ".xcodeproj", 2).filter(|_| mac.as_ref().is_none_or(|m| m.ios)).map(|p| p.strip_prefix(&app).map(|r| r.display().to_string()).unwrap_or_default()))
        .or_else(|| found(is_expo, "Expo"));
    let android = found(app.join("android").is_dir(), "android/")
        .or_else(|| found(app.join("build.gradle").is_file() || app.join("build.gradle.kts").is_file(), "build.gradle"))
        .or_else(|| found(is_expo, "Expo"));
    let maestro = found(app.join(".maestro").is_dir() || repo.join(".maestro").is_dir(), ".maestro/").or_else(|| found(flows.is_dir(), "threadline/journeys/maestro/"));

    let add_dev = if repo.join("pnpm-lock.yaml").exists() || app.join("pnpm-lock.yaml").exists() {
        "pnpm add -D"
    } else if repo.join("yarn.lock").exists() || app.join("yarn.lock").exists() {
        "yarn add -D"
    } else if repo.join("bun.lockb").exists() || repo.join("bun.lock").exists() {
        "bun add -d"
    } else {
        "npm i -D"
    };

    StackHints {
        web,
        ios,
        android,
        maestro,
        mac: mac.as_ref().map(|m| m.found.clone()),
        mac_app: mac.map(|m| m.name),
        bundle_id: text(expo.as_ref().and_then(|e| e.pointer("/ios/bundleIdentifier"))).or_else(|| bundle_id(&app)),
        package: text(expo.as_ref().and_then(|e| e.pointer("/android/package"))).or_else(|| android_package(&app)),
        scheme: text(expo.as_ref().and_then(|e| e.get("scheme"))),
        add_dev: add_dev.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-stacks-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn finds_mac_apps_from_xcode_projects_and_swift_packages() {
        let dir = repo("mac");
        fs::create_dir_all(dir.join("Shop.xcodeproj")).expect("dir");
        fs::write(dir.join("Shop.xcodeproj/project.pbxproj"), "SDKROOT = macosx;\n\t\tPRODUCT_NAME = \"$(TARGET_NAME)\";\n").expect("w");
        let h = stacks(&dir, &ScanScope::default());
        assert_eq!((h.mac.as_deref(), h.mac_app.as_deref(), h.ios), (Some("Shop.xcodeproj"), Some("Shop"), None));
        let _ = fs::remove_dir_all(&dir);

        let dir = repo("swiftpm");
        fs::write(dir.join("Package.swift"), "let package = Package(name: \"Notes\", platforms: [.macOS(.v14)], targets: [.executableTarget(name: \"NotesApp\")])").expect("w");
        let h = stacks(&dir, &ScanScope::default());
        assert_eq!((h.mac.as_deref(), h.mac_app.as_deref()), (Some("Package.swift"), Some("NotesApp")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_web_apps_and_how_they_add_packages() {
        let dir = repo("web");
        fs::write(dir.join("package.json"), r#"{"devDependencies":{"vite":"6"}}"#).expect("w");
        fs::write(dir.join("pnpm-lock.yaml"), "").expect("w");
        let h = stacks(&dir, &ScanScope::default());
        assert_eq!(h.web.as_deref(), Some("package.json · vite"));
        assert_eq!((h.ios, h.android, h.maestro), (None, None, None));
        assert_eq!(h.add_dev, "pnpm add -D");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_expo_and_native_ids_inside_the_app_folder() {
        let dir = repo("mobile");
        let app = dir.join("mobile");
        fs::create_dir_all(app.join("android/app")).expect("dir");
        fs::create_dir_all(app.join("ios/Shop.xcodeproj")).expect("dir");
        fs::create_dir_all(dir.join(".maestro")).expect("dir");
        fs::write(app.join("package.json"), r#"{"dependencies":{"expo":"52","react-dom":"19"}}"#).expect("w");
        fs::write(app.join("app.json"), r#"{"expo":{"scheme":["shop","x"],"android":{"package":"com.acme.shop"}}}"#).expect("w");
        fs::write(app.join("ios/Shop.xcodeproj/project.pbxproj"), "PRODUCT_BUNDLE_IDENTIFIER = \"$(X)\";\n\t\t\t\tPRODUCT_BUNDLE_IDENTIFIER = com.acme.shop.ios;\n").expect("w");
        let h = stacks(&dir, &ScanScope { app: Some("mobile".into()), ignore: Vec::new(), docs_ignore: Vec::new() });
        assert_eq!(h.web, None, "react-dom in an Expo app isn't a web app");
        assert_eq!(h.ios.as_deref(), Some("ios/"));
        assert_eq!(h.android.as_deref(), Some("android/"));
        assert_eq!(h.maestro.as_deref(), Some(".maestro/"));
        assert_eq!(h.bundle_id.as_deref(), Some("com.acme.shop.ios"));
        assert_eq!(h.package.as_deref(), Some("com.acme.shop"));
        assert_eq!(h.scheme.as_deref(), Some("shop"));
        assert_eq!(h.add_dev, "npm i -D");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_gradle_application_ids() {
        let dir = repo("gradle");
        fs::create_dir_all(dir.join("app")).expect("dir");
        fs::write(dir.join("build.gradle.kts"), "").expect("w");
        fs::write(dir.join("app/build.gradle.kts"), "android {\n  defaultConfig {\n    applicationId = \"com.acme.notes\"\n  }\n}\n").expect("w");
        let h = stacks(&dir, &ScanScope::default());
        assert_eq!(h.android.as_deref(), Some("build.gradle"));
        assert_eq!(h.package.as_deref(), Some("com.acme.notes"));
        let _ = fs::remove_dir_all(&dir);
    }
}
