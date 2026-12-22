//! Linear for the command line and for agents over MCP: reading is free, and a write happens only when it is confirmed.

use crate::fail::Fail;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tl_api::Request;
use tl_core::linear::{LinearAsk, LinearIssue, LinearIssuePage, LinearLink, LinearView};

pub type Call<'a> = &'a mut dyn FnMut(Request) -> Result<Value, Fail>;

pub struct Said {
    pub text: String,
    pub data: Value,
}

/// Which issues to list.
#[derive(Default)]
pub struct Which {
    pub mine: bool,
    pub closed: bool,
    pub state: Option<String>,
    pub assignee: Option<String>,
    pub query: String,
}

const CONNECT: &str = "Open Threadline → Issues and connect Linear.";
const LISTED: usize = 60;

fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, Fail> {
    serde_json::from_value(v).map_err(|e| Fail::from(e.to_string()))
}

/// Linear as Threadline keeps it for the repository, read once from Linear first when nothing was read yet.
fn view(call: Call, repo: &str) -> Result<LinearView, Fail> {
    let mut v: LinearView = parse(call(Request::LinearGet { repo: repo.to_string() })?)?;
    match v.link {
        LinearLink::NotConnected => return Err(Fail::from("Linear isn't connected.".to_string()).with_fix(CONNECT)),
        LinearLink::Revoked => return Err(Fail::from("Linear no longer accepts the saved key.".to_string()).with_fix(CONNECT)),
        LinearLink::Connected => {}
    }
    if v.synced_ms.is_none() {
        call(Request::LinearSync { repo: repo.to_string(), force: Some(true) })?;
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(300));
            v = parse(call(Request::LinearGet { repo: repo.to_string() })?)?;
            if v.synced_ms.is_some() || (!v.syncing && v.problem.is_some()) {
                break;
            }
        }
    }
    if v.picked.is_empty() {
        return Err(Fail::from("This repository shows no Linear team yet.".to_string()).with_fix("Open Threadline → Issues and pick its teams."));
    }
    Ok(v)
}

fn open(v: &LinearView, i: &LinearIssue) -> bool {
    v.state(i).is_none_or(|s| s.kind.open())
}

pub fn status(call: Call, repo: &str) -> Result<Said, Fail> {
    let raw = call(Request::LinearGet { repo: repo.to_string() })?;
    let v: LinearView = parse(raw.clone())?;
    let text = match (&v.link, &v.workspace) {
        (LinearLink::NotConnected, _) => format!("Linear: not connected. {CONNECT}"),
        (LinearLink::Revoked, _) => format!("Linear: the saved key was turned down. {CONNECT}"),
        (LinearLink::Connected, None) => "Linear: connected; nothing read yet.".to_string(),
        (LinearLink::Connected, Some(ws)) => {
            let teams: Vec<String> = v.teams.iter().filter(|t| v.picked.contains(&t.id)).map(|t| format!("{} ({})", t.name, t.key)).collect();
            let mine = v.issues.iter().filter(|i| i.assignee.as_deref() == Some(ws.me.as_str()) && open(&v, i)).count();
            let mut lines = vec![format!("Linear: connected to {} as {}", ws.name, v.person(Some(&ws.me))), format!("Teams here: {}", if teams.is_empty() { "none picked".to_string() } else { teams.join(", ") }), format!("Issues: {} open, {mine} assigned to you", v.issues.iter().filter(|i| open(&v, i)).count())];
            let auto: Vec<&str> = v.teams.iter().filter(|t| v.auto.get(&t.id).is_some_and(|a| a.any())).map(|t| t.key.as_str()).collect();
            lines.push(if auto.is_empty() { "Status moves by Threadline: off".to_string() } else { format!("Status moves by Threadline: on for {}", auto.join(", ")) });
            if let Some(p) = &v.problem {
                lines.push(format!("Needs you: {}", p.message));
            }
            lines.join("\n")
        }
    };
    Ok(Said { text, data: json!({ "link": raw["link"], "workspace": raw["workspace"], "picked": raw["picked"], "auto": raw["auto"], "problem": raw["problem"], "synced_ms": raw["synced_ms"] }) })
}

