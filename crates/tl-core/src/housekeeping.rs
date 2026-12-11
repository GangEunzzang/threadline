use crate::event::{Event, EventKind, RunPurpose, ShipMethod};
use crate::ids::FeatureId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorktreeInfo {
    pub feature: FeatureId,
    pub title: String,
    pub branch: String,
    pub path: String,
    pub exists: bool,
    pub shipped: bool,
    pub running: bool,
    pub kept: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunRecord {
    pub feature: FeatureId,
    pub title: String,
    pub agent: String,
    pub purpose: RunPurpose,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub duration_ms: Option<u64>,
    pub cost_usd: Option<f64>,
    pub ok: Option<bool>,
}

/// What ended: a build, a design round, checks, a pull request step or a map run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FinishedKind {
    Build,
    Design,
    Checks,
    PrOpened,
    Merged,
    PrChecks,
    MapRun,
}

/// One piece of work that ended in a repository, for reviewing finished work together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Finished {
    /// Stable across calls: the feature and event, or the map run.
    pub key: String,
    pub kind: FinishedKind,
    pub feature: Option<FeatureId>,
    /// The feature's title, or the screen's name for a map run of the repository.
    pub title: String,
    pub ok: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    /// The pull request, when there is one.
    pub url: Option<String>,
    /// Kind-specific: the merge target, failing check names, or passed/total steps.
    pub detail: String,
}

/// The work that ended in one feature's thread, oldest first. CI results repeat per poll, so only the latest per commit counts.
pub fn finished_in(id: &FeatureId, title: &str, events: &[Event]) -> Vec<Finished> {
    let mut purposes: HashMap<String, RunPurpose> = HashMap::new();
    let mut out: Vec<Finished> = Vec::new();
    let mut ci: HashMap<String, usize> = HashMap::new();
    let item = |e: &Event, kind: FinishedKind, ok: bool, url: Option<String>, detail: String| Finished {
        key: format!("{id}#{}", e.seq),
        kind,
        feature: Some(id.clone()),
        title: title.to_string(),
        ok,
        at_ms: e.at_ms,
        url,
        detail,
    };
    let mut pr: Option<String> = None;
    for e in events {
        match &e.kind {
            EventKind::RunStarted { run_id, purpose, .. } => {
                purposes.insert(run_id.to_string(), *purpose);
            }
            EventKind::RunFinished { run_id, ok, .. } if purposes.get(&run_id.to_string()) == Some(&RunPurpose::Build) => {
                out.push(item(e, FinishedKind::Build, *ok, pr.clone(), String::new()));
            }
            EventKind::DesignRoundFinished { variants, .. } => out.push(item(e, FinishedKind::Design, !variants.is_empty(), None, variants.len().to_string())),
            EventKind::ChecksFinished { ok, .. } => out.push(item(e, FinishedKind::Checks, *ok, pr.clone(), String::new())),
            EventKind::Shipped { method: ShipMethod::PullRequest, url, target, .. } => {
                pr = url.clone();
                out.push(item(e, FinishedKind::PrOpened, true, url.clone(), target.clone()));
            }
            EventKind::Shipped { method: ShipMethod::Merge, target, .. } => out.push(item(e, FinishedKind::Merged, true, None, target.clone())),
            EventKind::PrMerged { url } => out.push(item(e, FinishedKind::Merged, true, Some(url.clone()), String::new())),
            EventKind::PrChecks { url, commit, failing } => {
                let next = item(e, FinishedKind::PrChecks, failing.is_empty(), Some(url.clone()), failing.join(", "));
                match ci.get(commit) {
                    Some(&i) if out[i].ok == next.ok && out[i].detail == next.detail => {}
                    Some(&i) => out[i] = next,
                    None => {
                        ci.insert(commit.clone(), out.len());
                        out.push(next);
                    }
                }
            }
            EventKind::ScreenRunFinished { run, name, passed, steps, steps_passed, .. } => out.push(Finished {
                key: format!("map#{run}"),
                ..item(e, FinishedKind::MapRun, *passed, None, format!("{name} · {steps_passed}/{steps}"))
            }),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::RunId;

    fn ev(seq: i64, kind: EventKind) -> Event {
        Event { seq, feature_id: FeatureId::from_number(1), at_ms: seq * 1000, v: 1, kind }
    }

    #[test]
    fn builds_checks_and_pull_requests_end_in_order() {
        let run = RunId::new(&FeatureId::from_number(1), 1);
        let id = FeatureId::from_number(1);
        let events = vec![
            ev(1, EventKind::RunStarted { run_id: run.clone(), agent: "claude".into(), branch: "b".into(), worktree: "w".into(), base: "main".into(), purpose: RunPurpose::Build }),
            ev(2, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 5, cost_usd: None }),
            ev(3, EventKind::ChecksFinished { command: "npm test".into(), ok: false, output: String::new(), duration_ms: 1 }),
            ev(4, EventKind::Shipped { method: ShipMethod::PullRequest, commit: "c".into(), target: "main".into(), url: Some("https://h/pull/7".into()) }),
            ev(5, EventKind::PrChecks { url: "https://h/pull/7".into(), commit: "c".into(), failing: vec!["lint".into()] }),
            ev(6, EventKind::PrChecks { url: "https://h/pull/7".into(), commit: "c".into(), failing: vec!["lint".into()] }),
            ev(7, EventKind::PrChecks { url: "https://h/pull/7".into(), commit: "c".into(), failing: vec![] }),
            ev(8, EventKind::PrMerged { url: "https://h/pull/7".into() }),
        ];
        let got = finished_in(&id, "Cart badge", &events);
        let kinds: Vec<_> = got.iter().map(|f| (f.kind, f.ok)).collect();
        assert_eq!(kinds, vec![(FinishedKind::Build, true), (FinishedKind::Checks, false), (FinishedKind::PrOpened, true), (FinishedKind::PrChecks, true), (FinishedKind::Merged, true)]);
        assert_eq!(got[3].key, "FEAT-1#7");
        assert_eq!(got[0].title, "Cart badge");
    }

    #[test]
    fn spec_and_other_runs_are_not_finished_work() {
        let run = RunId::new(&FeatureId::from_number(1), 1);
        let events = vec![
            ev(1, EventKind::RunStarted { run_id: run.clone(), agent: "claude".into(), branch: "b".into(), worktree: "w".into(), base: "main".into(), purpose: RunPurpose::SpecReview }),
            ev(2, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 5, cost_usd: None }),
        ];
        assert!(finished_in(&FeatureId::from_number(1), "t", &events).is_empty());
    }
}
