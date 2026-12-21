use serde::{Deserialize, Serialize};

/// A command saved in one repository, to run in any of its terminals.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QuickCommand {
    pub id: String,
    pub name: String,
    /// May hold `{branch}`, `{worktree}`, `{feature}`, `{repo}` and `{base}`.
    pub command: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum QuickSource {
    Saved,
    Package,
    Make,
    Just,
}

/// One command the terminal offers: saved by the person, or a script the repository declares.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QuickItem {
    pub id: String,
    pub name: String,
    pub command: String,
    /// `command` with its variables filled in for the feature it was asked for.
    pub run: String,
    pub source: QuickSource,
}

/// What the variables stand for in one feature's folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QuickVars {
    pub branch: String,
    pub worktree: String,
    pub feature: String,
    pub repo: String,
    pub base: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QuickView {
    pub items: Vec<QuickItem>,
    pub vars: QuickVars,
}

pub const VARIABLES: [&str; 5] = ["branch", "worktree", "feature", "repo", "base"];

/// Adds a command once: the same command again keeps the earlier one. None when there's nothing to run.
pub fn add(list: &[QuickCommand], name: Option<&str>, command: &str, id: String) -> Option<Vec<QuickCommand>> {
    let command = command.trim();
    if command.is_empty() {
        return None;
    }
    let mut out = list.to_vec();
    if !out.iter().any(|c| c.command == command) {
        let name = name.map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().take(48).collect()).unwrap_or_else(|| crate::prompts::name_of(command));
        out.push(QuickCommand { id, name, command: command.to_string() });
    }
    Some(out)
}

/// A value as one shell word: left as it is when plain, single-quoted otherwise.
fn word(value: &str) -> String {
    let plain = !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:@%+=,".contains(c));
    if plain { value.to_string() } else { format!("'{}'", value.replace('\'', "'\\''")) }
}

/// Fills `{branch}` and the other variables in; a name that isn't a variable stays as written.
pub fn expand(command: &str, vars: &QuickVars) -> String {
    let mut out = String::with_capacity(command.len());
    let mut rest = command;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let value = after.find('}').and_then(|close| {
            let v = match &after[..close] {
                "branch" => &vars.branch,
                "worktree" => &vars.worktree,
                "feature" => &vars.feature,
                "repo" => &vars.repo,
                "base" => &vars.base,
                _ => return None,
            };
            Some((close, v))
        });
        match value {
            Some((close, v)) => {
                out.push_str(&word(v));
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The `scripts` of a package.json, each run with `runner` (`npm run`, `pnpm`, `yarn`, `bun run`).
pub fn package_scripts(json: &str, runner: &str) -> Vec<(String, String)> {
    let Ok(serde_json::Value::Object(root)) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(serde_json::Value::Object(scripts)) = root.get("scripts") else { return Vec::new() };
    scripts.iter().filter(|(name, body)| is_name(name) && body.is_string()).map(|(name, _)| (name.clone(), format!("{runner} {name}"))).collect()
}

/// How this folder runs package scripts, from the lockfile it keeps.
pub fn runner(has: impl Fn(&str) -> bool) -> &'static str {
    if has("pnpm-lock.yaml") {
        "pnpm"
    } else if has("yarn.lock") {
        "yarn"
    } else if has("bun.lock") || has("bun.lockb") {
        "bun run"
    } else {
        "npm run"
    }
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c))
}

