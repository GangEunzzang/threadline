use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use tl_core::t;

const BIN: &str = "codex";
const WAIT: Duration = Duration::from_secs(20);

/// One of Threadline's hooks as Codex itself lists it: Codex computes the hash and decides what counts as trusted.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed {
    key: String,
    hash: String,
    trusted: bool,
}

/// Threadline's hooks in `hooks`, read from the answer to `hooks/list`. A Codex from before hook trust reports no status, and runs every hook.
fn ours(answer: &Value, hooks: &Path) -> Vec<Listed> {
    let same = |p: &str| Path::new(p) == hooks || std::fs::canonicalize(p).ok().zip(std::fs::canonicalize(hooks).ok()).is_some_and(|(a, b)| a == b);
    let mut out: Vec<Listed> = Vec::new();
    for h in answer.get("data").and_then(Value::as_array).into_iter().flatten().flat_map(|d| d.get("hooks").and_then(Value::as_array).into_iter().flatten()) {
        let text = |k: &str| h.get(k).and_then(Value::as_str);
        let (Some(key), Some(command), Some(source), Some(hash), Some(status)) = (text("key"), text("command"), text("sourcePath"), text("currentHash"), text("trustStatus")) else { continue };
        if !crate::agent_hooks::is_threadline(command) || !same(source) || out.iter().any(|l| l.key == key) {
            continue;
        }
        out.push(Listed { key: key.to_string(), hash: hash.to_string(), trusted: status == "trusted" });
    }
    out
}

/// The edit Codex's own "Trust all" makes, for these hooks only.
fn grant(untrusted: &[Listed]) -> Value {
    let state: serde_json::Map<String, Value> = untrusted.iter().map(|l| (l.key.clone(), json!({ "trusted_hash": l.hash }))).collect();
    json!({ "edits": [{ "keyPath": "hooks.state", "value": state, "mergeStrategy": "upsert" }], "reloadUserConfig": true })
}

/// A short conversation with `codex app-server`, which ends when this is dropped.
struct Server {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next: u64,
    until: Instant,
}

impl Server {
    fn start(home: &Path) -> Result<Self, String> {
        let mut child = Command::new(BIN).arg("app-server").current_dir(home).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("codex: {e}"))?;
        let (stdin, stdout) = (child.stdin.take().ok_or("codex: no input")?, child.stdout.take().ok_or("codex: no output")?);
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut s = Server { child, stdin, lines, next: 0, until: Instant::now() + WAIT };
        s.ask("initialize", json!({ "clientInfo": { "name": "threadline", "title": "Threadline", "version": env!("CARGO_PKG_VERSION") } }))?;
        writeln!(s.stdin, "{}", json!({ "method": "initialized" })).map_err(|e| format!("codex: {e}"))?;
        Ok(s)
    }

    fn ask(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        writeln!(self.stdin, "{}", json!({ "id": id, "method": method, "params": params })).map_err(|e| format!("codex: {e}"))?;
        loop {
            let left = self.until.checked_duration_since(Instant::now()).ok_or_else(|| format!("codex didn't answer {method} in time"))?;
            let line = self.lines.recv_timeout(left).map_err(|_| format!("codex didn't answer {method}"))?;
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            if v.get("id").and_then(Value::as_u64) != Some(id) || v.get("method").is_some() {
                continue;
            }
            if let Some(e) = v.get("error") {
                return Err(format!("codex {method}: {}", e.get("message").and_then(Value::as_str).unwrap_or("failed")));
            }
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    fn hooks(&mut self, home: &Path, hooks: &Path) -> Result<Vec<Listed>, String> {
        Ok(ours(&self.ask("hooks/list", json!({ "cwds": [home] }))?, hooks))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).ok().map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()))
}

type Seen = ((PathBuf, Stamp, Stamp), bool);

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// True when Codex has Threadline's hooks but won't run them. Codex is asked again only after its hooks or its settings change.
pub fn untrusted(home: &Path, hooks: &Path, text: &str) -> bool {
    if !text.contains(crate::agent_hooks::ENV) && !text.contains(crate::context_hook::MARK) {
        return false;
    }
    let at = (hooks.to_path_buf(), stamp(hooks), stamp(&hooks.with_file_name("config.toml")));
    if let Some((seen, answer)) = SEEN.lock().ok().and_then(|s| s.clone())
        && seen == at
    {
        return answer;
    }
    let answer = Server::start(home).and_then(|mut s| s.hooks(home, hooks)).is_ok_and(|all| all.iter().any(|l| !l.trusted));
    if let Ok(mut s) = SEEN.lock() {
        *s = Some((at, answer));
    }
    answer
}

