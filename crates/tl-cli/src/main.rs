mod args;
mod client;
mod live;
mod place;
mod show;

use args::Args;
use client::Client;
use serde_json::{json, Value};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use tl_api::Request;
use tl_core::orchestration::{WorkState, WorkersView};
use tl_core::{FeatureId, FeatureView, ShipMethod};

const HELP: &str = "threadline — drive Threadline from a terminal

Usage: threadline <command> [options]

Features
  status                              Every feature with its workers and state
  features list                       The same, as a flat list
  feature new \"<description>\"         Start a feature (--from <branch>, --prompt <text> starts its agent)
  feature new \"<title>\" --parent FEAT-n --agent claude|codex --prompt \"<task>\"
                                      Start a worker for part of FEAT-n's work (--after FEAT-a,FEAT-b to start
                                      once they're done; workers can start workers, 3 levels deep)
  feature show [FEAT-n]               State, spec, last reply, folder and files
  spec approve [FEAT-n]
  run [FEAT-n] \"<message>\"            Send a message; starts or continues the agent (--agent)
  stop [FEAT-n]                       Stop the agent (--all also stops its workers)
  checks run [FEAT-n]                 Run checks and wait for the result (--command, --no-wait)
  ship [FEAT-n]                       Open a pull request (--merge to merge, --draft)
  map run <screen>                    Run a feature-map screen's journeys
  map run --all                       Run every screen's journeys, one after another (--failing or --out-of-date
                                      for some of them, --wait to wait and print how each went)
  live -- <command>                   Serve the JPEG frames a command writes as a live stream for the run panel

Folders and terminals
  folder [FEAT-n]                     Feature folder, branch and base commit
  diff [FEAT-n]                       The feature's changes as a patch
  terminals list [FEAT-n]
  terminals open [FEAT-n]             A new shell in the feature folder (--agent claude|codex for an agent)
  terminals read <pane>
  terminals send <pane> \"<text>\"      Types the text and Enter (--no-enter)

Orchestration
  workers [FEAT-n]                    The workers of a lead, with the lead's log
  wait FEAT-n…                        Until all settle or one asks (--until done|working|needs-you|failed|settled, --any, --timeout <s>)
  wait FEAT-n --checks                Until the feature's checks finish
  wait --map <screen>                 Until a map screen's journeys finish (map run <screen> --wait does both)
  ask \"<question>\"                    Ask your lead or the person; waits for the answer (--timeout <s>)
  reply FEAT-n \"<answer>\"             Answer what a feature's agent asked
  note \"<text>\"                       Add a line to the lead's log
  guide                               How agents use this command

Other
  daemon status | daemon stop
  --json                              Machine-readable output: {\"ok\": true, \"result\": …}
  --repo <path>                       Repository (default: the one you're in)
";

struct Ctx {
    args: Args,
    client: Option<Client>,
}

impl Ctx {
    fn client(&mut self) -> Result<&mut Client, String> {
        if self.client.is_none() {
            self.client = Some(Client::connect()?);
        }
        self.client.as_mut().ok_or_else(|| "no connection".to_string())
    }

    fn call(&mut self, req: Request) -> Result<Value, String> {
        self.client()?.call(&req)
    }

    fn repo(&self) -> Result<String, String> {
        place::repo(self.args.value("repo"))
    }

    fn word(&self, i: usize) -> Option<&str> {
        self.args.words.get(i).map(String::as_str)
    }

    /// The feature named at word `i`, else the current one; also says whether the word was used.
    fn feature_at(&self, i: usize) -> Result<(FeatureId, bool), String> {
        match self.word(i).and_then(place::feature_id) {
            Some(id) => Ok((id, true)),
            None => place::feature(None).map(|id| (id, false)),
        }
    }

    fn feature(&mut self, id: &FeatureId) -> Result<FeatureView, String> {
        let repo = self.repo()?;
        parse(self.call(Request::FeatureGet { repo, id: id.clone() })?)
    }

    fn workers(&mut self, id: &FeatureId) -> Result<WorkersView, String> {
        let repo = self.repo()?;
        parse(self.call(Request::WorkersGet { repo, id: id.clone() })?)
    }
}

fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("Unexpected reply from the background service: {e}. Update Threadline so the app and this command match."))
}

