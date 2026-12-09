use serde::{Deserialize, Serialize};

pub const FIVE_HOURS_MIN: u32 = 300;
pub const WEEK_MIN: u32 = 10_080;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LimitKind {
    FiveHour,
    Weekly,
    Other,
}

impl LimitKind {
    pub fn from_minutes(minutes: u32) -> Self {
        match minutes {
            m if m.abs_diff(FIVE_HOURS_MIN) <= 1 => LimitKind::FiveHour,
            m if m.abs_diff(WEEK_MIN) <= 1 => LimitKind::Weekly,
            _ => LimitKind::Other,
        }
    }
}

/// One plan limit of an agent account: how much of it is used and when it starts over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LimitWindow {
    pub kind: LimitKind,
    /// The model a limit applies to, when it isn't the whole plan.
    pub scope: Option<String>,
    pub used_percent: f64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub resets_ms: Option<i64>,
    pub minutes: u32,
}

impl LimitWindow {
    pub fn new(minutes: u32, used_percent: f64, resets_ms: Option<i64>) -> Self {
        Self { kind: LimitKind::from_minutes(minutes), scope: None, used_percent: used_percent.clamp(0.0, 100.0), resets_ms, minutes }
    }

    pub fn full(&self) -> bool {
        self.used_percent >= 100.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UsageStatus {
    Ok,
    /// Signed in with an API key, which has no plan limits to read.
    ApiKey,
    SignedOut,
    /// The saved sign-in was refused; the agent renews it the next time it runs.
    Expired,
    /// macOS didn't let Threadline read the agent's sign-in from the keychain.
    KeychainDenied,
    /// The account couldn't be reached; `detail` says why.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    /// The agent's account, asked directly.
    Account,
    /// What the agent reported during its last run here or on its own.
    LastRun,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UsageReport {
    pub agent: String,
    pub status: UsageStatus,
    pub windows: Vec<LimitWindow>,
    pub plan: Option<String>,
    pub source: UsageSource,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub checked_ms: i64,
    pub detail: Option<String>,
}

impl UsageReport {
    pub fn ok(agent: &str, windows: Vec<LimitWindow>, plan: Option<String>, source: UsageSource, now_ms: i64) -> Self {
        Self { agent: agent.into(), status: UsageStatus::Ok, windows, plan, source, checked_ms: now_ms, detail: None }
    }

    pub fn failed(agent: &str, status: UsageStatus, detail: Option<String>, now_ms: i64) -> Self {
        Self { agent: agent.into(), status, windows: Vec::new(), plan: None, source: UsageSource::Account, checked_ms: now_ms, detail }
    }

    /// When the agent can work again, if a limit is used up right now.
    pub fn blocked_until(&self, now_ms: i64) -> Option<i64> {
        limited_until(&self.windows, now_ms)
    }
}

/// The latest reset among the windows that are used up and haven't started over yet.
pub fn limited_until(windows: &[LimitWindow], now_ms: i64) -> Option<i64> {
    windows.iter().filter(|w| w.full()).filter_map(|w| w.resets_ms).filter(|r| *r > now_ms).max()
}

/// Folds what a run reported into the last account reading: a window the run saw replaces the same
/// window, and windows past their reset start over at zero.
pub fn merge(previous: Option<&UsageReport>, agent: &str, seen: &[LimitWindow], now_ms: i64) -> UsageReport {
    let mut windows: Vec<LimitWindow> = previous.map(|p| p.windows.clone()).unwrap_or_default();
    for w in seen {
        match windows.iter_mut().find(|x| x.kind == w.kind && x.scope == w.scope && (w.kind != LimitKind::Other || x.minutes == w.minutes)) {
            Some(x) => *x = w.clone(),
            None => windows.push(w.clone()),
        }
    }
    for w in &mut windows {
        if w.resets_ms.is_some_and(|r| r <= now_ms) {
            w.used_percent = 0.0;
            w.resets_ms = None;
        }
    }
    sort(&mut windows);
    UsageReport { agent: agent.into(), status: UsageStatus::Ok, windows, plan: previous.and_then(|p| p.plan.clone()), source: UsageSource::LastRun, checked_ms: now_ms, detail: None }
}

/// Five-hour first, then the weekly limit for the whole plan, then per-model limits.
pub fn sort(windows: &mut [LimitWindow]) {
    windows.sort_by_key(|w| (w.kind != LimitKind::FiveHour, w.kind != LimitKind::Weekly, w.scope.is_some(), w.minutes));
}

/// Whether an agent's last words say it stopped at its plan limit.
pub fn says_limit_hit(text: &str) -> bool {
    let t = text.to_lowercase();
    ["usage limit", "rate limit", "hit your limit", "limit reached", "limit has been reached"].iter().any(|p| t.contains(p))
}

/// How long to wait before asking the account again after `failures` failed tries in a row.
pub fn backoff_ms(failures: u32, retry_after_ms: Option<i64>) -> i64 {
    const BASE: i64 = 5 * 60_000;
    const MAX: i64 = 60 * 60_000;
    let doubled = BASE.saturating_mul(1 << failures.min(4));
    doubled.min(MAX).max(retry_after_ms.unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_follow_window_length() {
        assert_eq!(LimitKind::from_minutes(300), LimitKind::FiveHour);
        assert_eq!(LimitKind::from_minutes(10_080), LimitKind::Weekly);
        assert_eq!(LimitKind::from_minutes(43_200), LimitKind::Other);
    }

    #[test]
    fn a_full_window_blocks_until_its_reset() {
        let windows = vec![LimitWindow::new(300, 100.0, Some(5_000)), LimitWindow::new(10_080, 40.0, Some(9_000))];
        assert_eq!(limited_until(&windows, 1_000), Some(5_000));
        assert_eq!(limited_until(&windows, 6_000), None);
        let both = vec![LimitWindow::new(300, 100.0, Some(5_000)), LimitWindow::new(10_080, 100.0, Some(9_000))];
        assert_eq!(limited_until(&both, 1_000), Some(9_000));
    }

    #[test]
    fn a_run_updates_the_windows_it_saw() {
        let earlier = UsageReport::ok("claude_code", vec![LimitWindow::new(300, 10.0, Some(500)), LimitWindow::new(10_080, 20.0, Some(9_000))], Some("max".into()), UsageSource::Account, 0);
        let merged = merge(Some(&earlier), "claude_code", &[LimitWindow::new(10_080, 30.0, Some(9_000))], 1_000);
        assert_eq!(merged.windows[0].used_percent, 0.0, "the five-hour window started over");
        assert_eq!(merged.windows[1].used_percent, 30.0);
        assert_eq!(merged.plan.as_deref(), Some("max"));
        assert_eq!(merged.source, UsageSource::LastRun);
    }

    #[test]
    fn spots_a_limit_in_the_agents_words() {
        assert!(says_limit_hit("Claude AI usage limit reached|1797000000"));
        assert!(says_limit_hit("You've hit your limit · resets 3pm"));
        assert!(says_limit_hit("ERROR: You've hit your usage limit. Try again in 2 hours."));
        assert!(!says_limit_hit("Tests failed: 3 of 10"));
    }

    #[test]
    fn backoff_doubles_and_respects_retry_after() {
        assert_eq!(backoff_ms(0, None), 300_000);
        assert_eq!(backoff_ms(1, None), 600_000);
        assert_eq!(backoff_ms(9, None), 3_600_000);
        assert_eq!(backoff_ms(0, Some(900_000)), 900_000);
    }
}
