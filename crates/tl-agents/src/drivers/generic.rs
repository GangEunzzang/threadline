use crate::process::version;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tl_core::agent_cli::{AgentSpec, OutputFormat, PromptIn};
use tl_core::model::{AgentModels, ModelOption};
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortError, PortResult, RunHandle, RunRequest, TokenUsage};
use tl_core::t;

/// Any agent CLI described by an [`AgentSpec`]: presets that ship with the app and ones people add.
pub struct Generic {
    pub spec: AgentSpec,
    listed: Mutex<Option<(Instant, Vec<String>)>>,
}

const MODELS_FRESH: std::time::Duration = std::time::Duration::from_secs(600);
const LIST_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

impl AgentDriver for Generic {
    fn id(&self) -> &str {
        &self.spec.id
    }

    fn label(&self) -> &str {
        &self.spec.label
    }

    fn detect(&self) -> Detection {
        let args: Vec<&str> = self.spec.version_args.iter().map(String::as_str).collect();
        let found = which(&self.spec.command);
        let version = found.as_ref().filter(|_| !args.is_empty()).and_then(|bin| version(&bin.to_string_lossy(), &args));
        let installed = found.is_some() && (version.is_some() || args.is_empty());
        Detection { agent: self.spec.id.clone(), label: self.spec.label.clone(), installed, version, live_input: self.spec.prompt.live() }
    }

    fn sees_images(&self) -> bool {
        self.spec.images != Some(false)
    }

    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let session = req.resume_session.as_deref().filter(|s| !s.starts_with(LOCAL));
        let args = self.spec.run_args(&req.prompt, session, req.read_only, req.allow_commands, req.model.model.as_deref());
        let bin = which(&self.spec.command).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| self.spec.command.clone());
        run(&bin, &args, &req.cwd, &req.env, &self.spec, req.prompt, session, sink)
    }

    fn models(&self) -> AgentModels {
        let ids = if self.spec.list_models.is_empty() { self.spec.models.clone() } else { self.listed() };
        let models = ids.into_iter().map(|id| ModelOption { label: id.clone(), id, efforts: Vec::new(), context_window: None, fast: false }).collect();
        AgentModels { agent: self.spec.id.clone(), models, efforts: Vec::new(), fast: false }
    }

    fn resumes(&self, session: &str) -> bool {
        !self.spec.resume.is_empty() && !session.starts_with(LOCAL)
    }

    fn terminal_command(&self, session: Option<&str>) -> Option<String> {
        Some(self.terminal(session))
    }
}

impl Generic {
    pub fn new(spec: AgentSpec) -> Self {
        Self { spec, listed: Mutex::new(None) }
    }

    /// The models the CLI lists, kept for ten minutes; the preset's own list when it can't say.
    fn listed(&self) -> Vec<String> {
        if let Ok(cache) = self.listed.lock()
            && let Some((at, list)) = cache.as_ref()
            && at.elapsed() < MODELS_FRESH
        {
            return list.clone();
        }
        let found = which(&self.spec.command).and_then(|bin| list_output(&bin, &self.spec.list_models)).map(|out| parse_models(&out)).filter(|l| !l.is_empty());
        let list = found.unwrap_or_else(|| self.spec.models.clone());
        if let Ok(mut cache) = self.listed.lock() {
            *cache = Some((Instant::now(), list.clone()));
        }
        list
    }
    /// The command that continues the session in a terminal, or just starts the agent there.
    pub fn terminal(&self, session: Option<&str>) -> String {
        let safe = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=".contains(c));
        let mut parts = vec![self.spec.command.clone()];
        if let Some(session) = session.filter(|s| safe(s) && !s.starts_with(LOCAL)) {
            parts.extend(self.spec.resume.iter().map(|a| a.replace("{session}", session)).filter(|a| safe(a)));
        }
        parts.join(" ")
    }
}

fn list_output(bin: &Path, args: &[String]) -> Option<String> {
    let mut child = Command::new(bin).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        text
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return reader.join().ok(),
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if started.elapsed() > LIST_LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
}

/// Model ids from a CLI's list: the first word of each line that looks like one, such as `opencode/big-pickle`.
pub fn parse_models(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in strip_ansi(text).lines() {
        let line = line.trim().trim_start_matches(['-', '*', '•']).trim();
        if line.ends_with(':') {
            continue;
        }
        let Some(word) = line.split_whitespace().next() else { continue };
        let looks = word.len() > 1 && word.chars().any(|c| c.is_ascii_alphanumeric()) && word.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:@".contains(c)) && !word.ends_with(':');
        if looks && !out.iter().any(|m| m == word) {
            out.push(word.to_string());
        }
        if out.len() >= 200 {
            break;
        }
    }
    out
}

