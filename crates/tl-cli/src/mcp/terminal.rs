use super::session::{feature_id, Session};
use super::tools::Reply;
use crate::fail::Fail;
use crate::{place, terminal};
use serde_json::{json, Value};
use std::time::Duration;

const MAX_WAIT_S: f64 = 300.0;

fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

fn pane(args: &Value) -> Result<&str, Fail> {
    text(args, "pane").ok_or_else(|| Fail::usage("Pass pane, a pane id from terminal_list.").with_fix("terminal_list shows the panes of a feature."))
}

fn agent(args: &Value) -> Result<Option<String>, Fail> {
    text(args, "agent").map(place::agent).transpose().map_err(Fail::usage)
}

fn reply((data, text): (Value, String)) -> Reply {
    Reply::new(text, data)
}

pub fn list(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let (rows, text) = terminal::list(&mut |r| s.call(r), &repo, &id)?;
    Ok(Reply::new(text, json!({ "id": id, "panes": rows })))
}

pub fn read(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let keep = terminal::lines(args.get("lines").and_then(Value::as_u64));
    let after = args.get("after").and_then(Value::as_u64);
    terminal::read(&mut |r| s.call(r), &repo, pane(args)?, keep, after).map(reply)
}

pub fn send(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let typed = args.get("text").and_then(Value::as_str).ok_or_else(|| Fail::usage("Pass text, what to type."))?;
    let enter = args.get("enter").and_then(Value::as_bool).unwrap_or(true);
    terminal::send(&mut |r| s.call(r), &repo, pane(args)?, typed, enter).map(reply)
}

pub fn wait(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let repo = s.repo(args)?;
    let until = terminal::Until {
        text: text(args, "text").map(str::to_string),
        exit: args.get("exit").and_then(Value::as_bool).unwrap_or(false),
        idle_s: args.get("idle_seconds").and_then(Value::as_f64),
        after: args.get("after").and_then(Value::as_u64),
    };
    let timeout = Duration::from_secs_f64(args.get("timeout_seconds").and_then(Value::as_f64).unwrap_or(60.0).clamp(1.0, MAX_WAIT_S));
    let keep = terminal::lines(args.get("lines").and_then(Value::as_u64));
    let w = terminal::wait(&mut |r| s.call(r), &repo, pane(args)?, &until, timeout, keep)?;
    let head = match w.data["reason"].as_str() {
        Some("text") => "The text showed.",
        Some("exit") => "The program ended.",
        Some("idle") => "The terminal went quiet.",
        Some("exited") => "The program ended before that showed.",
        _ => "Still waiting; call terminal_wait again with the same `after`.",
    };
    Ok(Reply::new(format!("{head}\n{}", w.text), w.data))
}

pub fn create(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    terminal::create(&mut |r| s.call(r), &repo, &id, agent(args)?, text(args, "title")).map(reply)
}

pub fn split(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    let dir = terminal::dir(text(args, "direction"))?;
    terminal::split(&mut |r| s.call(r), &repo, &id, text(args, "pane"), dir, agent(args)?).map(reply)
}

pub fn close(s: &mut Session, args: &Value) -> Result<Reply, Fail> {
    let id = feature_id(args)?;
    let repo = s.repo(args)?;
    terminal::close(&mut |r| s.call(r), &repo, &id, pane(args)?).map(reply)
}