pub fn list(call: Call, repo: &str, which: &Which) -> Result<Said, Fail> {
    let v = view(call, repo)?;
    let me = v.workspace.as_ref().map(|w| w.me.clone());
    let state = which.state.as_ref().map(|s| s.trim().to_lowercase());
    let assignee = match which.assignee.as_deref().map(str::trim) {
        Some("me") => Some(me.clone()),
        Some("none" | "nobody") => Some(None),
        Some(word) => {
            let w = word.to_lowercase();
            Some(Some(v.people.iter().find(|p| p.name.to_lowercase().contains(&w) || p.handle.to_lowercase() == w || p.email.to_lowercase() == w).map(|p| p.id.clone()).ok_or_else(|| Fail::usage(format!("Nobody in the workspace matches \"{word}\".")))?))
        }
        None => None,
    };
    let q = which.query.trim().to_lowercase();
    let mut found: Vec<&LinearIssue> = v
        .issues
        .iter()
        .filter(|i| !which.mine || i.assignee == me)
        .filter(|i| assignee.as_ref().is_none_or(|a| &i.assignee == a))
        .filter(|i| match &state {
            Some(s) => v.state(i).is_some_and(|x| x.name.to_lowercase() == *s || x.name.to_lowercase().contains(s.as_str())),
            None => which.closed || open(&v, i),
        })
        .filter(|i| q.is_empty() || i.title.to_lowercase().contains(&q) || i.key.to_lowercase().contains(&q))
        .collect();
    found.sort_by(|a, b| {
        let rank = |p: u8| if p == 0 { 5 } else { p };
        v.state(a).map(|s| s.kind).cmp(&v.state(b).map(|s| s.kind)).reverse().then(rank(a.priority).cmp(&rank(b.priority))).then(b.updated_ms.cmp(&a.updated_ms))
    });
    let mut lines: Vec<String> = found.iter().take(LISTED).map(|i| v.line(i)).collect();
    if found.len() > LISTED {
        lines.push(format!("… {} more; narrow it with words, --mine or --state.", found.len() - LISTED));
    }
    if lines.is_empty() {
        lines.push("No issue matches.".to_string());
    }
    let data: Vec<Value> = found.iter().map(|i| json!({ "key": i.key, "title": i.title, "status": v.state(i).map(|s| s.name.clone()), "priority": i.priority, "assignee": i.assignee.as_ref().map(|a| v.person(Some(a))), "url": i.url, "branch": i.branch })).collect();
    Ok(Said { text: lines.join("\n"), data: json!({ "issues": data }) })
}

/// The key of the issue meant: the one given, else the one a branch name carries.
fn key_of(v: &LinearView, given: Option<&str>, hints: &[String]) -> Result<String, Fail> {
    if let Some(k) = given.map(str::trim).filter(|k| !k.is_empty()) {
        return Ok(k.to_string());
    }
    for hint in hints {
        let parts: Vec<&str> = hint.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
        let named = parts.windows(2).filter(|w| w[1].chars().all(|c| c.is_ascii_digit())).find_map(|w| v.issue(&format!("{}-{}", w[0], w[1])));
        if let Some(issue) = named {
            return Ok(issue.key.clone());
        }
    }
    Err(Fail::usage("Which issue? Give its key, like ABC-123.").with_fix("threadline linear list --mine"))
}

fn issue<'a>(v: &'a LinearView, key: &str) -> Result<&'a LinearIssue, Fail> {
    v.issue(key).ok_or_else(|| Fail::from(format!("No issue {key} in the teams this repository shows.")).with_fix("threadline linear list"))
}