/// What a command printed: JSON for `--json`, otherwise text. `code` is the exit code.
struct Out {
    result: Value,
    text: String,
    code: u8,
}

impl Out {
    fn new(result: Value, text: impl Into<String>) -> Self {
        Self { result, text: text.into(), code: 0 }
    }
}

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("threadline: {e}");
            return ExitCode::from(2);
        }
    };
    let json = args.flag("json");
    if args.words.is_empty() || (args.flag("help") && args.words.len() <= 1) {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let mut ctx = Ctx { args, client: None };
    match run(&mut ctx) {
        Ok(out) => {
            if json {
                println!("{}", json!({ "ok": out.code == 0, "result": out.result }));
            } else if !out.text.is_empty() {
                println!("{}", out.text.trim_end());
            }
            ExitCode::from(out.code)
        }
        Err(e) => {
            if json {
                println!("{}", json!({ "ok": false, "error": e }));
            } else {
                eprintln!("threadline: {e}");
            }
            ExitCode::from(1)
        }
    }
}

fn run(ctx: &mut Ctx) -> Result<Out, String> {
    let owned = ctx.args.words.clone();
    let words: Vec<&str> = owned.iter().map(String::as_str).collect();
    let known: &[&str] = match words.as_slice() {
        ["feature", "new", ..] => &["approve"],
        ["stop", ..] => &["all"],
        ["checks", ..] => &["no-wait"],
        ["ship", ..] => &["merge", "pr", "draft"],
        ["terminals", "send", ..] => &["no-enter"],
        ["wait", ..] => &["any", "checks"],
        ["map", ..] => &["wait", "all", "failing", "out-of-date"],
        _ => &[],
    };
    if let Some(flag) = ctx.args.unknown_flags(known) {
        return Err(format!("Unknown option {flag}. See threadline --help."));
    }
    match words.as_slice() {
        ["status"] | ["features"] => status(ctx, true),
        ["features", "list"] => status(ctx, false),
        ["feature", "new", ..] => feature_new(ctx),
        ["feature", "show", ..] => feature_show(ctx),
        ["current"] => feature_show(ctx),
        ["spec", "approve", ..] => {
            let (id, _) = ctx.feature_at(2)?;
            let repo = ctx.repo()?;
            let f: FeatureView = parse(ctx.call(Request::SpecApprove { repo, id: id.clone() })?)?;
            Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), format!("{id} spec approved.")))
        }
        ["run" | "send", ..] => send(ctx),
        ["stop", ..] => stop(ctx),
        ["checks", "run", ..] => checks(ctx),
        ["ship", ..] => ship(ctx),
        ["map", "run"] if ctx.args.flag("all") => map_run_all(ctx),
        ["live", rest @ ..] => {
            let command: Vec<String> = rest.iter().map(|w| w.to_string()).collect();
            live::run(&command).map(|_| Out::new(Value::Null, String::new()))
        }
        ["map", "run", screen] => {
            let repo = ctx.repo()?;
            ctx.call(Request::MapRun { repo, screen: screen.to_string() })?;
            if ctx.args.flag("wait") {
                let timeout = timeout_secs(ctx)?;
                return wait_map(ctx, screen, timeout);
            }
            Ok(Out::new(json!({ "screen": screen }), format!("Running the journeys of {screen}. Wait for them with: threadline wait --map {screen}")))
        }
        ["folder" | "worktree", ..] => folder(ctx),
        ["diff", ..] => diff(ctx),
        ["terminals" | "terminal", "list", ..] => terminals_list(ctx),
        ["terminals" | "terminal", "open", ..] => {
            let (id, _) = ctx.feature_at(2)?;
            let agent = ctx.args.value("agent").map(place::agent).transpose()?;
            let repo = ctx.repo()?;
            let pane = ctx.call(Request::TermNew { repo, id: id.clone(), agent })?;
            let name = pane.as_str().unwrap_or_default().to_string();
            Ok(Out::new(json!({ "pane": name }), format!("{name}\nOpened in {id}. Type into it with: threadline terminals send {name} \"<text>\"")))
        }
        ["terminals" | "terminal", "read", pane] => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::TermRead { repo, pane: pane.to_string() })?;
            let text = v.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
            Ok(Out::new(v, text))
        }
        ["terminals" | "terminal", "send", pane, text @ ..] if !text.is_empty() => {
            let mut data = text.join(" ");
            if !ctx.args.flag("no-enter") {
                data.push('\r');
            }
            let repo = ctx.repo()?;
            ctx.call(Request::TermWrite { repo, pane: pane.to_string(), data })?;
            Ok(Out::new(Value::Null, "Sent."))
        }
        ["workers", ..] => workers(ctx),
        ["wait", ..] => wait(ctx),
        ["ask", question @ ..] if !question.is_empty() => ask(ctx, &question.join(" ")),
        ["reply" | "answer", ..] => reply(ctx),
        ["note", text @ ..] if !text.is_empty() => {
            let id = place::feature(None)?;
            let repo = ctx.repo()?;
            ctx.call(Request::LeadNote { repo, id, text: text.join(" ") })?;
            Ok(Out::new(Value::Null, "Noted."))
        }
        ["guide"] => Ok(Out::new(Value::String(tl_core::orchestration::AGENT_GUIDE.into()), tl_core::orchestration::AGENT_GUIDE)),
        ["daemon", "status"] => {
            let v = ctx.call(Request::DaemonInfo)?;
            let text = format!(
                "Running {} · {} agent runs · socket {}",
                v.get("version").and_then(Value::as_str).unwrap_or("?"),
                v.get("running").and_then(Value::as_u64).unwrap_or(0),
                client::socket_path().display()
            );
            Ok(Out::new(v, text))
        }
        ["daemon", "stop"] => {
            ctx.call(Request::DaemonShutdown)?;
            Ok(Out::new(Value::Null, "Stopped the background service."))
        }
        _ => Err(format!("Unknown command: {}. See threadline --help.", words.join(" "))),
    }
}

