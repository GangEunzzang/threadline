use crate::event::{DesignVariant, Event, EventKind, FileChange, RunEnd, RunPurpose, ShipMethod};
use crate::ids::{FeatureId, RunId};
use crate::stage::{registry, StageStatus, StageView};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default)]
pub struct ThreadFacts {
    /// A decision only the person can make is open.
    pub gate: bool,
    pub spec_approved: bool,
    pub run_running: bool,
    pub run_purpose: RunPurpose,
    pub last_run_ok: Option<bool>,
    /// Why the last build run ended, when it did not finish.
    pub last_run_end: Option<RunEnd>,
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
    /// Met and total "Done when" items, once an agent has reported and some are still open.
    pub done_when_open: Option<(u32, u32)>,
    pub files_changed: usize,
    /// Design drafts in the changes, counted apart from `files_changed`.
    pub drafts_changed: usize,
    pub agent: Option<String>,
    pub checks_running: bool,
    pub checks_ok: Option<bool>,
    pub qa_verified: bool,
    pub shipped: Option<(ShipMethod, String)>,
    /// The last run stopped at a plan limit; `true` when it goes on by itself after the reset.
    pub limit_paused: Option<bool>,
    pub pr_merged: bool,
    pub pr_closed: bool,
    pub pr_failing: bool,
    pub asked: Option<AskKind>,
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
            None => "Claude Code",
            Some(id) => crate::agent_cli::known_label(id).unwrap_or(id),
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
pub struct PausedRun {
    pub run_id: RunId,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub resets_ms: Option<i64>,
    pub resumes: bool,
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
    /// How the run ended; none while it runs.
    pub ok: Option<bool>,
    /// Why it ended; none while it runs. `ok` alone can't tell a run that failed from one somebody stopped.
    pub end: Option<RunEnd>,
    /// The agent account it ran with; none for runs from before accounts.
    pub account: Option<String>,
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
    /// When GitHub merged the pull request.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub merged_ms: Option<i64>,
    pub closed: bool,
    /// CI checks that failed on the pull request's latest commit.
    pub failing: Vec<String>,
    /// The commit those checks ran on.
    pub checks_commit: Option<String>,
}

impl ShipView {
    /// The code is in the target branch: merged here, or the pull request was merged.
    pub fn landed(&self) -> bool {
        !self.stale && (self.method == ShipMethod::Merge || self.merged_ms.is_some())
    }

