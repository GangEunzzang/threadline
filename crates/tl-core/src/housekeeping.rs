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
    /// None for a run that belongs to the repository, not to one feature.
    pub feature: Option<FeatureId>,
    pub title: String,
    pub agent: String,
    pub purpose: RunPurpose,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub duration_ms: Option<u64>,
    pub cost_usd: Option<f64>,
    pub ok: Option<bool>,
    /// Why it ended; none while it runs and for runs that keep no reason.
    #[serde(default)]
    pub end: Option<crate::event::RunEnd>,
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
    /// What a run outside the spec, design and build steps was for.
    #[serde(default)]
    pub side: Option<SideKind>,
    /// Threadline started it without being asked.
    #[serde(default)]
    pub auto: bool,
}

/// What an agent run outside a feature's own steps was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SideKind {
    /// Looking for clean-ups of the map and docs index.
    Tidy,
    RuleSummary,
    RuleName,
    ReportWording,
    ReviewReply,
    DocsAnswer,
    DocsSort,
    /// **Try it** on an agent entry in Settings: one run on a scratch folder.
    AgentTrial,
}

/// One agent run Threadline started outside a feature's event log, kept so its cost is counted and it can be seen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SideRun {
    pub id: String,
    pub kind: SideKind,
    #[serde(default)]
    pub auto: bool,
    #[serde(default)]
    pub feature: Option<FeatureId>,
    pub agent: String,
    pub started_ms: i64,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub cost_usd: Option<f64>,
    #[serde(default)]
    pub ok: Option<bool>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    pub cached_input_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    /// The agent's session for the run, so Sessions can tell it from a person's chat.
    #[serde(default)]
    pub session: Option<String>,
}

/// How many side runs are kept per repository.
const SIDE_RUNS_KEPT: usize = 300;

pub fn side_runs_from(stored: Option<&str>) -> Vec<SideRun> {
    stored.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default()
}

/// The list as it is stored, oldest dropped past the limit.
pub fn side_runs_stored(runs: &[SideRun]) -> String {
    serde_json::to_string(&runs[runs.len().saturating_sub(SIDE_RUNS_KEPT)..]).unwrap_or_else(|_| "[]".into())
}

/// Side runs as ledger rows. `live` says whether a run without an end is still going; one that isn't was lost to a restart.
pub fn side_records(runs: &[SideRun], title_of: impl Fn(&FeatureId) -> Option<String>, live: impl Fn(&str) -> bool, prices: &crate::cost::PriceTable) -> Vec<RunRecord> {
    runs.iter()
        .map(|s| {
            let mut r = RunRecord {
                feature: s.feature.clone(),
                title: s.feature.as_ref().and_then(&title_of).unwrap_or_default(),
                agent: s.agent.clone(),
                purpose: RunPurpose::default(),
                started_ms: s.started_ms,
                duration_ms: s.duration_ms,
                cost_usd: s.cost_usd,
                ok: s.ok.or_else(|| (!live(&s.id)).then_some(false)),
                end: s.ok.map(|ok| if ok { crate::event::RunEnd::Finished } else { crate::event::RunEnd::Failed }),
                model: s.model.clone(),
                input_tokens: s.input_tokens,
                cached_input_tokens: s.cached_input_tokens,
                output_tokens: s.output_tokens,
                cost_source: None,
                gap: None,
                retry: false,
                side: Some(s.kind),
                auto: s.auto,
            };
            settle(&mut r, prices);
            r
        })
        .collect()
}

/// Fills in the cost from the price table when the agent gave none, and says why when there is none.
fn settle(r: &mut RunRecord, prices: &crate::cost::PriceTable) {
    use crate::cost::{CostGap, CostSource};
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

/// What a set of runs adds up to. Every screen that shows a run count or a cost shows these.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RunTotals {
    pub runs: usize,
    pub duration_ms: u64,
    pub cost_usd: f64,
}

pub fn totals(runs: &[RunRecord]) -> RunTotals {
    runs.iter().fold(RunTotals::default(), |t, r| RunTotals { runs: t.runs + 1, duration_ms: t.duration_ms + r.duration_ms.unwrap_or(0), cost_usd: t.cost_usd + r.cost_usd.unwrap_or(0.0) })
}

/// A feature has at most one doc draft at a time, so one key tracks it.
const DOCS_RUN: &str = "docs";

