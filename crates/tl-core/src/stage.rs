use crate::event::ShipMethod;
use crate::feature::ThreadFacts;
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

fn view(id: StageId, status: StageStatus, note: impl Into<String>) -> StageView {
    StageView { id, status, note: note.into() }
}

struct SpecStage;
impl Stage for SpecStage {
    fn id(&self) -> StageId {
        StageId::Spec
    }
    fn view(&self, f: &ThreadFacts) -> StageView {
        if f.spec_approved {
            view(self.id(), StageStatus::Done, "Approved")
        } else if f.run_running && f.run_purpose == crate::event::RunPurpose::SpecReview {
            view(self.id(), StageStatus::Active, format!("{} reviewing the spec", f.agent_label()))
        } else if f.open_questions > 0 {
            view(self.id(), StageStatus::NeedsYou, format!("Answer {} question{}", f.open_questions, if f.open_questions == 1 { "" } else { "s" }))
        } else {
            view(self.id(), StageStatus::NeedsYou, "Draft · approve to build")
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
            view(self.id(), StageStatus::Waiting, "Waiting")
        } else if let Some(key) = &f.design_approved {
            view(self.id(), StageStatus::Done, format!("Design {key} approved"))
        } else if f.designing() {
            view(self.id(), StageStatus::Active, format!("{} drafting designs", f.agent_label()))
        } else if !f.design_open() {
            view(self.id(), StageStatus::Skipped, "Skipped")
        } else if f.design_ready {
            view(self.id(), StageStatus::NeedsYou, "Pick a design")
        } else if f.design_rounds > 0 {
            view(self.id(), StageStatus::Failed, "No designs came back")
        } else {
            view(self.id(), StageStatus::NeedsYou, "Draft designs, or skip to build")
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
            return view(self.id(), StageStatus::Waiting, "Waiting for design");
        }
        let running = f.run_running && f.run_purpose == crate::event::RunPurpose::Build;
        match (f.spec_approved, running, f.last_run_ok) {
            (false, false, _) => view(self.id(), StageStatus::Waiting, "Waiting"),
            (_, true, _) => view(self.id(), StageStatus::Active, format!("{} working", f.agent_label())),
            (true, false, None) => view(self.id(), StageStatus::NeedsYou, "Ready · message the agent"),
            (_, false, Some(false)) => view(self.id(), StageStatus::Failed, "Last run failed"),
            (_, false, Some(true)) if files > 0 => view(self.id(), StageStatus::Done, format!("{files} files changed")),
            (_, false, Some(true)) => view(self.id(), StageStatus::NeedsYou, "No changes yet"),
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
            view(self.id(), StageStatus::Waiting, "Waiting")
        } else if f.checks_running {
            view(self.id(), StageStatus::Active, "Running checks")
        } else if f.run_running && f.run_purpose == crate::event::RunPurpose::Verify {
            view(self.id(), StageStatus::Active, format!("{} checking the spec", f.agent_label()))
        } else if f.verified_ok == Some(true) && f.checks_ok != Some(false) {
            view(self.id(), StageStatus::Done, "Meets every done-when item")
        } else if f.qa_verified {
            view(self.id(), StageStatus::Done, "Verified by you")
        } else {
            match f.checks_ok {
                Some(true) => view(self.id(), StageStatus::Done, "Checks passed"),
                Some(false) => view(self.id(), StageStatus::Failed, "Checks failed"),
                None => view(self.id(), StageStatus::NeedsYou, "Run checks"),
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
            Some((ShipMethod::Merge, target)) => view(self.id(), StageStatus::Done, format!("Merged into {target}")),
            Some((ShipMethod::PullRequest, _)) => view(self.id(), StageStatus::Done, "Pull request open"),
            None if f.qa_done() => view(self.id(), StageStatus::NeedsYou, "Ready to ship"),
            None => view(self.id(), StageStatus::Waiting, "Waiting"),
        }
    }
}
