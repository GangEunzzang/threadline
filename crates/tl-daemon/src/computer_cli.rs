//! `threadline-computer`: the computer-use tool agents (and journey commands) call. It is this binary
//! started as `threadline-daemon computer …`, put on agents' PATH through a small script.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tl_core::computer::{ComputerAction, ComputerGate};

pub const TOOL: &str = "threadline-computer";
const WAIT_FOR_ANSWER: Duration = Duration::from_secs(600);

const HELP: &str = "threadline-computer drives a desktop app on this Mac through accessibility.

  threadline-computer open <App>                 start the app or bring it forward
  threadline-computer windows <App>              list its windows
  threadline-computer tree <App>                 read the front window: roles, names, values, [paths]
  threadline-computer click <App> <target>       target: an element's name, path:1.2.3 from the tree, or x,y in the window
  threadline-computer type <App> <text> [--into <target>]
  threadline-computer key <App> <keys>           e.g. return, escape, cmd+s, cmd+shift+z
  threadline-computer shot <App>                 screenshot the front window
  threadline-computer quit <App>                 quit without saving

  --step \"<words>\"   names the step in the run (\"Opened Orders\")

The person allows each app once; until then the command waits for their answer.
Each action prints what happened and the screenshot's path, which you can read.";

/// The tool's script and the variables agent runs get so they can call it.
pub fn agent_env(data_dir: &Path) -> Vec<(String, String)> {
    let bin = data_dir.join("bin");
    let script = bin.join(TOOL);
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let body = format!("#!/bin/sh\nexec {} computer \"$@\"\n", tl_core::cloud::shell_quote(&exe));
    if std::fs::read_to_string(&script).ok().as_deref() != Some(body.as_str()) {
        let _ = std::fs::create_dir_all(&bin);
        let _ = std::fs::write(&script, body);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755));
        }
    }
    let path = std::env::var("PATH").unwrap_or_default();
    vec![
        ("PATH".into(), format!("{}:{path}", bin.to_string_lossy())),
        ("THREADLINE_SOCKET".into(), crate::server::socket_path(data_dir).to_string_lossy().into_owned()),
    ]
}

pub struct Parsed {
    pub app: String,
    pub action: ComputerAction,
    pub step: Option<String>,
}

pub fn parse(args: &[String]) -> Result<Parsed, String> {
    let mut words = Vec::new();
    let mut step = None;
    let mut into = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--step" => step = it.next().cloned(),
            "--into" => into = it.next().cloned(),
            _ => words.push(a.clone()),
        }
    }
    let verb = words.first().map(String::as_str).unwrap_or("help");
    let app = words.get(1).cloned().ok_or_else(|| HELP.to_string())?;
    let rest = || words.get(2).cloned().ok_or_else(|| HELP.to_string());
    let action = match verb {
        "open" => ComputerAction::Open,
        "windows" => ComputerAction::Windows,
        "tree" => ComputerAction::Tree,
        "click" => ComputerAction::Click { target: rest()? },
        "type" => ComputerAction::Type { text: rest()?, target: into },
        "key" => ComputerAction::Key { keys: rest()? },
        "shot" => ComputerAction::Shot,
        "quit" => ComputerAction::Quit,
        _ => return Err(HELP.to_string()),
    };
    Ok(Parsed { app, action, step })
}

/// One request to the daemon over its socket, waiting for its reply.
fn ask(socket: &Path, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let mut stream = UnixStream::connect(socket).map_err(|e| format!("Threadline isn’t running ({e})."))?;
    let line = serde_json::json!({ "id": 1, "method": method, "params": params }).to_string();
    stream.write_all(format!("{line}\n").as_bytes()).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(60))).map_err(|e| e.to_string())?;
    for line in BufReader::new(stream).lines() {
        let line = line.map_err(|e| e.to_string())?;
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        if msg.get("id").and_then(serde_json::Value::as_u64) == Some(1) {
            return if msg["ok"].as_bool() == Some(true) { Ok(msg["result"].clone()) } else { Err(msg["result"].as_str().unwrap_or("error").to_string()) };
        }
    }
    Err("Threadline closed the connection.".into())
}

struct Agent {
    socket: PathBuf,
    repo: String,
    feature: String,
}

fn agent() -> Option<Agent> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    Some(Agent { socket: PathBuf::from(var("THREADLINE_SOCKET")?), repo: var("THREADLINE_REPO")?, feature: var("THREADLINE_FEATURE")? })
}

