//! A report of what was done, what is under way and what comes next, written from the collected record with no agent.
use crate::capture::{AreaCount, PrState, ThreadDetail, ThreadState};
use crate::ci::{CiState, PrWatch, ReviewState};
use crate::FeatureId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const DAY_MS: i64 = 86_400_000;
const SUMMARY_CHARS: usize = 220;
const AREAS_SHOWN: usize = 5;
const COMMITS_SHOWN: usize = 12;

/// The stretch of time a report covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Period {
    #[default]
    ThisWeek,
    LastWeek,
    /// From the moment the last report was copied or prepared; this week when there was none.
    SinceLast,
    Custom {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        from_ms: i64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        to_ms: i64,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    /// One entry per issue key, feature or thread.
    #[default]
    Issue,
    /// Under the folder most of its files are in.
    Area,
    /// Under the day it landed or last moved.
    Day,
    /// Under the issue's cycle in the tracker.
    Cycle,
    /// Under the issue's project in the tracker.
    Project,
}

/// Where an issue sits in its tracker, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IssuePlace {
    pub cycle: Option<String>,
    pub project: Option<String>,
}

/// Issue key in capitals → its place, for the groupings that need the tracker.
pub type Places = std::collections::BTreeMap<String, IssuePlace>;

/// How a repository's report reads. Empty headings use the app's own words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct ReportTemplate {
    pub done: String,
    pub doing: String,
    pub next: String,
    pub group_by: GroupBy,
    /// List each entry's commits under it.
    pub commits: bool,
    /// Also the collected work of other people in the repository; left out by default.
    pub everyone: bool,
}

/// When a report is prepared by itself. It is only prepared and told about, never sent anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct ReportSchedule {
    pub on: bool,
    /// 0 is Monday.
    pub weekday: u8,
    /// Minutes after local midnight.
    pub minute: u16,
}

impl Default for ReportSchedule {
    fn default() -> Self {
        Self { on: false, weekday: 0, minute: 9 * 60 }
    }
}

/// A report prepared on schedule, kept until the next one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Prepared {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub from_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub to_ms: i64,
    pub markdown: String,
    pub text: String,
}

/// What a repository remembers about its reports. Kept in the app data, per Mac.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct ReportSettings {
    pub template: ReportTemplate,
    pub schedule: ReportSchedule,
    /// Where the last report you copied ended.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub last_ms: Option<i64>,
    pub prepared: Option<Prepared>,
}

