use crate::event::{Event, EventKind, FileChange};
use crate::feature::{ChecksView, FeatureView};
use crate::ids::FeatureId;
use crate::orchestration::{worker_view, WorkState};
use serde::{Deserialize, Serialize};

pub const MIN_ATTEMPTS: usize = 2;
pub const MAX_ATTEMPTS: usize = 4;

/// One attempt as it was started: its worker feature, agent and model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AttemptSpec {
    pub feature: FeatureId,
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub model: Option<String>,
}

/// What the person asks for one attempt: an agent (the repository's when left out) and a model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AttemptAgent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub model: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub group: u32,
    pub task: String,
    pub attempts: Vec<AttemptSpec>,
    pub started_ms: i64,
    pub reviewer: Option<FeatureId>,
    pub closed: Option<Closed>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub winner: Option<FeatureId>,
    pub kept: Vec<FeatureId>,
    pub at_ms: i64,
}

impl Group {
    pub fn has(&self, id: &FeatureId) -> bool {
        self.attempts.iter().any(|a| &a.feature == id)
    }
}

/// The lead's attempt groups, oldest first.
pub fn groups(events: &[Event]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for e in events {
        match &e.kind {
            EventKind::AttemptsStarted { group, task, attempts } => out.push(Group {
                group: *group,
                task: task.clone(),
                attempts: attempts.clone(),
                started_ms: e.at_ms,
                reviewer: None,
                closed: None,
            }),
            EventKind::AttemptsReviewStarted { group, reviewer } => {
                if let Some(g) = out.iter_mut().find(|g| g.group == *group) {
                    g.reviewer = Some(reviewer.clone());
                }
            }
            EventKind::AttemptPicked { group, winner, kept } => {
                if let Some(g) = out.iter_mut().find(|g| g.group == *group) {
                    g.closed = Some(Closed { winner: winner.clone(), kept: kept.clone(), at_ms: e.at_ms });
                }
            }
            _ => {}
        }
    }
    out
}

pub fn next_group(events: &[Event]) -> u32 {
    groups(events).iter().map(|g| g.group).max().unwrap_or(0) + 1
}

/// The group still waiting for a pick, if any; a lead has at most one.
pub fn open_group(events: &[Event]) -> Option<Group> {
    groups(events).into_iter().rev().find(|g| g.closed.is_none())
}

/// The model an attempt was started with, wherever it sits in the lead's groups.
pub fn model_of(events: &[Event], feature: &FeatureId) -> Option<String> {
    groups(events).into_iter().flat_map(|g| g.attempts).find(|a| &a.feature == feature).and_then(|a| a.model)
}

/// The attempts whose folders go once the group is settled. The winner's changes already live in the lead, so its folder goes too unless kept.
pub fn to_clean(group: &Group, keep: &[FeatureId]) -> Vec<FeatureId> {
    group.attempts.iter().map(|a| a.feature.clone()).filter(|f| !keep.contains(f)).collect()
}

/// Checks a pick against the group before anything changes.
pub fn check_pick(group: &Group, winner: Option<&FeatureId>, keep: &[FeatureId]) -> Result<(), PickError> {
    if group.closed.is_some() {
        return Err(PickError::Closed);
    }
    if let Some(w) = winner
        && !group.has(w)
    {
        return Err(PickError::NotAnAttempt(w.clone()));
    }
    if let Some(k) = keep.iter().find(|k| !group.has(k)) {
        return Err(PickError::NotAnAttempt(k.clone()));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickError {
    Closed,
    NotAnAttempt(FeatureId),
}

/// What the comparing agent recommends, read from its reply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Recommendation {
    pub pick: FeatureId,
    pub reasons: Vec<String>,
}

#[derive(Deserialize)]
struct RawRecommendation {
    pick: String,
    #[serde(default)]
    reasons: Vec<String>,
}

/// Reads a ```recommend block (`{"pick": "FEAT-5", "reasons": [...]}`) or, failing that, a `Recommend: FEAT-5` line.
pub fn recommendation(text: &str, attempts: &[AttemptSpec]) -> Option<Recommendation> {
    let known = |id: &str| FeatureId::parse(id.trim()).filter(|f| attempts.iter().any(|a| &a.feature == f));
    if let Some(start) = text.find("```recommend") {
        let body = &text[start + "```recommend".len()..];
        let body = body.split("```").next().unwrap_or_default();
        if let Ok(raw) = serde_json::from_str::<RawRecommendation>(body.trim())
            && let Some(pick) = known(&raw.pick)
        {
            let reasons = raw.reasons.into_iter().map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect();
            return Some(Recommendation { pick, reasons });
        }
    }
    text.lines().find_map(|line| {
        let rest = line.trim().trim_start_matches(['*', '-', ' ']).strip_prefix("Recommend:")?;
        let word = rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).find(|w| !w.is_empty())?;
        known(word).map(|pick| Recommendation { pick, reasons: Vec::new() })
    })
}

