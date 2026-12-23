//! Prompts that run on a schedule. The list is committed with the repository; whether each one runs,
//! and what its runs did, belong to this Mac.
use crate::ids::FeatureId;
use crate::usage::LimitWindow;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A scheduled time that passed longer ago than this was missed: the Mac slept or Threadline wasn't running.
pub const MISSED_AFTER_MS: i64 = 3 * 60_000;
/// A plan limit used this much counts as near, so a scheduled run waits or skips.
pub const NEAR_LIMIT_PERCENT: f64 = 90.0;
const RUNS_KEPT: usize = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub prompt: String,
    #[serde(default)]
    pub when: When,
    /// Five cron fields in this Mac's time zone: minute, hour, day of month, month, day of week. Only for `When::Schedule`.
    #[serde(default)]
    pub schedule: String,
    /// Schedule: the branch each run starts from. Push: the branch watched. Pull request: only those into this branch.
    /// None means the repository's default branch, or any branch for pull requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Run the repository's checks before finishing.
    #[serde(default)]
    pub checks: bool,
    #[serde(default)]
    pub finish: Finish,
    #[serde(default)]
    pub missed: Missed,
    #[serde(default)]
    pub near_limit: NearLimit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum When {
    #[default]
    Schedule,
    /// New commits on the remote branch, found by fetching it.
    Push,
    /// A pull request was opened, found by listing the open ones. Threadline's own are left out.
    PullRequest,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    #[default]
    DraftPr,
    PullRequest,
    /// Leave the changes in the feature folder and only say what happened.
    Tell,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Missed {
    /// Run once as soon as the Mac is awake again, however many times were missed.
    #[default]
    RunOnce,
    Skip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NearLimit {
    /// Start after the limit resets.
    #[default]
    Wait,
    Skip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Scheduled,
    /// A scheduled time passed while the Mac slept or Threadline was closed.
    Missed,
    Manual,
    Push,
    PullRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WaitReason {
    /// As many agents as allowed are already working.
    Busy,
    /// The agent's plan limit is nearly used up.
    Limit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    Missed,
    Limit,
    /// The previous run of the same automation is still going.
    StillRunning,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RunOutcome {
    Waiting {
        reason: WaitReason,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        until_ms: Option<i64>,
    },
    Running,
    Checking,
    /// The agent asked something, or the checks failed: the feature waits for you.
    NeedsYou { checks_failed: bool },
    Done { pr: Option<String>, files: u32 },
    Failed { reason: String },
    Skipped { reason: SkipReason },
}

impl RunOutcome {
    pub fn finished(&self) -> bool {
        matches!(self, RunOutcome::Done { .. } | RunOutcome::Failed { .. } | RunOutcome::Skipped { .. })
    }

    /// Still started or waiting to start; a new scheduled time doesn't add a second run.
    pub fn open(&self) -> bool {
        matches!(self, RunOutcome::Waiting { .. } | RunOutcome::Running | RunOutcome::Checking)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AutomationRun {
    pub id: String,
    pub automation: String,
    pub trigger: Trigger,
    /// The scheduled time, or when it was asked for.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub due_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub started_ms: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub finished_ms: Option<i64>,
    pub feature: Option<FeatureId>,
    pub outcome: RunOutcome,
    pub cost_usd: Option<f64>,
    /// What set it off, for the history: a short commit id or `#12`.
    #[serde(default)]
    pub source: Option<String>,
    /// The branch the run's feature starts from, when it isn't the default.
    #[serde(default)]
    pub from: Option<String>,
    /// Told to the agent along with the prompt, such as which pull request opened.
    #[serde(default)]
    pub context: Option<String>,
}

/// What this Mac keeps about the repository's automations.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AutomationLocal {
    /// Automations that run on this Mac. One a teammate added stays off until turned on here.
    #[serde(default)]
    pub on: Vec<String>,
    /// Up to when each automation's schedule was looked at.
    #[serde(default)]
    pub checked_ms: HashMap<String, i64>,
    /// Newest last.
    #[serde(default)]
    pub runs: Vec<AutomationRun>,
    /// Push automations: the commit last seen on the watched branch.
    #[serde(default)]
    pub seen_commit: HashMap<String, String>,
    /// Pull request automations: the numbers already seen open.
    #[serde(default)]
    pub seen_prs: HashMap<String, Vec<u64>>,
}

impl AutomationLocal {
    pub fn is_on(&self, id: &str) -> bool {
        self.on.iter().any(|o| o == id)
    }

    pub fn set_on(&mut self, id: &str, on: bool, now_ms: i64) {
        self.on.retain(|o| o != id);
        if on {
            self.on.push(id.to_string());
            self.checked_ms.insert(id.to_string(), now_ms);
            self.seen_commit.remove(id);
            self.seen_prs.remove(id);
        }
    }

    pub fn add_run(&mut self, run: AutomationRun) {
        let automation = run.automation.clone();
        self.runs.push(run);
        let count = self.runs.iter().filter(|r| r.automation == automation).count();
        if count > RUNS_KEPT {
            let mut extra = count - RUNS_KEPT;
            self.runs.retain(|r| {
                if extra > 0 && r.automation == automation && !r.outcome.open() {
                    extra -= 1;
                    return false;
                }
                true
            });
        }
    }

    pub fn run_mut(&mut self, id: &str) -> Option<&mut AutomationRun> {
        self.runs.iter_mut().find(|r| r.id == id)
    }

    /// Drops what belonged to automations that are no longer in the list.
    pub fn forget(&mut self, id: &str) {
        self.on.retain(|o| o != id);
        self.checked_ms.remove(id);
        self.seen_commit.remove(id);
        self.seen_prs.remove(id);
        self.runs.retain(|r| r.automation != id);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AutomationView {
    pub automation: Automation,
    /// Runs on this Mac.
    pub on: bool,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub next_ms: Option<i64>,
    /// Newest first.
    pub runs: Vec<AutomationRun>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AutomationsView {
    pub automations: Vec<AutomationView>,
    /// How many agents work at once in this repository (Settings → This Mac); scheduled runs wait for a slot.
    pub agents_at_once: u32,
}

/// Something that happened to an automation run that's worth a notification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AutomationNotice {
    pub automation: String,
    pub name: String,
    pub outcome: RunOutcome,
    pub feature: Option<FeatureId>,
}

/// A short, file-safe id from the name, made unique among `taken`.
pub fn new_id(name: &str, taken: &[String]) -> String {
    let base: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let base = base.split('-').filter(|p| !p.is_empty()).take(6).collect::<Vec<_>>().join("-");
    let base = if base.is_empty() { "automation".to_string() } else { base };
    if !taken.contains(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|c| !taken.contains(c)).unwrap_or(base)
}

/// The fields cleaned up, or what's wrong with them.
pub fn check(automation: &Automation) -> Result<Automation, String> {
    let mut a = automation.clone();
    a.name = a.name.trim().to_string();
    a.prompt = a.prompt.trim().to_string();
    a.schedule = a.schedule.split_whitespace().collect::<Vec<_>>().join(" ");
    a.agent = a.agent.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    a.model = a.model.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    a.branch = a.branch.map(|s| s.trim().trim_start_matches("origin/").to_string()).filter(|s| !s.is_empty());
    if a.branch.as_deref().is_some_and(|b| b.starts_with('-') || b.contains("..") || b.chars().any(|c| c.is_whitespace() || "~^:?*[\\".contains(c))) {
        return Err(crate::t!("That isn’t a branch name.", "브랜치 이름이 아니에요."));
    }
    if a.name.is_empty() {
        return Err(crate::t!("Give the automation a name.", "자동화 이름을 입력해 주세요."));
    }
    if a.prompt.is_empty() {
        return Err(crate::t!("Write what the agent should do each time.", "매번 에이전트가 할 일을 입력해 주세요."));
    }
    if let Some(model) = &a.model
        && (model.starts_with('-') || model.chars().any(char::is_whitespace))
    {
        return Err(crate::t!("A model is one word, such as haiku or gpt-5.", "모델은 haiku, gpt-5처럼 한 단어로 입력해 주세요."));
    }
    if a.when == When::Schedule {
        Cron::parse(&a.schedule)?;
    }
    Ok(a)
}

/// The plan limit that is nearly used up, as when it resets. Limits for other models don't count.
pub fn near_limit(windows: &[LimitWindow], model: Option<&str>, now_ms: i64) -> Option<Option<i64>> {
    let model = model.map(str::to_lowercase);
    let near: Vec<&LimitWindow> = windows
        .iter()
        .filter(|w| w.used_percent >= NEAR_LIMIT_PERCENT)
        .filter(|w| w.resets_ms.is_none_or(|r| r > now_ms))
        .filter(|w| match (&w.scope, &model) {
            (None, _) => true,
            (Some(scope), Some(m)) => m.contains(&scope.to_lowercase()),
            (Some(_), None) => false,
        })
        .collect();
    if near.is_empty() {
        return None;
    }
    Some(near.iter().filter_map(|w| w.resets_ms).max())
}

/// An open pull request, as listed by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenPr {
    pub number: u64,
    pub url: String,
    pub title: String,
    pub head: String,
    pub base: String,
}

/// Pull requests opened since the last look, oldest first, and the numbers to remember.
/// The first look only remembers what is open; branches Threadline made (`thread/…`) never count.
pub fn new_prs(seen: Option<&[u64]>, open: &[OpenPr], base: Option<&str>) -> (Vec<OpenPr>, Vec<u64>) {
    let numbers: Vec<u64> = open.iter().map(|p| p.number).collect();
    let Some(seen) = seen else { return (Vec::new(), numbers) };
    let mut fresh: Vec<OpenPr> = open
        .iter()
        .filter(|p| !seen.contains(&p.number) && !p.head.starts_with("thread/") && base.is_none_or(|b| p.base == b))
        .cloned()
        .collect();
    fresh.sort_by_key(|p| p.number);
    (fresh, numbers)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    No,
    OnTime(i64),
    /// The latest of the times that passed unnoticed.
    Missed(i64),
}

/// Whether a scheduled time passed after `checked_ms`, up to `now_ms`. `offset_ms` is local time minus UTC.
pub fn due(cron: &Cron, checked_ms: i64, now_ms: i64, offset_ms: i64) -> Due {
    let Some(at) = cron.at_or_before(now_ms + offset_ms).map(|t| t - offset_ms) else { return Due::No };
    if at <= checked_ms {
        Due::No
    } else if now_ms - at > MISSED_AFTER_MS {
        Due::Missed(at)
    } else {
        Due::OnTime(at)
    }
}

/// A parsed five-field cron expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cron {
    minutes: u64,
    hours: u32,
    days: u32,
    months: u16,
    weekdays: u8,
    any_day: bool,
    any_weekday: bool,
}

const MINUTE_MS: i64 = 60_000;
const DAY_MIN: i64 = 1440;
/// Far enough to reach a February 29th.
const SEARCH_DAYS: i64 = 366 * 8;

impl Cron {
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || crate::t!("“{text}” isn’t a schedule. Use five fields, like 0 9 * * 1-5.", "“{text}”은(는) 일정 형식이 아니에요. 0 9 * * 1-5처럼 다섯 칸으로 입력해 주세요.");
        let fields: Vec<&str> = text.split_whitespace().collect();
        let [m, h, dom, mon, dow] = fields.as_slice() else { return Err(bad()) };
        let minutes = field(m, 0, 59).ok_or_else(bad)?;
        let hours = field(h, 0, 23).ok_or_else(bad)?;
        let days = field(dom, 1, 31).ok_or_else(bad)?;
        let months = field(mon, 1, 12).ok_or_else(bad)?;
        let mut weekdays = field(dow, 0, 7).ok_or_else(bad)?;
        if weekdays & (1 << 7) != 0 {
            weekdays |= 1;
        }
        Ok(Self {
            minutes,
            hours: hours as u32,
            days: days as u32,
            months: months as u16,
            weekdays: (weekdays & 0x7f) as u8,
            any_day: *dom == "*",
            any_weekday: *dow == "*",
        })
    }

    fn day_matches(&self, days_since_epoch: i64) -> bool {
        let (_, month, day) = civil(days_since_epoch);
        if self.months & (1 << month) == 0 {
            return false;
        }
        let weekday = (days_since_epoch + 4).rem_euclid(7);
        let by_day = self.days & (1 << day) != 0;
        let by_weekday = self.weekdays & (1 << weekday) != 0;
        match (self.any_day, self.any_weekday) {
            (true, true) => true,
            (true, false) => by_weekday,
            (false, true) => by_day,
            (false, false) => by_day || by_weekday,
        }
    }

    /// The first matching minute after `local_ms`, in the same local milliseconds.
    pub fn after(&self, local_ms: i64) -> Option<i64> {
        let mut t = local_ms.div_euclid(MINUTE_MS) + 1;
        let end = t + SEARCH_DAYS * DAY_MIN;
        while t < end {
            let (day, minute) = (t.div_euclid(DAY_MIN), t.rem_euclid(DAY_MIN));
            if !self.day_matches(day) {
                t = (day + 1) * DAY_MIN;
            } else if self.hours & (1 << (minute / 60)) == 0 {
                t = day * DAY_MIN + (minute / 60 + 1) * 60;
            } else if self.minutes & (1 << (minute % 60)) == 0 {
                t += 1;
            } else {
                return Some(t * MINUTE_MS);
            }
        }
        None
    }

    /// The last matching minute at or before `local_ms`.
    pub fn at_or_before(&self, local_ms: i64) -> Option<i64> {
        let mut t = local_ms.div_euclid(MINUTE_MS);
        let end = t - SEARCH_DAYS * DAY_MIN;
        while t > end {
            let (day, minute) = (t.div_euclid(DAY_MIN), t.rem_euclid(DAY_MIN));
            if !self.day_matches(day) {
                t = day * DAY_MIN - 1;
            } else if self.hours & (1 << (minute / 60)) == 0 {
                t = day * DAY_MIN + (minute / 60) * 60 - 1;
            } else if self.minutes & (1 << (minute % 60)) == 0 {
                t -= 1;
            } else {
                return Some(t * MINUTE_MS);
            }
        }
        None
    }
}

/// Bits for each allowed value: `*`, `5`, `1-5`, `*/15`, `0-30/10`, or a comma list of those.
fn field(text: &str, min: u32, max: u32) -> Option<u64> {
    let mut bits = 0u64;
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, s)) => (r, s.parse::<u32>().ok().filter(|s| *s > 0)?),
            None => (part, 1),
        };
        let (lo, hi) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            (a.parse().ok()?, b.parse().ok()?)
        } else {
            let v: u32 = range.parse().ok()?;
            (v, if part.contains('/') { max } else { v })
        };
        if lo < min || hi > max || lo > hi {
            return None;
        }
        let mut v = lo;
        while v <= hi {
            bits |= 1 << v;
            v += step;
        }
    }
    Some(bits)
}