impl ReportSettings {
    pub fn cleaned(mut self) -> Self {
        for h in [&mut self.template.done, &mut self.template.doing, &mut self.template.next] {
            *h = h.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
        }
        self.schedule.weekday %= 7;
        self.schedule.minute %= 24 * 60;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Range {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub from_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub to_ms: i64,
}

impl Range {
    fn has(&self, at_ms: i64) -> bool {
        at_ms >= self.from_ms && at_ms < self.to_ms
    }
}

/// Monday 00:00 local time of the week `at_ms` is in, as a UTC instant.
fn week_start(at_ms: i64, offset_ms: i64) -> i64 {
    let local = at_ms + offset_ms;
    let day = local.div_euclid(DAY_MS);
    let weekday = (day + 3).rem_euclid(7);
    (day - weekday) * DAY_MS - offset_ms
}

/// The time a period covers. `offset_ms` is local time minus UTC; `last_ms` is where the last report ended.
pub fn range(period: Period, now_ms: i64, offset_ms: i64, last_ms: Option<i64>) -> Range {
    let monday = week_start(now_ms, offset_ms);
    match period {
        Period::ThisWeek => Range { from_ms: monday, to_ms: now_ms + 1 },
        Period::LastWeek => Range { from_ms: monday - 7 * DAY_MS, to_ms: monday },
        Period::SinceLast => Range { from_ms: last_ms.filter(|l| *l < now_ms).unwrap_or(monday), to_ms: now_ms + 1 },
        Period::Custom { from_ms, to_ms } => Range { from_ms: from_ms.min(to_ms), to_ms: from_ms.max(to_ms) },
    }
}

/// The scheduled moment at or before `now_ms`: the latest `weekday` at `minute` local time.
pub fn last_due(schedule: &ReportSchedule, now_ms: i64, offset_ms: i64) -> i64 {
    let at = week_start(now_ms, offset_ms) + i64::from(schedule.weekday % 7) * DAY_MS + i64::from(schedule.minute) * 60_000;
    if at <= now_ms { at } else { at - 7 * DAY_MS }
}

/// Whether a scheduled report should be prepared now: one is due and none was prepared since it became due.
pub fn due(settings: &ReportSettings, now_ms: i64, offset_ms: i64) -> bool {
    settings.schedule.on && settings.prepared.as_ref().is_none_or(|p| p.at_ms < last_due(&settings.schedule, now_ms, offset_ms))
}

fn civil(day: i64) -> (i64, u32, u32) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const DAYS_KO: [&str; 7] = ["월", "화", "수", "목", "금", "토", "일"];

/// "Dec 14", or "12월 14일" in Korean; with the weekday for a day heading.
fn day_label(at_ms: i64, offset_ms: i64, weekday: bool) -> String {
    let day = (at_ms + offset_ms).div_euclid(DAY_MS);
    let (_, m, d) = civil(day);
    let w = (day + 3).rem_euclid(7) as usize;
    let month = MONTHS[(m - 1) as usize];
    match (crate::i18n::korean(), weekday) {
        (true, true) => format!("{m}월 {d}일 ({})", DAYS_KO[w]),
        (true, false) => format!("{m}월 {d}일"),
        (false, true) => format!("{}, {month} {d}", DAYS[w]),
        (false, false) => format!("{month} {d}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A Threadline feature.
    Native,
    /// A thread collected from work outside Threadline.
    Collected,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReportPr {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub number: u64,
    pub title: String,
    pub state: PrState,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReportCommit {
    pub sha: String,
    pub subject: String,
}

/// One piece of work in a report: an issue, a feature or a thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReportItem {
    /// The issue key, the feature's id, `#12` or the branch.
    pub key: String,
    pub title: String,
    /// What changed, in one or two plain sentences.
    pub summary: String,
    pub prs: Vec<ReportPr>,
    pub commits: Vec<ReportCommit>,
    pub areas: Vec<String>,
    pub files: u32,
    pub repo: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NextItem {
    pub key: String,
    pub title: String,
    /// What it waits for.
    pub why: String,
    pub repo: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReportNumbers {
    pub prs_merged: u32,
    pub prs_open: u32,
    pub commits: u32,
    pub files: u32,
    pub sessions: u32,
    /// Folders by files changed, the busiest first.
    pub areas: Vec<AreaCount>,
}

/// The report, as data and as text ready to copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Report {
    pub title: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub from_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub to_ms: i64,
    pub repos: Vec<String>,
    pub done: Vec<ReportItem>,
    pub doing: Vec<ReportItem>,
    pub next: Vec<NextItem>,
    pub numbers: ReportNumbers,
    pub markdown: String,
    pub text: String,
    /// Nothing happened in the period and nothing is open.
    pub empty: bool,
    /// Repositories whose work outside Threadline isn't collected, so only their features are in the report.
    pub not_collected: Vec<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub generated_ms: i64,
}

/// A Threadline feature as a report needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureWork {
    pub id: Option<FeatureId>,
    pub title: String,
    /// What the agent said it did, else what was asked.
    pub summary: String,
    pub pr: Option<ReportPr>,
    /// When it landed: merged here, or its pull request was merged.
    pub landed_ms: Option<i64>,
    pub started_ms: i64,
    pub updated_ms: i64,
    pub files: Vec<String>,
    /// Why it waits on the person, when it does.
    pub waiting: Option<String>,
    /// The collected thread it was made from.
    pub adopted_thread: Option<String>,
}

/// Everything one repository adds to a report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RepoWork {
    pub name: String,
    pub threads: Vec<ThreadDetail>,
    pub features: Vec<FeatureWork>,
    /// Open pull requests of yours with their checks.
    pub watch: Vec<PrWatch>,
    pub collected: bool,
    /// The name your commits carry here; none when git doesn't say.
    pub me: Option<String>,
}

impl RepoWork {
    /// A collected thread is yours when an agent session on this Mac is part of it, one of its commits carries your name, or its pull request is one of your open ones.
    fn mine(&self, d: &ThreadDetail) -> bool {
        let Some(me) = self.me.as_deref() else { return true };
        !d.thread.sessions.is_empty() || d.commits.iter().any(|c| c.author == me) || d.thread.prs.iter().any(|p| self.watch.iter().any(|w| w.number == p.number))
    }
}

fn area_of(file: &str) -> String {
    let parts: Vec<&str> = file.split('/').collect();
    match parts.len() {
        0 | 1 => ".".into(),
        2 => parts[0].to_string(),
        _ => format!("{}/{}", parts[0], parts[1]),
    }
}

fn top_areas(files: &HashSet<&str>) -> Vec<AreaCount> {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for f in files.iter().filter(|f| !f.starts_with('/')) {
        *counts.entry(area_of(f)).or_default() += 1;
    }
    let mut areas: Vec<AreaCount> = counts.into_iter().map(|(dir, files)| AreaCount { dir, files }).collect();
    areas.sort_by(|a, b| b.files.cmp(&a.files).then(a.dir.cmp(&b.dir)));
    areas
}

/// The two folders most of the files are in, the repository's top folder left out.
fn named_areas(files: &HashSet<&str>) -> Vec<String> {
    top_areas(files).into_iter().map(|a| a.dir).filter(|d| d != ".").take(2).collect()
}

/// Up to two folders most of these files are in.
pub fn areas_of<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<String> {
    named_areas(&paths.collect())
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    format!("{}…", text.chars().take(max - 1).collect::<String>().trim_end())
}

/// The first sentence or two of a description, with markdown structure, templates' headings and checklists left out.
pub fn plain(text: &str) -> String {
    let mut fenced = false;
    let mut kept: Vec<String> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || l.is_empty() || l.starts_with('#') || l.starts_with("<!--") || l.starts_with("- [") || l.starts_with("* [") || l.starts_with('|') || l.starts_with("---") || l.starts_with('>') {
            if !kept.is_empty() && l.is_empty() {
                break;
            }
            continue;
        }
        let l = l.trim_start_matches(['-', '*', ' ']).replace("**", "").replace('`', "");
        if l.to_ascii_lowercase().starts_with("closes #") || l.to_ascii_lowercase().starts_with("fixes #") || l.contains("Generated with") || l.starts_with("Shipped from Threadline") || l.starts_with("Spec:") {
            continue;
        }
        kept.push(l);
        if kept.join(" ").chars().count() >= SUMMARY_CHARS {
            break;
        }
    }
    let joined = kept.join(" ");
    let mut out = String::new();
    let mut sentences = 0;
    let mut chars = joined.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        let ends = matches!(c, '.' | '!' | '?' | '。') && chars.peek().is_none_or(|n| n.is_whitespace());
        if ends {
            sentences += 1;
            if sentences == 2 || out.chars().count() >= SUMMARY_CHARS {
                break;
            }
        }
    }
    clip(out.trim(), SUMMARY_CHARS)
}

fn sentence(text: &str) -> String {
    let t = text.trim();
    if t.is_empty() || t.ends_with(['.', '!', '?', '。', '…']) { t.to_string() } else { format!("{t}.") }
}

fn scope(commits: usize, files: usize, areas: &[String]) -> String {
    if files == 0 && commits == 0 {
        return String::new();
    }
    let n = |count: usize, one: &str, many: &str| if count == 1 { format!("1 {one}") } else { format!("{count} {many}") };
    let place = match areas {
        [] => String::new(),
        [a] => crate::t!(" in {a}", " · {a}"),
        [a, b, ..] => crate::t!(" in {a} and {b}", " · {a}, {b}"),
    };
    let korean = crate::i18n::korean();
    let what = match (commits, files) {
        (0, f) if korean => format!("파일 {f}개"),
        (c, 0) if korean => format!("커밋 {c}개"),
        (c, f) if korean => format!("커밋 {c}개, 파일 {f}개"),
        (0, f) => n(f, "file", "files"),
        (c, 0) => n(c, "commit", "commits"),
        (c, f) => format!("{}, {}", n(c, "commit", "commits"), n(f, "file", "files")),
    };
    crate::t!("{what}{place}.", "{what}{place}")
}

fn join_summary(what: &str, scope: &str) -> String {
    [sentence(what), scope.to_string()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

fn pr_of(p: &crate::capture::PrInfo) -> ReportPr {
    ReportPr { number: p.number, title: p.title.clone(), state: p.state, url: p.url.clone() }
}

/// What a thread goes by: its issue key, else its pull request, else its branch. Nothing when the title already says it.
fn thread_key(d: &ThreadDetail) -> String {
    let t = &d.thread;
    let key = t.issue_key.clone().or_else(|| t.prs.last().map(|p| format!("#{}", p.number))).or_else(|| t.branches.last().cloned()).unwrap_or_else(|| t.id.clone());
    if t.title.contains(&key) { String::new() } else { key }
}

struct Pieces<'a> {
    done_prs: Vec<&'a crate::capture::PrInfo>,
    open_prs: Vec<&'a crate::capture::PrInfo>,
    commits: Vec<&'a crate::capture::CommitInfo>,
    sessions: usize,
    active: bool,
}

fn pieces<'a>(d: &'a ThreadDetail, range: &Range) -> Pieces<'a> {
    let t = &d.thread;
    let done_prs: Vec<_> = t.prs.iter().filter(|p| p.state == PrState::Merged && range.has(p.at_ms)).collect();
    let open_prs: Vec<_> = t.prs.iter().filter(|p| matches!(p.state, PrState::Open | PrState::Draft)).collect();
    let commits: Vec<_> = d.commits.iter().filter(|c| range.has(c.at_ms)).collect();
    let sessions = t.sessions.iter().filter(|s| s.started_ms < range.to_ms && s.ended_ms >= range.from_ms).count();
    let active = !commits.is_empty() || sessions > 0 || t.prs.iter().any(|p| range.has(p.at_ms));
    Pieces { done_prs, open_prs, commits, sessions, active }
}

fn item(d: &ThreadDetail, repo: &str, prs: &[&crate::capture::PrInfo], commits: &[&crate::capture::CommitInfo], title: Option<&str>, at_ms: i64) -> ReportItem {
    let files: HashSet<&str> = commits.iter().flat_map(|c| c.files.iter().map(String::as_str)).collect();
    let areas = named_areas(&files);
    let name = title.map(str::to_string).unwrap_or_else(|| d.thread.title.clone());
    let said = prs.iter().find_map(|p| p.body.as_deref().map(plain).filter(|s| !s.is_empty()));
    let asked = || d.prompts.iter().flat_map(|s| s.prompts.first()).next().map(|p| p.title.clone()).filter(|_| title.is_none());
    let subjects = || commits.iter().rev().take(2).map(|c| c.subject.clone()).collect::<Vec<_>>().join("; ");
    let what = said.or_else(asked).filter(|s| !s.is_empty()).unwrap_or_else(subjects);
    let what = if what.contains(&name) || name.contains(&what) { String::new() } else { what };
    ReportItem {
        key: thread_key(d),
        title: name,
        summary: join_summary(&clip(&what, SUMMARY_CHARS), &scope(commits.len(), files.len(), &areas)),
        prs: prs.iter().map(|p| pr_of(p)).collect(),
        commits: commits.iter().map(|c| ReportCommit { sha: c.sha.chars().take(8).collect(), subject: c.subject.clone() }).collect(),
        areas,
        files: files.len() as u32,
        repo: repo.to_string(),
        at_ms,
        source: Source::Collected,
    }
}

fn checks_why(w: &PrWatch) -> String {
    let n = w.number;
    match w.state {
        CiState::Failed => crate::t!("#{n} is open and its checks fail ({}).", "#{n} 열림 · 점검 실패({})", w.failing_names().join(", ")),
        CiState::Running => crate::t!("#{n} is open and its checks are running.", "#{n} 열림 · 점검 실행 중"),
        CiState::Ready => crate::t!("#{n} is ready to merge.", "#{n} 병합 가능"),
        CiState::Passed if w.review == ReviewState::ChangesRequested => crate::t!("#{n} has changes requested.", "#{n} 변경 요청 받음"),
        CiState::Passed if w.merge_state == "dirty" => crate::t!("#{n} has conflicts with its base.", "#{n} 베이스와 충돌"),
        CiState::Passed if w.draft => crate::t!("#{n} is a draft whose checks passed.", "#{n} 초안 · 점검 통과"),
        CiState::Passed => crate::t!("#{n} passed its checks and waits for a review.", "#{n} 점검 통과 · 리뷰 대기"),
        CiState::None => crate::t!("#{n} is open.", "#{n} 열림"),
    }
}

fn open_why(number: u64, watch: &[PrWatch]) -> String {
    match watch.iter().find(|w| w.number == number) {
        Some(w) => checks_why(w),
        None => crate::t!("#{number} is open.", "#{number} 열림"),
    }
}

/// What the report is made from, and how.
pub struct Inputs<'a> {
    pub repos: &'a [RepoWork],
    pub range: Range,
    pub template: &'a ReportTemplate,
    pub now_ms: i64,
    /// Local time minus UTC.
    pub offset_ms: i64,
}

