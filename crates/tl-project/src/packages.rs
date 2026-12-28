use serde_json::Value;
use std::fs;
use std::path::Path;

pub(crate) fn manifest(dir: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(dir.join("package.json")).ok()?).ok()
}

pub(crate) fn lists(manifest: &Value, package: &str) -> bool {
    ["dependencies", "devDependencies", "optionalDependencies"].iter().any(|k| manifest.get(k).and_then(|d| d.get(package)).is_some())
}

/// Whether a command comes from a package the folder's package.json lists.
pub(crate) fn provides(dir: &Path, tool: &str) -> bool {
    if dir.join("node_modules/.bin").join(tool).exists() {
        return true;
    }
    let package = match tool {
        "tsc" => "typescript",
        "playwright" => "@playwright/test",
        "cucumber-js" => "@cucumber/cucumber",
        "biome" => "@biomejs/biome",
        other => other,
    };
    manifest(dir).is_some_and(|m| lists(&m, package) || lists(&m, tool))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_package_provides_its_command_before_it_is_installed() {
        let d = std::env::temp_dir().join(format!("tl-packages-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        assert!(!provides(&d, "vitest"));
        fs::write(d.join("package.json"), r#"{"devDependencies":{"vitest":"4","typescript":"5"}}"#).expect("w");
        assert!(provides(&d, "vitest") && provides(&d, "tsc"));
        assert!(!provides(&d, "ffmpeg"));
        let _ = fs::remove_dir_all(&d);
    }
}
