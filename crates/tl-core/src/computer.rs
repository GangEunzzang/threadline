use crate::event::{Event, EventKind};
use serde::{Deserialize, Serialize};

/// The map screen name computer-use evidence is kept under, one run per agent run.
pub const EVIDENCE_SCREEN: &str = "computer-use";

/// One thing done to a desktop app through the accessibility interface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum ComputerAction {
    /// Starts the app, or brings it forward.
    Open,
    Windows,
    /// The window's accessibility tree, as indented text.
    Tree,
    /// Clicks an element found by its name, role or path in the tree, or a point `x,y` in the window.
    Click { target: String },
    /// Types into the focused element, or sets the value of `target`.
    Type { text: String, target: Option<String> },
    /// A key or combination such as `return` or `cmd+s`.
    Key { keys: String },
    Shot,
    /// Quits the app without saving.
    Quit,
}

impl ComputerAction {
    /// What happened, in a few words, for a step that wasn't named.
    pub fn describe(&self, app: &str) -> String {
        match self {
            ComputerAction::Open => crate::t!("Opened {app}", "{app} 열기"),
            ComputerAction::Windows => crate::t!("Listed the windows", "창 목록 보기"),
            ComputerAction::Tree => crate::t!("Read the window", "창 내용 읽기"),
            ComputerAction::Click { target } => crate::t!("Clicked {target}", "{target} 클릭"),
            ComputerAction::Type { text, .. } => {
                let shown: String = text.chars().take(40).collect();
                crate::t!("Typed {shown}", "{shown} 입력")
            }
            ComputerAction::Key { keys } => crate::t!("Pressed {keys}", "{keys} 누르기"),
            ComputerAction::Shot => crate::t!("Took a screenshot", "스크린샷"),
            ComputerAction::Quit => crate::t!("Quit {app} without saving", "{app} 저장 없이 종료"),
        }
    }

    pub fn verb(&self) -> &'static str {
        match self {
            ComputerAction::Open => "open",
            ComputerAction::Windows => "windows",
            ComputerAction::Tree => "tree",
            ComputerAction::Click { .. } => "click",
            ComputerAction::Type { .. } => "type",
            ComputerAction::Key { .. } => "key",
            ComputerAction::Shot => "shot",
            ComputerAction::Quit => "quit",
        }
    }
}

/// What an action did, with the window's screenshot when one could be taken.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ComputerOutcome {
    pub ok: bool,
    /// The answer to show the agent (a list, a tree), or what went wrong.
    pub output: String,
    /// The PNG file written, when there was a window to capture.
    pub shot: Option<String>,
    /// Why there is no screenshot, e.g. the Mac is locked.
    pub no_shot: Option<String>,
}

/// Whether the agent may drive an app, as the daemon answers the computer-use tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ComputerGate {
    Allowed { dir: String, run: String },
    Waiting,
    Denied,
}

/// The person's answer to an agent asking to use an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ComputerAnswer {
    Once,
    Always,
    Deny,
}

/// Apps the feature's agent asked for, and the answers, from its thread.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ComputerAccess {
    /// The app waiting on the person, if any.
    pub asking: Option<String>,
    /// Apps allowed for this feature.
    pub allowed: Vec<String>,
    /// Apps refused for this feature; asking again needs a new request.
    pub denied: Vec<String>,
}

impl ComputerAccess {
    pub fn project(events: &[Event]) -> Self {
        let mut access = ComputerAccess::default();
        for e in events {
            match &e.kind {
                EventKind::ComputerAsked { app } => {
                    access.denied.retain(|a| !same_app(a, app));
                    access.asking = Some(app.clone());
                }
                EventKind::ComputerAnswered { app, answer } => {
                    if access.asking.as_deref().is_some_and(|a| same_app(a, app)) {
                        access.asking = None;
                    }
                    match answer {
                        ComputerAnswer::Deny => access.denied.push(app.clone()),
                        _ if !access.allowed.iter().any(|a| same_app(a, app)) => access.allowed.push(app.clone()),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        access
    }

    pub fn allows(&self, app: &str, always: &[String]) -> bool {
        self.allowed.iter().chain(always).any(|a| same_app(a, app))
    }

    pub fn denies(&self, app: &str) -> bool {
        self.denied.iter().any(|a| same_app(a, app))
    }
}

pub fn same_app(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::FeatureId;

    fn ev(seq: i64, kind: EventKind) -> Event {
        Event { seq, feature_id: FeatureId::from_number(1), at_ms: seq, v: 1, kind }
    }

    #[test]
    fn an_app_waits_until_the_person_answers() {
        let asked = vec![ev(1, EventKind::ComputerAsked { app: "TextEdit".into() })];
        let access = ComputerAccess::project(&asked);
        assert_eq!(access.asking.as_deref(), Some("TextEdit"));
        assert!(!access.allows("TextEdit", &[]));

        let mut answered = asked.clone();
        answered.push(ev(2, EventKind::ComputerAnswered { app: "TextEdit".into(), answer: ComputerAnswer::Once }));
        let access = ComputerAccess::project(&answered);
        assert_eq!(access.asking, None);
        assert!(access.allows("textedit", &[]));
    }

    #[test]
    fn a_refusal_holds_until_the_agent_asks_again() {
        let mut events = vec![ev(1, EventKind::ComputerAsked { app: "Mail".into() }), ev(2, EventKind::ComputerAnswered { app: "Mail".into(), answer: ComputerAnswer::Deny })];
        assert!(ComputerAccess::project(&events).denies("Mail"));
        events.push(ev(3, EventKind::ComputerAsked { app: "Mail".into() }));
        let access = ComputerAccess::project(&events);
        assert!(!access.denies("Mail"));
        assert_eq!(access.asking.as_deref(), Some("Mail"));
    }

    #[test]
    fn apps_allowed_always_need_no_question() {
        assert!(ComputerAccess::default().allows("Notes", &["notes".into()]));
    }
}
