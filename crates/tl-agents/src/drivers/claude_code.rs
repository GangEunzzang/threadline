use super::claude_tools::{allow_rule, ClaudeSetup};
use crate::process::{spawn, version, ChildHandle};
use serde_json::Value;
use std::io::Write;
use std::process::ChildStdin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::model::{AgentModels, ModelChoice, ModelOption};
use crate::usage::time_ms;
use std::path::{Path, PathBuf};
use tl_core::account::AccountIdentity;
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortError, PortResult, RunHandle, RunRequest, SignIn, TokenUsage, UsageReading};
use tl_core::session::{SessionSummary, TaskKind, TaskStatus, Transcript};
use tl_core::usage::{LimitWindow, FIVE_HOURS_MIN, WEEK_MIN};

pub struct ClaudeCode {
    pub setup: Arc<ClaudeSetup>,
}

const BIN: &str = "claude";
const HOME_ENV: &str = "CLAUDE_CONFIG_DIR";
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// Aliases the CLI resolves to the latest model of each family.
const MODELS: [(&str, &str, bool); 4] = [("fable", "Fable", true), ("opus", "Opus", true), ("sonnet", "Sonnet", false), ("haiku", "Haiku", false)];

impl AgentDriver for ClaudeCode {
    fn id(&self) -> &'static str {
        "claude_code"
    }

    fn label(&self) -> &'static str {
        "Claude Code"
    }

    fn detect(&self) -> Detection {
        let version = version(BIN, &["--version"]);
        Detection { agent: self.id().into(), label: self.label().into(), installed: version.is_some(), version, live_input: true }
    }

    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let mut args = run_args(req.allow_commands, req.read_only, &req.allowed_tools);
        // Tool settings and extra folders name paths on this Mac, which a machine elsewhere doesn't have.
        if req.remote.is_none() {
            args.extend(self.setup.args(req.read_only));
        }
        args.extend(model_args(&req.model));
        for dir in req.extra_dirs.iter().filter(|_| req.remote.is_none()) {
            args.push("--add-dir".into());
            args.push(dir.to_string_lossy().into_owned());
        }
        args.extend(resume_args(&req));
        if req.streams_writes() {
            args.push("--include-partial-messages".into());
        }
        let mut drafts = super::drafts::Drafts::default();
        let turns = Arc::new(Mutex::new(Turns::default()));
        let reader = turns.clone();
        let started = Instant::now();
        let mut last_message: Option<String> = None;
        let mut compacting: Option<AgentEvent> = None;
        let mut context = Context::default();
        let mut tools: std::collections::HashMap<String, (String, Option<Value>)> = std::collections::HashMap::new();
        // Refusals are reported as they happen and again in the result; each rule is told once per run.
        let mut told = std::collections::HashSet::new();
        let hold = Arc::new(Mutex::new(Hold::default()));
        let (waiting, ending) = (hold.clone(), hold.clone());
        let outer = sink.clone();
        // The process can end, or go quiet, while a result is held back for helpers; either way the run ends with that result.
        let sink: AgentSink = Arc::new(move |event| match event {
            AgentEvent::Finished { ok, summary, duration_ms, cost_usd } => {
                let Ok(mut h) = ending.lock() else { return };
                if h.ended {
                    return;
                }
                h.ended = true;
                let (ok, summary, cost_usd) = h.held.take().unwrap_or((ok, summary, cost_usd));
                drop(h);
                outer(AgentEvent::Finished { ok, summary, duration_ms, cost_usd });
            }
            other => outer(other),
        });
        let watcher = (sink.clone(), turns.clone());
        let (child, stdin) = spawn(BIN, &args, crate::process::Launch::of(&req, HOME_ENV), sink, move |line, sink| {
            if let Some(summary) = compact_summary(line)
                && let Some(AgentEvent::Compacted { before_tokens, after_tokens, .. }) = compacting.take()
            {
                sink(AgentEvent::Compacted { before_tokens, after_tokens, summary: Some(summary) });
            }
            // Partial messages say nothing the whole message doesn't say again, except what a Write is writing.
            if let Some(piece) = super::drafts::partial(line) {
                if let Some(draft) = drafts.read(&piece) {
                    sink(draft);
                }
                return false;
            }
            if let Some(usage) = context.read(line) {
                sink(usage);
            }
            if is_replay(line) {
                if let Ok(mut t) = reader.lock() {
                    t.replayed = true;
                    t.unread = t.unread.saturating_sub(1);
                }
                // A message sent mid-run is read after this one; a rewind to before it goes back here.
                if let Some(id) = &last_message {
                    sink(AgentEvent::Checkpoint(id.clone()));
                }
                return false;
            }
            if let Some(id) = main_message(line) {
                last_message = Some(id);
            }
            // A resumed session first reports what was left over from its last run (a background command that ended with it) as a result of its own.
            if leftover_result(line) && reader.lock().is_ok_and(|t| !t.replayed) {
                return false;
            }
            tools.extend(tool_uses(line));
            for id in refused(line) {
                let Some((name, input)) = tools.get(&id) else { continue };
                let rule = allow_rule(name, input.as_ref());
                if name != "AskUserQuestion" && told.insert(rule.clone()) {
                    sink(AgentEvent::Refused { name: name.clone(), target: target_of(input.as_ref()), rule });
                }
            }
            let mut done = false;
            if let Ok(mut h) = waiting.lock() {
                h.heard = Instant::now();
            }
            for event in parse_line(line) {
                match event {
                    AgentEvent::Refused { ref rule, .. } if !told.insert(rule.clone()) => {}
                    AgentEvent::Finished { ok, summary, cost_usd, .. } => {
                        if let Some(pending) = compacting.take() {
                            sink(pending);
                        }
                        if let Some(id) = last_message.take() {
                            sink(AgentEvent::Checkpoint(id));
                        }
                        if reader.lock().is_ok_and(|t| t.unread > 0 && t.replayed) {
                            continue;
                        }
                        // Claude Code reports a result each time it goes idle, and again after a background helper wakes it.
                        let watch = match waiting.lock() {
                            Ok(mut h) if !h.open.is_empty() => {
                                h.held = Some((ok, summary.clone(), cost_usd));
                                Some(!std::mem::replace(&mut h.watched, true))
                            }
                            _ => None,
                        };
                        if let Some(first) = watch {
                            if first {
                                watch_hold(waiting.clone(), watcher.0.clone(), watcher.1.clone(), started);
                            }
                            continue;
                        }
                        if let Ok(mut t) = reader.lock() {
                            t.turn_ended();
                        }
                        if let Ok(mut h) = waiting.lock() {
                            h.held = None;
                        }
                        done = true;
                        sink(AgentEvent::Finished { ok, summary, duration_ms: started.elapsed().as_millis() as u64, cost_usd });
                    }
                    AgentEvent::TaskStarted { ref id, .. } => {
                        if let Ok(mut h) = waiting.lock() {
                            h.open.insert(id.clone());
                        }
                        sink(event);
                    }
                    AgentEvent::TaskFinished { ref id, .. } => {
                        if let Ok(mut h) = waiting.lock() {
                            h.open.remove(id);
                        }
                        sink(event);
                    }
                    compacted @ AgentEvent::Compacted { .. } => compacting = Some(compacted),
                    other => sink(other),
                }
            }
            done
        })?;
        let session = Session { child, turns };
        if let Ok(mut t) = session.turns.lock() {
            t.stdin = stdin;
        }
        session.send(&req.prompt)?;
        Ok(Box::new(session))
    }

    fn can_resume(&self) -> bool {
        true
    }

    fn can_rewind(&self) -> bool {
        true
    }

    fn sessions(&self, root: &std::path::Path, query: &str) -> Vec<SessionSummary> {
        crate::sessions::claude_sessions(root, query)
    }

    fn transcript(&self, id: &str) -> Option<Transcript> {
        crate::sessions::claude_transcript(id)
    }

    fn transcript_around(&self, id: &str, around: u32) -> Option<Transcript> {
        crate::sessions::claude_transcript_around(id, Some(around))
    }

    fn saved_sessions(&self, root: &std::path::Path, since_ms: i64) -> Vec<tl_core::session::SavedSession> {
        crate::sessions::claude_saved(root, since_ms)
    }

    fn usage(&self, home: Option<&Path>) -> Option<UsageReading> {
        Some(account_usage(home))
    }

    fn identity(&self, home: Option<&Path>) -> AccountIdentity {
        identity(&account_file(home))
    }

    fn sign_in(&self) -> Option<SignIn> {
        Some(SignIn { env: HOME_ENV, command: "claude auth login" })
    }

    fn carry_session(&self, session: &str, from: Option<&Path>, to: Option<&Path>) -> bool {
        let (from, _) = config_dir(from);
        let (to, _) = config_dir(to);
        crate::accounts::carry_session_file(&from.join("projects"), &to.join("projects"), session)
    }

    fn sign_out(&self, home: &Path) {
        crate::accounts::run_quietly(BIN, &["auth", "logout"], (HOME_ENV, home));
    }

    fn models(&self) -> AgentModels {
        let efforts: Vec<String> = EFFORTS.iter().map(|e| e.to_string()).collect();
        AgentModels {
            agent: self.id().into(),
            models: MODELS
                .iter()
                .map(|(id, label, fast)| ModelOption { id: (*id).into(), label: (*label).into(), efforts: efforts.clone(), context_window: None, fast: *fast })
                .collect(),
            efforts,
            fast: false,
        }
    }
}