/// Agent runs of one feature, oldest first, with what each used and cost. `drafting`: a doc draft is still going.
pub fn runs_in(id: &FeatureId, title: &str, events: &[Event], drafting: bool, prices: &crate::cost::PriceTable) -> Vec<RunRecord> {
    let mut out: Vec<RunRecord> = Vec::new();
    let mut open: HashMap<String, usize> = HashMap::new();
    let mut picked: HashMap<String, String> = HashMap::new();
    let record = |agent: &str, purpose: RunPurpose, at_ms: i64| RunRecord {
        feature: Some(id.clone()),
        title: title.to_string(),
        agent: agent.to_string(),
        purpose,
        started_ms: at_ms,
        duration_ms: None,
        cost_usd: None,
        ok: None,
        end: None,
        model: None,
        input_tokens: None,
        cached_input_tokens: None,
        output_tokens: None,
        cost_source: None,
        gap: None,
        retry: false,
        side: None,
        auto: false,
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
            // A run that reported its end more than once counts once: the last report has the whole run's time and cost.
            EventKind::RunFinished { run_id, ok, duration_ms, cost_usd, end, .. } => {
                if let Some(i) = at(run_id) {
                    out[i].ok = Some(*ok);
                    out[i].end = Some(crate::event::RunEnd::of(*ok, *end));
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
        settle(r, prices);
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
    /// For a build: why the run ended. A build that is not `ok` failed only when this says so.
    #[serde(default)]
    pub end: Option<crate::event::RunEnd>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    /// The pull request, when there is one.
    pub url: Option<String>,
    /// Kind-specific: the merge target, failing check names, or passed/total steps.
    pub detail: String,
}

/// The work that ended in one feature's thread, oldest first. CI results repeat per poll, so only the latest per commit counts,
/// and a feature is built over several runs, so only its latest build counts.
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
        end: None,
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
            // A build the person stopped is not finished work to look at: they were there.
            EventKind::RunFinished { run_id, ok, end, .. } if purposes.get(&run_id.to_string()) == Some(&RunPurpose::Build) => {
                let end = crate::event::RunEnd::of(*ok, *end);
                if end != crate::event::RunEnd::Stopped {
                    out.push(Finished { end: Some(end), ..item(e, FinishedKind::Build, *ok, pr.clone(), String::new()) });
                }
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
    let latest_build = out.iter().rposition(|f| f.kind == FinishedKind::Build);
    let mut at = 0;
    out.retain(|f| {
        at += 1;
        f.kind != FinishedKind::Build || Some(at - 1) == latest_build
    });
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
        let end = |seq, n, ok, cost| ev(seq, EventKind::RunFinished { run_id: run(n), ok, summary: None, duration_ms: 60_000, cost_usd: cost, end: None });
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
    fn a_run_that_ended_more_than_once_is_one_run_at_its_last_cost() {
        use crate::cost::PriceTable;
        let id = FeatureId::from_number(1);
        let run = |n| RunId::new(&id, n);
        let start = |seq, n, purpose| ev(seq, EventKind::RunStarted { run_id: run(n), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "main".into(), purpose });
        let end = |seq, n, ms, cost| ev(seq, EventKind::RunFinished { run_id: run(n), ok: true, summary: None, duration_ms: ms, cost_usd: Some(cost), end: None });
        let events = vec![
            start(1, 1, RunPurpose::SpecReview),
            end(2, 1, 117_000, 1.45),
            start(3, 2, RunPurpose::Build),
            end(4, 2, 150_000, 2.09),
            start(5, 3, RunPurpose::Build),
            end(6, 3, 19_000, 2.40),
            end(7, 3, 51_000, 2.46),
            end(8, 3, 76_000, 2.63),
        ];
        let sum = totals(&runs_in(&id, "Orders", &events, false, &PriceTable::standard()));
        assert_eq!((sum.runs, sum.duration_ms), (3, 343_000));
        assert!((sum.cost_usd - 6.17).abs() < 1e-9, "{}", sum.cost_usd);
        let done = finished_in(&id, "Orders", &events);
        assert_eq!(done.iter().map(|f| (f.kind, f.key.as_str())).collect::<Vec<_>>(), vec![(FinishedKind::Build, "FEAT-1#8")], "one build entry for the feature");
    }

    #[test]
    fn side_runs_are_ledger_rows_and_a_lost_one_has_ended() {
        use crate::cost::{CostGap, PriceTable};
        let side = |id: &str, ok: Option<bool>, cost| SideRun { id: id.into(), kind: SideKind::Tidy, auto: true, feature: None, agent: "claude_code".into(), started_ms: 5, duration_ms: ok.map(|_| 900), cost_usd: cost, ok, model: None, input_tokens: None, cached_input_tokens: None, output_tokens: None, session: None };
        let got = side_records(&[side("a", Some(true), Some(0.31)), side("b", None, None), side("c", None, None)], |_| None, |id| id == "b", &PriceTable::standard());
        assert_eq!(got.iter().map(|r| (r.side, r.auto, r.ok)).collect::<Vec<_>>(), vec![(Some(SideKind::Tidy), true, Some(true)), (Some(SideKind::Tidy), true, None), (Some(SideKind::Tidy), true, Some(false))]);
        assert_eq!(got[1].gap, Some(CostGap::Running));
        assert!((totals(&got).cost_usd - 0.31).abs() < 1e-9);
    }

    #[test]
    fn builds_checks_and_pull_requests_end_in_order() {
        let run = RunId::new(&FeatureId::from_number(1), 1);
        let id = FeatureId::from_number(1);
        let events = vec![
            ev(1, EventKind::RunStarted { run_id: run.clone(), agent: "claude".into(), branch: "b".into(), worktree: "w".into(), base: "main".into(), purpose: RunPurpose::Build }),
            ev(2, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 5, cost_usd: None, end: None }),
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
            ev(2, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 5, cost_usd: None, end: None }),
        ];
        assert!(finished_in(&FeatureId::from_number(1), "t", &events).is_empty());
    }
}
