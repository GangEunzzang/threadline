use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const PANE_ENV: &str = "THREADLINE_PANE";
const MAX_INPUT: u64 = 4 * 1024 * 1024;
const MAX_SPOOL: u64 = 8 * 1024 * 1024;
const WAIT: Duration = Duration::from_secs(2);
/// Hook events that say something about an outside session; the rest never leave this process.
const EVENTS: [&str; 7] = ["UserPromptSubmit", "PostToolUse", "Notification", "PermissionRequest", "Stop", "StopFailure", "SessionEnd"];
const WRITES: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// The hook call as the background service wants it, or `None` when the input isn't one.
pub fn request(pane: &str, agent: &str, input: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(input).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let event = text("hook_event_name")?;
    let message = text("message").or_else(|| v.pointer("/tool_input/description").and_then(Value::as_str).map(str::to_string));
    Some(json!({
        "method": "term_agents.report",
        "params": { "pane": pane, "agent": agent, "event": event, "prompt": text("prompt"), "message": message, "kind": text("notification_type") }
    }))
}

/// Where a folder sits in git, read from files alone so the hook never starts a program.
#[derive(Debug, PartialEq, Eq)]
pub struct Checkout {
    /// The repository the checkout belongs to: itself, or for a worktree the one it was added from.
    pub repo: PathBuf,
    pub worktree: PathBuf,
    pub branch: Option<String>,
}

fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn checkout(cwd: &Path) -> Option<Checkout> {
    let worktree = cwd.ancestors().find(|d| d.join(".git").exists())?.to_path_buf();
    let dot = worktree.join(".git");
    let (git_dir, repo) = if dot.is_dir() {
        (dot, worktree.clone())
    } else {
        let text = std::fs::read_to_string(&dot).ok()?;
        let named = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
        let git_dir = if Path::new(named).is_absolute() { PathBuf::from(named) } else { worktree.join(named) };
        let common = std::fs::read_to_string(git_dir.join("commondir")).ok().map(|c| lexical(&git_dir.join(c.trim())));
        let repo = match common.as_deref().map(|c| (c.file_name(), c.parent())) {
            Some((Some(name), Some(parent))) if name == ".git" => parent.to_path_buf(),
            _ => worktree.clone(),
        };
        (git_dir, repo)
    };
    let branch = std::fs::read_to_string(git_dir.join("HEAD")).ok().and_then(|h| h.trim().strip_prefix("ref: refs/heads/").map(str::to_string));
    Some(Checkout { repo, worktree, branch })
}

fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(a, b)| a == b)
}

/// A hook call from a session outside Threadline's terminals, when its folder belongs to a repository in `collected`.
pub fn outside(agent: &str, input: &str, cwd: Option<&Path>, collected: &[String], now_ms: i64) -> Option<Value> {
    let v: Value = serde_json::from_str(input).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let event = text("hook_event_name").filter(|e| EVENTS.contains(&e.as_str()))?;
    let cwd = text("cwd").map(PathBuf::from).or_else(|| cwd.map(Path::to_path_buf))?;
    if cwd.components().any(|c| c.as_os_str() == ".threadline") {
        return None;
    }
    let at = checkout(&cwd)?;
    let repo = collected.iter().find(|r| same_folder(Path::new(r), &at.repo))?;
    let day = now_ms / 86_400_000;
    let session = ["session_id", "thread_id", "conversation_id"].iter().find_map(|k| text(k)).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{}-{day}", at.worktree.to_string_lossy().replace('/', "-")));
    let wrote = v.get("tool_name").and_then(Value::as_str).is_some_and(|t| WRITES.contains(&t));
    let file = ["file_path", "notebook_path"].iter().find_map(|k| v.pointer(&format!("/tool_input/{k}")).and_then(Value::as_str)).filter(|_| wrote);
    // Codex writes files with a patch, which names them in its own lines.
    let patched = v.pointer("/tool_input/command").and_then(Value::as_str).filter(|_| v.get("tool_name").and_then(Value::as_str) == Some("apply_patch")).and_then(|p| p.lines().find_map(|l| l.strip_prefix("*** Update File: ").or_else(|| l.strip_prefix("*** Add File: "))));
    let file = file.or(patched.map(str::trim));
    let message = text("message").or_else(|| v.pointer("/tool_input/description").and_then(Value::as_str).map(str::to_string)).filter(|_| event != "PostToolUse");
    Some(json!({
        "repo": repo,
        "worktree": at.worktree,
        "cwd": cwd,
        "agent": agent,
        "session": session,
        "event": event,
        "branch": at.branch,
        "prompt": text("prompt"),
        "message": message,
        "kind": text("notification_type"),
        "file": file,
        "at_ms": now_ms,
    }))
}

