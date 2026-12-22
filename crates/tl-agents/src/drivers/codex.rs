use crate::process::{spawn_lines, version};
use crate::usage::time_ms;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tl_core::account::AccountIdentity;
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RunHandle, RunRequest, SignIn, TokenUsage, UsageReading};
use tl_core::model::{AgentModels, ModelOption};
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
        let args = run_args(&req);
        let sessions = home_dir(req.home.as_deref()).join("sessions");
        // `turn.completed` reports the whole thread's tokens, so a resumed run starts from what it already used.
        let before = req
            .resume_session
            .as_deref()
            .and_then(|id| rollout_file(&sessions, id))
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|text| rollout_usage(&text))
            .unwrap_or_default();
        let state = Arc::new(Mutex::new(Turn { offline: !req.read_only && !network(&req), ..Turn::resumed(req.cwd.clone(), before) }));
        let started = Instant::now();
        spawn_lines(BIN, &args, crate::process::Launch::of(&req, HOME_ENV), &req.prompt, sink, move |line, sink| {
            let Ok(mut turn) = state.lock() else { return false };
            let mut done = false;
            for event in turn.read(line) {
                match event {
                    AgentEvent::Finished { ok, summary, cost_usd, .. } => {
                        let rollout = turn.thread.as_deref().and_then(|id| rollout_file(&sessions, id)).and_then(|f| std::fs::read_to_string(f).ok());
                        if let Some(context) = rollout.as_deref().and_then(rollout_context) {
                            sink(context);
                        }
                        let windows = rollout.as_deref().and_then(session_limits);
                        let hit = !ok && summary.as_deref().is_some_and(tl_core::usage::says_limit_hit);
                        if windows.is_some() || hit {
                            sink(AgentEvent::Limits { windows: windows.unwrap_or_default(), hit, resets_ms: None });
                        }
                        done = true;
                        sink(AgentEvent::Finished { ok, summary, duration_ms: started.elapsed().as_millis() as u64, cost_usd });
                    }
                    other => sink(other),
                }
            }
            done
        })
    }

    fn can_resume(&self) -> bool {
        true
    }

    fn sessions(&self, root: &std::path::Path, query: &str) -> Vec<tl_core::session::SessionSummary> {
        crate::sessions::codex_list(root, query)
    }

    fn transcript(&self, id: &str) -> Option<tl_core::session::Transcript> {
        crate::sessions::codex_transcript(id)
    }

    fn transcript_around(&self, id: &str, around: u32) -> Option<tl_core::session::Transcript> {
        crate::sessions::codex_transcript_around(id, Some(around))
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

    /// A thread is its rollout file; Codex finds a copy under another account's `sessions/` and resumes it there.
    fn carry_session(&self, session: &str, from: Option<&Path>, to: Option<&Path>) -> bool {
        if !is_thread_id(session) {
            return false;
        }
        let (from, to) = (home_dir(from).join("sessions"), home_dir(to).join("sessions"));
        if from == to {
            return true;
        }
        match rollout_file(&from, session) {
            Some(file) => file.strip_prefix(&from).is_ok_and(|rel| crate::accounts::copy_if_newer(&file, &to.join(rel))),
            None => rollout_file(&to, session).is_some(),
        }
    }

    fn models(&self) -> AgentModels {
        let cache = std::fs::read_to_string(home_dir(None).join("models_cache.json")).ok();
        let models = cache.as_deref().map(listed_models).unwrap_or_default();
        let efforts = models.first().map(|m| m.efforts.clone()).unwrap_or_default();
        AgentModels { agent: self.id().into(), models, efforts, fast: false }
    }
}

fn is_thread_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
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
    session_limits(&std::fs::read_to_string(newest).ok()?)
}

