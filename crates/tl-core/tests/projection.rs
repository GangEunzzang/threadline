use tl_core::event::{Event, EventKind, FileChange};
use tl_core::feature::title_from_description;
use tl_core::{FeatureGroup, FeatureId, FeatureView, RunId, RunPurpose, ShipMethod, StageStatus};

fn ev(seq: i64, kind: EventKind) -> Event {
    Event { seq, feature_id: FeatureId::from_number(1), at_ms: seq * 1000, v: 1, kind }
}

fn created() -> Event {
    ev(1, EventKind::FeatureCreated { title: "Cancel reasons".into(), description: "Ask why".into() })
}

#[test]
fn new_feature_needs_spec_approval() {
    let f = FeatureView::project(&FeatureId::from_number(1), &[created()]).expect("projects");
    assert_eq!(f.stages[0].status, StageStatus::NeedsYou);
    assert_eq!(f.group, FeatureGroup::NeedsYou);
}

#[test]
fn running_agent_marks_build_active_and_feature_in_progress() {
    let run = RunId::new(&FeatureId::from_number(1), 3);
    let events = vec![
        created(),
        ev(2, EventKind::SpecApproved),
        ev(3, EventKind::RunStarted { run_id: run, agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Build }),
    ];
    let f = FeatureView::project(&FeatureId::from_number(1), &events).expect("projects");
    assert_eq!(f.stages[1].status, StageStatus::Skipped);
    assert_eq!(f.stages[2].status, StageStatus::Active);
    assert_eq!(f.group, FeatureGroup::InProgress);
}

#[test]
fn finished_run_with_changes_completes_build() {
    let run = RunId::new(&FeatureId::from_number(1), 3);
    let events = vec![
        created(),
        ev(2, EventKind::SpecApproved),
        ev(3, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Build }),
        ev(4, EventKind::RunFinished { run_id: run.clone(), ok: true, summary: None, duration_ms: 10, cost_usd: None, end: None }),
        ev(5, EventKind::FilesChanged { run_id: run, files: vec![FileChange { path: "a.rs".into(), added: 3, removed: 1 }] }),
    ];
    let f = FeatureView::project(&FeatureId::from_number(1), &events).expect("projects");
    assert_eq!(f.stages[2].status, StageStatus::Done);
    assert_eq!(f.stages[3].status, StageStatus::NeedsYou);
    assert_eq!(f.status_line, "Run checks");
}

fn built(files: &[(&str, u32)]) -> Vec<Event> {
    let run = RunId::new(&FeatureId::from_number(1), 3);
    let files = files.iter().map(|(p, n)| FileChange { path: (*p).into(), added: *n, removed: 0 }).collect();
    vec![
        created(),
        ev(2, EventKind::SpecApproved),
        ev(3, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Build }),
        ev(4, EventKind::FilesChanged { run_id: run.clone(), files }),
        ev(5, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 10, cost_usd: None, end: None }),
    ]
}

fn project(events: &[Event]) -> FeatureView {
    FeatureView::project(&FeatureId::from_number(1), events).expect("projects")
}

#[test]
fn checks_move_qa_through_active_failed_and_done() {
    let mut events = built(&[("a.rs", 3)]);
    events.push(ev(6, EventKind::ChecksStarted { command: "cargo test".into() }));
    assert_eq!(project(&events).stages[3].status, StageStatus::Active);
    events.push(ev(7, EventKind::ChecksFinished { command: "cargo test".into(), ok: false, output: "boom".into(), duration_ms: 5 }));
    let f = project(&events);
    assert_eq!(f.stages[3].status, StageStatus::Failed);
    assert_eq!(f.group, FeatureGroup::NeedsYou);
    events.push(ev(8, EventKind::ChecksFinished { command: "cargo test".into(), ok: true, output: String::new(), duration_ms: 5 }));
    let f = project(&events);
    assert_eq!(f.stages[3].status, StageStatus::Done);
    assert_eq!(f.stages[4].status, StageStatus::NeedsYou);
}

