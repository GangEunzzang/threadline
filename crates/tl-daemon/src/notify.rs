use tl_core::{t, AutomationNotice, RunOutcome};

pub fn text(notice: &AutomationNotice) -> String {
    match &notice.outcome {
        RunOutcome::Done { pr: Some(_), .. } => t!("Opened a pull request.", "PR을 열었어요."),
        RunOutcome::Done { files: 0, .. } => t!("Done. Nothing needed changing.", "완료. 바꿀 게 없었어요."),
        RunOutcome::Done { files, .. } => t!("Done. {files} files changed.", "완료. 파일 {files}개를 바꿨어요."),
        RunOutcome::NeedsYou { checks_failed: true } => t!("Checks failed. It’s waiting for you.", "점검에 실패했어요. 확인이 필요해요."),
        RunOutcome::NeedsYou { .. } => t!("The agent asked a question.", "에이전트가 질문했어요."),
        RunOutcome::Failed { reason } => {
            let reason: String = reason.chars().take(140).collect();
            t!("Failed: {reason}", "실패: {reason}")
        }
        _ => String::new(),
    }
}

/// A macOS notification, for when no Threadline window is open to show one.
pub fn post(notice: &AutomationNotice) {
    post_text(&notice.name, &text(notice));
}

pub fn post_text(title: &str, body: &str) {
    if body.is_empty() || cfg!(test) || std::env::var_os("THREADLINE_NO_MAC_NOTIFY").is_some() {
        return;
    }
    let _ = std::process::Command::new("osascript")
        .args(["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run", title, body])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .and_then(|mut c| c.wait());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_the_run_ended() {
        let notice = |outcome| AutomationNotice { automation: "a".into(), name: "Nightly".into(), outcome, feature: None };
        assert_eq!(text(&notice(RunOutcome::Done { pr: Some("u".into()), files: 2 })), "Opened a pull request.");
        assert_eq!(text(&notice(RunOutcome::Done { pr: None, files: 3 })), "Done. 3 files changed.");
        assert!(text(&notice(RunOutcome::Failed { reason: "x".repeat(400) })).len() < 160);
        assert_eq!(text(&notice(RunOutcome::Running)), "");
    }
}
