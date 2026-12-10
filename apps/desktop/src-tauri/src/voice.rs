use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

pub const EVENT: &str = "voice://event";

/// The dictation helper that is listening now, if any.
#[derive(Default)]
pub struct Voice {
    current: Mutex<Option<(u64, Child, ChildStdin)>>,
    next: Mutex<u64>,
}

fn helper() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join("threadline-voice");
    candidate.exists().then_some(candidate)
}

fn lang_tag(lang: &str) -> &'static str {
    if lang.starts_with("ko") {
        "ko-KR"
    } else {
        "en-US"
    }
}

impl Voice {
    fn send(&self, line: &str) {
        if let Ok(mut cur) = self.current.lock()
            && let Some((_, _, stdin)) = cur.as_mut()
        {
            let _ = writeln!(stdin, "{line}");
            let _ = stdin.flush();
        }
    }

    fn end(&self, session: u64) {
        if let Ok(mut cur) = self.current.lock()
            && cur.as_ref().is_some_and(|(id, _, _)| *id == session)
            && let Some((_, mut child, _)) = cur.take()
        {
            let _ = child.wait();
        }
    }
}

/// Whether dictation can work here and whether the microphone is already allowed.
#[tauri::command]
pub fn voice_status() -> Value {
    let Some(bin) = helper() else { return serde_json::json!({ "available": false }) };
    let out = Command::new(bin).arg("--check").stdin(Stdio::null()).output();
    let status = out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().and_then(|l| serde_json::from_str::<Value>(l).ok()));
    serde_json::json!({ "available": status.is_some(), "mic": status.and_then(|s| s.get("mic").cloned()) })
}

/// Starts listening; what the helper hears arrives as `voice://event` payloads tagged with the returned session.
#[tauri::command]
pub fn voice_start(lang: String, app: AppHandle, voice: State<'_, Arc<Voice>>) -> Result<u64, String> {
    let bin = helper().ok_or("unavailable")?;
    voice_cancel(voice.clone());
    let mut child = Command::new(bin)
        .args(["--lang", lang_tag(&lang)])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("no output")?;
    let stdin = child.stdin.take().ok_or("no input")?;
    let session = {
        let mut n = voice.next.lock().map_err(|_| "lock")?;
        *n += 1;
        *n
    };
    *voice.current.lock().map_err(|_| "lock")? = Some((session, child, stdin));
    let owner = voice.inner().clone();
    std::thread::spawn(move || {
        let mut ended = false;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(mut msg) = serde_json::from_str::<Value>(&line) else { continue };
            let kind = msg.get("event").and_then(Value::as_str).unwrap_or_default().to_string();
            ended |= matches!(kind.as_str(), "final" | "error" | "cancelled");
            msg["session"] = session.into();
            let _ = app.emit(EVENT, msg);
        }
        if !ended {
            let _ = app.emit(EVENT, serde_json::json!({ "event": "error", "code": "failed", "session": session }));
        }
        owner.end(session);
    });
    Ok(session)
}

/// Stops listening; the words heard so far arrive as a `final` event.
#[tauri::command]
pub fn voice_stop(voice: State<'_, Arc<Voice>>) {
    voice.send("stop");
}

#[tauri::command]
pub fn voice_cancel(voice: State<'_, Arc<Voice>>) {
    voice.send("cancel");
    if let Ok(mut cur) = voice.current.lock()
        && let Some((_, mut child, stdin)) = cur.take()
    {
        drop(stdin);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}
