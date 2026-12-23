//! Tells what a tool wrote for an agent from what a person typed, so a tool's own prompt never shows as the person's words.

use crate::housekeeping::SideKind;
use crate::t;
use serde::{Deserialize, Serialize};

/// What a session that no person started was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SystemRun {
    Tidy,
    DocsSort,
    DocsAnswer,
    RuleSummary,
    RuleName,
    ReportWording,
    ReviewReply,
    AgentTrial,
    /// Another app asking for a name or a summary of a chat.
    Naming,
}

impl From<SideKind> for SystemRun {
    fn from(kind: SideKind) -> Self {
        match kind {
            SideKind::Tidy => Self::Tidy,
            SideKind::RuleSummary => Self::RuleSummary,
            SideKind::RuleName => Self::RuleName,
            SideKind::ReportWording => Self::ReportWording,
            SideKind::ReviewReply => Self::ReviewReply,
            SideKind::DocsAnswer => Self::DocsAnswer,
            SideKind::DocsSort => Self::DocsSort,
            SideKind::AgentTrial => Self::AgentTrial,
        }
    }
}

/// How each of Threadline's own prompts outside a feature's chat opens. A test beside each prompt keeps these true.
pub const TIDY_OPENER: &str = "Tidy this project's app map and docs index.";
pub const DOCS_SORT_OPENER: &str = "Sort these project docs.";
pub const DOCS_ANSWER_OPENER: &str = "Answer this question about the repository, using only the numbered passages below.";
pub const RULE_SUMMARY_OPENER: &str = "Summarise this instruction file for a person skimming a list of rules.";
pub const RULE_NAME_OPENER: &str = "A person keeps correcting coding agents with messages like these:";
pub const REPORT_WORDING_OPENER: &str = "Rewrite the wording of this work report";
pub const REVIEW_REPLY_OPENER: &str = "A review conversation";

const OWN: [(&str, SystemRun); 7] = [
    (TIDY_OPENER, SystemRun::Tidy),
    (DOCS_SORT_OPENER, SystemRun::DocsSort),
    (DOCS_ANSWER_OPENER, SystemRun::DocsAnswer),
    (RULE_SUMMARY_OPENER, SystemRun::RuleSummary),
    (RULE_NAME_OPENER, SystemRun::RuleName),
    (REPORT_WORDING_OPENER, SystemRun::ReportWording),
    (REVIEW_REPLY_OPENER, SystemRun::ReviewReply),
];

/// How other tools open when they ask an agent to name or sum up a chat, in lower case.
const NAMING: [&str; 9] = [
    "name this chat",
    "name this conversation",
    "name this session",
    "generate a title for",
    "generate a short title",
    "generate a concise title",
    "write a title for this",
    "summarize this conversation",
    "summarise this conversation",
];

/// What a session was for when its first message is a tool's prompt rather than a person's words. Works on the opening alone,
/// so a title cut to one line classifies the same as the whole message.
pub fn system_run(first_message: &str) -> Option<SystemRun> {
    let text = first_message.trim_start();
    if let Some((_, run)) = OWN.iter().find(|(opener, _)| text.starts_with(opener)) {
        return Some(*run);
    }
    let head: String = text.chars().take(48).collect::<String>().to_lowercase();
    NAMING.iter().any(|n| head.starts_with(n)).then_some(SystemRun::Naming)
}

/// What a system run was for, in words, for a title where the tool's prompt would otherwise show.
pub fn run_label(run: SystemRun) -> String {
    match run {
        SystemRun::Tidy => t!("Looking for map and docs clean-ups", "지도·문서 정리 제안 찾기"),
        SystemRun::DocsSort => t!("Sorting docs by type", "문서 종류 분류"),
        SystemRun::DocsAnswer => t!("Answering a question from the docs", "문서에 물은 질문 답하기"),
        SystemRun::RuleSummary => t!("Summarising a rule file", "규칙 파일 요약"),
        SystemRun::RuleName => t!("Wording a rule from corrections", "교정에서 규칙 문장 만들기"),
        SystemRun::ReportWording => t!("Wording a work report", "작업 보고서 다듬기"),
        SystemRun::ReviewReply => t!("Drafting a review reply", "리뷰 답글 초안"),
        SystemRun::AgentTrial => t!("Trying an agent", "에이전트 시험 실행"),
        SystemRun::Naming => t!("Naming a chat for another app", "다른 앱의 대화 제목 짓기"),
    }
}

