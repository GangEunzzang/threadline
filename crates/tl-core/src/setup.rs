use crate::ports::Detection;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Preview {
    pub command: String,
    pub url: String,
}

/// Shared by the team through `threadline/config.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RepoConfig {
    /// Where artifacts that couldn't be placed by themselves were filed by hand: `FEAT-3` or `doc:notes/ideas.md` → `screen:<id>` or `kind:<kind>`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub filed: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<Preview>,
    /// Runs once in each new feature folder, e.g. `npm install`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    /// Untracked files (like `.env`) copied from the repository into each new feature folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copy: Vec<String>,
    /// Heavy untracked folders, like `node_modules`, cloned into each new feature folder before the setup command runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<SharedFolder>,
    /// Tool rules agents may use in this repository without asking, e.g. `mcp__pencil`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_tools: Vec<String>,
    /// The folder the app lives in when the repository holds more than one, e.g. `mobile`. Map drafts and design scans look only there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// Paths that map drafts and design scans leave out, e.g. `frontend/**`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignore: Vec<String>,
    /// Paths Docs leaves out on top of `ignore`, e.g. `notes/**`. `!e2e` brings back a folder Docs skips by default (test fixtures and e2e).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs_ignore: Vec<String>,
    /// Terms, banned words and heading case the docs check holds the docs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_style: Option<crate::doc_check::DocStyle>,
    /// Design rules the agent reads before drawing (files or folders, in or outside the repository), e.g. a design system's DESIGN-LANGUAGE.md.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub design_guides: Vec<String>,
    /// Docs keep themselves: after a feature ships an agent drafts changes to the docs it affects, a repository with none gets
    /// starter docs, and docs no rule can place are sorted. On unless the team turns it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_drafts: Option<bool>,
    /// The language generated wiki and reference pages are written in: `en` or `ko`. Unset, it is the language the repository's own docs
    /// are written in, so teammates with different app languages don't rewrite each other's pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_lang: Option<String>,
    /// Look for clean-ups of the map and docs by itself when they change (one read-only agent run each time). Off unless the team turns it on;
    /// **Tidy** asks for the same run by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tidy_auto: bool,
    /// After the agent builds, run the journeys of the screens the feature changed. On unless the team turns it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_runs: Option<bool>,
    /// The map changes only by hand. Unless set, it follows the code: new routes, removed routes and changed screens.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual_map: bool,
    /// When an out-of-date screen's journey fails, an agent updates the journey on its own. Off by default: each one is an agent run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_repair: bool,
    /// No per-feature doc or map changelog is written when features ship.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_feature_docs: bool,
    /// Where per-feature docs go; `docs/features` when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_docs_dir: Option<String>,
    /// How releases are built and deployed: the person's own commands, per environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deploy: Option<crate::release::DeployConfig>,
    /// Prompts that run on a schedule. Whether each one runs is up to each Mac.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automations: Vec<crate::automation::Automation>,
    /// The model each agent starts with in this repository, keyed by agent id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub models: std::collections::BTreeMap<String, crate::model::ModelChoice>,
    /// How hand-made commit messages are drafted, e.g. `feat: {title}\n\n{summary}`. None uses the built-in recipe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_message: Option<String>,
    /// The device map runs drive: the iOS Simulator or an Android emulator or phone. Unset leaves it to the journey command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<crate::android::MobilePlatform>,
    /// Branches are `thread/<id>` only, without the feature title.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain_branches: bool,
}

/// Which part of the repository the map draft and design scans read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScanScope {
    pub app: Option<String>,
    pub ignore: Vec<String>,
    /// Docs only: more paths to leave out, and `!name` for a default-skipped folder to keep.
    pub docs_ignore: Vec<String>,
}

/// A heavy folder given to each new feature folder: cloned (each folder owns its copy) or linked (one folder for all).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SharedFolder {
    pub path: String,
    #[serde(default)]
    pub link: bool,
}

/// Also reads the plain paths the first version wrote.
impl<'de> Deserialize<'de> for SharedFolder {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either {
            Path(String),
            Full {
                path: String,
                #[serde(default)]
                link: bool,
            },
        }
        Ok(match Either::deserialize(d)? {
            Either::Path(path) => SharedFolder { path, link: false },
            Either::Full { path, link } => SharedFolder { path, link },
        })
    }
}

