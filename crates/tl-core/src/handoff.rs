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
            EventKind::RunFinished { run_id: rid.clone(), ok: true, summary: None, duration_ms: 1, cost_usd: None },
            EventKind::FilesChanged { run_id: rid, files: vec![FileChange { path: "src/Dialog.tsx".into(), added: 40, removed: 2 }] },
            EventKind::CriteriaReport {
                purpose: RunPurpose::Build,
                items: vec![
                    CriterionStatus { criterion: "Reason is required".into(), status: CriterionState::Done, note: String::new() },
                    CriterionStatus { criterion: "Reasons are saved".into(), status: CriterionState::Todo, note: "no API yet".into() },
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
            EventKind::RunFinished { run_id: rid, ok: true, summary: Some("Coupons added.".into()), duration_ms: 1, cost_usd: None },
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
            SessionTurn { role: TurnRole::User, text: "Why is stock cached 60 s?".into() },
            SessionTurn { role: TurnRole::Tool, text: "shell rg cache".into() },
            SessionTurn { role: TurnRole::Agent, text: "Because of the CDN.".into() },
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
}
