use crate::packages::{lists, manifest};
use std::fs;
use std::path::Path;
use tl_core::map::FeatureMap;

const CONFIGS: [&str; 4] = ["playwright.config.ts", "playwright.config.js", "playwright.config.mjs", "playwright.config.mts"];

/// The `testDir` a Playwright config names, relative to the repository.
fn test_dir(config: &str) -> Option<String> {
    let rest = config.split_once("testDir")?.1.trim_start().strip_prefix(':')?.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"' | '`'))?;
    let dir = rest[1..].split(quote).next()?.trim_start_matches("./").trim_matches('/');
    (!dir.is_empty() && !dir.contains("${") && !dir.starts_with("..")).then(|| format!("{dir}/"))
}

/// Whether a Playwright config runs every test again in other browsers beside Chromium. Each needs its own download, and a test that
/// writes would write once per browser.
fn many_browsers(config: &str) -> bool {
    let has = |name: &str| ['\'', '"', '`'].iter().any(|q| config.split("name:").skip(1).any(|rest| rest.trim_start().starts_with(&format!("{q}{name}{q}"))));
    has("chromium") && (has("firefox") || has("webkit"))
}

/// Runs one test file with the runner that owns it, where the project's test command would run every test there is.
pub(crate) struct Runner<'a> {
    repo: &'a Path,
    all: &'a str,
    exec: &'static str,
    unit: bool,
    playwright: bool,
    e2e_dir: Option<String>,
    one_browser: &'static str,
}

impl<'a> Runner<'a> {
    /// Nothing when the command isn't the project's plain `test` script, which is the person's own choice to keep.
    pub fn new(repo: &'a Path, all: &'a str) -> Option<Self> {
        let exec = match all {
            "npm test" => "npx",
            "yarn test" => "yarn",
            "pnpm test" => "pnpm exec",
            "bun run test" => "bunx",
            _ => return None,
        };
        let m = manifest(repo)?;
        let script = m.pointer("/scripts/test").and_then(|s| s.as_str()).unwrap_or_default();
        let unit = !script.contains(['&', ';', '|']) && script.split_whitespace().any(|w| matches!(w, "vitest" | "jest"));
        let playwright = lists(&m, "@playwright/test");
        let config = CONFIGS.iter().find_map(|c| fs::read_to_string(repo.join(c)).ok()).unwrap_or_default();
        let one_browser = if many_browsers(&config) { " --project=chromium" } else { "" };
        Some(Self { repo, all, exec, unit, playwright, e2e_dir: test_dir(&config), one_browser })
    }

    fn in_every_browser(&self, path: &str) -> String {
        format!("{} playwright test {path}", self.exec)
    }

    pub fn command(&self, path: &str) -> String {
        // The runners read the path as a pattern, and the shell splits it.
        if !path.chars().all(|c| c.is_alphanumeric() || matches!(c, '/' | '.' | '-' | '_')) {
            return self.all.into();
        }
        let in_playwright = self.playwright && (self.e2e_dir.as_ref().is_some_and(|d| path.starts_with(d.as_str())) || fs::read_to_string(self.repo.join(path)).is_ok_and(|t| t.contains("@playwright/test")));
        if in_playwright {
            return format!("{}{}", self.in_every_browser(path), self.one_browser);
        }
        match (self.unit, self.all) {
            (false, all) => all.into(),
            (true, "npm test") => format!("npm test -- {path}"),
            (true, all) => format!("{all} {path}"),
        }
    }
}

const BEFORE: &str = "The test in ";
const AFTER: &str = " passes";

pub(crate) fn pass_when(path: &str) -> String {
    format!("{BEFORE}{path}{AFTER}")
}