fn status(ctx: &mut Ctx, tree: bool) -> Result<Out, String> {
    let repo = ctx.repo()?;
    let list: Vec<FeatureView> = parse(ctx.call(Request::FeaturesList { repo })?)?;
    let rows: Vec<Value> = list
        .iter()
        .map(|f| json!({ "id": f.id, "title": f.title, "state": WorkState::of(f), "step": show::step(f), "agent": f.last_run.as_ref().map(|r| r.agent.clone()), "parent": f.parent, "workers": f.workers, "updated_ms": f.updated_ms }))
        .collect();
    let text = if list.is_empty() { "No features yet. Start one with: threadline feature new \"<description>\"".to_string() } else { show::table(&list, tree) };
    Ok(Out::new(Value::Array(rows), text))
}

fn feature_new(ctx: &mut Ctx) -> Result<Out, String> {
    let description = ctx.args.words[2..].join(" ");
    let prompt = ctx.args.value("prompt").map(str::to_string);
    let agent = ctx.args.value("agent").map(place::agent).transpose()?;
    let repo = ctx.repo()?;
    if let Some(parent) = ctx.args.value("parent") {
        let parent = place::feature_id(parent).ok_or_else(|| format!("{parent} isn't a feature. Use an id like FEAT-3."))?;
        let (title, task) = match prompt {
            Some(p) => (Some(description).filter(|d| !d.trim().is_empty()), p),
            None => (None, description),
        };
        let from = ctx.args.value("from").map(str::to_string);
        let after = match ctx.args.value("after") {
            Some(list) => Some(list.split(',').map(|w| place::feature_id(w).ok_or_else(|| format!("{w} isn't a feature. Use ids like FEAT-3,FEAT-4."))).collect::<Result<Vec<_>, _>>()?),
            None => None,
        };
        let f: FeatureView = parse(ctx.call(Request::WorkerStart { repo, parent: parent.clone(), task, title, agent, from, after })?)?;
        let line = match &f.waiting_for {
            Some(after) if !after.is_empty() => format!("Starts after {}", after.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ")),
            Some(_) => "Waiting for a free agent slot (Settings → This Mac → Agents at once)".to_string(),
            None => show::agent_line(&f),
        };
        let text = format!("✓ {} · {} · worker of {parent}\n  {line}", f.id, f.title);
        return Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), text));
    }
    if description.trim().is_empty() {
        return Err("Describe the feature: threadline feature new \"<description>\"".into());
    }
    let from = ctx.args.value("from").map(str::to_string);
    let mut f: FeatureView = parse(ctx.call(Request::FeatureCreate { repo: repo.clone(), description, from, on: None })?)?;
    if prompt.is_some() || ctx.args.flag("approve") {
        f = parse(ctx.call(Request::SpecApprove { repo: repo.clone(), id: f.id.clone() })?)?;
    }
    if let Some(text) = prompt {
        f = parse(ctx.call(Request::MessageSend { repo, id: f.id.clone(), text, agent, allow_commands: None, attachments: Vec::new(), target: None, model: None })?)?;
    }
    let mut text = format!("✓ {} · {}", f.id, f.title);
    if f.last_run.is_some() {
        text.push_str(&format!("\n  {}", show::agent_line(&f)));
    } else if !f.spec_approved {
        text.push_str(&format!("\n  Spec drafted. Approve it with: threadline spec approve {}", f.id));
    }
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), text))
}