/// Writes the report: done, in progress and next, with Threadline's features and collected threads together and nothing listed twice.
pub fn build(input: &Inputs<'_>) -> Report {
    let range = &input.range;
    let (mut done, mut doing, mut next) = (Vec::new(), Vec::new(), Vec::new());
    let mut numbers = ReportNumbers::default();
    let mut all_files: HashSet<String> = HashSet::new();
    for repo in input.repos {
        let mut seen_prs: HashSet<u64> = HashSet::new();
        let adopted: HashSet<&str> = repo.features.iter().filter_map(|f| f.adopted_thread.as_deref()).collect();
        for f in &repo.features {
            let key = f.id.as_ref().map(|i| i.to_string()).unwrap_or_default();
            let from_thread = f.adopted_thread.as_deref().and_then(|id| repo.threads.iter().find(|d| d.thread.id == id));
            let parts = from_thread.map(|d| pieces(d, range));
            let mut prs: Vec<ReportPr> = Vec::new();
            let mut commits: Vec<ReportCommit> = Vec::new();
            let mut files: HashSet<&str> = f.files.iter().map(String::as_str).collect();
            let mut said = plain(&f.summary);
            if let (Some(d), Some(p)) = (from_thread, parts.as_ref()) {
                said = p.done_prs.iter().chain(p.open_prs.iter()).find_map(|x| x.body.as_deref().map(plain).filter(|s| !s.is_empty())).unwrap_or_default();
                prs.extend(p.done_prs.iter().chain(p.open_prs.iter()).map(|x| pr_of(x)));
                commits.extend(p.commits.iter().map(|c| ReportCommit { sha: c.sha.chars().take(8).collect(), subject: c.subject.clone() }));
                files.extend(p.commits.iter().flat_map(|c| c.files.iter().map(String::as_str)));
                numbers.commits += p.commits.len() as u32;
                numbers.sessions += p.sessions as u32;
                numbers.prs_merged += p.done_prs.len() as u32;
                let _ = d;
            }
            let own_merged = f.pr.as_ref().is_some_and(|p| p.state == PrState::Merged && !prs.iter().any(|x| x.number == p.number));
            if let Some(pr) = f.pr.clone().filter(|p| !prs.iter().any(|x| x.number == p.number)) {
                prs.push(pr);
            }
            seen_prs.extend(prs.iter().map(|p| p.number));
            let landed = f.landed_ms.filter(|at| range.has(*at));
            let moved = range.has(f.updated_ms) || range.has(f.started_ms) || parts.as_ref().is_some_and(|p| p.active);
            let areas = named_areas(&files);
            let entry = |at_ms: i64| ReportItem {
                key: key.clone(),
                title: f.title.clone(),
                summary: join_summary(&said, &scope(commits.len(), files.len(), &areas)),
                prs: prs.clone(),
                commits: commits.clone(),
                areas: areas.clone(),
                files: files.len() as u32,
                repo: repo.name.clone(),
                at_ms,
                source: Source::Native,
            };
            if let Some(at) = landed {
                numbers.prs_merged += u32::from(own_merged);
                all_files.extend(files.iter().map(|x| format!("{}:{x}", repo.name)));
                done.push(entry(at));
            } else if f.landed_ms.is_none() && moved {
                all_files.extend(files.iter().map(|x| format!("{}:{x}", repo.name)));
                doing.push(entry(f.updated_ms));
            }
            if f.landed_ms.is_none() {
                let open = prs.iter().find(|p| matches!(p.state, PrState::Open | PrState::Draft));
                let why = f.waiting.clone().map(|w| crate::t!("Waiting on you: {w}", "내 차례: {w}")).or_else(|| open.map(|p| open_why(p.number, &repo.watch)));
                if let Some(why) = why {
                    next.push(NextItem { key: key.clone(), title: f.title.clone(), why, repo: repo.name.clone() });
                }
            }
        }
        for d in repo.threads.iter().filter(|d| !adopted.contains(d.thread.id.as_str()) && d.thread.adopted.is_none() && (input.template.everyone || repo.mine(d))) {
            let t = &d.thread;
            let p = pieces(d, range);
            numbers.sessions += p.sessions as u32;
            numbers.commits += p.commits.len() as u32;
            all_files.extend(p.commits.iter().flat_map(|c| c.files.iter().map(|x| format!("{}:{x}", repo.name))));
            let done_prs: Vec<_> = p.done_prs.iter().filter(|x| !seen_prs.contains(&x.number)).copied().collect();
            let open_prs: Vec<_> = p.open_prs.iter().filter(|x| !seen_prs.contains(&x.number)).copied().collect();
            seen_prs.extend(done_prs.iter().chain(open_prs.iter()).map(|x| x.number));
            let settled = matches!(t.state, ThreadState::Merged | ThreadState::Quiet);
            let landed_without_pr = t.state == ThreadState::Merged && t.prs.is_empty() && !p.commits.is_empty();
            if !done_prs.is_empty() || landed_without_pr {
                numbers.prs_merged += done_prs.len() as u32;
                let at = done_prs.iter().map(|x| x.at_ms).chain(p.commits.iter().map(|c| c.at_ms)).max().unwrap_or(t.updated_ms);
                done.push(item(d, &repo.name, &done_prs, &p.commits, None, at));
            }
            if !settled && (p.active || !open_prs.is_empty()) {
                let title = open_prs.last().map(|x| x.title.as_str()).filter(|_| !done_prs.is_empty());
                let commits: Vec<_> = if done_prs.is_empty() { p.commits.clone() } else { Vec::new() };
                if p.active {
                    doing.push(item(d, &repo.name, &open_prs, &commits, title, t.updated_ms));
                }
                let live = t.sessions.iter().find(|s| s.live && s.state == crate::term_agent::TermAgentState::Waiting);
                let why = match (live, open_prs.last(), t.state) {
                    (Some(s), _, _) => crate::t!("An agent session is waiting on you: {}", "에이전트 세션이 나를 기다림: {}", s.detail.clone().unwrap_or_else(|| s.title.clone())),
                    (None, Some(pr), _) => open_why(pr.number, &repo.watch),
                    (None, None, ThreadState::Local) => crate::t!("Commits on {} aren't in a pull request yet.", "{} 브랜치의 커밋에 아직 PR 없음", t.branches.last().cloned().unwrap_or_default()),
                    _ => crate::t!("An agent session is still working on it.", "에이전트 세션이 작업 중"),
                };
                next.push(NextItem { key: thread_key(d), title: title.unwrap_or(&t.title).to_string(), why, repo: repo.name.clone() });
            }
        }
        for w in repo.watch.iter().filter(|w| !seen_prs.contains(&w.number)) {
            next.push(NextItem { key: format!("#{}", w.number), title: w.title.clone(), why: checks_why(w), repo: repo.name.clone() });
        }
        let shown: Vec<&ThreadDetail> = repo.threads.iter().filter(|d| input.template.everyone || repo.mine(d)).collect();
        numbers.prs_open += repo.watch.len().max(seen_open(&shown)) as u32;
    }
    done.sort_by_key(|i: &ReportItem| std::cmp::Reverse(i.at_ms));
    doing.sort_by_key(|i: &ReportItem| std::cmp::Reverse(i.at_ms));
    let file_refs: HashSet<&str> = all_files.iter().map(|f| f.split_once(':').map_or(f.as_str(), |(_, path)| path)).collect();
    numbers.files = all_files.len() as u32;
    numbers.areas = top_areas(&file_refs).into_iter().take(AREAS_SHOWN).collect();
    let repos: Vec<String> = input.repos.iter().map(|r| r.name.clone()).collect();
    let until = (range.to_ms - 1).min(input.now_ms);
    let span = if day_label(range.from_ms, input.offset_ms, false) == day_label(until, input.offset_ms, false) { day_label(until, input.offset_ms, false) } else { format!("{} – {}", day_label(range.from_ms, input.offset_ms, false), day_label(until, input.offset_ms, false)) };
    let title = crate::t!("Work report · {span}", "작업 보고 · {span}");
    let empty = done.is_empty() && doing.is_empty() && next.is_empty();
    let mut report = Report {
        title,
        from_ms: range.from_ms,
        to_ms: range.to_ms,
        not_collected: input.repos.iter().filter(|r| !r.collected).map(|r| r.name.clone()).collect(),
        repos,
        done,
        doing,
        next,
        numbers,
        markdown: String::new(),
        text: String::new(),
        empty,
        generated_ms: input.now_ms,
    };
    report.markdown = render(&report, input.template, input.offset_ms, true, &Places::new());
    report.text = render(&report, input.template, input.offset_ms, false, &Places::new());
    report
}

