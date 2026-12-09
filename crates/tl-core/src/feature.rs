use crate::event::{DesignVariant, Event, EventKind, FileChange, RunPurpose, ShipMethod};
use crate::ids::{FeatureId, RunId};
use crate::stage::{registry, StageStatus, StageView};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default)]
pub struct ThreadFacts {
    pub spec_approved: bool,
    pub run_running: bool,
    pub run_purpose: RunPurpose,
    pub last_run_ok: Option<bool>,
    pub build_started: bool,
    pub design_rounds: usize,
    pub design_ready: bool,
    pub design_approved: Option<String>,
    pub design_skipped: bool,
    pub design_reopened: bool,
    pub design_to_build: bool,
    pub design_revising: Option<String>,
    pub open_questions: usize,
    pub verified_ok: Option<bool>,
    pub files_changed: usize,
    pub agent: Option<String>,
    pub checks_running: bool,
    pub checks_ok: Option<bool>,
    pub qa_verified: bool,
    pub shipped: Option<(ShipMethod, String)>,
}

impl ThreadFacts {
    pub fn build_done(&self) -> bool {
        let building = self.run_running && self.run_purpose == RunPurpose::Build;
        !building && self.build_started && self.last_run_ok == Some(true) && self.files_changed > 0
    }

    pub fn designing(&self) -> bool {
        self.run_running && self.run_purpose == RunPurpose::Design
    }

    /// Design is open until a design is approved or the feature moves on without one.
    pub fn design_open(&self) -> bool {
        self.design_approved.is_none() && !self.design_skipped && (!self.build_started || self.design_reopened)
    }

    pub fn qa_done(&self) -> bool {
        self.build_done() && (self.qa_verified || self.checks_ok == Some(true) || self.verified_ok == Some(true))
    }

