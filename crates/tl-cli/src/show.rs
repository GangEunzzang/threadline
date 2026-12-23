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

pub(crate) fn ago(ms: i64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(ms);
    let s = ((now - ms).max(0) / 1000) as u64;
    match s {
        0..=59 => format!("{s}s"),
        60..=3599 => format!("{}m", s / 60),
        3600..=86_399 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86_400),
    }
}

pub(crate) fn clip(text: &str, max: usize) -> String {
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
    let detail = w.gate.as_ref().map(|g| format!("needs your decision: {}", g.question)).or_else(|| w.question.as_deref().map(|q| format!("asked: {q}"))).or(after).or_else(|| w.said.as_deref().map(|s| clip(s, 70))).unwrap_or_else(|| clip(&w.task, 70));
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
                LogKind::Stopped => "stopped: ",
                LogKind::Note => "",
                LogKind::Dropped => "won't start: ",
                LogKind::Gate => "waits on your decision: ",
                LogKind::Decided => "you decided: ",
            };
            let text = l.reason.as_ref().map(|r| r.english()).unwrap_or_else(|| l.text.clone());
            out.push_str(&format!("  {:>4} {who}{what}{}\n", ago(l.at_ms), clip(&text, 80)));
        }
    }
    out
}

fn thread_state(s: &str) -> &'static str {
    match s {
        "waiting" => "waiting for you",
        "working" => "working",
        "in_review" => "in review",
        "local" => "not pushed",
        "merged" => "merged",
        _ => "quiet",
    }
}

fn thread_line(t: &serde_json::Value) -> String {
    let n = |k: &str| t[k].as_array().map_or(0, Vec::len);
    let name = t["issue_key"].as_str().map(str::to_string).unwrap_or_else(|| t["id"].as_str().unwrap_or_default().to_string());
    let mut parts = vec![thread_state(t["state"].as_str().unwrap_or_default()).to_string()];
    for (count, one, many) in [(n("sessions") as u64, "session", "sessions"), (t["commits"].as_u64().unwrap_or(0), "commit", "commits"), (n("prs") as u64, "PR", "PRs")] {
        if count > 0 {
            parts.push(format!("{count} {}", if count == 1 { one } else { many }));
        }
    }
    if let Some(f) = t["adopted"].as_str() {
        parts.push(format!("adopted as {f}"));
    }
    format!("{:<24} {}  ({} · {})", clip(&name, 24), clip(t["title"].as_str().unwrap_or_default(), 70), parts.join(" · "), ago(t["updated_ms"].as_i64().unwrap_or(0)))
}

/// Collected threads, one per line.
pub fn threads(list: &serde_json::Value, none: &str) -> String {
    let rows: Vec<String> = list.as_array().into_iter().flatten().map(thread_line).collect();
    if rows.is_empty() { none.to_string() } else { rows.join("\n") }
}

/// One collected thread with its pull requests, sessions, changed folders and commits.
pub fn thread(d: &serde_json::Value) -> String {
    let t = &d["thread"];
    let mut out = vec![thread_line(t)];
    if let Some(url) = t["issue_url"].as_str() {
        out.push(format!("Issue: {url}"));
    }
    let branches: Vec<&str> = t["branches"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str).collect();
    if !branches.is_empty() {
        out.push(format!("Branches: {}", branches.join(", ")));
    }
    let prs = t["prs"].as_array().cloned().unwrap_or_default();
    if !prs.is_empty() {
        out.push("\nPull requests".into());
        out.extend(prs.iter().map(|p| format!("  #{} {} ({}) {}", p["number"], clip(p["title"].as_str().unwrap_or_default(), 70), p["state"].as_str().unwrap_or_default(), p["url"].as_str().unwrap_or_default()).trim_end().to_string()));
    }
    let sessions = t["sessions"].as_array().cloned().unwrap_or_default();
    if !sessions.is_empty() {
        out.push("\nSessions".into());
        for s in &sessions {
            let state = if s["live"] == true { thread_state(s["state"].as_str().unwrap_or_default()) } else { "ended" };
            out.push(format!("  {} · {} · {} prompts · {} ago · {}", agent_label(s["agent"].as_str()), state, s["prompts"], ago(s["ended_ms"].as_i64().unwrap_or(0)), clip(s["title"].as_str().unwrap_or_default(), 70)));
        }
    }
    let areas: Vec<String> = t["areas"].as_array().into_iter().flatten().map(|a| format!("{} {}", a["dir"].as_str().unwrap_or_default(), a["files"])).collect();
    if !areas.is_empty() {
        out.push(format!("\nChanged: {}", areas.join(" · ")));
    }
    let commits = d["commits"].as_array().cloned().unwrap_or_default();
    if !commits.is_empty() {
        out.push("\nCommits".into());
        out.extend(commits.iter().take(30).map(|c| format!("  {} {}", c["sha"].as_str().unwrap_or_default().chars().take(8).collect::<String>(), clip(c["subject"].as_str().unwrap_or_default(), 80))));
        if commits.len() > 30 {
            out.push(format!("  … {} more", commits.len() - 30));
        }
    }
    out.join("\n")
}