fn seen_open(threads: &[&ThreadDetail]) -> usize {
    threads.iter().flat_map(|d| d.thread.prs.iter()).filter(|p| matches!(p.state, PrState::Open | PrState::Draft)).count()
}

fn pr_state(state: PrState) -> String {
    match state {
        PrState::Merged => crate::t!("merged", "병합됨"),
        PrState::Open => crate::t!("open", "열림"),
        PrState::Draft => crate::t!("draft", "초안"),
        PrState::Closed => crate::t!("closed", "닫힘"),
    }
}

/// The headings a template leaves empty.
pub fn headings(template: &ReportTemplate) -> (String, String, String) {
    let or = |own: &str, en: &str, ko: &str| if own.trim().is_empty() { if crate::i18n::korean() { ko.to_string() } else { en.to_string() } } else { own.trim().to_string() };
    (or(&template.done, "Done", "한 일"), or(&template.doing, "In progress", "진행 중"), or(&template.next, "Next", "할 일"))
}

fn numbers_line(n: &ReportNumbers) -> String {
    let count = |c: u32, one: &str, many: &str, ko: &str| if crate::i18n::korean() { format!("{ko} {c}") } else if c == 1 { format!("1 {one}") } else { format!("{c} {many}") };
    let mut parts = Vec::new();
    if n.prs_merged > 0 {
        parts.push(count(n.prs_merged, "pull request merged", "pull requests merged", "병합한 PR"));
    }
    if n.prs_open > 0 {
        parts.push(count(n.prs_open, "open", "open", "열린 PR"));
    }
    if n.commits > 0 {
        parts.push(count(n.commits, "commit", "commits", "커밋"));
    }
    if n.files > 0 {
        parts.push(count(n.files, "file", "files", "파일"));
    }
    if !n.areas.is_empty() {
        parts.extend(Some(n.areas.iter().filter(|a| a.dir != ".").take(3).map(|a| a.dir.clone()).collect::<Vec<_>>().join(", ")).filter(|a| !a.is_empty()));
    }
    parts.join(" · ")
}