fn bare_link(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() || line.contains(char::is_whitespace) {
        return false;
    }
    let lower = line.to_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("file://") || line.starts_with('/') || line.starts_with("~/")
}

/// A link or a path said in words: the file's name, or the site it leads to.
fn described(link: &str) -> String {
    let link = link.trim();
    let lower = link.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let host = link.split("//").nth(1).and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("").trim_start_matches("www.");
        return if host.is_empty() { t!("A link", "링크") } else { t!("A link to {host}", "{host} 링크") };
    }
    let path = link.trim_start_matches("file://").split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    let name = path.rsplit('/').next().unwrap_or("");
    if name.is_empty() { t!("A file", "파일") } else { name.to_string() }
}

/// The line of a person's message that says what they wanted: the first that is more than a link or a path.
/// A message that is only links is named by the first one's file or site, never by the raw address.
pub fn human_title(message: &str) -> String {
    let lines: Vec<&str> = message.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    match lines.iter().find(|l| !bare_link(l)) {
        Some(line) => (*line).to_string(),
        None => lines.first().map(|l| described(l)).unwrap_or_default(),
    }
}

/// Whether a message says something in words, rather than being only links and paths.
pub fn says_something(message: &str) -> bool {
    message.lines().any(|l| !l.trim().is_empty() && !bare_link(l))
}

/// A stored title as it should read: a title that is itself a bare link is said in words.
pub fn shown_title(title: &str) -> String {
    if bare_link(title) { described(title) } else { title.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tools_prompt_is_not_a_persons_message() {
        assert_eq!(system_run("Tidy this project's app map and docs index. Both were drafted by rules…"), Some(SystemRun::Tidy));
        assert_eq!(system_run("  Name this chat from the user's first request."), Some(SystemRun::Naming));
        assert_eq!(system_run("Generate a concise title for the following conversation"), Some(SystemRun::Naming));
        assert_eq!(system_run("A review conversation on src/cart.ts:12 on https://example.test/pull/7:"), Some(SystemRun::ReviewReply));
        assert_eq!(system_run("Tidy the cart module, please"), None);
        assert_eq!(system_run("Can you name this chat widget component better?"), None);
        assert_eq!(system_run(""), None);
    }

    #[test]
    fn threadlines_own_prompts_open_the_way_they_are_recognised() {
        assert_eq!(system_run(&crate::ask::prompt("How do refunds work?", &[])), Some(SystemRun::DocsAnswer));
        assert_eq!(system_run(&crate::report::polish_prompt("# Report")), Some(SystemRun::ReportWording));
        assert_eq!(system_run(&crate::rules::summary_prompt("AGENTS.md", "Use pnpm.")), Some(SystemRun::RuleSummary));
    }

    #[test]
    fn a_title_is_a_sentence_never_a_bare_address() {
        assert_eq!(human_title("file:///Users/mina/notes/plan.md\n\nTurn this plan into tasks"), "Turn this plan into tasks");
        crate::i18n::in_language(false, || {
            assert_eq!(human_title("https://example.test/artifact/abc123"), "A link to example.test");
            assert_eq!(human_title("file:///Users/mina/notes/plan.md"), "plan.md");
            assert_eq!(human_title("/Users/mina/shop/README.md"), "README.md");
            assert_eq!(shown_title("https://www.example.test/a/b?c=1"), "A link to example.test");
        });
        crate::i18n::in_language(true, || assert_eq!(human_title("https://example.test/x"), "example.test 링크"));
        assert_eq!(human_title("Why is stock cached 60 s?"), "Why is stock cached 60 s?");
        assert_eq!(human_title("See https://example.test/x for the spec"), "See https://example.test/x for the spec");
        assert_eq!(shown_title("Coupon stacking rules"), "Coupon stacking rules");
        assert!(says_something("/tmp/a.md\nsum this up") && !says_something("/tmp/a.md\n\nhttps://example.test/x"));
    }
}