fn uptime(s: u64) -> String {
    match s {
        0..=59 => format!("{s}s"),
        60..=3599 => format!("{}m", s / 60),
        3600..=86_399 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86_400),
    }
}

/// Listening ports by feature, one line each, then the ports two features want.
pub fn ports(view: &tl_core::PortsView, none: &str) -> String {
    use tl_core::{PortClaim, PortStarter};
    if !view.available {
        return "Can't list ports: lsof wasn't found on this machine (macOS has it at /usr/sbin/lsof).".into();
    }
    let place = |repo: &str, feature: &Option<tl_core::FeatureId>, title: &Option<String>| match feature {
        Some(f) => format!("{repo} {f} {}", title.as_deref().unwrap_or_default()).trim_end().to_string(),
        None => repo.to_string(),
    };
    let mut out = if view.items.is_empty() { none.to_string() } else { format!("{} open\n", if view.items.len() == 1 { "1 port".to_string() } else { format!("{} ports", view.items.len()) }) };
    let mut last = String::new();
    for i in &view.items {
        let head = place(&i.repo_name, &i.feature, &i.title);
        if head != last {
            out.push_str(&format!("{head}\n"));
            last = head;
        }
        let by = match i.started_by {
            PortStarter::Agent => "agent run",
            PortStarter::AgentPane => "agent terminal",
            PortStarter::Terminal => "terminal",
            PortStarter::Preview => "preview",
            PortStarter::Command => "command",
            PortStarter::Journey => "journey run",
            PortStarter::Folder => "feature folder",
        };
        let up = i.uptime_s.map(|s| format!(" · up {}", uptime(s))).unwrap_or_default();
        out.push_str(&format!("  {:<5} {} · {} · pid {} · {by}{up}\n", i.port, i.url, clip(&i.command, 60), i.pid));
    }
    for c in &view.conflicts {
        let parties: Vec<String> = c
            .parties
            .iter()
            .map(|p| {
                let how = match p.claim {
                    PortClaim::Listening => "listening",
                    PortClaim::Refused => "found it taken",
                    PortClaim::Preview => "preview set to it",
                };
                format!("{} ({how})", place(&p.repo_name, &p.feature, &None))
            })
            .collect();
        out.push_str(&format!("Conflict on {}: {}\n", c.port, parties.join(", ")));
    }
    out.trim_end().to_string()
}