    /// A pull request that is still open on GitHub.
    pub fn open_pr(&self) -> Option<&str> {
        (self.method == ShipMethod::PullRequest && self.merged_ms.is_none() && !self.closed).then_some(self.url.as_deref()).flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AskKind {
    Question,
    Permission,
    /// The agent wants to drive a desktop app; the text is the app.
    Computer,
}

/// Something the agent asked of you that hasn't been answered yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentAsk {
    pub kind: AskKind,
    pub text: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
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
    /// The design set its options were drawn with, when one was named.
    #[serde(default)]
    pub set: Option<String>,
    pub running: bool,
    pub variants: Vec<DesignVariant>,
    /// The option an agent is revising right now.
    pub revising: Option<String>,
    /// Every version of each revised option, oldest first; the last one per key is in `variants`.
    pub versions: Vec<VariantVersion>,
    /// The image this round rebuilds as an editable design, when it started from one.
    #[serde(default)]
    pub source: Option<String>,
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
    /// Who made this version: an agent's round or revision, or a person in the design editor.
    pub by: crate::design::PinAuthor,
}

/// One hand edit of an option, as saved with its revision.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EditView {
    pub round: u32,
    pub key: String,
    pub revision: u32,
    pub summary: String,
    pub selector: String,
    pub before: String,
    pub after: String,
    pub token: Option<String>,
    /// It went to the agent.
    pub sent: bool,
    /// Made after building started, so the code doesn't have it until it is sent.
    pub after_build: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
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
    /// Hand edits of every option, oldest first.
    pub edits: Vec<EditView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ShipOptions {
    pub branch: String,
    pub target: String,
    /// The branch a pull request goes into: the one the feature started from.
    pub pr_base: String,
    pub merge_blocked: Option<String>,
    pub pull_request_blocked: Option<String>,
    #[serde(default)]
    pub host: crate::pr::GitHost,
    /// The repository has no `origin`, so it can be published or given one.
    #[serde(default)]
    pub no_origin: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReplyDraftView {
    pub thread: String,
    pub agent: String,
    pub running: bool,
    pub ok: bool,
    pub text: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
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
    /// The last run stopped at a plan limit and hasn't gone on yet.
    pub paused: Option<PausedRun>,
    pub files: Vec<FileChange>,
    pub build_started: bool,
    /// A design was approved after building started; the next build message points the agent at it.
    pub design_to_build: bool,
    pub worktree_kept: bool,
    pub issue: Option<crate::issues::Issue>,
    /// Addresses attached to the feature, oldest first.
    #[serde(default)]
    pub references: Vec<crate::links::Reference>,
    /// The text of each "Done when" item; `done_when` has the same items with the agent's report.
    pub criteria: Vec<String>,
    pub done_when: crate::spec::DoneWhen,
    pub questions: Vec<QuestionView>,
    pub queued: Vec<QueuedMessage>,
    pub context: Option<crate::model::ContextView>,
    /// Claude's prompt cache after the latest run; sending before it lapses reuses it.
    pub prompt_cache: Option<crate::model::PromptCacheView>,
    pub reviewing: bool,
    pub progress: Option<CriteriaView>,
    pub design: Option<DesignView>,
    /// The design set someone picked for this feature; without one it follows its app folder, then the repository's default.
    #[serde(default)]
    pub design_set: Option<String>,
    pub checks: Option<ChecksView>,
    /// Map screens this feature's runs checked, latest run per screen.
    pub screen_checks: Vec<ScreenCheckView>,
    pub qa_verified: bool,
    pub shipped: Option<ShipView>,
    /// The agent session, rewinds and forks.
    pub session: crate::session::SessionView,
    /// The branch the feature starts from, when it isn't the repository's default.
    pub branch_from: Option<String>,
    /// The collected thread (`issue:ENG-1`, `branch:x`) this feature was adopted from.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub adopted_thread: Option<String>,
    /// The feature whose branch this one builds on, until that one lands.
    pub stacked_on: Option<FeatureId>,
    /// The latest reply an agent drafted for each review thread.
    pub reply_drafts: Vec<ReplyDraftView>,
    pub asked: Option<AgentAsk>,
    /// A decision the agent left to the person; its task waits until it's made.
    #[serde(default)]
    pub gate: Option<crate::mailbox::GateView>,
    /// The automation this feature is a run of, by name.
    pub automation: Option<String>,
    /// The feature this one works for, when it was started as a worker.
    pub parent: Option<FeatureId>,
    #[serde(default)]
    pub worker_read_only: bool,
    #[serde(default)]
    pub worker_input_from: Option<FeatureId>,
    #[serde(default)]
    pub worker_input: Option<crate::orchestration::WorkerSnapshot>,
    /// The only folders the feature folder checks out; empty when it has everything.
    #[serde(default)]
    pub partial_checkout: Vec<String>,
    #[serde(default)]
    pub worker_output: Option<crate::orchestration::WorkerSnapshot>,
    /// Worker features started for this one's work, oldest first.
    pub workers: Vec<FeatureId>,
    /// Set while a worker waits to start: the features it waits for (empty: only a free agent slot).
    pub waiting_for: Option<Vec<FeatureId>>,
    /// The agent a waiting worker starts with.
    pub waiting_agent: Option<String>,
    /// Accounts the person chose for this feature, per agent.
    pub accounts: Vec<crate::account::AccountPick>,
    /// The machine elsewhere the feature runs on; None on this Mac.
    pub cloud: Option<crate::cloud::CloudView>,
    pub computer: crate::computer::ComputerAccess,
    /// Other repositories of the project taking part in this feature.
    pub linked: Vec<crate::project::LinkedRepo>,
    /// Repositories picked for the feature whose folders are made when the agent first starts.
    #[serde(default)]
    pub planned: Vec<crate::project::PlannedRepo>,
    #[serde(default)]
    pub merge_queue: Option<crate::project::MergeQueue>,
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
        let mut paused: Option<PausedRun> = None;
        let mut files: Vec<FileChange> = Vec::new();
        let mut checks: Option<ChecksView> = None;
        let mut screen_checks: Vec<ScreenCheckView> = Vec::new();
        let mut design: Option<DesignView> = None;
        let mut design_set: Option<String> = None;
        let mut questions: Vec<QuestionView> = Vec::new();
        let mut queued: Vec<QueuedMessage> = Vec::new();
        let mut context: Option<crate::model::ContextView> = None;
        let mut prompt_cache: Option<crate::model::PromptCacheView> = None;
        let mut cache_ttl: Option<u32> = None;
        let mut progress: Option<CriteriaView> = None;
        let mut worktree_kept = false;
        let mut issue = None;
        let mut references: Vec<crate::links::Reference> = Vec::new();
        let mut shipped: Option<ShipView> = None;
        let mut branch_from = None;
        let mut adopted_thread = None;
        let mut stacked_on = None;
        let mut reply_drafts: Vec<ReplyDraftView> = Vec::new();
        let mut asked: Option<AgentAsk> = None;
        let mut automation = None;
        let mut parent = None;
        let mut worker_read_only = false;
        let mut worker_input_from = None;
        let mut worker_input = None;
        let mut partial_checkout: Vec<String> = Vec::new();
        let mut worker_output = None;
        let mut file_rewinds = std::collections::HashSet::new();
        let mut workers: Vec<FeatureId> = Vec::new();
        let mut waiting_for: Option<Vec<FeatureId>> = None;
        let mut waiting_agent: Option<String> = None;
        let mut accounts: Vec<crate::account::AccountPick> = Vec::new();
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
                    worker_output = None;
                    paused = None;
                    waiting_for = None;
                    facts.run_running = true;
                    asked = None;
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
                        session_id: last_run.as_ref().filter(|r| r.agent == *agent).and_then(|r| r.session_id.clone()),
                        branch: branch.clone(),
                        worktree: worktree.clone(),
                        base: base.clone(),
                        ok: None,
                        end: None,
                        account: None,
                        model: None,
                    });
                }
                EventKind::RunAccount { run_id, account } => {
                    if let Some(r) = last_run.as_mut().filter(|r| r.run_id == *run_id) {
                        r.account = Some(account.clone());
                    }
                }
                EventKind::AccountPicked { agent, account } => {
                    accounts.retain(|p| p.agent != *agent);
                    accounts.push(crate::account::AccountPick { agent: agent.clone(), account: account.clone() });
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
                EventKind::PromptCacheTtl { ttl_s, .. } => cache_ttl = Some(*ttl_s),
                EventKind::SessionCleared => prompt_cache = None,
                EventKind::AgentUsage { .. } => {
                    prompt_cache = last_run
                        .as_ref()
                        .filter(|r| r.agent == "claude_code")
                        .map(|_| crate::model::PromptCacheView { at_ms: e.at_ms, ttl_s: cache_ttl.unwrap_or(crate::model::PROMPT_CACHE_TTL_S) });
                }
                EventKind::AgentContext { used, window, model, .. } => {
                    let same_model = context.as_ref().is_some_and(|c| c.model == *model);
                    let window = window.or_else(|| context.as_ref().filter(|_| same_model).and_then(|c| c.window));
                    context = Some(crate::model::ContextView { used: *used, window, model: model.clone() });
                }
                EventKind::RunFinished { ok, end, .. } => {
                    let end = RunEnd::of(*ok, *end);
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
                        RunPurpose::Build => {
                            facts.last_run_ok = Some(*ok);
                            facts.last_run_end = Some(end);
                        }
                        RunPurpose::SpecReview | RunPurpose::SpecAsk | RunPurpose::Verify | RunPurpose::Docs | RunPurpose::Compact => {}
                    }
                    if let Some(r) = last_run.as_mut() {
                        r.running = false;
                        r.ok = Some(*ok);
                        r.end = Some(end);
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
                    facts.files_changed = f.iter().filter(|c| !crate::design::is_draft(&c.path)).count();
                    facts.drafts_changed = f.len() - facts.files_changed;
                    files = f.clone();
                }
                EventKind::Rewound { files: true, .. } | EventKind::RewindUndone { .. }
                    if matches!(&e.kind, EventKind::Rewound { .. }) || matches!(&e.kind, EventKind::RewindUndone { rewind } if file_rewinds.remove(rewind)) =>
                {
                    if matches!(&e.kind, EventKind::Rewound { .. }) {
                        file_rewinds.insert(e.seq);
                    }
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
                    for check in &mut screen_checks {
                        check.stale = true;
                    }
                }
                EventKind::ChecksStarted { command } => {
                    asked = None;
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
                EventKind::QaVerified => {
                    facts.qa_verified = true;
                    asked = None;
                }
                EventKind::DesignSetPicked { set } => design_set = Some(set.clone()),
                EventKind::DesignRequested { round, screen, brief, set, source } => {
                    facts.design_rounds += 1;
                    let d = design.get_or_insert_with(|| DesignView { screen: screen.clone(), rounds: Vec::new(), approved: None, skipped: false, pins: Vec::new(), edits: Vec::new() });
                    d.rounds.push(DesignRound { round: *round, at_ms: e.at_ms, brief: brief.clone(), set: set.clone(), running: true, variants: Vec::new(), revising: None, versions: Vec::new(), source: source.clone() });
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
                        let settled = crate::spec::done_when(&spec, Some(items));
                        facts.verified_ok = Some(if settled.total == 0 {
                            !items.is_empty() && items.iter().all(|i| i.status == crate::spec::CriterionState::Done)
                        } else {
                            settled.all_met()
                        });
                    }
                    progress = Some(CriteriaView { purpose: *purpose, items: items.clone(), at_ms: e.at_ms });
                }
                EventKind::WorktreeKept { keep } => worktree_kept = *keep,
                EventKind::IssueLinked { issue: i } => issue = Some(i.clone()),
                EventKind::ReferenceAdded { url, title } => {
                    if let Some(r) = crate::links::Reference::new(url, title.clone(), e.at_ms) {
                        references.retain(|x| x.url != r.url);
                        references.push(r);
                    }
                }
                EventKind::ReferenceRemoved { url } => {
                    let url = crate::links::normalize(url);
                    references.retain(|x| x.url != url);
                }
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
                    asked = None;
                    let same_commit = shipped
                        .as_ref()
                        .filter(|s| s.url.is_some() && s.url == *url && s.merged_ms.is_none() && !s.closed && s.checks_commit.as_deref() == Some(commit.as_str()));
                    let (failing, checks_commit) = same_commit.map(|s| (s.failing.clone(), s.checks_commit.clone())).unwrap_or_default();
                    facts.pr_merged = false;
                    facts.pr_closed = false;
                    facts.pr_failing = !failing.is_empty();
                    shipped = Some(ShipView {
                        method: *method,
                        commit: commit.clone(),
                        target: target.clone(),
                        url: url.clone(),
                        at_ms: e.at_ms,
                        stale: false,
                        merged_ms: None,
                        closed: false,
                        failing,
                        checks_commit,
                    });
                }
                EventKind::PrChecks { url, commit, failing } => {
                    if let Some(s) = shipped.as_mut().filter(|s| s.url.as_ref() == Some(url)) {
                        s.failing = failing.clone();
                        s.checks_commit = Some(commit.clone());
                        facts.pr_failing = !failing.is_empty() && !s.stale;
                    }
                }
                EventKind::PrMerged { url } => {
                    if let Some(s) = shipped.as_mut().filter(|s| s.url.as_ref() == Some(url)) {
                        s.merged_ms = Some(e.at_ms);
                        facts.pr_merged = true;
                        facts.pr_failing = false;
                    }
                }
                EventKind::PrClosed { url } => {
                    if let Some(s) = shipped.as_mut().filter(|s| s.url.as_ref() == Some(url)) {
                        s.closed = true;
                        facts.pr_closed = true;
                    }
                }
                EventKind::BranchFromChosen { from } => branch_from = Some(from.clone()),
                EventKind::ThreadAdopted { thread, .. } => adopted_thread = Some(thread.clone()),
                EventKind::AutomationStarted { name, .. } => automation = Some(name.clone()),
                EventKind::StackedOn { parent, branch } => {
                    branch_from = Some(branch.clone());
                    stacked_on = Some(parent.clone());
                }
                EventKind::Restacked { .. } => {
                    branch_from = None;
                    stacked_on = None;
                }
                EventKind::ReplyDraftStarted { thread, agent } => {
                    reply_drafts.retain(|d: &ReplyDraftView| d.thread != *thread);
                    reply_drafts.push(ReplyDraftView { thread: thread.clone(), agent: agent.clone(), running: true, ok: false, text: String::new(), at_ms: e.at_ms });
                }
                EventKind::ReplyDrafted { thread, ok, text, .. } => {
                    if let Some(d) = reply_drafts.iter_mut().find(|d| d.thread == *thread) {
                        d.running = false;
                        d.ok = *ok;
                        d.text = text.clone();
                        d.at_ms = e.at_ms;
                    }
                }
                EventKind::BranchUpdated { commit, .. } => {
                    if let Some(r) = last_run.as_mut() {
                        r.base = commit.clone();
                    }
                }
                EventKind::BranchRenamed { to, .. } => {
                    if let Some(r) = last_run.as_mut() {
                        r.branch = to.clone();
                    }
                }
                EventKind::AgentAsked { question, .. } => asked = Some(AgentAsk { kind: AskKind::Question, text: question.clone(), at_ms: e.at_ms }),
                EventKind::ToolRefused { tool, target, .. } => {
                    let text = if target.is_empty() { tool.clone() } else { target.clone() };
                    asked = Some(AgentAsk { kind: AskKind::Permission, text, at_ms: e.at_ms });
                }
                EventKind::MessageSent { .. } | EventKind::ToolAllowed { .. } | EventKind::AskAnswered { .. } | EventKind::ComputerAnswered { .. } => asked = None,
                EventKind::ComputerAsked { app } => asked = Some(AgentAsk { kind: AskKind::Computer, text: app.clone(), at_ms: e.at_ms }),
                EventKind::WorkerOf { parent: p, read_only, input_from } => {
                    parent = Some(p.clone());
                    worker_read_only = read_only.unwrap_or(false);
                    worker_input_from = input_from.clone();
                }
                EventKind::WorkerOutputSaved { snapshot } => worker_output = Some(snapshot.clone()),
                EventKind::PartialCheckout { folders } => partial_checkout = folders.clone(),
                EventKind::WorkerInputPinned { snapshot } => {
                    worker_input.get_or_insert_with(|| snapshot.clone());
                }
                EventKind::WorkerWaiting { after, agent } => {
                    waiting_for = Some(after.clone());
                    waiting_agent = Some(agent.clone());
                }
                EventKind::WorkerWaitEnded { .. } => waiting_for = None,
                EventKind::WorkerStarted { worker, .. } => {
                    if !workers.contains(worker) {
                        workers.push(worker.clone());
                    }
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
                                r.versions.push(VariantVersion { key: key.clone(), revision: 1, brief: r.brief.clone(), at_ms: r.at_ms, variant: slot.clone(), by: crate::design::PinAuthor::Agent });
                            }
                            r.versions.push(VariantVersion { key: key.clone(), revision: *revision, brief, at_ms: e.at_ms, variant: (**new).clone(), by: crate::design::PinAuthor::Agent });
                            *slot = (**new).clone();
                        }
                    }
                }
                EventKind::DesignEdited { round, key, revision, variant, edits } => {
                    if let Some(d) = design.as_mut() {
                        let mut replaced = None;
                        if let Some(r) = d.rounds.iter_mut().find(|r| r.round == *round)
                            && let Some(slot) = r.variants.iter_mut().find(|v| v.key == *key)
                        {
                            if !r.versions.iter().any(|v| v.key == *key) {
                                r.versions.push(VariantVersion { key: key.clone(), revision: 1, brief: r.brief.clone(), at_ms: r.at_ms, variant: slot.clone(), by: crate::design::PinAuthor::Agent });
                            }
                            match r.versions.iter_mut().find(|v| v.key == *key && v.revision == *revision) {
                                Some(v) => v.variant = (**variant).clone(),
                                None => r.versions.push(VariantVersion { key: key.clone(), revision: *revision, brief: String::new(), at_ms: e.at_ms, variant: (**variant).clone(), by: crate::design::PinAuthor::Person }),
                            }
                            replaced = Some(std::mem::replace(slot, (**variant).clone()).path);
                        }
                        if replaced.is_some() && d.approved.as_ref().map(|a| &a.path) == replaced.as_ref() {
                            d.approved = Some((**variant).clone());
                        }
                        let same = |x: &EditView| x.round == *round && x.key == *key && x.revision == *revision;
                        let old: Vec<EditView> = d.edits.iter().filter(|x| same(x)).cloned().collect();
                        d.edits.retain(|x| !same(x));
                        d.edits.extend(edits.iter().enumerate().map(|(i, edit)| {
                            let kept = old.get(i).filter(|o| o.summary == edit.summary && o.before == edit.before && o.after == edit.after);
                            EditView {
                                round: *round,
                                key: key.clone(),
                                revision: *revision,
                                summary: edit.summary.clone(),
                                selector: edit.selector.clone(),
                                before: edit.before.clone(),
                                after: edit.after.clone(),
                                token: edit.token.clone(),
                                sent: false,
                                after_build: kept.map_or(facts.build_started, |o| o.after_build),
                                at_ms: kept.map_or(e.at_ms, |o| o.at_ms),
                            }
                        }));
                    }
                }
                EventKind::DesignEditsSent { round, key, revision } => {
                    for x in design.iter_mut().flat_map(|d| d.edits.iter_mut()).filter(|x| x.round == *round && x.key == *key && x.revision <= *revision) {
                        x.sent = true;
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
                EventKind::RunPaused { run_id, resets_ms, resumes } => paused = Some(PausedRun { run_id: run_id.clone(), resets_ms: *resets_ms, resumes: *resumes }),
                EventKind::PauseEnded { run_id, .. } => {
                    if paused.as_ref().is_some_and(|p| p.run_id == *run_id) {
                        paused = None;
                    }
                }
                EventKind::AgentText { .. }
                | EventKind::AgentTool { .. }
                | EventKind::SpecSuggestions { .. }
                | EventKind::Released { .. }
                | EventKind::DocsDraftStarted { .. }
                | EventKind::DocsDrafted { .. }
                | EventKind::DocChangeAccepted { .. }
                | EventKind::DocChangeDismissed { .. }
                | EventKind::DocChangeRestored { .. }
                | EventKind::DocsApplied { .. }
                | EventKind::DocsUpdateFor { .. }
                | EventKind::CheckoutCopied { .. }
                | EventKind::LeadNote { .. }
                | EventKind::Committed { .. }
                | EventKind::LineNotes { .. }
                | EventKind::ReviewMarked { .. }
                | EventKind::AttemptsStarted { .. }
                | EventKind::AttemptsReviewStarted { .. }
                | EventKind::AttemptPicked { .. }
                | EventKind::HandedOff { .. }
                | EventKind::FilesSnapshot { .. }
                | EventKind::AgentCheckpoint { .. }
                | EventKind::Rewound { .. }
                | EventKind::RewindUndone { .. }
                | EventKind::Forked { .. }
                | EventKind::ForkedFrom { .. }
                | EventKind::SessionAdopted { .. }
                | EventKind::Compacted { .. }
                | EventKind::TaskStarted { .. }
                | EventKind::TaskStep { .. }
                | EventKind::TaskFinished { .. }
                | EventKind::AccountSwitched { .. }
                | EventKind::CloudRequested { .. }
                | EventKind::CloudStep { .. }
                | EventKind::CloudReady { .. }
                | EventKind::CloudPulled { .. }
                | EventKind::CloudStopping
                | EventKind::CloudStopped { .. }
                | EventKind::CloudFailed { .. }
                | EventKind::CloudRemoved { .. }
                | EventKind::ComputerUsed { .. }
                | EventKind::MailPosted { .. }
                | EventKind::MailRead { .. }
                | EventKind::GateOpened { .. }
                | EventKind::GateResolved { .. } => {}
                | EventKind::RepoLinked { .. }
                | EventKind::RepoUnlinked { .. }
                | EventKind::RepoPlanned { .. }
                | EventKind::MergeQueued { .. }
                | EventKind::MergeQueueEnded { .. }
                | EventKind::LinkedChecksFinished { .. }
                | EventKind::LinkedShipped { .. }
                | EventKind::LinkedPrChecked { .. } => {}
            }
        }

        let linked = crate::project::linked_repos(events);
        let linked_ships: Vec<&crate::project::LinkedShip> = linked.iter().filter_map(|l| l.shipped.as_ref()).filter(|s| s.url.is_some()).collect();
        if linked_ships.iter().any(|s| s.open_pr().is_some()) {
            facts.pr_merged = false;
        } else if let Some(s) = shipped.as_mut().filter(|s| s.method == ShipMethod::PullRequest && s.url.is_none() && !linked_ships.is_empty()) {
            // Only the other repositories changed: the feature lands with their pull requests.
            if linked_ships.iter().any(|l| l.merged) {
                s.merged_ms = Some(updated_ms);
                facts.pr_merged = true;
            } else {
                s.closed = true;
                facts.pr_closed = true;
            }
        }

        facts.limit_paused = paused.as_ref().map(|p| p.resumes);
        facts.asked = asked.as_ref().map(|a| a.kind);
        let gate = crate::mailbox::open_gate(events);
        facts.gate = gate.is_some();
        facts.open_questions = questions.iter().filter(|q| q.answer.is_none()).count();
        let done_when = crate::spec::done_when(&spec, progress.as_ref().map(|p| p.items.as_slice()));
        let criteria: Vec<String> = done_when.items.iter().map(|r| r.text.clone()).collect();
        if let Some(p) = progress.as_mut().filter(|_| done_when.total > 0) {
            p.items = done_when.as_report();
        }
        facts.done_when_open = (done_when.reported && done_when.met < done_when.total).then_some((done_when.met, done_when.total));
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
        let prompt_cache = prompt_cache.filter(|_| last_run.as_ref().is_some_and(|r| r.agent == "claude_code"));

        Some(Self {
            id: id.clone(),
            title: title?,
            spec,
            spec_approved: facts.spec_approved,
            stages,
            group,
            status_line,
            last_run,
            paused,
            files,
            build_started: facts.build_started,
            design_to_build: facts.design_to_build,
            design_set,
            worktree_kept,
            issue,
            references,
            criteria,
            done_when,
            reviewing: facts.run_running && facts.run_purpose == RunPurpose::SpecReview,
            questions,
            queued,
            context,
            prompt_cache,
            progress,
            design,
            checks,
            screen_checks,
            qa_verified: facts.qa_verified,
            shipped,
            session: crate::session::project(id, events),
            branch_from,
            adopted_thread,
            stacked_on,
            reply_drafts,
            asked,
            gate,
            automation,
            parent,
            worker_read_only,
            worker_input_from,
            worker_input,
            partial_checkout,
            worker_output,
            workers,
            waiting_for,
            waiting_agent,
            accounts,
            cloud: crate::cloud::CloudView::project(events),
            computer: crate::computer::ComputerAccess::project(events),
            linked,
            planned: crate::project::planned_repos(events),
            merge_queue: crate::project::merge_queue(events),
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

/// The question a reply ends on, when its last paragraph asks one.
pub fn closing_question(reply: &str) -> Option<String> {
    let text = crate::spec::without_blocks(reply);
    let last = text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).last()?;
    if !(last.ends_with('?') || last.ends_with('？')) {
        return None;
    }
    let mut q: String = last.chars().take(300).collect();
    if last.chars().count() > 300 {
        q.push('…');
    }
    Some(q)
}

#[cfg(test)]
mod ask_tests {
    use super::closing_question;

    #[test]
    fn a_reply_ending_on_a_question_asks_it() {
        assert_eq!(closing_question("Done.\n\nShould the button stay red?").as_deref(), Some("Should the button stay red?"));
        assert_eq!(closing_question("Done. Anything else?\n\nAll tests pass."), None);
        assert_eq!(closing_question("버튼 색은 그대로 둘까요?\n\n```criteria\n[]\n```").as_deref(), Some("버튼 색은 그대로 둘까요?"));
    }
}