/// Session ids made up for agents that report none; they can't be resumed.
const LOCAL: &str = "local-";

/// Finds a program on PATH, the way a shell would.
pub fn which(command: &str) -> Option<PathBuf> {
    let is_file = |p: &Path| p.metadata().is_ok_and(|m| m.is_file());
    if command.contains('/') {
        let p = PathBuf::from(command);
        return is_file(&p).then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(command)).find(|p| is_file(p))
}

struct Live {
    child: Mutex<Option<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
    mode: PromptIn,
    /// Messages sent mid-run in JSON mode whose result hasn't come yet.
    turns: AtomicUsize,
}

/// A user message in Claude Code's stream-json input, which Amp's `--stream-json-input` takes too.
pub fn json_message(text: &str) -> String {
    serde_json::json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "text", "text": text }] } }).to_string()
}

struct LiveHandle(Arc<Live>);

impl Live {
    fn kill(&self) {
        if let Ok(mut c) = self.child.lock()
            && let Some(child) = c.as_mut()
        {
            let _ = child.kill();
        }
    }

    fn type_line(&self, text: &str) -> PortResult<()> {
        if !self.mode.live() {
            return Err(PortError::new(t!("This agent can't take messages while it works.", "이 에이전트는 작업 중에 메시지를 받지 못해요.")));
        }
        let mut guard = self.stdin.lock().map_err(|_| PortError::new("stdin"))?;
        let stdin = guard.as_mut().ok_or_else(|| PortError::new(t!("The run is ending.", "실행이 끝나 가고 있어요.")))?;
        let line = if self.mode == PromptIn::Json { json_message(text) } else { text.replace('\n', " ") };
        writeln!(stdin, "{line}").and_then(|_| stdin.flush()).map_err(|e| PortError::new(e.to_string()))?;
        if self.mode == PromptIn::Json {
            self.turns.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }

    /// At a result: true when a message sent meanwhile still waits for its own. Otherwise stdin closes, so no message slips in after the end.
    fn another_turn(&self) -> bool {
        let Ok(mut stdin) = self.stdin.lock() else { return false };
        if self.turns.load(Ordering::SeqCst) > 0 {
            self.turns.fetch_sub(1, Ordering::SeqCst);
            return true;
        }
        *stdin = None;
        false
    }
}

impl RunHandle for LiveHandle {
    fn cancel(&self) {
        self.0.kill();
    }

