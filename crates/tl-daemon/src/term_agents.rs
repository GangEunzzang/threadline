use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tl_core::term_agent::{hook_outcome, HookCall, HookOutcome, TermAgentState, TermAgentStatus};
use tl_core::{t, FeatureId};

/// What agent CLIs in Threadline's own terminals are doing, as their hooks report it.
#[derive(Default)]
pub struct TermAgents {
    owners: Mutex<HashMap<String, (String, FeatureId)>>,
    states: Mutex<HashMap<String, TermAgentStatus>>,
}

/// A change worth telling the windows about.
#[derive(Debug, PartialEq)]
pub struct Change {
    pub pane: String,
    pub status: Option<TermAgentStatus>,
    /// It just finished, failed or started waiting on you.
    pub calls_you: bool,
}

impl TermAgents {
    /// Remembers which feature a pane belongs to, so its hooks can be placed.
    pub fn own(&self, pane: &str, repo: &str, feature: &FeatureId) {
        if let Ok(mut o) = self.owners.lock() {
            o.insert(pane.to_string(), (repo.to_string(), feature.clone()));
        }
    }

    pub fn report(&self, pane: &str, agent: &str, call: &HookCall, now_ms: i64) -> Result<Option<Change>, String> {
        let owner = self.owners.lock().ok().and_then(|o| o.get(pane).cloned());
        let Some((repo, feature)) = owner else { return Err(t!("{pane} isn't one of Threadline's terminals.", "{pane}은(는) Threadline 터미널이 아니에요.", pane = pane)) };
        let outcome = hook_outcome(call);
        let mut states = self.states.lock().map_err(|_| "lock")?;
        match outcome {
            HookOutcome::Ignore => Ok(None),
            HookOutcome::Clear => Ok(states.remove(pane).map(|_| Change { pane: pane.to_string(), status: None, calls_you: false })),
            // Claude Code says it again seconds after it asked, in fewer words.
            HookOutcome::Set { state: TermAgentState::Waiting, .. } if call.event == "Notification" && call.kind.as_deref() == Some("permission_prompt") && states.get(pane).is_some_and(|s| s.state == TermAgentState::Waiting) => Ok(None),
            HookOutcome::Set { state, .. } => {
                let fresh = || TermAgentStatus { pane: pane.to_string(), repo: repo.clone(), feature: feature.clone(), agent: agent.to_string(), state, title: None, detail: None, at_ms: now_ms };
                let status = states.entry(pane.to_string()).or_insert_with(fresh);
                let before = status.state;
                let new_agent = status.agent != agent;
                status.agent = agent.to_string();
                let changed = status.apply(&outcome, now_ms) || new_agent || before != state;
                let calls_you = state.calls_you() && (before != state || state == TermAgentState::Waiting && changed);
                Ok(changed.then(|| Change { pane: pane.to_string(), status: Some(status.clone()), calls_you }))
            }
        }
    }

    /// Statuses of panes whose program still runs.
    pub fn list(&self, running: &HashSet<String>) -> Vec<TermAgentStatus> {
        let Ok(mut states) = self.states.lock() else { return Vec::new() };
        states.retain(|pane, _| running.contains(pane));
        let mut all: Vec<TermAgentStatus> = states.values().cloned().collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.at_ms));
        all
    }
}