    pub fn agent_label(&self) -> &str {
        match self.agent.as_deref() {
            Some("codex") => "Codex",
            _ => "Claude Code",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FeatureGroup {
    NeedsYou,
    InProgress,
    Shipped,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunState {
    pub run_id: RunId,
    pub agent: String,
    pub running: bool,
    pub purpose: RunPurpose,
    pub session_id: Option<String>,
    pub branch: String,
    pub worktree: String,
    pub base: String,
    /// The model the person chose for this run; none means the agent's default.
    pub model: Option<crate::model::ModelChoice>,
}

/// `stale` marks results recorded before the latest code change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ChecksView {
    pub command: String,
    pub running: bool,
    pub ok: Option<bool>,
    pub output: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub duration_ms: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub stale: bool,
}

/// The latest run of one map screen in the feature's folder. `stale` once the code changed after it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreenCheckView {
    pub screen: String,
    pub name: String,
    pub run: String,
    pub passed: bool,
    pub steps: u32,
    pub steps_passed: u32,
    pub auto: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ShipView {
    pub method: ShipMethod,
    pub commit: String,
    pub target: String,
    pub url: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub stale: bool,
}

/// A message waiting for the agent's current run to end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QueuedMessage {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    pub text: String,
    pub attachments: Vec<String>,
    pub allow_commands: bool,
    pub target: Option<crate::design::VariantTarget>,
    pub model: Option<crate::model::ModelChoice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QuestionView {
    pub id: String,
    pub question: String,
    pub options: Vec<String>,
    pub answer: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CriteriaView {
    pub purpose: RunPurpose,
    pub items: Vec<crate::spec::CriterionStatus>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignRound {
    pub round: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub brief: String,
    pub running: bool,
    pub variants: Vec<DesignVariant>,
    /// The option an agent is revising right now.
    pub revising: Option<String>,
    /// Every version of each revised option, oldest first; the last one per key is in `variants`.
    pub versions: Vec<VariantVersion>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VariantVersion {
    pub key: String,
    pub revision: u32,
    pub brief: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub variant: DesignVariant,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PinView {
    pub id: String,
    pub round: u32,
    pub key: String,
    pub x: u32,
    pub y: u32,
    pub text: String,
    pub by: crate::design::PinAuthor,
    pub resolved: bool,
    pub sent: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignView {
    pub screen: String,
    pub rounds: Vec<DesignRound>,
    pub approved: Option<DesignVariant>,
    pub skipped: bool,
    pub pins: Vec<PinView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ShipOptions {
    pub branch: String,
    pub target: String,
    pub merge_blocked: Option<String>,
    pub pull_request_blocked: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeatureView {
    pub id: FeatureId,
    pub title: String,
    pub spec: String,
    pub spec_approved: bool,
    pub stages: Vec<StageView>,
    pub group: FeatureGroup,
    pub status_line: String,
    pub last_run: Option<RunState>,
    pub files: Vec<FileChange>,
    pub build_started: bool,
    /// A design was approved after building started; the next build message points the agent at it.
    pub design_to_build: bool,
    pub worktree_kept: bool,
    pub issue: Option<crate::issues::Issue>,
    pub criteria: Vec<String>,
    pub questions: Vec<QuestionView>,
    pub queued: Vec<QueuedMessage>,
    pub context: Option<crate::model::ContextView>,
    pub reviewing: bool,
    pub progress: Option<CriteriaView>,
    pub design: Option<DesignView>,
    pub checks: Option<ChecksView>,
    /// Map screens this feature's runs checked, latest run per screen.
    pub screen_checks: Vec<ScreenCheckView>,
    pub qa_verified: bool,
    pub shipped: Option<ShipView>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
}

impl FeatureView {
    pub fn project(id: &FeatureId, events: &[Event]) -> Option<Self> {
        let mut title = None;
        let mut spec = String::new();
        let mut facts = ThreadFacts::default();
        let mut last_run: Option<RunState> = None;
        let mut files: Vec<FileChange> = Vec::new();
        let mut checks: Option<ChecksView> = None;
        let mut screen_checks: Vec<ScreenCheckView> = Vec::new();
        let mut design: Option<DesignView> = None;
        let mut questions: Vec<QuestionView> = Vec::new();
        let mut queued: Vec<QueuedMessage> = Vec::new();
        let mut context: Option<crate::model::ContextView> = None;
        let mut progress: Option<CriteriaView> = None;
        let mut worktree_kept = false;
        let mut issue = None;
        let mut shipped: Option<ShipView> = None;
        let created_ms = events.first()?.at_ms;
        let updated_ms = events.last()?.at_ms;

        for e in events {
            match &e.kind {
                EventKind::FeatureCreated { title: t, description } => {
                    title = Some(t.clone());
                    spec = description.clone();
                }
                EventKind::SpecEdited { body } => spec = body.clone(),
                EventKind::SpecApproved => facts.spec_approved = true,
                EventKind::RunStarted { run_id, agent, branch, worktree, base, purpose } => {
                    facts.run_running = true;
                    facts.run_purpose = *purpose;
                    if *purpose == RunPurpose::Build {
                        facts.build_started = true;
                        facts.design_to_build = false;
                    }
                    facts.agent = Some(agent.clone());
                    last_run = Some(RunState {
                        run_id: run_id.clone(),
                        agent: agent.clone(),
                        running: true,
                        purpose: *purpose,
                        session_id: last_run.as_ref().and_then(|r| r.session_id.clone()),
                        branch: branch.clone(),
                        worktree: worktree.clone(),
                        base: base.clone(),
                        model: None,
                    });
                }
                EventKind::AgentSession { session_id, .. } => {
                    if let Some(r) = last_run.as_mut() {
                        if r.session_id.as_ref().is_some_and(|s| s != session_id) {
                            context = None;
                        }
                        r.session_id = Some(session_id.clone());
                    }
                }
                EventKind::RunModel { model, .. } => {
                    if let Some(r) = last_run.as_mut() {
                        r.model = Some(model.clone());
                    }
                }
                EventKind::AgentUsage { used, window, model, .. } => {
                    let same_model = context.as_ref().is_some_and(|c| c.model == *model);
                    let window = window.or_else(|| context.as_ref().filter(|_| same_model).and_then(|c| c.window));
                    context = Some(crate::model::ContextView { used: *used, window, model: model.clone() });
                }
                EventKind::RunFinished { ok, .. } => {
                    facts.run_running = false;
                    match facts.run_purpose {
                        RunPurpose::Design => {
                            if let Some(r) = design.as_mut().and_then(|d| d.rounds.last_mut()) {
                                r.running = false;
                            }
                            for r in design.iter_mut().flat_map(|d| d.rounds.iter_mut()) {
                                r.revising = None;
                            }
                            facts.design_revising = None;
                        }
                        RunPurpose::Build => facts.last_run_ok = Some(*ok),
                        RunPurpose::SpecReview | RunPurpose::SpecAsk | RunPurpose::Verify | RunPurpose::Docs => {}
                    }
                    if let Some(r) = last_run.as_mut() {
                        r.running = false;
                    }
                }
                EventKind::FilesChanged { files: f, .. } => {
                    if *f != files {
                        facts.checks_ok = None;
                        facts.verified_ok = None;
                        facts.qa_verified = false;
                        facts.shipped = None;
                        if let Some(c) = checks.as_mut() {
                            c.stale = true;
                        }
                        if let Some(s) = shipped.as_mut() {
                            s.stale = true;
                        }
                        for c in &mut screen_checks {
                            c.stale = true;
                        }
                    }
                    facts.files_changed = f.len();
                    files = f.clone();
                }
                EventKind::ChecksStarted { command } => {
                    facts.checks_running = true;
                    checks = Some(ChecksView {
                        command: command.clone(),
                        running: true,
                        ok: None,
                        output: String::new(),
                        duration_ms: 0,
                        at_ms: e.at_ms,
                        stale: false,
                    });
                }
                EventKind::ChecksFinished { command, ok, output, duration_ms } => {
                    facts.checks_running = false;
                    facts.checks_ok = Some(*ok);
                    checks = Some(ChecksView {
                        command: command.clone(),
                        running: false,
                        ok: Some(*ok),
                        output: output.clone(),
                        duration_ms: *duration_ms,
                        at_ms: e.at_ms,
                        stale: false,
                    });
                }
                EventKind::QaVerified => facts.qa_verified = true,
                EventKind::DesignRequested { round, screen, brief } => {
                    facts.design_rounds += 1;
                    let d = design.get_or_insert_with(|| DesignView { screen: screen.clone(), rounds: Vec::new(), approved: None, skipped: false, pins: Vec::new() });
                    d.rounds.push(DesignRound { round: *round, at_ms: e.at_ms, brief: brief.clone(), running: true, variants: Vec::new(), revising: None, versions: Vec::new() });
                }
                EventKind::DesignRoundFinished { round, variants } => {
                    facts.design_ready = !variants.is_empty();
                    if let Some(r) = design.as_mut().and_then(|d| d.rounds.iter_mut().find(|r| r.round == *round)) {
                        r.variants = variants.clone();
                        r.running = false;
                    }
                }
                EventKind::DesignApproved { round, key } => {
                    facts.design_approved = Some(key.clone());
                    facts.design_to_build = facts.build_started;
                    facts.design_reopened = false;
                    if let Some(d) = design.as_mut() {
                        d.approved = d.rounds.iter().find(|r| r.round == *round).and_then(|r| r.variants.iter().find(|v| v.key == *key)).cloned();
                    }
                }
                EventKind::SpecQuestions { questions: qs } => {
                    questions.retain(|q| q.answer.is_some());
                    questions.extend(qs.iter().map(|q| QuestionView { id: q.id.clone(), question: q.question.clone(), options: q.options.clone(), answer: None }));
                }
                EventKind::SpecAnswered { id, answer } => {
                    if let Some(q) = questions.iter_mut().find(|q| q.id == *id && q.answer.is_none()) {
                        q.answer = Some(answer.clone());
                    }
                }
                EventKind::CriteriaReport { purpose, items } => {
                    if *purpose == RunPurpose::Verify {
                        facts.verified_ok = Some(!items.is_empty() && items.iter().all(|i| i.status == crate::spec::CriterionState::Done));
                    }
                    progress = Some(CriteriaView { purpose: *purpose, items: items.clone(), at_ms: e.at_ms });
                }
                EventKind::WorktreeKept { keep } => worktree_kept = *keep,
                EventKind::IssueLinked { issue: i } => issue = Some(i.clone()),
                EventKind::DesignReopened => {
                    facts.design_approved = None;
                    facts.design_skipped = false;
                    facts.design_ready = false;
                    facts.design_reopened = true;
                    if let Some(d) = design.as_mut() {
                        d.approved = None;
                        d.skipped = false;
                    }
                }
                EventKind::DesignSkipped => {
                    facts.design_skipped = true;
                    facts.design_reopened = false;
                    if let Some(d) = design.as_mut() {
                        d.skipped = true;
                    }
                }
                EventKind::Shipped { method, commit, target, url } => {
                    facts.shipped = Some((*method, target.clone()));
                    shipped = Some(ShipView {
                        method: *method,
                        commit: commit.clone(),
                        target: target.clone(),
                        url: url.clone(),
                        at_ms: e.at_ms,
                        stale: false,
                    });
                }
                EventKind::DesignRevisionRequested { round, key, .. } => {
                    facts.design_revising = Some(key.clone());
                    if let Some(r) = design.as_mut().and_then(|d| d.rounds.iter_mut().find(|r| r.round == *round)) {
                        r.revising = Some(key.clone());
                    }
                }
                EventKind::DesignRevised { round, key, revision, variant } => {
                    facts.design_revising = None;
                    let brief = events
                        .iter()
                        .rev()
                        .find_map(|p| match &p.kind {
                            EventKind::DesignRevisionRequested { round: r, key: k, revision: n, brief } if r == round && k == key && n == revision => Some(brief.clone()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    if let Some(r) = design.as_mut().and_then(|d| d.rounds.iter_mut().find(|r| r.round == *round)) {
                        r.revising = None;
                        if let (Some(new), Some(slot)) = (variant, r.variants.iter_mut().find(|v| v.key == *key)) {
                            if !r.versions.iter().any(|v| v.key == *key) {
                                r.versions.push(VariantVersion { key: key.clone(), revision: 1, brief: r.brief.clone(), at_ms: r.at_ms, variant: slot.clone() });
                            }
                            r.versions.push(VariantVersion { key: key.clone(), revision: *revision, brief, at_ms: e.at_ms, variant: (**new).clone() });
                            *slot = (**new).clone();
                        }
                    }
                }
                EventKind::PinAdded { pin } => {
                    if let Some(d) = design.as_mut() {
                        d.pins.push(PinView {
                            id: pin.id.clone(),
                            round: pin.round,
                            key: pin.key.clone(),
                            x: pin.x,
                            y: pin.y,
                            text: pin.text.clone(),
                            by: pin.by,
                            resolved: false,
                            sent: false,
                            at_ms: e.at_ms,
                        });
                    }
                }
                EventKind::PinResolved { id } => {
                    if let Some(p) = design.as_mut().and_then(|d| d.pins.iter_mut().find(|p| p.id == *id)) {
                        p.resolved = true;
                    }
                }
                EventKind::PinsSent { ids } => {
                    for p in design.iter_mut().flat_map(|d| d.pins.iter_mut()).filter(|p| ids.contains(&p.id)) {
                        p.sent = true;
                    }
                }
                EventKind::ScreenRunFinished { run, screen, name, passed, steps, steps_passed, auto } => {
                    screen_checks.retain(|c| c.screen != *screen);
                    screen_checks.push(ScreenCheckView {
                        screen: screen.clone(),
                        name: name.clone(),
                        run: run.clone(),
                        passed: *passed,
                        steps: *steps,
                        steps_passed: *steps_passed,
                        auto: *auto,
                        at_ms: e.at_ms,
                        stale: false,
                    });
                }
                EventKind::MessageQueued { text, attachments, allow_commands, target, model } => queued.push(QueuedMessage {
                    seq: e.seq,
                    text: text.clone(),
                    attachments: attachments.clone(),
                    allow_commands: *allow_commands,
                    target: target.clone(),
                    model: model.clone(),
                }),
                EventKind::MessageQueueEdited { seq, text } => {
                    if let Some(q) = queued.iter_mut().find(|q| q.seq == *seq) {
                        q.text = text.clone();
                    }
                }
                EventKind::MessageQueueReordered { seqs } => {
                    queued.sort_by_key(|q| seqs.iter().position(|s| *s == q.seq).unwrap_or(usize::MAX));
                }
                EventKind::MessageUnqueued { seq, .. } => queued.retain(|q| q.seq != *seq),
                EventKind::MessageSent { .. }
                | EventKind::AgentText { .. }
                | EventKind::AgentTool { .. }
                | EventKind::SpecSuggestions { .. }
                | EventKind::Released { .. }
                | EventKind::DocsDraftStarted { .. }
                | EventKind::DocsDrafted { .. }
                | EventKind::DocChangeAccepted { .. }
                | EventKind::DocChangeDismissed { .. }
                | EventKind::DocChangeRestored { .. }
                | EventKind::DocsApplied { .. } => {}
            }
        }

        facts.open_questions = questions.iter().filter(|q| q.answer.is_none()).count();
        let criteria = crate::spec::criteria(&spec);
        let stages: Vec<StageView> = registry().iter().map(|s| s.view(&facts)).collect();
        let group = if stages.iter().any(|s| s.status.wants_attention()) {
            FeatureGroup::NeedsYou
        } else if stages.last().is_some_and(|s| s.status == StageStatus::Done) {
            FeatureGroup::Shipped
        } else {
            FeatureGroup::InProgress
        };
        let status_line = stages
            .iter()
            .find(|s| !matches!(s.status, StageStatus::Done | StageStatus::Skipped))
            .map(|s| s.note.clone())
            .unwrap_or_default();

        Some(Self {
            id: id.clone(),
            title: title?,
            spec,
            spec_approved: facts.spec_approved,
            stages,
            group,
            status_line,
            last_run,
            files,
            build_started: facts.build_started,
            design_to_build: facts.design_to_build,
            worktree_kept,
            issue,
            criteria,
            reviewing: facts.run_running && facts.run_purpose == RunPurpose::SpecReview,
            questions,
            queued,
            context,
            progress,
            design,
            checks,
            screen_checks,
            qa_verified: facts.qa_verified,
            shipped,
            created_ms,
            updated_ms,
        })
    }
}

pub fn title_from_description(description: &str) -> String {
    let first = description.lines().find(|l| !l.trim().is_empty()).unwrap_or("Untitled feature").trim();
    let mut title: String = first.chars().take(60).collect();
    if first.chars().count() > 60 {
        title = format!("{}…", title.trim_end());
    }
    title
}
