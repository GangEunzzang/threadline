//! Remote CI of your open pull requests: what state each is in, what failed and where, and what to tell the agent.
use crate::pr::{CheckState, MergeStyle};
use crate::FeatureId;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

const EXCERPT_LINES: usize = 100;
const LINE_CHARS: usize = 400;
const TESTS_SHOWN: usize = 20;
/// Failing jobs whose logs are read for one pull request.
pub const LOGS_READ: usize = 3;

const WHILE_RUNNING_MS: i64 = 30_000;
const WHILE_OPEN_MS: i64 = 120_000;
const WHILE_NONE_MS: i64 = 5 * 60_000;
const WHILE_UNSUPPORTED_MS: i64 = 30 * 60_000;
const MAX_BACKOFF_MS: i64 = 15 * 60_000;

/// Where a pull request's checks stand, most pressing last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CiState {
    /// No check ran on its latest commit and the host doesn't call it mergeable yet.
    #[default]
    None,
    Running,
    Failed,
    /// Every check passed, but something else holds the merge: a review, a conflict, a draft.
    Passed,
    /// Checks passed and reviews are satisfied: the host would merge it now.
    Ready,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReviewState {
    /// Nobody reviewed it and nothing says a review is needed.
    #[default]
    None,
    /// The branch needs an approval it doesn't have yet.
    Required,
    Approved,
    ChangesRequested,
}

/// One check on a pull request's latest commit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CiCheck {
    pub name: String,
    pub state: CheckState,
    pub url: Option<String>,
    /// The GitHub Actions job behind it, whose log can be read.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub job: Option<u64>,
    /// What the check itself says about its result, for checks with no log to read.
    pub summary: Option<String>,
}

/// One open pull request of yours as the host has it now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrWatch {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub number: u64,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub base: String,
    /// The commit the checks ran on.
    pub head: String,
    pub draft: bool,
    pub state: CiState,
    pub checks: Vec<CiCheck>,
    pub review: ReviewState,
    /// The host's own word for whether it can merge: clean, blocked, behind, dirty, unstable, draft or unknown.
    pub merge_state: String,
    /// The host already waits to merge it by itself.
    pub host_auto_merge: bool,
    /// The Threadline feature this pull request belongs to.
    pub feature: Option<FeatureId>,
    /// Why Threadline couldn't merge it by itself, when it tried.
    pub merge_error: Option<String>,
}

impl PrWatch {
    pub fn failing(&self) -> Vec<&CiCheck> {
        self.checks.iter().filter(|c| c.state == CheckState::Fail).collect()
    }

    pub fn failing_names(&self) -> Vec<String> {
        self.failing().into_iter().map(|c| c.name.clone()).collect()
    }

    /// Checks that finished, and how many there are, skipped ones left out.
    pub fn progress(&self) -> (u32, u32) {
        let counted = self.checks.iter().filter(|c| c.state != CheckState::Skipped);
        (counted.clone().filter(|c| c.state != CheckState::Pending).count() as u32, counted.count() as u32)
    }

    /// Works out `state` from the checks, the review and the host's merge state.
    pub fn settle(mut self) -> Self {
        let any = |s: CheckState| self.checks.iter().any(|c| c.state == s);
        let mergeable = matches!(self.merge_state.as_str(), "clean" | "has_hooks");
        let held = matches!(self.review, ReviewState::Required | ReviewState::ChangesRequested);
        let ran = self.checks.iter().any(|c| c.state != CheckState::Skipped);
        self.state = if any(CheckState::Fail) {
            CiState::Failed
        } else if any(CheckState::Pending) {
            CiState::Running
        } else if mergeable && !self.draft && !held {
            CiState::Ready
        } else if ran {
            CiState::Passed
        } else {
            CiState::None
        };
        self
    }
}

/// Why the checks can't be read right now. The first two can be fixed from the app; the rest are waited out quietly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CiProblem {
    /// The GitHub CLI isn't installed.
    NoCli,
    /// The GitHub CLI isn't signed in.
    SignedOut,
    /// The repository pushes to a host whose checks Threadline doesn't read; `host` is its name.
    OtherHost { host: String },
    NoRemote,
    RateLimited {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        until_ms: i64,
    },
    Failed { message: String },
}

impl CiProblem {
    /// The person can fix it from a card.
    pub fn fixable(&self) -> bool {
        matches!(self, Self::NoCli | Self::SignedOut)
    }
}

