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
    /// A step of a feature (spec, design, build, checks) whose feature is no longer here.
    FeatureStep,
    DocsDraft,
    RulesDraft,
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

/// What Threadline wrote around or instead of a person's message when it started a run in a feature or drafted docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SentPrompt {
    SpecDraft,
    SpecReview,
    SpecAnswer,
    Verify,
    Build,
    Carried,
    Design,
    DesignRevision,
    Docs,
    RulesDraft,
    JourneyRepair,
    MergeMain,
    CiFix,
    ReviewFix,
    /// Only instructions added after the person's own words.
    Wrapped,
}

/// A message as it was sent: what kind of prompt Threadline built, and the person's own words inside it when there are any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub kind: SentPrompt,
    pub own: Option<String>,
}

/// How the prompts Threadline builds for a feature open, and the lines that fence the person's words inside them.
/// A test beside each builder keeps these true.
pub const SPEC_DRAFT_OPENER: &str = "Draft the spec for ";
pub const SPEC_REVIEW_OPENER: &str = "Review the spec for ";
pub const SPEC_ANSWER_OPENER: &str = "Answer my question about the spec for ";
pub const VERIFY_OPENER: &str = "Check whether the work on this branch meets each \"Done when\" item of ";
pub const BUILD_OPENER: &str = "You are building ";
pub const CARRIED_OPENER: &str = "We're continuing our conversation as ";
pub const DESIGN_OPENER: &str = "You are designing ";
pub const DESIGN_REVISION_OPENER: &str = "You are revising ONE design option for ";
pub const RULES_DRAFT_OPENER: &str = "This repository has no instructions for coding agents yet.";
pub const MERGE_MAIN_OPENER: &str = "Bring the latest `";
pub const CI_FIX_OPENER: &str = "Remote CI failed on pull request #";
pub const JOURNEY_REPAIR_MARK: &str = " changed on purpose, and its journey now fails.";
pub const DOCS_SHIPPED_OPENER: &str = "A feature has shipped: ";
/// How that prompt read before it had an opener of its own.
pub const DOCS_SHIPPED_MARK: &str = " has shipped. Find the project docs";
/// Every docs prompt tells the agent to answer with proposals only.
pub const DOCS_REPLY_MARK: &str = "Do not change any files: only reply with the proposed";
/// How the docs prompts open, for a session known only by its first line.
pub const DOCS_OPENERS: [&str; 12] = [
    "Bring the doc ",
    "This repository has almost no docs.",
    "One paragraph of the doc ",
    "Write an explanation page for the \"",
    "Write a reference page for the \"",
    "Write a how-to page for the main task people do in the \"",
    "Bring these docs of the \"",
    "Fix the broken links in these docs of the \"",
    "These docs of the \"",
    "Write the introduction of this repository's architecture overview",
    "Write a short welcome for someone new to this code",
    "Write the prose of the wiki page for the \"",
];
pub const HOW_TO_OPENER: &str = "Turn this answered question into a how-to page";
pub const MY_MESSAGE: &str = "My message:\n";
pub const MY_QUESTION: &str = "My question:\n";
pub const ANSWER_SHAPE: &str = "\n\nAnswer in a few short sentences.";
pub const CRITERIA_REMINDER_OPENER: &str = "(When you finish, end your reply with a criteria block";
pub const REPLY_LANGUAGE_OPENER: &str = "(Write your replies to me in Korean.";
pub const DESIGN_CHANGED_OPENER: &str = "(The design for this feature changed.";
pub const HANDOFF_OPENER: &str = "The previous session stopped at its plan limit";
pub const SPANS_OPENER: &str = "This feature spans ";
pub const SPANS_CLOSER: &str = "Keep each repository's changes inside its own folder.";