/// Year, month (1-12) and day (1-31) of a day counted from 1970-01-01.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `MM-DD HH:MM` of a local time, for a run's title.
pub fn stamp(local_ms: i64) -> String {
    let minutes = local_ms.div_euclid(MINUTE_MS);
    let (_, month, day) = civil(minutes.div_euclid(DAY_MIN));
    let m = minutes.rem_euclid(DAY_MIN);
    format!("{month:02}-{day:02} {:02}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;
    const HOUR: i64 = 60 * MIN;
    const DAY: i64 = 24 * HOUR;
    /// 2026-12-10 00:00 UTC, a Thursday.
    const THU: i64 = 1_796_860_800_000;

    #[test]
    fn epoch_days_turn_into_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(THU / DAY), (2026, 12, 10));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(stamp(THU + 2 * HOUR + 5 * MIN), "12-10 02:05");
    }

    #[test]
    fn finds_the_next_time() {
        let daily = Cron::parse("0 2 * * *").expect("parses");
        assert_eq!(daily.after(THU), Some(THU + 2 * HOUR));
        assert_eq!(daily.after(THU + 2 * HOUR), Some(THU + DAY + 2 * HOUR));
        let weekdays = Cron::parse("30 9 * * 1-5").expect("parses");
        assert_eq!(weekdays.after(THU + DAY + 10 * HOUR), Some(THU + 4 * DAY + 9 * HOUR + 30 * MIN), "Friday after 9:30 goes to Monday");
        let every = Cron::parse("*/15 * * * *").expect("parses");
        assert_eq!(every.after(THU + 7 * MIN), Some(THU + 15 * MIN));
        let first = Cron::parse("0 8 1 * *").expect("parses");
        assert_eq!(first.after(THU), Some(THU + 22 * DAY + 8 * HOUR), "January 1st");
        let sunday = Cron::parse("0 0 * * 7").expect("parses");
        assert_eq!(sunday.after(THU), Some(THU + 3 * DAY));
        let leap = Cron::parse("0 0 29 2 *").expect("parses");
        assert_eq!(leap.after(THU).map(|t| civil(t / DAY)), Some((2028, 2, 29)));
    }

    #[test]
    fn finds_the_last_time() {
        let daily = Cron::parse("0 2 * * *").expect("parses");
        assert_eq!(daily.at_or_before(THU + 2 * HOUR), Some(THU + 2 * HOUR));
        assert_eq!(daily.at_or_before(THU + 2 * HOUR - 1), Some(THU - DAY + 2 * HOUR));
        let minute = Cron::parse("* * * * *").expect("parses");
        assert_eq!(minute.at_or_before(THU + 90_500), Some(THU + MIN));
    }

    #[test]
    fn day_of_month_and_weekday_match_either() {
        let both = Cron::parse("0 0 13 * 5").expect("parses");
        assert_eq!(both.after(THU), Some(THU + DAY), "Friday the 11th");
    }

    #[test]
    fn refuses_bad_schedules() {
        for bad in ["", "* * * *", "60 * * * *", "* 24 * * *", "* * 0 * *", "*/0 * * * *", "5-1 * * * *", "a * * * *"] {
            assert!(Cron::parse(bad).is_err(), "{bad}");
        }
        assert!(Cron::parse("0,30 8-18/2 * 1-6 1,3,5").is_ok());
    }

    #[test]
    fn a_time_long_past_was_missed() {
        let daily = Cron::parse("0 2 * * *").expect("parses");
        assert_eq!(due(&daily, THU, THU + 2 * HOUR + 20_000, 0), Due::OnTime(THU + 2 * HOUR));
        assert_eq!(due(&daily, THU + 2 * HOUR, THU + 3 * HOUR, 0), Due::No);
        assert_eq!(due(&daily, THU - 3 * DAY, THU + 7 * HOUR, 0), Due::Missed(THU + 2 * HOUR));
        let nine = 9 * HOUR;
        assert_eq!(due(&daily, THU - DAY, THU + 2 * HOUR - nine + 10_000, nine), Due::OnTime(THU + 2 * HOUR - nine), "02:00 in Seoul");
    }

    #[test]
    fn near_limits_count_only_for_the_model_they_cover() {
        let mut opus = LimitWindow::new(10_080, 95.0, Some(THU + DAY));
        opus.scope = Some("Opus".into());
        let five = LimitWindow::new(300, 40.0, Some(THU + HOUR));
        assert_eq!(near_limit(&[opus.clone(), five.clone()], Some("haiku"), THU), None);
        assert_eq!(near_limit(&[opus.clone(), five.clone()], Some("claude-opus-4"), THU), Some(Some(THU + DAY)));
        let full = LimitWindow::new(300, 92.0, Some(THU + HOUR));
        assert_eq!(near_limit(&[full], None, THU), Some(Some(THU + HOUR)));
        let reset = LimitWindow::new(300, 99.0, Some(THU - 1));
        assert_eq!(near_limit(&[reset], None, THU), None);
    }

    #[test]
    fn checks_and_cleans_fields() {
        let a = Automation {
            id: "x".into(),
            name: "  Nightly bump ".into(),
            prompt: " Update deps ".into(),
            when: When::Schedule,
            schedule: " 0  2 * * * ".into(),
            branch: Some(" origin/release ".into()),
            agent: Some(" ".into()),
            model: Some("haiku".into()),
            checks: true,
            finish: Finish::DraftPr,
            missed: Missed::RunOnce,
            near_limit: NearLimit::Wait,
        };
        let clean = check(&a).expect("valid");
        assert_eq!((clean.name.as_str(), clean.prompt.as_str(), clean.schedule.as_str(), clean.agent), ("Nightly bump", "Update deps", "0 2 * * *", None));
        assert!(check(&Automation { model: Some("--dangerously".into()), ..a.clone() }).is_err());
        assert_eq!(clean.branch.as_deref(), Some("release"));
        assert!(check(&Automation { schedule: "nightly".into(), ..a.clone() }).is_err());
        assert!(check(&Automation { when: When::Push, schedule: String::new(), ..a.clone() }).is_ok(), "only schedules need a cron line");
        assert!(check(&Automation { branch: Some("a..b".into()), ..a.clone() }).is_err());
        assert!(check(&Automation { prompt: " ".into(), ..a }).is_err());
    }

    #[test]
    fn only_pull_requests_opened_since_the_last_look_count() {
        let pr = |n: u64, head: &str, base: &str| OpenPr { number: n, url: format!("u/{n}"), title: format!("t{n}"), head: head.into(), base: base.into() };
        let open = vec![pr(3, "fix", "main"), pr(5, "thread/feat-2-x", "main"), pr(7, "docs", "release"), pr(6, "ui", "main")];
        assert_eq!(new_prs(None, &open, None), (vec![], vec![3, 5, 7, 6]), "the first look only remembers");
        let (fresh, seen) = new_prs(Some(&[3]), &open, None);
        assert_eq!(fresh.iter().map(|p| p.number).collect::<Vec<_>>(), vec![6, 7], "Threadline's own branch is left out");
        assert_eq!(seen, vec![3, 5, 7, 6]);
        let (into_main, _) = new_prs(Some(&[3]), &open, Some("main"));
        assert_eq!(into_main.iter().map(|p| p.number).collect::<Vec<_>>(), vec![6]);
    }

    #[test]
    fn ids_are_unique_slugs() {
        assert_eq!(new_id("Nightly dependency bump!", &[]), "nightly-dependency-bump");
        assert_eq!(new_id("Nightly dependency bump", &["nightly-dependency-bump".into()]), "nightly-dependency-bump-2");
        assert_eq!(new_id("주간 정리", &[]), "automation");
    }

    #[test]
    fn keeps_the_last_runs_and_open_ones() {
        let mut local = AutomationLocal::default();
        let run = |i: i64, outcome: RunOutcome| AutomationRun {
            id: format!("r{i}"),
            automation: "a".into(),
            trigger: Trigger::Scheduled,
            due_ms: i,
            started_ms: None,
            finished_ms: None,
            feature: None,
            outcome,
            cost_usd: None,
            source: None,
            from: None,
            context: None,
        };
        local.add_run(run(0, RunOutcome::Running));
        for i in 1..=40 {
            local.add_run(run(i, RunOutcome::Done { pr: None, files: 0 }));
        }
        assert_eq!(local.runs.len(), RUNS_KEPT);
        assert_eq!(local.runs[0].id, "r0", "an open run is kept");
        assert_eq!(local.runs.last().map(|r| r.id.as_str()), Some("r40"));
        local.set_on("a", true, 5);
        assert!(local.is_on("a"));
        assert_eq!(local.checked_ms.get("a"), Some(&5));
        local.forget("a");
        assert!(!local.is_on("a") && local.runs.is_empty());
    }
}