/// What a repository does with its pull requests' checks. Kept in the app data, per Mac.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct CiSettings {
    pub watch: bool,
    /// Merge a pull request of yours once its checks pass and reviews are satisfied.
    pub auto_merge: bool,
    /// The person was asked about merging automatically and answered.
    pub auto_merge_asked: bool,
    /// The way to merge; the repository's first allowed way when unset or no longer allowed.
    pub merge_method: Option<MergeStyle>,
}

impl Default for CiSettings {
    fn default() -> Self {
        Self { watch: true, auto_merge: false, auto_merge_asked: false, merge_method: None }
    }
}

const METHOD_ORDER: [MergeStyle; 3] = [MergeStyle::Squash, MergeStyle::Merge, MergeStyle::Rebase];

impl CiSettings {
    /// The merge method to use, out of the ones the repository allows.
    pub fn method(&self, allowed: &[MergeStyle]) -> Option<MergeStyle> {
        self.merge_method.filter(|m| allowed.contains(m)).or_else(|| METHOD_ORDER.into_iter().find(|m| allowed.contains(m)))
    }
}

/// The checks of a repository's open pull requests as the app shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CiView {
    pub settings: CiSettings,
    pub prs: Vec<PrWatch>,
    pub problem: Option<CiProblem>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub checked_ms: Option<i64>,
    /// Ways the repository allows merging; empty until the host was asked.
    pub methods: Vec<MergeStyle>,
    /// The method auto-merge would use now.
    pub method: Option<MergeStyle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CiNoticeKind {
    Failed,
    Ready,
    /// Threadline merged it because the repository is set to.
    Merged,
}

/// Something about a pull request's checks worth a notification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CiNotice {
    pub kind: CiNoticeKind,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub number: u64,
    pub title: String,
    pub url: String,
    pub failing: Vec<String>,
    pub review: ReviewState,
    pub feature: Option<FeatureId>,
}

impl CiNotice {
    fn of(kind: CiNoticeKind, pr: &PrWatch) -> Self {
        Self { kind, number: pr.number, title: pr.title.clone(), url: pr.url.clone(), failing: pr.failing_names(), review: pr.review, feature: pr.feature.clone() }
    }

    /// One line saying what happened, for a notification's body.
    pub fn text(&self) -> String {
        match self.kind {
            CiNoticeKind::Failed if self.failing.is_empty() => crate::t!("Checks failed on #{}.", "#{} 점검 실패", self.number),
            CiNoticeKind::Failed => crate::t!("Checks failed on #{}: {}.", "#{} 점검 실패: {}", self.number, self.failing.join(", ")),
            CiNoticeKind::Ready if self.review == ReviewState::Approved => crate::t!("#{} is approved and its checks passed. Ready to merge.", "#{} 승인·점검 통과. 병합할 수 있어요.", self.number),
            CiNoticeKind::Ready => crate::t!("Checks passed on #{}. Ready to merge.", "#{} 점검 통과. 병합할 수 있어요.", self.number),
            CiNoticeKind::Merged => crate::t!("Checks passed on #{}, so it was merged.", "#{} 점검을 통과해 병합했어요.", self.number),
        }
    }
}

/// What each pull request was last told about, so a state is told once per commit.
pub type Told = BTreeMap<u64, (String, CiState)>;

/// What the watcher keeps between looks, and across restarts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CiSnapshot {
    pub prs: Vec<PrWatch>,
    pub checked_ms: Option<i64>,
    pub told: Told,
    /// Pull requests Threadline tried to merge by itself, with the commit it tried at.
    pub merge_tried: BTreeMap<u64, String>,
    pub methods: Vec<MergeStyle>,
}

/// Notices for what changed since the last look, and the record of what was told. The first look at a repository tells nothing.
/// A failure on a Threadline feature's pull request is left to the feature's own thread.
pub fn notices(before: &CiSnapshot, now: &[PrWatch]) -> (Vec<CiNotice>, Told) {
    let first = before.checked_ms.is_none();
    let mut told = Told::new();
    let mut out = Vec::new();
    for pr in now {
        let last = before.told.get(&pr.number);
        let fresh = last.is_none_or(|(head, state)| *head != pr.head || *state != pr.state);
        told.insert(pr.number, (pr.head.clone(), pr.state));
        if first || !fresh {
            continue;
        }
        match pr.state {
            CiState::Failed if pr.feature.is_none() => out.push(CiNotice::of(CiNoticeKind::Failed, pr)),
            CiState::Ready if !pr.checks.is_empty() || pr.review == ReviewState::Approved => out.push(CiNotice::of(CiNoticeKind::Ready, pr)),
            _ => {}
        }
    }
    (out, told)
}