/// Points the journeys an older draft gave the whole test command, or every browser, at their own test file in one browser.
pub(crate) fn narrow(repo: &Path, map: &mut FeatureMap) {
    let journeys = || map.areas.iter().flat_map(|a| &a.screens).flat_map(|s| &s.journeys);
    let whole = |c: &str| ["npm test", "yarn test", "pnpm test", "bun run test"].into_iter().find(|all| c == *all || Runner::new(repo, all).is_some_and(|r| c.starts_with(&r.in_every_browser(""))));
    let Some(all) = journeys().filter(|j| j.pass_when.starts_with(BEFORE)).filter_map(|j| j.command.as_deref()).find_map(whole) else { return };
    let Some(runner) = Runner::new(repo, all) else { return };
    for j in map.areas.iter_mut().flat_map(|a| &mut a.screens).flat_map(|s| &mut s.journeys) {
        if let Some(path) = j.pass_when.strip_prefix(BEFORE).and_then(|p| p.strip_suffix(AFTER))
            && j.command.as_deref().is_some_and(|c| c == all || c == runner.in_every_browser(path))
        {
            j.command = Some(runner.command(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tl_core::map::{Journey, MapArea, MapScreen};

    #[test]
    fn each_test_file_runs_alone_with_the_runner_that_owns_it() {
        let d = std::env::temp_dir().join(format!("tl-runner-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        let package = |script: &str| fs::write(d.join("package.json"), format!(r#"{{"scripts":{{"test":"{script}"}},"devDependencies":{{"vitest":"4","@playwright/test":"1"}}}}"#)).expect("w");
        package("vitest");
        fs::write(d.join("playwright.config.ts"), "export default defineConfig({ testDir: './tests' })").expect("w");
        let yarn = Runner::new(&d, "yarn test").expect("a runner");
        assert_eq!(yarn.command("src/a.test.ts"), "yarn test src/a.test.ts");
        assert_eq!(yarn.command("tests/login.spec.ts"), "yarn playwright test tests/login.spec.ts");
        assert_eq!(yarn.command("src/[id]/a.test.ts"), "yarn test", "a path the runner would read as a pattern");
        assert_eq!(Runner::new(&d, "npm test").expect("a runner").command("src/a.test.ts"), "npm test -- src/a.test.ts");
        assert!(Runner::new(&d, "make check").is_none());

        let journey = |command: &str, pass_when: &str| Journey { name: "j".into(), command: Some(command.into()), pass_when: pass_when.into(), ..Journey::default() };
        let mut map = FeatureMap { areas: vec![MapArea { name: "A".into(), screens: vec![MapScreen { journeys: vec![journey("yarn test", "The test in src/a.test.ts passes"), journey("yarn test", "The cart is empty")], ..MapScreen::default() }] }] };
        narrow(&d, &mut map);
        let commands: Vec<_> = map.areas[0].screens[0].journeys.iter().map(|j| j.command.clone().unwrap_or_default()).collect();
        assert_eq!(commands, ["yarn test src/a.test.ts", "yarn test"], "a journey someone wrote keeps its command");

        fs::write(d.join("playwright.config.ts"), "defineConfig({ testDir: './tests', projects: [{ name: 'setup' }, { name: 'chromium' }, { name: \"webkit\" }] })").expect("w");
        let mut map = FeatureMap { areas: vec![MapArea { name: "A".into(), screens: vec![MapScreen { journeys: vec![journey("yarn test src/a.test.ts", "The test in src/a.test.ts passes"), journey("yarn playwright test tests/login.spec.ts", "The test in tests/login.spec.ts passes"), journey("yarn playwright test tests/login.spec.ts", "Signs in everywhere")], ..MapScreen::default() }] }] };
        narrow(&d, &mut map);
        let commands: Vec<_> = map.areas[0].screens[0].journeys.iter().map(|j| j.command.clone().unwrap_or_default()).collect();
        assert_eq!(commands, ["yarn test src/a.test.ts", "yarn playwright test tests/login.spec.ts --project=chromium", "yarn playwright test tests/login.spec.ts"]);

        package("lint && vitest");
        assert_eq!(Runner::new(&d, "yarn test").expect("a runner").command("src/a.test.ts"), "yarn test");
        let _ = fs::remove_dir_all(&d);
    }
}
