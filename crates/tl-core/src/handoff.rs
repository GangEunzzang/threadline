use crate::event::{Event, EventKind, FileChange};
use crate::spec::{CriterionState, CriterionStatus};

const MESSAGES: usize = 8;
const MESSAGE_CHARS: usize = 400;
const REPLY_CHARS: usize = 1200;

/// A compact account of the thread for an agent that takes over from another one.
/// `None` when no other agent has worked on the thread yet.
pub fn summary(events: &[Event], next_agent: &str, label: impl Fn(&str) -> String) -> Option<String> {
    let agents = agents(events);
    let others: Vec<String> = agents.iter().filter(|a| a.as_str() != next_agent).map(|a| label(a)).collect();
    if others.is_empty() {
        return None;
    }
    account(
        events,
        format!(
            "You are taking over this thread from {}. You don't have their session, so here is what happened so far, taken from the thread. Read the files in this folder for the current state; don't redo finished work.",
            others.join(" and ")
        ),
    )
}

/// The same account for an agent starting a new session on a thread it can't resume part-way, such as after a rewind.
/// `None` when nothing was asked yet.
pub fn recap(events: &[Event]) -> Option<String> {
    recap_with(events, &[])
}

/// A recap that starts with `earlier`, the conversation the session had before it was taken over into this thread.
pub fn recap_with(events: &[Event], earlier: &[crate::session::SessionTurn]) -> Option<String> {
    let said: Vec<&crate::session::SessionTurn> = earlier.iter().filter(|t| t.role != crate::session::TurnRole::Tool).collect();
    if said.is_empty() && !events.iter().any(|e| matches!(e.kind, EventKind::MessageSent { .. })) {
        return None;
    }
    let mut intro = "This is a new session on a thread we already worked on. Here is the conversation up to now, taken from the thread; anything after it was taken back. Read the files in this folder for the current state; don't redo finished work.".to_string();
    if !said.is_empty() {
        intro.push_str("\n\nOur conversation before this thread, oldest first:");
        let skip = said.len().saturating_sub(EARLIER);
        if skip > 0 {
            intro.push_str(&format!("\n- ({skip} earlier messages left out)"));
        }
        for t in said.iter().skip(skip) {
            let who = if t.role == crate::session::TurnRole::User { "Me" } else { "You" };
            intro.push_str(&format!("\n- {who}: {}", clip(&t.text, MESSAGE_CHARS)));
        }
    }
    account(events, intro)
}

const EARLIER: usize = 12;

fn agents(events: &[Event]) -> Vec<String> {
    let mut agents: Vec<String> = Vec::new();
    for e in events {
        if let EventKind::RunStarted { agent, .. } = &e.kind
            && !agents.contains(agent)
        {
            agents.push(agent.clone());
        }
    }
    agents
}

fn account(events: &[Event], intro: String) -> Option<String> {
    let mut asked: Vec<String> = Vec::new();
    let mut files: Vec<FileChange> = Vec::new();
    let mut reply = String::new();
    let mut run_text = String::new();
    let mut open: Vec<CriterionStatus> = Vec::new();
    let mut checks: Option<(String, bool)> = None;
    let mut queued = 0usize;
    for e in events {
        match &e.kind {
            EventKind::MessageSent { text } => asked.push(clip(text, MESSAGE_CHARS)),
            EventKind::DesignRequested { brief, .. } if !brief.trim().is_empty() => asked.push(clip(&format!("(design) {brief}"), MESSAGE_CHARS)),
            EventKind::RunStarted { .. } => run_text.clear(),
            EventKind::AgentText { text, .. } => {
                run_text.push_str(text);
                run_text.push('\n');
            }
            EventKind::RunFinished { summary, .. } => {
                let said = summary.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(&run_text);
                if !said.trim().is_empty() {
                    reply = said.trim().to_string();
                }
            }
            EventKind::FilesChanged { files: f, .. } => files = f.clone(),
            EventKind::CriteriaReport { items, .. } => open = items.iter().filter(|i| i.status != CriterionState::Done).cloned().collect(),
            EventKind::ChecksFinished { command, ok, .. } => checks = Some((command.clone(), *ok)),
            EventKind::MessageQueued { .. } => queued += 1,
            EventKind::MessageUnqueued { .. } => queued = queued.saturating_sub(1),
            _ => {}
        }
    }
    let mut out = vec![intro];
    if !asked.is_empty() {
        out.push("\nWhat I asked, oldest first:".into());
        let skip = asked.len().saturating_sub(MESSAGES);
        if skip > 0 {
            out.push(format!("- ({skip} earlier messages left out)"));
        }
        out.extend(asked.iter().skip(skip).map(|m| format!("- {m}")));
    }
    if !files.is_empty() {
        out.push("\nFiles changed on this branch so far:".into());
        out.extend(files.iter().map(|f| format!("- {} (+{} -{})", f.path, f.added, f.removed)));
    }
    if !reply.is_empty() {
        out.push(format!("\nThe last reply:\n{}", clip(&reply, REPLY_CHARS)));
    }
    let mut todo: Vec<String> = open.iter().map(|c| if c.note.is_empty() { format!("- {}", c.criterion) } else { format!("- {} ({})", c.criterion, c.note) }).collect();
    if let Some((command, false)) = &checks {
        todo.push(format!("- Checks failed: {command}"));
    }
    if queued > 0 {
        todo.push(format!("- {queued} of my messages are still waiting to be sent"));
    }
    if !todo.is_empty() {
        out.push("\nStill open:".into());
        out.extend(todo);
    }
    Some(out.join("\n"))
}