/// Targets a person would run from a Makefile: named ones, not patterns, variables or `.PHONY` itself.
pub fn make_targets(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with(['\t', ' ', '#', '.']) {
            continue;
        }
        let Some((head, rest)) = line.split_once(':') else { continue };
        if rest.starts_with('=') || head.contains(['=', '%', '$', '(']) {
            continue;
        }
        for name in head.split_whitespace() {
            if is_name(name) && !name.contains(':') && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Recipes of a justfile, without private ones (`_name`, `[private]`) and settings.
pub fn just_recipes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut private = false;
    for line in text.lines() {
        if line.starts_with('[') {
            private |= line.contains("private");
            continue;
        }
        if line.starts_with([' ', '\t', '#']) || line.trim().is_empty() || line.contains(":=") {
            continue;
        }
        let hidden = std::mem::take(&mut private);
        let Some((head, _)) = line.split_once(':') else { continue };
        let Some(name) = head.split_whitespace().next().map(|n| n.trim_start_matches('@')) else { continue };
        if hidden || matches!(name, "set" | "export" | "alias" | "import" | "mod") || name.starts_with('_') {
            continue;
        }
        if is_name(name) && !name.contains([':', '.']) && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// Saved commands first, then what the folder declares, each with its variables filled in.
pub fn view(saved: &[QuickCommand], package: &[(String, String)], make: &[String], just: &[String], vars: QuickVars) -> QuickView {
    const EACH: usize = 40;
    let mut items: Vec<QuickItem> = saved.iter().map(|c| QuickItem { id: c.id.clone(), name: c.name.clone(), command: c.command.clone(), run: expand(&c.command, &vars), source: QuickSource::Saved }).collect();
    let detected = |source: QuickSource, prefix: &str, name: &str, command: String| QuickItem { id: format!("{prefix}:{name}"), name: name.to_string(), run: command.clone(), command, source };
    items.extend(package.iter().take(EACH).map(|(name, command)| detected(QuickSource::Package, "package", name, command.clone())));
    items.extend(make.iter().take(EACH).map(|name| detected(QuickSource::Make, "make", name, format!("make {name}"))));
    items.extend(just.iter().take(EACH).map(|name| detected(QuickSource::Just, "just", name, format!("just {name}"))));
    QuickView { items, vars }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> QuickVars {
        QuickVars { branch: "thread/feat-3-gift-cards".into(), worktree: "/Users/ada/My Repos/shop/.threadline/worktrees/FEAT-3".into(), feature: "FEAT-3".into(), repo: "/Users/ada/shop".into(), base: "main".into() }
    }

    #[test]
    fn variables_fill_in_as_single_shell_words() {
        let v = vars();
        assert_eq!(expand("git log {base}..{branch} --oneline", &v), "git log main..thread/feat-3-gift-cards --oneline");
        assert_eq!(expand("ls {worktree}", &v), "ls '/Users/ada/My Repos/shop/.threadline/worktrees/FEAT-3'");
        assert_eq!(expand("echo {feature} {nope} {} ${HOME} {", &v), "echo FEAT-3 {nope} {} ${HOME} {");
        let tricky = QuickVars { branch: "it's; rm -rf ~".into(), ..QuickVars::default() };
        assert_eq!(expand("git switch {branch}", &tricky), "git switch 'it'\\''s; rm -rf ~'");
        assert_eq!(expand("cd {repo}", &QuickVars::default()), "cd ''");
    }

    #[test]
    fn saves_each_command_once() {
        let list = add(&[], None, "  pnpm test --run  ", "q1".into()).expect("adds");
        assert_eq!((list[0].name.as_str(), list[0].command.as_str()), ("pnpm test --run", "pnpm test --run"));
        assert_eq!(add(&list, Some("again"), "pnpm test --run", "q2".into()).expect("same").len(), 1);
        let named = add(&list, Some(" Log "), "git log {base}..{branch}", "q3".into()).expect("adds");
        assert_eq!(named[1].name, "Log");
        assert!(add(&list, Some("x"), "  ", "q4".into()).is_none());
    }

    #[test]
    fn reads_scripts_targets_and_recipes() {
        let pkg = r#"{ "name": "shop", "scripts": { "dev": "vite", "test:unit": "vitest run", "bad name": "x", "n": 3 } }"#;
        assert_eq!(package_scripts(pkg, "pnpm"), vec![("dev".to_string(), "pnpm dev".to_string()), ("test:unit".to_string(), "pnpm test:unit".to_string())]);
        assert!(package_scripts("not json", "npm run").is_empty());
        assert_eq!(runner(|f| f == "yarn.lock"), "yarn");
        assert_eq!(runner(|_| false), "npm run");
        let make = "CC := gcc\nVERSION = 1\n.PHONY: build test\nbuild: deps\n\tgo build ./...\ntest lint: build\n\tgo test ./...\n%.o: %.c\n\t$(CC) -c $<\n$(OUT)/x: y\n# note: this\nbuild:\n";
        assert_eq!(make_targets(make), ["build", "test", "lint"]);
        let just = "set shell := [\"bash\", \"-c\"]\nversion := \"1\"\nalias t := test\n# Run tests\ntest *args:\n    cargo test {{args}}\n_private:\n    true\n[private]\nhidden:\n    true\n\nfmt:\n    cargo fmt\n@quiet: fmt\n";
        assert_eq!(just_recipes(just), ["test", "fmt", "quiet"]);
    }

    #[test]
    fn the_view_lists_saved_first_with_variables_filled() {
        let saved = vec![QuickCommand { id: "q1".into(), name: "Log".into(), command: "git log {base}..{branch}".into() }];
        let v = view(&saved, &[("dev".into(), "pnpm dev".into())], &["build".into()], &["fmt".into()], vars());
        let rows: Vec<(&str, &str, QuickSource)> = v.items.iter().map(|i| (i.id.as_str(), i.run.as_str(), i.source)).collect();
        assert_eq!(
            rows,
            [
                ("q1", "git log main..thread/feat-3-gift-cards", QuickSource::Saved),
                ("package:dev", "pnpm dev", QuickSource::Package),
                ("make:build", "make build", QuickSource::Make),
                ("just:fmt", "just fmt", QuickSource::Just),
            ]
        );
        assert_eq!(v.items[0].command, "git log {base}..{branch}");
    }
}
