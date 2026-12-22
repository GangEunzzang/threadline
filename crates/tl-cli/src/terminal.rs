//! `threadline terminal …`: the feature's terminals, for agents and scripts.

use crate::fail::Fail;
use crate::parse;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tl_api::{Request, TermText};
use tl_core::terminal::{PaneKind, SplitDir, TermLayout};
use tl_core::FeatureId;

pub type Call<'a> = &'a mut dyn FnMut(Request) -> Result<Value, Fail>;

/// The most text one `send` types, so a mistake can't pour a file into a shell.
pub const MAX_SEND: usize = 16 * 1024;
const DEFAULT_LINES: usize = 200;
const MAX_LINES: usize = 2000;
const POLL: Duration = Duration::from_millis(200);

/// What `wait` waits for; with nothing asked, a pane that has been quiet for two seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Until {
    pub text: Option<String>,
    pub exit: bool,
    pub idle_s: Option<f64>,
    /// Only output written past this byte count is looked at and returned.
    pub after: Option<u64>,
}

pub fn dir(word: Option<&str>) -> Result<SplitDir, Fail> {
    match word.unwrap_or("right") {
        "right" | "vertical" | "v" => Ok(SplitDir::Right),
        "down" | "horizontal" | "h" => Ok(SplitDir::Down),
        other => Err(Fail::usage(format!("Split right or down, not {other}."))),
    }
}

/// The last `lines` lines of `text`.
pub fn tail(text: &str, lines: usize) -> &str {
    let mut from = text.len();
    let mut seen = 0;
    for (i, _) in text.rmatch_indices('\n') {
        seen += 1;
        if seen == lines {
            from = i + 1;
            break;
        }
        from = 0;
    }
    if seen < lines { text } else { &text[from..] }
}

pub fn lines(raw: Option<u64>) -> usize {
    raw.map_or(DEFAULT_LINES, |n| (n as usize).clamp(1, MAX_LINES))
}

pub fn list(call: Call, repo: &str, id: &FeatureId) -> Result<(Value, String), Fail> {
    let layout: TermLayout = parse(call(Request::TermLayout { repo: repo.to_string(), id: id.clone() })?)?;
    let focused = layout.focused().map(|p| p.id.clone());
    let mut rows = Vec::new();
    for (i, tab) in layout.tabs.iter().enumerate() {
        for pane in tab.root.panes() {
            let open = call(Request::TermRead { repo: repo.to_string(), pane: pane.id.clone(), after: Some(u64::MAX) }).ok();
            let running = open.as_ref().and_then(|v| v.get("running")).and_then(Value::as_bool);
            let kind = match &pane.kind {
                PaneKind::Shell => "shell".to_string(),
                PaneKind::Agent { agent, .. } => agent.clone(),
            };
            rows.push(json!({
                "pane": pane.id,
                "tab": i + 1,
                "kind": kind,
                "title": pane.title,
                "state": match running { Some(true) => "running", Some(false) => "exited", None => "closed" },
                "focused": focused.as_deref() == Some(pane.id.as_str()),
            }));
        }
    }
    let text = if rows.is_empty() {
        format!("No terminals in {id}. Open one with: threadline terminal create {id}")
    } else {
        let mut t = format!("{:<40} {:<4} {:<12} {:<8} TITLE\n", "PANE", "TAB", "KIND", "STATE");
        for r in &rows {
            let mark = if r["focused"] == json!(true) { " *" } else { "" };
            t.push_str(&format!("{:<40} {:<4} {:<12} {:<8} {}{mark}\n", r["pane"].as_str().unwrap_or(""), r["tab"], r["kind"].as_str().unwrap_or(""), r["state"].as_str().unwrap_or(""), r["title"].as_str().unwrap_or("")));
        }
        t
    };
    Ok((Value::Array(rows), text))
}

pub fn read(call: Call, repo: &str, pane: &str, keep: usize, after: Option<u64>) -> Result<(Value, String), Fail> {
    let out: TermText = parse(call(Request::TermRead { repo: repo.to_string(), pane: pane.to_string(), after })?)?;
    let text = tail(&out.text, keep).to_string();
    Ok((json!({ "text": text, "running": out.running, "exit_code": out.exit_code, "end": out.end }), text))
}

