//! Drivers against output recorded from the real CLIs (`fixtures/<agent>/`).

use tl_agents::drivers::codex::{rollout_limits, rollout_usage, Turn};
use tl_core::ports::{AgentEvent, TokenUsage};

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!("{}/fixtures/{path}", env!("CARGO_MANIFEST_DIR"))).expect("fixture")
}

fn codex(path: &str, mut turn: Turn) -> Vec<AgentEvent> {
    fixture(path).lines().flat_map(|l| turn.read(l)).collect()
}

/// What every driver's stream must look like for the app to record a run.
fn contract(events: &[AgentEvent]) {
    assert!(matches!(events.first(), Some(AgentEvent::Session(id)) if !id.is_empty()), "the session comes first: {events:?}");
    let finished: Vec<_> = events.iter().filter(|e| matches!(e, AgentEvent::Finished { .. })).collect();
    assert_eq!(finished.len(), 1, "exactly one end");
    assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "nothing after the end");
    for e in events {
        match e {
            AgentEvent::Text(t) => assert!(!t.trim().is_empty() && t.trim() == t),
            AgentEvent::Tool { name, target } => assert!(!name.is_empty() && target.chars().count() <= 160 || name == "TodoWrite"),
            _ => {}
        }
    }
}

fn tools(events: &[AgentEvent]) -> Vec<(String, String)> {
    events.iter().filter_map(|e| if let AgentEvent::Tool { name, target } = e { Some((name.clone(), target.clone())) } else { None }).collect()
}

#[test]
fn codex_build_turn_reports_steps_file_changes_reply_and_tokens() {
    let events = codex("codex/build.jsonl", Turn::new("/work/probe"));
    contract(&events);
    assert_eq!(events[0], AgentEvent::Session("01a25b31-70dd-7ce2-b631-2dfaa78f724b".into()));
    assert_eq!(
        tools(&events),
        vec![
            ("Bash".into(), "cat AGENTS.md; cat calc.py".into()),
            ("Bash".into(), "rg --files -g 'AGENTS.md'".into()),
            ("Edit".into(), "calc.py".into()),
            ("Bash".into(), "python3 -c 'import calc; print(calc.add(2,3))'".into()),
        ]
    );
    let texts: Vec<_> = events.iter().filter_map(|e| if let AgentEvent::Text(t) = e { Some(t.as_str()) } else { None }).collect();
    assert_eq!(texts.len(), 3, "warnings Codex reports as error items are not replies");
    assert!(events.contains(&AgentEvent::Usage(TokenUsage { input_tokens: 145_098, cached_input_tokens: 112_000, output_tokens: 335 })));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { ok: true, summary: Some(s), cost_usd: None, .. }) if s.starts_with("PELICAN remembered")));
}

#[test]
fn codex_resumed_turn_keeps_the_thread_and_counts_only_its_own_tokens() {
    let before = TokenUsage { input_tokens: 145_098, cached_input_tokens: 112_000, output_tokens: 335 };
    let events = codex("codex/resume.jsonl", Turn::resumed("/work/probe", before));
    contract(&events);
    assert_eq!(events[0], AgentEvent::Session("01a25b31-70dd-7ce2-b631-2dfaa78f724b".into()), "the same thread id as the first turn");
    assert!(events.contains(&AgentEvent::Text("PELICAN".into())), "the codeword from the first turn is remembered");
    assert!(events.contains(&AgentEvent::Usage(TokenUsage { input_tokens: 50_048, cached_input_tokens: 39_552, output_tokens: 28 })));
}

#[test]
fn codex_read_only_turn_and_failed_turn() {
    let read = codex("codex/read_only.jsonl", Turn::new("/work/probe"));
    contract(&read);
    assert_eq!(tools(&read), vec![("Bash".into(), "cat calc.py".into())]);
    let failed = codex("codex/failed.jsonl", Turn::new("/work/probe"));
    contract(&failed);
    assert!(matches!(failed.last(), Some(AgentEvent::Finished { ok: false, summary: Some(s), .. }) if s.contains("model is not supported")));
    assert!(!failed.iter().any(|e| matches!(e, AgentEvent::Usage(_))));
}

#[test]
fn codex_command_the_sandbox_kept_offline_is_a_refusal_to_allow() {
    let offline = codex("codex/offline.jsonl", Turn::offline("/work/probe"));
    contract(&offline);
    let refused: Vec<_> = offline.iter().filter(|e| matches!(e, AgentEvent::Refused { .. })).collect();
    assert_eq!(
        refused,
        [&AgentEvent::Refused { name: "Bash".into(), target: "curl -sS -o /dev/null https://example.com".into(), rule: tl_agents::drivers::codex::NETWORK.into() }]
    );
    let online = codex("codex/offline.jsonl", Turn::new("/work/probe"));
    assert!(!online.iter().any(|e| matches!(e, AgentEvent::Refused { .. })), "with the network on, a failed request is just a failure");
}

#[test]
fn codex_rollout_gives_thread_tokens_and_plan_limits() {
    let rollout = fixture("codex/rollout_tail.jsonl");
    assert_eq!(rollout_usage(&rollout), Some(TokenUsage { input_tokens: 195_146, cached_input_tokens: 151_552, output_tokens: 363 }));
    let limits = rollout_limits(&rollout).expect("limits");
    assert_eq!(limits.len(), 1, "no secondary window on this plan");
    assert_eq!(limits[0].window_minutes, Some(10_080));
    assert!(limits[0].used_percent > 0.0);
    assert_eq!(limits[0].resets_at_ms.map(|ms| ms % 1000), Some(0));
    assert_eq!(rollout_limits("{}"), None);
}