pub fn merged_notice(pr: &PrWatch) -> CiNotice {
    CiNotice::of(CiNoticeKind::Merged, pr)
}

/// The wait before the next look: short while checks run, long while nothing changes, longer after each failure.
pub fn next_wait(prs: &[PrWatch], problem: Option<&CiProblem>, failures: u32, now_ms: i64) -> i64 {
    match problem {
        None if prs.iter().any(|p| p.state == CiState::Running) => WHILE_RUNNING_MS,
        None if prs.is_empty() => WHILE_NONE_MS,
        None => WHILE_OPEN_MS,
        Some(CiProblem::RateLimited { until_ms }) => (until_ms - now_ms).clamp(60_000, 60 * 60_000),
        Some(CiProblem::OtherHost { .. } | CiProblem::NoRemote) => WHILE_UNSUPPORTED_MS,
        Some(CiProblem::NoCli | CiProblem::SignedOut) => WHILE_NONE_MS,
        Some(CiProblem::Failed { .. }) => (60_000_i64 << failures.min(8)).min(MAX_BACKOFF_MS),
    }
}

/// The part of a failed job's log worth reading.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LogExcerpt {
    pub job: String,
    /// The step that failed, or the command it ran.
    pub step: Option<String>,
    /// Names of the tests that failed, as the runner printed them.
    pub tests: Vec<String>,
    /// The end of the failing step, noise left out.
    pub lines: Vec<String>,
    /// Lines the whole log had.
    pub total_lines: u32,
    pub url: Option<String>,
}

static TIMESTAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}T[\d:.]+Z ?").expect("timestamp"));
static ANSI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").expect("ansi"));
static TESTS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"^test (\S+) \.\.\. FAILED",
        r"^---- (\S+) stdout ----",
        r"^FAILED (\S+::\S+)",
        r"^(\S+::\S+) FAILED",
        r"^\s*--- FAIL: (\S+)",
        r"^\s*[✕×✗✘]\s+(.+?)(?:\s+\(?\d+(?:\.\d+)?\s?m?s\)?)?$",
        r"^\s*(?:FAIL|❯)\s+(\S+\.(?:test|spec)\.\w+ > .+?)(?:\s+\d+ms)?$",
        r"^\s*\d+\) \[[^\]]+\] › (.+?)\s*─*$",
        r"^(\S+ > \S+?)(?:\(\))? FAILED",
        r"^not ok \d+ -? ?(.+)$",
        r"^rspec (\S+)",
    ]
    .iter()
    .filter_map(|p| Regex::new(p).ok())
    .collect()
});

const NOISE: [&str; 12] = [
    "Post job cleanup",
    "Cleaning up orphan processes",
    "Temporarily overriding HOME",
    "Adding repository directory to the temporary git global config",
    "[command]/usr/bin/git",
    "http.https://github.com/.extraheader",
    "##[debug]",
    "##[endgroup]",
    "##[add-matcher]",
    "##[remove-matcher]",
    "hint: ",
    "Terminate orphan process",
];

struct Line<'a> {
    step: Option<&'a str>,
    text: String,
}

fn split(raw: &str) -> Line<'_> {
    let raw = raw.trim_start_matches('\u{feff}');
    let mut parts = raw.splitn(3, '\t');
    let (step, rest) = match (parts.next(), parts.next(), parts.next()) {
        (Some(_), Some(step), Some(rest)) if TIMESTAMP.is_match(rest.trim_start_matches('\u{feff}')) => (Some(step.trim()).filter(|s| !s.is_empty() && *s != "UNKNOWN STEP"), rest.trim_start_matches('\u{feff}')),
        _ => (None, raw),
    };
    let text = TIMESTAMP.replace(rest, "");
    Line { step, text: ANSI.replace_all(&text, "").trim_end().to_string() }
}

fn clip(line: &str) -> String {
    if line.chars().count() <= LINE_CHARS {
        return line.to_string();
    }
    format!("{}…", line.chars().take(LINE_CHARS - 1).collect::<String>())
}