#[test]
fn shipping_completes_the_feature_until_the_code_changes() {
    let mut events = built(&[("a.rs", 3)]);
    events.push(ev(6, EventKind::QaVerified));
    events.push(ev(7, EventKind::Shipped { method: ShipMethod::Merge, commit: "abc".into(), target: "main".into(), url: None }));
    let f = project(&events);
    assert_eq!(f.stages[4].note, "Merged into main");
    assert_eq!(f.group, FeatureGroup::Shipped);

    let run = RunId::new(&FeatureId::from_number(1), 8);
    events.push(ev(8, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Build }));
    events.push(ev(9, EventKind::FilesChanged { run_id: run.clone(), files: vec![FileChange { path: "a.rs".into(), added: 3, removed: 0 }] }));
    events.push(ev(10, EventKind::RunFinished { run_id: run.clone(), ok: true, summary: None, duration_ms: 1, cost_usd: None, end: None }));
    assert_eq!(project(&events).group, FeatureGroup::Shipped, "a run that changes nothing keeps it shipped");

    events.push(ev(11, EventKind::FilesChanged { run_id: run, files: vec![FileChange { path: "a.rs".into(), added: 5, removed: 0 }] }));
    let f = project(&events);
    assert_eq!(f.stages[3].status, StageStatus::NeedsYou);
    assert_eq!(f.stages[4].status, StageStatus::Waiting);
    assert!(f.shipped.expect("kept").stale);
}

#[test]
fn titles_are_trimmed_to_sixty_characters() {
    let long = "a".repeat(80);
    assert_eq!(title_from_description(&long).chars().count(), 61);
    assert_eq!(title_from_description("\n  Add coupons  \nmore"), "Add coupons");
}

#[test]
fn feature_ids_round_trip() {
    let id = FeatureId::parse("FEAT-24").expect("parses");
    assert_eq!(id.number(), 24);
    assert!(FeatureId::parse("FEAT-x").is_none());
}

#[test]
fn design_is_offered_then_picked_or_skipped() {
    let run = RunId::new(&FeatureId::from_number(1), 3);
    let mut events = vec![created(), ev(2, EventKind::SpecApproved)];
    let f = project(&events);
    assert_eq!(f.stages[1].status, StageStatus::NeedsYou);
    assert_eq!(f.stages[2].note, "Waiting for design");

    events.push(ev(3, EventKind::DesignRequested { round: 1, screen: "todo-list".into(), brief: String::new(), set: None, source: None }));
    events.push(ev(4, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Design }));
    let f = project(&events);
    assert_eq!(f.stages[1].status, StageStatus::Active);
    assert_eq!(f.stages[2].status, StageStatus::Waiting);

    let variant = tl_core::DesignVariant { key: "A".into(), title: "A · List".into(), path: "threadline/designs/todo-list/v1/A.html".into(), covers: vec![], route: None, files: vec![] };
    events.push(ev(5, EventKind::DesignRoundFinished { round: 1, variants: vec![variant.clone()] }));
    events.push(ev(6, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 1, cost_usd: None, end: None }));
    let f = project(&events);
    assert_eq!(f.stages[1].note, "Pick a design");
    assert_eq!(f.last_run.as_ref().map(|r| r.running), Some(false));
    assert_eq!(f.stages[2].note, "Waiting for design", "a design run is not a build");

    events.push(ev(7, EventKind::DesignApproved { round: 1, key: "A".into() }));
    let f = project(&events);
    assert_eq!(f.stages[1].status, StageStatus::Done);
    assert_eq!(f.design.expect("design").approved, Some(variant));
    assert_eq!(f.stages[2].status, StageStatus::NeedsYou);
}

#[test]
fn skipping_design_goes_straight_to_build() {
    let events = vec![created(), ev(2, EventKind::SpecApproved), ev(3, EventKind::DesignSkipped)];
    let f = project(&events);
    assert_eq!(f.stages[1].status, StageStatus::Skipped);
    assert_eq!(f.stages[2].note, "Ready · message the agent");
}

#[test]
fn library_groups_design_rounds_by_screen_and_tracks_status() {
    let run = RunId::new(&FeatureId::from_number(1), 3);
    let variant = |k: &str| tl_core::DesignVariant { key: k.into(), title: format!("{k} · Idea"), path: format!("threadline/designs/cart/v1/{k}.html"), covers: vec![], route: None, files: vec![] };
    let mut events = vec![
        created(),
        ev(2, EventKind::SpecApproved),
        ev(3, EventKind::DesignRequested { round: 1, screen: "cart".into(), brief: String::new(), set: None, source: None }),
        ev(4, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Design }),
        ev(5, EventKind::DesignRoundFinished { round: 1, variants: vec![variant("A"), variant("B")] }),
        ev(6, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 1, cost_usd: None, end: None }),
    ];
    let screens = tl_core::library::library(&[project(&events)]);
    assert_eq!(screens.len(), 1);
    assert_eq!(screens[0].status, tl_core::ScreenStatus::InDesign);
    assert_eq!(screens[0].latest.path, "threadline/designs/cart/v1/A.html");
    assert_eq!(screens[0].latest.options, 2);

    events.push(ev(7, EventKind::DesignApproved { round: 1, key: "B".into() }));
    let screens = tl_core::library::library(&[project(&events)]);
    assert_eq!(screens[0].status, tl_core::ScreenStatus::ReadyToBuild);
    assert!(screens[0].latest.approved);
    assert_eq!(screens[0].latest.path, "threadline/designs/cart/v1/B.html");
}

