//! The parsers against what the real CLIs printed and saved (`crates/tl-testkit/transcripts`, recorded by `scripts/record-transcript.mjs`).
//! Each scenario's `meta.json` says what the session did; a new CLI version is a new folder, and every folder is held to its own `expect`.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tl_agents::drivers::{claude_code, codex};
use tl_agents::sessions;
use tl_core::ports::AgentEvent;
use tl_core::session::TurnRole;

const REPO: &str = "/work/repo";

/// Line kinds Claude Code's stream is known to print, as `type` or `type/subtype`. The driver reads some and passes over the rest on purpose;
/// a kind that isn't here is one nobody has looked at yet.
const CLAUDE_STREAM: &[&str] = &[
    "system/init",
    "system/hook_started",
    "system/hook_response",
    "system/commands_changed",
    "system/thinking_tokens",
    "system/permission_denied",
    "system/compact_boundary",
    "system/task_started",
    "system/task_notification",
    "user",
    "assistant",
    "rate_limit_event",
    "result/success",
    "result/error_max_turns",
];
const CODEX_STREAM: &[&str] = &["thread.started", "turn.started", "turn.completed", "turn.failed", "item.started", "item.updated", "item.completed"];
const CODEX_ITEMS: &[&str] = &["agent_message", "command_execution", "file_change", "mcp_tool_call", "web_search", "todo_list", "reasoning", "error"];

struct Recording {
    dir: PathBuf,
    name: String,
    meta: Value,
}

impl Recording {
    fn file(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join(name)).ok()
    }

    fn expect(&self, part: &str) -> &Value {
        &self.meta["expect"][part]
    }
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

fn recordings(agent: &str) -> Vec<Recording> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tl-testkit/transcripts").join(agent);
    let mut out = Vec::new();
    for version in std::fs::read_dir(&root).unwrap_or_else(|e| panic!("{}: {e}", root.display())).flatten() {
        for scenario in std::fs::read_dir(version.path()).into_iter().flatten().flatten() {
            let dir = scenario.path();
            let Ok(text) = std::fs::read_to_string(dir.join("meta.json")) else { continue };
            let meta: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            out.push(Recording { name: format!("{agent} {} {}", meta["version"].as_str().unwrap_or("?"), meta["scenario"].as_str().unwrap_or("?")), dir, meta });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    assert!(!out.is_empty(), "no recordings for {agent}");
    out
}

/// What a run came to, in the terms `expect.stream` uses.
#[derive(Default)]
struct Run {
    sessions: Vec<String>,
    tools: Vec<(String, String)>,
    refused: Vec<String>,
    texts: Vec<String>,
    finished: Vec<(bool, Option<String>)>,
    used: u64,
}

fn run_of(events: Vec<AgentEvent>) -> Run {
    let mut run = Run::default();
    for e in events {
        match e {
            AgentEvent::Session(id) => run.sessions.push(id),
            AgentEvent::Tool { name, target } => run.tools.push((name, target)),
            AgentEvent::Refused { name, .. } => run.refused.push(name),
            AgentEvent::Text(t) => run.texts.push(t),
            AgentEvent::Finished { ok, summary, .. } => run.finished.push((ok, summary)),
            AgentEvent::Usage(u) => run.used += u.input_tokens + u.output_tokens,
            _ => {}
        }
    }
    run
}

/// A target in `expect` may be the start of a long one.
fn same_calls(got: &[(String, String)], want: &Value, name: &str) {
    let want: Vec<(String, String)> = want.as_array().into_iter().flatten().map(|c| (c[0].as_str().unwrap_or_default().to_string(), c[1].as_str().unwrap_or_default().to_string())).collect();
    let matches = got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| g.0 == w.0 && g.1.starts_with(&w.1));
    assert!(matches, "{name}: the tools it called\n  got  {got:?}\n  want {want:?}");
}

fn same_lines(got: &[String], want: &Value, name: &str, what: &str) {
    let want = texts(want);
    let matches = got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| g.starts_with(w.as_str()));
    assert!(matches, "{name}: {what}\n  got  {got:?}\n  want {want:?}");
}

fn check_run(r: &Recording, run: &Run) {
    let want = r.expect("stream");
    let name = &r.name;
    assert_eq!(run.sessions.len(), 1, "{name}: one session id");
    assert!(run.sessions[0].starts_with("00000000-0000-4000-8000-"), "{name}: the session id is the recorded one: {}", run.sessions[0]);
    assert_eq!(run.finished.len(), 1, "{name}: the run ends once");
    assert_eq!(Some(run.finished[0].0), want["ok"].as_bool(), "{name}: whether it succeeded");
    if let Some(answer) = want["answer"].as_str() {
        assert_eq!(run.finished[0].1.as_deref(), Some(answer), "{name}: its last words");
    }
    same_calls(&run.tools, &want["tools"], name);
    assert_eq!(run.refused, texts(&want["refused"]), "{name}: what was refused");
    assert!(run.used > 0 || want["ok"].as_bool() == Some(false), "{name}: tokens are counted");
}