fn group_label(item: &ReportItem, by: GroupBy, many_repos: bool, offset_ms: i64, places: &Places) -> Option<String> {
    let place = || places.get(&item.key.to_uppercase());
    let own = match by {
        GroupBy::Issue => None,
        GroupBy::Area => Some(item.areas.first().cloned().unwrap_or_else(|| crate::t!("Other", "기타"))),
        GroupBy::Day => Some(day_label(item.at_ms, offset_ms, true)),
        GroupBy::Cycle if !places.is_empty() => Some(place().and_then(|p| p.cycle.clone()).unwrap_or_else(|| crate::t!("No cycle", "사이클 없음"))),
        GroupBy::Project if !places.is_empty() => Some(place().and_then(|p| p.project.clone()).unwrap_or_else(|| crate::t!("No project", "프로젝트 없음"))),
        GroupBy::Cycle | GroupBy::Project => None,
    };
    match (many_repos, own) {
        (true, Some(o)) => Some(format!("{} · {o}", item.repo)),
        (true, None) => Some(item.repo.clone()),
        (false, o) => o,
    }
}

/// Writes the report's text again with the tracker's cycles and projects known, for the groupings that need them.
pub fn regroup(report: &mut Report, template: &ReportTemplate, offset_ms: i64, places: &Places) {
    report.markdown = render(report, template, offset_ms, true, places);
    report.text = render(report, template, offset_ms, false, places);
}