/// The domain map, one domain per line under its area.
pub fn domains(v: &serde_json::Value) -> String {
    let text = |x: &serde_json::Value| x.as_str().unwrap_or_default().to_string();
    if v["scanning"] == true && v["exists"] != true {
        return "Reading the code. Ask again in a moment.".to_string();
    }
    if v["exists"] != true {
        return "No endpoints or tables found in this repository's code.".to_string();
    }
    let frameworks: Vec<String> = v["frameworks"].as_array().into_iter().flatten().map(text).collect();
    let mut out = vec![format!("{} · {} endpoints · {} tables · {} jobs", frameworks.join(", "), v["endpoints"], v["tables"], v["jobs"])];
    for a in v["areas"].as_array().into_iter().flatten() {
        out.push(format!("\n{}", text(&a["name"])));
        for d in a["domains"].as_array().into_iter().flatten() {
            let mut line = format!("  {:<24} {:>4} endpoints · {} tables · {} docs", text(&d["id"]), d["endpoints"], d["tables"], d["docs"]);
            if d["commits"].as_u64().unwrap_or(0) > 0 {
                line.push_str(&format!(" · {} commits in 30 days", d["commits"]));
            }
            if d["fresh"].as_u64().unwrap_or(0) > 0 {
                line.push_str(&format!(" · {} new", d["fresh"]));
            }
            out.push(line);
        }
    }
    out.push("\nOne domain: threadline domains show <id>. An endpoint: threadline endpoint <path>.".to_string());
    out.join("\n")
}

fn endpoint_line(e: &serde_json::Value) -> String {
    let s = |k: &str| e[k].as_str().unwrap_or_default();
    let mut line = format!("  {:<7} {}  {}:{}", s("method"), s("path"), s("file"), e["line"]);
    if !s("handler").is_empty() {
        line.push_str(&format!("  {}", s("handler")));
    }
    line
}

/// One domain: its folders, a page of endpoints, tables, jobs, docs, recent work and tests.
pub fn domain(v: &serde_json::Value) -> String {
    let text = |x: &serde_json::Value| x.as_str().unwrap_or_default().to_string();
    let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
    let card = &v["card"];
    let dirs: Vec<String> = card["dirs"].as_array().into_iter().flatten().map(text).collect();
    let mut out = vec![format!("{} ({}) · {} · {}", text(&card["name"]), text(&card["id"]), text(&card["area"]), dirs.join(", "))];
    let page = &v["endpoints"];
    let items = page["items"].as_array().cloned().unwrap_or_default();
    out.push(format!("\nEndpoints {} of {}", items.len(), page["matching"]));
    out.extend(items.iter().map(endpoint_line));
    let more = page["matching"].as_u64().unwrap_or(0).saturating_sub(page["offset"].as_u64().unwrap_or(0) + items.len() as u64);
    if more > 0 {
        out.push(format!("  … {more} more: --offset {}", page["offset"].as_u64().unwrap_or(0) + items.len() as u64));
    }
    let tables = list("tables");
    if !tables.is_empty() {
        out.push("\nTables".into());
        for t in &tables {
            let to: Vec<String> = t["relations"].as_array().into_iter().flatten().map(|r| text(&r["to"])).collect();
            out.push(format!("  {} ({})  {}:{}{}", text(&t["name"]), text(&t["entity"]), text(&t["file"]), t["line"], if to.is_empty() { String::new() } else { format!("  → {}", to.join(", ")) }));
        }
    }
    let jobs = list("jobs");
    if !jobs.is_empty() {
        out.push("\nJobs".into());
        out.extend(jobs.iter().map(|j| format!("  {} ({}{})  {}:{}", text(&j["name"]), text(&j["kind"]), j["schedule"].as_str().map(|s| format!(", {s}")).unwrap_or_default(), text(&j["file"]), j["line"])));
    }
    let docs = list("docs");
    if !docs.is_empty() {
        out.push("\nDocs".into());
        out.extend(docs.iter().map(|d| format!("  {}{}", text(&d["path"]), if d["stale"] == true { "  (older than the code)" } else { "" })));
    }
    let work = list("work");
    if !work.is_empty() {
        out.push("\nRecent work".into());
        out.extend(work.iter().take(10).map(|w| format!("  {} {} ({} ago)", text(&w["commit"]), clip(w["title"].as_str().unwrap_or_default(), 70), ago(w["at_ms"].as_i64().unwrap_or(0)))));
    }
    if v["tests_total"].as_u64().unwrap_or(0) > 0 {
        out.push(format!("\nTests: {} files", v["tests_total"]));
    }
    out.join("\n")
}

