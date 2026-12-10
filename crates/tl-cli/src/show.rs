use std::time::{SystemTime, UNIX_EPOCH};
use tl_core::orchestration::{LogKind, WorkState, WorkerView, WorkersView};
use tl_core::{FeatureView, StageId, StageStatus};

pub fn state_word(s: WorkState) -> &'static str {
    match s {
        WorkState::Queued => "queued",
        WorkState::Waiting => "waiting",
        WorkState::Working => "working",
        WorkState::NeedsYou => "needs you",
        WorkState::Paused => "paused",
        WorkState::Done => "done",
        WorkState::Failed => "failed",
    }
}

fn agent_label(agent: Option<&str>) -> &'static str {
    match agent {
        Some("codex") => "Codex",
        Some(_) => "Claude Code",
        None => "—",
    }
}

/// The stage the feature is on: the first one that isn't done.
pub fn step(f: &FeatureView) -> &'static str {
    let stage = f.stages.iter().find(|s| !matches!(s.status, StageStatus::Done | StageStatus::Skipped)).or(f.stages.last());
    match stage.map(|s| s.id) {
        Some(StageId::Spec) => "Spec",
        Some(StageId::Design) => "Design",
        Some(StageId::Build) => "Build",
        Some(StageId::Qa) => "Checks",
        Some(StageId::Ship) => "Ship",
        None => "—",
    }
}

fn ago(ms: i64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(ms);
    let s = ((now - ms).max(0) / 1000) as u64;
    match s {
        0..=59 => format!("{s}s"),
        60..=3599 => format!("{}m", s / 60),
        3600..=86_399 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86_400),
    }
}

fn clip(text: &str, max: usize) -> String {
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() <= max && !text.contains('\n') {
        return line.to_string();
    }
    let mut out: String = line.chars().take(max).collect();
    out.push('…');
    out
}

fn row(prefix: &str, f: &FeatureView) -> String {
    let name = format!("{prefix}{}", f.id);
    format!(
        "{:<14} {:<7} {:<12} {:<10} {:<5} {}\n",
        name,
        step(f),
        agent_label(f.last_run.as_ref().map(|r| r.agent.as_str()).or(f.waiting_agent.as_deref())),
        state_word(WorkState::of(f)),
        ago(f.updated_ms),
        clip(&f.title, 50)
    )
}

/// Features as a table; with `tree`, workers sit under their lead.
pub fn table(list: &[FeatureView], tree: bool) -> String {
    let mut out = format!("{:<14} {:<7} {:<12} {:<10} {:<5} TITLE\n", "FEATURE", "STEP", "AGENT", "STATE", "FOR");
    for f in list {
        let parent_listed = f.parent.as_ref().is_some_and(|p| list.iter().any(|l| &l.id == p));
        if tree && parent_listed {
            continue;
        }
        out.push_str(&row("", f));
        if !tree {
            continue;
        }
        branch(&mut out, list, f, "", 1);
    }
    out
}

fn branch(out: &mut String, list: &[FeatureView], f: &FeatureView, indent: &str, depth: u32) {
    if depth > tl_core::orchestration::MAX_WORKER_DEPTH {
        return;
    }
    let kids: Vec<&FeatureView> = f.workers.iter().filter_map(|w| list.iter().find(|l| &l.id == w)).collect();
    for (i, k) in kids.iter().enumerate() {
        let last = i + 1 == kids.len();
        out.push_str(&row(&format!("{indent}{}", if last { "└ " } else { "├ " }), k));
        branch(out, list, k, &format!("{indent}{}", if last { "  " } else { "│ " }), depth + 1);
    }
}

pub fn agent_line(f: &FeatureView) -> String {
    match &f.last_run {
        Some(r) if r.running => format!("{} started · {}", agent_label(Some(&r.agent)), r.branch),
        Some(r) => format!("{} · {}", agent_label(Some(&r.agent)), r.branch),
        None => "No agent yet".to_string(),
    }
}

pub fn feature(f: &FeatureView, w: &WorkersView) -> String {
    let lead = &w.lead;
    let mut out = format!("{} · {}\n", f.id, f.title);
    out.push_str(&format!("State    {} · {} · {}\n", state_word(lead.state), step(f), agent_label(lead.agent.as_deref())));
    if let Some(p) = &f.parent {
        out.push_str(&format!("Worker of {p}\n"));
    }
    if !f.workers.is_empty() {
        let ids: Vec<String> = f.workers.iter().map(|w| w.to_string()).collect();
        out.push_str(&format!("Workers  {}\n", ids.join(", ")));
    }
    if let Some(q) = &lead.question {
        out.push_str(&format!("Asked    {q}\n"));
    }
    if let Some(r) = &f.last_run {
        out.push_str(&format!("Folder   {}\nBranch   {}\n", r.worktree, r.branch));
    }
    if lead.files > 0 {
        out.push_str(&format!("Files    {} · +{} −{}\n", lead.files, lead.added, lead.removed));
    }
    if let Some(said) = &lead.said {
        out.push_str(&format!("Said     {}\n", said.replace('\n', "\n         ")));
    }
    out.push_str(&format!("\n{}\n", f.spec.trim()));
    out
}

fn worker_line(w: &WorkerView) -> String {
    let changes = if w.files > 0 { format!(" · {} files +{}", w.files, w.added) } else { String::new() };
    let after = (!w.after.is_empty()).then(|| format!("starts after {}", w.after.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ")));
    let detail = w.question.as_deref().map(|q| format!("asked: {q}")).or(after).or_else(|| w.said.as_deref().map(|s| clip(s, 70))).unwrap_or_else(|| clip(&w.task, 70));
    let indent = "  ".repeat(w.depth.saturating_sub(1) as usize);
    format!("{indent}{:<9} {:<12} {:<10} {}{changes}\n{indent}          {}\n", w.id.to_string(), agent_label(w.agent.as_deref()), state_word(w.state), clip(&w.title, 40), detail)
}

pub fn workers(w: &WorkersView) -> String {
    let mut out = format!("Lead {}\n", worker_line(&w.lead).trim_end());
    if w.workers.is_empty() {
        out.push_str("\nNo workers yet. Start one with: threadline feature new \"<title>\" --parent ");
        out.push_str(w.lead.id.as_str());
        out.push_str(" --agent codex --prompt \"<task>\"\n");
        return out;
    }
    out.push('\n');
    for k in &w.workers {
        out.push_str(&worker_line(k));
    }
    if !w.log.is_empty() {
        out.push_str("\nLog\n");
        for l in &w.log {
            let who = l.worker.as_ref().map(|w| format!("{w} ")).unwrap_or_default();
            let what = match l.kind {
                LogKind::Started => "started: ",
                LogKind::Asked => "asked: ",
                LogKind::Answered => "was told: ",
                LogKind::Done => "done: ",
                LogKind::Failed => "failed: ",
                LogKind::Note => "",
                LogKind::Dropped => "won't start: ",
            };
            let text = l.reason.as_ref().map(|r| r.english()).unwrap_or_else(|| l.text.clone());
            out.push_str(&format!("  {:>4} {who}{what}{}\n", ago(l.at_ms), clip(&text, 80)));
        }
    }
    out
}
