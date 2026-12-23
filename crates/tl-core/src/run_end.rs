//! What Threadline says about how a run ended. Every place that names it (the stage note, the lists, the chat, the
//! notifications, the phone) reads the reason through here, so a run somebody stopped is never called a failure.
use crate::event::RunEnd;
use crate::say::Say;
use crate::t;

/// The build stage's note for a run that did not finish.
pub fn stage_note(end: RunEnd) -> String {
    match end {
        RunEnd::Finished => t!("Finished", "끝났어요"),
        RunEnd::Failed => t!("Last run failed", "마지막 실행이 실패했어요"),
        RunEnd::Stopped => t!("You stopped the last run", "마지막 실행을 멈췄어요"),
        RunEnd::Interrupted => t!("Threadline stopped the last run", "Threadline이 마지막 실행을 멈췄어요"),
        RunEnd::Unknown => t!("Last run ended early", "마지막 실행이 중간에 끝났어요"),
    }
}

/// The same note as a code, for the phone to write in its own language.
pub fn stage_say(end: RunEnd) -> Say {
    Say::new(match end {
        RunEnd::Finished => "build_finished",
        RunEnd::Failed => "build_failed",
        RunEnd::Stopped => "build_stopped",
        RunEnd::Interrupted => "build_interrupted",
        RunEnd::Unknown => "build_ended",
    })
}

/// The notification for a run that ended. Nothing for one the person stopped: what you did yourself never pings you.
pub fn push_say(end: RunEnd) -> Option<Say> {
    Some(Say::new(match end {
        RunEnd::Finished => "run_done",
        RunEnd::Failed => "run_failed",
        RunEnd::Stopped => return None,
        RunEnd::Interrupted => "run_interrupted",
        RunEnd::Unknown => "run_ended",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_failure_is_called_one() {
        for end in [RunEnd::Finished, RunEnd::Stopped, RunEnd::Interrupted, RunEnd::Unknown] {
            let said = format!("{} {} {:?}", stage_note(end), stage_say(end).code, push_say(end).map(|s| s.code));
            assert!(!said.to_lowercase().contains("fail") && !said.contains("실패"), "{end:?} reads as a failure: {said}");
        }
        assert_eq!(stage_say(RunEnd::Failed).code, "build_failed");
        assert_eq!(push_say(RunEnd::Stopped), None);
    }

    #[test]
    fn an_event_without_a_reason_is_never_a_failure() {
        assert_eq!(RunEnd::of(true, None), RunEnd::Finished);
        assert_eq!(RunEnd::of(false, None), RunEnd::Unknown);
        assert_eq!(RunEnd::of(false, Some(RunEnd::Stopped)), RunEnd::Stopped);
        let old: crate::EventKind = serde_json::from_str(r#"{"type":"run_finished","run_id":"FEAT-1-run-2","ok":false,"summary":null,"duration_ms":3,"cost_usd":null}"#).expect("an event from before `end` opens");
        assert!(matches!(old, crate::EventKind::RunFinished { ok: false, end: None, .. }));
        let new = serde_json::to_string(&crate::EventKind::RunFinished { run_id: crate::RunId::new(&crate::FeatureId::from_number(1), 2), ok: false, summary: None, duration_ms: 3, cost_usd: None, end: Some(RunEnd::Stopped) }).expect("writes");
        assert!(new.contains(r#""end":"stopped""#), "{new}");
    }
}