/// Cuts a failed job's log (as `gh run view --log-failed` or the job's raw log prints it) down to the failing step:
/// its name, the tests it says failed, and its last meaningful lines.
pub fn excerpt(job: &str, raw: &str, url: Option<&str>) -> LogExcerpt {
    let lines: Vec<Line<'_>> = raw.lines().map(split).collect();
    let total_lines = lines.len() as u32;
    let first_error = lines.iter().position(|l| l.text.starts_with("##[error]"));
    let last_error = lines.iter().rposition(|l| l.text.starts_with("##[error]"));
    let named = first_error.and_then(|i| lines[i].step).or_else(|| lines.iter().rev().find_map(|l| l.step));
    let command = lines[..first_error.unwrap_or(lines.len())].iter().rev().find_map(|l| l.text.strip_prefix("##[group]Run ").map(|c| c.trim().to_string()));
    let step = named.map(str::to_string).or(command);
    let end = last_error.map_or(lines.len(), |i| i + 1);
    let mut kept: Vec<String> = Vec::new();
    let mut in_header = false;
    for l in lines[..end].iter().filter(|l| named.is_none() || l.step == named) {
        let text = l.text.as_str();
        if let Some(command) = text.strip_prefix("##[group]") {
            in_header = command.starts_with("Run ");
            kept.push(format!("$ {}", command.strip_prefix("Run ").unwrap_or(command).trim()));
            continue;
        }
        if text.starts_with("##[endgroup]") {
            in_header = false;
            continue;
        }
        if in_header || text.trim().is_empty() || NOISE.iter().any(|n| text.contains(n)) {
            continue;
        }
        let text = match text.strip_prefix("##[error]") {
            Some(e) => format!("error: {e}"),
            None => text.strip_prefix("##[warning]").map(|w| format!("warning: {w}")).unwrap_or_else(|| text.to_string()),
        };
        if kept.last() != Some(&text) {
            kept.push(text);
        }
    }
    let mut tests: Vec<String> = Vec::new();
    for line in &kept {
        if let Some(name) = TESTS.iter().find_map(|r| r.captures(line).and_then(|c| c.get(1)).map(|m| m.as_str().trim().to_string()))
            && !name.is_empty()
            && !tests.contains(&name)
            && tests.len() < TESTS_SHOWN
        {
            tests.push(name);
        }
    }
    let from = kept.len().saturating_sub(EXCERPT_LINES);
    LogExcerpt { job: job.to_string(), step, tests, lines: kept[from..].iter().map(|l| clip(l)).collect(), total_lines, url: url.map(str::to_string) }
}

/// A pull request with the logs of what failed, and the message that sends them to an agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CiDetail {
    pub pr: PrWatch,
    pub logs: Vec<LogExcerpt>,
    /// Ready to send or paste; empty when nothing failed.
    pub prompt: String,
    /// Why a failing job's log couldn't be read.
    pub log_note: Option<String>,
}

fn short_sha(sha: &str) -> String {
    sha.chars().take(8).collect()
}

/// What each failing check's log says: the step, the failed tests and the last lines, a block per check.
pub fn log_sections(pr: &PrWatch, logs: &[LogExcerpt]) -> String {
    let mut out = String::new();
    for c in pr.failing() {
        match logs.iter().find(|l| l.job == c.name) {
            Some(log) => {
                out.push_str(&format!("\n--- {}{} ---\n", log.job, log.step.as_ref().map(|s| format!(" · {s}")).unwrap_or_default()));
                if !log.tests.is_empty() {
                    out.push_str("Failed tests:\n");
                    for t in &log.tests {
                        out.push_str(&format!("- {t}\n"));
                    }
                }
                if !log.lines.is_empty() {
                    out.push_str(&format!("Log (last {} of {} lines):\n{}\n", log.lines.len(), log.total_lines, log.lines.join("\n")));
                }
            }
            None => {
                if let Some(summary) = c.summary.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    out.push_str(&format!("\n--- {} ---\n{summary}\n", c.name));
                }
            }
        }
    }
    out
}

/// The rule every message about remote CI ends with.
pub fn fix_rule(number: u64) -> String {
    format!("Fix the cause from this log. Don't run the whole suite locally: rerun only the failing tests if you need to, then push and let remote CI check it. `threadline ci {number}` prints this log again after a new run.")
}