fn render(r: &Report, template: &ReportTemplate, offset_ms: i64, md: bool, places: &Places) -> String {
    let (done, doing, next) = headings(template);
    let many = r.repos.len() > 1;
    let mut out = String::new();
    let h1 = |out: &mut String, text: &str| if md { out.push_str(&format!("# {text}\n\n")) } else { out.push_str(&format!("{text}\n{}\n\n", "=".repeat(text.chars().count().min(60)))) };
    let h2 = |out: &mut String, text: &str| if md { out.push_str(&format!("## {text}\n\n")) } else { out.push_str(&format!("{text}\n{}\n", "-".repeat(text.chars().count().min(60)))) };
    h1(&mut out, &r.title);
    let scope_line = if many { crate::t!("{} repositories: {}", "저장소 {}개: {}", r.repos.len(), r.repos.join(", ")) } else { r.repos.first().cloned().unwrap_or_default() };
    let numbers = numbers_line(&r.numbers);
    if md {
        out.push_str(&[scope_line, numbers].into_iter().filter(|s| !s.is_empty()).map(|s| format!("**{s}**")).collect::<Vec<_>>().join(" · "));
    } else {
        out.push_str(&[scope_line, numbers].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "));
    }
    out.push_str("\n\n");
    if r.empty {
        out.push_str(&crate::t!("Nothing landed, moved or is open in this period.", "이 기간에 끝나거나 진행됐거나 열려 있는 작업이 없어요."));
        out.push('\n');
        return out;
    }
    let section = |out: &mut String, heading: &str, items: &[ReportItem]| {
        if items.is_empty() {
            return;
        }
        h2(out, heading);
        let mut groups: Vec<(Option<String>, Vec<&ReportItem>)> = Vec::new();
        for item in items {
            let label = group_label(item, template.group_by, many, offset_ms, places);
            match groups.iter_mut().find(|(l, _)| *l == label) {
                Some((_, list)) => list.push(item),
                None => groups.push((label, vec![item])),
            }
        }
        for (label, list) in groups {
            if let Some(label) = label {
                out.push_str(&if md { format!("### {label}\n\n") } else { format!("{label}\n") });
            }
            for i in list {
                let name = [i.key.as_str(), i.title.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                let lead = if md { format!("- **{name}**") } else { format!("- {name}") };
                out.push_str(&if i.summary.is_empty() { format!("{lead}\n") } else { format!("{lead} — {}\n", i.summary) });
                for p in &i.prs {
                    let link = if md && !p.url.is_empty() { format!("[#{}]({})", p.number, p.url) } else { format!("#{}", p.number) };
                    out.push_str(&format!("  - {link} {} ({})\n", p.title, pr_state(p.state)));
                }
                if template.commits {
                    for c in i.commits.iter().take(COMMITS_SHOWN) {
                        out.push_str(&if md { format!("  - `{}` {}\n", c.sha, c.subject) } else { format!("  - {} {}\n", c.sha, c.subject) });
                    }
                    if i.commits.len() > COMMITS_SHOWN {
                        out.push_str(&format!("  - {}\n", crate::t!("… {} more commits", "… 커밋 {}개 더", i.commits.len() - COMMITS_SHOWN)));
                    }
                }
            }
            out.push('\n');
        }
    };
    section(&mut out, &done, &r.done);
    section(&mut out, &doing, &r.doing);
    if !r.next.is_empty() {
        h2(&mut out, &next);
        for n in &r.next {
            let name = [n.key.as_str(), n.title.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
            let name = if many { format!("{name} ({})", n.repo) } else { name };
            out.push_str(&if md { format!("- **{name}**: {}\n", n.why) } else { format!("- {name}: {}\n", n.why) });
        }
        out.push('\n');
    }
    format!("{}\n", out.trim_end())
}

/// What an agent is asked when the person wants the wording polished: the facts stay, only the sentences change.
pub fn polish_prompt(markdown: &str) -> String {
    let language = if crate::i18n::korean() { "Korean" } else { "English" };
    format!(
        "Rewrite the wording of this work report so each entry reads as one or two plain sentences a teammate understands. Write in {language}.\n\
Keep every heading, entry, issue key, pull request number and link, state, count and the order exactly as they are. Don't add entries, guesses or praise, and don't drop anything.\n\
Answer with the whole report in Markdown and nothing else.\n\n{markdown}"
    )
}

/// The report out of an agent's reply, without a code fence around it. None when the reply lost the report's structure.
pub fn polished(reply: &str, original: &str) -> Option<String> {
    let text = reply.trim();
    let text = text.strip_prefix("```markdown").or_else(|| text.strip_prefix("```md")).or_else(|| text.strip_prefix("```")).map(|t| t.trim_end_matches("```")).unwrap_or(text).trim();
    let headings = |s: &str| s.lines().filter(|l| l.starts_with('#')).count();
    let entries = |s: &str| s.lines().filter(|l| l.starts_with("- ")).count();
    (text.starts_with("# ") && headings(text) == headings(original) && entries(text) == entries(original)).then(|| format!("{text}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{CommitInfo, PrInfo, SessionPrompt, SessionPrompts, ThreadKind, ThreadSession, WorkThread};
    use crate::term_agent::TermAgentState;

    const MON: i64 = 1_796_601_600_000; // Monday 2026-12-07 00:00 UTC
    const HOUR: i64 = 3_600_000;

    fn pr(number: u64, title: &str, state: PrState, at_ms: i64, body: Option<&str>) -> PrInfo {
        PrInfo { number, title: title.into(), url: format!("https://github.com/acme/orders-api/pull/{number}"), state, branch: format!("mina/eng-41-{number}"), at_ms, body: body.map(str::to_string) }
    }

    fn commit(sha: &str, subject: &str, at_ms: i64, files: &[&str]) -> CommitInfo {
        CommitInfo { sha: format!("{sha}00000000"), parents: vec!["p".into()], subject: subject.into(), body: String::new(), author: "mina".into(), at_ms, files: files.iter().map(|f| f.to_string()).collect() }
    }

    fn thread(id: &str, key: Option<&str>, title: &str, state: ThreadState, prs: Vec<PrInfo>, commits: Vec<CommitInfo>) -> ThreadDetail {
        let updated = commits.iter().map(|c| c.at_ms).chain(prs.iter().map(|p| p.at_ms)).max().unwrap_or(0);
        ThreadDetail {
            thread: WorkThread {
                id: id.into(),
                kind: if key.is_some() { ThreadKind::Issue } else { ThreadKind::Branch },
                title: title.into(),
                issue_key: key.map(str::to_string),
                issue_url: None,
                branches: vec!["mina/eng-41-retry".into()],
                state,
                sessions: Vec::new(),
                prs,
                commits: commits.len() as u32,
                areas: Vec::new(),
                files: 0,
                started_ms: MON,
                updated_ms: updated,
                adopted: None,
            },
            commits,
            prompts: Vec::new(),
            timeline: Vec::new(),
        }
    }

    fn orders() -> RepoWork {
        let export = thread(
            "issue:ENG-41",
            Some("ENG-41"),
            "Bulk export of orders",
            ThreadState::InReview,
            vec![
                pr(11, "Bulk export of orders", PrState::Merged, MON + 30 * HOUR, Some("## What changes\n\nOrders can be exported as CSV from a new route. The column order is fixed.\n\n## How it was checked\n- [x] tests\n")),
                pr(12, "Export filters (ENG-41)", PrState::Merged, MON + 50 * HOUR, None),
                pr(14, "Retry failed exports", PrState::Open, MON + 60 * HOUR, None),
            ],
            vec![
                commit("aaaa1111", "export orders as csv", MON + 20 * HOUR, &["app/orders/export.py", "app/orders/router.py"]),
                commit("bbbb2222", "filter the export by status", MON + 40 * HOUR, &["app/orders/export.py", "docs/orders.md"]),
                commit("cccc3333", "retry a failed export", MON + 58 * HOUR, &["app/orders/retry.py", "tests/orders/test_retry.py"]),
                commit("dddd4444", "older work", MON - 30 * HOUR, &["app/old.py"]),
            ],
        );
        let rounding = thread("issue:ENG-52", Some("ENG-52"), "fix: round order totals", ThreadState::Merged, vec![pr(13, "fix: round order totals (ENG-52)", PrState::Merged, MON - 3 * HOUR, None)], vec![commit("eeee5555", "fix: round order totals (ENG-52) (#13)", MON - 3 * HOUR, &["app/orders/models.py"])]);
        let mut main = thread("branch:main", None, "Straight on main", ThreadState::Merged, Vec::new(), vec![commit("ffff6666", "chore: bump ruff", MON + 10 * HOUR, &["pyproject.toml"])]);
        main.thread.branches = vec!["main".into()];
        let mut local = thread("branch:spike/cache", None, "try a cache for totals", ThreadState::Local, Vec::new(), vec![commit("9999aaaa", "try a cache for totals", MON + 70 * HOUR, &["app/orders/cache.py"])]);
        local.thread.branches = vec!["spike/cache".into()];
        local.prompts = vec![SessionPrompts { session: "s".into(), prompts: vec![SessionPrompt { at_ms: Some(MON + 69 * HOUR), title: "Would a cache for order totals help?".into(), text: String::new() }] }];
        local.thread.sessions = vec![ThreadSession { id: "s".into(), agent: "claude_code".into(), title: "Would a cache for order totals help?".into(), branch: None, worktree: String::new(), started_ms: MON + 69 * HOUR, ended_ms: MON + 70 * HOUR, state: TermAgentState::Done, live: false, detail: None, prompts: 1, files: 1, commits: Vec::new(), backfilled: false }];
        let watch = vec![PrWatch { number: 14, title: "Retry failed exports".into(), checks: vec![crate::ci::CiCheck { name: "unit".into(), state: crate::CheckState::Fail, ..Default::default() }], ..Default::default() }.settle()];
        RepoWork { name: "orders-api".into(), threads: vec![export, rounding, main, local], features: Vec::new(), watch, collected: true, me: None }
    }

    fn week(repos: &[RepoWork], template: &ReportTemplate) -> Report {
        build(&Inputs { repos, range: range(Period::ThisWeek, MON + 4 * DAY_MS, 0, None), template, now_ms: MON + 4 * DAY_MS, offset_ms: 0 })
    }

    #[test]
    fn a_week_is_done_in_progress_and_next_grouped_by_issue() {
        let r = week(&[orders()], &ReportTemplate::default());
        assert_eq!(r.done.iter().map(|i| (i.key.as_str(), i.prs.iter().map(|p| p.number).collect::<Vec<_>>())).collect::<Vec<_>>(), vec![("ENG-41", vec![11, 12]), ("", vec![])]);
        assert_eq!(r.done[0].summary, "Orders can be exported as CSV from a new route. The column order is fixed. 3 commits, 5 files in app/orders and docs.");
        assert_eq!(r.done[1].summary, "chore: bump ruff. 1 commit, 1 file.");
        assert_eq!(r.doing.iter().map(|i| (i.key.as_str(), i.title.as_str())).collect::<Vec<_>>(), vec![("spike/cache", "try a cache for totals"), ("ENG-41", "Retry failed exports")]);
        assert_eq!(r.doing[0].summary, "Would a cache for order totals help? 1 commit, 1 file in app/orders.");
        assert_eq!(r.next.iter().map(|n| (n.key.as_str(), n.why.as_str())).collect::<Vec<_>>(), vec![("ENG-41", "#14 is open and its checks fail (unit)."), ("spike/cache", "Commits on spike/cache aren't in a pull request yet.")]);
        assert_eq!((r.numbers.prs_merged, r.numbers.prs_open, r.numbers.commits, r.numbers.files, r.numbers.sessions), (2, 1, 5, 7, 1), "last week's rounding fix and older commits are left out");
        assert_eq!(r.numbers.areas[0], AreaCount { dir: "app/orders".into(), files: 4 });
        assert_eq!(r.title, "Work report · Dec 7 – Dec 11");
        assert!(!r.empty);
    }

    #[test]
    fn it_reads_as_markdown_and_as_plain_text() {
        let r = week(&[orders()], &ReportTemplate::default());
        assert!(r.markdown.starts_with("# Work report · Dec 7 – Dec 11\n\n**orders-api** · **2 pull requests merged · 1 open · 5 commits · 7 files · app/orders, docs, tests/orders**\n\n## Done\n\n"), "{}", r.markdown);
        for part in [
            "## Done\n\n- **ENG-41 Bulk export of orders** — Orders can be exported as CSV from a new route. The column order is fixed. 3 commits, 5 files in app/orders and docs.\n  - [#11](https://github.com/acme/orders-api/pull/11) Bulk export of orders (merged)\n  - [#12](https://github.com/acme/orders-api/pull/12) Export filters (ENG-41) (merged)\n",
            "## In progress\n\n",
            "- **ENG-41 Retry failed exports**\n  - [#14](https://github.com/acme/orders-api/pull/14) Retry failed exports (open)\n",
            "## Next\n\n- **ENG-41 Retry failed exports**: #14 is open and its checks fail (unit).\n",
        ] {
            assert!(r.markdown.contains(part), "missing {part:?} in:\n{}", r.markdown);
        }
        assert!(!r.markdown.contains("`aaaa1111`"), "commits are listed only when the template asks");
        assert!(r.text.starts_with("Work report · Dec 7 – Dec 11\n============================\n\norders-api · 2 pull requests merged"), "{}", r.text);
        assert!(r.text.contains("Done\n----\n- ENG-41 Bulk export of orders — Orders can be exported") && r.text.contains("  - #11 Bulk export of orders (merged)") && !r.text.contains("**") && !r.text.contains("]("), "{}", r.text);
    }

    #[test]
    fn a_template_renames_headings_groups_by_area_or_day_and_lists_commits() {
        let by_area = ReportTemplate { done: "Shipped".into(), group_by: GroupBy::Area, commits: true, ..Default::default() };
        let r = week(&[orders()], &by_area);
        assert!(r.markdown.contains("## Shipped\n\n### app/orders\n\n- **ENG-41 Bulk export of orders**"), "{}", r.markdown);
        assert!(r.markdown.contains("### Other\n\n- **Straight on main**"), "{}", r.markdown);
        assert!(r.markdown.contains("  - `ffff6666` chore: bump ruff\n"), "{}", r.markdown);
        let by_day = week(&[orders()], &ReportTemplate { group_by: GroupBy::Day, ..Default::default() });
        assert!(by_day.markdown.contains("### Wed, Dec 9\n\n- **ENG-41 Bulk export of orders**") && by_day.markdown.contains("### Mon, Dec 7\n\n- **Straight on main**"), "{}", by_day.markdown);
        assert_eq!(headings(&ReportTemplate::default()), ("Done".into(), "In progress".into(), "Next".into()));
        crate::i18n::in_language(true, || {
            let ko = week(&[orders()], &ReportTemplate::default());
            assert!(ko.markdown.starts_with("# 작업 보고 · 12월 7일 – 12월 11일") && ko.markdown.contains("## 한 일") && ko.markdown.contains("## 할 일") && ko.markdown.contains("(병합됨)"), "{}", ko.markdown);
        });
    }

    #[test]
    fn a_report_groups_by_the_trackers_cycle_or_project_when_they_are_known() {
        let places: Places = [("ENG-41".to_string(), IssuePlace { cycle: Some("Cycle 12".into()), project: Some("Exports".into()) })].into();
        let by_cycle = ReportTemplate { group_by: GroupBy::Cycle, ..Default::default() };
        let mut r = week(&[orders()], &by_cycle);
        assert!(!r.markdown.contains("###"), "{}", r.markdown);
        regroup(&mut r, &by_cycle, 0, &places);
        assert!(r.markdown.contains("### Cycle 12\n\n- **ENG-41 Bulk export of orders**") && r.markdown.contains("### No cycle\n\n- **Straight on main**"), "{}", r.markdown);
        assert!(r.text.contains("Cycle 12\n- ENG-41 Bulk export of orders"), "{}", r.text);
        let by_project = ReportTemplate { group_by: GroupBy::Project, ..Default::default() };
        regroup(&mut r, &by_project, 0, &places);
        assert!(r.markdown.contains("### Exports\n\n- **ENG-41 Bulk export of orders**") && r.markdown.contains("### No project\n\n"), "{}", r.markdown);
    }

    #[test]
    fn features_and_collected_threads_are_in_one_report_once() {
        let mut repo = orders();
        repo.features = vec![
            FeatureWork {
                id: Some(FeatureId::from_number(3)),
                title: "Show the tax line".into(),
                summary: "The cart shows the tax as its own line.\n\nMore detail nobody needs.".into(),
                pr: Some(ReportPr { number: 21, title: "FEAT-3: Show the tax line".into(), state: PrState::Merged, url: "https://github.com/acme/orders-api/pull/21".into() }),
                landed_ms: Some(MON + 2 * DAY_MS),
                started_ms: MON + DAY_MS,
                updated_ms: MON + 2 * DAY_MS,
                files: vec!["app/cart/tax.py".into()],
                ..Default::default()
            },
            FeatureWork { id: Some(FeatureId::from_number(4)), title: "Retry failed exports with a backoff".into(), summary: "Three tries, then give up.".into(), started_ms: MON + 3 * DAY_MS, updated_ms: MON + 3 * DAY_MS, waiting: Some("Approve the spec".into()), adopted_thread: Some("issue:ENG-41".into()), ..Default::default() },
            FeatureWork { id: Some(FeatureId::from_number(1)), title: "Old feature".into(), landed_ms: Some(MON - DAY_MS), started_ms: MON - 2 * DAY_MS, updated_ms: MON - DAY_MS, ..Default::default() },
        ];
        repo.threads[0].thread.adopted = Some(FeatureId::from_number(4));
        let r = week(&[repo], &ReportTemplate::default());
        assert_eq!(r.done.iter().map(|i| (i.key.as_str(), i.source)).collect::<Vec<_>>(), vec![("FEAT-3", Source::Native), ("", Source::Collected)]);
        assert_eq!(r.done[0].summary, "The cart shows the tax as its own line. 1 file in app/cart.");
        assert_eq!(r.numbers.prs_merged, 3, "the feature's own pull request and the two of the thread it was made from");
        let adopted = r.doing.iter().find(|i| i.key == "FEAT-4").expect("the adopted thread shows as its feature");
        assert_eq!(adopted.prs.iter().map(|p| p.number).collect::<Vec<_>>(), vec![11, 12, 14], "with the thread's pull requests");
        assert_eq!(adopted.summary, "Orders can be exported as CSV from a new route. The column order is fixed. 3 commits, 5 files in app/orders and docs.", "told by its pull request, not by the note it was adopted with");
        assert!(!r.doing.iter().chain(r.done.iter()).any(|i| i.key == "ENG-41"), "and not a second time as a thread");
        assert_eq!(r.next.iter().find(|n| n.key == "FEAT-4").map(|n| n.why.as_str()), Some("Waiting on you: Approve the spec"));
        assert!(!r.next.iter().any(|n| n.key == "#14"), "its open pull request isn't listed again");
        assert!(!r.done.iter().any(|i| i.key == "FEAT-1"), "what landed before the period is left out");
    }

    #[test]
    fn a_teammates_work_is_left_out_unless_the_template_asks_for_everyone() {
        let mut repo = orders();
        repo.me = Some("mina".into());
        let mut theirs = thread("issue:ENG-60", Some("ENG-60"), "Invoice numbering", ThreadState::Merged, vec![pr(30, "Invoice numbering (ENG-60)", PrState::Merged, MON + 20 * HOUR, None)], vec![commit("7777aaaa", "number invoices", MON + 19 * HOUR, &["app/invoices/number.py"])]);
        theirs.commits[0].author = "bo".into();
        repo.threads.push(theirs);
        let mine = week(std::slice::from_ref(&repo), &ReportTemplate::default());
        assert!(!mine.done.iter().any(|i| i.key == "ENG-60") && mine.numbers.prs_merged == 2, "{:?}", mine.done.iter().map(|i| &i.key).collect::<Vec<_>>());
        assert!(mine.done.iter().any(|i| i.key == "ENG-41"), "your own commits keep a thread in");
        let all = week(&[repo], &ReportTemplate { everyone: true, ..Default::default() });
        assert!(all.done.iter().any(|i| i.key == "ENG-60") && all.numbers.prs_merged == 3);
    }

    #[test]
    fn several_repositories_are_headed_by_name_and_an_idle_week_says_so() {
        let pocket = RepoWork { name: "pocket".into(), ..Default::default() };
        let r = week(&[orders(), pocket.clone()], &ReportTemplate::default());
        assert!(r.markdown.contains("**2 repositories: orders-api, pocket**") && r.markdown.contains("## Done\n\n### orders-api\n\n"), "{}", r.markdown);
        assert_eq!(r.not_collected, vec!["pocket".to_string()]);
        let idle = week(&[pocket], &ReportTemplate::default());
        assert!(idle.empty && idle.done.is_empty() && idle.next.is_empty());
        assert_eq!(idle.markdown, "# Work report · Dec 7 – Dec 11\n\n**pocket**\n\nNothing landed, moved or is open in this period.\n");
    }

    #[test]
    fn periods_are_whole_local_weeks() {
        let seoul = 9 * HOUR;
        let wed = MON + 2 * DAY_MS + 5 * HOUR;
        assert_eq!(range(Period::ThisWeek, wed, seoul, None), Range { from_ms: MON - seoul, to_ms: wed + 1 });
        assert_eq!(range(Period::LastWeek, wed, seoul, None), Range { from_ms: MON - seoul - 7 * DAY_MS, to_ms: MON - seoul });
        assert_eq!(range(Period::SinceLast, wed, 0, Some(MON + HOUR)).from_ms, MON + HOUR);
        assert_eq!(range(Period::SinceLast, wed, 0, None).from_ms, MON, "with no report before, this week");
        assert_eq!(range(Period::Custom { from_ms: 9, to_ms: 3 }, wed, 0, None), Range { from_ms: 3, to_ms: 9 });
        assert_eq!(range(Period::ThisWeek, MON - 1, 0, None).from_ms, MON - 7 * DAY_MS, "Sunday night still belongs to the week before");
    }

    #[test]
    fn a_scheduled_report_is_due_once_a_week_and_catches_up() {
        let monday_nine = MON + 9 * HOUR;
        let mut s = ReportSettings { schedule: ReportSchedule { on: true, ..Default::default() }, ..Default::default() };
        assert!(!due(&ReportSettings::default(), monday_nine, 0), "off unless turned on");
        assert_eq!(last_due(&s.schedule, monday_nine - 1, 0), monday_nine - 7 * DAY_MS);
        assert!(due(&s, monday_nine, 0));
        s.prepared = Some(Prepared { at_ms: monday_nine, from_ms: 0, to_ms: 0, markdown: String::new(), text: String::new() });
        assert!(!due(&s, monday_nine + 3 * DAY_MS, 0), "prepared this week already");
        assert!(due(&s, monday_nine + 9 * DAY_MS, 0), "a Mac that was off on Monday prepares it when it is back");
        assert_eq!(last_due(&s.schedule, monday_nine, 9 * HOUR), monday_nine - 9 * HOUR + 7 * DAY_MS - 7 * DAY_MS);
    }

    #[test]
    fn descriptions_become_a_plain_sentence_or_two() {
        assert_eq!(plain("## What changes\n\n- **Export** uses `csv.writer`. It streams. A third sentence. And a fourth.\n\n## Checked\n- [x] yes"), "Export uses csv.writer. It streams.");
        assert_eq!(plain("<!-- template -->\nCloses #4\n\nAdds a retry"), "Adds a retry");
        assert_eq!(plain("```\ncode\n```\n"), "");
        assert_eq!(plain(&"word ".repeat(100)).chars().count(), SUMMARY_CHARS);
    }

    #[test]
    fn polished_wording_must_keep_the_structure() {
        let original = "# Work report\n\n## Done\n\n- **ENG-41 Export** — Adds an export.\n  - #11 Export (merged)\n";
        let good = "```markdown\n# Work report\n\n## Done\n\n- **ENG-41 Export** — Orders can now be exported.\n  - #11 Export (merged)\n```";
        assert_eq!(polished(good, original).as_deref(), Some("# Work report\n\n## Done\n\n- **ENG-41 Export** — Orders can now be exported.\n  - #11 Export (merged)\n"));
        assert_eq!(polished("Here is your report!\n\n# Work report", original), None);
        assert_eq!(polished("# Work report\n\n## Done\n\n- **ENG-41 Export** — x\n- **ENG-99 Invented** — y\n", original), None);
        assert!(polish_prompt(original).contains("Keep every heading"));
    }
}