/// The latest limits a session log recorded.
pub fn session_limits(text: &str) -> Option<Vec<LimitWindow>> {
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
    fn a_thread_moves_to_another_account_folder() {
        let root = std::env::temp_dir().join(format!("tl-codex-move-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        let id = "01a25bdd-5f6f-7ee1-ae54-049ad03b4d3e";
        let day = a.join("sessions/2026/12/10");
        std::fs::create_dir_all(&day).expect("dirs");
        std::fs::write(day.join(format!("rollout-2026-12-10T02-32-44-{id}.jsonl")), "{}\n").expect("write");
        assert!(Codex.carry_session(id, Some(&a), Some(&b)));
        assert!(b.join(format!("sessions/2026/12/10/rollout-2026-12-10T02-32-44-{id}.jsonl")).is_file(), "same place under the other account");
        assert!(Codex.carry_session(id, Some(&b), Some(&b)));
        assert!(!Codex.carry_session("01a25bdd-0000-0000-0000-000000000000", Some(&a), Some(&b)));
        assert!(!Codex.carry_session("../x", Some(&a), Some(&b)));
        let _ = std::fs::remove_dir_all(&root);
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
        let id_token = "e30.eyJlbWFpbCI6ImRldkBleGFtcGxlLmNvbSIsImh0dHBzOi8vYXBpLm9wZW5haS5jb20vYXV0aCI6eyJjaGF0Z3B0X3BsYW5fdHlwZSI6InBsdXMifX0.sig";
        std::fs::write(home.join("auth.json"), format!(r#"{{"tokens":{{"access_token":"t","id_token":"{id_token}"}}}}"#)).expect("write");
        assert_eq!(identity(&home), AccountIdentity { email: Some("dev@example.com".into()), org: None, plan: Some("Plus".into()) });
        let _ = std::fs::remove_dir_all(&home);
    }
}

/// Codex's sandbox stands in for Claude Code's permission modes: spec and design rounds read only,
/// builds write in the feature's folder, and "can run commands" (or allowing [`NETWORK`]) lets commands reach the network.
pub fn run_args(req: &RunRequest) -> Vec<String> {
    let mut args: Vec<String> = vec!["exec".into()];
    if let Some(session) = &req.resume_session {
        args.push("resume".into());
        args.push(session.clone());
    }
    args.extend(["--json", "--skip-git-repo-check"].map(String::from));
    let mode = if req.read_only { "read-only" } else { "workspace-write" };
    let mut config = vec![format!("sandbox_mode=\"{mode}\""), "approval_policy=\"never\"".to_string()];
    if let Some(model) = &req.model.model {
        config.push(format!("model={}", serde_json::to_string(model).unwrap_or_default()));
    }
    if let Some(effort) = &req.model.effort {
        config.push(format!("model_reasoning_effort={}", serde_json::to_string(effort).unwrap_or_default()));
    }
    if !req.read_only {
        config.push(format!("sandbox_workspace_write.network_access={}", network(req)));
        if !req.extra_dirs.is_empty() && req.remote.is_none() {
            let dirs: Vec<String> = req.extra_dirs.iter().map(|d| d.to_string_lossy().into_owned()).collect();
            config.push(format!("sandbox_workspace_write.writable_roots={}", serde_json::to_string(&dirs).unwrap_or_else(|_| "[]".into())));
        }
    }
    for c in config {
        args.push("-c".into());
        args.push(c);
    }
    args.push("-".into());
    args
}

/// The rule that lets a Codex run reach the network, allowed from a refused command in the chat.
pub const NETWORK: &str = "codex:network";

fn network(req: &RunRequest) -> bool {
    req.allow_commands || req.allowed_tools.iter().any(|r| r == NETWORK)
}

/// What the sandbox prints when a command can't reach the network.
const OFFLINE: [&str; 6] = ["Could not resolve host", "ENOTFOUND", "EAI_AGAIN", "getaddrinfo", "Network is unreachable", "nodename nor servname"];

#[derive(Default)]
pub struct Turn {
    cwd: PathBuf,
    thread: Option<String>,
    last_message: Option<String>,
    before: TokenUsage,
    /// The sandbox blocks the network, so a command failing to reach it was refused, not broken.
    offline: bool,
    refused: Vec<AgentEvent>,
}

impl Turn {
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self { cwd: cwd.into(), ..Self::default() }
    }

    /// A turn whose sandbox has no network.
    pub fn offline(cwd: impl Into<PathBuf>) -> Self {
        Self { cwd: cwd.into(), offline: true, ..Self::default() }
    }

    /// A turn on a thread that had already used `before` tokens.
    pub fn resumed(cwd: impl Into<PathBuf>, before: TokenUsage) -> Self {
        Self { cwd: cwd.into(), before, ..Self::default() }
    }

    /// Maps one line of `codex exec --json` to the events Claude Code's driver produces.
    pub fn read(&mut self, line: &str) -> Vec<AgentEvent> {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        match s("type") {
            Some("thread.started") => s("thread_id")
                .map(|id| {
                    self.thread = Some(id.to_string());
                    vec![AgentEvent::Session(id.into())]
                })
                .unwrap_or_default(),
            Some(kind @ ("item.started" | "item.updated" | "item.completed")) => v.get("item").map(|item| self.item(kind, item)).unwrap_or_default(),
            Some("turn.completed") => {
                let total = usage(v.get("usage"));
                let used = TokenUsage {
                    input_tokens: total.input_tokens.saturating_sub(self.before.input_tokens),
                    cached_input_tokens: total.cached_input_tokens.saturating_sub(self.before.cached_input_tokens),
                    output_tokens: total.output_tokens.saturating_sub(self.before.output_tokens),
                };
                let mut events = std::mem::take(&mut self.refused);
                events.push(AgentEvent::Usage(used));
                events.push(AgentEvent::Finished { ok: true, summary: self.last_message.clone(), duration_ms: 0, cost_usd: None });
                events
            }
            Some("turn.failed") => {
                let message = v.pointer("/error/message").and_then(Value::as_str).map(str::to_string);
                let mut events = std::mem::take(&mut self.refused);
                events.push(AgentEvent::Finished { ok: false, summary: message, duration_ms: 0, cost_usd: None });
                events
            }
            _ => Vec::new(),
        }
    }

    fn item(&mut self, phase: &str, item: &Value) -> Vec<AgentEvent> {
        let s = |k: &str| item.get(k).and_then(Value::as_str);
        let tool = |name: &str, target: &str| vec![AgentEvent::Tool { name: name.into(), target: target.chars().take(160).collect() }];
        match (s("type"), phase) {
            (Some("agent_message"), "item.completed") => {
                let text = s("text").unwrap_or_default().trim();
                if text.is_empty() {
                    return Vec::new();
                }
                self.last_message = Some(text.to_string());
                vec![AgentEvent::Text(text.into())]
            }
            (Some("command_execution"), "item.started") => tool("Bash", &unwrap_shell(s("command").unwrap_or_default())),
            (Some("command_execution"), "item.completed") if self.offline && s("status") == Some("failed") => {
                let output = s("aggregated_output").unwrap_or_default();
                if self.refused.is_empty() && OFFLINE.iter().any(|m| output.contains(m)) {
                    let target = unwrap_shell(s("command").unwrap_or_default()).chars().take(160).collect();
                    self.refused.push(AgentEvent::Refused { name: "Bash".into(), target, rule: NETWORK.into() });
                }
                Vec::new()
            }
            (Some("file_change"), "item.completed") if s("status") != Some("failed") => item
                .get("changes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .flat_map(|c| {
                    let name = match c.get("kind").and_then(Value::as_str) {
                        Some("add") => "Write",
                        Some("delete") => "Delete",
                        _ => "Edit",
                    };
                    tool(name, &self.relative(c.get("path").and_then(Value::as_str).unwrap_or_default()))
                })
                .collect(),
            (Some("mcp_tool_call"), "item.started") => tool(&format!("mcp__{}__{}", s("server").unwrap_or("mcp"), s("tool").unwrap_or("tool")), ""),
            (Some("web_search"), "item.completed") => tool("WebSearch", s("query").unwrap_or_default()),
            (Some("todo_list"), _) => {
                let plan = item
                    .get("items")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|t| {
                        let mark = if t.get("completed").and_then(Value::as_bool).unwrap_or(false) { "[x]" } else { "[ ]" };
                        t.get("text").and_then(Value::as_str).map(|text| format!("{mark} {text}"))
                    })
                    .collect::<Vec<_>>();
                let plan = mark_current(plan).join("\n");
                if plan.is_empty() { Vec::new() } else { vec![AgentEvent::Tool { name: "TodoWrite".into(), target: plan }] }
            }
            _ => Vec::new(),
        }
    }

    fn relative(&self, path: &str) -> String {
        Path::new(path).strip_prefix(&self.cwd).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string())
    }
}

