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
    /// The model the agent said it used, else the one picked for the run.
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub cached_input_tokens: Option<u64>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub cost_source: Option<crate::cost::CostSource>,
    /// Why tokens or the cost are missing.
    #[serde(default)]
    pub gap: Option<crate::cost::CostGap>,
    /// The run before it for the same step failed, so this one tries again.
    #[serde(default)]
    pub retry: bool,
}

/// A feature has at most one doc draft at a time, so one key tracks it.
const DOCS_RUN: &str = "docs";

/// Agent runs of one feature, oldest first, with what each used and cost. `drafting`: a doc draft is still going.
pub fn runs_in(id: &FeatureId, title: &str, events: &[Event], drafting: bool, prices: &crate::cost::PriceTable) -> Vec<RunRecord> {
    use crate::cost::{CostGap, CostSource};
    let mut out: Vec<RunRecord> = Vec::new();
    let mut open: HashMap<String, usize> = HashMap::new();
    let mut picked: HashMap<String, String> = HashMap::new();
    let record = |agent: &str, purpose: RunPurpose, at_ms: i64| RunRecord {
        feature: id.clone(),
        title: title.to_string(),
        agent: agent.to_string(),
        purpose,
        started_ms: at_ms,
        duration_ms: None,
        cost_usd: None,
        ok: None,
        model: None,
        input_tokens: None,
        cached_input_tokens: None,
        output_tokens: None,
        cost_source: None,
        gap: None,
        retry: false,
    };
    for e in events {
        let at = |run_id: &crate::ids::RunId| open.get(&run_id.to_string()).copied();
        match &e.kind {
            // Accepted doc changes are written by Threadline itself, not an agent.
            EventKind::RunStarted { agent, .. } if agent == "threadline" => {}
            EventKind::RunStarted { run_id, agent, purpose, .. } => {
                open.insert(run_id.to_string(), out.len());
                let mut r = record(agent, *purpose, e.at_ms);
                r.retry = out.iter().rev().find(|p| p.purpose == *purpose).is_some_and(|p| p.ok == Some(false));
                out.push(r);
            }
            EventKind::RunModel { run_id, model } => {
                if let Some(m) = &model.model {
                    picked.insert(run_id.to_string(), m.clone());
                }
            }
            EventKind::AgentContext { run_id, model: Some(m), .. } => {
                if let Some(i) = at(run_id) {
                    out[i].model = Some(m.clone());
                }
            }
            EventKind::AgentUsage { run_id, input_tokens, cached_input_tokens, output_tokens } => {
                if let Some(i) = at(run_id) {
                    let r = &mut out[i];
                    r.input_tokens = Some(r.input_tokens.unwrap_or(0) + input_tokens);
                    r.cached_input_tokens = Some(r.cached_input_tokens.unwrap_or(0) + cached_input_tokens);
                    r.output_tokens = Some(r.output_tokens.unwrap_or(0) + output_tokens);
                }
            }
            EventKind::RunFinished { run_id, ok, duration_ms, cost_usd, .. } => {
                if let Some(i) = at(run_id) {
                    out[i].ok = Some(*ok);
                    out[i].duration_ms = Some(*duration_ms);
                    out[i].cost_usd = *cost_usd;
                }
            }
            EventKind::DocsDraftStarted { agent, .. } => {
                if let Some(i) = open.insert(DOCS_RUN.into(), out.len()) {
                    out[i].ok = Some(false);
                }
                out.push(record(agent, RunPurpose::Docs, e.at_ms));
            }
            EventKind::DocsDrafted { ok, duration_ms, cost_usd, .. } => {
                if let Some(i) = open.remove(DOCS_RUN) {
                    out[i].ok = Some(*ok);
                    out[i].duration_ms = (*duration_ms > 0).then_some(*duration_ms);
                    out[i].cost_usd = *cost_usd;
                }
            }
            _ => {}
        }
    }
    // A draft that was stopped, or lost to a restart, never records its end.
    if let Some(i) = open.remove(DOCS_RUN).filter(|_| !drafting) {
        out[i].ok = Some(false);
    }
    for (run, i) in &open {
        if let (Some(m), Some(r)) = (picked.get(run), out.get_mut(*i))
            && r.model.is_none()
        {
            r.model = Some(m.clone());
        }
    }
    for r in &mut out {
        if r.cost_usd.is_some() {
            r.cost_source = Some(CostSource::Agent);
        } else if let (Some(model), Some(input), Some(output)) = (&r.model, r.input_tokens, r.output_tokens) {
            r.cost_usd = prices.estimate(model, input, r.cached_input_tokens.unwrap_or(0), output);
            r.cost_source = r.cost_usd.map(|_| CostSource::Table);
        }
        r.gap = if r.ok.is_none() {
            Some(CostGap::Running)
        } else if r.output_tokens.is_none() && r.cost_usd.is_none() {
            Some(if crate::cost::reports_tokens(&r.agent) { CostGap::Ended } else { CostGap::NoTokens })
        } else if r.cost_usd.is_none() {
            Some(CostGap::NoPrice)
        } else {
            None
        };
    }
    out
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
    fn runs_add_up_tokens_and_price_them() {
        use crate::cost::{CostGap, CostSource, PriceTable};
        let id = FeatureId::from_number(1);
        let run = |n| RunId::new(&id, n);
        let start = |seq, n, agent: &str| ev(seq, EventKind::RunStarted { run_id: run(n), agent: agent.into(), branch: "b".into(), worktree: "w".into(), base: "main".into(), purpose: RunPurpose::Build });
        let usage = |seq, n, i, c, o| ev(seq, EventKind::AgentUsage { run_id: run(n), input_tokens: i, cached_input_tokens: c, output_tokens: o });
        let end = |seq, n, ok, cost| ev(seq, EventKind::RunFinished { run_id: run(n), ok, summary: None, duration_ms: 60_000, cost_usd: cost });
        let events = vec![
            start(1, 1, "codex"),
            ev(2, EventKind::RunModel { run_id: run(1), model: crate::model::ModelChoice { model: Some("gpt-5".into()), effort: None, fast: false } }),
            usage(3, 1, 1_000_000, 0, 0),
            usage(4, 1, 0, 0, 100_000),
            end(5, 1, false, None),
            start(6, 2, "claude_code"),
            ev(7, EventKind::AgentContext { run_id: run(2), used: 1, window: None, model: Some("claude-opus-4-6".into()) }),
            usage(8, 2, 500, 0, 20),
            end(9, 2, true, Some(0.42)),
            start(10, 3, "gemini"),
            end(11, 3, true, None),
            start(12, 4, "codex"),
            end(13, 4, false, None),
            start(14, 5, "codex"),
            usage(15, 5, 10, 0, 10),
            end(16, 5, true, None),
            start(17, 6, "claude_code"),
        ];
        let got = runs_in(&id, "Cart", &events, false, &PriceTable::standard());
        assert_eq!(got.len(), 6);
        assert_eq!((got[0].input_tokens, got[0].output_tokens, got[0].cost_source), (Some(1_000_000), Some(100_000), Some(CostSource::Table)));
        assert!((got[0].cost_usd.unwrap_or_default() - 2.25).abs() < 1e-9);
        assert!(!got[0].retry && got[1].retry);
        assert_eq!((got[1].model.as_deref(), got[1].cost_usd, got[1].cost_source), (Some("claude-opus-4-6"), Some(0.42), Some(CostSource::Agent)));
        assert_eq!(got[2].gap, Some(CostGap::NoTokens));
        assert_eq!(got[3].gap, Some(CostGap::Ended));
        assert_eq!((got[4].gap, got[4].output_tokens), (Some(CostGap::NoPrice), Some(10)));
        assert_eq!(got[5].gap, Some(CostGap::Running));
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
