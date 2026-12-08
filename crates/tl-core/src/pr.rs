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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrStatus {
    pub url: String,
    pub state: String,
    pub checks: Vec<PrCheck>,
    pub comments: Vec<PrComment>,
}

impl PrStatus {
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
        let mut s = PrStatus { url: "u".into(), state: "OPEN".into(), checks: vec![PrCheck { name: "web".into(), state: CheckState::Pass, url: None }], comments: vec![] };
        assert!(s.feedback().is_none());
        s.checks.push(PrCheck { name: "rust".into(), state: CheckState::Fail, url: Some("https://ci/1".into()) });
        s.comments.push(PrComment { author: "ana".into(), body: "Rename this".into(), path: Some("a.rs".into()), line: Some(3) });
        let text = s.feedback().expect("feedback");
        assert!(text.contains("- rust (https://ci/1)") && text.contains("- ana on a.rs:3: Rename this") && !text.contains("- web"));
    }
}