/// Claude Code keeps the signed-in person next to its settings: in the config folder when one is set, else in `~/.claude.json`.
fn account_file(home: Option<&Path>) -> PathBuf {
    match home {
        Some(dir) => dir.join(".claude.json"),
        None => match std::env::var_os(HOME_ENV).filter(|d| !d.is_empty()) {
            Some(dir) => PathBuf::from(dir).join(".claude.json"),
            None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude.json"),
        },
    }
}

fn identity(file: &Path) -> AccountIdentity {
    let Some(v) = std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return AccountIdentity::default() };
    let Some(oauth) = v.get("oauthAccount") else { return AccountIdentity::default() };
    let text = |k: &str| oauth.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let email = text("emailAddress");
    // A personal plan's organization is named "<email>'s Organization", which says nothing new.
    let org = text("organizationName").filter(|o| email.as_ref().is_none_or(|e| !o.starts_with(e.as_str())));
    AccountIdentity { email, org, plan: text("planDisplayName") }
}

fn model_args(choice: &ModelChoice) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(model) = &choice.model {
        args.extend(["--model".into(), model.clone()]);
    }
    if let Some(effort) = &choice.effort {
        args.extend(["--effort".into(), effort.clone()]);
    }
    if choice.fast {
        args.extend(["--settings".into(), r#"{"fastMode":true}"#.into()]);
    }
    args
}

/// One hour when the run wrote to the hour-long cache, five minutes when it wrote only to the short one.
fn cache_ttl(usage: &Value) -> Option<u32> {
    let c = usage.get("cache_creation")?;
    let n = |k: &str| c.get(k).and_then(Value::as_u64).unwrap_or(0);
    if n("ephemeral_1h_input_tokens") > 0 {
        Some(3600)
    } else if n("ephemeral_5m_input_tokens") > 0 {
        Some(300)
    } else {
        None
    }
}

/// Context use from the main conversation's replies; subagents keep their own context.
#[derive(Default)]
struct Context {
    used: Option<u64>,
    model: Option<String>,
}

impl Context {
    fn read(&mut self, line: &str) -> Option<AgentEvent> {
        let v: Value = serde_json::from_str(line).ok()?;
        match v.get("type").and_then(Value::as_str)? {
            "assistant" if v.get("parent_tool_use_id").is_none_or(Value::is_null) => {
                let message = v.get("message")?;
                let usage = message.get("usage")?;
                let n = |k: &str| usage.get(k).and_then(Value::as_u64).unwrap_or(0);
                let used = n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens") + n("output_tokens");
                let model = message.get("model").and_then(Value::as_str).map(str::to_string);
                if used == 0 || (self.used == Some(used) && self.model == model) {
                    return None;
                }
                self.used = Some(used);
                self.model = model.clone();
                Some(AgentEvent::Context { used, window: None, model })
            }
            "result" => {
                let used = self.used?;
                let windows = v.get("modelUsage")?.as_object()?;
                let window = self
                    .model
                    .as_ref()
                    .and_then(|m| windows.iter().find(|(k, _)| m.starts_with(k.as_str()) || k.starts_with(m.as_str())))
                    .or_else(|| windows.iter().max_by_key(|(_, u)| u.get("contextWindow").and_then(Value::as_u64).unwrap_or(0)))
                    .and_then(|(_, u)| u.get("contextWindow").and_then(Value::as_u64));
                Some(AgentEvent::Context { used, window, model: self.model.clone() })
            }
            _ => None,
        }
    }
}

/// How long a held result waits with nothing heard from the agent: while helpers run, and once the last one ended.
const HOLD_LIMIT: Duration = Duration::from_secs(600);
const HOLD_SETTLE: Duration = Duration::from_secs(20);

/// A result that came while background helpers were still running. The run is not over until they are,
/// so the result waits for the one that follows them.
struct Hold {
    open: std::collections::HashSet<String>,
    held: Option<(bool, Option<String>, Option<f64>)>,
    heard: Instant,
    watched: bool,
    ended: bool,
}

impl Default for Hold {
    fn default() -> Self {
        Self { open: Default::default(), held: None, heard: Instant::now(), watched: false, ended: false }
    }
}

impl Hold {
    /// True when the held result has waited long enough to stand as the run's end.
    fn overdue(&self, now: Instant) -> bool {
        self.held.is_some() && now.duration_since(self.heard) >= if self.open.is_empty() { HOLD_SETTLE } else { HOLD_LIMIT }
    }
}

fn watch_hold(hold: Arc<Mutex<Hold>>, sink: AgentSink, turns: Arc<Mutex<Turns>>, started: Instant) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let Ok(h) = hold.lock() else { return };
        if h.ended {
            return;
        }
        if h.overdue(Instant::now()) {
            drop(h);
            if let Ok(mut t) = turns.lock() {
                t.stdin = None;
            }
            sink(AgentEvent::Finished { ok: true, summary: None, duration_ms: started.elapsed().as_millis() as u64, cost_usd: None });
            return;
        }
    });
}