    fn send(&self, text: &str) -> PortResult<()> {
        self.0.type_line(text)
    }
}

#[allow(clippy::too_many_arguments)]
fn run(bin: &str, args: &[String], cwd: &Path, env: &[(String, String)], spec: &AgentSpec, prompt: String, session: Option<&str>, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
    let mut child = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| PortError::new(t!("could not start {bin}: {e}", "{bin}을(를) 시작하지 못했어요: {e}")))?;
    let mut stdin = child.stdin.take();
    if spec.prompt == PromptIn::Stdin
        && let Some(mut input) = stdin.take()
    {
        input.write_all(prompt.as_bytes()).map_err(|e| PortError::new(e.to_string()))?;
    }
    if spec.prompt == PromptIn::Json
        && let Some(input) = stdin.as_mut()
    {
        writeln!(input, "{}", json_message(&prompt)).and_then(|_| input.flush()).map_err(|e| PortError::new(e.to_string()))?;
    }
    // Only typed and JSON prompts keep stdin open; others would wait on it forever.
    if !spec.prompt.live() {
        stdin = None;
    }
    let mut stdout = child.stdout.take().ok_or_else(|| PortError::new("no stdout"))?;
    let stderr = child.stderr.take();
    let typed = spec.prompt == PromptIn::Typed;
    let live = Arc::new(Live { child: Mutex::new(Some(child)), stdin: Mutex::new(stdin), mode: spec.prompt, turns: AtomicUsize::new(0) });
    let err_tail = Arc::new(Mutex::new(String::new()));
    if let Some(mut stderr) = stderr {
        let tail = err_tail.clone();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            if let Ok(mut t) = tail.lock() {
                *t = text.lines().rev().take(20).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
            }
        });
    }
    let mut reader = Reader::new(cwd, spec.output, session);
    if spec.prompt == PromptIn::Json {
        let turns = live.clone();
        reader.more_turns(move || turns.another_turn());
    }
    let marker = spec.done_marker.clone().filter(|m| !m.trim().is_empty());
    let waiter = live.clone();
    let started = Instant::now();
    std::thread::spawn(move || {
        let mut pending = String::new();
        let mut buf = [0u8; 8192];
        let mut prompted = !typed;
        let mut finished = false;
        let emit = |events: Vec<AgentEvent>, finished: &mut bool| {
            for e in events {
                if let AgentEvent::Finished { ok, summary, cost_usd, .. } = e {
                    *finished = true;
                    sink(AgentEvent::Finished { ok, summary, duration_ms: started.elapsed().as_millis() as u64, cost_usd });
                } else {
                    sink(e);
                }
            }
        };
        while !finished {
            let n = match stdout.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pending.push_str(&String::from_utf8_lossy(&buf[..n]));
            while let Some(at) = pending.find('\n') {
                let line: String = pending.drain(..=at).collect();
                let line = line.trim_end_matches(['\n', '\r']);
                if marker.as_deref().is_some_and(|m| line.trim() == m.trim()) {
                    pending.insert_str(0, &format!("{line}\n"));
                    break;
                }
                emit(reader.read(line), &mut finished);
            }
            // A prompt is often printed without a newline, so the marker is looked for at the end of what's pending.
            if let Some(m) = marker.as_deref()
                && strip_ansi(&pending).trim_end().ends_with(m.trim())
            {
                let before = strip_ansi(&pending);
                let before = before.trim_end().strip_suffix(m.trim()).unwrap_or_default().to_string();
                pending.clear();
                for line in before.lines().chain([""]) {
                    emit(reader.read(line), &mut finished);
                }
                if prompted {
                    emit(reader.end(true, None), &mut finished);
                } else {
                    prompted = true;
                    let typed_ok = waiter.stdin.lock().ok().and_then(|mut s| s.as_mut().map(|s| writeln!(s, "{}", prompt.replace('\n', " ")).and_then(|_| s.flush()).is_ok()));
                    if typed_ok != Some(true) {
                        emit(reader.end(false, Some(t!("Couldn't type the prompt.", "프롬프트를 입력하지 못했어요."))), &mut finished);
                    }
                }
            }
        }
        if finished {
            if let Ok(mut s) = waiter.stdin.lock() {
                *s = None;
            }
            // A JSON session exits once its stdin closes; a typed one sits at its prompt.
            if waiter.mode != PromptIn::Json {
                waiter.kill();
            }
        }
        for line in pending.lines() {
            emit(reader.read(line), &mut finished);
        }
        let ok = waiter.child.lock().ok().and_then(|mut g| g.as_mut().map(|c| c.wait().map(|s| s.success()).unwrap_or(false))).unwrap_or(false);
        if !finished {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let err = err_tail.lock().map(|t| t.trim().to_string()).unwrap_or_default();
            emit(reader.end(ok, (!err.is_empty()).then_some(err)), &mut finished);
        }
    });
    Ok(Box::new(LiveHandle(live)))
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Reads an agent's output into the events every driver reports.
///
/// JSON lines are read by shape rather than per agent: the session id under any of the usual names,
/// replies as assistant messages or text parts, tool calls with their name and input, and a result
/// or error at the end. Text output becomes one reply per paragraph.
pub struct Reader {
    cwd: PathBuf,
    format: OutputFormat,
    session: Option<String>,
    told_session: bool,
    paragraph: Vec<String>,
    /// Assistant text that arrives in pieces, kept until the reply is complete.
    partial: String,
    last_text: Option<String>,
    /// A reply came since the last result.
    turn_text: bool,
    more: Option<Box<dyn FnMut() -> bool + Send>>,
    usage: TokenUsage,
    has_usage: bool,
    cost: Option<f64>,
    ended: bool,
}

impl Reader {
    pub fn new(cwd: impl Into<PathBuf>, format: OutputFormat, resumed: Option<&str>) -> Self {
        Self {
            cwd: cwd.into(),
            format,
            session: resumed.map(str::to_string),
            told_session: false,
            paragraph: Vec::new(),
            partial: String::new(),
            last_text: None,
            turn_text: false,
            more: None,
            usage: TokenUsage::default(),
            has_usage: false,
            cost: None,
            ended: false,
        }
    }