/// What a search of the domain map found.
pub fn domain_hits(v: &serde_json::Value, none: &str) -> String {
    let rows: Vec<String> = v
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            let s = |k: &str| h[k].as_str().unwrap_or_default();
            match s("kind") {
                "endpoint" => format!("{:<7} {}  {}:{}  ({})", s("method"), s("path"), s("file"), h["line"], s("domain")),
                "table" => format!("table   {}  {}:{}  ({})", s("label"), s("file"), h["line"], s("domain")),
                _ => format!("domain  {} ({})", s("label"), s("domain")),
            }
        })
        .collect();
    if rows.is_empty() { none.to_string() } else { rows.join("\n") }
}

/// One endpoint: where it is handled, who may call it and the models it takes and returns.
pub fn endpoint(v: &serde_json::Value) -> String {
    let e = &v["endpoint"];
    let s = |k: &str| e[k].as_str().unwrap_or_default();
    let mut out = vec![format!("{} {}", s("method"), s("path")), format!("Domain: {} ({})", v["domain_name"].as_str().unwrap_or_default(), v["domain"].as_str().unwrap_or_default()), format!("Handler: {}:{} {}", s("file"), e["line"], s("handler")).trim_end().to_string()];
    if !s("summary").is_empty() {
        out.push(s("summary").to_string());
    }
    let auth: Vec<&str> = e["auth"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str).collect();
    if !auth.is_empty() {
        out.push(format!("Guarded by: {}", auth.join(", ")));
    }
    for m in v["models"].as_array().into_iter().flatten() {
        let at = m["file"].as_str().map(|f| format!("  {f}:{}", m["line"])).unwrap_or_default();
        out.push(format!("{}: {}{at}", if m["role"] == "request" { "Takes" } else { "Returns" }, m["name"].as_str().unwrap_or_default()));
    }
    for d in v["docs"].as_array().into_iter().flatten() {
        out.push(format!("Doc: {}", d["path"].as_str().unwrap_or_default()));
    }
    for c in v["callers"].as_array().into_iter().flatten() {
        out.push(format!("Called by: {}", caller(c)));
    }
    out.join("\n")
}

fn caller(c: &serde_json::Value) -> String {
    let s = |k: &str| c[k].as_str().unwrap_or_default();
    let what = if c["screen"].is_null() { "module" } else { "screen" };
    format!("{} · {what} {}  {}:{}", s("repo"), s("name"), s("file"), c["line"])
}

/// What a change does across the repositories of a project.
pub fn impact(v: &serde_json::Value) -> String {
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let (changes, broken, checked) = (list("changes"), list("broken"), list("checked"));
    let names: Vec<&str> = checked.iter().filter_map(serde_json::Value::as_str).collect();
    if v["applies"] == false {
        return "This repository has no endpoints and makes no API calls, so a change here reaches no other repository.".to_string();
    }
    let mut out = Vec::new();
    if changes.is_empty() && broken.is_empty() {
        out.push("No endpoint was removed, moved or changed, and no new call misses a backend.".to_string());
    }
    for c in &changes {
        let s = |k: &str| c[k].as_str().unwrap_or_default();
        let detail = c["detail"].as_str().map(|d| if c["kind"] == "moved" { format!(" → {d}") } else { format!(" ({d})") }).unwrap_or_default();
        out.push(format!("{} {} {}{detail}  {}:{}", s("kind"), s("method"), s("path"), s("file"), c["line"]));
        let callers = c["callers"].as_array().cloned().unwrap_or_default();
        if callers.is_empty() {
            out.push("  nothing in the connected repositories calls it".to_string());
        }
        out.extend(callers.iter().map(|x| format!("  {}", caller(x))));
    }
    if !broken.is_empty() {
        out.push("Calls that reach no endpoint:".to_string());
        out.extend(broken.iter().map(|b| format!("  {} {} (meant for {})  {}", b["method"].as_str().unwrap_or_default(), b["path"].as_str().unwrap_or_default(), b["backend"].as_str().unwrap_or_default(), caller(&b["caller"]))));
    }
    out.push(match (names.is_empty(), v["screens"].as_u64().unwrap_or(0)) {
        (true, _) => "No repository is connected to this one. Connect its backend or client apps in Repository setup to see what a change reaches.".to_string(),
        (false, 0) => format!("Checked {}: no screen is affected.", names.join(", ")),
        (false, n) => format!("Checked {}: {n} screen{} affected.", names.join(", "), if n == 1 { "" } else { "s" }),
    });
    if v["scanning"] == true {
        out.push("Some code is still being read; run it again in a moment.".to_string());
    }
    out.join("\n")
}

