use crate::ids::{FeatureId, RunId};
use serde::{Deserialize, Serialize};

pub const EVENT_VERSION: u16 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Event {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    pub feature_id: FeatureId,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub v: u16,
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    FeatureCreated { title: String, description: String },
    SpecEdited { body: String },
    SpecApproved,
    MessageSent { text: String },
    /// Sent while the agent was working, to go out as its next turn.
    MessageQueued {
        text: String,
        #[serde(default)]
        attachments: Vec<String>,
        #[serde(default = "yes")]
        allow_commands: bool,
        /// The design option the message is about, kept until the message goes out.
        #[serde(default)]
        target: Option<crate::design::VariantTarget>,
        #[serde(default)]
        model: Option<crate::model::ModelChoice>,
    },
    /// The person rewrote a queued message before it went out.
    MessageQueueEdited {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: i64,
        text: String,
    },
    /// The queue's new order, by the `seq` of each waiting message.
    MessageQueueReordered {
        #[cfg_attr(feature = "ts", ts(type = "number[]"))]
        seqs: Vec<i64>,
    },
    /// A queued message left the queue: sent as a turn, or cancelled.
    MessageUnqueued {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: i64,
        sent: bool,
    },
    RunStarted {
        run_id: RunId,
        agent: String,
        branch: String,
        worktree: String,
        base: String,
        #[serde(default)]
        purpose: RunPurpose,
    },
    /// The agent account a run signed in with, right after it started.
    RunAccount { run_id: RunId, account: String },
    AgentSession { run_id: RunId, session_id: String },
    /// The model and effort a run was started with, when the person chose them.
    RunModel { run_id: RunId, model: crate::model::ModelChoice },
    /// How much of the context window the agent's latest reply used.
    AgentContext {
        run_id: RunId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        used: u64,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        window: Option<u64>,
        model: Option<String>,
    },
    AgentText { run_id: RunId, text: String },
    AgentTool { run_id: RunId, tool: String, target: String },
    AgentUsage {
        run_id: RunId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        input_tokens: u64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        cached_input_tokens: u64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        output_tokens: u64,
    },
    /// How long the agent's prompt cache lives after its latest request, when the run said so.
    PromptCacheTtl { run_id: RunId, ttl_s: u32 },
    /// The agent tried a tool its permissions don't cover. `rule` is what allowing it would add.
    ToolRefused { run_id: RunId, tool: String, target: String, rule: String },
    ToolAllowed { rule: String, always: bool },
    /// `end` says why the run ended. Events written before it existed have none: read them with [`RunEnd::of`].
    RunFinished {
        run_id: RunId,
        ok: bool,
        summary: Option<String>,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        duration_ms: u64,
        cost_usd: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        end: Option<RunEnd>,
    },
    /// The agent stopped because a plan limit ran out. With `resumes`, the run goes on by itself at `resets_ms`.
    RunPaused {
        run_id: RunId,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        resets_ms: Option<i64>,
        resumes: bool,
    },
    /// A paused run went on (`resumed`) or the person called it off.
    PauseEnded { run_id: RunId, resumed: bool },
    /// The person chose which account of an agent this feature's runs use.
    AccountPicked { agent: String, account: String },
    /// A run went on with another account because `from` hit its limit. Labels are as shown at the time.
    AccountSwitched {
        agent: String,
        from: String,
        to: String,
        from_label: String,
        to_label: String,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        back_ms: Option<i64>,
    },
    FilesChanged { run_id: RunId, files: Vec<FileChange> },
    ChecksStarted { command: String },
    ChecksFinished {
        command: String,
        ok: bool,
        output: String,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        duration_ms: u64,
    },
    QaVerified,
    DesignRequested {
        round: u32,
        screen: String,
        brief: String,
        /// The design set the round is drawn with.
        #[serde(default)]
        set: Option<String>,
        /// The image this round rebuilds as an editable design, when it started from one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    /// A person picked the design set this feature designs with.
    DesignSetPicked { set: String },
    DesignRoundFinished { round: u32, variants: Vec<DesignVariant> },
    DesignApproved { round: u32, key: String },
    DesignSkipped,
    DesignReopened,
    DesignRevisionRequested { round: u32, key: String, revision: u32, brief: String },
    /// `variant` is the new version; none means the agent didn't produce one and the option stays as it was.
    DesignRevised { round: u32, key: String, revision: u32, variant: Option<Box<DesignVariant>> },
    /// A person edited an option by hand; the same `revision` is saved again as they keep editing.
    DesignEdited { round: u32, key: String, revision: u32, variant: Box<DesignVariant>, edits: Vec<crate::design::DesignEdit> },
    /// Hand edits up to `revision` of an option went to the agent.
    DesignEditsSent { round: u32, key: String, revision: u32 },
    PinAdded { pin: crate::design::Pin },
    PinResolved { id: String },
    PinsSent { ids: Vec<String> },
    WorktreeKept { keep: bool },
    CheckoutCopied { commit: String, snapshot: String },
    /// The feature folder checks out only these folders (git sparse-checkout); empty means everything again.
    PartialCheckout { folders: Vec<String> },
    IssueLinked { issue: crate::issues::Issue },
    /// An address (a pull request, an issue, any page) was attached to the feature.
    ReferenceAdded { url: String, title: Option<String> },
    ReferenceRemoved { url: String },
    /// Another repository of the project joins the feature, with its own folder on the same branch.
    RepoLinked {
        repo: String,
        name: String,
        folder: String,
        branch: String,
        base: String,
        #[serde(default)]
        from: Option<String>,
        #[serde(default)]
        kind: crate::domains::RepoKind,
    },
    /// A repository picked for the feature before it has a folder; the folder is made when the agent first starts.
    RepoPlanned { repo: String, name: String, from: Option<String> },
    /// The feature's pull requests merge one after another as their checks pass, in the order of `project::merge_order`.
    MergeQueued { style: crate::pr::MergeStyle },
    MergeQueueEnded { error: Option<String> },
    RepoUnlinked { repo: String },
    LinkedChecksFinished { repo: String, command: String, ok: bool, output: String },
    LinkedShipped { repo: String, commit: String, url: Option<String> },
    /// What GitHub last said about a linked repository's pull request.
    LinkedPrChecked { repo: String, merged: bool, closed: bool, pending: bool, failing: Vec<String> },
    SpecQuestions { questions: Vec<crate::spec::Question> },
    SpecAnswered { id: String, answer: String },
    SpecSuggestions { run_id: RunId, items: Vec<crate::spec::SpecSuggestion> },
    CriteriaReport { purpose: RunPurpose, items: Vec<crate::spec::CriterionStatus> },
    Shipped { method: ShipMethod, commit: String, target: String, url: Option<String> },
    DocsDraftStarted {
        agent: String,
        /// Started by Threadline itself; its changes are collected into a docs feature to ship without a review per doc.
        #[serde(default)]
        auto: bool,
    },
    DocsDrafted {
        ok: bool,
        changes: Vec<crate::docs::DocChange>,
        note: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        duration_ms: u64,
        #[serde(default)]
        cost_usd: Option<f64>,
    },
    DocChangeAccepted { path: String, into: FeatureId },
    DocChangeDismissed { path: String },
    DocChangeRestored { path: String },
    /// Marks a feature that carries doc edits drafted for `source`.
    DocsApplied { source: FeatureId, path: String },
    /// Marks a feature made from the Docs screen to bring one doc up to date, or to write starter docs when `path` is empty.
    DocsUpdateFor { path: String },
    /// A map screen's journeys ran in the feature's folder.
    ScreenRunFinished { run: String, screen: String, name: String, passed: bool, steps: u32, steps_passed: u32, auto: bool },
    Released { release: u32, environment: String, commit: String },
    /// The feature folder's files just before a run, saved as a git commit to go back to.
    FilesSnapshot { run_id: RunId, commit: String },
    /// The agent's last message in its session when a turn ended; rewinds and forks continue from it.
    AgentCheckpoint { run_id: RunId, message: String },
    /// The chat, the files or both went back to before the message at `seq`.
    /// `before` is the session it replaced and `undo` the files it replaced, to take the rewind back.
    Rewound {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: i64,
        chat: bool,
        files: bool,
        session: Option<Box<crate::session::SessionPoint>>,
        before: Option<Box<crate::session::SessionPoint>>,
        undo: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        paths: Option<Vec<String>>,
    },
    RewindUndone {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rewind: i64,
    },
    /// A new feature took this chat on from after the run started at `seq`.
    Forked {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: i64,
        into: FeatureId,
    },
    /// This feature is a fork; its folder starts from `branch` with the saved `files`.
    ForkedFrom {
        source: FeatureId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: i64,
        session: Option<Box<crate::session::SessionPoint>>,
        branch: String,
        base: String,
        files: Option<String>,
        /// The agent of the chat it came from, which goes on in the fork.
        #[serde(default)]
        agent: Option<String>,
    },
    /// A session started elsewhere goes on in this feature.
    SessionAdopted {
        session: Box<crate::session::SessionPoint>,
        title: String,
        /// How many turns the session had when it was taken over; later ones happened in this feature.
        #[serde(default)]
        turns: u32,
    },
    /// The feature goes on from a thread of work collected outside Threadline; the thread keeps its history.
    ThreadAdopted {
        thread: String,
        title: String,
        #[serde(default)]
        issue_key: Option<String>,
    },
    /// The agent starts over with a fresh session; the thread keeps the earlier chat.
    SessionCleared,
    Compacted {
        run_id: RunId,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        before_tokens: Option<u64>,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        after_tokens: Option<u64>,
        summary: Option<String>,
    },
    /// A helper the agent started: a subagent or a background command.
    TaskStarted {
        run_id: RunId,
        task: String,
        /// What the agent calls it, to stop it.
        handle: String,
        kind: crate::session::TaskKind,
        name: String,
        description: String,
        prompt: String,
    },
    TaskStep { run_id: RunId, task: String, tool: String, target: String },
    TaskFinished {
        run_id: RunId,
        task: String,
        status: crate::session::TaskStatus,
        summary: Option<String>,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        duration_ms: u64,
    },
    /// The feature starts from this branch instead of the repository's default.
    BranchFromChosen { from: String },
    /// `from` was merged into the feature's branch; `commit` is its tip then, the new base for the feature's changes.
    BranchUpdated { from: String, commit: String },
    /// The agent asked something it needs answered.
    AgentAsked { run_id: RunId, question: String },
    /// Every CI check on the pull request finished for `commit`; `failing` is empty when they passed.
    PrChecks { url: String, commit: String, failing: Vec<String> },
    PrMerged { url: String },
    PrClosed { url: String },
    /// The person moved the feature to a machine elsewhere.
    CloudRequested { provider: String, label: String, machine: String, idle_min: u32, cost_per_hour: Option<f64> },
    /// What the cloud machine is doing, e.g. creating or copying the branch.
    CloudStep { text: String },
    CloudReady { name: String, dir: String, region: Option<String>, shell: String },
    /// What a run on the machine changed came back to the feature folder.
    CloudPulled { files: u32 },
    CloudStopping,
    CloudStopped { by: crate::cloud::CloudStop },
    CloudFailed { message: String },
    /// The machine was deleted after its changes came back; the feature runs on this Mac again.
    CloudRemoved { files: u32 },
    /// The agent asked to drive a desktop app.
    ComputerAsked { app: String },
    ComputerAnswered { app: String, answer: crate::computer::ComputerAnswer },
    /// One action on a desktop app, with its evidence in the map run `run`.
    ComputerUsed {
        run: String,
        app: String,
        action: String,
        name: String,
        ok: bool,
        detail: String,
        shot: Option<String>,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        ms: u64,
    },
    /// The feature is one run of a scheduled automation.
    /// The agent and model the automation asked for.
    AutomationStarted {
        automation: String,
        name: String,
        run: String,
        agent: String,
        #[serde(default)]
        model: Option<String>,
    },
    /// This feature does part of `parent`'s work as one of its workers.
    WorkerOf {
        parent: FeatureId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        read_only: Option<bool>,
        /// The worker whose saved result this one starts from.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        input_from: Option<FeatureId>,
    },
    /// A worker's build run ended well; its folder was saved as a commit another worker can start from.
    WorkerOutputSaved { snapshot: crate::orchestration::WorkerSnapshot },
    /// The saved result this worker starts from.
    WorkerInputPinned { snapshot: crate::orchestration::WorkerSnapshot },
    /// A worker feature took on part of this feature's work.
    WorkerStarted { worker: FeatureId, agent: String, task: String },
    /// The answer to what the agent asked while it waited for one.
    AskAnswered { answer: String },
    /// A line the lead agent wrote to its workers' log.
    LeadNote { text: String },
    /// The worker starts once every feature in `after` is done and an agent slot is free.
    WorkerWaiting { after: Vec<FeatureId>, agent: String },
    /// The worker stopped waiting without starting.
    WorkerWaitEnded { reason: crate::orchestration::DropReason },
    /// A message in this lead's mailbox, between it and its workers or from the person.
    MailPosted {
        from: Option<FeatureId>,
        to: FeatureId,
        kind: crate::mailbox::MailKind,
        text: String,
        #[serde(default)]
        reply_to: Option<i64>,
        delivery: crate::mailbox::Delivery,
    },
    /// `reader` listed its inbox; everything to it up to `upto` is read.
    MailRead { reader: FeatureId, upto: i64 },
    /// The agent needs the person to decide; its task waits for the answer.
    GateOpened { question: String, options: Vec<String> },
    GateResolved {
        choice: String,
        #[serde(default)]
        note: Option<String>,
    },
    /// The feature builds on `parent`'s branch: it starts there, keeps up with it and opens its pull request into it.
    StackedOn { parent: FeatureId, branch: String },
    /// The feature it built on landed; it follows the default branch `onto` now, and its pull request was moved there.
    Restacked { onto: String },
    /// An agent started drafting a reply to review thread `thread`, reading the code without changing it.
    ReplyDraftStarted { thread: String, agent: String },
    /// The draft is waiting to be edited and sent by you; `ok` false keeps the reason in `text`.
    ReplyDrafted {
        thread: String,
        ok: bool,
        text: String,
        #[serde(default)]
        cost_usd: Option<f64>,
    },
    /// Work committed by hand from the feature's Commit view.
    Committed { commit: String, subject: String, amend: bool },
    /// The feature's branch got a new name; nothing else about the run changes.
    BranchRenamed { from: String, to: String },
    /// Notes the agent left on lines it changed in this run.
    LineNotes { run_id: RunId, notes: Vec<crate::notes::LineNote> },
    /// You marked every file viewed; `commit` holds the folder as it was then, for "since last review".
    ReviewMarked { commit: String },
    /// The same task went to several worker features at once, to keep the best one.
    AttemptsStarted { group: u32, task: String, attempts: Vec<crate::attempts::AttemptSpec> },
    /// A read-only worker compares a group's attempts and recommends one.
    AttemptsReviewStarted { group: u32, reviewer: FeatureId },
    /// The group is settled: the winner's changes came into this feature (none: every attempt was dropped). `kept` folders stay.
    AttemptPicked { group: u32, winner: Option<FeatureId>, kept: Vec<FeatureId> },
    /// Another agent, or a fresh session, took the work on with a written note.
    HandedOff { from: Option<String>, to: String, stopped: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RunPurpose {
    #[default]
    Build,
    Design,
    SpecReview,
    /// A question about the spec, answered without changing files.
    SpecAsk,
    Verify,
    Docs,
    /// The agent shrinks its own context (`/compact`).
    Compact,
}

/// Why a run ended. One place decides it, so every screen and notification can say the same thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RunEnd {
    /// The agent finished its turn.
    Finished,
    /// The agent could not start, crashed or reported an error.
    Failed,
    /// The person stopped it: Stop, a hand-off, or a message that steers it.
    Stopped,
    /// Threadline ended it: it quit or restarted while the run was open, put the run to sleep, or a plan limit ran out.
    Interrupted,
    /// It ended without finishing and nothing recorded why: an event from before `end` existed. Never written.
    Unknown,
}

impl RunEnd {
    /// The reason an event carries, or the most that `ok` alone can say for an event written without one.
    pub fn of(ok: bool, end: Option<RunEnd>) -> RunEnd {
        match (end, ok) {
            (Some(end), _) => end,
            (None, true) => RunEnd::Finished,
            (None, false) => RunEnd::Unknown,
        }
    }

    /// Only a real failure is one. A run somebody stopped did not fail.
    pub fn failed(self) -> bool {
        self == RunEnd::Failed
    }
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignVariant {
    pub key: String,
    pub title: String,
    pub path: String,
    /// Done-when items (1-based) the option shows, from its `threadline:covers` meta tag.
    #[serde(default)]
    pub covers: Vec<u32>,
    /// Where the option runs in the app, when it was built as a real page rather than drawn.
    #[serde(default)]
    pub route: Option<String>,
    /// The temporary files that make up a real-page option.
    #[serde(default)]
    pub files: Vec<String>,
}

/// An option the agent built as a real page, listed in `<dir>/options.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveOption {
    pub key: String,
    pub title: String,
    pub route: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub covers: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ShipMethod {
    Merge,
    PullRequest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FileChange {
    pub path: String,
    pub added: u32,
    pub removed: u32,
}