#[test]
fn the_claude_code_driver_reads_every_recorded_stream() {
    let known: BTreeSet<&str> = CLAUDE_STREAM.iter().copied().collect();
    let mut read = 0;
    for r in recordings("claude_code") {
        let Some(stream) = r.file("stream.jsonl") else { continue };
        let mut events = Vec::new();
        for (n, line) in stream.lines().enumerate() {
            let v: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{} line {}: {e}", r.name, n + 1));
            let kind = match (v["type"].as_str(), v["subtype"].as_str()) {
                (Some(t @ ("system" | "result")), Some(s)) => format!("{t}/{s}"),
                (Some(t), _) => t.to_string(),
                _ => panic!("{} line {}: no type", r.name, n + 1),
            };
            assert!(known.contains(kind.as_str()), "{} line {}: Claude Code prints a `{kind}` line nobody has looked at. Decide whether the driver should read it, then add it to CLAUDE_STREAM.", r.name, n + 1);
            events.extend(claude_code::parse_line(line));
        }
        check_run(&r, &run_of(events));
        read += 1;
    }
    assert!(read > 0);
}

#[test]
fn the_codex_driver_reads_every_recorded_stream() {
    let mut read = 0;
    for r in recordings("codex") {
        let Some(stream) = r.file("stream.jsonl") else { continue };
        let mut turn = if r.expect("stream")["offline"].as_bool() == Some(true) { codex::Turn::offline(REPO) } else { codex::Turn::new(REPO) };
        let mut events = Vec::new();
        for (n, line) in stream.lines().enumerate() {
            let v: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{} line {}: {e}", r.name, n + 1));
            let kind = v["type"].as_str().unwrap_or_default();
            assert!(CODEX_STREAM.contains(&kind), "{} line {}: Codex prints a `{kind}` line nobody has looked at. Decide whether the driver should read it, then add it to CODEX_STREAM.", r.name, n + 1);
            if let Some(item) = v["item"]["type"].as_str() {
                assert!(CODEX_ITEMS.contains(&item), "{} line {}: Codex reports a `{item}` item nobody has looked at. Decide whether the driver should read it, then add it to CODEX_ITEMS.", r.name, n + 1);
            }
            events.extend(turn.read(line));
        }
        check_run(&r, &run_of(events));
        read += 1;
    }
    assert!(read > 0);
}

fn check_transcript(r: &Recording, t: &tl_core::session::Transcript, saved: &tl_core::session::SavedSession) {
    let want = r.expect("session");
    let name = &r.name;
    let said = |role: TurnRole| t.turns.iter().filter(|turn| turn.role == role).map(|turn| turn.text.clone()).collect::<Vec<_>>();
    same_lines(&said(TurnRole::User), &want["prompts"], name, "what the person typed, and nothing the CLI put in for them");
    same_lines(&said(TurnRole::Tool), &want["tools"], name, "the tools in the transcript");
    if let Some(last) = want["last_reply"].as_str() {
        assert_eq!(said(TurnRole::Agent).last().map(String::as_str), Some(last), "{name}: its last reply");
    }
    assert_eq!(t.summary.cwd, REPO, "{name}: the folder it ran in");
    assert_eq!(t.summary.branch.as_deref(), Some("main"), "{name}: the branch");
    assert!(t.summary.model.as_deref().is_some_and(|m| !m.is_empty()), "{name}: the model");
    assert!(t.summary.started_ms > 0 && t.summary.updated_ms >= t.summary.started_ms, "{name}: when it ran");
    let title = want["title"].as_str().map(str::to_string).unwrap_or_else(|| texts(&want["prompts"])[0].chars().take(40).collect());
    assert!(t.summary.title.starts_with(&title), "{name}: the title: {}", t.summary.title);
    same_lines(&saved.prompts, &want["prompts"], name, "the prompts of the saved session");
    assert_eq!(saved.files, texts(&want["files"]), "{name}: the files it wrote");
}

#[test]
fn claude_code_session_files_read_as_what_was_asked_and_written() {
    for r in recordings("claude_code") {
        let path = r.dir.join("session.jsonl");
        let t = sessions::read_claude(&path, "").unwrap_or_else(|| panic!("{}: the session file reads", r.name));
        let saved = sessions::read_claude_saved(&path).unwrap_or_else(|| panic!("{}: the saved session reads", r.name));
        check_transcript(&r, &t, &saved);
        assert_eq!(saved.summary.cwd, REPO, "{}", r.name);
        let chunk = sessions::read_chunk("claude_code", &path, 0, u64::MAX).unwrap_or_else(|| panic!("{}: the search index reads it", r.name));
        assert_eq!(chunk.turns.iter().map(|x| x.text.clone()).collect::<Vec<_>>(), t.turns.iter().map(|x| x.text.clone()).collect::<Vec<_>>(), "{}: the index numbers turns like the transcript", r.name);
        assert_eq!(chunk.end, std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0), "{}: read to the end", r.name);
    }
}

#[test]
fn codex_session_files_read_as_what_was_asked_and_written() {
    for r in recordings("codex") {
        let path = r.dir.join("session.jsonl");
        let t = sessions::read_codex(&path, "").unwrap_or_else(|| panic!("{}: the session file reads", r.name));
        assert!(t.summary.id.starts_with("00000000-0000-4000-8000-"), "{}: the session id: {}", r.name, t.summary.id);
        let saved = tl_core::session::SavedSession::from_transcript(t.clone());
        check_transcript(&r, &t, &saved);
        let text = r.file("session.jsonl").unwrap_or_default();
        assert!(codex::session_limits(&text).is_some_and(|w| !w.is_empty()), "{}: the plan limits Codex wrote down", r.name);
        assert!(codex::rollout_usage(&text).is_some_and(|u| u.input_tokens > 0), "{}: the tokens Codex wrote down", r.name);
        let chunk = sessions::read_chunk("codex", &path, 0, u64::MAX).unwrap_or_else(|| panic!("{}: the search index reads it", r.name));
        assert_eq!(chunk.turns.len(), t.turns.len(), "{}: the index numbers turns like the transcript", r.name);
    }
}