/// Types `text` (and Enter) and answers with where the pane's output stood just before, for `wait --after`.
pub fn send(call: Call, repo: &str, pane: &str, text: &str, enter: bool) -> Result<(Value, String), Fail> {
    if text.len() > MAX_SEND {
        return Err(Fail::usage(format!("That's {} bytes; one send types at most {MAX_SEND}.", text.len())).with_fix("Write long input to a file and run a command that reads it."));
    }
    let before = call(Request::TermRead { repo: repo.to_string(), pane: pane.to_string(), after: Some(u64::MAX) }).ok().and_then(|v| parse::<TermText>(v).ok());
    let mut data = text.to_string();
    if enter {
        data.push('\r');
    }
    call(Request::TermWrite { repo: repo.to_string(), pane: pane.to_string(), data })?;
    let end = before.as_ref().map_or(0, |b| b.end);
    let said = if before.is_none() { "Woke the terminal and sent." } else { "Sent." };
    Ok((json!({ "pane": pane, "end": end, "woke": before.is_none() }), format!("{said} Wait for what it prints with: threadline terminal wait {pane} --after {end} --text \"<text>\"")))
}

pub struct Waited {
    pub data: Value,
    pub text: String,
    pub met: bool,
}

/// Polls the pane until what `until` asks for shows, its program ends, or `timeout` passes.
pub fn wait(call: Call, repo: &str, pane: &str, until: &Until, timeout: Duration, keep: usize) -> Result<Waited, Fail> {
    let started = Instant::now();
    let idle = until.idle_s.or((until.text.is_none() && !until.exit).then_some(2.0)).map(|s| Duration::from_secs_f64(s.clamp(0.2, 600.0)));
    let mut last_end = None;
    let mut quiet_since = Instant::now();
    loop {
        let out: TermText = parse(call(Request::TermRead { repo: repo.to_string(), pane: pane.to_string(), after: until.after })?)?;
        if last_end != Some(out.end) {
            last_end = Some(out.end);
            quiet_since = Instant::now();
        }
        let found = until.text.as_deref().is_some_and(|t| out.text.contains(t));
        let exited = !out.running;
        let quiet = idle.is_some_and(|d| quiet_since.elapsed() >= d);
        let wanted = found || (until.exit && exited) || quiet;
        let reason = if found {
            "text"
        } else if until.exit && exited {
            "exit"
        } else if wanted {
            "idle"
        } else if exited {
            "exited"
        } else if started.elapsed() >= timeout {
            "timeout"
        } else {
            std::thread::sleep(POLL);
            continue;
        };
        let text = tail(&out.text, keep).to_string();
        let data = json!({ "pane": pane, "reason": reason, "text": text, "running": out.running, "exit_code": out.exit_code, "end": out.end });
        return Ok(Waited { data, text, met: wanted });
    }
}

pub fn split(call: Call, repo: &str, id: &FeatureId, pane: Option<&str>, dir: SplitDir, agent: Option<String>) -> Result<(Value, String), Fail> {
    let new = call(Request::TermSplit { repo: repo.to_string(), id: id.clone(), pane: pane.map(str::to_string), dir, agent })?;
    let name = new.as_str().unwrap_or_default().to_string();
    Ok((json!({ "pane": name }), format!("{name}\nSplit in {id}. Type into it with: threadline terminal send {name} \"<text>\"")))
}

pub fn create(call: Call, repo: &str, id: &FeatureId, agent: Option<String>, title: Option<&str>) -> Result<(Value, String), Fail> {
    let new = call(Request::TermNew { repo: repo.to_string(), id: id.clone(), agent, title: title.map(str::to_string) })?;
    let name = new.as_str().unwrap_or_default().to_string();
    Ok((json!({ "pane": name }), format!("{name}\nOpened in {id}. Type into it with: threadline terminal send {name} \"<text>\"")))
}

pub fn close(call: Call, repo: &str, id: &FeatureId, pane: &str) -> Result<(Value, String), Fail> {
    let left: TermLayout = parse(call(Request::TermClose { repo: repo.to_string(), id: id.clone(), pane: pane.to_string() })?)?;
    Ok((json!({ "closed": pane, "left": left.panes().len() }), format!("Closed {pane}. {} left in {id}.", left.panes().len())))
}

