use super::session::{feature_id, Session};
use super::tools::Reply;
use crate::fail::Fail;
use crate::parse;
use serde_json::{json, Value};
use tl_api::Request;
use tl_core::device::{DeviceCmd, DeviceReply};

fn send(s: &mut Session, args: &Value, cmd: DeviceCmd) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let reply: DeviceReply = parse(s.call(Request::DeviceRun { repo, id, cmd, you: None })?)?;
    Ok(Reply::new(reply.text, reply.data))
}

/// The tool's arguments as the command `cmd`; names match the command's fields.
pub fn command(args: &Value, cmd: &str) -> Result<DeviceCmd, Fail> {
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

pub fn gesture(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let kind = args.get("kind").and_then(Value::as_str).unwrap_or("swipe");
    let c = match kind {
        "swipe" => command(args, "swipe")?,
        "long_press" => {
            let mut v = args.clone();
            if v.get("hold_ms").is_none() {
                v["hold_ms"] = json!(800);
            }
            command(&v, "tap")?
        }
        "pinch" => DeviceCmd::Pinch { scale: args.get("scale").and_then(Value::as_f64).unwrap_or(2.0) },
        other => return Err(Fail::usage(format!("kind takes swipe, long_press or pinch, not {other}."))),
    };
    send(s, args, c)
}

pub fn screenshot(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let mut reply = run(s, args, "screenshot")?;
    if args.get("inline").and_then(Value::as_bool).unwrap_or(false)
        && let Some(path) = reply.data.get("path").and_then(Value::as_str)
    {
        use base64::Engine;
        let bytes = std::fs::read(path).map_err(|e| Fail::from(format!("Couldn't read {path}: {e}")))?;
        let mime = if bytes.starts_with(&[0xFF, 0xD8]) { "image/jpeg" } else { "image/png" };
        reply.image = Some((mime.into(), base64::engine::general_purpose::STANDARD.encode(bytes)));
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_arguments_become_commands() {
        assert_eq!(command(&json!({ "id": "FEAT-1", "target": "e3" }), "tap").ok(), Some(DeviceCmd::Tap { target: Some("e3".into()), x: None, y: None, hold_ms: None }));
        assert_eq!(command(&json!({ "id": "FEAT-1", "x": 0.5, "y": 0.25 }), "tap").ok(), Some(DeviceCmd::Tap { target: None, x: Some(0.5), y: Some(0.25), hold_ms: None }));
        assert!(matches!(command(&json!({ "id": "FEAT-1", "text": "Saved", "timeout_seconds": 2.5 }), "wait"), Ok(DeviceCmd::Wait { text: Some(t), timeout_ms: Some(2500), .. }) if t == "Saved"));
        assert!(command(&json!({ "id": "FEAT-1" }), "type").is_err());
        assert!(command(&json!({ "id": "FEAT-1", "x1": 0.5 }), "swipe").is_err());
    }
}