/// The failing checks and the relevant part of their logs as one message for the agent working on the branch.
pub fn prompt(pr: &PrWatch, logs: &[LogExcerpt]) -> String {
    let failing = pr.failing();
    if failing.is_empty() {
        return String::new();
    }
    let mut out = format!("Remote CI failed on pull request #{} \"{}\" ({}), branch {} at {}.\n\nFailing checks:\n", pr.number, pr.title, pr.url, pr.branch, short_sha(&pr.head));
    for c in &failing {
        out.push_str(&format!("- {}{}\n", c.name, c.url.as_ref().map(|u| format!(" ({u})")).unwrap_or_default()));
    }
    out.push_str(&log_sections(pr, logs));
    out.push('\n');
    out.push_str(&fix_rule(pr.number));
    out
}

impl CiProblem {
    /// Why the checks can't be read, in words, with what to do about it.
    pub fn text(&self) -> String {
        match self {
            Self::NoCli => crate::t!("The GitHub CLI (gh) isn't installed, so pull request checks can't be read. Install it with: brew install gh", "GitHub CLI(gh)가 없어 PR 점검을 읽을 수 없어요. brew install gh 로 설치해 주세요."),
            Self::SignedOut => crate::t!("The GitHub CLI isn't signed in, so pull request checks can't be read. Run: gh auth login", "GitHub CLI에 로그인되어 있지 않아 PR 점검을 읽을 수 없어요. gh auth login 을 실행해 주세요."),
            Self::OtherHost { host } => crate::t!("Pull request checks are read from GitHub. This repository pushes to {host}.", "PR 점검은 GitHub에서 읽어요. 이 저장소는 {host}에 푸시해요."),
            Self::NoRemote => crate::t!("This repository has no origin remote, so it has no pull requests to watch.", "origin 원격이 없어 지켜볼 PR이 없어요."),
            Self::RateLimited { .. } => crate::t!("GitHub's rate limit is used up. Threadline looks again once it resets.", "GitHub 요청 한도를 다 썼어요. 한도가 풀리면 다시 확인해요."),
            Self::Failed { message } => message.clone(),
        }
    }
}

/// How a failing log reached the session that can fix it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CiSentHow {
    /// Sent to the Threadline feature's agent as a message.
    Feature,
    /// Typed into an agent running in one of Threadline's terminals.
    Terminal,
    /// Nothing of Threadline's runs it: the message is handed back to copy.
    Copy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CiSent {
    pub how: CiSentHow,
    pub feature: Option<FeatureId>,
    pub pane: Option<String>,
    pub agent: Option<String>,
    pub prompt: String,
}

/// The pull request `wanted` names among the watched ones: a number, `#12`, its address, or its branch.
pub fn find<'a>(prs: &'a [PrWatch], wanted: &str) -> Option<&'a PrWatch> {
    let w = wanted.trim();
    let number = pr_number(w);
    prs.iter().find(|p| Some(p.number) == number || p.url == w || p.branch == w)
}

