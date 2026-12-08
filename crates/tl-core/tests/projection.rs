use tl_core::event::{Event, EventKind, FileChange};
use tl_core::feature::title_from_description;
use tl_core::{FeatureGroup, FeatureId, FeatureView, RunId, StageStatus};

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
        ev(3, EventKind::RunStarted { run_id: run, agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into() }),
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
        ev(3, EventKind::RunStarted { run_id: run.clone(), agent: "claude_code".into(), branch: "b".into(), worktree: "w".into(), base: "c0".into() }),
        ev(4, EventKind::RunFinished { run_id: run.clone(), ok: true, summary: None, duration_ms: 10, cost_usd: None }),
        ev(5, EventKind::FilesChanged { run_id: run, files: vec![FileChange { path: "a.rs".into(), added: 3, removed: 1 }] }),
    ];
    let f = FeatureView::project(&FeatureId::from_number(1), &events).expect("projects");
    assert_eq!(f.stages[2].status, StageStatus::Done);
    assert_eq!(f.status_line, "Waiting");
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