/// A path inside the repository, or none when it is empty, absolute or climbs out with `..`.
pub fn clean_relative(path: &str) -> Option<String> {
    let path = path.trim().trim_end_matches('/');
    let p = std::path::Path::new(path);
    if path.is_empty() || p.is_absolute() || p.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    Some(path.to_string())
}

pub const FEATURE_DOCS: &str = "docs/features";

impl RepoConfig {
    pub fn docs_auto(&self) -> bool {
        self.docs_drafts != Some(false)
    }

    pub fn auto_runs_on(&self) -> bool {
        self.auto_runs != Some(false)
    }

    /// The folder per-feature docs go to, or none when they are turned off.
    pub fn feature_docs(&self) -> Option<String> {
        if self.no_feature_docs {
            return None;
        }
        Some(self.feature_docs_dir.as_deref().and_then(clean_relative).unwrap_or_else(|| FEATURE_DOCS.to_string()))
    }

    pub fn scope(&self) -> ScanScope {
        let app = self.app.as_deref().map(|a| a.trim().trim_matches('/').to_string()).filter(|a| !a.is_empty() && a != ".");
        let clean = |list: &[String]| list.iter().map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).collect();
        ScanScope { app, ignore: clean(&self.ignore), docs_ignore: clean(&self.docs_ignore) }
    }
}

impl ScanScope {
    /// `path` is relative to the repository root. A pattern matches the path itself or anything under it; a trailing `/**` or `/` is the same as none.
    pub fn ignores(&self, path: &str) -> bool {
        matches_any(&self.ignore, path)
    }

    /// Left out of Docs: ignored paths, `docs_ignore` paths, and the default-skipped folders `docs_ignore` doesn't bring back with `!name`.
    pub fn docs_ignores(&self, path: &str, skipped_by_default: &[&str]) -> bool {
        let path = path.trim_start_matches("./");
        let kept = |dir: &str| self.docs_ignore.iter().any(|p| p.strip_prefix('!').map(|k| k.trim().trim_matches('/')) == Some(dir));
        let plain: Vec<String> = self.docs_ignore.iter().filter(|p| !p.starts_with('!')).cloned().collect();
        self.ignores(path) || matches_any(&plain, path) || path.split('/').rev().skip(1).any(|dir| skipped_by_default.contains(&dir) && !kept(dir))
    }
}