/// Messages written to a running session. Claude Code echoes each one back once it reads it,
/// so a result with nothing left unread ends the run, and closing stdin lets the process exit.
#[derive(Default)]
struct Turns {
    stdin: Option<ChildStdin>,
    unread: usize,
    replayed: bool,
}

impl Turns {
    fn turn_ended(&mut self) -> bool {
        if self.unread > 0 && self.replayed {
            return false;
        }
        self.stdin = None;
        true
    }
}

struct Session {
    child: ChildHandle,
    turns: Arc<Mutex<Turns>>,
}

impl RunHandle for Session {
    fn cancel(&self) {
        self.child.cancel();
    }

    fn pid(&self) -> Option<u32> {
        self.child.pid()
    }

    fn send(&self, text: &str) -> PortResult<()> {
        let mut turns = self.turns.lock().map_err(|_| PortError::new("session lock"))?;
        let stdin = turns.stdin.as_mut().ok_or_else(|| PortError::new("the run is ending"))?;
        let line = serde_json::json!({"type": "user", "message": {"role": "user", "content": text}});
        writeln!(stdin, "{line}").and_then(|_| stdin.flush()).map_err(|e| PortError::new(e.to_string()))?;
        turns.unread += 1;
        Ok(())
    }

    fn stop_task(&self, handle: &str) -> PortResult<()> {
        let mut turns = self.turns.lock().map_err(|_| PortError::new("session lock"))?;
        let stdin = turns.stdin.as_mut().ok_or_else(|| PortError::new("the run is ending"))?;
        let line = serde_json::json!({"type": "control_request", "request_id": format!("stop-{handle}"), "request": {"subtype": "stop_task", "task_id": handle}});
        writeln!(stdin, "{line}").and_then(|_| stdin.flush()).map_err(|e| PortError::new(e.to_string()))
    }
}

fn resume_args(req: &RunRequest) -> Vec<String> {
    let Some(session) = &req.resume_session else { return Vec::new() };
    let mut args = vec!["--resume".to_string(), session.clone()];
    if let Some(at) = &req.resume_at {
        args.push("--resume-session-at".into());
        args.push(at.clone());
    }
    if req.fork_session || req.resume_at.is_some() {
        args.push("--fork-session".into());
    }
    args
}

/// The id of a message the main agent wrote, not one of its helpers.
fn main_message(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("type").and_then(Value::as_str) != Some("assistant") || v.get("parent_tool_use_id").is_some_and(|p| !p.is_null()) {
        return None;
    }
    v.get("uuid").and_then(Value::as_str).map(str::to_string)
}

fn leftover_result(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| v.get("type").and_then(Value::as_str) == Some("result") && v.get("num_turns").and_then(Value::as_u64) == Some(0))
}

fn compact_summary(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("type").and_then(Value::as_str) != Some("user") {
        return None;
    }
    let text = v.pointer("/message/content").and_then(Value::as_str)?;
    if !text.starts_with("This session is being continued") {
        return None;
    }
    let body = text.split_once("Summary:").map(|(_, rest)| rest).unwrap_or(text);
    Some(body.trim().chars().take(4000).collect())
}

fn is_replay(line: &str) -> bool {
    serde_json::from_str::<Value>(line)
        .is_ok_and(|v| v.get("type").and_then(Value::as_str) == Some("user") && v.get("isReplay").and_then(Value::as_bool) == Some(true))
}

fn run_args(allow_commands: bool, read_only: bool, allowed: &[String]) -> Vec<String> {
    let mode = if read_only { "plan" } else { "acceptEdits" };
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--replay-user-messages",
        "--verbose",
        "--permission-mode",
        mode,
    ]
    .iter()
        .map(|s| s.to_string())
        .collect();
    if read_only {
        return args;
    }
    let commands = allow_commands.then(|| "Bash".to_string());
    for rule in commands.iter().chain(allowed.iter().filter(|r| !r.trim().is_empty() && !r.starts_with("codex:"))) {
        args.push("--allowedTools".into());
        args.push(rule.clone());
    }
    args
}