fn opener_of(text: &str) -> Option<SentPrompt> {
    let first: String = text.lines().next().unwrap_or("").chars().take(400).collect();
    // These name the feature next, so a person's "You are building a rocket" is not one of them.
    let named = [
        (SPEC_DRAFT_OPENER, SentPrompt::SpecDraft),
        (SPEC_REVIEW_OPENER, SentPrompt::SpecReview),
        (SPEC_ANSWER_OPENER, SentPrompt::SpecAnswer),
        (VERIFY_OPENER, SentPrompt::Verify),
        (BUILD_OPENER, SentPrompt::Build),
        (CARRIED_OPENER, SentPrompt::Carried),
        (DESIGN_REVISION_OPENER, SentPrompt::DesignRevision),
        (DESIGN_OPENER, SentPrompt::Design),
    ];
    let id_next = |rest: &str| rest.strip_prefix("FEAT-").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    if let Some((_, kind)) = named.iter().find(|(opener, _)| text.strip_prefix(opener).is_some_and(id_next)) {
        return Some(*kind);
    }
    let starts = [(RULES_DRAFT_OPENER, SentPrompt::RulesDraft), (MERGE_MAIN_OPENER, SentPrompt::MergeMain), (CI_FIX_OPENER, SentPrompt::CiFix), (REVIEW_REPLY_OPENER, SentPrompt::ReviewFix)];
    if let Some((_, kind)) = starts.iter().find(|(opener, _)| text.starts_with(opener)) {
        return Some(*kind);
    }
    if first.starts_with("The ") && first.contains(JOURNEY_REPAIR_MARK) {
        return Some(SentPrompt::JourneyRepair);
    }
    (text.starts_with(DOCS_SHIPPED_OPENER) || first.contains(DOCS_SHIPPED_MARK) || text.starts_with(HOW_TO_OPENER) || DOCS_OPENERS.iter().any(|o| text.starts_with(o)) || text.contains(DOCS_REPLY_MARK)).then_some(SentPrompt::Docs)
}

fn cut_at<'a>(text: &'a str, mark: &str) -> &'a str {
    text.find(mark).map_or(text, |at| &text[..at])
}

/// What Threadline put around a message before it reached the agent. `None` for a message that went as the person typed it.
pub fn sent_prompt(message: &str) -> Option<Sent> {
    let mut text = message.trim();
    let mut wrapped = false;
    if let Some(at) = text.rfind(REPLY_LANGUAGE_OPENER)
        && text.ends_with(')')
        && !text[at..].contains("\n\n")
    {
        text = text[..at].trim_end();
        wrapped = true;
    }
    if text.starts_with(SPANS_OPENER)
        && let Some(at) = text.find(SPANS_CLOSER)
    {
        text = text[at + SPANS_CLOSER.len()..].trim_start();
        wrapped = true;
    }
    let own_of = |part: &str| {
        let part = cut_at(part, &format!("\n\n{CRITERIA_REMINDER_OPENER}"));
        let part = cut_at(part, &format!("\n\n{HANDOFF_OPENER}")).trim();
        (!part.is_empty()).then(|| part.to_string())
    };
    match opener_of(text) {
        Some(kind @ (SentPrompt::Build | SentPrompt::Carried)) => {
            let own = text.split_once(&format!("\n\n{MY_MESSAGE}")).and_then(|(_, rest)| own_of(rest));
            match own.as_deref().and_then(opener_of) {
                Some(inner @ (SentPrompt::JourneyRepair | SentPrompt::MergeMain | SentPrompt::CiFix | SentPrompt::ReviewFix)) => Some(Sent { kind: inner, own: None }),
                _ => Some(Sent { kind, own }),
            }
        }
        Some(SentPrompt::SpecAnswer) => {
            let own = text.split_once(&format!("\n\n{MY_QUESTION}")).map(|(_, rest)| cut_at(rest, ANSWER_SHAPE).trim().to_string()).filter(|q| !q.is_empty());
            Some(Sent { kind: SentPrompt::SpecAnswer, own })
        }
        Some(kind) => Some(Sent { kind, own: None }),
        None => {
            let mut rest = text;
            if rest.starts_with(DESIGN_CHANGED_OPENER) {
                // The note, then (for a real-page option) one paragraph and a list about its temporary pages.
                rest = rest.split_once(")\n\n").map_or("", |(_, r)| r);
                if rest.starts_with("That option was built as a real page") {
                    rest = rest.split_once("\n\n").map_or("", |(_, r)| r);
                }
                wrapped = true;
            }
            let reminded = rest.contains(CRITERIA_REMINDER_OPENER);
            (wrapped || reminded).then(|| Sent { kind: SentPrompt::Wrapped, own: own_of(rest) })
        }
    }
}

