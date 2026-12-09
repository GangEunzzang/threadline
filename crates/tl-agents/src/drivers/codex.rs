use crate::process::{spawn_lines, version};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tl_core::model::{AgentModels, ModelChoice, ModelOption};
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RunHandle, RunRequest};

pub struct Codex;

const BIN: &str = "codex";

impl AgentDriver for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn label(&self) -> &'static str {
        "Codex"
    }

    fn detect(&self) -> Detection {
        let version = version(BIN, &["--version"]);
        Detection { agent: self.id().into(), label: self.label().into(), installed: version.is_some(), version, live_input: false }
    }

    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        spawn_lines(BIN, &run_args(req.read_only, &req.model), &req.cwd, &req.prompt, sink, |line, sink| {
            let text = line.trim();
            if !text.is_empty() {
                sink(AgentEvent::Text(text.to_string()));
            }
            false
        })
    }

    fn models(&self) -> AgentModels {
        let cache = codex_home().map(|h| h.join("models_cache.json")).and_then(|p| std::fs::read_to_string(p).ok());
        let models = cache.as_deref().map(listed_models).unwrap_or_default();
        let efforts = models.first().map(|m| m.efforts.clone()).unwrap_or_default();
        AgentModels { agent: self.id().into(), models, efforts, fast: false }
    }
}

fn run_args(read_only: bool, choice: &ModelChoice) -> Vec<String> {
    let mut args: Vec<String> = vec!["exec".into()];
    args.extend(if read_only { ["--sandbox", "read-only"].map(String::from).to_vec() } else { vec!["--full-auto".into()] });
    if let Some(model) = &choice.model {
        args.extend(["-m".into(), model.clone()]);
    }
    if let Some(effort) = &choice.effort {
        args.extend(["-c".into(), format!("model_reasoning_effort=\"{effort}\"")]);
    }
    args.push("-".into());
    args
}

fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".codex")))
}

/// The models Codex itself lists in its picker, from the cache it keeps of its model catalog.
fn listed_models(cache: &str) -> Vec<ModelOption> {
    let Ok(v) = serde_json::from_str::<Value>(cache) else { return Vec::new() };
    let Some(models) = v.get("models").and_then(Value::as_array) else { return Vec::new() };
    let mut listed: Vec<(i64, ModelOption)> = models
        .iter()
        .filter(|m| m.get("visibility").and_then(Value::as_str) == Some("list"))
        .filter_map(|m| {
            let id = m.get("slug")?.as_str()?.to_string();
            let label = m.get("display_name").and_then(Value::as_str).unwrap_or(&id).to_string();
            let efforts = m
                .get("supported_reasoning_levels")
                .and_then(Value::as_array)
                .map(|l| l.iter().filter_map(|e| e.get("effort").and_then(Value::as_str).map(str::to_string)).collect())
                .unwrap_or_default();
            let window = m.get("context_window").and_then(Value::as_u64);
            let priority = m.get("priority").and_then(Value::as_i64).unwrap_or(i64::MAX);
            Some((priority, ModelOption { id, label, efforts, context_window: window, fast: false }))
        })
        .collect();
    listed.sort_by_key(|(p, _)| *p);
    listed.into_iter().map(|(_, m)| m).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_and_effort_go_before_the_prompt() {
        let choice = ModelChoice { model: Some("gpt-5-codex".into()), effort: Some("high".into()), fast: false };
        assert_eq!(run_args(false, &choice), ["exec", "--full-auto", "-m", "gpt-5-codex", "-c", "model_reasoning_effort=\"high\"", "-"]);
        assert_eq!(run_args(true, &ModelChoice::default()), ["exec", "--sandbox", "read-only", "-"]);
    }

    #[test]
    fn lists_only_the_models_codex_shows() {
        let cache = r#"{"models":[
            {"slug":"b","display_name":"B","visibility":"list","priority":2,"context_window":272000,"supported_reasoning_levels":[{"effort":"low"},{"effort":"high"}]},
            {"slug":"hidden","visibility":"hide","priority":0},
            {"slug":"a","display_name":"A","visibility":"list","priority":1}
        ]}"#;
        let models = listed_models(cache);
        assert_eq!(models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(models[1].efforts, ["low", "high"]);
        assert_eq!(models[1].context_window, Some(272000));
        assert!(listed_models("not json").is_empty());
    }
}