/// Codex has no "in progress" mark; the first unfinished step is the one it is on.
fn mark_current(mut plan: Vec<String>) -> Vec<String> {
    if let Some(first) = plan.iter_mut().find(|l| l.starts_with("[ ]")) {
        *first = first.replacen("[ ]", "[~]", 1);
    }
    plan
}

/// `/bin/zsh -lc 'npm test'` reads better as `npm test`.
fn unwrap_shell(command: &str) -> String {
    let Some((shell, rest)) = command.split_once(' ') else { return command.to_string() };
    let is_shell = ["sh", "bash", "zsh"].contains(&shell.rsplit('/').next().unwrap_or(shell));
    let Some(inner) = ["-lc ", "-c "].iter().find_map(|flag| rest.strip_prefix(flag)).filter(|_| is_shell).map(str::trim) else {
        return command.to_string();
    };
    let quoted = |q: char| inner.len() >= 2 && inner.starts_with(q) && inner.ends_with(q);
    if quoted('\'') {
        inner[1..inner.len() - 1].replace("'\\''", "'")
    } else if quoted('"') {
        inner[1..inner.len() - 1].replace("\\\"", "\"").replace("\\$", "$").replace("\\\\", "\\")
    } else {
        inner.to_string()
    }
}

fn usage(v: Option<&Value>) -> TokenUsage {
    let n = |k: &str| v.and_then(|u| u.get(k)).and_then(Value::as_u64).unwrap_or(0);
    TokenUsage { input_tokens: n("input_tokens"), cached_input_tokens: n("cached_input_tokens"), output_tokens: n("output_tokens") }
}

