use crate::fail::Fail;
use crate::{parse, place, Ctx, Out};
use std::time::{Duration, Instant};
use tl_api::Request;
use tl_core::attempts::{AttemptAgent, AttemptGroupView, AttemptsView};
use tl_core::handoff::HandoffDraft;
use tl_core::orchestration::WorkState;
use tl_core::{FeatureId, FeatureView};

pub fn agent_name(agent: &str) -> &str {
    match agent {
        "claude_code" => "Claude Code",
        "codex" => "Codex",
        other => other,
    }
}

/// `claude,codex:o3,claude` → one attempt per entry, with an optional model after a colon.
pub fn parse_agents(list: &str) -> Result<Vec<AttemptAgent>, String> {
    list.split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .map(|w| {
            let (agent, model) = match w.split_once(':') {
                Some((a, m)) => (a, Some(m.trim().to_string()).filter(|m| !m.is_empty())),
                None => (w, None),
            };
            Ok(AttemptAgent { agent: Some(place::agent(agent)?), model })
        })
        .collect()
}

pub fn group_text(g: &AttemptGroupView) -> String {
    let mut out = vec![format!(
        "Attempts {} · {}{}",
        g.group,
        if g.closed { "settled" } else if g.settled() && !g.attempts.iter().any(|a| a.checks.as_ref().is_some_and(|c| c.running)) { "ready to pick" } else { "working" },
        g.winner.as_ref().map(|w| format!(" · kept {w}")).unwrap_or_default()
    )];
    for a in &g.attempts {
        let model = a.model.as_deref().map(|m| format!(" ({m})")).unwrap_or_default();
        let checks = match &a.checks {
            Some(c) if c.running => " · checks running".to_string(),
            Some(c) => format!(" · checks {}", if c.ok == Some(true) { "passed" } else { "failed" }),
            None => String::new(),
        };
        let mark = if a.winner { "★ " } else if a.kept { "· " } else { "  " };
        out.push(format!("{mark}{} {}{model} · {} · {} files +{} -{}{checks}", a.id, agent_name(&a.agent), state(a.state), a.files.len(), a.added, a.removed));
        if let Some(said) = a.said.as_deref().and_then(|s| s.lines().find(|l| !l.trim().is_empty())) {
            out.push(format!("    {}", said.trim()));
        }
    }
    if let Some(r) = &g.review {
        match &r.recommendation {
            Some(rec) => {
                out.push(format!("Recommended: {}", rec.pick));
                out.extend(rec.reasons.iter().map(|why| format!("  - {why}")));
            }
            None => out.push(format!("Comparing: {} ({})", r.id, state(r.state))),
        }
    }
    out.join("\n")
}

fn state(s: WorkState) -> &'static str {
    crate::show::state_word(s)
}

pub fn view_text(v: &AttemptsView) -> String {
    if v.groups.is_empty() {
        return format!("No attempts for {} yet. Start some with: threadline attempts start {} --agents claude,codex", v.lead, v.lead);
    }
    v.groups.iter().map(group_text).collect::<Vec<_>>().join("\n\n")
}

fn lead_of(ctx: &mut Ctx, attempt: &FeatureId) -> Result<FeatureId, Fail> {
    let f = ctx.feature(attempt)?;
    f.parent.ok_or_else(|| Fail::usage(format!("{attempt} isn't an attempt. Name one from: threadline attempts")))
}

fn feature_word(ctx: &Ctx, i: usize, what: &str) -> Result<FeatureId, Fail> {
    let word = ctx.word(i).ok_or_else(|| Fail::usage(format!("Name the {what}, like FEAT-5.")))?;
    place::feature_id(word).ok_or_else(|| Fail::usage(format!("{word} isn't a feature. Use an id like FEAT-5.")))
}

fn ids(ctx: &Ctx, key: &str) -> Result<Vec<FeatureId>, Fail> {
    ctx.args
        .value(key)
        .map(|list| list.split(',').filter(|w| !w.trim().is_empty()).map(|w| place::feature_id(w.trim()).ok_or_else(|| Fail::usage(format!("{w} isn't a feature. Use ids like FEAT-5,FEAT-6.")))).collect())
        .unwrap_or(Ok(Vec::new()))
}

fn out(v: AttemptsView, head: Option<String>) -> Out {
    let body = view_text(&v);
    let text = match head {
        Some(h) => format!("{h}\n{body}"),
        None => body,
    };
    Out::new(serde_json::to_value(&v).unwrap_or_default(), text)
}