pub fn parse_line(line: &str) -> Vec<AgentEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let s = |k: &str| v.get(k).and_then(Value::as_str);
    let helper = v.get("parent_tool_use_id").and_then(Value::as_str);
    match (s("type"), s("subtype")) {
        (Some("system"), Some("init")) => s("session_id").map(|id| vec![AgentEvent::Session(id.into())]).unwrap_or_default(),
        (Some("system"), Some("compact_boundary")) => {
            let meta = v.get("compact_metadata");
            let tokens = |k: &str| meta.and_then(|m| m.get(k)).and_then(Value::as_u64);
            vec![AgentEvent::Compacted { before_tokens: tokens("pre_tokens"), after_tokens: tokens("post_tokens"), summary: None }]
        }
        (Some("system"), Some("task_started")) => {
            let Some(id) = s("tool_use_id").or(s("task_id")) else { return Vec::new() };
            let kind = match s("task_type") {
                Some("local_agent" | "remote_agent") => TaskKind::Agent,
                Some("local_bash") => TaskKind::Shell,
                _ => TaskKind::Other,
            };
            vec![AgentEvent::TaskStarted {
                id: id.into(),
                handle: s("task_id").unwrap_or(id).into(),
                kind,
                name: s("subagent_type").unwrap_or_default().into(),
                description: s("description").unwrap_or_default().into(),
                prompt: s("prompt").unwrap_or_default().chars().take(4000).collect(),
            }]
        }
        (Some("system"), Some("task_notification")) => {
            let Some(id) = s("tool_use_id").or(s("task_id")) else { return Vec::new() };
            let duration_ms = v
                .pointer("/usage/duration_ms")
                .or(v.get("duration_ms"))
                .and_then(|d| d.as_u64().or_else(|| d.as_str().and_then(|s| s.parse().ok())))
                .unwrap_or(0);
            vec![AgentEvent::TaskFinished {
                id: id.into(),
                status: TaskStatus::from_agent(s("status").unwrap_or("")),
                summary: s("summary").map(|t| t.chars().take(4000).collect()),
                duration_ms,
            }]
        }
        (Some("assistant"), _) if helper.is_some() => {
            let id = helper.unwrap_or_default();
            v.pointer("/message/content")
                .and_then(Value::as_array)
                .map(|blocks| {
                    blocks
                        .iter()
                        .filter_map(block_event)
                        .filter_map(|e| match e {
                            AgentEvent::Tool { name, target } => Some(AgentEvent::TaskStep { id: id.into(), tool: name, target }),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default()
        }
        (Some("assistant"), _) => v
            .pointer("/message/content")
            .and_then(Value::as_array)
            .map(|blocks| blocks.iter().filter_map(block_event).collect())
            .unwrap_or_default(),
        (Some("rate_limit_event"), _) => v.get("rate_limit_info").and_then(limit_event).into_iter().collect(),
        (Some("result"), _) => {
            let mut events = refusals(&v);
            if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
                let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
                let cached = n("cache_read_input_tokens");
                if let Some(ttl) = cache_ttl(u) {
                    events.push(AgentEvent::CacheTtl(ttl));
                }
                events.push(AgentEvent::Usage(TokenUsage { input_tokens: n("input_tokens") + n("cache_creation_input_tokens") + cached, cached_input_tokens: cached, output_tokens: n("output_tokens") }));
            }
            events.push(AgentEvent::Finished {
                ok: !v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
                summary: s("result").or_else(|| v.pointer("/errors/0").and_then(Value::as_str)).map(str::to_string),
                duration_ms: v.get("duration_ms").and_then(Value::as_u64).unwrap_or(0),
                cost_usd: v.get("total_cost_usd").and_then(Value::as_f64),
            });
            events
        }
        _ => Vec::new(),
    }
}

fn window_minutes(name: &str) -> Option<(u32, Option<String>)> {
    match name {
        "five_hour" => Some((FIVE_HOURS_MIN, None)),
        "seven_day" => Some((WEEK_MIN, None)),
        other => other.strip_prefix("seven_day_").filter(|m| !m.is_empty() && !m.contains("overage")).map(|m| (WEEK_MIN, Some(title(m)))),
    }
}

fn title(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Claude Code's `rate_limit_event`: use per window as a fraction, and whether the account refused the request.
fn limit_event(info: &Value) -> Option<AgentEvent> {
    let mut windows = Vec::new();
    if let Some(map) = info.get("unifiedWindows").and_then(Value::as_object) {
        for (name, w) in map {
            let (Some((minutes, scope)), Some(used)) = (window_minutes(name), w.get("utilization").and_then(Value::as_f64)) else { continue };
            let mut window = LimitWindow::new(minutes, used * 100.0, w.get("resetsAt").and_then(time_ms));
            window.scope = scope;
            windows.push(window);
        }
    }
    let covered = matches!(info.get("overageStatus").and_then(Value::as_str), Some("allowed" | "allowed_warning"));
    let hit = info.get("status").and_then(Value::as_str) == Some("rejected") && !covered;
    let resets_ms = info.get("resetsAt").and_then(time_ms);
    if hit
        && let Some((minutes, scope)) = info.get("rateLimitType").and_then(Value::as_str).and_then(window_minutes)
        && !windows.iter().any(|w| w.minutes == minutes && w.scope == scope)
    {
        let mut window = LimitWindow::new(minutes, 100.0, resets_ms);
        window.scope = scope;
        windows.push(window);
    }
    tl_core::usage::sort(&mut windows);
    (hit || !windows.is_empty()).then_some(AgentEvent::Limits { windows, hit, resets_ms: if hit { resets_ms } else { None } })
}

/// Tool calls in an assistant line, by id, so a refusal mid-run can say what was refused.
fn tool_uses(line: &str) -> Vec<(String, (String, Option<Value>))> {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    if v.get("type").and_then(Value::as_str) != Some("assistant") {
        return Vec::new();
    }
    v.pointer("/message/content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
        .filter_map(|b| Some((b.get("id")?.as_str()?.to_string(), (b.get("name")?.as_str()?.to_string(), b.get("input").cloned()))))
        .collect()
}

fn refusals(result: &Value) -> Vec<AgentEvent> {
    let mut seen = std::collections::HashSet::new();
    result
        .get("permission_denials")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let name = d.get("tool_name")?.as_str()?.to_string();
            let input = d.get("tool_input");
            let rule = allow_rule(&name, input);
            seen.insert(rule.clone()).then(|| AgentEvent::Refused { target: target_of(input), name, rule })
        })
        .collect()
}

/// Tool calls the permission settings turned down, from a tool-result line.
fn refused(line: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    if v.get("type").and_then(Value::as_str) != Some("user") {
        return Vec::new();
    }
    let mut ids: Vec<String> = v
        .get("tool_result_meta")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|m| m.pointer("/permission_decision/decision").and_then(Value::as_str) == Some("reject"))
        .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    if ids.is_empty() {
        ids = v
            .pointer("/message/content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|b| b.get("is_error").and_then(Value::as_bool) == Some(true))
            .filter(|b| b.get("content").and_then(Value::as_str).is_some_and(|c| c.contains("requires approval") || c.contains("haven't granted")))
            .filter_map(|b| b.get("tool_use_id").and_then(Value::as_str).map(str::to_string))
            .collect();
    }
    ids
}

fn target_of(input: Option<&Value>) -> String {
    ["file_path", "path", "command", "url", "pattern", "query", "description"]
        .iter()
        .find_map(|k| input.and_then(|i| i.get(*k)).and_then(Value::as_str))
        .unwrap_or("")
        .chars()
        .take(160)
        .collect()
}

fn block_event(b: &Value) -> Option<AgentEvent> {
    match b.get("type")?.as_str()? {
        "text" => {
            let text = b.get("text")?.as_str()?.trim();
            (!text.is_empty()).then(|| AgentEvent::Text(text.to_string()))
        }
        "tool_use" => {
            let input = b.get("input");
            let name = b.get("name")?.as_str()?.to_string();
            if name == "AskUserQuestion" {
                let question = input.and_then(|i| i.pointer("/questions/0/question")).and_then(Value::as_str).unwrap_or_default().trim();
                return (!question.is_empty()).then(|| AgentEvent::Asked(question.to_string()));
            }
            if name == "TodoWrite" {
                let plan = input
                    .and_then(|i| i.get("todos"))
                    .and_then(Value::as_array)
                    .map(|todos| {
                        todos
                            .iter()
                            .filter_map(|t| {
                                let mark = match t.get("status").and_then(Value::as_str) {
                                    Some("completed") => "[x]",
                                    Some("in_progress") => "[~]",
                                    _ => "[ ]",
                                };
                                t.get("content").and_then(Value::as_str).map(|c| format!("{mark} {c}"))
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                return Some(AgentEvent::Tool { name, target: plan });
            }
            Some(AgentEvent::Tool { name, target: target_of(input) })
        }
        _ => None,
    }
}

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";

fn config_dir(home: Option<&Path>) -> (std::path::PathBuf, bool) {
    if let Some(dir) = home {
        return (dir.to_path_buf(), true);
    }
    match std::env::var_os(HOME_ENV).filter(|d| !d.is_empty()) {
        Some(dir) => (dir.into(), true),
        None => (std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude"), false),
    }
}

/// Claude Code keeps its sign-in under a keychain name tied to its config folder when one is set,
/// so a custom folder never falls back to the default account.
fn keychain_services(dir: &std::path::Path, custom: bool) -> Vec<String> {
    const BASE: &str = "Claude Code-credentials";
    if !custom {
        return vec![BASE.into()];
    }
    use sha2::Digest;
    let hash = sha2::Sha256::digest(dir.to_string_lossy().as_bytes());
    let short: String = hash.iter().take(4).map(|b| format!("{b:02x}")).collect();
    vec![format!("{BASE}-{short}")]
}

enum Credentials {
    Token { token: String, plan: Option<String> },
    None,
    Denied,
}

fn parse_credentials(json: &str) -> Option<(String, Option<String>)> {
    let v: Value = serde_json::from_str(json).ok()?;
    let oauth = v.get("claudeAiOauth")?;
    let token = oauth.get("accessToken")?.as_str().filter(|t| !t.is_empty())?.to_string();
    Some((token, plan_name(oauth)))
}

fn plan_name(oauth: &Value) -> Option<String> {
    let kind = oauth.get("subscriptionType")?.as_str()?.trim();
    if kind.is_empty() {
        return None;
    }
    let tier = oauth
        .get("rateLimitTier")
        .and_then(Value::as_str)
        .and_then(|t| t.rsplit('_').next())
        .filter(|t| t.len() > 1 && t.ends_with('x') && t[..t.len() - 1].chars().all(|c| c.is_ascii_digit()));
    Some(match tier {
        Some(t) if kind.eq_ignore_ascii_case("max") => format!("Max {t}"),
        _ => title(kind),
    })
}

fn credentials(home: Option<&Path>) -> Credentials {
    let (dir, custom) = config_dir(home);
    let user = std::env::var("USER").unwrap_or_default();
    let mut denied = false;
    for service in keychain_services(&dir, custom) {
        match crate::usage::keychain(&service, &user) {
            crate::usage::Secret::Found(json) => {
                if let Some((token, plan)) = parse_credentials(&json) {
                    return Credentials::Token { token, plan };
                }
            }
            crate::usage::Secret::Denied => denied = true,
            crate::usage::Secret::Missing => {}
        }
    }
    if let Some((token, plan)) = std::fs::read_to_string(dir.join(".credentials.json")).ok().as_deref().and_then(parse_credentials) {
        return Credentials::Token { token, plan };
    }
    if denied { Credentials::Denied } else { Credentials::None }
}

/// Signed in with an API key rather than a Claude plan.
fn uses_api_key(home: Option<&Path>) -> bool {
    if std::env::var_os("ANTHROPIC_API_KEY").is_some_and(|k| !k.is_empty()) {
        return true;
    }
    std::fs::read_to_string(account_file(home))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .is_some_and(|v| v.get("primaryApiKey").and_then(Value::as_str).is_some_and(|k| !k.is_empty()))
}

fn account_usage(home: Option<&Path>) -> UsageReading {
    use tl_core::usage::{UsageReport, UsageSource, UsageStatus};
    let now = crate::usage::now_ms();
    let failed = |status, detail: Option<String>| UsageReading { report: UsageReport::failed("claude_code", status, detail, now), retry_after_ms: None };
    let (token, plan) = match credentials(home) {
        Credentials::Token { token, plan } => (token, plan),
        Credentials::Denied => return failed(UsageStatus::KeychainDenied, None),
        Credentials::None if uses_api_key(home) => return failed(UsageStatus::ApiKey, None),
        Credentials::None => return failed(UsageStatus::SignedOut, None),
    };
    let auth = format!("Bearer {token}");
    let response = match crate::usage::get(USAGE_URL, &[("Authorization", &auth), ("anthropic-beta", "oauth-2025-04-20")]) {
        Ok(r) => r,
        Err(e) => return failed(UsageStatus::Unavailable, Some(e)),
    };
    match response.status {
        200 => UsageReading { report: UsageReport::ok("claude_code", parse_usage(&response.body), plan, UsageSource::Account, now), retry_after_ms: None },
        401 | 403 => failed(UsageStatus::Expired, None),
        status => UsageReading {
            report: UsageReport::failed("claude_code", UsageStatus::Unavailable, Some(crate::usage::error_text(status, &response.body)), now),
            retry_after_ms: response.retry_after_ms,
        },
    }
}

/// The account's limits: the five-hour and weekly windows, then any per-model weekly limits.
pub(crate) fn parse_usage(v: &Value) -> Vec<LimitWindow> {
    let window = |key: &str, minutes: u32| -> Option<LimitWindow> {
        let w = v.get(key)?;
        let used = w.get("utilization").or_else(|| w.get("used_percentage")).and_then(Value::as_f64)?;
        Some(LimitWindow::new(minutes, used, w.get("resets_at").and_then(time_ms)))
    };
    let mut windows = vec![window("five_hour", FIVE_HOURS_MIN).unwrap_or_else(|| LimitWindow::new(FIVE_HOURS_MIN, 0.0, None))];
    windows.extend(window("seven_day", WEEK_MIN));
    for l in v.get("limits").and_then(Value::as_array).into_iter().flatten() {
        if l.get("kind").and_then(Value::as_str) != Some("weekly_scoped") {
            continue;
        }
        let name = l.pointer("/scope/model/display_name").and_then(Value::as_str);
        let used = l.get("percent_precise").or_else(|| l.get("percent")).and_then(Value::as_f64);
        let (Some(name), Some(used)) = (name, used) else { continue };
        let mut w = LimitWindow::new(WEEK_MIN, used, l.get("resets_at").and_then(time_ms));
        w.scope = Some(name.trim().to_string());
        windows.push(w);
    }
    for (key, name) in [("seven_day_opus", "Opus"), ("seven_day_sonnet", "Sonnet")] {
        if windows.iter().any(|w| w.scope.as_deref() == Some(name)) {
            continue;
        }
        if let Some(mut w) = window(key, WEEK_MIN) {
            w.scope = Some(name.into());
            windows.push(w);
        }
    }
    tl_core::usage::sort(&mut windows);
    windows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_waits_while_helpers_run_but_not_for_ever() {
        let now = Instant::now();
        let mut hold = Hold { heard: now, ..Default::default() };
        assert!(!hold.overdue(now + HOLD_LIMIT), "nothing is held");
        hold.open.insert("toolu_1".into());
        hold.held = Some((true, Some("Waiting for the tests.".into()), Some(2.4)));
        assert!(!hold.overdue(now + HOLD_SETTLE), "a helper is still running");
        assert!(hold.overdue(now + HOLD_LIMIT));
        hold.open.clear();
        assert!(!hold.overdue(now + Duration::from_secs(1)), "the agent gets a moment to report what the helper found");
        assert!(hold.overdue(now + HOLD_SETTLE));
    }

    #[test]
    fn reads_the_account_limits() {
        let body = serde_json::json!({
            "five_hour": null,
            "seven_day": {"utilization": 68.0, "resets_at": "2026-12-12T15:00:00.330999+00:00"},
            "seven_day_opus": null,
            "limits": [
                {"kind": "weekly_all", "percent": 68, "resets_at": "2026-12-12T15:00:00+00:00"},
                {"kind": "weekly_scoped", "percent": 48, "percent_precise": 47.2, "resets_at": "2026-12-12T15:00:00+00:00", "scope": {"model": {"display_name": "Fable"}}}
            ]
        });
        let w = parse_usage(&body);
        assert_eq!(w.len(), 3);
        assert_eq!((w[0].kind, w[0].used_percent, w[0].resets_ms), (tl_core::LimitKind::FiveHour, 0.0, None), "no five-hour window yet reads as unused");
        assert_eq!((w[1].kind, w[1].used_percent, w[1].resets_ms), (tl_core::LimitKind::Weekly, 68.0, Some(1_797_087_600_330)));
        assert_eq!((w[2].scope.as_deref(), w[2].used_percent), (Some("Fable"), 47.2));
    }

    #[test]
    fn names_the_plan_and_finds_the_keychain_item() {
        let oauth = serde_json::json!({"subscriptionType": "max", "rateLimitTier": "default_claude_max_20x"});
        assert_eq!(plan_name(&oauth).as_deref(), Some("Max 20x"));
        assert_eq!(plan_name(&serde_json::json!({"subscriptionType": "pro"})).as_deref(), Some("Pro"));
        assert_eq!(keychain_services(std::path::Path::new("/x"), false), vec!["Claude Code-credentials".to_string()]);
        let custom = keychain_services(std::path::Path::new("/Users/me/.claude-work"), true);
        assert!(custom.len() == 1 && custom[0].starts_with("Claude Code-credentials-") && custom[0].len() == "Claude Code-credentials-".len() + 8);
        assert_eq!(parse_credentials(r#"{"claudeAiOauth":{"accessToken":"t","subscriptionType":"pro"}}"#), Some(("t".into(), Some("Pro".into()))));
        assert_eq!(parse_credentials(r#"{"mcpOAuth":{}}"#), None);
    }

    #[test]
    fn reads_who_is_signed_in_without_the_token() {
        let dir = std::env::temp_dir().join(format!("tl-claude-id-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join(".claude.json");
        std::fs::write(&file, r#"{"oauthAccount":{"emailAddress":"me@x.dev","organizationName":"me@x.dev's Organization","planDisplayName":"Max"}}"#).expect("write");
        assert_eq!(identity(&file), AccountIdentity { email: Some("me@x.dev".into()), org: None, plan: Some("Max".into()) });
        std::fs::write(&file, r#"{"oauthAccount":{"emailAddress":"dev@example.com","organizationName":"Acme"}}"#).expect("write");
        assert_eq!(identity(&file).org.as_deref(), Some("Acme"));
        std::fs::write(&file, r#"{"firstStartTime":"x"}"#).expect("write");
        assert_eq!(identity(&file), AccountIdentity::default(), "a folder nobody signed in to yet");
        assert_eq!(account_file(Some(&dir)), file);
        assert_eq!(config_dir(Some(&dir)), (dir.clone(), true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_limits_from_the_run_stream() {
        let allowed = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1797087600,"rateLimitType":"seven_day","overageStatus":"rejected","unifiedWindows":{"seven_day":{"utilization":0.68,"resetsAt":1797087600,"status":"allowed"}}}}"#;
        let AgentEvent::Limits { windows, hit, resets_ms } = &parse_line(allowed)[0] else { panic!("limits") };
        assert!(!hit && resets_ms.is_none());
        assert_eq!((windows[0].kind, windows[0].used_percent.round(), windows[0].resets_ms), (tl_core::LimitKind::Weekly, 68.0, Some(1_797_087_600_000)));
        let rejected = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1797000000,"rateLimitType":"five_hour","overageStatus":"rejected"}}"#;
        let AgentEvent::Limits { windows, hit, resets_ms } = &parse_line(rejected)[0] else { panic!("limits") };
        assert!(*hit);
        assert_eq!(*resets_ms, Some(1_797_000_000_000));
        assert_eq!((windows[0].kind, windows[0].used_percent), (tl_core::LimitKind::FiveHour, 100.0));
        let paid = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1797000000,"rateLimitType":"five_hour","overageStatus":"allowed"}}"#;
        assert!(parse_line(paid).is_empty(), "extra usage keeps the run going");
    }

    #[test]
    fn commands_are_allowed_only_when_asked() {
        let with = run_args(true, false, &[]);
        assert!(with.windows(2).any(|w| w[0] == "--allowedTools" && w[1] == "Bash"));
        assert!(!run_args(false, false, &[]).iter().any(|a| a == "--allowedTools"));
        let review = run_args(true, true, &["mcp__pencil".into()]);
        assert!(review.windows(2).any(|w| w[0] == "--permission-mode" && w[1] == "plan"));
        assert!(!review.iter().any(|a| a == "--allowedTools"), "read-only runs never get shell access");
        assert!(with.windows(2).any(|w| w[0] == "--input-format" && w[1] == "stream-json"));
        let extra = run_args(false, false, &["mcp__pencil".into(), "Bash(npm:*)".into(), "codex:network".into()]);
        let allowed: Vec<&String> = extra.windows(2).filter(|w| w[0] == "--allowedTools").map(|w| &w[1]).collect();
        assert_eq!(allowed, ["mcp__pencil", "Bash(npm:*)"]);
    }

    #[test]
    fn model_effort_and_fast_mode_reach_the_cli() {
        assert!(model_args(&ModelChoice::default()).is_empty());
        let args = model_args(&ModelChoice { model: Some("opus".into()), effort: Some("high".into()), fast: true });
        assert_eq!(args, ["--model", "opus", "--effort", "high", "--settings", r#"{"fastMode":true}"#]);
    }

    #[test]
    fn context_use_comes_from_the_main_conversation() {
        let mut c = Context::default();
        let reply = r#"{"type":"assistant","parent_tool_use_id":null,"message":{"model":"claude-opus-4-6","usage":{"input_tokens":10,"cache_creation_input_tokens":2000,"cache_read_input_tokens":30000,"output_tokens":90}}}"#;
        assert_eq!(c.read(reply), Some(AgentEvent::Context { used: 32100, window: None, model: Some("claude-opus-4-6".into()) }));
        assert_eq!(c.read(reply), None, "each content block repeats the same usage");
        let sub = r#"{"type":"assistant","parent_tool_use_id":"toolu_1","message":{"model":"claude-haiku","usage":{"input_tokens":999}}}"#;
        assert_eq!(c.read(sub), None);
        let result = r#"{"type":"result","modelUsage":{"claude-haiku-4-5":{"contextWindow":100},"claude-opus-4-6":{"contextWindow":200000}}}"#;
        assert_eq!(c.read(result), Some(AgentEvent::Context { used: 32100, window: Some(200000), model: Some("claude-opus-4-6".into()) }));
    }

    #[test]
    fn a_run_ends_only_once_every_message_was_read() {
        let mut turns = Turns { stdin: None, unread: 1, replayed: true };
        assert!(!turns.turn_ended(), "a message sent mid-run is still waiting for its turn");
        turns.unread = 0;
        assert!(turns.turn_ended());
        let mut silent = Turns { stdin: None, unread: 1, replayed: false };
        assert!(silent.turn_ended(), "without echoes, the first result ends the run");
        assert!(is_replay(r#"{"type":"user","isReplay":true,"message":{"content":"hi"}}"#));
        assert!(!is_replay(r#"{"type":"user","message":{"content":[{"type":"tool_result"}]}}"#));
    }

    #[test]
    fn resumes_at_a_message_in_a_copy() {
        let req = |at: Option<&str>, fork: bool| RunRequest {
            env: Vec::new(),
            cwd: ".".into(),
            prompt: String::new(),
            resume_session: Some("s1".into()),
            allow_commands: false,
            read_only: false,
            extra_dirs: Vec::new(),
            resume_at: at.map(str::to_string),
            fork_session: fork,
            allowed_tools: Vec::new(),
            model: Default::default(),
            home: None,
            remote: None,
        };
        assert_eq!(resume_args(&req(None, false)), vec!["--resume", "s1"]);
        assert_eq!(resume_args(&req(None, true)), vec!["--resume", "s1", "--fork-session"]);
        assert_eq!(resume_args(&req(Some("m1"), false)), vec!["--resume", "s1", "--resume-session-at", "m1", "--fork-session"]);
    }

    #[test]
    fn parses_helpers_and_compaction() {
        let started = r#"{"type":"system","subtype":"task_started","task_id":"a55","tool_use_id":"toolu_1","description":"Count lines","subagent_type":"general-purpose","task_type":"local_agent","prompt":"Read a.txt"}"#;
        assert_eq!(
            parse_line(started),
            vec![AgentEvent::TaskStarted { id: "toolu_1".into(), handle: "a55".into(), kind: TaskKind::Agent, name: "general-purpose".into(), description: "Count lines".into(), prompt: "Read a.txt".into() }]
        );
        let shell = r#"{"type":"system","subtype":"task_started","task_id":"b7","tool_use_id":"toolu_2","description":"npm run dev","task_type":"local_bash","is_backgrounded":true}"#;
        assert!(matches!(&parse_line(shell)[0], AgentEvent::TaskStarted { kind: TaskKind::Shell, .. }));
        let step = r#"{"type":"assistant","parent_tool_use_id":"toolu_1","uuid":"x","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"a.txt"}},{"type":"text","text":"reading"}]}}"#;
        assert_eq!(parse_line(step), vec![AgentEvent::TaskStep { id: "toolu_1".into(), tool: "Read".into(), target: "a.txt".into() }]);
        assert_eq!(main_message(step), None, "a helper's message is not a point to rewind to");
        assert_eq!(main_message(r#"{"type":"assistant","parent_tool_use_id":null,"uuid":"m1","message":{"content":[]}}"#).as_deref(), Some("m1"));
        let done = r#"{"type":"system","subtype":"task_notification","task_id":"a55","tool_use_id":"toolu_1","status":"completed","summary":"2 lines","usage":{"duration_ms":5172}}"#;
        assert_eq!(parse_line(done), vec![AgentEvent::TaskFinished { id: "toolu_1".into(), status: TaskStatus::Done, summary: Some("2 lines".into()), duration_ms: 5172 }]);
        let boundary = r#"{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"manual","pre_tokens":39741,"post_tokens":4962}}"#;
        assert_eq!(parse_line(boundary), vec![AgentEvent::Compacted { before_tokens: Some(39741), after_tokens: Some(4962), summary: None }]);
        assert!(leftover_result(r#"{"type":"result","num_turns":0,"duration_api_ms":0}"#));
        assert!(!leftover_result(r#"{"type":"result","num_turns":3}"#));
        let summary = r#"{"type":"user","message":{"role":"user","content":"This session is being continued from a previous conversation.\n\nSummary:\n1. Coupons stack."}}"#;
        assert_eq!(compact_summary(summary).as_deref(), Some("1. Coupons stack."));
    }

    #[test]
    fn parses_session_text_tools_and_result() {
        let init = r#"{"type":"system","subtype":"init","session_id":"s1"}"#;
        let msg = r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""},{"type":"text","text":" Done "},{"type":"tool_use","name":"Edit","input":{"file_path":"src/a.rs"}}]}}"#;
        let result = r#"{"type":"result","is_error":false,"result":"ok","duration_ms":1200,"total_cost_usd":0.01}"#;
        assert_eq!(parse_line(init), vec![AgentEvent::Session("s1".into())]);
        assert_eq!(
            parse_line(msg),
            vec![AgentEvent::Text("Done".into()), AgentEvent::Tool { name: "Edit".into(), target: "src/a.rs".into() }]
        );
        assert!(matches!(parse_line(result)[0], AgentEvent::Finished { ok: true, duration_ms: 1200, .. }));
        let used = r#"{"type":"result","is_error":false,"result":"ok","usage":{"input_tokens":10,"cache_creation_input_tokens":200,"cache_read_input_tokens":3000,"output_tokens":45}}"#;
        assert_eq!(parse_line(used)[0], AgentEvent::Usage(TokenUsage { input_tokens: 3210, cached_input_tokens: 3000, output_tokens: 45 }));
        let hour = r#"{"type":"result","is_error":false,"result":"ok","usage":{"input_tokens":1,"cache_creation_input_tokens":900,"cache_read_input_tokens":0,"output_tokens":2,"cache_creation":{"ephemeral_5m_input_tokens":0,"ephemeral_1h_input_tokens":900}}}"#;
        assert_eq!(parse_line(hour)[0], AgentEvent::CacheTtl(3600));
        let short = r#"{"type":"result","is_error":false,"result":"ok","usage":{"input_tokens":1,"cache_creation":{"ephemeral_5m_input_tokens":40,"ephemeral_1h_input_tokens":0}}}"#;
        assert_eq!(parse_line(short)[0], AgentEvent::CacheTtl(300));
        assert!(parse_line("not json").is_empty());
        let plan = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"TodoWrite","input":{"todos":[{"content":"Add delete button","status":"completed"},{"content":"Update count","status":"in_progress"},{"content":"Test it","status":"pending"}]}}]}}"#;
        assert_eq!(parse_line(plan), vec![AgentEvent::Tool { name: "TodoWrite".into(), target: "[x] Add delete button\n[~] Update count\n[ ] Test it".into() }]);
        assert!(parse_line(r#"{"type":"system","subtype":"hook_started"}"#).is_empty());
    }

    #[test]
    fn finds_questions_and_refused_tools() {
        let call = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"curl -s https://example.com"}}]}}"#;
        let uses = tool_uses(call);
        assert_eq!((uses[0].0.as_str(), uses[0].1.0.as_str()), ("t1", "Bash"));
        assert_eq!(target_of(uses[0].1.1.as_ref()), "curl -s https://example.com");
        let denied = r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"This command requires approval","is_error":true,"tool_use_id":"t1"}]},"tool_result_meta":[{"id":"t1","non_execution_kind":"user-rejected","permission_decision":{"decision":"reject","source":"config"}}]}"#;
        assert_eq!(refused(denied), vec!["t1".to_string()]);
        let older = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"Claude requested permissions to use Bash, but you haven't granted it yet.","is_error":true,"tool_use_id":"t2"}]}}"#;
        assert_eq!(refused(older), vec!["t2".to_string()]);
        let ran = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"hello","is_error":false,"tool_use_id":"t3"}]},"tool_result_meta":[{"id":"t3","permission_decision":{"decision":"accept"}}]}"#;
        assert!(refused(ran).is_empty());
        let ask = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"q1","name":"AskUserQuestion","input":{"questions":[{"question":"Which table holds coupons?","options":[]}]}}]}}"#;
        assert_eq!(parse_line(ask), vec![AgentEvent::Asked("Which table holds coupons?".into())]);
    }

    #[test]
    fn refused_calls_come_before_the_end_of_the_turn_once_each() {
        let result = r#"{"type":"result","is_error":false,"result":"done","duration_ms":10,"permission_denials":[
            {"tool_name":"Bash","tool_use_id":"a","tool_input":{"command":"curl -s https://x.dev"}},
            {"tool_name":"Bash","tool_use_id":"b","tool_input":{"command":"curl https://y.dev"}},
            {"tool_name":"mcp__pencil__get_guidelines","tool_use_id":"c","tool_input":{}}]}"#;
        let events = parse_line(&result.replace('\n', ""));
        assert_eq!(
            events[..2],
            [
                AgentEvent::Refused { name: "Bash".into(), target: "curl -s https://x.dev".into(), rule: "Bash(curl:*)".into() },
                AgentEvent::Refused { name: "mcp__pencil__get_guidelines".into(), target: String::new(), rule: "mcp__pencil__get_guidelines".into() },
            ]
        );
        assert!(matches!(events[2], AgentEvent::Finished { ok: true, .. }));
    }
}