#[test]
fn open_questions_hold_the_spec_and_verify_reports_finish_qa() {
    let q = tl_core::Question { id: "q1".into(), question: "Required?".into(), options: vec!["Yes".into(), "No".into()] };
    let mut events = vec![created(), ev(2, EventKind::SpecQuestions { questions: vec![q] })];
    let f = project(&events);
    assert_eq!(f.stages[0].note, "Answer 1 question");
    assert_eq!(f.questions[0].answer, None);
    events.push(ev(3, EventKind::SpecAnswered { id: "q1".into(), answer: "Yes".into() }));
    assert_eq!(project(&events).stages[0].note, "Draft · approve to build");

    let mut built = built(&[("a.rs", 3)]);
    let run = RunId::new(&FeatureId::from_number(1), 6);
    built.push(ev(6, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Verify }));
    assert_eq!(project(&built).stages[3].status, StageStatus::Active);
    let done = tl_core::CriterionStatus { id: String::new(), criterion: "x".into(), status: tl_core::CriterionState::Done, note: String::new() };
    built.push(ev(7, EventKind::CriteriaReport { purpose: RunPurpose::Verify, items: vec![done] }));
    built.push(ev(8, EventKind::RunFinished { run_id: run, ok: true, summary: None, duration_ms: 1, cost_usd: None, end: None }));
    let f = project(&built);
    assert_eq!(f.stages[3].status, StageStatus::Done);
    assert_eq!(f.stages[2].status, StageStatus::Done, "a verify run is not a build");
}

#[test]
fn queued_messages_keep_edits_and_the_chosen_order() {
    let queued = |seq: i64, text: &str| ev(seq, EventKind::MessageQueued { text: text.into(), attachments: vec![], allow_commands: true, target: None, model: None });
    let events = vec![
        created(),
        queued(2, "one"),
        queued(3, "two"),
        queued(4, "three"),
        ev(5, EventKind::MessageQueueEdited { seq: 3, text: "two, edited".into() }),
        ev(6, EventKind::MessageQueueReordered { seqs: vec![4, 2, 3] }),
        ev(7, EventKind::MessageUnqueued { seq: 2, sent: false }),
    ];
    let f = FeatureView::project(&FeatureId::from_number(1), &events).expect("projects");
    assert_eq!(f.queued.iter().map(|q| q.text.as_str()).collect::<Vec<_>>(), ["three", "two, edited"]);
}

#[test]
fn a_new_agent_session_starts_an_empty_context() {
    let run = RunId::new(&FeatureId::from_number(1), 2);
    let started = |seq| ev(seq, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Build });
    let session = |seq, id: &str| ev(seq, EventKind::AgentSession { run_id: run.clone(), session_id: id.into() });
    let usage = ev(4, EventKind::AgentContext { run_id: run.clone(), used: 9_000, window: None, model: Some("claude-sonnet-4-5".into()) });
    let mut events = vec![created(), started(2), session(3, "s-1"), usage];
    let f = FeatureView::project(&FeatureId::from_number(1), &events).expect("projects");
    assert_eq!(f.context.map(|c| (c.used, c.window)), Some((9_000, None)), "the window is known once the agent reports it");
    events.extend([started(5), session(6, "s-1")]);
    assert!(FeatureView::project(&FeatureId::from_number(1), &events).expect("projects").context.is_some(), "a resumed session keeps its context");
    events.push(session(7, "s-2"));
    assert!(FeatureView::project(&FeatureId::from_number(1), &events).expect("projects").context.is_none());
    events.push(ev(8, EventKind::RunModel { run_id: run.clone(), model: tl_core::ModelChoice { model: Some("opus".into()), effort: None, fast: true } }));
    let f = FeatureView::project(&FeatureId::from_number(1), &events).expect("projects");
    assert!(f.last_run.and_then(|r| r.model).is_some_and(|m| m.fast));
}

