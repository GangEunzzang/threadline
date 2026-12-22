pub mod accounts;
pub mod drivers;
mod process;
pub mod updates;
pub mod sessions;
mod usage;

use std::sync::Arc;
use tl_core::agent_cli::{AgentCliView, AgentOrigin, AgentSpec, InstallSource};
use tl_core::ports::AgentDriver;

pub use accounts::LocalAccounts;
pub use drivers::claude_tools::ClaudeSetup;
pub use drivers::generic::{which, Generic};
pub use process::parse_version;

pub fn builtin(claude: Arc<ClaudeSetup>) -> Vec<Arc<dyn AgentDriver>> {
    vec![Arc::new(drivers::claude_code::ClaudeCode { setup: claude }), Arc::new(drivers::codex::Codex)]
}

/// Ids of the agents with drivers of their own; a custom agent can't take them.
pub const NATIVE: [&str; 2] = ["claude_code", "codex"];

pub fn parse_specs(yaml: &str) -> Result<Vec<AgentSpec>, String> {
    if yaml.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_yaml::from_str(yaml).map_err(|e| e.to_string())
}

pub fn specs_yaml(specs: &[AgentSpec]) -> Result<String, String> {
    serde_yaml::to_string(specs).map_err(|e| e.to_string())
}

/// The agent CLIs that ship with the app, run by the generic driver.
pub fn presets() -> Vec<AgentSpec> {
    parse_specs(include_str!("../presets.yaml")).unwrap_or_default()
}

/// Every agent this Mac can use: the native drivers, the presets, and the person's own, which replace a preset with the same id.
pub fn all(claude: Arc<ClaudeSetup>, custom: &[AgentSpec]) -> Vec<Arc<dyn AgentDriver>> {
    let mut list = builtin(claude);
    for spec in merged(custom) {
        list.push(Arc::new(Generic::new(spec.0)));
    }
    list
}

fn merged(custom: &[AgentSpec]) -> Vec<(AgentSpec, AgentOrigin)> {
    let mut out: Vec<(AgentSpec, AgentOrigin)> = presets().into_iter().map(|s| (s, AgentOrigin::Preset)).collect();
    for spec in custom.iter().filter(|s| !NATIVE.contains(&s.id.as_str())) {
        match out.iter_mut().find(|(s, _)| s.id == spec.id) {
            Some(slot) => *slot = (spec.clone(), AgentOrigin::Custom),
            None => out.push((spec.clone(), AgentOrigin::Custom)),
        }
    }
    out
}

/// What the native drivers are installed and updated from.
pub fn native_source(agent: &str) -> Option<(&'static str, InstallSource, &'static str)> {
    match agent {
        "claude_code" => Some((
            "claude",
            InstallSource {
                npm: Some("@anthropic-ai/claude-code".into()),
                brew: Some("claude-code".into()),
                script: Some("curl -fsSL https://claude.ai/install.sh | bash".into()),
                self_update: vec!["update".into()],
                ..InstallSource::default()
            },
            "https://docs.anthropic.com/en/docs/claude-code",
        )),
        "codex" => Some((
            "codex",
            InstallSource { npm: Some("@openai/codex".into()), brew: Some("codex".into()), ..InstallSource::default() },
            "https://github.com/openai/codex",
        )),
        _ => None,
    }
}

/// Each agent CLI as Settings lists it, with where it was found and how to install it.
pub fn cli_views(drivers: &[Arc<dyn AgentDriver>], custom: &[AgentSpec]) -> Vec<AgentCliView> {
    let generic = merged(custom);
    let presets = presets();
    let views = std::thread::scope(|s| {
        let jobs: Vec<_> = drivers.iter().map(|d| s.spawn(move || d.detect())).collect();
        jobs.into_iter().map(|j| j.join().ok()).collect::<Vec<_>>()
    });
    drivers
        .iter()
        .zip(views)
        .filter_map(|(d, detection)| {
            let detection = detection?;
            let (command, source, docs, origin, spec, note) = match native_source(d.id()) {
                Some((command, source, docs)) => (command.to_string(), source, Some(docs.to_string()), AgentOrigin::Native, None, None),
                None => {
                    let (spec, origin) = generic.iter().find(|(s, _)| s.id == d.id())?.clone();
                    (spec.command.clone(), spec.install.clone(), spec.docs.clone(), origin, Some(spec.clone()), spec.setup_note.clone())
                }
            };
            Some(AgentCliView {
                agent: detection.agent,
                label: detection.label,
                origin,
                path: which(&command).map(|p| p.to_string_lossy().into_owned()),
                command,
                installed: detection.installed,
                version: detection.version,
                install: updates::install_command(&source),
                docs,
                setup_note: note,
                changes_preset: origin == AgentOrigin::Custom && presets.iter().any(|p| p.id == d.id()),
                spec,
            })
        })
        .collect()
}

/// The install source and command name of any agent in the list.
pub fn source_of(agent: &str, custom: &[AgentSpec]) -> Option<(String, InstallSource)> {
    if let Some((command, source, _)) = native_source(agent) {
        return Some((command.to_string(), source));
    }
    merged(custom).into_iter().find(|(s, _)| s.id == agent).map(|(s, _)| (s.command, s.install))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_reads_and_would_run() {
        let presets = presets();
        let ids: Vec<&str> = presets.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["gemini", "opencode", "aider", "cursor", "amp", "qwen", "goose", "copilot", "crush"]);
        for p in &presets {
            assert!(p.problems(&NATIVE).is_empty(), "{}: {:?}", p.id, p.problems(&NATIVE));
            assert!(updates::install_command(&p.install).is_some(), "{} says how to install it", p.id);
            assert!(p.setup_note.is_some() && p.docs.is_some(), "{}", p.id);
        }
    }

    #[test]
    fn only_text_agents_are_marked_as_reading_no_images() {
        let blind: Vec<String> = presets().into_iter().filter(|s| s.images == Some(false)).map(|s| s.id).collect();
        assert_eq!(blind, ["aider"]);
    }

    #[test]
    fn a_custom_entry_replaces_the_preset_with_its_id() {
        let mine = AgentSpec { label: "Gemini (work)".into(), ..presets()[0].clone() };
        let added = AgentSpec { id: "mine".into(), label: "Mine".into(), command: "mine".into(), ..presets()[0].clone() };
        let list = merged(&[mine, added]);
        assert_eq!(list.len(), presets().len() + 1);
        assert_eq!(list[0].0.label, "Gemini (work)");
        assert_eq!(list[0].1, AgentOrigin::Custom);
        assert_eq!(list.last().map(|(s, o)| (s.id.as_str(), *o)), Some(("mine", AgentOrigin::Custom)));
    }

    #[test]
    fn specs_survive_a_round_trip_through_yaml() {
        let yaml = specs_yaml(&presets()).expect("yaml");
        assert_eq!(parse_specs(&yaml).expect("parses"), presets());
        assert_eq!(parse_specs("").expect("empty"), Vec::new());
        assert!(parse_specs("- id: x\n").is_err(), "label and command are required");
    }
}