/// Records Threadline's hooks, and no others, as trusted in Codex's own settings, with the hashes Codex computed.
pub fn trust(home: &Path, hooks: &Path) -> Result<(), String> {
    let mut server = Server::start(home).map_err(|e| t!("Couldn't ask Codex to trust the hooks: {e}. Start codex and choose “Trust all and continue”.", "Codex에 훅 신뢰를 요청하지 못했어요: {e}. codex를 실행해 “Trust all and continue”를 골라 주세요.", e = e))?;
    let waiting: Vec<Listed> = server.hooks(home, hooks)?.into_iter().filter(|l| !l.trusted).collect();
    if waiting.is_empty() {
        return Ok(());
    }
    server.ask("config/batchWrite", grant(&waiting))?;
    let left = server.hooks(home, hooks)?.into_iter().filter(|l| !l.trusted).count();
    if left > 0 {
        return Err(t!("Codex still doesn't trust {n} of Threadline's hooks. Start codex and choose “Trust all and continue”.", "Codex가 Threadline 훅 {n}개를 아직 신뢰하지 않아요. codex를 실행해 “Trust all and continue”를 골라 주세요.", n = left));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOOKS: &str = "/home/dev/.codex/hooks.json";

    fn listed() -> Value {
        let ours = "\"${THREADLINE_AGENT_HOOK:-/Applications/Threadline.app/Contents/MacOS/threadline}\" agent-hook codex >/dev/null 2>&1 || true";
        let hook = |event: &str, n: u32, command: &str, source: &str, status: &str| json!({ "key": format!("{source}:{event}:{n}:0"), "eventName": event, "command": command, "sourcePath": source, "currentHash": format!("sha256:{event}{n}"), "trustStatus": status, "enabled": true });
        json!({ "data": [
            { "cwd": "/home/dev", "hooks": [
                hook("stop", 0, "echo mine", HOOKS, "untrusted"),
                hook("stop", 1, ours, HOOKS, "untrusted"),
                hook("user_prompt_submit", 0, ours, HOOKS, "trusted"),
                hook("post_tool_use", 0, ours, HOOKS, "modified"),
                hook("stop", 0, ours, "/work/repo/.codex/hooks.json", "untrusted"),
                { "key": "old", "command": ours, "sourcePath": HOOKS },
            ] },
            { "cwd": "/elsewhere", "hooks": [hook("stop", 1, ours, HOOKS, "untrusted")] },
        ] })
    }

    #[test]
    fn only_threadlines_own_hooks_in_codex_home_are_read_and_each_once() {
        let all = ours(&listed(), Path::new(HOOKS));
        let keys: Vec<(&str, bool)> = all.iter().map(|l| (l.key.as_str(), l.trusted)).collect();
        assert_eq!(keys, [("/home/dev/.codex/hooks.json:stop:1:0", false), ("/home/dev/.codex/hooks.json:user_prompt_submit:0:0", true), ("/home/dev/.codex/hooks.json:post_tool_use:0:0", false)]);
    }

    #[test]
    fn the_grant_names_only_the_hooks_that_wait_with_the_hash_codex_gave() {
        let waiting: Vec<Listed> = ours(&listed(), Path::new(HOOKS)).into_iter().filter(|l| !l.trusted).collect();
        let edit = grant(&waiting);
        let state = edit["edits"][0]["value"].as_object().expect("a table");
        assert_eq!(state.len(), 2);
        assert_eq!(state["/home/dev/.codex/hooks.json:stop:1:0"], json!({ "trusted_hash": "sha256:stop1" }));
        assert_eq!(state["/home/dev/.codex/hooks.json:post_tool_use:0:0"], json!({ "trusted_hash": "sha256:post_tool_use0" }));
        assert!(!edit.to_string().contains("echo mine") && !edit.to_string().contains("stop:0:0"), "someone else's hook is never trusted on their behalf");
        assert_eq!((edit["edits"][0]["keyPath"].as_str(), edit["edits"][0]["mergeStrategy"].as_str()), (Some("hooks.state"), Some("upsert")));
    }

    #[test]
    fn a_file_without_threadlines_hooks_never_starts_codex() {
        assert!(!untrusted(Path::new("/nowhere"), Path::new("/nowhere/hooks.json"), r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo mine"}]}]}}"#));
    }
}