/// What a session was for when its first message is a tool's prompt rather than a person's words. Works on the opening alone,
/// so a title cut to one line classifies the same as the whole message.
pub fn system_run(first_message: &str) -> Option<SystemRun> {
    let text = first_message.trim_start();
    if let Some((_, run)) = OWN.iter().find(|(opener, _)| text.starts_with(opener)) {
        return Some(*run);
    }
    match sent_prompt(text).map(|s| s.kind) {
        Some(SentPrompt::Wrapped) | None => {}
        Some(SentPrompt::Docs) => return Some(SystemRun::DocsDraft),
        Some(SentPrompt::RulesDraft) => return Some(SystemRun::RulesDraft),
        Some(_) => return Some(SystemRun::FeatureStep),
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
        SystemRun::FeatureStep => t!("A step of a feature that is no longer here", "지금은 없는 기능의 작업"),
        SystemRun::DocsDraft => t!("Drafting docs", "문서 초안 쓰기"),
        SystemRun::RulesDraft => t!("Drafting AGENTS.md", "AGENTS.md 초안 쓰기"),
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
    fn a_prompt_threadline_built_is_told_from_the_words_inside_it() {
        let note = "\n\n(Write your replies to me in Korean. Keep code, identifiers, file names, commit messages and any JSON blocks in English.)";
        let reminder = "\n\n(When you finish, end your reply with a criteria block with exactly one entry for each of these 2 \"Done when\" items:\n- [dw-1] Exports retry\n```criteria\n[]\n```)";
        let build = format!("You are building FEAT-3: Retry exports.\n\nApproved spec:\nRetry exports\n\nMy message:\nStart with the table{reminder}{note}");
        assert_eq!(sent_prompt(&build), Some(Sent { kind: SentPrompt::Build, own: Some("Start with the table".into()) }));
        let spanning = format!("This feature spans 2 repositories. You're in shop (the current folder). Make the changes each repository needs in its own folder:\n- web: /w (branch b)\nKeep each repository's changes inside its own folder.\n\n{build}");
        assert_eq!(sent_prompt(&spanning).map(|s| s.kind), Some(SentPrompt::Build));
        assert_eq!(sent_prompt(&format!("Add a column for retries{reminder}{note}")), Some(Sent { kind: SentPrompt::Wrapped, own: Some("Add a column for retries".into()) }));
        assert_eq!(sent_prompt(&format!("(The design for this feature changed. Follow the approved design in a.html (A).)\n\nMatch the header{note}")), Some(Sent { kind: SentPrompt::Wrapped, own: Some("Match the header".into()) }));
        assert_eq!(sent_prompt("Draft the spec for FEAT-3: Retry exports. Read the code it touches so the spec is concrete."), Some(Sent { kind: SentPrompt::SpecDraft, own: None }));
        let ask = "Answer my question about the spec for FEAT-3: Retry exports. Read the code.\n\nSpec:\nRetry\n\nMy question:\nIs the reason required?\n\nAnswer in a few short sentences. If the answer means…";
        assert_eq!(sent_prompt(ask), Some(Sent { kind: SentPrompt::SpecAnswer, own: Some("Is the reason required?".into()) }));
        let merge = format!("You are building FEAT-3: Retry exports.\n\nMy message:\n{}", crate::branch::conflicts_prompt("main", &["a.py".into()]));
        assert_eq!(sent_prompt(&merge), Some(Sent { kind: SentPrompt::MergeMain, own: None }));
        assert_eq!(sent_prompt(&crate::rules::starter_prompt(&[])).map(|s| s.kind), Some(SentPrompt::RulesDraft));
        assert_eq!(sent_prompt("The Cart screen (/cart) changed on purpose, and its journey now fails. Update the journey").map(|s| s.kind), Some(SentPrompt::JourneyRepair));
        assert_eq!(sent_prompt("Bring the doc docs/guide.md (\"Guide\") up to date with the code.").map(|s| s.kind), Some(SentPrompt::Docs));
        assert_eq!(sent_prompt("Add a column for retries"), None);
        assert_eq!(sent_prompt("You are building a rocket, right?"), None);
        assert_eq!(sent_prompt("Why did the checks fail?\n\n(see the log)"), None);
    }

    #[test]
    fn a_session_threadline_opened_is_never_named_by_its_prompt() {
        assert_eq!(system_run("Draft the spec for FEAT-9: Retry exports. Read the code it touches so the spec is…"), Some(SystemRun::FeatureStep));
        assert_eq!(system_run("You are building FEAT-9: Retry exports."), Some(SystemRun::FeatureStep));
        assert_eq!(system_run("Bring the doc docs/guide.md (\"Guide\") up to date with the code. These files it points…"), Some(SystemRun::DocsDraft));
        assert_eq!(system_run("FEAT-2: Retry exports has shipped. Find the project docs this change makes wrong or incomplete, and draft"), Some(SystemRun::DocsDraft));
        assert_eq!(system_run("A feature has shipped: FEAT-2: A title long enough that the first line is cut before it"), Some(SystemRun::DocsDraft));
        assert_eq!(system_run(&crate::rules::starter_prompt(&[])), Some(SystemRun::RulesDraft));
        assert_eq!(system_run("Add a column for retries\n\n(Write your replies to me in Korean. Keep code in English.)"), None);
        assert_eq!(system_run("Draft a spec for the retries"), None);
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