/// The note for a handoff, ready for the person to edit before it goes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HandoffDraft {
    /// The agent that worked on it last; none when no agent ran yet.
    pub from: Option<String>,
    pub to: String,
    pub note: String,
    /// An agent is working right now; it stops, or finishes its turn, before the handoff.
    pub running: bool,
    /// The last run stopped at its plan limit.
    pub limited: bool,
}

/// What a written handoff draws on besides the thread.
pub struct NoteInput<'a> {
    pub feature: &'a crate::feature::FeatureView,
    pub events: &'a [Event],
    /// The agent handing over, by name; none when no agent ran yet.
    pub from: Option<String>,
    pub to: String,
    /// Commits on the feature's branch, oldest first: short id and subject.
    pub commits: Vec<(String, String)>,
    pub link: String,
}

const NOTE_FILES: usize = 20;
const NOTE_COMMITS: usize = 10;
const ERROR_LINES: usize = 12;

/// The note the next agent starts with: goal, spec, what's done, what's left, open questions and the last errors. The person may edit it.
pub fn note(input: &NoteInput) -> String {
    let f = input.feature;
    let mut out = vec![format!("# Handoff: {} · {}", f.id, f.title)];
    out.push(match &input.from {
        Some(from) if *from == input.to => format!("A fresh {} session takes over from the last one. You don't have its conversation; this note and the files in this folder are the state.", input.to),
        Some(from) => format!("You ({}) take over from {from}. You don't have its session; this note and the files in this folder are the state. Don't redo finished work.", input.to),
        None => format!("You ({}) take this work on.", input.to),
    });
    out.push(format!("\n## Goal\n{}", goal(&f.spec, &f.title)));
    let mut spec = format!("\n## Spec\nThe full spec is {} in Threadline: run `threadline feature show {}` or open {}.", f.id, f.id, input.link);
    if !f.criteria.is_empty() {
        spec.push_str("\nDone when:");
        for c in &f.criteria {
            spec.push_str(&format!("\n- {c}"));
        }
    }
    out.push(spec);

    let mut done: Vec<String> = Vec::new();
    if !input.commits.is_empty() {
        done.push("Commits on this branch:".into());
        let skip = input.commits.len().saturating_sub(NOTE_COMMITS);
        done.extend(input.commits.iter().skip(skip).map(|(id, subject)| format!("- {id} {subject}")));
    }
    if !f.files.is_empty() {
        done.push("Files changed so far (already in this folder):".into());
        done.extend(f.files.iter().take(NOTE_FILES).map(|c| format!("- {} (+{} -{})", c.path, c.added, c.removed)));
        if f.files.len() > NOTE_FILES {
            done.push(format!("- and {} more", f.files.len() - NOTE_FILES));
        }
    }
    let mut reply = String::new();
    let mut run_text = String::new();
    let mut last_failure: Option<String> = None;
    let mut refused: Vec<String> = Vec::new();
    let mut open: Option<Vec<CriterionStatus>> = None;
    for e in input.events {
        match &e.kind {
            EventKind::RunStarted { .. } => {
                run_text.clear();
                refused.clear();
            }
            EventKind::AgentText { text, .. } => {
                run_text.push_str(text);
                run_text.push('\n');
            }
            EventKind::ToolRefused { tool, target, .. } => refused.push(format!("{tool} {target}").trim().to_string()),
            EventKind::RunFinished { ok, summary, .. } => {
                let summary = summary.as_deref().map(str::trim).filter(|s| !s.is_empty());
                let said = if *ok { summary.unwrap_or(run_text.trim()) } else { Some(run_text.trim()).filter(|t| !t.is_empty()).or(summary).unwrap_or_default() };
                if !said.is_empty() {
                    reply = said.to_string();
                }
                last_failure = (!*ok).then(|| summary.unwrap_or_default().to_string());
            }
            EventKind::CriteriaReport { items, .. } => open = Some(items.iter().filter(|i| i.status != CriterionState::Done).cloned().collect()),
            _ => {}
        }
    }
    if !reply.is_empty() {
        done.push(format!("The last reply:\n{}", clip(&reply, REPLY_CHARS)));
    }
    if done.is_empty() {
        done.push("Nothing yet.".into());
    }
    out.push(format!("\n## Done so far\n{}", done.join("\n")));

    let mut left: Vec<String> = match &open {
        Some(items) => items.iter().map(|c| if c.note.is_empty() { format!("- {}", c.criterion) } else { format!("- {} ({})", c.criterion, c.note) }).collect(),
        None => f.criteria.iter().map(|c| format!("- {c}")).collect(),
    };
    left.extend(f.queued.iter().map(|q| format!("- Not sent yet: {}", clip(&q.text, MESSAGE_CHARS))));
    if left.is_empty() {
        left.push(if open.is_some() { "- Every done-when item was reported done. Check the work and finish what's missing.".into() } else { "- Finish the goal above.".into() });
    }
    out.push(format!("\n## Left to do\n{}", left.join("\n")));

    let mut questions: Vec<String> = f.questions.iter().filter(|q| q.answer.is_none()).map(|q| format!("- {}", q.question)).collect();
    if let Some(asked) = &f.asked {
        questions.push(format!("- The last agent asked: {}", clip(&asked.text, MESSAGE_CHARS)));
    }
    if !questions.is_empty() {
        out.push(format!("\n## Open questions\n{}", questions.join("\n")));
    }

    let mut errors: Vec<String> = Vec::new();
    if let Some(c) = f.checks.as_ref().filter(|c| c.ok == Some(false) && !c.running) {
        let tail: Vec<&str> = c.output.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = tail[tail.len().saturating_sub(ERROR_LINES)..].join("\n");
        errors.push(if tail.is_empty() { format!("- Checks failed: {}", c.command) } else { format!("- Checks failed: {}\n```\n{tail}\n```", c.command) });
    }
    if f.paused.is_some() {
        errors.push("- The last run stopped at its plan limit.".into());
    } else if let Some(failure) = last_failure.filter(|s| !s.is_empty()) {
        errors.push(format!("- The last run stopped: {}", clip(&failure, MESSAGE_CHARS)));
    }
    errors.extend(refused.iter().map(|r| format!("- Not allowed to run: {r}")));
    if !errors.is_empty() {
        out.push(format!("\n## Last errors\n{}", errors.join("\n")));
    }
    out.join("\n")
}