pub fn rename(call: Call, repo: &str, id: &FeatureId, pane: &str, title: Option<&str>) -> Result<(Value, String), Fail> {
    call(Request::TermRename { repo: repo.to_string(), id: id.clone(), pane: pane.to_string(), title: title.map(str::to_string) })?;
    Ok((json!({ "pane": pane, "title": title }), match title {
        Some(t) => format!("{pane} is now “{t}”."),
        None => format!("{pane} shows what runs in it again."),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn keeps_the_last_lines() {
        assert_eq!(tail("a\nb\nc", 2), "b\nc");
        assert_eq!(tail("a\nb\nc", 9), "a\nb\nc");
        assert_eq!(tail("a\nb\nc\n", 1), "");
        assert_eq!(tail("", 3), "");
        assert_eq!(lines(None), 200);
        assert_eq!(lines(Some(999_999)), 2000);
        assert_eq!(dir(Some("down")).ok(), Some(SplitDir::Down));
        assert_eq!(dir(None).ok(), Some(SplitDir::Right));
        assert!(dir(Some("sideways")).is_err());
    }

    fn pane(text: &'static [&'static str], running_until: usize) -> impl FnMut(Request) -> Result<Value, Fail> {
        let n = RefCell::new(0usize);
        move |req| {
            let Request::TermRead { .. } = req else { return Ok(Value::Null) };
            let i = *n.borrow();
            *n.borrow_mut() += 1;
            let shown = text[i.min(text.len() - 1)];
            Ok(json!({ "text": shown, "running": i < running_until, "exit_code": if i < running_until { Value::Null } else { json!(0) }, "end": shown.len() }))
        }
    }

    #[test]
    fn waits_for_text_exit_or_quiet() {
        let mut shows = pane(&["$ npm test", "$ npm test\nrunning", "$ npm test\nrunning\n12 passed"], 99);
        let w = wait(&mut shows, "/r", "p1", &Until { text: Some("12 passed".into()), ..Until::default() }, Duration::from_secs(5), 50).expect("waits");
        assert!(w.met);
        assert_eq!(w.data["reason"], "text");
        assert!(w.text.ends_with("12 passed"));

        let mut ends = pane(&["building", "built"], 1);
        let w = wait(&mut ends, "/r", "p1", &Until { exit: true, ..Until::default() }, Duration::from_secs(5), 50).expect("waits");
        assert_eq!((w.met, w.data["reason"].as_str(), w.data["exit_code"].as_i64()), (true, Some("exit"), Some(0)));

        let mut gone = pane(&["oops"], 0);
        let w = wait(&mut gone, "/r", "p1", &Until { text: Some("ready".into()), ..Until::default() }, Duration::from_secs(5), 50).expect("waits");
        assert_eq!((w.met, w.data["reason"].as_str()), (false, Some("exited")));

        let mut still = pane(&["$ "], 99);
        let w = wait(&mut still, "/r", "p1", &Until { idle_s: Some(0.2), ..Until::default() }, Duration::from_secs(5), 50).expect("waits");
        assert_eq!((w.met, w.data["reason"].as_str()), (true, Some("idle")));

        let mut never = pane(&["$ "], 99);
        let w = wait(&mut never, "/r", "p1", &Until { text: Some("ready".into()), ..Until::default() }, Duration::from_millis(300), 50).expect("waits");
        assert_eq!((w.met, w.data["reason"].as_str()), (false, Some("timeout")));
    }

    #[test]
    fn send_answers_with_where_the_output_stood_and_refuses_floods() {
        let sent = RefCell::new(Vec::new());
        let mut call = |req: Request| {
            match req {
                Request::TermRead { after, .. } => {
                    assert_eq!(after, Some(u64::MAX));
                    Ok(json!({ "text": "", "running": true, "exit_code": null, "end": 412 }))
                }
                Request::TermWrite { data, .. } => {
                    sent.borrow_mut().push(data);
                    Ok(Value::Null)
                }
                _ => Ok(Value::Null),
            }
        };
        let (data, text) = send(&mut call, "/r", "p1", "npm test", true).expect("sends");
        assert_eq!(data["end"], 412);
        assert!(text.contains("--after 412"));
        assert_eq!(sent.borrow().as_slice(), ["npm test\r"]);
        assert!(send(&mut call, "/r", "p1", &"x".repeat(MAX_SEND + 1), true).is_err_and(|e| e.code == "usage"));
    }
}
