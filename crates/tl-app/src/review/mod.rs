mod pack;

use tl_core::t;
use crate::session::{prompt, SendOptions};
use crate::{App, AppError, AppResult};
use tl_core::spec::{SpecSuggestion, SuggestionKind};
use tl_core::{EventKind, FeatureId, FeatureView, RunPurpose};

impl App {
    /// The agent reads the draft spec and the code, read-only, and asks about gaps.
    pub fn review_spec(&self, id: &FeatureId) -> AppResult<FeatureView> {
        self.review_spec_with(id, None)
    }

    /// Like `review_spec`, with a chosen agent; none uses the repository's default.
    pub fn review_spec_with(&self, id: &FeatureId, agent: Option<String>) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        if feature.spec_approved {
            return Err(AppError::Rejected(t!("The spec is already approved.", "스펙을 이미 승인했어요.")));
        }
        let sent = self.record(id, EventKind::MessageSent { text: "Review the spec and ask about anything unclear.".into() })?;
        let options = SendOptions { allow_commands: false, agent, ..SendOptions::default() };
        self.launch(id, &feature, sent.seq, prompt::review(&feature), RunPurpose::SpecReview, None, &options)
    }

    /// The agent writes the whole spec from the request, read-only; its questions come back like a review's.
    pub fn draft_spec(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        if feature.spec_approved {
            return Err(AppError::Rejected(t!("The spec is already approved.", "스펙을 이미 승인했어요.")));
        }
        if !tl_core::spec::is_thin(&feature.spec) {
            return Err(AppError::Rejected(t!("The spec is already written. Ask the agent to review it instead.", "스펙이 이미 있어요. 대신 검토를 요청해 주세요.")));
        }
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        let sent = self.record(id, EventKind::MessageSent { text: "Draft the spec from my request.".into() })?;
        let options = SendOptions { allow_commands: false, ..SendOptions::default() };
        self.launch(id, &feature, sent.seq, prompt::draft(&feature, &map), RunPurpose::SpecReview, None, &options)
    }

    /// The agent answers a question about the draft spec, read-only, and may suggest lines to add.
    pub fn ask_spec(&self, id: &FeatureId, question: &str) -> AppResult<FeatureView> {
        let question = question.trim();
        if question.is_empty() {
            return Err(AppError::Rejected(t!("Type a question first.", "먼저 질문을 입력해 주세요.")));
        }
        let feature = self.idle(id)?;
        if feature.spec_approved {
            return Err(AppError::Rejected(t!("The spec is already approved. Ask in the chat instead.", "스펙을 이미 승인했어요. 채팅에서 물어봐 주세요.")));
        }
        let sent = self.record(id, EventKind::MessageSent { text: question.into() })?;
        let options = SendOptions { allow_commands: false, ..SendOptions::default() };
        self.launch(id, &feature, sent.seq, prompt::ask(&feature, question), RunPurpose::SpecAsk, None, &options)
    }

    /// Adds a line the agent suggested to the spec, as a done-when item or a decision.
    pub fn add_to_spec(&self, id: &FeatureId, suggestion: &SpecSuggestion) -> AppResult<FeatureView> {
        let line = suggestion.text.trim();
        if line.is_empty() {
            return Err(AppError::Rejected(t!("There is nothing to add.", "추가할 내용이 없어요.")));
        }
        let heading = match suggestion.kind {
            SuggestionKind::Criterion => "Done when",
            SuggestionKind::Decision => "Decisions",
        };
        self.rewrite_spec(id, |feature| {
            if feature.spec_approved {
                return Err(AppError::Rejected(t!("The spec is approved. Reopen it before editing.", "스펙을 승인했어요. 고치려면 먼저 다시 열어 주세요.")));
            }
            Ok(tl_core::spec::with_item(&feature.spec, heading, line))
        })
    }

    pub fn answer_question(&self, id: &FeatureId, question: &str, answer: &str) -> AppResult<FeatureView> {
        let answer = answer.trim();
        if answer.is_empty() {
            return Err(AppError::Rejected(t!("Pick or type an answer first.", "먼저 답을 고르거나 입력해 주세요.")));
        }
        let feature = self.load(id)?;
        if feature.spec_approved {
            return Err(AppError::Rejected(t!("The spec is already approved.", "스펙을 이미 승인했어요.")));
        }
        let q = feature
            .questions
            .iter()
            .find(|q| q.id == question && q.answer.is_none())
            .ok_or_else(|| AppError::Rejected(t!("That question was already answered.", "이미 답한 질문이에요.")))?;
        let asked = q.question.clone();
        self.record(id, EventKind::SpecAnswered { id: question.into(), answer: answer.into() })?;
        self.rewrite_spec(id, |feature| Ok(with_decision(&feature.spec, &asked, answer)))
    }

    pub fn verify_spec(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        if feature.criteria.is_empty() {
            return Err(AppError::Rejected(t!("Add items under \"Done when\" in the spec first.", "먼저 스펙의 \"Done when\" 아래에 완료 조건을 추가해 주세요.")));
        }
        if !feature.build_started {
            return Err(AppError::Rejected(t!("Nothing has been built yet.", "아직 빌드한 게 없어요.")));
        }
        let sent = self.record(id, EventKind::MessageSent { text: "Check the work against each \"Done when\" item.".into() })?;
        let options = SendOptions::default();
        self.launch(id, &feature, sent.seq, prompt::verify(&feature), RunPurpose::Verify, None, &options)
    }
}

/// Answers become part of the spec, under a Decisions heading.
pub fn with_decision(spec: &str, question: &str, answer: &str) -> String {
    let line = format!("- {} → {}", question.trim(), answer);
    if spec.lines().any(|l| l == line) {
        return spec.to_string();
    }
    match spec.find("## Decisions") {
        Some(at) => {
            let end = spec[at..].find("\n## ").map(|rel| at + rel).unwrap_or(spec.len());
            let (head, tail) = spec.split_at(end);
            format!("{}\n{line}{tail}", head.trim_end())
        }
        None => format!("{}\n\n## Decisions\n{line}\n", spec.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::with_decision;

    #[test]
    fn decisions_collect_under_one_heading() {
        let once = with_decision("Spec\n\n## Done when\n- a\n", "Required?", "Yes");
        assert!(once.ends_with("## Decisions\n- Required? → Yes\n"));
        let twice = with_decision(&once, "Max length?", "40");
        assert_eq!(twice.matches("## Decisions").count(), 1);
        assert!(twice.contains("- Required? → Yes\n- Max length? → 40"));
    }
}