/// The spec's opening paragraph: what the feature is for.
fn goal(spec: &str, title: &str) -> String {
    let para: Vec<&str> = spec
        .lines()
        .map(str::trim)
        .skip_while(|l| l.is_empty() || l.starts_with('#') || *l == title.trim())
        .take_while(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if para.is_empty() { title.to_string() } else { clip(&para.join(" "), 600) }
}

fn clip(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::RunPurpose;
    use crate::ids::{FeatureId, RunId};

    fn events(kinds: Vec<EventKind>) -> Vec<Event> {
        let id = FeatureId::from_number(1);
        kinds.into_iter().enumerate().map(|(i, kind)| Event { seq: i as i64 + 1, feature_id: id.clone(), at_ms: 0, v: 1, kind }).collect()
    }

    fn run(agent: &str, seq: i64) -> EventKind {
        EventKind::RunStarted { run_id: RunId::new(&FeatureId::from_number(1), seq), agent: agent.into(), branch: "b".into(), worktree: "/w".into(), base: "x".into(), purpose: RunPurpose::Build }
    }

    fn label(id: &str) -> String {
        if id == "claude_code" { "Claude Code".into() } else { id.into() }
    }

    #[test]
    fn nothing_to_hand_off_when_the_same_agent_did_all_the_work() {
        let thread = events(vec![EventKind::MessageSent { text: "Build it".into() }, run("codex", 1)]);
        assert_eq!(summary(&thread, "codex", label), None);
        assert_eq!(summary(&[], "codex", label), None);
    }

    #[test]
    fn hands_over_what_was_asked_changed_and_left_open() {
        let rid = RunId::new(&FeatureId::from_number(1), 2);
        let thread = events(vec![
            EventKind::MessageSent { text: "Add a cancel reason dialog".into() },
            run("claude_code", 2),
            EventKind::AgentText { run_id: rid.clone(), text: "Added the dialog.".into() },
            EventKind::RunFinished { run_id: rid.clone(), ok: true, summary: None, duration_ms: 1, cost_usd: None, end: None },
            EventKind::FilesChanged { run_id: rid, files: vec![FileChange { path: "src/Dialog.tsx".into(), added: 40, removed: 2 }] },
            EventKind::CriteriaReport {
                purpose: RunPurpose::Build,
                items: vec![
                    CriterionStatus { id: String::new(), criterion: "Reason is required".into(), status: CriterionState::Done, note: String::new() },
                    CriterionStatus { id: String::new(), criterion: "Reasons are saved".into(), status: CriterionState::Todo, note: "no API yet".into() },
                ],
            },
            EventKind::ChecksFinished { command: "pnpm test".into(), ok: false, output: String::new(), duration_ms: 1 },
        ]);
        let text = summary(&thread, "codex", label).expect("a handoff");
        assert!(text.contains("taking over this thread from Claude Code"));
        assert!(text.contains("- Add a cancel reason dialog"));
        assert!(text.contains("- src/Dialog.tsx (+40 -2)"));
        assert!(text.contains("The last reply:\nAdded the dialog."));
        assert!(text.contains("- Reasons are saved (no API yet)"));
        assert!(!text.contains("Reason is required"));
        assert!(text.contains("- Checks failed: pnpm test"));
    }

    #[test]
    fn a_recap_tells_a_new_session_what_happened() {
        let rid = RunId::new(&FeatureId::from_number(1), 2);
        let thread = events(vec![
            EventKind::MessageSent { text: "Add coupons".into() },
            run("codex", 2),
            EventKind::RunFinished { run_id: rid, ok: true, summary: Some("Coupons added.".into()), duration_ms: 1, cost_usd: None, end: None },
        ]);
        let text = recap(&thread).expect("a recap");
        assert!(text.starts_with("This is a new session"));
        assert!(text.contains("- Add coupons"));
        assert!(text.contains("The last reply:\nCoupons added."));
        assert_eq!(recap(&[]), None);
    }

    #[test]
    fn a_recap_carries_the_conversation_from_before_the_thread() {
        use crate::session::{SessionTurn, TurnRole};
        let earlier = vec![
            SessionTurn::new(TurnRole::User, "Why is stock cached 60 s?".into()),
            SessionTurn::new(TurnRole::Tool, "shell rg cache".into()),
            SessionTurn::new(TurnRole::Agent, "Because of the CDN.".into()),
        ];
        let text = recap_with(&[], &earlier).expect("a recap");
        assert!(text.contains("- Me: Why is stock cached 60 s?"));
        assert!(text.contains("- You: Because of the CDN."));
        assert!(!text.contains("rg cache"));
        assert_eq!(recap_with(&[], &earlier[1..2]), None);
    }

    #[test]
    fn long_threads_keep_only_the_latest_messages() {
        let mut kinds: Vec<EventKind> = (0..12).map(|i| EventKind::MessageSent { text: format!("message {i} {}", "x".repeat(600)) }).collect();
        kinds.push(run("claude_code", 13));
        let text = summary(&events(kinds), "codex", label).expect("a handoff");
        assert!(text.contains("(4 earlier messages left out)"));
        assert!(!text.contains("message 3 "));
        assert!(text.contains("message 11 "));
        assert!(text.lines().all(|l| l.chars().count() < 450), "each message is clipped");
    }

    #[test]
    fn a_note_has_goal_spec_done_left_questions_and_errors() {
        use crate::feature::FeatureView;
        let fid = FeatureId::from_number(1);
        let rid = RunId::new(&fid, 3);
        let thread = events(vec![
            EventKind::FeatureCreated { title: "Coupons".into(), description: "Coupons\n\nLet shoppers apply one coupon code at checkout.\n\n## Done when\n- A valid code lowers the total\n- An expired code shows why".into() },
            EventKind::SpecApproved,
            EventKind::MessageSent { text: "Build it".into() },
            run("claude_code", 3),
            EventKind::AgentText { run_id: rid.clone(), text: "Added the coupon field.".into() },
            EventKind::ToolRefused { run_id: rid.clone(), tool: "Bash".into(), target: "npm i stripe".into(), rule: String::new() },
            EventKind::FilesChanged { run_id: rid.clone(), files: vec![FileChange { path: "src/Coupon.tsx".into(), added: 30, removed: 0 }] },
            EventKind::CriteriaReport {
                purpose: RunPurpose::Build,
                items: vec![
                    CriterionStatus { id: String::new(), criterion: "A valid code lowers the total".into(), status: CriterionState::Done, note: String::new() },
                    CriterionStatus { id: String::new(), criterion: "An expired code shows why".into(), status: CriterionState::Todo, note: "no API".into() },
                ],
            },
            EventKind::RunFinished { run_id: rid, ok: false, summary: Some("You've hit your usage limit".into()), duration_ms: 1, cost_usd: None, end: None },
            EventKind::ChecksFinished { command: "npm test".into(), ok: false, output: "ok 1\nnot ok 2 expired code\n".into(), duration_ms: 1 },
        ]);
        let feature = FeatureView::project(&fid, &thread).expect("projects");
        let input = NoteInput { feature: &feature, events: &thread, from: Some("Claude Code".into()), to: "Codex".into(), commits: vec![("abc1234".into(), "Add coupon field".into())], link: "threadline://open?feature=FEAT-1".into() };
        let text = note(&input);
        assert!(text.starts_with("# Handoff: FEAT-1 · Coupons"));
        assert!(text.contains("You (Codex) take over from Claude Code."));
        assert!(text.contains("## Goal\nLet shoppers apply one coupon code at checkout."));
        assert!(text.contains("`threadline feature show FEAT-1`"));
        assert!(text.contains("- abc1234 Add coupon field"));
        assert!(text.contains("- src/Coupon.tsx (+30 -0)"));
        assert!(text.contains("## Left to do\n- An expired code shows why (no API)"));
        assert!(!text.contains("## Left to do\n- A valid code"));
        assert!(text.contains("- Checks failed: npm test\n```\nok 1\nnot ok 2 expired code\n```"));
        assert!(text.contains("- The last run stopped: You've hit your usage limit"));
        assert!(text.contains("- Not allowed to run: Bash npm i stripe"));
        assert!(text.contains("## Open questions"));

        let fresh = NoteInput { from: Some("Codex".into()), to: "Codex".into(), commits: Vec::new(), ..input };
        assert!(note(&fresh).contains("A fresh Codex session takes over"));
    }

    #[test]
    fn a_note_for_untouched_work_says_so() {
        use crate::feature::FeatureView;
        let fid = FeatureId::from_number(1);
        let thread = events(vec![EventKind::FeatureCreated { title: "Dark mode".into(), description: "Dark mode".into() }]);
        let feature = FeatureView::project(&fid, &thread).expect("projects");
        let text = note(&NoteInput { feature: &feature, events: &thread, from: None, to: "Codex".into(), commits: Vec::new(), link: "l".into() });
        assert!(text.contains("## Goal\nDark mode"));
        assert!(text.contains("## Done so far\nNothing yet."));
        assert!(text.contains("## Left to do\n- Finish the goal above."));
        assert!(!text.contains("## Last errors") && !text.contains("## Open questions"));
    }
}