/// Codex keeps each thread in `sessions/YYYY/MM/DD/rollout-…-<thread id>.jsonl`; a resumed thread stays in its first day's file.
fn rollout_file(sessions: &Path, thread: &str) -> Option<PathBuf> {
    let suffix = format!("{thread}.jsonl");
    let sorted = |dir: &Path| -> Vec<PathBuf> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        entries.sort();
        entries.reverse();
        entries
    };
    sorted(sessions)
        .into_iter()
        .flat_map(|year| sorted(&year))
        .flat_map(|month| sorted(&month))
        .take(120)
        .find_map(|day| sorted(&day).into_iter().find(|f| f.file_name().is_some_and(|n| n.to_string_lossy().ends_with(&suffix))))
}

fn last_token_count(text: &str) -> Option<Value> {
    text.lines().rev().filter(|l| l.contains("\"token_count\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        (v.pointer("/payload/type").and_then(Value::as_str) == Some("token_count")).then(|| v["payload"].clone())
    })
}

/// How full the thread's context window was after its last model call.
pub fn rollout_context(text: &str) -> Option<AgentEvent> {
    let info = last_token_count(text)?.get("info")?.clone();
    let last = usage(info.get("last_token_usage"));
    let used = last.input_tokens + last.output_tokens;
    (used > 0).then(|| AgentEvent::Context { used, window: info.get("model_context_window").and_then(Value::as_u64), model: rollout_model(text) })
}

/// The model of the thread's latest turn.
fn rollout_model(text: &str) -> Option<String> {
    text.lines().rev().filter(|l| l.contains("\"turn_context\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        (v.get("type").and_then(Value::as_str) == Some("turn_context")).then(|| v.pointer("/payload/model").and_then(Value::as_str).map(str::to_string)).flatten()
    })
}

pub fn rollout_usage(text: &str) -> Option<TokenUsage> {
    last_token_count(text).map(|p| usage(p.pointer("/info/total_token_usage")))
}

#[cfg(test)]
mod turn_tests {
    use super::*;

    fn req(resume: Option<&str>, read_only: bool, allow_commands: bool) -> RunRequest {
        RunRequest { env: Vec::new(), cwd: "/w".into(), prompt: "hi".into(), resume_session: resume.map(String::from), allow_commands, read_only, extra_dirs: vec!["/tmp/picks".into()], allowed_tools: Vec::new(), model: Default::default(), resume_at: None, fork_session: false, home: None, remote: None }
    }

    #[test]
    fn the_picked_model_and_effort_go_in_as_config() {
        let model = tl_core::ModelChoice { model: Some("gpt-5-codex".into()), effort: Some("high".into()), fast: false };
        let args = run_args(&RunRequest { model, ..req(Some("t-1"), false, true) });
        assert!(args.windows(2).any(|w| w[0] == "-c" && w[1] == "model=\"gpt-5-codex\""));
        assert!(args.windows(2).any(|w| w[0] == "-c" && w[1] == "model_reasoning_effort=\"high\""));
        assert!(!run_args(&req(None, false, true)).iter().any(|a| a.starts_with("model")));
    }