pub fn show(call: Call, repo: &str, key: Option<&str>, hints: &[String]) -> Result<Said, Fail> {
    let v = view(call, repo)?;
    let key = key_of(&v, key, hints)?;
    let id = issue(&v, &key)?.id.clone();
    let raw = call(Request::LinearIssue { id })?;
    let page: LinearIssuePage = parse(raw.clone())?;
    Ok(Said { text: v.markdown(&page), data: raw })
}

const NOT_YET: &str = "Nothing was changed in Linear.";

pub fn create(call: Call, repo: &str, ask: &LinearAsk, confirm: bool, how: &str) -> Result<Said, Fail> {
    let v = view(call, repo)?;
    let draft = v.draft(ask).map_err(Fail::usage)?;
    let team = v.team(&draft.team).map(|t| t.key.clone()).unwrap_or_default();
    if !confirm {
        let mut lines = vec![format!("Would create in {team}: {}", draft.title)];
        for (name, value) in [("status", &ask.state), ("priority", &ask.priority), ("assignee", &ask.assignee), ("parent", &ask.parent)] {
            if let Some(value) = value {
                lines.push(format!("  {name}: {value}"));
            }
        }
        if let Some(labels) = &ask.labels {
            lines.push(format!("  labels: {}", labels.join(", ")));
        }
        if draft.fields.description.is_some() {
            lines.push("  with a description".to_string());
        }
        lines.push(format!("\n{NOT_YET} {how}"));
        return Ok(Said { text: lines.join("\n"), data: json!({ "created": false, "draft": draft }) });
    }
    let raw = call(Request::LinearCreate { draft })?;
    let made: LinearIssue = parse(raw.clone())?;
    Ok(Said { text: format!("Created {} {}\n{}", made.key, made.title, made.url), data: json!({ "created": true, "issue": raw }) })
}

pub fn update(call: Call, repo: &str, key: Option<&str>, hints: &[String], ask: &LinearAsk, confirm: bool, how: &str) -> Result<Said, Fail> {
    let v = view(call, repo)?;
    let key = key_of(&v, key, hints)?;
    let current = issue(&v, &key)?;
    let team = v.team(&current.team).ok_or_else(|| Fail::from("The issue's team isn't read yet.".to_string()))?;
    let patch = v.resolve(team, ask).map_err(Fail::usage)?;
    let changes = v.changes(current, &patch);
    if changes.is_empty() {
        return Ok(Said { text: format!("{} is already like that; nothing to change.", current.key), data: json!({ "updated": false, "changes": [] }) });
    }
    let listed = changes.iter().map(|c| format!("  {c}")).collect::<Vec<_>>().join("\n");
    if !confirm {
        return Ok(Said { text: format!("Would change {} {}:\n{listed}\n\n{NOT_YET} {how}", current.key, current.title), data: json!({ "updated": false, "changes": changes }) });
    }
    let raw = call(Request::LinearUpdate { id: current.id.clone(), patch })?;
    Ok(Said { text: format!("Changed {}:\n{listed}", current.key), data: json!({ "updated": true, "changes": changes, "issue": raw }) })
}

pub fn comment(call: Call, repo: &str, key: Option<&str>, hints: &[String], body: &str, confirm: bool, how: &str) -> Result<Said, Fail> {
    let v = view(call, repo)?;
    let key = key_of(&v, key, hints)?;
    let current = issue(&v, &key)?;
    let body = body.trim();
    if body.is_empty() {
        return Err(Fail::usage("A comment needs its text."));
    }
    if !confirm {
        return Ok(Said { text: format!("Would comment on {} {} as {}:\n\n{body}\n\n{NOT_YET} {how}", current.key, current.title, v.person(v.workspace.as_ref().map(|w| w.me.as_str()))), data: json!({ "posted": false, "body": body }) });
    }
    let raw = call(Request::LinearComment { issue: current.id.clone(), body: body.to_string(), parent: None })?;
    Ok(Said { text: format!("Commented on {}.", current.key), data: json!({ "posted": true, "comment": raw }) })
}
