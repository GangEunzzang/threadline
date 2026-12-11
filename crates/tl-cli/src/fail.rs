use serde_json::{json, Value};

/// An error with a stable `code` scripts and agents can branch on, and the next step to take.
#[derive(Debug, Clone, PartialEq)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
    pub fix: Option<String>,
}

pub const CODES: [(&str, &str); 8] = [
    ("usage", "The command or its options are wrong. Exit code 2."),
    ("not_a_repo", "No repository: not run inside one and no --repo given."),
    ("no_feature", "No feature named, or the one named doesn't exist."),
    ("service_unreachable", "The Threadline background service doesn't answer and couldn't be started."),
    ("rejected", "The app refused the action; the message says why."),
    ("blocked", "The action can't happen yet, e.g. shipping with nothing to ship."),
    ("needs_confirm", "A destructive action (ship, merge) was called without confirm: true."),
    ("failed", "Anything else that went wrong."),
];

impl Fail {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), fix: None }
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::new("usage", message).with_fix("Run threadline --help, or threadline help <command> --json.")
    }

    pub fn with_fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = Some(fix.into());
        self
    }

    /// What the background service said when it refused a request.
    pub fn rejected(message: String) -> Self {
        if message.starts_with("FEAT-") && (message.ends_with(" was not found") || message.contains("기능을 찾지 못했어요")) {
            return Self::new("no_feature", message).with_fix("List features with threadline status (or the all_work tool).");
        }
        Self::new("rejected", message)
    }

    pub fn unreachable(message: String) -> Self {
        Self::new("service_unreachable", message).with_fix("Open Threadline, or run threadline daemon status to start the background service.")
    }

    pub fn exit_code(&self) -> u8 {
        if self.code == "usage" { 2 } else { 1 }
    }

    pub fn json(&self) -> Value {
        json!({ "code": self.code, "message": self.message, "fix": self.fix })
    }

    pub fn text(&self) -> String {
        match &self.fix {
            Some(fix) => format!("{}\n{fix}", self.message),
            None => self.message.clone(),
        }
    }
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Self::new("failed", message)
    }
}

impl From<&str> for Fail {
    fn from(message: &str) -> Self {
        Self::new("failed", message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_carry_a_code_and_a_fix() {
        let f = Fail::usage("Unknown command: fly");
        assert_eq!(f.exit_code(), 2);
        assert_eq!(f.json()["code"], "usage");
        assert!(f.json()["fix"].as_str().is_some_and(|s| s.contains("--help")));
        assert_eq!(Fail::rejected("FEAT-9 was not found".into()).code, "no_feature");
        assert_eq!(Fail::rejected("The spec is already approved.".into()).code, "rejected");
        assert_eq!(Fail::from("boom").exit_code(), 1);
        assert!(CODES.iter().all(|(c, _)| !c.is_empty()));
    }
}