    /// Asked at each successful result whether the session goes on with another message.
    pub fn more_turns(&mut self, more: impl FnMut() -> bool + Send + 'static) {
        self.more = Some(Box::new(more));
    }

    pub fn read(&mut self, line: &str) -> Vec<AgentEvent> {
        if self.ended {
            return Vec::new();
        }
        let mut out = Vec::new();
        match self.format {
            OutputFormat::Text => {
                let line = strip_ansi(line);
                if line.trim().is_empty() {
                    out.extend(self.flush_paragraph());
                } else {
                    self.paragraph.push(line.trim_end().to_string());
                }
            }
            OutputFormat::JsonLines => {
                let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return self.with_session(out) };
                if let Some(id) = session_of(&v)
                    && !self.told_session
                {
                    self.session = Some(id);
                }
                out.extend(self.json(&v));
            }
        }
        self.with_session(out)
    }

    /// The process ended (or showed its prompt again) without a result of its own.
    pub fn end(&mut self, ok: bool, error: Option<String>) -> Vec<AgentEvent> {
        if self.ended {
            return Vec::new();
        }
        let mut out = self.flush_paragraph();
        out.extend(self.flush_partial());
        out.extend(self.finish(ok, if ok { None } else { error }));
        self.with_session(out)
    }

    fn with_session(&mut self, events: Vec<AgentEvent>) -> Vec<AgentEvent> {
        if events.is_empty() || self.told_session {
            return events;
        }
        self.told_session = true;
        let id = self.session.clone().unwrap_or_else(|| {
            let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            format!("{LOCAL}{ms:x}")
        });
        std::iter::once(AgentEvent::Session(id)).chain(events).collect()
    }

    fn flush_paragraph(&mut self) -> Vec<AgentEvent> {
        let text = std::mem::take(&mut self.paragraph).join("\n");
        self.text(&text)
    }

    fn flush_partial(&mut self) -> Vec<AgentEvent> {
        let text = std::mem::take(&mut self.partial);
        self.text(&text)
    }

    fn text(&mut self, text: &str) -> Vec<AgentEvent> {
        let text = text.trim();
        if text.is_empty() {
            return Vec::new();
        }
        self.last_text = Some(text.to_string());
        self.turn_text = true;
        vec![AgentEvent::Text(text.to_string())]
    }

    fn finish(&mut self, ok: bool, error: Option<String>) -> Vec<AgentEvent> {
        self.ended = true;
        let mut out = Vec::new();
        if self.has_usage {
            out.push(AgentEvent::Usage(self.usage));
        }
        let summary = if ok { self.last_text.clone() } else { error.or_else(|| self.last_text.clone()) };
        out.push(AgentEvent::Finished { ok, summary, duration_ms: 0, cost_usd: self.cost });
        out
    }

    fn add_usage(&mut self, u: &Value) {
        let n = |keys: &[&str]| keys.iter().find_map(|k| u.pointer(k).and_then(Value::as_u64)).unwrap_or(0);
        let input = n(&["/input_tokens", "/input", "/prompt_tokens", "/inputTokens", "/promptTokenCount"]);
        let output = n(&["/output_tokens", "/output", "/completion_tokens", "/outputTokens", "/candidatesTokenCount"]);
        let cached = n(&["/cache_read_input_tokens", "/cached_input_tokens", "/cache/read", "/cached", "/cachedContentTokenCount", "/cacheReadTokens"]);
        if input + output + cached == 0 {
            return;
        }
        self.has_usage = true;
        self.usage.input_tokens += input;
        self.usage.output_tokens += output;
        self.usage.cached_input_tokens += cached;
    }

    fn json(&mut self, v: &Value) -> Vec<AgentEvent> {
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        let kind = s("type").unwrap_or_default();
        let mut out = Vec::new();
        match kind {
            // Claude Code's stream-json shape, which Cursor Agent, Amp and Qwen Code share.
            "assistant" => {
                let content = v.pointer("/message/content").or_else(|| v.get("content"));
                match content {
                    Some(Value::String(text)) => out.extend(self.text(text)),
                    Some(Value::Array(parts)) => {
                        for p in parts {
                            match p.get("type").and_then(Value::as_str) {
                                Some("text") => out.extend(self.text(p.get("text").and_then(Value::as_str).unwrap_or_default())),
                                Some("tool_use") => out.extend(self.tool(p.get("name").and_then(Value::as_str).unwrap_or_default(), p.get("input"))),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            // Goose: `{"type":"message","message":{"role":"assistant","content":[…]}}`.
            "message" if v.get("message").is_some_and(Value::is_object) => {
                if v.pointer("/message/role").and_then(Value::as_str) != Some("assistant") {
                    return out;
                }
                for p in v.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
                    match p.get("type").and_then(Value::as_str) {
                        Some("text") => out.extend(self.text(p.get("text").and_then(Value::as_str).unwrap_or_default())),
                        Some("toolRequest") => {
                            let call = p.pointer("/toolCall/value");
                            let name = call.and_then(|c| c.get("name")).and_then(Value::as_str).unwrap_or_default();
                            let name = name.rsplit("__").next().unwrap_or(name);
                            out.extend(self.tool(name, call.and_then(|c| c.get("arguments"))));
                        }
                        _ => {}
                    }
                }
            }
            "complete" => {
                self.add_usage(v);
                self.cost = v.get("cost_usd").and_then(Value::as_f64).or(self.cost);
                out.extend(self.finish(true, None));
            }
            // Copilot CLI: dotted session events with the payload under `data`.
            "assistant.message_delta" => self.partial.push_str(v.pointer("/data/deltaContent").and_then(Value::as_str).unwrap_or_default()),
            "assistant.message" => {
                self.partial.clear();
                out.extend(self.text(v.pointer("/data/content").and_then(Value::as_str).unwrap_or_default()));
                if let Some(n) = v.pointer("/data/outputTokens").and_then(Value::as_u64) {
                    self.has_usage = true;
                    self.usage.output_tokens += n;
                }
            }
            "tool.execution_start" => {
                out.extend(self.flush_partial());
                let name = v.pointer("/data/toolName").and_then(Value::as_str).unwrap_or_default();
                out.extend(self.tool(name, v.pointer("/data/arguments")));
            }
            // Gemini CLI: replies stream as deltas.
            "message" if s("role") == Some("assistant") => {
                let text = v.get("content").and_then(Value::as_str).unwrap_or_default();
                if v.get("delta").and_then(Value::as_bool).unwrap_or(false) {
                    self.partial.push_str(text);
                } else {
                    out.extend(self.flush_partial());
                    out.extend(self.text(text));
                }
            }
            "text" => out.extend(self.text(v.pointer("/part/text").or_else(|| v.get("text")).and_then(Value::as_str).unwrap_or_default())),
            "tool_use" | "tool_call" | "tool" => {
                out.extend(self.flush_partial());
                if kind == "tool_call" && s("subtype").is_some_and(|st| st != "started") {
                    return out;
                }
                if let Some(part) = v.get("part").filter(|p| p.get("tool").is_some()) {
                    out.extend(self.tool(part.get("tool").and_then(Value::as_str).unwrap_or_default(), part.pointer("/state/input")));
                } else if let Some(call) = v.get("tool_call").and_then(Value::as_object) {
                    // Cursor Agent: `{"tool_call": {"shellToolCall": {"args": {...}}}}`.
                    if let Some((name, body)) = call.iter().next() {
                        out.extend(self.tool(name.trim_end_matches("ToolCall"), body.get("args")));
                    }
                } else {
                    let name = ["tool_name", "name", "tool"].iter().find_map(|k| v.get(*k).and_then(Value::as_str)).unwrap_or_default();
                    let input = ["parameters", "input", "args", "arguments"].iter().find_map(|k| v.get(*k));
                    out.extend(self.tool(name, input));
                }
            }
            "step_finish" | "step-finish" => {
                if let Some(t) = v.pointer("/part/tokens") {
                    self.add_usage(t);
                }
                if let Some(c) = v.pointer("/part/cost").and_then(Value::as_f64).filter(|c| *c > 0.0) {
                    self.cost = Some(self.cost.unwrap_or(0.0) + c);
                }
            }
            "result" => {
                out.extend(self.flush_partial());
                if let Some(text) = v.get("result").and_then(Value::as_str)
                    && !self.turn_text
                {
                    out.extend(self.text(text));
                }
                self.turn_text = false;
                for key in ["usage", "stats"] {
                    if let Some(u) = v.get(key) {
                        self.add_usage(u);
                        if let Some(models) = u.get("models").and_then(Value::as_object) {
                            for m in models.values() {
                                if let Some(t) = m.get("tokens") {
                                    self.add_usage(t);
                                }
                            }
                        }
                    }
                }
                self.cost = ["total_cost_usd", "cost_usd"].iter().find_map(|k| v.get(*k).and_then(Value::as_f64)).or(self.cost);
                let failed = v.get("is_error").and_then(Value::as_bool).unwrap_or(false)
                    || s("status").is_some_and(|st| st == "error" || st == "failed")
                    || s("subtype").is_some_and(|st| st.starts_with("error"));
                let error = message_of(v);
                if !failed && self.more.as_mut().is_some_and(|more| more()) {
                    return out;
                }
                out.extend(self.finish(!failed, error));
            }
            "error" => {
                out.extend(self.flush_partial());
                out.extend(self.finish(false, message_of(v).or_else(|| Some(t!("The agent stopped with an error.", "에이전트가 오류로 멈췄어요.")))));
            }
            _ => {}
        }
        out
    }

    fn tool(&mut self, raw: &str, input: Option<&Value>) -> Vec<AgentEvent> {
        if raw.is_empty() {
            return Vec::new();
        }
        let key: String = raw.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        let get = |keys: &[&str]| -> String { keys.iter().find_map(|k| input.and_then(|i| i.get(*k)).and_then(Value::as_str)).unwrap_or_default().to_string() };
        let path = || self.relative(&get(&["file_path", "filePath", "path", "absolute_path", "target_file", "file", "filename"]));
        let (name, target) = match key.as_str() {
            "bash" | "shell" | "runshellcommand" | "runterminalcmd" | "executecommand" | "exec" | "command" | "terminal" => ("Bash", get(&["command", "cmd", "script"])),
            "edit" | "replace" | "strreplace" | "editfile" | "multiedit" | "applypatch" | "patch" | "searchreplace" => ("Edit", path()),
            "write" | "writefile" | "create" | "createfile" => ("Write", path()),
            "delete" | "deletefile" | "rm" => ("Delete", path()),
            "read" | "readfile" | "view" | "readmanyfiles" | "cat" => ("Read", path()),
            "grep" | "search" | "searchfilecontent" | "rg" | "codebasesearch" => ("Grep", get(&["pattern", "query", "regex"])),
            "glob" | "ls" | "list" | "listdirectory" | "find" | "findfiles" => ("Glob", { let p = get(&["pattern", "glob"]); if p.is_empty() { path() } else { p } }),
            "webfetch" | "fetch" => ("WebFetch", get(&["url", "prompt"])),
            "websearch" | "googlewebsearch" | "search_web" => ("WebSearch", get(&["query"])),
            "todowrite" | "todo" | "todos" | "writetodos" | "updatetodos" | "todoread" => {
                let plan = todos(input);
                if plan.is_empty() {
                    return Vec::new();
                }
                return vec![AgentEvent::Tool { name: "TodoWrite".into(), target: plan }];
            }
            _ => (raw, String::new()),
        };
        let target = target.lines().next().unwrap_or_default().chars().take(160).collect();
        vec![AgentEvent::Tool { name: name.to_string(), target }]
    }

    fn relative(&self, path: &str) -> String {
        Path::new(path).strip_prefix(&self.cwd).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string())
    }
}

fn session_of(v: &Value) -> Option<String> {
    ["session_id", "sessionID", "sessionId", "thread_id", "threadId", "conversation_id"]
        .iter()
        .find_map(|k| v.get(*k).and_then(Value::as_str))
        .or_else(|| ["/part/sessionID", "/data/sessionId"].iter().find_map(|p| v.pointer(p).and_then(Value::as_str)))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn message_of(v: &Value) -> Option<String> {
    ["/error/data/message", "/error/message", "/error", "/message", "/result"]
        .iter()
        .find_map(|p| v.pointer(p).and_then(Value::as_str))
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
}

fn todos(input: Option<&Value>) -> String {
    let items = input.and_then(|i| i.get("todos").or_else(|| i.get("items"))).and_then(Value::as_array);
    items
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let text = ["content", "text", "description", "title"].iter().find_map(|k| t.get(*k).and_then(Value::as_str))?;
            let status = t.get("status").and_then(Value::as_str).unwrap_or_default();
            let done = t.get("completed").and_then(Value::as_bool).unwrap_or(false) || status == "completed" || status == "done";
            let mark = if done { "[x]" } else if status == "in_progress" { "[~]" } else { "[ ]" };
            Some(format!("{mark} {text}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}