/// Waits until the person allows the app; returns the evidence run and its folder.
fn gate(a: &Agent, app: &str) -> Result<(String, PathBuf), String> {
    let started = Instant::now();
    let mut told = false;
    loop {
        let answer = ask(&a.socket, "computer.gate", serde_json::json!({ "repo": a.repo, "id": a.feature, "app": app }))?;
        match serde_json::from_value::<ComputerGate>(answer).map_err(|e| e.to_string())? {
            ComputerGate::Allowed { dir, run } => return Ok((run, PathBuf::from(dir))),
            ComputerGate::Denied => return Err(format!("The person didn’t allow using {app}. Don’t try it again; say what you couldn’t check.")),
            ComputerGate::Waiting => {
                if !told {
                    eprintln!("Waiting for the person to allow {app} in Threadline…");
                    told = true;
                }
                if started.elapsed() > WAIT_FOR_ANSWER {
                    return Err(format!("No answer about {app} after 10 minutes."));
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

pub fn main(args: Vec<String>) -> i32 {
    let parsed = match parse(&args) {
        Ok(p) => p,
        Err(help) => {
            println!("{help}");
            return if args.is_empty() || args[0] == "help" || args[0] == "--help" { 0 } else { 2 };
        }
    };
    let app = parsed.app.as_str();
    let started = Instant::now();
    // An agent run asks the person first; a journey command (THREADLINE_RUN_DIR) was written by them.
    let (target, journey) = match (agent(), std::env::var_os("THREADLINE_RUN_DIR")) {
        (_, Some(dir)) => (None, Some(PathBuf::from(dir))),
        (Some(a), None) => match gate(&a, app) {
            Ok((run, dir)) => (Some((a, run, dir)), None),
            Err(e) => {
                eprintln!("{e}");
                return 3;
            }
        },
        (None, None) => (None, None),
    };
    let dir = target.as_ref().map(|(_, _, d)| d.clone()).or_else(|| journey.clone());
    let n = dir.as_deref().map(tl_computer::steps_in).unwrap_or(0) + 1;
    let shot = dir.as_ref().map(|d| d.join(format!("cu-{n}-{}.png", std::process::id())));
    let outcome = tl_computer::act(app, &parsed.action, shot.as_deref());
    let ms = started.elapsed().as_millis() as u64;
    let name = parsed.step.clone().unwrap_or_else(|| parsed.action.describe(app));
    if let Some(dir) = &journey {
        let _ = tl_computer::add_step(dir, tl_computer::step_for(app, &parsed.action, parsed.step.as_deref(), &outcome, ms, n));
    }
    if let Some((a, run, dir)) = &target {
        // The tool's own count keeps file names unique; the daemon numbers the steps it keeps.
        let _ = tl_computer::add_step(dir, tl_computer::step_for(app, &parsed.action, parsed.step.as_deref(), &outcome, ms, n));
        let detail = if outcome.ok { outcome.no_shot.clone().unwrap_or_default() } else { outcome.output.clone() };
        let params = serde_json::json!({
            "repo": a.repo, "id": a.feature, "run": run, "app": app, "action": parsed.action.verb(),
            "name": name, "ok": outcome.ok, "detail": detail, "shot": outcome.shot, "ms": ms,
        });
        if let Err(e) = ask(&a.socket, "computer.record", params) {
            eprintln!("The step wasn’t kept: {e}");
        }
    }
    if outcome.ok {
        println!("{}", outcome.output);
    } else {
        eprintln!("{}", outcome.output);
    }
    match (&outcome.shot, &dir, &outcome.no_shot) {
        (Some(file), Some(d), _) => println!("Screenshot: {}", d.join(file).display()),
        (None, _, Some(why)) if outcome.ok => println!("No screenshot: {why}"),
        _ => {}
    }
    if outcome.ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_actions_and_step_names() {
        let p = parse(&args(&["type", "TextEdit", "hello there", "--step", "Write a line"])).expect("parses");
        assert_eq!(p.app, "TextEdit");
        assert_eq!(p.action, ComputerAction::Type { text: "hello there".into(), target: None });
        assert_eq!(p.step.as_deref(), Some("Write a line"));
        let p = parse(&args(&["type", "Shop", "SPRING10", "--into", "Coupon code"])).expect("parses");
        assert_eq!(p.action, ComputerAction::Type { text: "SPRING10".into(), target: Some("Coupon code".into()) });
        assert_eq!(parse(&args(&["click", "Shop", "path:1.2"])).expect("parses").action, ComputerAction::Click { target: "path:1.2".into() });
    }

    #[test]
    fn unknown_or_short_commands_show_the_help() {
        assert!(parse(&args(&["drag", "Shop"])).is_err());
        assert!(parse(&args(&["click", "Shop"])).is_err());
        assert!(parse(&args(&[])).is_err());
    }
}
