//! The generic driver: every preset against a recorded or documented stream, and real processes for each way a prompt goes in.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_agents::drivers::generic::Reader;
use tl_agents::Generic;
use tl_core::agent_cli::{AgentSpec, OutputFormat, PromptIn};
use tl_core::ports::{AgentDriver, AgentEvent, RunHandle, RunRequest, TokenUsage};
use tl_testkit::agent_contract as contract;

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!("{}/fixtures/{path}", env!("CARGO_MANIFEST_DIR"))).expect("fixture")
}

fn read(path: &str, format: OutputFormat) -> Vec<AgentEvent> {
    let mut reader = Reader::new("/work/probe", format, None);
    let mut events: Vec<AgentEvent> = fixture(path).lines().flat_map(|l| reader.read(l)).collect();
    events.extend(reader.end(true, None));
    events
}

fn texts(events: &[AgentEvent]) -> Vec<&str> {
    events.iter().filter_map(|e| if let AgentEvent::Text(t) = e { Some(t.as_str()) } else { None }).collect()
}

fn tools(events: &[AgentEvent]) -> Vec<(String, String)> {
    events.iter().filter_map(|e| if let AgentEvent::Tool { name, target } = e { Some((name.clone(), target.clone())) } else { None }).collect()
}

fn preset(id: &str) -> AgentSpec {
    tl_agents::presets().into_iter().find(|p| p.id == id).expect("preset")
}

fn calc_fix() -> Vec<(String, String)> {
    vec![("Read".into(), "calc.py".into()), ("Edit".into(), "calc.py".into()), ("Bash".into(), "python3 -c 'import calc; print(calc.add(2,3))'".into())]
}

#[test]
fn every_preset_has_a_stream_tested_here() {
    let ids: Vec<String> = tl_agents::presets().into_iter().map(|p| p.id).collect();
    assert_eq!(ids, ["gemini", "opencode", "aider", "cursor", "amp", "qwen", "goose", "copilot", "crush"], "a new preset needs a fixture and a test here");
}

#[test]
fn opencode_recorded_run_reports_steps_reply_and_tokens() {
    let events = read("opencode/build.jsonl", preset("opencode").output);
    contract(&events);
    assert_eq!(events[0], AgentEvent::Session("ses_da41222d3ffesrIxBgqh65t9mH".into()));
    assert_eq!(
        tools(&events),
        vec![("Bash".into(), "ls".into()), ("Read".into(), "calc.py".into()), ("Edit".into(), "calc.py".into()), ("Bash".into(), "python3 -c 'import calc; print(calc.add(2,3))'".into())]
    );
    assert_eq!(texts(&events), ["Fixed `calc.py` so `add` returns the sum; verification printed `5`."]);
    assert!(events.contains(&AgentEvent::Usage(TokenUsage { input_tokens: 46_428, cached_input_tokens: 22_528, output_tokens: 230 })));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { ok: true, summary: Some(s), .. }) if s.contains("printed `5`")));
}

#[test]
fn opencode_resumed_run_keeps_the_session_and_a_failed_one_says_why() {
    let resumed = read("opencode/resume.jsonl", OutputFormat::JsonLines);
    contract(&resumed);
    assert_eq!(resumed[0], AgentEvent::Session("ses_da41222d3ffesrIxBgqh65t9mH".into()));
    assert_eq!(texts(&resumed), ["I fixed `calc.py`."]);
    let failed = read("opencode/fail.jsonl", OutputFormat::JsonLines);
    contract(&failed);
    assert!(matches!(failed.last(), Some(AgentEvent::Finished { ok: false, summary: Some(s), .. }) if s.starts_with("Unexpected server error")));
}

#[test]
fn gemini_stream_joins_reply_pieces_and_reads_its_result() {
    let events = read("generic/gemini.jsonl", preset("gemini").output);
    contract(&events);
    assert_eq!(events[0], AgentEvent::Session("c3a1f0e2-5b7d-4e88-9a41-2f6d0b1c9e77".into()));
    assert_eq!(tools(&events), calc_fix());
    assert_eq!(texts(&events), ["I'll read calc.py first.", "Fixed add in calc.py; it prints 5."]);
    assert!(events.contains(&AgentEvent::Usage(TokenUsage { input_tokens: 1000, cached_input_tokens: 400, output_tokens: 200 })));
    let failed = read("generic/gemini_error.jsonl", OutputFormat::JsonLines);
    contract(&failed);
    assert!(matches!(failed.last(), Some(AgentEvent::Finished { ok: false, summary: Some(s), .. }) if s.contains("GEMINI_API_KEY")));
}