#[test]
fn claude_runs_leave_a_prompt_cache_that_starts_at_the_last_request() {
    let run = RunId::new(&FeatureId::from_number(1), 3);
    let usage = |seq| ev(seq, EventKind::AgentUsage { run_id: run.clone(), input_tokens: 100, cached_input_tokens: 90, output_tokens: 5 });
    let mut events = built(&[("a.rs", 1)]);
    events.push(usage(6));
    let f = project(&events);
    assert_eq!(f.prompt_cache, Some(tl_core::model::PromptCacheView { at_ms: 6000, ttl_s: 300 }));
    events.push(ev(7, EventKind::PromptCacheTtl { run_id: run.clone(), ttl_s: 3600 }));
    events.push(usage(8));
    assert_eq!(project(&events).prompt_cache, Some(tl_core::model::PromptCacheView { at_ms: 8000, ttl_s: 3600 }));
    events.push(ev(9, EventKind::SessionCleared));
    assert_eq!(project(&events).prompt_cache, None, "a fresh session has nothing cached");
    let codex = RunId::new(&FeatureId::from_number(1), 10);
    events.push(ev(10, EventKind::RunStarted { run_id: codex.clone(), agent: "codex".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into(), purpose: RunPurpose::Build }));
    events.push(ev(11, EventKind::AgentUsage { run_id: codex, input_tokens: 1, cached_input_tokens: 0, output_tokens: 1 }));
    assert_eq!(project(&events).prompt_cache, None, "only Claude's cache is timed");
}

const NESTED_SPEC: &str = "Export orders\n\n## Done when\n- Orders export as CSV\n  - One row per order\n  - Dates are ISO 8601\n- The export respects the active filters\n  - Status filter\n- A large export streams\n";

fn nested_report(third: tl_core::CriterionState) -> Vec<tl_core::CriterionStatus> {
    let said = |criterion: &str, status, note: &str| tl_core::CriterionStatus { id: String::new(), criterion: criterion.into(), status, note: note.into() };
    vec![
        said("Orders export as CSV", tl_core::CriterionState::Done, "text/csv"),
        said("The export respects the active filters", tl_core::CriterionState::Done, "filters reach the query"),
        said("A large export streams", third, "chunks of 500"),
    ]
}

#[test]
fn done_when_counts_top_level_items_and_ship_reads_the_same_count() {
    let mut events = built(&[("a.rs", 3)]);
    events.insert(1, ev(2, EventKind::SpecEdited { body: NESTED_SPEC.into() }));
    events.push(ev(6, EventKind::CriteriaReport { purpose: RunPurpose::Build, items: nested_report(tl_core::CriterionState::Todo) }));
    events.push(ev(7, EventKind::QaVerified));
    let f = project(&events);
    assert_eq!(f.criteria.len(), 3);
    assert_eq!((f.done_when.met, f.done_when.total), (2, 3));
    assert_eq!(f.done_when.items[1].note, "filters reach the query");
    assert_eq!(f.done_when.items[1].details, vec!["Status filter"]);
    assert_eq!(f.progress.as_ref().expect("report").items.len(), 3, "the report is one line per item");
    assert_eq!(f.stages[4].status, StageStatus::NeedsYou);
    assert_eq!(f.stages[4].note, "2 of 3 done-when items met");
    assert_eq!(f.stages[4].say.code, "ship_unmet");

    events.push(ev(8, EventKind::CriteriaReport { purpose: RunPurpose::Build, items: nested_report(tl_core::CriterionState::Done) }));
    let f = project(&events);
    assert_eq!((f.done_when.met, f.done_when.total), (3, 3));
    assert_eq!(f.stages[4].note, "Ready to ship");
}

#[test]
fn a_verify_report_passes_checks_only_when_every_item_is_met() {
    let verify = |third| {
        let mut events = built(&[("a.rs", 3)]);
        events.insert(1, ev(2, EventKind::SpecEdited { body: NESTED_SPEC.into() }));
        events.push(ev(6, EventKind::CriteriaReport { purpose: RunPurpose::Verify, items: nested_report(third) }));
        project(&events)
    };
    assert_eq!(verify(tl_core::CriterionState::Done).stages[3].status, StageStatus::Done);
    assert_ne!(verify(tl_core::CriterionState::Partial).stages[3].status, StageStatus::Done);
}