pub fn run(ctx: &mut Ctx, words: &[&str]) -> Result<Out, Fail> {
    match words {
        ["attempts", "start", ..] => {
            let (id, _) = ctx.feature_at(2)?;
            let agents = parse_agents(ctx.args.value("agents").unwrap_or("claude,codex")).map_err(Fail::usage)?;
            let task = ctx.args.value("prompt").map(str::to_string);
            let repo = ctx.repo()?;
            let v: AttemptsView = parse(ctx.call(Request::AttemptsStart { repo, id: id.clone(), attempts: agents, task })?)?;
            Ok(out(v, Some(format!("✓ Started attempts for {id}. Wait with: threadline wait <ids>, then threadline attempts compare {id} or pick one."))))
        }
        ["attempts", "diff", ..] => {
            let attempt = feature_word(ctx, 2, "attempt")?;
            let lead = lead_of(ctx, &attempt)?;
            let repo = ctx.repo()?;
            let v = ctx.call(Request::AttemptsDiff { repo, id: lead, attempt })?;
            let patch = v.as_str().unwrap_or_default().to_string();
            Ok(Out::new(serde_json::json!({ "patch": patch }), patch))
        }
        ["attempts", "compare", ..] => {
            let (id, _) = ctx.feature_at(2)?;
            let agent = ctx.args.value("agent").map(place::agent).transpose().map_err(Fail::usage)?;
            let repo = ctx.repo()?;
            let mut v: AttemptsView = parse(ctx.call(Request::AttemptsCompare { repo: repo.clone(), id: id.clone(), agent })?)?;
            if ctx.args.flag("wait") {
                let started = Instant::now();
                let limit = ctx.args.value("timeout").and_then(|t| t.parse::<u64>().ok()).map(Duration::from_secs);
                while v.groups.first().and_then(|g| g.review.as_ref()).is_some_and(|r| !r.state.settled()) {
                    if limit.is_some_and(|l| started.elapsed() >= l) {
                        let mut o = out(v, Some("Still comparing.".into()));
                        o.code = 124;
                        return Ok(o);
                    }
                    ctx.client()?.next_event(Duration::from_secs(2))?;
                    v = parse(ctx.call(Request::AttemptsGet { repo: repo.clone(), id: id.clone() })?)?;
                }
            }
            Ok(out(v, None))
        }
        ["attempts", "pick", ..] => {
            let winner = feature_word(ctx, 2, "attempt to keep")?;
            let lead = lead_of(ctx, &winner)?;
            let keep = ids(ctx, "keep")?;
            let repo = ctx.repo()?;
            let v: AttemptsView = parse(ctx.call(Request::AttemptsPick { repo, id: lead.clone(), winner: Some(winner.clone()), keep: Some(keep) })?)?;
            Ok(out(v, Some(format!("✓ {lead} now has {winner}'s changes. The other attempts' folders are being removed."))))
        }
        ["attempts", "drop", ..] => {
            let (id, _) = ctx.feature_at(2)?;
            let keep = ids(ctx, "keep")?;
            let repo = ctx.repo()?;
            let v: AttemptsView = parse(ctx.call(Request::AttemptsPick { repo, id: id.clone(), winner: None, keep: Some(keep) })?)?;
            Ok(out(v, Some(format!("✓ Dropped the attempts for {id}."))))
        }
        ["attempts", ..] => {
            let (id, _) = ctx.feature_at(1)?;
            let repo = ctx.repo()?;
            let v: AttemptsView = parse(ctx.call(Request::AttemptsGet { repo, id })?)?;
            Ok(out(v, None))
        }
        _ => Err(Fail::usage(format!("Unknown command: {}.", words.join(" ")))),
    }
}

pub fn handoff(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(1)?;
    let agent = ctx.args.value("to").map(place::agent).transpose().map_err(Fail::usage)?;
    let repo = ctx.repo()?;
    let note = match (ctx.args.value("note"), ctx.args.value("note-file")) {
        (Some(n), _) => Some(n.to_string()),
        (None, Some(path)) => Some(std::fs::read_to_string(path).map_err(|e| Fail::usage(format!("Can't read {path}: {e}")))?),
        (None, None) => None,
    };
    let note = match note {
        Some(n) if !ctx.args.flag("draft") => n,
        _ => {
            let d: HandoffDraft = parse(ctx.call(Request::HandoffDraft { repo, id: id.clone(), agent: agent.clone() })?)?;
            if ctx.args.flag("draft") {
                return Ok(Out::new(serde_json::to_value(&d).unwrap_or_default(), d.note));
            }
            d.note
        }
    };
    let repo = ctx.repo()?;
    let stop = !ctx.args.flag("keep-running");
    let f: FeatureView = parse(ctx.call(Request::HandoffSend { repo, id: id.clone(), note, agent, stop: Some(stop), model: None })?)?;
    let who = f.last_run.as_ref().map(|r| agent_name(&r.agent).to_string()).unwrap_or_default();
    let text = if !stop && f.last_run.as_ref().is_some_and(|r| r.running) {
        format!("✓ The note goes out when {id}'s current turn ends.")
    } else {
        format!("✓ Handed {id} off · {who} is working")
    };
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), text))
}