fn ci_state(pr: &tl_core::ci::PrWatch) -> String {
    use tl_core::ci::{CiState, ReviewState};
    let (done, all) = pr.progress();
    let review = match pr.review {
        ReviewState::Approved => " · approved",
        ReviewState::ChangesRequested => " · changes requested",
        ReviewState::Required => " · review required",
        ReviewState::None => "",
    };
    match pr.state {
        CiState::Failed => format!("failed: {}", pr.failing_names().join(", ")),
        CiState::Running => format!("running {done}/{all}"),
        CiState::Ready => format!("ready to merge{review}"),
        CiState::Passed => format!("checks passed{review}{}", match pr.merge_state.as_str() {
            "dirty" => " · conflicts",
            "behind" => " · behind its base",
            _ if pr.draft => " · draft",
            _ => "",
        }),
        CiState::None => "no checks".to_string(),
    }
}

/// Your open pull requests and where their checks stand, one per line.
pub fn ci_list(view: &tl_core::ci::CiView) -> String {
    if let Some(problem) = &view.problem {
        return problem.text();
    }
    if !view.settings.watch {
        return "Watching pull request checks is off for this repository. Turn it on in Settings → Pull request checks.".into();
    }
    if view.prs.is_empty() {
        return "No open pull requests of yours here.".into();
    }
    view.prs.iter().map(|p| format!("#{:<5} {}  ({} · {})", p.number, clip(&p.title, 60), ci_state(p), p.branch)).collect::<Vec<_>>().join("\n")
}

/// One pull request's checks; when something failed, the message with the relevant part of the log.
pub fn ci(d: &tl_core::ci::CiDetail) -> String {
    let pr = &d.pr;
    let mut out = vec![format!("#{} {} ({})", pr.number, pr.title, ci_state(pr)), format!("{} · {} at {}", pr.url, pr.branch, pr.head.chars().take(8).collect::<String>())];
    if d.prompt.is_empty() {
        let (done, all) = pr.progress();
        if all > 0 {
            out.push(format!("{done} of {all} checks finished."));
        }
        return out.join("\n");
    }
    out.push(String::new());
    out.push(d.prompt.clone());
    if let Some(note) = &d.log_note {
        out.push(format!("\n(A log couldn't be read: {note})"));
    }
    out.join("\n")
}

fn notion_kind(kind: tl_core::notion::NotionKind) -> &'static str {
    match kind {
        tl_core::notion::NotionKind::Page => "page",
        tl_core::notion::NotionKind::Database => "database",
    }
}

