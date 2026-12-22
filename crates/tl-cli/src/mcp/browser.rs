use super::session::{feature_id, Session};
use super::tools::Reply;
use crate::fail::Fail;
use crate::parse;
use serde_json::{json, Value};
use tl_api::Request;
use tl_core::agent_browser::{BrowserCmd, BrowserReply};

fn send(s: &mut Session, args: &Value, cmd: BrowserCmd) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let reply: BrowserReply = parse(s.call(Request::AgentBrowserRun { repo, id, cmd, you: None })?)?;
    Ok(Reply::new(reply.text, reply.data))
}

/// The tool's arguments as the command `cmd`; names match the command's fields.
pub fn command(args: &Value, cmd: &str) -> Result<BrowserCmd, Fail> {
    let mut v = match args {
        Value::Object(m) => Value::Object(m.clone()),
        _ => json!({}),
    };
    v["cmd"] = json!(cmd);
    if let Some(secs) = v.get("timeout_seconds").and_then(Value::as_f64) {
        v["timeout_ms"] = json!((secs * 1000.0) as u32);
    }
    serde_json::from_value(v).map_err(|e| Fail::usage(format!("{e}.")).with_fix("See the tool's input schema."))
}

pub fn run(s: &mut Session, args: &Value, cmd: &str) -> Result<Reply, Fail> {
    let c = command(args, cmd)?;
    send(s, args, c)
}

pub fn navigate(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let action = args.get("action").and_then(Value::as_str).unwrap_or("goto");
    let cmd = match action {
        "back" => BrowserCmd::Back,
        "forward" => BrowserCmd::Forward,
        "reload" => BrowserCmd::Reload,
        "goto" => command(args, "goto")?,
        other => return Err(Fail::usage(format!("action takes goto, back, forward or reload, not {other}."))),
    };
    send(s, args, cmd)
}

pub fn tabs(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let index = args.get("index").and_then(Value::as_u64).map(|i| i as u32);
    let cmd = match args.get("action").and_then(Value::as_str).unwrap_or("list") {
        "list" => BrowserCmd::Tabs,
        "new" => BrowserCmd::TabNew { url: args.get("url").and_then(Value::as_str).map(str::to_string) },
        "switch" => BrowserCmd::TabSwitch { index: index.ok_or_else(|| Fail::usage("Pass index, the tab number from the list."))? },
        "close" => BrowserCmd::TabClose { index },
        other => return Err(Fail::usage(format!("action takes list, new, switch or close, not {other}."))),
    };
    send(s, args, cmd)
}

pub fn check(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let checked = args.get("checked").and_then(Value::as_bool).unwrap_or(true);
    let mut a = args.clone();
    if let Some(m) = a.as_object_mut() {
        m.remove("checked");
    }
    run(s, &a, if checked { "check" } else { "uncheck" })
}

/// One or more emulation commands from one tool call; answers with each one's line.
pub fn emulate(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let get = |k: &str| args.get(k).filter(|v| !v.is_null());
    let mut cmds = Vec::new();
    if ["device", "width", "height", "dpr", "touch", "user_agent"].iter().any(|k| get(k).is_some()) {
        cmds.push(BrowserCmd::Device {
            name: get("device").and_then(Value::as_str).map(str::to_string),
            width: get("width").and_then(Value::as_u64).map(|v| v as u32),
            height: get("height").and_then(Value::as_u64).map(|v| v as u32),
            dpr: get("dpr").and_then(Value::as_f64),
            touch: get("touch").and_then(Value::as_bool),
            user_agent: get("user_agent").and_then(Value::as_str).map(str::to_string),
        });
    }
    if let Some(on) = get("offline").and_then(Value::as_bool) {
        cmds.push(BrowserCmd::Offline { on });
    }
    if get("color_scheme").is_some() || get("reduced_motion").is_some() {
        cmds.push(BrowserCmd::Media { color_scheme: get("color_scheme").and_then(Value::as_str).map(str::to_string), reduced_motion: get("reduced_motion").and_then(Value::as_str).map(str::to_string) });
    }
    if cmds.is_empty() {
        cmds.push(BrowserCmd::Device { name: None, width: None, height: None, dpr: None, touch: None, user_agent: None });
    }
    let mut lines = Vec::new();
    let mut data = Vec::new();
    for c in cmds {
        let r = send(s, args, c)?;
        lines.push(r.text);
        data.push(r.data);
    }
    Ok(Reply::new(lines.join("\n"), Value::Array(data)))
}

pub fn auth(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let clear = args.get("clear").and_then(Value::as_bool).unwrap_or(false);
    let headers: std::collections::BTreeMap<String, String> = args.get("headers").cloned().map(serde_json::from_value).transpose().map_err(|_| Fail::usage("headers is an object of names to values."))?.unwrap_or_default();
    let user = args.get("user").and_then(Value::as_str).map(str::to_string);
    let mut lines = Vec::new();
    if clear || !headers.is_empty() {
        lines.push(send(s, args, BrowserCmd::Headers { headers, clear })?.text);
    }
    if clear && user.is_none() {
        lines.push(send(s, args, BrowserCmd::Credentials { user: None, pass: None, clear: true })?.text);
    }
    if let Some(user) = user {
        let pass = args.get("password").and_then(Value::as_str).map(str::to_string);
        lines.push(send(s, args, BrowserCmd::Credentials { user: Some(user), pass, clear: false })?.text);
    }
    if lines.is_empty() {
        return Err(Fail::usage("Pass headers, a user and password, or clear."));
    }
    Ok(Reply::new(lines.join("\n"), Value::Null))
}

pub fn screenshot(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let mut reply = run(s, args, "screenshot")?;
    if args.get("inline").and_then(Value::as_bool).unwrap_or(false)
        && let Some(path) = reply.data.get("path").and_then(Value::as_str)
    {
        use base64::Engine;
        let bytes = std::fs::read(path).map_err(|e| Fail::from(format!("Couldn't read {path}: {e}")))?;
        reply.image = Some(("image/png".into(), base64::engine::general_purpose::STANDARD.encode(bytes)));
    }
    Ok(reply)
}

/// The notes the person pinned to the running app; `resolve` marks the numbered ones done first.
pub fn notes(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let all = args.get("all").and_then(Value::as_bool).unwrap_or(false);
    let numbers: Vec<u32> = args.get("resolve").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|n| n as u32).collect()).unwrap_or_default();
    let mut last = None;
    for note in numbers {
        last = Some(s.call(Request::AppNotesResolve { repo: repo.clone(), id: id.clone(), note, resolved: true })?);
    }
    let v = match last {
        Some(v) => v,
        None => s.call(Request::AppNotesGet { repo, id })?,
    };
    let view: tl_core::app_notes::AppNotesView = parse(v)?;
    let (data, text) = crate::browser::notes_reply(&view, all);
    Ok(Reply::new(text, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_arguments_become_commands() {
        let c = command(&json!({ "id": "FEAT-1", "target": "e3", "repo": "/r" }), "click").expect("click");
        assert_eq!(c, BrowserCmd::Click { target: "e3".into() });
        let w = command(&json!({ "id": "FEAT-1", "text": "Saved", "timeout_seconds": 2.5 }), "wait").expect("wait");
        assert!(matches!(w, BrowserCmd::Wait { text: Some(t), timeout_ms: Some(2500), .. } if t == "Saved"));
        assert!(command(&json!({ "id": "FEAT-1" }), "fill").is_err());
    }
}
