use std::path::Path;
use std::sync::{Arc, Mutex};
use tl_app::session::SendOptions;
use tl_app::{App, Ports};
use tl_core::ports::AgentEvent;
use tl_core::{EventKind, FeatureGroup, StageStatus};
use tl_store::SqliteEventStore;
use tl_testkit::{FakeVcs, FixedClock, MemorySpecs, Prompts, ScriptedAgent};

fn app(script: Vec<AgentEvent>) -> (App, Prompts, Arc<Mutex<usize>>) {
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let published = Arc::new(Mutex::new(0usize));
    let counter = published.clone();
    let ports = Ports {
        store: Arc::new(SqliteEventStore::in_memory().expect("store")),
        specs: Arc::new(MemorySpecs::default()),
        vcs: Arc::new(FakeVcs::default()),
        clock: Arc::new(FixedClock::default()),
        agents: vec![Arc::new(ScriptedAgent { script, prompts: prompts.clone() })],
    };
    let publish = Arc::new(move |_: &tl_core::Event| {
        if let Ok(mut n) = counter.lock() {
            *n += 1;
        }
    });
    (App::new(Path::new("/repo"), ports, publish).expect("app"), prompts, published)
}

#[test]
fn building_requires_an_approved_spec() {
    let (app, _, _) = app(vec![]);
    let f = app.create_feature("Let customers pick a cancel reason").expect("creates");
    assert_eq!(f.id.as_str(), "FEAT-1");
    assert_eq!(f.group, FeatureGroup::NeedsYou);
    assert!(app.send_message(&f.id, "start", SendOptions::default()).is_err());
}

#[test]
fn a_full_run_records_the_thread_and_resumes_the_session() {
    let script = vec![
        AgentEvent::Session("s-1".into()),
        AgentEvent::Tool { name: "Edit".into(), target: "src/lib.rs".into() },
        AgentEvent::Text("Added the dialog.".into()),
        AgentEvent::Finished { ok: true, summary: Some("done".into()), duration_ms: 900, cost_usd: Some(0.02) },
    ];
    let (app, prompts, published) = app(script);
    let f = app.create_feature("Cancel reasons\nAsk why customers cancel").expect("creates");
    app.approve_spec(&f.id).expect("approves");
    app.send_message(&f.id, "Build it", SendOptions::default()).expect("runs");
    app.send_message(&f.id, "Now add a test", SendOptions::default()).expect("runs again");

    let view = app.feature(&f.id).expect("loads");
    assert_eq!(view.stages[2].status, StageStatus::Done);
    assert_eq!(view.files.len(), 1);
    let prompts = prompts.lock().expect("lock");
    assert!(prompts[0].0.contains("Approved spec:"));
    assert_eq!(prompts[1], ("Now add a test".into(), Some("s-1".into())));
    let kinds: Vec<_> = app.thread(&f.id).expect("thread").into_iter().map(|e| e.kind).collect();
    assert!(kinds.iter().any(|k| matches!(k, EventKind::AgentText { text, .. } if text == "Added the dialog.")));
    assert_eq!(*published.lock().expect("lock"), kinds.len());
    assert!(app.file_diff(&f.id, "src/lib.rs").expect("diff").contains("+new"));
    assert!(app.file_diff(&f.id, "../etc/passwd").is_err());
}

#[test]
fn feature_numbers_increase() {
    let (app, _, _) = app(vec![]);
    app.create_feature("one").expect("one");
    let second = app.create_feature("two").expect("two");
    assert_eq!(second.id.as_str(), "FEAT-2");
    assert!(app.create_feature("   ").is_err());
}
