use crate::event::{Event, EventKind, FileChange};
use crate::spec::{CriterionState, CriterionStatus};

const MESSAGES: usize = 8;
const MESSAGE_CHARS: usize = 400;
const REPLY_CHARS: usize = 1200;

/// A compact account of the thread for an agent that takes over from another one.
/// `None` when no other agent has worked on the thread yet.
pub fn summary(events: &[Event], next_agent: &str, label: impl Fn(&str) -> String) -> Option<String> {
    let mut agents: Vec<String> = Vec::new();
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
            EventKind::RunStarted { agent, .. } => {
                if !agents.contains(agent) {
                    agents.push(agent.clone());
                }
                run_text.clear();
            }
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
    let others: Vec<String> = agents.iter().filter(|a| a.as_str() != next_agent).map(|a| label(a)).collect();
    if others.is_empty() {
        return None;
    }
    let mut out = vec![format!(
        "You are taking over this thread from {}. You don't have their session, so here is what happened so far, taken from the thread. Read the files in this folder for the current state; don't redo finished work.",
        others.join(" and ")
    )];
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