#[test]
fn claude_shaped_streams_from_qwen_amp_and_cursor() {
    let qwen = read("generic/qwen.jsonl", preset("qwen").output);
    contract(&qwen);
    assert_eq!(qwen[0], AgentEvent::Session("7f4c2a10-qwen".into()));
    assert_eq!(tools(&qwen), calc_fix());
    assert!(qwen.contains(&AgentEvent::Usage(TokenUsage { input_tokens: 2100, cached_input_tokens: 800, output_tokens: 95 })));
    assert_eq!(texts(&qwen), ["Reading calc.py.", "Fixed: add now returns the sum."], "the result repeats the last reply; it isn't said twice");

    let amp = read("generic/amp.jsonl", preset("amp").output);
    contract(&amp);
    assert_eq!(amp[0], AgentEvent::Session("T-d2fc1b3a-1c4e-4f00-9a8b-5e1f2c3d4e5f".into()));
    assert_eq!(tools(&amp), vec![("Read".into(), "calc.py".into()), ("Edit".into(), "calc.py".into())]);
    let refused = read("generic/amp_error.jsonl", OutputFormat::JsonLines);
    contract(&refused);
    assert!(matches!(refused.last(), Some(AgentEvent::Finished { ok: false, summary: Some(s), .. }) if s.contains("needs approval")));

    let cursor = read("generic/cursor.jsonl", preset("cursor").output);
    contract(&cursor);
    assert_eq!(tools(&cursor), vec![("Read".into(), "calc.py".into()), ("Write".into(), "calc.py".into())], "each tool once, when it starts");
    assert_eq!(texts(&cursor), ["Fixed calc.py so add returns the sum."], "the prompt echoed back isn't a reply");
}

#[test]
fn goose_and_copilot_streams() {
    let goose = read("generic/goose.jsonl", preset("goose").output);
    contract(&goose);
    assert!(matches!(&goose[0], AgentEvent::Session(id) if id.starts_with("local-")), "Goose reports no session, so one is made up");
    assert_eq!(tools(&goose), vec![("Bash".into(), "cat calc.py".into()), ("Edit".into(), "calc.py".into())]);
    assert!(matches!(goose.last(), Some(AgentEvent::Finished { ok: true, cost_usd: Some(c), .. }) if (*c - 0.02).abs() < 1e-9));

    let copilot = read("generic/copilot.jsonl", preset("copilot").output);
    contract(&copilot);
    assert_eq!(copilot[0], AgentEvent::Session("0c9f7e10-copilot".into()));
    assert_eq!(texts(&copilot), ["Let me check calc.py.", "All fixed; it prints 5."], "deltas give way to the whole message");
    assert_eq!(tools(&copilot), vec![("Read".into(), "calc.py".into()), ("Edit".into(), "calc.py".into()), ("Bash".into(), "python3 -c 'import calc; print(calc.add(2,3))'".into())]);
}

#[test]
fn plain_text_agents_reply_by_paragraph() {
    let aider = read("generic/aider.txt", preset("aider").output);
    contract(&aider);
    assert!(texts(&aider).contains(&"Applied edit to calc.py"));
    let crush = read("generic/crush.txt", preset("crush").output);
    contract(&crush);
    assert_eq!(texts(&crush).len(), 2);
    assert!(matches!(crush.last(), Some(AgentEvent::Finished { ok: true, summary: Some(s), .. }) if s.contains("prints 5")));
}

fn script(dir: &Path, name: &str, body: &str) -> String {
    use std::io::Write;
    let path = dir.join(name);
    // Written by a child, never by this process: a test on another thread that forks while this one holds the file open for
    // writing would carry that handle until it execs, and Linux refuses to run a file someone has open for writing (ETXTBSY).
    let mut writer = std::process::Command::new("sh").args(["-c", "cat > \"$0\" && chmod 755 \"$0\""]).arg(&path).stdin(std::process::Stdio::piped()).spawn().expect("writer");
    writer.stdin.take().expect("stdin").write_all(format!("#!/bin/sh\n{body}").as_bytes()).expect("script");
    assert!(writer.wait().expect("writer ends").success());
    path.to_string_lossy().into_owned()
}