/// `repo` is the repository the picks belong to; what is read from Notion is chosen per repository.
pub fn notion_status(v: &serde_json::Value, repo: Option<&str>) -> String {
    let c = &v["connection"];
    let mut out = Vec::new();
    out.push(match c["state"].as_str() {
        Some("connected") => format!(
            "Notion: connected to {}{} · {} pages and {} databases shared",
            c["workspace"].as_str().unwrap_or("a workspace"),
            c["integration"].as_str().map(|i| format!(" as {i}")).unwrap_or_default(),
            c["pages"].as_u64().unwrap_or(0),
            c["databases"].as_u64().unwrap_or(0)
        ),
        Some("revoked") => "Notion: the saved token was turned down. Connect again in Settings → Notion.".to_string(),
        _ => "Notion: not connected. Connect it in Settings → Notion.".to_string(),
    });
    if let Some(sources) = v["sources"].as_array() {
        let names: Vec<String> = sources.iter().map(|s| format!("{} ({})", s["title"].as_str().unwrap_or_default(), s["kind"].as_str().unwrap_or_default())).collect();
        let shared = c["pages"].as_u64().unwrap_or(0) + c["databases"].as_u64().unwrap_or(0);
        let name = repo.map(|r| r.trim_end_matches('/').rsplit('/').next().unwrap_or(r).to_string());
        let reads = name.map(|n| format!("Reads in {n}")).unwrap_or_else(|| "Reads".to_string());
        out.push(if names.is_empty() && c["state"] == "connected" && shared > 0 {
            format!("{reads}: nothing yet. What is read is chosen per repository: open this repository's Docs in the app and choose what to read.")
        } else if names.is_empty() {
            format!("{reads}: nothing picked yet. What is read is chosen per repository.")
        } else {
            format!("{reads}: {} · {} pages as docs", names.join(", "), v["docs"].as_array().map(Vec::len).unwrap_or(0))
        });
        let skipped: Vec<tl_core::notion::NotionSkipped> = serde_json::from_value(v["skipped"].clone()).unwrap_or_default();
        if !skipped.is_empty() {
            out.push(format!("Found but not read: {}", skipped.len()));
            out.extend(skipped.iter().map(|s| format!("  {}", s.line())));
        }
        for d in v["docs"].as_array().into_iter().flatten().filter(|d| d["state"] != "current") {
            out.push(format!("  {} · {}", d["path"].as_str().unwrap_or_default(), d["state"].as_str().unwrap_or_default().replace('_', " ")));
        }
    }
    for k in v["kinds"].as_array().into_iter().flatten() {
        let place = k["place"]["title"].as_str().map(|t| format!(" → {t}")).unwrap_or_default();
        out.push(format!("Publishes {}: {}{place} · {} of {} in Notion", k["kind"].as_str().unwrap_or_default(), if k["on"] == true { "on" } else { "off" }, k["published"].as_u64().unwrap_or(0), k["docs"].as_u64().unwrap_or(0)));
    }
    for p in v["published"].as_array().into_iter().flatten().filter(|p| p["state"] != "current") {
        out.push(format!("  {} · {}", p["path"].as_str().unwrap_or_default(), p["state"].as_str().unwrap_or_default().replace('_', " ")));
    }
    if let Some(m) = v["issue"]["message"].as_str().or_else(|| c["issue"]["message"].as_str()) {
        let about = v["issue"]["about"].as_str().map(|a| format!(" (reading {a})")).unwrap_or_default();
        out.push(format!("Needs you: {m}{about}"));
    }
    if v["sources"].is_null() && c["state"] == "connected" {
        out.push("Reads: run this inside a repository to see what it reads. What is read is chosen per repository.".to_string());
    }
    out.join("\n")
}

pub fn notion_found(items: &[tl_core::notion::NotionItem]) -> String {
    if items.is_empty() {
        return "Nothing shared with the integration matches.".to_string();
    }
    items.iter().map(|i| format!("{}  {}  {}  {}", notion_kind(i.kind), i.id, i.title, i.url)).collect::<Vec<_>>().join("\n")
}

pub fn notion_plan(plan: &tl_core::notion::PublishPlan) -> String {
    use tl_core::notion::PlanAction;
    let mut out = vec![format!("Plan: {} to create, {} to update, {} unchanged, {} skipped", plan.creates, plan.updates, plan.unchanged, plan.skipped)];
    for i in &plan.items {
        let action = match i.action {
            PlanAction::Create => "create",
            PlanAction::Update => "update",
            PlanAction::Unchanged => "unchanged",
            PlanAction::Skip => "skip",
        };
        out.push(format!("  {action:<9} {} · {} blocks → {}{}", i.path, i.blocks, if i.place.is_empty() { "no destination" } else { &i.place }, i.note.as_deref().map(|n| format!(" · {n}")).unwrap_or_default()));
    }
    if let Some(issue) = &plan.issue {
        out.push(format!("Needs you: {}", issue.message));
    }
    out.join("\n")
}