/// One attempt's facts for the comparing agent.
pub struct ReviewInput<'a> {
    pub attempt: &'a AttemptSpec,
    pub label: String,
    pub folder: Option<String>,
    pub base: Option<String>,
    pub files: &'a [FileChange],
    pub checks: Option<&'a ChecksView>,
    pub state: WorkState,
    pub diff: String,
}

const REVIEW_DIFF_CHARS: usize = 30_000;

/// The task for the read-only agent that compares the attempts.
pub fn review_brief(lead: &FeatureId, title: &str, task: &str, inputs: &[ReviewInput]) -> String {
    let mut lines = vec![
        format!("Several agents built the same task for {lead} ({title}), each in its own folder. Compare their work and recommend the one to keep."),
        String::new(),
        "The task:".into(),
        task.trim().to_string(),
        String::new(),
        "The attempts:".into(),
    ];
    for i in inputs {
        let mut head = format!("- {} by {}", i.attempt.feature, i.label);
        if let Some(m) = &i.attempt.model {
            head.push_str(&format!(" ({m})"));
        }
        head.push_str(&format!(": {}", i.state.as_str()));
        lines.push(head);
        if let (Some(folder), Some(base)) = (&i.folder, &i.base) {
            lines.push(format!("  Folder {folder}; see its changes with `git -C {folder:?} diff {base}` (new files with `git -C {folder:?} status`)."));
        }
        let (added, removed): (u32, u32) = i.files.iter().fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
        lines.push(format!("  {} files, +{added} -{removed}", i.files.len()));
        if let Some(c) = i.checks.filter(|c| !c.running) {
            lines.push(format!("  Checks ({}): {}", c.command, if c.ok == Some(true) { "passed" } else { "failed" }));
        }
        if !i.diff.trim().is_empty() {
            let diff = if i.diff.chars().count() > REVIEW_DIFF_CHARS {
                format!("{}\n… (cut; read the rest in the folder)", i.diff.chars().take(REVIEW_DIFF_CHARS).collect::<String>())
            } else {
                i.diff.trim_end().to_string()
            };
            lines.push(format!("  Its diff:\n```diff\n{diff}\n```"));
        }
    }
    lines.push(String::new());
    lines.push("Read each diff. Judge correctness against the task first, then tests, scope (no unrelated changes), and how simple and readable the code is. Leave every file untouched.".into());
    lines.push("End your reply with this block, naming exactly one attempt and two to four short reasons:".into());
    lines.push("```recommend\n{\"pick\": \"FEAT-n\", \"reasons\": [\"...\", \"...\"]}\n```".into());
    lines.join("\n")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AttemptView {
    pub id: FeatureId,
    pub agent: String,
    pub model: Option<String>,
    pub state: WorkState,
    /// The last thing its agent said, shortened.
    pub said: Option<String>,
    pub question: Option<String>,
    pub files: Vec<FileChange>,
    pub added: u32,
    pub removed: u32,
    pub checks: Option<ChecksView>,
    pub folder: Option<String>,
    pub branch: Option<String>,
    /// Its folder is still on disk.
    pub folder_exists: bool,
    pub winner: bool,
    pub kept: bool,
    /// Its agent's account is at its limit until then.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub limited_until: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewView {
    pub id: FeatureId,
    pub agent: Option<String>,
    pub state: WorkState,
    pub said: Option<String>,
    pub recommendation: Option<Recommendation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AttemptGroupView {
    pub group: u32,
    pub task: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    pub attempts: Vec<AttemptView>,
    pub review: Option<ReviewView>,
    pub closed: bool,
    pub winner: Option<FeatureId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AttemptsView {
    pub lead: FeatureId,
    /// Newest first.
    pub groups: Vec<AttemptGroupView>,
}

impl AttemptGroupView {
    /// Every attempt has settled, so one can be picked.
    pub fn settled(&self) -> bool {
        self.attempts.iter().all(|a| a.state.settled())
    }
}

pub fn attempt_view(spec: &AttemptSpec, f: &FeatureView, events: &[Event], group: &Group) -> AttemptView {
    let w = worker_view(f, events);
    let closed = group.closed.as_ref();
    AttemptView {
        id: f.id.clone(),
        agent: w.agent.unwrap_or_else(|| spec.agent.clone()),
        model: spec.model.clone(),
        state: w.state,
        said: w.said,
        question: w.question,
        files: f.files.clone(),
        added: w.added,
        removed: w.removed,
        checks: f.checks.clone(),
        folder: w.folder,
        branch: w.branch,
        folder_exists: false,
        winner: closed.is_some_and(|c| c.winner.as_ref() == Some(&f.id)),
        kept: f.worktree_kept || closed.is_some_and(|c| c.kept.contains(&f.id)),
        limited_until: None,
    }
}

pub fn review_view(f: &FeatureView, events: &[Event], group: &Group) -> ReviewView {
    let w = worker_view(f, events);
    let full = last_reply(events);
    ReviewView {
        id: f.id.clone(),
        agent: w.agent,
        state: w.state,
        recommendation: full.as_deref().and_then(|t| recommendation(t, &group.attempts)),
        said: full.map(|t| strip_block(&t)).filter(|t| !t.is_empty()),
    }
}

fn last_reply(events: &[Event]) -> Option<String> {
    let mut text = String::new();
    let mut said = None;
    for e in events {
        match &e.kind {
            EventKind::RunStarted { .. } => text.clear(),
            EventKind::AgentText { text: t, .. } => {
                text.push_str(t);
                text.push('\n');
            }
            EventKind::RunFinished { summary, .. } => {
                said = Some(summary.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| text.clone()));
            }
            _ => {}
        }
    }
    said
}

fn strip_block(text: &str) -> String {
    match text.find("```recommend") {
        Some(at) => text[..at].trim().to_string(),
        None => text.trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> FeatureId {
        FeatureId::from_number(n)
    }

    fn ev(seq: i64, kind: EventKind) -> Event {
        Event { seq, feature_id: id(1), at_ms: seq * 10, v: 1, kind }
    }

    fn spec(n: u32, agent: &str) -> AttemptSpec {
        AttemptSpec { feature: id(n), agent: agent.into(), model: None }
    }

    #[test]
    fn groups_track_their_review_and_pick() {
        let events = vec![
            ev(1, EventKind::AttemptsStarted { group: 1, task: "Add coupons".into(), attempts: vec![spec(2, "claude_code"), spec(3, "codex")] }),
            ev(2, EventKind::AttemptsReviewStarted { group: 1, reviewer: id(4) }),
            ev(3, EventKind::AttemptPicked { group: 1, winner: Some(id(3)), kept: vec![id(2)] }),
            ev(4, EventKind::AttemptsStarted { group: 2, task: "Again".into(), attempts: vec![spec(5, "codex"), AttemptSpec { model: Some("o3".into()), ..spec(6, "codex") }] }),
        ];
        let all = groups(&events);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].reviewer, Some(id(4)));
        assert_eq!(all[0].closed.as_ref().and_then(|c| c.winner.clone()), Some(id(3)));
        assert_eq!(open_group(&events).map(|g| g.group), Some(2));
        assert_eq!(next_group(&events), 3);
        assert_eq!(model_of(&events, &id(6)).as_deref(), Some("o3"));
        assert_eq!(model_of(&events, &id(5)), None);
    }

    #[test]
    fn cleanup_spares_only_what_is_kept() {
        let g = Group { group: 1, task: String::new(), attempts: vec![spec(2, "a"), spec(3, "b"), spec(4, "c")], started_ms: 0, reviewer: None, closed: None };
        assert_eq!(to_clean(&g, &[id(3)]), vec![id(2), id(4)]);
        assert_eq!(to_clean(&g, &[]), vec![id(2), id(3), id(4)]);
    }

    #[test]
    fn a_pick_must_name_an_attempt_of_an_open_group() {
        let mut g = Group { group: 1, task: String::new(), attempts: vec![spec(2, "a"), spec(3, "b")], started_ms: 0, reviewer: None, closed: None };
        assert_eq!(check_pick(&g, Some(&id(3)), &[id(2)]), Ok(()));
        assert_eq!(check_pick(&g, None, &[]), Ok(()));
        assert_eq!(check_pick(&g, Some(&id(9)), &[]), Err(PickError::NotAnAttempt(id(9))));
        assert_eq!(check_pick(&g, Some(&id(2)), &[id(7)]), Err(PickError::NotAnAttempt(id(7))));
        g.closed = Some(Closed { winner: None, kept: Vec::new(), at_ms: 0 });
        assert_eq!(check_pick(&g, Some(&id(2)), &[]), Err(PickError::Closed));
    }

    #[test]
    fn reads_the_recommendation_block_or_a_plain_line() {
        let attempts = vec![spec(2, "a"), spec(3, "b")];
        let reply = "FEAT-3 handles empty carts.\n\n```recommend\n{\"pick\": \"FEAT-3\", \"reasons\": [\"Tests pass\", \" \", \"Smaller diff\"]}\n```";
        assert_eq!(recommendation(reply, &attempts), Some(Recommendation { pick: id(3), reasons: vec!["Tests pass".into(), "Smaller diff".into()] }));
        assert_eq!(recommendation("**Recommend: FEAT-2**, it is simpler.", &attempts), Some(Recommendation { pick: id(2), reasons: Vec::new() }));
        assert_eq!(recommendation("```recommend\n{\"pick\": \"FEAT-9\"}\n```", &attempts), None);
        assert_eq!(recommendation("No idea.", &attempts), None);
        assert_eq!(strip_block(reply), "FEAT-3 handles empty carts.");
    }

    #[test]
    fn the_review_brief_lists_each_attempt_and_asks_for_the_block() {
        let files = vec![FileChange { path: "src/cart.ts".into(), added: 12, removed: 3 }];
        let checks = ChecksView { command: "npm test".into(), running: false, ok: Some(false), output: String::new(), duration_ms: 1, at_ms: 0, stale: false };
        let a = AttemptSpec { model: Some("opus".into()), ..spec(2, "claude_code") };
        let b = spec(3, "codex");
        let inputs = vec![
            ReviewInput { attempt: &a, label: "Claude Code".into(), folder: Some("/w/FEAT-2".into()), base: Some("abc".into()), files: &files, checks: Some(&checks), state: WorkState::Done, diff: "+export const coupon = 1;\n".into() },
            ReviewInput { attempt: &b, label: "Codex".into(), folder: None, base: None, files: &[], checks: None, state: WorkState::Failed, diff: String::new() },
        ];
        let text = review_brief(&id(1), "Coupons", "Add coupons", &inputs);
        assert!(text.contains("- FEAT-2 by Claude Code (opus): done"));
        assert!(text.contains("1 files, +12 -3"));
        assert!(text.contains("Checks (npm test): failed"));
        assert!(text.contains("- FEAT-3 by Codex: failed"));
        assert!(text.contains("```diff\n+export const coupon = 1;\n```"));
        assert_eq!(text.matches("```diff").count(), 1);
        assert!(text.contains("```recommend"));
    }
}
