use std::process::Command;

fn deps_of(krate: &str, metadata: &serde_json::Value) -> Vec<String> {
    metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == krate)
        .and_then(|p| p["dependencies"].as_array())
        .into_iter()
        .flatten()
        .filter(|d| d["kind"].is_null())
        .filter_map(|d| d["name"].as_str())
        .filter(|n| n.starts_with("tl-"))
        .map(str::to_string)
        .collect()
}

#[test]
fn crate_dependencies_point_inward() {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .expect("cargo metadata");
    let metadata: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    let allowed: &[(&str, &[&str])] = &[
        ("tl-core", &[]),
        ("tl-keychain", &[]),
        ("tl-api", &["tl-core"]),
        ("tl-store", &["tl-core"]),
        ("tl-git", &["tl-core"]),
        ("tl-integrations", &["tl-core", "tl-keychain"]),
        ("tl-agents", &["tl-core", "tl-keychain"]),
        ("tl-checks", &["tl-core"]),
        ("tl-project", &["tl-core", "tl-keychain"]),
        ("tl-deploy", &["tl-core"]),
        ("tl-cloud", &["tl-core"]),
        ("tl-computer", &["tl-core"]),
        ("tl-bots", &["tl-core", "tl-integrations", "tl-keychain"]),
        ("tl-app", &["tl-core"]),
        ("tl-testkit", &["tl-core"]),
        ("tl-cli", &["tl-core", "tl-api", "tl-keychain"]),
    ];
    for (krate, ok) in allowed {
        for dep in deps_of(krate, &metadata) {
            assert!(ok.contains(&dep.as_str()), "{krate} must not depend on {dep}");
        }
    }
}
