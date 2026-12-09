use crate::process::{spawn_lines, version};
use crate::usage::time_ms;
use serde_json::Value;
use std::path::{Path, PathBuf};
use tl_core::model::{AgentModels, ModelChoice, ModelOption};
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RunHandle, RunRequest, UsageReading};
use tl_core::usage::{LimitWindow, UsageReport, UsageSource, UsageStatus};

pub struct Codex;

const BIN: &str = "codex";
const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";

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

    fn usage(&self) -> Option<UsageReading> {
        Some(account_usage(&home()))
    }

    fn models(&self) -> AgentModels {
        let cache = std::fs::read_to_string(home().join("models_cache.json")).ok();
        let models = cache.as_deref().map(listed_models).unwrap_or_default();
        let efforts = models.first().map(|m| m.efforts.clone()).unwrap_or_default();
        AgentModels { agent: self.id().into(), models, efforts, fast: false }
    }
}

fn home() -> PathBuf {
    match std::env::var_os("CODEX_HOME").filter(|d| !d.is_empty()) {
        Some(dir) => dir.into(),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".codex"),
    }
}

enum Auth {
    Token { token: String, account: Option<String> },
    ApiKey,
    None,
}

fn auth(home: &Path) -> Auth {
    let Some(v) = std::fs::read_to_string(home.join("auth.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else {
        return if std::env::var_os("OPENAI_API_KEY").is_some_and(|k| !k.is_empty()) { Auth::ApiKey } else { Auth::None };
    };
    if let Some(token) = v.pointer("/tokens/access_token").and_then(Value::as_str).filter(|t| !t.is_empty()) {
        return Auth::Token { token: token.into(), account: v.pointer("/tokens/account_id").and_then(Value::as_str).map(str::to_string) };
    }
    let key = v.get("OPENAI_API_KEY").and_then(Value::as_str).is_some_and(|k| !k.is_empty());
    if key || v.get("auth_mode").and_then(Value::as_str).is_some_and(|m| m.eq_ignore_ascii_case("apikey")) { Auth::ApiKey } else { Auth::None }
}

fn account_usage(home: &Path) -> UsageReading {
    let now = crate::usage::now_ms();
    let failed = |status, detail: Option<String>, retry_after_ms| UsageReading { report: UsageReport::failed("codex", status, detail, now), retry_after_ms };
    let (token, account) = match auth(home) {
        Auth::Token { token, account } => (token, account),
        Auth::ApiKey => return failed(UsageStatus::ApiKey, None, None),
        Auth::None => return failed(UsageStatus::SignedOut, None, None),
    };
    let bearer = format!("Bearer {token}");
    let mut headers = vec![("Authorization", bearer.as_str()), ("User-Agent", "codex-cli")];
    if let Some(account) = &account {
        headers.push(("ChatGPT-Account-Id", account.as_str()));
    }
    let (detail, retry_after_ms) = match crate::usage::get(USAGE_URL, &headers) {
        Ok(r) if r.status == 200 => return UsageReading { report: UsageReport::ok("codex", parse_usage(&r.body), plan(&r.body), UsageSource::Account, now), retry_after_ms: None },
        Ok(r) if r.status == 401 || r.status == 403 => return failed(UsageStatus::Expired, None, None),
        Ok(r) => (crate::usage::error_text(r.status, &r.body), r.retry_after_ms),
        Err(e) => (e, None),
    };
    match last_session_limits(home) {
        Some(windows) => UsageReading { report: UsageReport::ok("codex", windows, None, UsageSource::LastRun, now), retry_after_ms },
        None => failed(UsageStatus::Unavailable, Some(detail), retry_after_ms),
    }
}

fn plan(v: &Value) -> Option<String> {
    let p = v.get("plan_type")?.as_str()?;
    let mut c = p.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn window(w: &Value, minutes_key: &str, reset_key: &str) -> Option<LimitWindow> {
    let used = w.get("used_percent")?.as_f64()?;
    let minutes = match minutes_key {
        "limit_window_seconds" => w.get(minutes_key)?.as_f64()? / 60.0,
        _ => w.get(minutes_key)?.as_f64()?,
    };
    Some(LimitWindow::new(minutes.ceil() as u32, used, w.get(reset_key).and_then(time_ms)))
}

pub(crate) fn parse_usage(v: &Value) -> Vec<LimitWindow> {
    let mut windows: Vec<LimitWindow> = ["primary_window", "secondary_window"]
        .iter()
        .filter_map(|k| v.pointer(&format!("/rate_limit/{k}")))
        .filter_map(|w| window(w, "limit_window_seconds", "reset_at"))
        .collect();
    tl_core::usage::sort(&mut windows);
    windows
}

/// Codex writes its limits into each session's log; the newest one is a reading when the account can't be reached.
fn last_session_limits(home: &Path) -> Option<Vec<LimitWindow>> {
    let newest = newest_file(&home.join("sessions"), 4)?;
    let text = std::fs::read_to_string(newest).ok()?;
    text.lines().rev().filter(|l| l.contains("\"rate_limits\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let limits = v.pointer("/payload/rate_limits").or_else(|| v.get("rate_limits"))?;
        let mut windows: Vec<LimitWindow> = ["primary", "secondary"].iter().filter_map(|k| limits.get(*k)).filter_map(|w| window(w, "window_minutes", "resets_at")).collect();
        tl_core::usage::sort(&mut windows);
        (!windows.is_empty()).then_some(windows)
    })
}

fn newest_file(dir: &Path, depth: u32) -> Option<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for path in entries.into_iter().rev() {
        if path.is_dir() && depth > 0 {
            if let Some(found) = newest_file(&path, depth - 1) {
                return Some(found);
            }
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            return Some(path);
        }
    }
    None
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


    #[test]
    fn reads_the_account_limits() {
        let body = serde_json::json!({
            "plan_type": "pro",
            "rate_limit": {
                "primary_window": {"used_percent": 84, "limit_window_seconds": 604800, "reset_at": 1796887614},
                "secondary_window": {"used_percent": 12, "limit_window_seconds": 18000, "reset_at": 1796800000}
            }
        });
        let w = parse_usage(&body);
        assert_eq!((w[0].kind, w[0].used_percent, w[0].resets_ms), (tl_core::LimitKind::FiveHour, 12.0, Some(1_796_800_000_000)));
        assert_eq!((w[1].kind, w[1].used_percent), (tl_core::LimitKind::Weekly, 84.0));
        assert_eq!(plan(&body).as_deref(), Some("Pro"));
        assert!(parse_usage(&serde_json::json!({"rate_limit": {"primary_window": null}})).is_empty());
    }

    #[test]
    fn falls_back_to_the_newest_session_log() {
        let home = std::env::temp_dir().join(format!("tl-codex-home-{}", std::process::id()));
        let day = home.join("sessions/2026/12/07");
        std::fs::create_dir_all(&day).expect("dirs");
        std::fs::write(day.join("rollout-a.jsonl"), "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"rate_limits\":{\"primary\":{\"used_percent\":65.0,\"window_minutes\":10080,\"resets_at\":1796887614},\"secondary\":null}}}\n").expect("write");
        let w = last_session_limits(&home).expect("limits");
        assert_eq!((w[0].kind, w[0].used_percent, w[0].resets_ms), (tl_core::LimitKind::Weekly, 65.0, Some(1_796_887_614_000)));
        std::fs::write(home.join("auth.json"), r#"{"auth_mode":"apikey","OPENAI_API_KEY":"sk-x","tokens":null}"#).expect("write");
        assert!(matches!(auth(&home), Auth::ApiKey));
        std::fs::write(home.join("auth.json"), r#"{"tokens":{"access_token":"t","account_id":"a"}}"#).expect("write");
        assert!(matches!(auth(&home), Auth::Token { ref account, .. } if account.as_deref() == Some("a")));
        let _ = std::fs::remove_dir_all(&home);
    }
}