/// `12`, `#12` or a pull request's address → 12.
pub fn pr_number(wanted: &str) -> Option<u64> {
    let w = wanted.trim();
    if let Ok(n) = w.trim_start_matches('#').parse() {
        return Some(n);
    }
    let parts: Vec<&str> = w.split(['?', '#']).next().unwrap_or(w).split('/').collect();
    let at = parts.iter().position(|p| matches!(*p, "pull" | "pulls"))?;
    parts.get(at + 1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, state: CheckState) -> CiCheck {
        CiCheck { name: name.into(), state, url: None, job: None, summary: None }
    }

    fn pr(number: u64, checks: Vec<CiCheck>, merge_state: &str) -> PrWatch {
        PrWatch { number, title: "Retry failed exports".into(), url: format!("https://github.com/acme/orders-api/pull/{number}"), branch: "mina/eng-41-retry".into(), base: "main".into(), head: "1a2b3c4d5e6f".into(), merge_state: merge_state.into(), checks, ..PrWatch::default() }.settle()
    }

    #[test]
    fn state_follows_checks_then_what_holds_the_merge() {
        assert_eq!(pr(1, vec![check("unit", CheckState::Pass), check("lint", CheckState::Fail), check("e2e", CheckState::Pending)], "unstable").state, CiState::Failed);
        assert_eq!(pr(1, vec![check("unit", CheckState::Pass), check("e2e", CheckState::Pending)], "unstable").state, CiState::Running);
        assert_eq!(pr(1, vec![check("unit", CheckState::Pass), check("docs", CheckState::Skipped)], "clean").state, CiState::Ready);
        assert_eq!(pr(1, vec![check("unit", CheckState::Pass)], "blocked").state, CiState::Passed);
        assert_eq!(pr(1, vec![check("unit", CheckState::Pass)], "dirty").state, CiState::Passed);
        let mut held = pr(1, vec![check("unit", CheckState::Pass)], "clean");
        held.review = ReviewState::ChangesRequested;
        assert_eq!(held.settle().state, CiState::Passed);
        let mut draft = pr(1, vec![check("unit", CheckState::Pass)], "clean");
        draft.draft = true;
        assert_eq!(draft.settle().state, CiState::Passed);
        assert_eq!(pr(1, Vec::new(), "unknown").state, CiState::None);
        assert_eq!(pr(1, Vec::new(), "clean").state, CiState::Ready);
        assert_eq!(pr(1, vec![check("unit", CheckState::Pass), check("lint", CheckState::Pending), check("docs", CheckState::Skipped)], "unstable").progress(), (1, 2));
    }

    #[test]
    fn a_state_is_told_once_per_commit_and_never_on_the_first_look() {
        let failing = pr(14, vec![check("unit", CheckState::Fail)], "unstable");
        let (first, told) = notices(&CiSnapshot::default(), std::slice::from_ref(&failing));
        assert!(first.is_empty(), "the first look sets the baseline");
        let seen = CiSnapshot { checked_ms: Some(1), told, ..CiSnapshot::default() };
        assert!(notices(&seen, std::slice::from_ref(&failing)).0.is_empty(), "nothing changed");

        let mut pushed = failing.clone();
        pushed.head = "9f9f9f9f".into();
        let (again, told) = notices(&seen, std::slice::from_ref(&pushed));
        assert_eq!(again.iter().map(|n| (n.kind, n.failing.clone())).collect::<Vec<_>>(), vec![(CiNoticeKind::Failed, vec!["unit".to_string()])]);
        assert_eq!(again[0].text(), "Checks failed on #14: unit.");

        let seen = CiSnapshot { checked_ms: Some(2), told, ..CiSnapshot::default() };
        let mut ready = pr(14, vec![check("unit", CheckState::Pass)], "clean");
        ready.head = "9f9f9f9f".into();
        ready.review = ReviewState::Approved;
        let (told_ready, _) = notices(&seen, &[ready.settle()]);
        assert_eq!(told_ready.iter().map(|n| n.kind).collect::<Vec<_>>(), vec![CiNoticeKind::Ready]);
        assert_eq!(told_ready[0].text(), "#14 is approved and its checks passed. Ready to merge.");

        let new_pr = pr(15, vec![check("unit", CheckState::Fail)], "unstable");
        assert_eq!(notices(&seen, &[new_pr]).0.len(), 1, "a pull request opened later is told about");
        let bare = pr(16, Vec::new(), "clean");
        assert!(notices(&seen, &[bare]).0.is_empty(), "a repository without checks doesn't announce every pull request");
        let mut native = pr(17, vec![check("unit", CheckState::Fail)], "unstable");
        native.feature = Some(FeatureId::from_number(3));
        assert!(notices(&seen, &[native]).0.is_empty(), "the feature's own thread tells about its failure");
    }

    #[test]
    fn waits_less_while_checks_run_and_backs_off() {
        let running = pr(1, vec![check("unit", CheckState::Pending)], "unstable");
        let done = pr(1, vec![check("unit", CheckState::Pass)], "clean");
        assert_eq!(next_wait(&[running], None, 0, 0), WHILE_RUNNING_MS);
        assert_eq!(next_wait(&[done], None, 0, 0), WHILE_OPEN_MS);
        assert_eq!(next_wait(&[], None, 0, 0), WHILE_NONE_MS);
        assert_eq!(next_wait(&[], Some(&CiProblem::Failed { message: "x".into() }), 1, 0), 120_000);
        assert_eq!(next_wait(&[], Some(&CiProblem::Failed { message: "x".into() }), 30, 0), MAX_BACKOFF_MS);
        assert_eq!(next_wait(&[], Some(&CiProblem::RateLimited { until_ms: 10 * 60_000 }), 0, 60_000), 9 * 60_000);
        assert_eq!(next_wait(&[], Some(&CiProblem::RateLimited { until_ms: 0 }), 0, 60_000), 60_000);
        assert_eq!(next_wait(&[], Some(&CiProblem::OtherHost { host: "GitLab".into() }), 0, 0), WHILE_UNSUPPORTED_MS);
    }

    const PYTEST: &str = "unit\tSet up job\t2026-03-02T10:00:00.1000000Z Current runner version: '2.321.0'
unit\tRun tests\t\u{feff}2026-03-02T10:01:00.1000000Z ##[group]Run pytest -q
unit\tRun tests\t2026-03-02T10:01:00.2000000Z \u{1b}[36;1mpytest -q\u{1b}[0m
unit\tRun tests\t2026-03-02T10:01:00.3000000Z shell: /usr/bin/bash -e {0}
unit\tRun tests\t2026-03-02T10:01:00.4000000Z env:
unit\tRun tests\t2026-03-02T10:01:00.5000000Z   pythonLocation: /opt/hostedtoolcache/Python/3.12.8/x64
unit\tRun tests\t2026-03-02T10:01:00.6000000Z ##[endgroup]
unit\tRun tests\t2026-03-02T10:01:02.0000000Z ....F.                                                                   [100%]
unit\tRun tests\t2026-03-02T10:01:02.1000000Z =================================== FAILURES ===================================
unit\tRun tests\t2026-03-02T10:01:02.2000000Z
unit\tRun tests\t2026-03-02T10:01:02.3000000Z     def test_gives_up_after_three_tries():
unit\tRun tests\t2026-03-02T10:01:02.4000000Z >       assert calls == 3
unit\tRun tests\t2026-03-02T10:01:02.5000000Z E       assert 4 == 3
unit\tRun tests\t2026-03-02T10:01:02.6000000Z tests/orders/test_retry.py:14: AssertionError
unit\tRun tests\t2026-03-02T10:01:02.7000000Z =========================== short test summary info ============================
unit\tRun tests\t2026-03-02T10:01:02.8000000Z FAILED tests/orders/test_retry.py::test_gives_up_after_three_tries - assert 4 == 3
unit\tRun tests\t2026-03-02T10:01:02.9000000Z 1 failed, 5 passed in 0.41s
unit\tRun tests\t2026-03-02T10:01:03.0000000Z ##[error]Process completed with exit code 1.
unit\tPost Run actions/checkout@v4\t2026-03-02T10:01:04.0000000Z Post job cleanup.
unit\tPost Run actions/checkout@v4\t2026-03-02T10:01:04.1000000Z [command]/usr/bin/git version
";

    #[test]
    fn finds_the_failing_step_its_tests_and_its_last_lines() {
        let e = excerpt("unit", PYTEST, Some("https://github.com/acme/orders-api/actions/runs/7/job/9"));
        assert_eq!(e.step.as_deref(), Some("Run tests"));
        assert_eq!(e.tests, vec!["tests/orders/test_retry.py::test_gives_up_after_three_tries".to_string()]);
        assert_eq!(e.lines.first().map(String::as_str), Some("$ pytest -q"));
        assert_eq!(e.lines.last().map(String::as_str), Some("error: Process completed with exit code 1."));
        assert!(e.lines.iter().any(|l| l == "E       assert 4 == 3"));
        assert!(!e.lines.iter().any(|l| l.contains("pythonLocation") || l.contains("shell:") || l.contains("Post job") || l.contains('\u{1b}') || l.contains("2026-03-02T")), "{:?}", e.lines);
        assert_eq!(e.total_lines, 20);
    }

    #[test]
    fn reads_a_raw_job_log_and_keeps_only_the_end_of_a_long_one() {
        let mut raw = String::from("2026-03-02T10:00:00.0000000Z ##[group]Run cargo test --workspace\n2026-03-02T10:00:00.1000000Z shell: /usr/bin/bash -e {0}\n2026-03-02T10:00:00.2000000Z ##[endgroup]\n");
        for i in 0..300 {
            raw.push_str(&format!("2026-03-02T10:00:01.0000000Z test orders::export::case_{i} ... ok\n"));
        }
        raw.push_str("2026-03-02T10:00:02.0000000Z test orders::retry::gives_up ... FAILED\n2026-03-02T10:00:02.1000000Z ---- orders::retry::gives_up stdout ----\n2026-03-02T10:00:02.2000000Z thread 'orders::retry::gives_up' panicked at src/retry.rs:9:5\n2026-03-02T10:00:02.3000000Z ##[error]Process completed with exit code 101.\n2026-03-02T10:00:03.0000000Z Post job cleanup.\n");
        let e = excerpt("rust", &raw, None);
        assert_eq!(e.step.as_deref(), Some("cargo test --workspace"));
        assert_eq!(e.tests, vec!["orders::retry::gives_up".to_string()]);
        assert_eq!(e.lines.len(), EXCERPT_LINES);
        assert_eq!(e.lines.last().map(String::as_str), Some("error: Process completed with exit code 101."));
        assert!(!e.lines.iter().any(|l| l.contains("Post job")));
    }

    #[test]
    fn names_failed_tests_of_other_runners() {
        let names = |log: &str| excerpt("j", log, None).tests;
        assert_eq!(names("--- FAIL: TestRetryGivesUp (0.00s)\n"), vec!["TestRetryGivesUp"]);
        assert_eq!(names("   ✕ gives up after three tries (12 ms)\n ✓ exports rows (3 ms)\n"), vec!["gives up after three tries"]);
        assert_eq!(names(" FAIL  src/retry.test.ts > retry > gives up after three tries\n"), vec!["src/retry.test.ts > retry > gives up after three tries"]);
        assert_eq!(names("  1) [chromium] › tests/export.spec.ts:12:5 › exports the paid orders ──────\n"), vec!["tests/export.spec.ts:12:5 › exports the paid orders"]);
        assert_eq!(names("RetryTest > givesUp() FAILED\n"), vec!["RetryTest > givesUp"]);
        assert_eq!(names("not ok 3 - gives up\n"), vec!["gives up"]);
        assert!(names("all good\n").is_empty());
    }

    #[test]
    fn the_message_for_the_agent_carries_the_log_and_the_rule() {
        let mut p = pr(14, vec![check("unit", CheckState::Fail), check("deploy preview", CheckState::Fail), check("lint", CheckState::Pass)], "unstable");
        p.checks[1].summary = Some("Build exceeded the time limit.".into());
        let text = prompt(&p, &[excerpt("unit", PYTEST, None)]);
        for part in ["pull request #14 \"Retry failed exports\"", "branch mina/eng-41-retry at 1a2b3c4d", "- unit\n- deploy preview", "--- unit · Run tests ---", "- tests/orders/test_retry.py::test_gives_up_after_three_tries", "E       assert 4 == 3", "--- deploy preview ---\nBuild exceeded the time limit.", "Don't run the whole suite locally", "`threadline ci 14`"] {
            assert!(text.contains(part), "missing {part:?} in:\n{text}");
        }
        assert!(!text.contains("lint"));
        assert_eq!(crate::system_text::sent_prompt(&text).map(|s| s.kind), Some(crate::system_text::SentPrompt::CiFix));
        assert_eq!(prompt(&pr(1, vec![check("unit", CheckState::Pass)], "clean"), &[]), "");
    }

    #[test]
    fn finds_a_pull_request_by_number_address_or_branch() {
        let prs = [pr(14, Vec::new(), "clean"), pr(15, Vec::new(), "clean")];
        for w in ["14", "#14", "https://github.com/acme/orders-api/pull/14", "https://github.com/acme/orders-api/pull/14/files", "mina/eng-41-retry"] {
            assert_eq!(find(&prs, w).map(|p| p.number), Some(14), "{w}");
        }
        assert_eq!(find(&prs, "99"), None);
        assert_eq!(pr_number("https://github.com/acme/orders-api/pull/7#issuecomment-1"), Some(7));
        assert_eq!(pr_number("main"), None);
    }

    #[test]
    fn auto_merge_uses_a_way_the_repository_allows() {
        let s = CiSettings { merge_method: Some(MergeStyle::Rebase), ..CiSettings::default() };
        assert_eq!(s.method(&[MergeStyle::Squash, MergeStyle::Rebase]), Some(MergeStyle::Rebase));
        assert_eq!(s.method(&[MergeStyle::Merge]), Some(MergeStyle::Merge));
        assert_eq!(CiSettings::default().method(&[MergeStyle::Merge, MergeStyle::Squash]), Some(MergeStyle::Squash));
        assert_eq!(CiSettings::default().method(&[]), None);
        assert!(!CiSettings::default().auto_merge && CiSettings::default().watch);
    }
}
