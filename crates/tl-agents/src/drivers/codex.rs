use crate::process::{spawn_lines, version};
use crate::usage::time_ms;
use serde_json::Value;
use std::path::{Path, PathBuf};
use tl_core::account::AccountIdentity;
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RunHandle, RunRequest, SignIn, UsageReading};
use tl_core::usage::{LimitWindow, UsageReport, UsageSource, UsageStatus};

pub struct Codex;

const BIN: &str = "codex";
const HOME_ENV: &str = "CODEX_HOME";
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
        let sandbox: &[&str] = if req.read_only { &["exec", "--sandbox", "read-only", "-"] } else { &["exec", "--full-auto", "-"] };
        let args: Vec<String> = sandbox.iter().map(|s| s.to_string()).collect();
        let env = req.home.as_deref().map(|h| (HOME_ENV, h));
        spawn_lines(BIN, &args, &req.cwd, env, &req.prompt, sink, |line, sink| {
            let text = line.trim();
            if !text.is_empty() {
                sink(AgentEvent::Text(text.to_string()));
            }
            false
        })
    }

    fn usage(&self, home: Option<&Path>) -> Option<UsageReading> {
        Some(account_usage(&home_dir(home)))
    }

    fn identity(&self, home: Option<&Path>) -> AccountIdentity {
        identity(&home_dir(home))
    }

    fn sign_in(&self) -> Option<SignIn> {
        Some(SignIn { env: HOME_ENV, command: "codex login" })
    }

    fn sign_out(&self, home: &Path) {
        crate::accounts::run_quietly(BIN, &["logout"], (HOME_ENV, home));
    }
}

fn home_dir(home: Option<&Path>) -> PathBuf {
    if let Some(dir) = home {
        return dir.to_path_buf();
    }
    match std::env::var_os(HOME_ENV).filter(|d| !d.is_empty()) {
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

/// The email and plan from the sign-in's ID token. Only its public claims are read; no token leaves the file.
fn identity(home: &Path) -> AccountIdentity {
    let claims = std::fs::read_to_string(home.join("auth.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.pointer("/tokens/id_token").and_then(Value::as_str).and_then(crate::accounts::jwt_claims));
    let Some(claims) = claims else { return AccountIdentity::default() };
    let email = claims.get("email").and_then(Value::as_str).map(str::to_string);
    let plan = claims.pointer("/https:~1~1api.openai.com~1auth/chatgpt_plan_type").and_then(|p| plan(&serde_json::json!({ "plan_type": p })));
    AccountIdentity { email, org: None, plan }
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(identity(&home), AccountIdentity::default());
        let id_token = "e30.eyJlbWFpbCI6ImthbmdAd29yay5kZXYiLCJodHRwczovL2FwaS5vcGVuYWkuY29tL2F1dGgiOnsiY2hhdGdwdF9wbGFuX3R5cGUiOiJwbHVzIn19.sig";
        std::fs::write(home.join("auth.json"), format!(r#"{{"tokens":{{"access_token":"t","id_token":"{id_token}"}}}}"#)).expect("write");
        assert_eq!(identity(&home), AccountIdentity { email: Some("kang@work.dev".into()), org: None, plan: Some("Plus".into()) });
        let _ = std::fs::remove_dir_all(&home);
    }
}
