use crate::event::ShipMethod;
use crate::t;
use crate::feature::ThreadFacts;
use crate::say::Say;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StageId {
    Spec,
    Design,
    Build,
    Qa,
    Ship,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StageStatus {
    Done,
    Active,
    NeedsYou,
    Failed,
    Waiting,
    Skipped,
}

impl StageStatus {
    pub fn wants_attention(self) -> bool {
        matches!(self, Self::NeedsYou | Self::Failed)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StageView {
    pub id: StageId,
    pub status: StageStatus,
    pub note: String,
    /// The note as a code, for the phone's own copy.
    pub say: Say,
}

pub trait Stage: Send + Sync {
    fn id(&self) -> StageId;
    fn view(&self, facts: &ThreadFacts) -> StageView;
}

pub fn registry() -> Vec<Box<dyn Stage>> {
    vec![
        Box::new(SpecStage),
        Box::new(DesignStage),
        Box::new(BuildStage),
        Box::new(QaStage),
        Box::new(ShipStage),
    ]
}

fn view(id: StageId, status: StageStatus, say: Say, note: impl Into<String>) -> StageView {
    StageView { id, status, note: note.into(), say }
}

struct SpecStage;
impl Stage for SpecStage {
    fn id(&self) -> StageId {
        StageId::Spec
    }
    fn view(&self, f: &ThreadFacts) -> StageView {
        if f.spec_approved {
            view(self.id(), StageStatus::Done, Say::new("spec_approved"), t!("Approved", "승인했어요"))
        } else if f.run_running && f.run_purpose == crate::event::RunPurpose::SpecReview {
            view(self.id(), StageStatus::Active, Say::new("spec_reviewing").with("agent", f.agent_label()), t!("{} reviewing the spec", "{}이(가) 스펙을 검토하고 있어요", f.agent_label()))
        } else if f.run_running && f.run_purpose == crate::event::RunPurpose::SpecAsk {
            view(self.id(), StageStatus::Active, Say::new("spec_answering").with("agent", f.agent_label()), t!("{} answering about the spec", "{}이(가) 스펙 질문에 답하고 있어요", f.agent_label()))
        } else if f.open_questions > 0 {
            view(self.id(), StageStatus::NeedsYou, Say::new("spec_questions").with("n", f.open_questions), {
                let n = f.open_questions;
                if n == 1 { t!("Answer {n} question", "질문 {n}개에 답해 주세요") } else { t!("Answer {n} questions", "질문 {n}개에 답해 주세요") }
            })
        } else {
            view(self.id(), StageStatus::NeedsYou, Say::new("spec_draft"), t!("Draft · approve to build", "초안이에요 · 승인하면 빌드해요"))
        }
    }
}

struct DesignStage;
impl Stage for DesignStage {
    fn id(&self) -> StageId {
        StageId::Design
    }
    fn view(&self, f: &ThreadFacts) -> StageView {
        if !f.spec_approved {
            view(self.id(), StageStatus::Waiting, Say::new("waiting"), t!("Waiting", "대기 중이에요"))
        } else if let Some(key) = &f.design_approved {
            view(self.id(), StageStatus::Done, Say::new("design_approved").with("key", key), t!("Design {key} approved", "디자인 시안 {key} 승인했어요"))
        } else if let (true, Some(key)) = (f.designing(), &f.design_revising) {
            view(self.id(), StageStatus::Active, Say::new("design_revising").with("agent", f.agent_label()).with("key", key), t!("{} revising option {key}", "{}이(가) 시안 {key}을(를) 고치고 있어요", f.agent_label()))
        } else if f.designing() {
            view(self.id(), StageStatus::Active, Say::new("design_drafting").with("agent", f.agent_label()), t!("{} drafting designs", "{}이(가) 디자인 시안을 만들고 있어요", f.agent_label()))
        } else if !f.design_open() {
            view(self.id(), StageStatus::Skipped, Say::new("design_skipped"), t!("Skipped", "건너뛰었어요"))
        } else if f.design_ready {
            view(self.id(), StageStatus::NeedsYou, Say::new("design_pick"), t!("Pick a design", "디자인 시안을 골라 주세요"))
        } else if f.design_rounds > 0 {
            view(self.id(), StageStatus::Failed, Say::new("design_none"), t!("No designs came back", "디자인 시안이 오지 않았어요"))
        } else {
            view(self.id(), StageStatus::NeedsYou, Say::new("design_draft_or_skip"), t!("Draft designs, or skip to build", "디자인 시안을 만들거나 건너뛰고 빌드해 주세요"))
        }
    }
}

struct BuildStage;
impl Stage for BuildStage {
    fn id(&self) -> StageId {
        StageId::Build
    }
    fn view(&self, f: &ThreadFacts) -> StageView {
        let files = f.files_changed;
        if f.spec_approved && f.design_open() {
            return view(self.id(), StageStatus::Waiting, Say::new("build_waiting_design"), t!("Waiting for design", "디자인을 기다리고 있어요"));
        }
        let running = f.run_running && f.run_purpose == crate::event::RunPurpose::Build;
        if !running && f.last_run_ok == Some(false) {
            match f.limit_paused {
                Some(true) => return view(self.id(), StageStatus::Waiting, Say::new("limit_resumes"), t!("Hit the rate limit · goes on after the reset", "사용 한도 도달 · 초기화 후 재개")),
                Some(false) => return view(self.id(), StageStatus::NeedsYou, Say::new("limit_hit"), t!("Hit the rate limit", "사용 한도 도달")),
                None => {}
            }
        }
        if f.gate {
            return view(self.id(), StageStatus::NeedsYou, Say::new("build_gate"), t!("Needs your decision", "결정이 필요해요"));
        }
        match f.asked {
            Some(crate::feature::AskKind::Question) if !running => return view(self.id(), StageStatus::NeedsYou, Say::new("build_asked"), t!("The agent asked you something", "에이전트가 물어본 게 있어요")),
            Some(crate::feature::AskKind::Permission) if !running => return view(self.id(), StageStatus::NeedsYou, Say::new("build_permission"), t!("The agent needs permission", "에이전트에게 권한이 필요해요")),
            Some(crate::feature::AskKind::Computer) => return view(self.id(), StageStatus::NeedsYou, Say::new("build_computer"), t!("The agent wants to use an app", "에이전트가 앱 사용을 요청했어요")),
            _ => {}
        }
        match (f.spec_approved, running, f.last_run_ok) {
            (false, false, _) => view(self.id(), StageStatus::Waiting, Say::new("waiting"), t!("Waiting", "대기 중이에요")),
            (_, true, _) => view(self.id(), StageStatus::Active, Say::new("build_working").with("agent", f.agent_label()), t!("{} working", "{}이(가) 작업하고 있어요", f.agent_label())),
            (true, false, None) => view(self.id(), StageStatus::NeedsYou, Say::new("build_ready"), t!("Ready · message the agent", "준비됐어요 · 에이전트에게 메시지를 보내 주세요")),
            (_, false, Some(false)) => {
                let end = f.last_run_end.unwrap_or(crate::event::RunEnd::Unknown);
                let status = if end.failed() { StageStatus::Failed } else { StageStatus::NeedsYou };
                view(self.id(), status, crate::run_end::stage_say(end), crate::run_end::stage_note(end))
            }
            (_, false, Some(true)) if files > 0 => {
                let changed = if files == 1 { t!("1 file changed", "파일 1개를 바꿨어요") } else { t!("{files} files changed", "파일 {files}개를 바꿨어요") };
                let drafts = match f.drafts_changed {
                    0 => String::new(),
                    1 => t!(" + 1 design draft", " + 디자인 시안 1개"),
                    n => t!(" + {n} design drafts", " + 디자인 시안 {n}개"),
                };
                view(self.id(), StageStatus::Done, Say::new("files_changed").with("n", files).with("drafts", f.drafts_changed), format!("{changed}{drafts}"))
            }
            (_, false, Some(true)) => view(self.id(), StageStatus::NeedsYou, Say::new("build_no_changes"), t!("No changes yet", "아직 바뀐 게 없어요")),
        }
    }
}

struct QaStage;
impl Stage for QaStage {
    fn id(&self) -> StageId {
        StageId::Qa
    }
    fn view(&self, f: &ThreadFacts) -> StageView {
        if !f.build_done() {
            view(self.id(), StageStatus::Waiting, Say::new("waiting"), t!("Waiting", "대기 중이에요"))
        } else if f.checks_running {
            view(self.id(), StageStatus::Active, Say::new("checks_running"), t!("Running checks", "점검하고 있어요"))
        } else if f.run_running && f.run_purpose == crate::event::RunPurpose::Verify {
            view(self.id(), StageStatus::Active, Say::new("qa_checking").with("agent", f.agent_label()), t!("{} checking the spec", "{}이(가) 스펙대로인지 확인하고 있어요", f.agent_label()))
        } else if f.verified_ok == Some(true) && f.checks_ok != Some(false) {
            view(self.id(), StageStatus::Done, Say::new("qa_meets_all"), t!("Meets every done-when item", "완료 조건을 모두 채웠어요"))
        } else if f.qa_verified {
            view(self.id(), StageStatus::Done, Say::new("qa_verified"), t!("Verified by you", "직접 확인했어요"))
        } else {
            match f.checks_ok {
                Some(true) => view(self.id(), StageStatus::Done, Say::new("checks_passed"), t!("Checks passed", "점검을 통과했어요")),
                Some(false) => view(self.id(), StageStatus::Failed, Say::new("checks_failed"), t!("Checks failed", "점검에 실패했어요")),
                None => view(self.id(), StageStatus::NeedsYou, Say::new("qa_run_checks"), t!("Run checks", "점검을 실행해 주세요")),
            }
        }
    }
}

struct ShipStage;
impl Stage for ShipStage {
    fn id(&self) -> StageId {
        StageId::Ship
    }
    fn view(&self, f: &ThreadFacts) -> StageView {
        match &f.shipped {
            Some((ShipMethod::Merge, target)) => view(self.id(), StageStatus::Done, Say::new("ship_merged").with("target", target), t!("Merged into {target}", "{target}에 병합했어요")),
            Some((ShipMethod::PullRequest, _)) if f.pr_merged => view(self.id(), StageStatus::Done, Say::new("ship_merged_github"), t!("Merged on GitHub", "GitHub에서 병합했어요")),
            Some((ShipMethod::PullRequest, _)) if f.pr_closed => view(self.id(), StageStatus::NeedsYou, Say::new("ship_pr_closed"), t!("Pull request closed", "PR이 닫혔어요")),
            Some((ShipMethod::PullRequest, _)) if f.pr_failing => view(self.id(), StageStatus::Failed, Say::new("ship_ci_failed"), t!("CI checks failed", "CI 점검에 실패했어요")),
            Some((ShipMethod::PullRequest, _)) => view(self.id(), StageStatus::Waiting, Say::new("ship_pr_open"), t!("Pull request open", "PR을 열었어요")),
            None if f.qa_done() && f.done_when_open.is_some() => {
                let (met, total) = f.done_when_open.unwrap_or_default();
                view(
                    self.id(),
                    StageStatus::NeedsYou,
                    Say::new("ship_unmet").with("met", met).with("total", total),
                    t!("{met} of {total} done-when items met", "완료 조건 {total}개 중 {met}개 충족"),
                )
            }
            None if f.qa_done() => view(self.id(), StageStatus::NeedsYou, Say::new("ship_ready"), t!("Ready to ship", "출시할 준비가 됐어요")),
            None => view(self.id(), StageStatus::Waiting, Say::new("waiting"), t!("Waiting", "대기 중이에요")),
        }
    }
}
