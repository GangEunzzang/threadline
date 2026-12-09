use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrDraft {
    pub title: String,
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Pass,
    Fail,
    Pending,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrCheck {
    pub name: String,
    pub state: CheckState,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrComment {
    pub author: String,
    pub body: String,
    pub path: Option<String>,
    pub line: Option<u32>,
}

/// How GitHub lands a pull request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MergeStyle {
    Squash,
    Merge,
    Rebase,
}

impl MergeStyle {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Squash => "--squash",
            Self::Merge => "--merge",
            Self::Rebase => "--rebase",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrStatus {
    pub url: String,
    pub state: String,
    pub checks: Vec<PrCheck>,
    pub comments: Vec<PrComment>,
    #[serde(default)]
    pub draft: bool,
    /// The commit the checks ran on.
    #[serde(default)]
    pub head: String,
    #[serde(default)]
    pub base: String,
    /// GitHub's `mergeStateStatus`: CLEAN, BLOCKED, BEHIND, DIRTY, UNSTABLE, DRAFT or UNKNOWN.
    #[serde(default)]
    pub merge_state: String,
    /// Set while GitHub waits for the checks to pass before merging.
    #[serde(default)]
    pub auto_merge: Option<MergeStyle>,
    /// Ways the repository allows merging.
    #[serde(default)]
    pub methods: Vec<MergeStyle>,
    #[serde(default)]
    pub auto_merge_allowed: bool,
}

impl PrStatus {
    pub fn open(&self) -> bool {
        self.state.eq_ignore_ascii_case("OPEN")
    }

    pub fn merged(&self) -> bool {
        self.state.eq_ignore_ascii_case("MERGED")
    }

    pub fn closed(&self) -> bool {
        self.state.eq_ignore_ascii_case("CLOSED")
    }

    pub fn checks_pending(&self) -> bool {
        self.checks.iter().any(|c| c.state == CheckState::Pending)
    }

    /// Names of the failing checks once every check has finished; None while one is still running or none ran.
    pub fn settled_failures(&self) -> Option<Vec<String>> {
        if self.checks.is_empty() || self.checks_pending() {
            return None;
        }
        Some(self.checks.iter().filter(|c| c.state == CheckState::Fail).map(|c| c.name.clone()).collect())
    }

    /// Failing checks and every comment, as one message for the agent; None when there's nothing to act on.
    pub fn feedback(&self) -> Option<String> {
        let failing: Vec<&PrCheck> = self.checks.iter().filter(|c| c.state == CheckState::Fail).collect();
        if failing.is_empty() && self.comments.is_empty() {
            return None;
        }
        let mut out = format!("The pull request {} needs changes.\n", self.url);
        if !failing.is_empty() {
            out.push_str("\nFailing checks (look at their logs with `gh pr checks` or `gh run view --log-failed`):\n");
            for c in failing {
                out.push_str(&format!("- {}{}\n", c.name, c.url.as_ref().map(|u| format!(" ({u})")).unwrap_or_default()));
            }
        }
        if !self.comments.is_empty() {
            out.push_str("\nReview comments:\n");
            for c in &self.comments {
                let at = match (&c.path, c.line) {
                    (Some(p), Some(l)) => format!(" on {p}:{l}"),
                    (Some(p), None) => format!(" on {p}"),
                    _ => String::new(),
                };
                out.push_str(&format!("- {}{}: {}\n", c.author, at, c.body.trim().replace('\n', "\n  ")));
            }
        }
        out.push_str("\nFix what's needed, and tell me if you disagree with a comment instead of changing the code.");
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_lists_failures_and_comments() {
        let mut s = PrStatus { url: "u".into(), state: "OPEN".into(), checks: vec![PrCheck { name: "web".into(), state: CheckState::Pass, url: None }], ..PrStatus::default() };
        assert!(s.feedback().is_none());
        s.checks.push(PrCheck { name: "rust".into(), state: CheckState::Fail, url: Some("https://ci/1".into()) });
        s.comments.push(PrComment { author: "ana".into(), body: "Rename this".into(), path: Some("a.rs".into()), line: Some(3) });
        let text = s.feedback().expect("feedback");
        assert!(text.contains("- rust (https://ci/1)") && text.contains("- ana on a.rs:3: Rename this") && !text.contains("- web"));
    }

    #[test]
    fn failures_count_only_once_every_check_finished() {
        let check = |name: &str, state| PrCheck { name: name.into(), state, url: None };
        let mut s = PrStatus { state: "OPEN".into(), ..PrStatus::default() };
        assert_eq!(s.settled_failures(), None, "no checks ran");
        s.checks = vec![check("rust", CheckState::Fail), check("web", CheckState::Pending)];
        assert_eq!(s.settled_failures(), None);
        s.checks[1].state = CheckState::Pass;
        assert_eq!(s.settled_failures(), Some(vec!["rust".to_string()]));
        assert!(s.open() && !s.merged());
    }
}