fn feature_show(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(2)?;
    let f = ctx.feature(&id)?;
    let w = ctx.workers(&id)?;
    let mut v = serde_json::to_value(&f).unwrap_or_default();
    if let Some(obj) = v.as_object_mut() {
        obj.insert("state".into(), json!(w.lead.state));
        obj.insert("said".into(), json!(w.lead.said));
    }
    Ok(Out::new(v, show::feature(&f, &w)))
}

fn send(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, named) = ctx.feature_at(1)?;
    let text = ctx.args.words[if named { 2 } else { 1 }..].join(" ");
    if text.trim().is_empty() {
        return Err("Write the message: threadline run FEAT-3 \"<message>\"".into());
    }
    let agent = ctx.args.value("agent").map(place::agent).transpose()?;
    let repo = ctx.repo()?;
    let f: FeatureView = parse(ctx.call(Request::MessageSend { repo, id: id.clone(), text, agent, allow_commands: None, attachments: Vec::new(), target: None, model: None })?)?;
    let note = if f.queued.is_empty() { show::agent_line(&f) } else { "Queued; it goes to the agent when its current turn ends.".to_string() };
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), format!("✓ sent to {id} · {note}")))
}

fn stop(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(1)?;
    let repo = ctx.repo()?;
    if ctx.args.flag("all") {
        let n = ctx.call(Request::WorkersStop { repo, id: id.clone() })?;
        return Ok(Out::new(n.clone(), format!("Stopped {} agent(s) in {id} and its workers.", n.as_u64().unwrap_or(0))));
    }
    ctx.call(Request::RunStop { repo, id: id.clone() })?;
    Ok(Out::new(Value::Null, format!("Stopped {id}.")))
}