fn spec(command: String, args: &[&str], prompt: PromptIn, output: OutputFormat) -> AgentSpec {
    AgentSpec {
        id: "fake".into(),
        label: "Fake".into(),
        command,
        args: args.iter().map(|a| a.to_string()).collect(),
        prompt,
        output,
        auto_approve: vec!["--yes".into()],
        read_only: vec![],
        resume: vec!["--resume".into(), "{session}".into()],
        model: vec![],
        done_marker: None,
        version_args: vec!["--version".into()],
        models: vec![],
        list_models: vec![],
        install: Default::default(),
        docs: None,
        setup_note: None,
        images: None,
    }
}

fn start(driver: &Generic, dir: &Path, prompt: &str, resume: Option<&str>) -> (Arc<Mutex<Vec<AgentEvent>>>, Box<dyn RunHandle>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink_events = events.clone();
    let req = RunRequest { remote: None,
        cwd: dir.to_path_buf(),
        prompt: prompt.into(),
        resume_session: resume.map(str::to_string),
        allow_commands: true,
        read_only: false,
        extra_dirs: vec![],
        model: Default::default(),
        allowed_tools: vec![],
        resume_at: None,
        fork_session: false,
        home: None,
        env: vec![],
    };
    let handle = driver.start(req, Arc::new(move |e| sink_events.lock().expect("events").push(e))).expect("starts");
    (events, handle)
}

