//! Linear inside Threadline: the workspace as it is kept on this Mac, what a repository shows of it, and the rules for changing it.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Issues asked for in one page when everything is read, and when only what changed is.
pub const PAGE_FULL: u32 = 100;
pub const PAGE_CHANGES: u32 = 25;
/// Changes are asked for no more often than this, whoever asks.
pub const POLL_MS: i64 = 20_000;
/// Teams, people, labels and projects are read again after this long.
pub const META_MS: i64 = 10 * 60_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinearStateKind {
    Triage,
    #[default]
    Backlog,
    Unstarted,
    Started,
    Completed,
    Canceled,
}

impl LinearStateKind {
    pub fn parse(s: &str) -> Self {
        match s {
            "triage" => Self::Triage,
            "unstarted" => Self::Unstarted,
            "started" => Self::Started,
            "completed" => Self::Completed,
            "canceled" | "cancelled" | "duplicate" => Self::Canceled,
            _ => Self::Backlog,
        }
    }

    pub fn open(self) -> bool {
        !matches!(self, Self::Completed | Self::Canceled)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearState {
    pub id: String,
    pub name: String,
    pub kind: LinearStateKind,
    pub color: String,
    pub position: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearLabel {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearPerson {
    pub id: String,
    pub name: String,
    /// The short name Linear shows in lists.
    pub handle: String,
    pub email: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearCycle {
    pub id: String,
    pub number: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub starts_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub ends_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearTeam {
    pub id: String,
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub cycles_enabled: bool,
    /// The team estimates its issues.
    #[serde(default)]
    pub estimates: bool,
    #[serde(default)]
    pub active_cycle: Option<String>,
    /// Empty until the team is picked for a repository.
    #[serde(default)]
    pub states: Vec<LinearState>,
    #[serde(default)]
    pub labels: Vec<LinearLabel>,
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub cycles: Vec<LinearCycle>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearProject {
    pub id: String,
    pub name: String,
    pub color: String,
    pub url: String,
    /// Linear's own word for where the project is: planned, started, completed…
    pub status: String,
    pub teams: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearIssue {
    pub id: String,
    /// `ABC-123`.
    pub key: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    /// 0 none, 1 urgent, 2 high, 3 medium, 4 low: Linear's own numbers.
    pub priority: u8,
    #[serde(default)]
    pub estimate: Option<f64>,
    pub sort_order: f64,
    /// The branch name Linear suggests for the issue.
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub due: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub done_ms: Option<i64>,
    #[serde(default)]
    pub archived: bool,
    pub state: String,
    pub team: String,
    #[serde(default)]
    pub assignee: Option<String>,
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub cycle: Option<String>,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub parent: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearComment {
    pub id: String,
    pub body: String,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub url: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_ms: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub edited_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinearRelationKind {
    Blocks,
    BlockedBy,
    Related,
    Duplicate,
    DuplicatedBy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearRelation {
    pub id: String,
    pub kind: LinearRelationKind,
    /// The other issue.
    pub issue: String,
    pub key: String,
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearAttachment {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    pub url: String,
    /// Where it came from, in Linear's word: `github`, `slack`, `figma`… or empty for a plain link.
    #[serde(default)]
    pub source: String,
}

/// One thing that happened to an issue, as Linear's history tells it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearEvent {
    pub id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    #[serde(default)]
    pub actor: Option<String>,
    pub change: LinearChange,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinearChange {
    State { from: Option<String>, to: Option<String> },
    Assignee { from: Option<String>, to: Option<String> },
    Priority { from: Option<u8>, to: Option<u8> },
    Title { from: Option<String>, to: Option<String> },
    Estimate { from: Option<f64>, to: Option<f64> },
    Cycle { from: Option<String>, to: Option<String> },
    Project { from: Option<String>, to: Option<String> },
    Labels { added: Vec<String>, removed: Vec<String> },
    Description,
}

/// An issue opened as a page: what the list keeps, plus everything read only when it is opened.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearIssuePage {
    pub issue: LinearIssue,
    pub description: String,
    pub comments: Vec<LinearComment>,
    pub relations: Vec<LinearRelation>,
    pub attachments: Vec<LinearAttachment>,
    pub events: Vec<LinearEvent>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub team: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub priority: Option<u8>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
}

/// A field an edit can empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinearField {
    Assignee,
    Cycle,
    Project,
    Estimate,
    Parent,
    Due,
}

/// What to change on an issue; a field left out stays as it is, and `clear` empties the ones it names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub priority: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub assignee: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cycle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub estimate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub due: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub clear: Option<Vec<LinearField>>,
}

impl LinearPatch {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// The patch as Linear's `IssueUpdateInput`.
    pub fn input(&self) -> serde_json::Value {
        let mut o = serde_json::Map::new();
        let mut put = |k: &str, v: serde_json::Value| {
            o.insert(k.into(), v);
        };
        if let Some(v) = &self.title {
            put("title", v.clone().into());
        }
        if let Some(v) = &self.description {
            put("description", v.clone().into());
        }
        if let Some(v) = &self.state {
            put("stateId", v.clone().into());
        }
        if let Some(v) = self.priority {
            put("priority", v.into());
        }
        if let Some(v) = &self.labels {
            put("labelIds", v.clone().into());
        }
        if let Some(v) = &self.assignee {
            put("assigneeId", v.clone().into());
        }
        if let Some(v) = &self.cycle {
            put("cycleId", v.clone().into());
        }
        if let Some(v) = &self.project {
            put("projectId", v.clone().into());
        }
        if let Some(v) = self.estimate {
            put("estimate", (v.round() as i64).into());
        }
        if let Some(v) = &self.parent {
            put("parentId", v.clone().into());
        }
        if let Some(v) = &self.due {
            put("dueDate", v.clone().into());
        }
        for f in self.clear.iter().flatten() {
            let k = match f {
                LinearField::Assignee => "assigneeId",
                LinearField::Cycle => "cycleId",
                LinearField::Project => "projectId",
                LinearField::Estimate => "estimate",
                LinearField::Parent => "parentId",
                LinearField::Due => "dueDate",
            };
            put(k, serde_json::Value::Null);
        }
        o.into()
    }
}

/// A new issue. Only the team and the title are needed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearDraft {
    pub team: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub template: Option<String>,
    /// Everything else the issue starts with; its own title is ignored.
    #[serde(default)]
    pub fields: LinearPatch,
}

impl LinearDraft {
    pub fn input(&self) -> serde_json::Value {
        let mut v = self.fields.input();
        v["teamId"] = self.team.clone().into();
        v["title"] = self.title.clone().into();
        if let Some(t) = &self.template {
            v["templateId"] = t.clone().into();
        }
        v
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinearLink {
    #[default]
    NotConnected,
    Connected,
    /// A key is saved but Linear turned it down.
    Revoked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinearProblemKind {
    NotConnected,
    Revoked,
    RateLimited,
    /// Linear couldn't be reached.
    Offline,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearProblem {
    pub kind: LinearProblemKind,
    pub message: String,
    /// Seconds until Linear takes requests again.
    #[serde(default)]
    pub retry_after: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearWorkspace {
    pub name: String,
    /// The workspace's name in Linear's addresses.
    pub url_key: String,
    /// The person the key belongs to.
    pub me: String,
}

/// Everything read from Linear, kept in app data so the list is there before the network is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LinearCache {
    #[serde(default)]
    pub workspace: Option<LinearWorkspace>,
    #[serde(default)]
    pub people: Vec<LinearPerson>,
    #[serde(default)]
    pub teams: Vec<LinearTeam>,
    /// Labels that belong to the workspace, not to one team.
    #[serde(default)]
    pub labels: Vec<LinearLabel>,
    #[serde(default)]
    pub projects: Vec<LinearProject>,
    #[serde(default)]
    pub issues: BTreeMap<String, LinearIssue>,
    /// Per team: the newest `updatedAt` read so far, as Linear wrote it.
    #[serde(default)]
    pub cursors: BTreeMap<String, String>,
    /// The workspace has Linear's own GitHub integration, which may already move issues on pull requests.
    #[serde(default)]
    pub github: bool,
    #[serde(default)]
    pub meta_ms: i64,
    #[serde(default)]
    pub synced_ms: Option<i64>,
}

/// One issue as a page of results gave it: the issue, the time Linear changed it last and whether it is gone for good.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearRead {
    pub issue: LinearIssue,
    pub updated_at: String,
    pub trashed: bool,
}

impl LinearCache {
    /// Folds a page of changed issues in and moves the team's cursor to the newest change seen. Returns how many issues changed.
    pub fn merge(&mut self, team: &str, page: Vec<LinearRead>) -> usize {
        let mut changed = 0;
        for read in page {
            if self.cursors.get(team).is_none_or(|c| read.updated_at.as_str() > c.as_str()) {
                self.cursors.insert(team.to_string(), read.updated_at.clone());
            }
            if read.trashed {
                changed += usize::from(self.issues.remove(&read.issue.id).is_some());
            } else if self.issues.get(&read.issue.id) != Some(&read.issue) {
                self.issues.insert(read.issue.id.clone(), read.issue);
                changed += 1;
            }
        }
        changed
    }

    /// Puts one issue in as a write returned it, without touching any cursor: the next read of changes brings it again and finds it equal.
    pub fn put(&mut self, issue: LinearIssue) {
        self.issues.insert(issue.id.clone(), issue);
    }

    /// Drops what belongs to teams no repository shows any more.
    pub fn keep_teams(&mut self, teams: &[String]) {
        self.issues.retain(|_, i| teams.contains(&i.team));
        self.cursors.retain(|t, _| teams.contains(t));
    }

    pub fn team(&self, id: &str) -> Option<&LinearTeam> {
        self.teams.iter().find(|t| t.id == id)
    }

    /// An issue by its id or its key, whatever the case.
    pub fn find(&self, id_or_key: &str) -> Option<&LinearIssue> {
        self.issues.get(id_or_key).or_else(|| self.issues.values().find(|i| i.key.eq_ignore_ascii_case(id_or_key)))
    }
}

/// Status moves Threadline makes for a team by itself. Both are off until the person turns them on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearAuto {
    /// A pull request for the issue was opened: move it to the team's review status.
    #[serde(default)]
    pub on_pr_open: bool,
    /// Every pull request for the issue merged: move it to the team's done status.
    #[serde(default)]
    pub on_merge: bool,
}

impl LinearAuto {
    pub fn any(&self) -> bool {
        self.on_pr_open || self.on_merge
    }
}

/// What the work on an issue says about it, strongest last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinearSignal {
    PrOpen,
    Merged,
}

impl LinearSignal {
    /// The signal a set of pull requests gives: open while any is open, merged once at least one merged and none is open. Drafts and closed ones say nothing.
    pub fn of(states: impl IntoIterator<Item = crate::capture::PrState>) -> Option<Self> {
        use crate::capture::PrState;
        let (mut open, mut merged) = (false, false);
        for s in states {
            match s {
                PrState::Open => open = true,
                PrState::Merged => merged = true,
                PrState::Draft | PrState::Closed => {}
            }
        }
        if open {
            Some(Self::PrOpen)
        } else {
            merged.then_some(Self::Merged)
        }
    }
}

/// A status move Threadline made by itself, kept so the person can see what happened and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearAutoMove {
    pub key: String,
    pub title: String,
    /// The status it was moved to, by name.
    pub to: String,
    pub signal: LinearSignal,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

impl LinearTeam {
    /// Where an issue goes when its pull request opens: a started status named for review, else the last started one.
    pub fn review_state(&self) -> Option<&LinearState> {
        let started = || self.states.iter().filter(|s| s.kind == LinearStateKind::Started);
        started().find(|s| s.name.to_lowercase().contains("review")).or_else(|| started().max_by(|a, b| a.position.total_cmp(&b.position)))
    }

    /// Where an issue goes when its work merged: the first completed status.
    pub fn done_state(&self) -> Option<&LinearState> {
        self.states.iter().filter(|s| s.kind == LinearStateKind::Completed).min_by(|a, b| a.position.total_cmp(&b.position))
    }
}

/// The status to move an issue to for a signal, or none: the move is switched off, was already made for this signal or a stronger one
/// (so a person who moved the issue back is not fought), the issue is closed, or it is already there or further along.
pub fn auto_move(auto: &LinearAuto, team: &LinearTeam, issue: &LinearIssue, signal: LinearSignal, applied: Option<LinearSignal>) -> Option<String> {
    if applied.is_some_and(|a| a >= signal) {
        return None;
    }
    let (on, target) = match signal {
        LinearSignal::PrOpen => (auto.on_pr_open, team.review_state()),
        LinearSignal::Merged => (auto.on_merge, team.done_state()),
    };
    let target = target.filter(|_| on)?;
    let now = team.states.iter().find(|s| s.id == issue.state)?;
    if !now.kind.open() || (target.kind, target.position) <= (now.kind, now.position) {
        return None;
    }
    Some(target.id.clone())
}

/// What a repository keeps about Linear on this Mac.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearRepo {
    /// The teams whose issues this repository shows.
    #[serde(default)]
    pub teams: Vec<String>,
    /// Per team: the status moves Threadline makes by itself.
    #[serde(default)]
    pub auto: BTreeMap<String, LinearAuto>,
    /// Per issue: the last signal acted on, or seen when a move was switched on.
    #[serde(default)]
    pub applied: BTreeMap<String, LinearSignal>,
    /// The latest moves Threadline made by itself, newest first.
    #[serde(default)]
    pub moves: Vec<LinearAutoMove>,
}

/// Linear as a repository's Issues screen shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinearView {
    pub link: LinearLink,
    pub workspace: Option<LinearWorkspace>,
    pub people: Vec<LinearPerson>,
    /// Every team in the workspace; the picked ones carry their states, labels, members and cycles.
    pub teams: Vec<LinearTeam>,
    pub picked: Vec<String>,
    pub labels: Vec<LinearLabel>,
    pub projects: Vec<LinearProject>,
    /// The picked teams' issues.
    pub issues: Vec<LinearIssue>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub synced_ms: Option<i64>,
    pub syncing: bool,
    pub problem: Option<LinearProblem>,
    /// The workspace has Linear's own GitHub integration.
    pub github: bool,
    /// Per team: the status moves Threadline makes by itself. A team not named has none.
    pub auto: BTreeMap<String, LinearAuto>,
    /// The latest moves Threadline made by itself, newest first.
    pub moves: Vec<LinearAutoMove>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(id: &str, at: &str, title: &str) -> LinearRead {
        LinearRead { issue: LinearIssue { id: id.into(), key: format!("ABC-{id}"), title: title.into(), team: "t1".into(), ..Default::default() }, updated_at: at.into(), trashed: false }
    }

    #[test]
    fn a_page_of_changes_moves_the_cursor_and_counts_only_what_changed() {
        let mut cache = LinearCache::default();
        assert_eq!(cache.merge("t1", vec![read("1", "2026-12-01T10:00:00.000Z", "One"), read("2", "2026-12-01T09:00:00.000Z", "Two")]), 2);
        assert_eq!(cache.cursors["t1"], "2026-12-01T10:00:00.000Z");
        assert_eq!(cache.merge("t1", vec![read("1", "2026-12-01T10:00:00.000Z", "One")]), 0);
        assert_eq!(cache.merge("t1", vec![read("2", "2026-12-02T08:00:00.000Z", "Two, renamed")]), 1);
        assert_eq!(cache.cursors["t1"], "2026-12-02T08:00:00.000Z");
        assert_eq!(cache.issues["2"].title, "Two, renamed");
    }

    #[test]
    fn a_trashed_issue_leaves_the_cache_and_still_moves_the_cursor() {
        let mut cache = LinearCache::default();
        cache.merge("t1", vec![read("1", "2026-12-01T10:00:00.000Z", "One")]);
        let gone = LinearRead { trashed: true, ..read("1", "2026-12-03T10:00:00.000Z", "One") };
        assert_eq!(cache.merge("t1", vec![gone]), 1);
        assert!(cache.issues.is_empty());
        assert_eq!(cache.cursors["t1"], "2026-12-03T10:00:00.000Z");
    }

    #[test]
    fn each_team_has_its_own_cursor_and_unpicked_teams_are_dropped() {
        let mut cache = LinearCache::default();
        cache.merge("t1", vec![read("1", "2026-12-01T10:00:00.000Z", "One")]);
        let mut other = read("9", "2026-11-01T10:00:00.000Z", "Nine");
        other.issue.team = "t2".into();
        cache.merge("t2", vec![other]);
        assert_eq!(cache.cursors.len(), 2);
        cache.keep_teams(&["t2".to_string()]);
        assert_eq!(cache.issues.keys().collect::<Vec<_>>(), ["9"]);
        assert_eq!(cache.cursors.keys().collect::<Vec<_>>(), ["t2"]);
        assert_eq!(cache.find("abc-9").map(|i| i.id.as_str()), Some("9"));
    }

    #[test]
    fn a_patch_names_only_what_it_changes_and_nulls_what_it_clears() {
        let patch = LinearPatch { state: Some("s2".into()), priority: Some(2), estimate: Some(3.0), clear: Some(vec![LinearField::Assignee, LinearField::Cycle]), ..Default::default() };
        assert_eq!(patch.input(), serde_json::json!({ "stateId": "s2", "priority": 2, "estimate": 3, "assigneeId": null, "cycleId": null }));
        assert!(LinearPatch::default().is_empty());
        let draft = LinearDraft { team: "t1".into(), title: "New".into(), template: None, fields: LinearPatch { labels: Some(vec!["l1".into()]), ..Default::default() } };
        assert_eq!(draft.input(), serde_json::json!({ "teamId": "t1", "title": "New", "labelIds": ["l1"] }));
    }

    fn team() -> LinearTeam {
        let state = |id: &str, name: &str, kind, position| LinearState { id: id.into(), name: name.into(), kind, color: String::new(), position };
        LinearTeam {
            id: "t1".into(),
            states: vec![
                state("back", "Backlog", LinearStateKind::Backlog, 0.0),
                state("todo", "Todo", LinearStateKind::Unstarted, 1.0),
                state("prog", "In Progress", LinearStateKind::Started, 2.0),
                state("review", "In Review", LinearStateKind::Started, 3.0),
                state("done", "Done", LinearStateKind::Completed, 4.0),
                state("shipped", "Shipped", LinearStateKind::Completed, 5.0),
                state("cancel", "Canceled", LinearStateKind::Canceled, 6.0),
            ],
            ..Default::default()
        }
    }

    fn at(state: &str) -> LinearIssue {
        LinearIssue { id: "1".into(), state: state.into(), team: "t1".into(), ..Default::default() }
    }

    const BOTH: LinearAuto = LinearAuto { on_pr_open: true, on_merge: true };

    #[test]
    fn nothing_moves_until_the_person_turns_a_move_on() {
        let team = team();
        assert_eq!(auto_move(&LinearAuto::default(), &team, &at("todo"), LinearSignal::PrOpen, None), None);
        assert_eq!(auto_move(&LinearAuto { on_merge: true, ..Default::default() }, &team, &at("todo"), LinearSignal::PrOpen, None), None);
        assert_eq!(auto_move(&LinearAuto { on_pr_open: true, ..Default::default() }, &team, &at("review"), LinearSignal::Merged, None), None);
    }

    #[test]
    fn an_opened_pull_request_moves_to_review_and_a_merge_to_done() {
        let team = team();
        assert_eq!(auto_move(&BOTH, &team, &at("todo"), LinearSignal::PrOpen, None).as_deref(), Some("review"));
        assert_eq!(auto_move(&BOTH, &team, &at("prog"), LinearSignal::PrOpen, None).as_deref(), Some("review"));
        assert_eq!(auto_move(&BOTH, &team, &at("review"), LinearSignal::Merged, Some(LinearSignal::PrOpen)).as_deref(), Some("done"));
        assert_eq!(auto_move(&BOTH, &team, &at("back"), LinearSignal::Merged, None).as_deref(), Some("done"));
    }

    #[test]
    fn an_issue_is_never_moved_backwards_or_out_of_a_closed_status() {
        let team = team();
        assert_eq!(auto_move(&BOTH, &team, &at("review"), LinearSignal::PrOpen, None), None);
        assert_eq!(auto_move(&BOTH, &team, &at("done"), LinearSignal::PrOpen, None), None);
        assert_eq!(auto_move(&BOTH, &team, &at("shipped"), LinearSignal::Merged, None), None);
        assert_eq!(auto_move(&BOTH, &team, &at("cancel"), LinearSignal::Merged, None), None);
        assert_eq!(auto_move(&BOTH, &team, &at("gone"), LinearSignal::Merged, None), None);
    }

    #[test]
    fn a_move_is_made_once_so_a_person_who_moves_it_back_is_not_fought() {
        let team = team();
        assert_eq!(auto_move(&BOTH, &team, &at("todo"), LinearSignal::PrOpen, Some(LinearSignal::PrOpen)), None);
        assert_eq!(auto_move(&BOTH, &team, &at("prog"), LinearSignal::Merged, Some(LinearSignal::Merged)), None);
        assert_eq!(auto_move(&BOTH, &team, &at("todo"), LinearSignal::PrOpen, Some(LinearSignal::Merged)), None);
    }

    #[test]
    fn a_team_without_a_review_status_uses_its_last_started_one() {
        let mut team = team();
        team.states.retain(|s| s.id != "review");
        assert_eq!(auto_move(&BOTH, &team, &at("todo"), LinearSignal::PrOpen, None).as_deref(), Some("prog"));
        assert_eq!(auto_move(&BOTH, &team, &at("prog"), LinearSignal::PrOpen, None), None);
        team.states.retain(|s| s.kind != LinearStateKind::Completed);
        assert_eq!(auto_move(&BOTH, &team, &at("prog"), LinearSignal::Merged, None), None);
    }

    #[test]
    fn pull_requests_say_open_while_any_is_open_and_merged_only_when_none_is() {
        use crate::capture::PrState::{Closed, Draft, Merged, Open};
        assert_eq!(LinearSignal::of([Merged, Open, Merged]), Some(LinearSignal::PrOpen));
        assert_eq!(LinearSignal::of([Merged, Closed]), Some(LinearSignal::Merged));
        assert_eq!(LinearSignal::of([Draft]), None);
        assert_eq!(LinearSignal::of([Closed]), None);
        assert_eq!(LinearSignal::of([]), None);
    }
}
