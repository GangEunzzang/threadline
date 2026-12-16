use crate::FeatureId;
use serde::{Deserialize, Serialize};

/// What an agent CLI running in one of Threadline's terminals is doing, as its hooks report it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TermAgentState {
    Working,
    /// It asked for permission or input and stops until someone answers.
    Waiting,
    Done,
    Error,
}

impl TermAgentState {
    /// Moments worth a notification: it finished, failed, or needs you.
    pub fn calls_you(self) -> bool {
        !matches!(self, TermAgentState::Working)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TermAgentStatus {
    pub pane: String,
    pub repo: String,
    pub feature: FeatureId,
    pub agent: String,
    pub state: TermAgentState,
    /// The last prompt sent to it, shortened.
    #[cfg_attr(feature = "ts", ts(optional))]
    pub title: Option<String>,
    /// What it's waiting on or why it stopped, in its own words.
    #[cfg_attr(feature = "ts", ts(optional))]
    pub detail: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

/// One hook call from an agent CLI, cut down to what Threadline reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HookCall {
    pub event: String,
    pub prompt: Option<String>,
    pub message: Option<String>,
    /// Claude Code's `notification_type`.
    pub kind: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HookOutcome {
    Set { state: TermAgentState, title: Option<String>, detail: Option<String> },
    /// The agent left the terminal.
    Clear,
    Ignore,
}

const TITLE_CHARS: usize = 120;

fn short(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return None;
    }
    if line.chars().count() <= TITLE_CHARS {
        return Some(line);
    }
    let cut: String = line.chars().take(TITLE_CHARS - 1).collect();
    Some(format!("{}…", cut.trim_end()))
}

/// Claude Code and Codex name their hook events the same way; both are read here.
pub fn hook_outcome(call: &HookCall) -> HookOutcome {
    use TermAgentState::*;
    let set = |state, title: Option<String>, detail: Option<String>| HookOutcome::Set { state, title, detail };
    match call.event.as_str() {
        "UserPromptSubmit" => set(Working, call.prompt.as_deref().and_then(short), None),
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "SubagentStart" => set(Working, None, None),
        "PermissionRequest" => set(Waiting, None, call.message.as_deref().and_then(short)),
        "Notification" => match call.kind.as_deref() {
            Some("idle_prompt") | Some("auth_success") => HookOutcome::Ignore,
            _ => set(Waiting, None, call.message.as_deref().and_then(short)),
        },
        "Stop" => set(Done, None, None),
        "StopFailure" => set(Error, None, call.message.as_deref().and_then(short)),
        "SessionEnd" => HookOutcome::Clear,
        _ => HookOutcome::Ignore,
    }
}

impl TermAgentStatus {
    /// Applies a hook; the title stays from the last prompt until a new one comes.
    pub fn apply(&mut self, outcome: &HookOutcome, at_ms: i64) -> bool {
        let HookOutcome::Set { state, title, detail } = outcome else { return false };
        let changed = self.state != *state || title.is_some() && *title != self.title || *detail != self.detail;
        self.state = *state;
        if title.is_some() {
            self.title = title.clone();
        }
        self.detail = detail.clone();
        self.at_ms = at_ms;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(event: &str) -> HookCall {
        HookCall { event: event.into(), ..Default::default() }
    }

    #[test]
    fn hook_events_become_states() {
        let prompt = HookCall { prompt: Some("  fix the\n login bug ".into()), ..call("UserPromptSubmit") };
        assert_eq!(hook_outcome(&prompt), HookOutcome::Set { state: TermAgentState::Working, title: Some("fix the login bug".into()), detail: None });
        let ask = HookCall { message: Some("Claude needs your permission to use Bash".into()), kind: Some("permission_prompt".into()), ..call("Notification") };
        assert!(matches!(hook_outcome(&ask), HookOutcome::Set { state: TermAgentState::Waiting, detail: Some(_), .. }));
        let idle = HookCall { kind: Some("idle_prompt".into()), ..call("Notification") };
        assert_eq!(hook_outcome(&idle), HookOutcome::Ignore);
        assert!(matches!(hook_outcome(&call("PermissionRequest")), HookOutcome::Set { state: TermAgentState::Waiting, .. }));
        assert!(matches!(hook_outcome(&call("Stop")), HookOutcome::Set { state: TermAgentState::Done, .. }));
        assert!(matches!(hook_outcome(&call("StopFailure")), HookOutcome::Set { state: TermAgentState::Error, .. }));
        assert_eq!(hook_outcome(&call("SessionEnd")), HookOutcome::Clear);
        assert_eq!(hook_outcome(&call("Whatever")), HookOutcome::Ignore);
    }

    #[test]
    fn long_prompts_are_shortened_and_the_title_is_kept() {
        let long = "word ".repeat(100);
        let HookOutcome::Set { title: Some(title), .. } = hook_outcome(&HookCall { prompt: Some(long), ..call("UserPromptSubmit") }) else { panic!("title") };
        assert_eq!(title.chars().count(), TITLE_CHARS);
        let mut s = TermAgentStatus { pane: "p".into(), repo: "/r".into(), feature: FeatureId::from_number(1), agent: "claude_code".into(), state: TermAgentState::Working, title: Some("go".into()), detail: None, at_ms: 1 };
        assert!(s.apply(&hook_outcome(&call("Stop")), 2));
        assert_eq!((s.state, s.title.as_deref(), s.at_ms), (TermAgentState::Done, Some("go"), 2));
        assert!(!s.apply(&hook_outcome(&call("Stop")), 3));
    }
}