pub fn notion_published(v: &serde_json::Value) -> String {
    let r = &v["last_publish"];
    let mut out = vec![format!("Published: {} created, {} updated", r["created"].as_u64().unwrap_or(0), r["updated"].as_u64().unwrap_or(0))];
    for f in r["failed"].as_array().into_iter().flatten() {
        out.push(format!("  failed: {}", f.as_str().unwrap_or_default()));
    }
    if let Some(m) = v["issue"]["message"].as_str() {
        out.push(format!("Needs you: {m}"));
    }
    out.join("\n")
}

pub fn confluence_status(v: &serde_json::Value) -> String {
    let c = &v["connection"];
    let mut out = vec![match c["state"].as_str() {
        Some("connected") => format!("Confluence: connected to {}{} · {} spaces", c["site"].as_str().unwrap_or("a site").trim_start_matches("https://"), c["user"].as_str().map(|u| format!(" as {u}")).unwrap_or_default(), c["spaces"].as_u64().unwrap_or(0)),
        Some("revoked") => "Confluence: the saved token was turned down. Connect again in Settings → Confluence.".to_string(),
        _ => "Confluence: not connected. Connect it in Settings → Confluence.".to_string(),
    }];
    if let Some(sources) = v["sources"].as_array() {
        let docs = v["docs"].as_array().cloned().unwrap_or_default();
        out.push(if sources.is_empty() { "Reads nothing yet. Pick spaces or pages in Settings → Confluence.".to_string() } else { format!("Reads {} pages from {} picked spaces and pages:", docs.len(), sources.len()) });
        for s in sources {
            let n = docs.iter().filter(|d| d["source"] == s["id"]).count();
            out.push(format!("  {} ({}) · {n} pages", s["title"].as_str().unwrap_or_default(), s["kind"].as_str().unwrap_or_default()));
        }
        for d in &docs {
            out.push(format!("  {}  v{}  {}", d["path"].as_str().unwrap_or_default(), d["version"].as_u64().unwrap_or(0), d["title"].as_str().unwrap_or_default()));
        }
    }
    if let Some(m) = v["issue"]["message"].as_str().or_else(|| c["issue"]["message"].as_str()) {
        out.push(format!("Needs you: {m}"));
    }
    out.join("\n")
}

pub fn confluence_found(v: &serde_json::Value) -> String {
    let mut out = Vec::new();
    for s in v["spaces"].as_array().into_iter().flatten() {
        out.push(format!("space  {}  {} ({})", s["id"].as_str().unwrap_or_default(), s["name"].as_str().unwrap_or_default(), s["key"].as_str().unwrap_or_default()));
    }
    for p in v["pages"].as_array().into_iter().flatten() {
        out.push(format!("page   {}  {} · {}  {}", p["id"].as_str().unwrap_or_default(), p["title"].as_str().unwrap_or_default(), p["space"].as_str().unwrap_or_default(), p["url"].as_str().unwrap_or_default()));
    }
    if out.is_empty() { "Nothing matches in Confluence.".to_string() } else { out.join("\n") }
}

pub fn confluence_publish(v: &serde_json::Value) -> String {
    let (title, place, blocks) = (v["title"].as_str().unwrap_or_default(), v["place"].as_str().unwrap_or_default(), v["blocks"].as_u64().unwrap_or(0));
    let done = v["done"] == true;
    let line = match (v["action"].as_str(), done) {
        (Some("update"), false) => format!("Would save “{title}” over “{place}” as version {} ({blocks} blocks).", v["version"].as_u64().unwrap_or(0)),
        (Some("update"), true) => format!("Saved “{title}” as version {} of “{place}” ({blocks} blocks).", v["version"].as_u64().unwrap_or(0)),
        (_, false) => format!("Would create “{title}” under “{place}” ({blocks} blocks)."),
        (_, true) => format!("Created “{title}” under “{place}” ({blocks} blocks)."),
    };
    match v["url"].as_str().filter(|_| done) {
        Some(url) => format!("{line}\n{url}"),
        None => line,
    }
}