fn wait(events: &Arc<Mutex<Vec<AgentEvent>>>) -> Vec<AgentEvent> {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        let now = events.lock().expect("events").clone();
        if matches!(now.last(), Some(AgentEvent::Finished { .. })) {
            return now;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no end: {:?}", events.lock().expect("events"));
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tl-generic-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp");
    dir
}

#[test]
fn a_real_process_gets_its_flags_and_streams_json() {
    let dir = temp("json");
    let bin = script(
        &dir,
        "fake-agent",
        r#"if [ "$1" = "--version" ]; then echo "fake-agent v1.4.2"; exit 0; fi
echo "{\"type\":\"init\",\"session_id\":\"s-42\"}"
echo "{\"type\":\"tool_use\",\"tool_name\":\"run_shell_command\",\"parameters\":{\"command\":\"echo $*\"}}"
echo "{\"type\":\"message\",\"role\":\"assistant\",\"content\":\"done\"}"
echo "{\"type\":\"result\",\"status\":\"success\"}"
"#,
    );
    let driver = Generic::new(spec(bin, &["-p", "{prompt}"], PromptIn::Argument, OutputFormat::JsonLines));
    let found = driver.detect();
    assert!(found.installed && !found.live_input);
    assert_eq!(found.version.as_deref(), Some("1.4.2"));
    let (events, handle) = start(&driver, &dir, "fix it", Some("s-41"));
    let events = wait(&events);
    contract(&events);
    assert_eq!(events[0], AgentEvent::Session("s-42".into()));
    assert_eq!(tools(&events), vec![("Bash".into(), "echo --yes --resume s-41 -p fix it".into())]);
    assert_eq!(texts(&events), ["done"]);
    assert!(handle.send("more").is_err(), "an argument prompt takes nothing mid-run");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_program_is_not_installed() {
    let driver = Generic::new(spec("tl-no-such-agent".into(), &["{prompt}"], PromptIn::Argument, OutputFormat::Text));
    assert!(!driver.detect().installed);
    let dir = temp("missing");
    let req = RunRequest { remote: None, cwd: dir.clone(), prompt: "x".into(), resume_session: None, allow_commands: true, read_only: false, extra_dirs: vec![], model: Default::default(), allowed_tools: vec![], resume_at: None, fork_session: false, home: None, env: vec![] };
    assert!(driver.start(req, Arc::new(|_| {})).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_prompt_on_stdin_and_text_output() {
    let dir = temp("stdin");
    let bin = script(&dir, "echo-agent", "read line\necho \"You said: $line\"\necho\necho 'Bye.'\nexit 3\n");
    let driver = Generic::new(spec(bin, &[], PromptIn::Stdin, OutputFormat::Text));
    let (events, _handle) = start(&driver, &dir, "hello there\n", None);
    let events = wait(&events);
    contract(&events);
    assert_eq!(texts(&events), ["You said: hello there", "Bye."]);
    assert!(matches!(events.last(), Some(AgentEvent::Finished { ok: false, .. })), "a non-zero exit is a failed run");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_typed_prompt_waits_for_the_prompt_and_ends_when_it_shows_again() {
    let dir = temp("typed");
    let bin = script(&dir, "repl", "echo 'Welcome to repl'\nwhile true; do printf 'repl> '; read line || exit 0; echo \"Working on: $line\"; echo; echo 'Finished.'; done\n");
    let driver = Generic::new(AgentSpec { done_marker: Some("repl>".into()), version_args: vec![], ..spec(bin, &[], PromptIn::Typed, OutputFormat::Text) });
    assert!(driver.detect().live_input, "typed agents take messages mid-run");
    let (events, _handle) = start(&driver, &dir, "add a test", None);
    let events = wait(&events);
    contract(&events);
    assert_eq!(texts(&events), ["Welcome to repl", "Working on: add a test", "Finished."]);
    assert!(matches!(events.last(), Some(AgentEvent::Finished { ok: true, .. })));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_lists_come_from_the_cli_or_the_preset() {
    let listed = tl_agents::drivers::generic::parse_models(&fixture("opencode/models.txt"));
    assert_eq!(listed.len(), 13, "recorded from `opencode models`");
    assert_eq!(listed[0], "opencode/big-pickle");
    assert_eq!(tl_agents::drivers::generic::parse_models("Available models:\n  - sonnet-4.5  (default)\n  * gpt-5\n\nauto\n"), ["sonnet-4.5", "gpt-5", "auto"]);

    let dir = temp("models");
    let bin = script(&dir, "lister", "if [ \"$1\" = models ]; then echo 'acme/fast'; echo 'acme/smart'; exit 0; fi\nexit 1\n");
    let listing = Generic::new(AgentSpec { list_models: vec!["models".into()], models: vec!["fallback".into()], ..spec(bin.clone(), &["{prompt}"], PromptIn::Argument, OutputFormat::Text) });
    let ids: Vec<String> = listing.models().models.into_iter().map(|m| m.id).collect();
    assert_eq!(ids, ["acme/fast", "acme/smart"]);
    let broken = Generic::new(AgentSpec { list_models: vec!["nope".into()], models: vec!["fallback".into()], ..spec(bin, &["{prompt}"], PromptIn::Argument, OutputFormat::Text) });
    assert_eq!(broken.models().models.len(), 1, "a CLI that can't list falls back to the preset's models");
    let gemini = Generic::new(preset("gemini"));
    assert_eq!(gemini.models().models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["auto", "pro", "flash", "flash-lite"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_json_session_takes_messages_mid_run_and_ends_after_the_last_answer() {
    let dir = temp("json-input");
    let bin = script(
        &dir,
        "json-agent",
        r#"echo '{"type":"system","subtype":"init","session_id":"s-json"}'
while IFS= read -r line; do
  text=$(printf '%s' "$line" | sed 's/.*"text":"\([^"]*\)".*/\1/')
  sleep 0.5
  echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"got $text\"}]}}"
  echo "{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"got $text\",\"usage\":{\"input_tokens\":10,\"output_tokens\":2}}"
done
"#,
    );
    let driver = Generic::new(AgentSpec { version_args: vec![], ..spec(bin, &["--stream-json-input"], PromptIn::Json, OutputFormat::JsonLines) });
    assert!(driver.detect().live_input);
    assert_eq!(driver.detect().version, None, "without version arguments the program isn't started just to look");
    let (events, handle) = start(&driver, &dir, "one", None);
    handle.send("two").expect("taken while it works");
    let events = wait(&events);
    contract(&events);
    assert_eq!(events[0], AgentEvent::Session("s-json".into()));
    assert_eq!(texts(&events), ["got one", "got two"], "each message answered once, the result not repeated");
    assert!(events.contains(&AgentEvent::Usage(TokenUsage { input_tokens: 20, cached_input_tokens: 0, output_tokens: 4 })));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { ok: true, summary: Some(s), .. }) if s == "got two"));
    assert!(handle.send("three").is_err(), "nothing goes in after the end");
    let _ = std::fs::remove_dir_all(&dir);
}