/// A pattern matches the path itself or anything under it; a trailing `/**` or `/` is the same as none.
fn matches_any(patterns: &[String], path: &str) -> bool {
    let path = path.trim_start_matches("./");
    patterns.iter().any(|pattern| {
        let prefix = pattern.trim_start_matches("./").trim_end_matches("**").trim_end_matches('/');
        !prefix.is_empty() && (path == prefix || path.starts_with(&format!("{prefix}/")))
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignSources {
    pub tokens: Vec<String>,
    pub components: Option<String>,
    /// UI packages the app's screens are built with, from package.json (e.g. @mui/material, an in-house kit).
    pub libraries: Vec<String>,
    /// Design rule documents found in the repository or its UI kit packages.
    pub guides: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SetupReport {
    pub name: String,
    pub branch: String,
    pub clean: bool,
    pub configured: bool,
    pub config: RepoConfig,
    pub agents: Vec<Detection>,
    pub design: DesignSources,
    pub github_blocked: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_trims_the_app_folder_and_matches_ignored_paths() {
        let config = RepoConfig { app: Some(" mobile/ ".into()), ignore: vec!["frontend/**".into(), " ".into(), "docs/".into()], ..RepoConfig::default() };
        let scope = config.scope();
        assert_eq!(scope.app.as_deref(), Some("mobile"));
        assert_eq!(scope.ignore, vec!["frontend/**".to_string(), "docs/".to_string()]);
        assert!(scope.ignores("frontend/src/App.vue"));
        assert!(scope.ignores("frontend"));
        assert!(scope.ignores("docs/a.md"));
        assert!(!scope.ignores("frontend-old/x.ts"));
        assert!(!scope.ignores("mobile/src/app/index.tsx"));
        assert_eq!(RepoConfig { app: Some(".".into()), ..RepoConfig::default() }.scope().app, None);
        assert_eq!(RepoConfig::default().feature_docs().as_deref(), Some(FEATURE_DOCS));
        assert_eq!(RepoConfig { feature_docs_dir: Some("../x".into()), ..RepoConfig::default() }.feature_docs().as_deref(), Some(FEATURE_DOCS));
        assert_eq!(RepoConfig { feature_docs_dir: Some("notes/".into()), ..RepoConfig::default() }.feature_docs().as_deref(), Some("notes"));
        assert_eq!(RepoConfig { no_feature_docs: true, ..RepoConfig::default() }.feature_docs(), None);
        assert_eq!(clean_relative(" node_modules/ "), Some("node_modules".into()));
        assert_eq!(clean_relative("apps/web/node_modules"), Some("apps/web/node_modules".into()));
        assert_eq!(clean_relative("../elsewhere"), None);
        assert_eq!(clean_relative("/etc"), None);
        assert_eq!(clean_relative("./x"), None);
        let config: RepoConfig = serde_json::from_str(r#"{"shared":["node_modules",{"path":".cache","link":true}]}"#).expect("parses");
        assert_eq!(config.shared, [SharedFolder { path: "node_modules".into(), link: false }, SharedFolder { path: ".cache".into(), link: true }]);
    }
}

/// A folder the repository tracks files in, and how many.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FolderCount {
    pub path: String,
    pub files: u32,
}

/// What a partial checkout can choose from: the repository's size and its folders, top level and inside monorepo containers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RepoLayout {
    pub files: u32,
    /// Big enough that checking out only some folders is worth offering.
    pub large: bool,
    pub folders: Vec<FolderCount>,
    /// Folders to tick at first: the app folder from the repository setup.
    pub suggested: Vec<String>,
}

/// From this many tracked files on, new feature folders offer a partial checkout.
pub const LARGE_REPO_FILES: u32 = 20_000;

/// Folders that usually hold one project per subfolder, so their subfolders are offered too.
const CONTAINERS: &[&str] = &["apps", "packages", "services", "libs", "modules", "crates", "projects", "tools"];

/// Counts tracked `paths` by top-level folder, and by subfolder inside monorepo containers.
pub fn layout_of<'a>(paths: impl IntoIterator<Item = &'a str>, large_from: u32) -> RepoLayout {
    let mut counts: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut files = 0u32;
    for p in paths {
        files += 1;
        let mut parts = p.split('/');
        let (Some(top), Some(second)) = (parts.next(), parts.next()) else { continue };
        *counts.entry(top.to_string()).or_default() += 1;
        if CONTAINERS.contains(&top) && parts.next().is_some() {
            *counts.entry(format!("{top}/{second}")).or_default() += 1;
        }
    }
    let folders = counts.into_iter().map(|(path, files)| FolderCount { path, files }).collect();
    RepoLayout { files, large: files >= large_from, folders, suggested: Vec::new() }
}

/// Folders a partial checkout keeps whatever was picked: Threadline's own record, when the repository has one.
pub fn partial_folders(picked: &[String], layout: &RepoLayout) -> Vec<String> {
    let mut out: Vec<String> = picked.iter().map(|f| f.trim().trim_matches('/').to_string()).filter(|f| !f.is_empty() && !f.contains("..")).collect();
    if !out.is_empty() && layout.folders.iter().any(|f| f.path == "threadline") && !out.iter().any(|f| f == "threadline") {
        out.push("threadline".into());
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn counts_top_folders_and_monorepo_projects() {
        let l = layout_of(["README.md", "apps/web/a.ts", "apps/web/b.ts", "apps/api/c.py", "apps/x.md", "docs/d.md", "threadline/config.json"], 5);
        assert_eq!(l.files, 7);
        assert!(l.large);
        let got: Vec<(&str, u32)> = l.folders.iter().map(|f| (f.path.as_str(), f.files)).collect();
        assert_eq!(got, vec![("apps", 4), ("apps/api", 1), ("apps/web", 2), ("docs", 1), ("threadline", 1)]);
        assert!(!layout_of(["a/b"], 5).large);
    }

    #[test]
    fn a_partial_checkout_keeps_the_record_and_drops_odd_paths() {
        let l = layout_of(["apps/web/a", "threadline/config.json"], 1);
        assert_eq!(partial_folders(&["/apps/web/".into(), "../etc".into(), " ".into()], &l), vec!["apps/web", "threadline"]);
        assert!(partial_folders(&[], &l).is_empty());
        assert_eq!(partial_folders(&["apps/web".into()], &layout_of(["apps/web/a"], 1)), vec!["apps/web"]);
    }
}