fn send(mut msg: Value) -> bool {
    msg["id"] = json!(1);
    let Ok(stream) = UnixStream::connect(crate::client::socket_path()) else { return false };
    let _ = stream.set_read_timeout(Some(WAIT));
    let _ = stream.set_write_timeout(Some(WAIT));
    let Ok(mut writer) = stream.try_clone() else { return false };
    if writeln!(writer, "{msg}").is_err() {
        return false;
    }
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
        if serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("id").cloned()) == Some(json!(1)) {
            return true;
        }
        line.clear();
    }
    true
}

/// Kept for the background service to read when it next starts; the hook never starts it.
fn spool(dir: &Path, params: &Value) {
    let file = dir.join("spool.jsonl");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > MAX_SPOOL) {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{params}");
    }
}

/// Runs from an agent CLI's hook. It never fails and never prints, so the agent goes on whatever happens here.
pub fn run(agent: &str) {
    let mut input = String::new();
    if std::io::stdin().take(MAX_INPUT).read_to_string(&mut input).is_err() {
        return;
    }
    if let Some(pane) = std::env::var(PANE_ENV).ok().filter(|p| !p.is_empty()) {
        if let Some(msg) = request(&pane, agent, &input) {
            send(msg);
        }
        return;
    }
    if std::env::var_os("THREADLINE_FEATURE").is_some() {
        return;
    }
    let dir = crate::client::data_dir().join("capture");
    let Some(collected) = std::fs::read_to_string(dir.join("repos.json")).ok().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok()).filter(|l| !l.is_empty()) else { return };
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let Some(params) = outside(agent, &input, std::env::current_dir().ok().as_deref(), &collected, now_ms) else { return };
    if !send(json!({ "method": "capture.report", "params": params })) {
        spool(&dir, &params);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_claude_code_and_codex_send() {
        let claude = r#"{"session_id":"s","hook_event_name":"Notification","message":"Claude needs your permission to use Bash","notification_type":"permission_prompt","cwd":"/x"}"#;
        let v = request("p1", "claude_code", claude).expect("a request");
        assert_eq!(v["method"], "term_agents.report");
        assert_eq!(v["params"]["event"], "Notification");
        assert_eq!(v["params"]["kind"], "permission_prompt");
        let codex = r#"{"hook_event_name":"UserPromptSubmit","prompt":"fix it","turn_id":"t"}"#;
        assert_eq!(request("p1", "codex", codex).expect("a request")["params"]["prompt"], "fix it");
        assert!(request("p1", "codex", "not json").is_none());
        assert!(request("p1", "codex", "{}").is_none());
        let parsed: tl_api::Request = serde_json::from_value(request("p1", "codex", codex).expect("a request")).expect("the service reads it");
        assert!(matches!(parsed, tl_api::Request::TermAgentReport { .. }));
    }

    #[test]
    fn a_session_in_a_collected_repository_or_its_worktree_is_reported() {
        let d = std::env::temp_dir().join(format!("tl-hook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (repo, tree, other) = (d.join("api"), d.join("elsewhere/api-eng-7"), d.join("notes"));
        std::fs::create_dir_all(repo.join(".git/worktrees/api-eng-7")).expect("dir");
        std::fs::create_dir_all(repo.join("app")).expect("dir");
        std::fs::create_dir_all(tree.join("app")).expect("dir");
        std::fs::create_dir_all(other.join(".git")).expect("dir");
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").expect("write");
        std::fs::write(tree.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/api-eng-7").display())).expect("write");
        std::fs::write(repo.join(".git/worktrees/api-eng-7/commondir"), "../..\n").expect("write");
        std::fs::write(repo.join(".git/worktrees/api-eng-7/HEAD"), "ref: refs/heads/feature/ENG-7-export\n").expect("write");
        assert_eq!(checkout(&tree.join("app")), Some(Checkout { repo: repo.clone(), worktree: tree.clone(), branch: Some("feature/ENG-7-export".into()) }));

        let collected = vec![repo.to_string_lossy().into_owned()];
        let hook = |cwd: &Path, more: &str| format!(r#"{{"session_id":"abc","hook_event_name":"UserPromptSubmit","prompt":"export the rows","cwd":"{}"{more}}}"#, cwd.display());
        let v = outside("claude_code", &hook(&tree.join("app"), ""), None, &collected, 1_000).expect("reported");
        assert_eq!((v["repo"].as_str(), v["worktree"].as_str(), v["branch"].as_str()), (collected.first().map(String::as_str), tree.to_str(), Some("feature/ENG-7-export")));
        assert_eq!((v["session"].as_str(), v["prompt"].as_str(), v["at_ms"].as_i64()), (Some("abc"), Some("export the rows"), Some(1_000)));
        let parsed: tl_api::Request = serde_json::from_value(json!({ "method": "capture.report", "params": v })).expect("the service reads it");
        assert!(matches!(parsed, tl_api::Request::CaptureReport { .. }));

        assert!(outside("claude_code", &hook(&repo, ""), None, &collected, 1).is_some(), "the repository itself");
        assert!(outside("claude_code", &hook(&other, ""), None, &collected, 1).is_none(), "a repository nobody agreed to collect");
        assert!(outside("claude_code", &hook(&repo, ""), None, &[], 1).is_none());
        assert!(outside("claude_code", &hook(&repo.join(".threadline/worktrees/FEAT-1"), ""), None, &collected, 1).is_none(), "Threadline's own feature folders are its features");
        assert!(outside("claude_code", &hook(&repo, "").replace("UserPromptSubmit", "PreCompact"), None, &collected, 1).is_none());

        let edit = format!(r#"{{"hook_event_name":"PostToolUse","tool_name":"Edit","tool_input":{{"file_path":"{}/app/export.py"}}}}"#, repo.display());
        let v = outside("codex", &edit, Some(&repo.join("app")), &collected, 86_400_000 * 3).expect("reported");
        assert!(v["file"].as_str().is_some_and(|f| f.ends_with("app/export.py")));
        assert!(v["session"].as_str().is_some_and(|s| s.ends_with("-3")), "a session without an id is one per folder and day: {}", v["session"]);
        let read = edit.replace("\"Edit\"", "\"Read\"");
        assert!(outside("codex", &read, Some(&repo), &collected, 1).expect("reported")["file"].is_null());
        let _ = std::fs::remove_dir_all(&d);
    }

    struct Recorded {
        name: String,
        agent: String,
        meta: Value,
        hooks: String,
    }

    /// Hook calls the real CLIs made, recorded by `scripts/record-transcript.mjs`.
    fn recorded() -> Vec<Recorded> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tl-testkit/transcripts");
        let mut out = Vec::new();
        for agent in ["claude_code", "codex"] {
            for version in std::fs::read_dir(root.join(agent)).expect("recordings").flatten() {
                for scenario in std::fs::read_dir(version.path()).into_iter().flatten().flatten() {
                    let (Ok(meta), Ok(hooks)) = (std::fs::read_to_string(scenario.path().join("meta.json")), std::fs::read_to_string(scenario.path().join("hooks.jsonl"))) else { continue };
                    let meta: Value = serde_json::from_str(&meta).expect("meta.json");
                    out.push(Recorded { name: format!("{agent} {} {}", meta["version"].as_str().unwrap_or("?"), meta["scenario"].as_str().unwrap_or("?")), agent: agent.into(), meta, hooks });
                }
            }
        }
        assert!(out.iter().any(|r| r.agent == "claude_code") && out.iter().any(|r| r.agent == "codex"));
        out
    }

    fn texts(v: &Value) -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
    }

    #[test]
    fn recorded_hook_calls_become_the_states_the_session_went_through() {
        use tl_core::term_agent::{hook_outcome, HookCall, HookOutcome, TermAgentState};
        for r in recorded() {
            let (mut states, mut title, mut waiting): (Vec<&str>, Option<String>, Option<String>) = (Vec::new(), None, None);
            for line in r.hooks.lines() {
                let req = request("p1", &r.agent, line).unwrap_or_else(|| panic!("{}: a hook call isn't read: {line}", r.name));
                let parsed: tl_api::Request = serde_json::from_value(req).unwrap_or_else(|e| panic!("{}: the service can't read it: {e}", r.name));
                let tl_api::Request::TermAgentReport { event, prompt, message, kind, .. } = parsed else { panic!("{}: not a report", r.name) };
                match hook_outcome(&HookCall { event, prompt, message, kind }) {
                    HookOutcome::Set { state, title: t, detail } => {
                        let s = match state {
                            TermAgentState::Working => "working",
                            TermAgentState::Waiting => "waiting",
                            TermAgentState::Done => "done",
                            TermAgentState::Error => "error",
                        };
                        if states.last() != Some(&s) {
                            states.push(s);
                        }
                        title = t.or(title);
                        if state == TermAgentState::Waiting {
                            waiting = detail;
                        }
                    }
                    HookOutcome::Clear => states.push("gone"),
                    HookOutcome::Ignore => {}
                }
            }
            let want = &r.meta["expect"]["hooks"];
            assert_eq!(states, texts(&want["states"]), "{}: the states its hooks report", r.name);
            let start: String = want["title"].as_str().unwrap_or_default().chars().take(100).collect();
            assert!(title.as_deref().is_some_and(|t| !start.is_empty() && t.starts_with(&start)), "{}: the title is the prompt: {title:?}", r.name);
            if let Some(why) = want["waiting_for"].as_str() {
                assert_eq!(waiting.as_deref(), Some(why), "{}: what it waited for", r.name);
            }
        }
    }

    #[test]
    fn recorded_hook_calls_from_an_outside_session_are_collected_with_the_files_it_wrote() {
        let d = std::env::temp_dir().join(format!("tl-hook-recorded-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(".git")).expect("dir");
        std::fs::write(d.join(".git/HEAD"), "ref: refs/heads/main\n").expect("write");
        let here = d.to_string_lossy().into_owned();
        let collected = vec![here.clone()];
        for r in recorded() {
            let (mut sessions, mut prompts, mut files): (Vec<String>, Vec<String>, Vec<String>) = (Vec::new(), Vec::new(), Vec::new());
            for line in r.hooks.lines() {
                let Some(v) = outside(&r.agent, &line.replace("/work/repo", &here), None, &collected, 1_000) else { continue };
                let parsed: tl_api::Request = serde_json::from_value(json!({ "method": "capture.report", "params": v })).unwrap_or_else(|e| panic!("{}: the service can't read it: {e}", r.name));
                assert!(matches!(parsed, tl_api::Request::CaptureReport { .. }));
                assert_eq!(v["branch"], "main", "{}", r.name);
                let text = |k: &str| v[k].as_str().map(|s| s.replace(&here, "/work/repo"));
                sessions.extend(text("session").filter(|s| !sessions.contains(s)));
                prompts.extend(text("prompt"));
                files.extend(text("file").filter(|f| !files.contains(f)));
            }
            let want = &r.meta["expect"]["hooks"];
            assert_eq!(sessions.len(), 1, "{}: one session: {sessions:?}", r.name);
            assert!(sessions[0].starts_with("00000000-0000-4000-8000-"), "{}: under the id the CLI gave it, not one made up from the folder: {}", r.name, sessions[0]);
            assert_eq!(prompts, [r.meta["prompt"].as_str().unwrap_or_default()], "{}: what was asked", r.name);
            assert_eq!(files, texts(&want["files"]), "{}: the files it wrote", r.name);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