fn checks(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(2)?;
    let repo = ctx.repo()?;
    let command = match ctx.args.value("command") {
        Some(c) => c.to_string(),
        None => ctx
            .call(Request::ChecksSuggest { repo: repo.clone(), id: id.clone() })?
            .as_str()
            .map(str::to_string)
            .ok_or("No checks command set for this repository. Pass --command \"npm test\".")?,
    };
    let mut f: FeatureView = parse(ctx.call(Request::ChecksRun { repo, id: id.clone(), command: command.clone() })?)?;
    if ctx.args.flag("no-wait") {
        return Ok(Out::new(serde_json::to_value(&f.checks).unwrap_or_default(), format!("Running {command} in {id}.")));
    }
    while f.checks.as_ref().is_some_and(|c| c.running) {
        ctx.client()?.next_event(Duration::from_secs(2))?;
        f = ctx.feature(&id)?;
    }
    let c = f.checks.ok_or("The checks didn't record a result.")?;
    let ok = c.ok == Some(true);
    let tail: Vec<&str> = c.output.lines().rev().take(30).collect();
    let text = format!("{} {} ({} s)\n{}", if ok { "✓ passed:" } else { "✗ failed:" }, c.command, c.duration_ms / 1000, tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    let mut out = Out::new(serde_json::to_value(&c).unwrap_or_default(), text);
    out.code = if ok { 0 } else { 1 };
    Ok(out)
}

fn ship(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(1)?;
    let repo = ctx.repo()?;
    let options: tl_core::ShipOptions = parse(ctx.call(Request::ShipOptions { repo: repo.clone(), id: id.clone() })?)?;
    let method = if ctx.args.flag("merge") { ShipMethod::Merge } else { ShipMethod::PullRequest };
    let blocked = match method {
        ShipMethod::Merge => options.merge_blocked,
        ShipMethod::PullRequest => options.pull_request_blocked,
    };
    if let Some(why) = blocked {
        return Err(why);
    }
    let f: FeatureView = parse(ctx.call(Request::ShipRun { repo, id: id.clone(), method, text: None, draft: Some(ctx.args.flag("draft")) })?)?;
    let text = match f.shipped.as_ref() {
        Some(s) => format!("✓ {id} shipped to {}{}", s.target, s.url.as_deref().map(|u| format!(" · {u}")).unwrap_or_default()),
        None => format!("✓ {id} shipped."),
    };
    Ok(Out::new(serde_json::to_value(&f.shipped).unwrap_or_default(), text))
}

fn folder(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(1)?;
    let f = ctx.feature(&id)?;
    let repo = ctx.repo()?;
    let v = match &f.last_run {
        Some(r) => json!({ "id": id, "folder": r.worktree, "branch": r.branch, "base": r.base, "exists": std::path::Path::new(&r.worktree).exists(), "kept": f.worktree_kept }),
        None => json!({ "id": id, "folder": format!("{repo}/.threadline/worktrees/{id}"), "branch": null, "base": null, "exists": false, "kept": f.worktree_kept }),
    };
    let text = match &f.last_run {
        Some(r) => format!("{}\nbranch {}\nbase {}", r.worktree, r.branch, r.base),
        None => format!("{id} has no folder yet; it's made when its agent first runs."),
    };
    Ok(Out::new(v, text))
}

fn diff(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(1)?;
    let f = ctx.feature(&id)?;
    let run = f.last_run.ok_or_else(|| format!("{id} has no changes yet."))?;
    let patch = place::diff(&run.worktree, &run.base)?;
    Ok(Out::new(json!({ "patch": patch }), patch))
}

fn terminals_list(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(2)?;
    let repo = ctx.repo()?;
    let layout: tl_core::terminal::TermLayout = parse(ctx.call(Request::TermLayout { repo: repo.clone(), id: id.clone() })?)?;
    let mut rows = Vec::new();
    for (i, tab) in layout.tabs.iter().enumerate() {
        for pane in tab.root.panes() {
            let open = ctx.call(Request::TermRead { repo: repo.clone(), pane: pane.id.clone() }).ok();
            let running = open.as_ref().and_then(|v| v.get("running")).and_then(Value::as_bool);
            let kind = match &pane.kind {
                tl_core::terminal::PaneKind::Shell => "shell".to_string(),
                tl_core::terminal::PaneKind::Agent { agent, .. } => agent.clone(),
            };
            rows.push(json!({ "pane": pane.id, "tab": i + 1, "kind": kind, "state": match running { Some(true) => "running", Some(false) => "exited", None => "closed" } }));
        }
    }
    let text = if rows.is_empty() {
        format!("No terminals in {id}. Open one from the Terminal button in the app.")
    } else {
        let mut t = format!("{:<40} {:<4} {:<12} STATE\n", "PANE", "TAB", "KIND");
        for r in &rows {
            t.push_str(&format!("{:<40} {:<4} {:<12} {}\n", r["pane"].as_str().unwrap_or(""), r["tab"], r["kind"].as_str().unwrap_or(""), r["state"].as_str().unwrap_or("")));
        }
        t
    };
    Ok(Out::new(Value::Array(rows), text))
}

fn workers(ctx: &mut Ctx) -> Result<Out, String> {
    let (id, _) = ctx.feature_at(1)?;
    let w = ctx.workers(&id)?;
    Ok(Out::new(serde_json::to_value(&w).unwrap_or_default(), show::workers(&w)))
}

fn want(until: &str, s: WorkState) -> Result<bool, String> {
    Ok(match until {
        "settled" => s.settled(),
        "done" => s == WorkState::Done,
        "working" => s == WorkState::Working,
        "needs-you" | "needs_you" => s == WorkState::NeedsYou,
        "failed" => s == WorkState::Failed,
        other => return Err(format!("--until takes settled, done, working, needs-you or failed, not {other}.")),
    })
}

fn timeout_secs(ctx: &Ctx) -> Result<Option<u64>, String> {
    ctx.args.value("timeout").map(|t| t.parse::<u64>().map_err(|_| "--timeout takes seconds, like 540.".to_string())).transpose()
}

fn timed_out(timeout: Option<u64>, started: Instant) -> bool {
    timeout.is_some_and(|t| started.elapsed() >= Duration::from_secs(t))
}

fn still_waiting(result: Value, text: String) -> Out {
    let mut out = Out::new(result, text);
    out.code = 124;
    out
}

/// Until the screen's journeys have run and none of them is queued; exit code 1 when the last run failed.
fn wait_map(ctx: &mut Ctx, screen: &str, timeout: Option<u64>) -> Result<Out, String> {
    let started = Instant::now();
    loop {
        let repo = ctx.repo()?;
        let map: tl_core::map::MapView = parse(ctx.call(Request::MapGet { repo })?)?;
        let s = map.screens.iter().find(|s| s.id == screen).ok_or_else(|| format!("There's no screen {screen} on the map."))?;
        let busy = s.last_run.as_ref().is_some_and(|r| r.running) || s.latest.as_ref().is_some_and(|r| r.running) || map.queue.has(None, screen);
        if !busy {
            let latest = s.latest.clone();
            let passed = latest.as_ref().is_some_and(|r| r.passed);
            let text = match &latest {
                Some(r) if r.steps == 0 => format!("{} {screen} {}", if r.passed { "✓" } else { "✗" }, if r.passed { "passed" } else { "failed" }),
                Some(r) => format!("{} {screen}: {} of {} steps passed", if r.passed { "✓" } else { "✗" }, r.steps_passed, r.steps),
                None => format!("{screen} has no recorded run."),
            };
            let mut out = Out::new(json!({ "screen": screen, "latest": latest }), text);
            out.code = if passed { 0 } else { 1 };
            return Ok(out);
        }
        if timed_out(timeout, started) {
            return Ok(still_waiting(json!({ "screen": screen, "timed_out": true }), format!("{screen} is still running; run wait again to keep waiting.")));
        }
        ctx.client()?.next_event(Duration::from_secs(2))?;
    }
}

fn map_run_all(ctx: &mut Ctx) -> Result<Out, String> {
    let scope = match (ctx.args.flag("failing"), ctx.args.flag("out-of-date")) {
        (true, true) => return Err("Pick one of --failing and --out-of-date.".into()),
        (true, false) => tl_core::RunScope::Failing,
        (false, true) => tl_core::RunScope::Stale,
        _ => tl_core::RunScope::All,
    };
    let repo = ctx.repo()?;
    let queue: tl_core::QueueView = parse(ctx.call(Request::MapRunAll { repo, scope })?)?;
    let batch = queue.batch.ok_or("Run all didn't start.")?;
    if !ctx.args.flag("wait") {
        let names: Vec<&str> = batch.items.iter().map(|i| i.screen.as_str()).collect();
        return Ok(Out::new(serde_json::to_value(&batch).unwrap_or_default(), format!("Running {} screens one after another: {}. Watch them on the Map, or wait with --wait.", names.len(), names.join(", "))));
    }
    let timeout = timeout_secs(ctx)?;
    let started = Instant::now();
    loop {
        let repo = ctx.repo()?;
        let map: tl_core::map::MapView = parse(ctx.call(Request::MapGet { repo })?)?;
        let Some(b) = map.queue.batch.filter(|b| b.id == batch.id) else { return Err("Run all was cleared before it finished.".into()) };
        if b.finished_ms.is_some() {
            return Ok(batch_summary(&b));
        }
        if timed_out(timeout, started) {
            return Ok(still_waiting(json!({ "batch": b.id, "timed_out": true }), format!("{} of {} screens done; they keep running.", b.done(), b.items.len())));
        }
        ctx.client()?.next_event(Duration::from_secs(2))?;
    }
}

/// One line per screen, then the totals; exit code 1 when one failed or Run all was stopped.
fn batch_summary(b: &tl_core::RunBatch) -> Out {
    use tl_core::BatchOutcome as O;
    let mut text = String::new();
    for i in &b.items {
        let (mark, word) = match i.outcome {
            Some(O::Passed) => ("✓", "passed"),
            Some(O::Failed) => ("✗", "failed"),
            Some(O::Stopped) => ("-", "stopped"),
            Some(O::Blocked) => ("!", "blocked by the Mac"),
            Some(O::Skipped) | None => ("-", "skipped"),
        };
        let why = i.env.as_deref().filter(|_| i.outcome == Some(O::Blocked)).map(|e| format!(" ({e})")).unwrap_or_default();
        text.push_str(&format!("{mark} {} {word}{why}{}\n", i.screen, i.run.as_deref().map(|r| format!(" · {r}")).unwrap_or_default()));
    }
    let failed = b.count(O::Failed);
    let blocked = b.count(O::Blocked);
    let blocked_text = if blocked > 0 { format!(" · {blocked} blocked by the Mac") } else { String::new() };
    text.push_str(&format!("{} passed · {failed} failed{blocked_text}{}", b.count(O::Passed), if b.stopped { " · stopped" } else { "" }));
    let mut out = Out::new(serde_json::to_value(b).unwrap_or_default(), text);
    out.code = if failed > 0 || blocked > 0 || b.stopped { 1 } else { 0 };
    out
}

/// Until the feature's checks have finished; exit code 1 when they failed.
fn wait_checks(ctx: &mut Ctx, id: &FeatureId, timeout: Option<u64>) -> Result<Out, String> {
    let started = Instant::now();
    loop {
        let f = ctx.feature(id)?;
        let c = f.checks.ok_or_else(|| format!("{id} has no checks yet. Run them with: threadline checks run {id}"))?;
        if !c.running {
            let ok = c.ok == Some(true);
            let mut out = Out::new(serde_json::to_value(&c).unwrap_or_default(), format!("{id} checks {}: {}", if ok { "passed" } else { "failed" }, c.command));
            out.code = if ok { 0 } else { 1 };
            return Ok(out);
        }
        if timed_out(timeout, started) {
            return Ok(still_waiting(json!({ "id": id, "timed_out": true }), format!("{id} checks are still running; run wait again to keep waiting.")));
        }
        ctx.client()?.next_event(Duration::from_secs(2))?;
    }
}

fn wait(ctx: &mut Ctx) -> Result<Out, String> {
    if let Some(screen) = ctx.args.value("map").map(str::to_string) {
        let timeout = timeout_secs(ctx)?;
        return wait_map(ctx, &screen, timeout);
    }
    if ctx.args.flag("checks") {
        let (id, _) = ctx.feature_at(1)?;
        let timeout = timeout_secs(ctx)?;
        return wait_checks(ctx, &id, timeout);
    }
    let mut ids: Vec<FeatureId> = Vec::new();
    for w in &ctx.args.words[1..] {
        ids.push(place::feature_id(w).ok_or_else(|| format!("{w} isn't a feature. Use an id like FEAT-3."))?);
    }
    if ids.is_empty() {
        ids.push(place::feature(None)?);
    }
    let until = ctx.args.value("until").unwrap_or("settled").to_string();
    want(&until, WorkState::Done)?;
    let any = ctx.args.flag("any");
    let timeout = timeout_secs(ctx)?;
    let started = Instant::now();
    loop {
        let mut states = Vec::new();
        for id in &ids {
            let f = ctx.feature(id)?;
            states.push((id.clone(), WorkState::of(&f), f.asked.as_ref().map(|a| a.text.clone())));
        }
        let matched: Vec<bool> = states.iter().map(|(_, s, _)| want(&until, *s)).collect::<Result<_, _>>()?;
        let asking = until != "working" && states.iter().any(|(_, s, _)| *s == WorkState::NeedsYou);
        let met = if any { matched.iter().any(|m| *m) } else { matched.iter().all(|m| *m) };
        let timed_out = timeout.is_some_and(|t| started.elapsed() >= Duration::from_secs(t));
        if met || asking || timed_out {
            let rows: Vec<Value> = states.iter().map(|(id, s, q)| json!({ "id": id, "state": s, "question": q })).collect();
            let mut text: String = states
                .iter()
                .map(|(id, s, q)| format!("{id} {}{}\n", show::state_word(*s), q.as_deref().map(|q| format!(" · asked: {q}")).unwrap_or_default()))
                .collect();
            if !met && !asking {
                text.push_str("Still waiting; run wait again to keep waiting.\n");
            }
            let mut out = Out::new(json!({ "met": met, "timed_out": !met && !asking, "features": rows }), text);
            out.code = if met || asking { 0 } else { 124 };
            return Ok(out);
        }
        let left = timeout.map(|t| Duration::from_secs(t).saturating_sub(started.elapsed())).unwrap_or(Duration::from_secs(5));
        ctx.client()?.next_event(left.min(Duration::from_secs(5)))?;
    }
}

fn ask(ctx: &mut Ctx, question: &str) -> Result<Out, String> {
    let id = place::feature(None)?;
    let timeout_s = ctx.args.value("timeout").map(|t| t.parse::<u32>().map_err(|_| "--timeout takes seconds, like 600.".to_string())).transpose()?;
    let repo = ctx.repo()?;
    let v = ctx.call(Request::WorkerAsk { repo, id, question: question.to_string(), timeout_s })?;
    match v.get("answer").and_then(Value::as_str) {
        Some(answer) => Ok(Out::new(v.clone(), answer.to_string())),
        None => {
            let mut out = Out::new(v, "No answer yet. Finish your turn and say what you're waiting for; the answer comes as your next message.");
            out.code = 3;
            Ok(out)
        }
    }
}

fn reply(ctx: &mut Ctx) -> Result<Out, String> {
    let id = ctx.word(1).and_then(place::feature_id).ok_or("Name the feature to answer: threadline reply FEAT-4 \"<answer>\"")?;
    let answer = ctx.args.words[2..].join(" ");
    if answer.trim().is_empty() {
        return Err("Write the answer: threadline reply FEAT-4 \"<answer>\"".into());
    }
    let repo = ctx.repo()?;
    let f: FeatureView = parse(ctx.call(Request::WorkerReply { repo, id: id.clone(), answer })?)?;
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), format!("✓ sent · {id} continues")))
}
