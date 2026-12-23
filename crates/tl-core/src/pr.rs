use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrDraft {
    pub title: String,
    pub body: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Pass,
    Fail,
    #[default]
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
    #[serde(default)]
    pub host: GitHost,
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
            if self.host == GitHost::Github {
                out.push_str("\nFailing checks (look at their logs with `gh pr checks` or `gh run view --log-failed`):\n");
            } else {
                out.push_str("\nFailing checks (their logs are at the links):\n");
            }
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

/// Where a repository's pull requests live.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum GitHost {
    #[default]
    Github,
    Gitlab,
    Bitbucket,
    Azure,
    Gitea,
}

impl GitHost {
    pub const ALL: [GitHost; 5] = [Self::Github, Self::Gitlab, Self::Bitbucket, Self::Azure, Self::Gitea];

    pub fn label(self) -> &'static str {
        match self {
            Self::Github => "GitHub",
            Self::Gitlab => "GitLab",
            Self::Bitbucket => "Bitbucket",
            Self::Azure => "Azure DevOps",
            Self::Gitea => "Gitea",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Gitlab => "gitlab",
            Self::Bitbucket => "bitbucket",
            Self::Azure => "azure",
            Self::Gitea => "gitea",
        }
    }
}

/// A reaction on a comment. Hosts that take fewer list only theirs in `PrThreads::reactions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Reaction {
    ThumbsUp,
    ThumbsDown,
    Heart,
    Hooray,
    Rocket,
    Eyes,
}

impl Reaction {
    pub const ALL: [Reaction; 6] = [Self::ThumbsUp, Self::ThumbsDown, Self::Heart, Self::Hooray, Self::Rocket, Self::Eyes];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReactionCount {
    pub reaction: Reaction,
    pub count: u32,
    /// You reacted this way.
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ThreadComment {
    pub id: String,
    pub author: String,
    pub body: String,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub at_ms: Option<i64>,
    pub reactions: Vec<ReactionCount>,
}

/// A review conversation: comments on one line, or the pull request's general conversation when `path` is None.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewThread {
    pub id: String,
    pub path: Option<String>,
    pub line: Option<u32>,
    pub resolved: bool,
    /// The host lets this thread be resolved.
    pub resolvable: bool,
    pub comments: Vec<ThreadComment>,
}

impl ReviewThread {
    /// The thread as one message for the agent.
    pub fn prompt(&self, url: &str) -> String {
        let at = match (&self.path, self.line) {
            (Some(p), Some(l)) => format!(" on {p}:{l}"),
            (Some(p), None) => format!(" on {p}"),
            _ => String::new(),
        };
        let mut out = format!("{}{at} on {url}:\n", crate::system_text::REVIEW_REPLY_OPENER);
        for c in &self.comments {
            out.push_str(&format!("\n{}: {}\n", c.author, c.body.trim()));
        }
        out.push_str("\nChange the code if it's needed, or tell me why not.");
        out
    }
}

/// The review conversations of a pull request and what its host lets you do with them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrThreads {
    pub host: GitHost,
    pub threads: Vec<ReviewThread>,
    /// Reactions the host takes; empty when it has none.
    pub reactions: Vec<Reaction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StackState {
    NotShipped,
    Open,
    Merged,
    Closed,
}

/// One feature in a stack, read from its thread without asking the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StackEntry {
    pub id: crate::ids::FeatureId,
    pub title: String,
    /// The feature it builds on, or the branch at the bottom of the stack.
    pub on: String,
    pub url: Option<String>,
    pub state: StackState,
    pub current: bool,
    /// From the host's last answer for an open pull request.
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub auto_merge: bool,
    /// Every check rolled into one: failing if any fails, running if any runs; None when none ran.
    #[serde(default)]
    pub checks: Option<CheckState>,
}

impl PrStatus {
    /// All checks as one state for a summary.
    pub fn checks_summary(&self) -> Option<CheckState> {
        if self.checks.is_empty() {
            None
        } else if self.checks.iter().any(|c| c.state == CheckState::Fail) {
            Some(CheckState::Fail)
        } else if self.checks_pending() {
            Some(CheckState::Pending)
        } else {
            Some(CheckState::Pass)
        }
    }
}

/// A field a host asks for when connecting it in Settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HostField {
    pub key: String,
    pub secret: bool,
    pub placeholder: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HostStatus {
    pub host: GitHost,
    pub connected: bool,
    /// Where it's connected, or what's missing.
    pub detail: String,
    /// The repository's origin points at this host.
    pub current: bool,
    /// What connecting asks for; empty when the host's own CLI sign-in is used.
    pub fields: Vec<HostField>,
    /// Tried end to end against a real server.
    pub verified: bool,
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