pub fn notice(s: &TermAgentStatus, agent_name: &str) -> (String, String) {
    let title = format!("{} · {agent_name}", s.feature);
    let body = match s.state {
        TermAgentState::Done => t!("Finished in the terminal.", "터미널에서 작업을 마쳤어요."),
        TermAgentState::Waiting => s.detail.clone().unwrap_or_else(|| t!("It's waiting for you in the terminal.", "터미널에서 나를 기다려요.")),
        TermAgentState::Error => t!("Stopped with an error in the terminal.", "터미널에서 오류로 멈췄어요."),
        TermAgentState::Working => String::new(),
    };
    (title, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(event: &str) -> HookCall {
        HookCall { event: event.into(), ..Default::default() }
    }

    #[test]
    fn a_simulated_hook_event_updates_the_terminal_state() {
        let agents = TermAgents::default();
        assert!(agents.report("p1", "claude_code", &call("Stop"), 1).is_err(), "panes Threadline didn't open are refused");
        agents.own("p1", "/repo", &FeatureId::from_number(3));
        let prompt = HookCall { prompt: Some("add dark mode".into()), ..call("UserPromptSubmit") };
        let started = agents.report("p1", "claude_code", &prompt, 10).expect("reported").expect("a change");
        let s = started.status.expect("status");
        assert_eq!((s.state, s.title.as_deref(), s.feature.as_str(), s.repo.as_str()), (TermAgentState::Working, Some("add dark mode"), "FEAT-3", "/repo"));
        assert!(!started.calls_you);
        assert_eq!(agents.report("p1", "claude_code", &call("PostToolUse"), 11).expect("reported"), None, "still working: nothing to tell");
        let ask = HookCall { message: Some("Claude needs your permission to use Bash".into()), kind: Some("permission_prompt".into()), ..call("Notification") };
        let waiting = agents.report("p1", "claude_code", &ask, 12).expect("reported").expect("a change");
        assert!(waiting.calls_you);
        assert_eq!(waiting.status.as_ref().map(|s| s.state), Some(TermAgentState::Waiting));
        let done = agents.report("p1", "claude_code", &call("Stop"), 13).expect("reported").expect("a change");
        assert!(done.calls_you);
        let s = done.status.expect("status");
        assert_eq!((s.state, s.title.as_deref()), (TermAgentState::Done, Some("add dark mode")));
        let running: HashSet<String> = ["p1".to_string()].into();
        assert_eq!(agents.list(&running).len(), 1);
        let ended = agents.report("p1", "claude_code", &call("SessionEnd"), 14).expect("reported").expect("a change");
        assert_eq!(ended.status, None);
        assert!(agents.list(&running).is_empty());
    }

    #[test]
    fn asking_for_permission_calls_you_once_and_at_once() {
        let agents = TermAgents::default();
        agents.own("p1", "/repo", &FeatureId::from_number(3));
        agents.report("p1", "claude_code", &call("UserPromptSubmit"), 1).expect("reported");
        let asked = HookCall { message: Some("Tag the commit".into()), ..call("PermissionRequest") };
        let waiting = agents.report("p1", "claude_code", &asked, 2).expect("reported").expect("a change");
        assert!(waiting.calls_you, "the moment it asks, not when the notification follows");
        let late = HookCall { message: Some("Claude needs your permission".into()), kind: Some("permission_prompt".into()), ..call("Notification") };
        assert_eq!(agents.report("p1", "claude_code", &late, 8).expect("reported"), None, "the notification that follows isn't a second call");
        let s = agents.list(&["p1".to_string()].into()).remove(0);
        assert_eq!((s.state, s.detail.as_deref(), s.at_ms), (TermAgentState::Waiting, Some("Tag the commit"), 2));
        agents.report("p1", "claude_code", &call("PostToolUse"), 9).expect("reported").expect("working again");
        assert!(agents.report("p1", "claude_code", &late, 10).expect("reported").expect("a change").calls_you, "hooks from before still call on the notification alone");
    }

    #[test]
    fn closed_panes_drop_out_of_the_list() {
        let agents = TermAgents::default();
        agents.own("p2", "/repo", &FeatureId::from_number(1));
        agents.report("p2", "codex", &call("UserPromptSubmit"), 1).expect("reported");
        assert!(agents.list(&HashSet::new()).is_empty());
        assert!(agents.list(&["p2".to_string()].into()).is_empty(), "a closed pane is forgotten for good");
    }

    #[test]
    fn notices_say_what_happened() {
        let mut s = TermAgentStatus { pane: "p".into(), repo: "/r".into(), feature: FeatureId::from_number(2), agent: "codex".into(), state: TermAgentState::Done, title: None, detail: None, at_ms: 0 };
        assert_eq!(notice(&s, "Codex").0, "FEAT-2 · Codex");
        s.state = TermAgentState::Waiting;
        s.detail = Some("Allow `rm -rf build`?".into());
        assert_eq!(notice(&s, "Codex").1, "Allow `rm -rf build`?");
    }
}