    #[test]
    fn context_comes_from_the_last_model_call() {
        let tail = r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":195146,"output_tokens":363},"last_token_usage":{"input_tokens":50048,"output_tokens":28},"model_context_window":475000}}}"#;
        assert_eq!(rollout_context(tail), Some(AgentEvent::Context { used: 50076, window: Some(475000), model: None }));
        assert_eq!(rollout_context("{}"), None);
        let turn = r#"{"type":"turn_context","payload":{"cwd":"/w","model":"gpt-5-codex"}}"#;
        assert_eq!(rollout_model(&format!("{turn}\n{tail}")).as_deref(), Some("gpt-5-codex"));
    }

    #[test]
    fn sandbox_follows_the_run_and_resume_keeps_the_thread() {
        let build = run_args(&req(None, false, true));
        assert_eq!(&build[..3], ["exec", "--json", "--skip-git-repo-check"]);
        assert!(build.contains(&"sandbox_mode=\"workspace-write\"".to_string()));
        assert!(build.contains(&"sandbox_workspace_write.network_access=true".to_string()));
        assert!(build.contains(&"sandbox_workspace_write.writable_roots=[\"/tmp/picks\"]".to_string()));
        assert_eq!(build.last().map(String::as_str), Some("-"));
        let offline = run_args(&req(None, false, false));
        assert!(offline.contains(&"sandbox_workspace_write.network_access=false".to_string()));
        let allowed = run_args(&RunRequest { allowed_tools: vec![NETWORK.into(), "Bash(curl:*)".into()], ..req(None, false, false) });
        assert!(allowed.contains(&"sandbox_workspace_write.network_access=true".to_string()), "allowing the network from the chat turns it on");
        let review = run_args(&req(Some("t-1"), true, true));
        assert_eq!(&review[..3], ["exec", "resume", "t-1"]);
        assert!(review.contains(&"sandbox_mode=\"read-only\"".to_string()));
        assert!(!review.iter().any(|a| a.starts_with("sandbox_workspace_write")), "read-only runs get no writable folders or network");
    }

    #[test]
    fn shell_wrappers_are_dropped_from_commands() {
        assert_eq!(unwrap_shell("/bin/zsh -lc 'cat calc.py'"), "cat calc.py");
        assert_eq!(unwrap_shell("/bin/zsh -lc \"python3 -c 'x'\""), "python3 -c 'x'");
        assert_eq!(unwrap_shell("ls"), "ls");
        assert_eq!(unwrap_shell(r#"/bin/zsh -lc "node -e \"console.log(1)\"""#), r#"node -e "console.log(1)""#);
        assert_eq!(unwrap_shell(r#"/bin/bash -c 'echo '\''hi'\'''"#), "echo 'hi'");
        assert_eq!(unwrap_shell("python3 -c 'print(1)'"), "python3 -c 'print(1)'", "only a shell wrapper is dropped");
    }

    #[test]
    fn plans_web_searches_and_tool_calls_become_steps() {
        let mut turn = Turn::new("/w");
        let plan = r#"{"type":"item.updated","item":{"id":"i","type":"todo_list","items":[{"text":"Read calc.py","completed":true},{"text":"Fix it","completed":false},{"text":"Test","completed":false}]}}"#;
        assert_eq!(turn.read(plan), vec![AgentEvent::Tool { name: "TodoWrite".into(), target: "[x] Read calc.py\n[~] Fix it\n[ ] Test".into() }]);
        let search = r#"{"type":"item.completed","item":{"id":"s","type":"web_search","query":"codex json"}}"#;
        assert_eq!(turn.read(search), vec![AgentEvent::Tool { name: "WebSearch".into(), target: "codex json".into() }]);
        let mcp = r#"{"type":"item.started","item":{"id":"m","type":"mcp_tool_call","server":"docs","tool":"search","status":"in_progress"}}"#;
        assert_eq!(turn.read(mcp), vec![AgentEvent::Tool { name: "mcp__docs__search".into(), target: String::new() }]);
        assert!(turn.read(r#"{"type":"item.completed","item":{"id":"r","type":"reasoning","text":"thinking"}}"#).is_empty());
        assert!(turn.read("not json").is_empty());
    }
}
