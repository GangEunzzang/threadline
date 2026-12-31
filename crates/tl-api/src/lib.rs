use serde::{Deserialize, Serialize};
use tl_core::{Event, FeatureId, RepoConfig, ShipMethod, TokenValue};
use ts_rs::TS;

#[derive(Debug, Deserialize, Serialize, TS)]
#[ts(export)]
#[serde(tag = "method", content = "params")]
pub enum Request {
    #[serde(rename = "daemon.info")]
    DaemonInfo,
    #[serde(rename = "daemon.shutdown")]
    DaemonShutdown,
    #[serde(rename = "repo.open")]
    RepoOpen { path: String },
    #[serde(rename = "repo.recent")]
    RepoRecent,
    /// Git repositories in the folder a repository sits in, the ones worked on last first.
    #[serde(rename = "repo.nearby")]
    RepoNearby { path: String },
    /// Whether a sidebar repository's folder is still there, without opening it.
    #[serde(rename = "repo.check")]
    RepoCheck { path: String },
    /// Opens a repository at its new folder, keeping the features and history it had at `from`.
    #[serde(rename = "repo.relocate")]
    RepoRelocate { from: String, to: String },
    #[serde(rename = "repo.setup")]
    RepoSetup { repo: String },
    #[serde(rename = "config.save")]
    ConfigSave { repo: String, config: Box<RepoConfig> },
    /// Where the repository's `threadline/` record is kept: in the repository, or on this Mac only.
    #[serde(rename = "record.get")]
    RecordGet { repo: String },
    /// Moves the record between the repository and this Mac. `committed` says what happens to record files git already has.
    #[serde(rename = "record.set")]
    RecordSet {
        repo: String,
        mode: tl_core::RecordMode,
        #[serde(default)]
        #[ts(optional)]
        committed: Option<tl_core::Committed>,
    },
    #[serde(rename = "sample.create")]
    SampleCreate,
    #[serde(rename = "agents.detect")]
    AgentsDetect,
    /// Plan limits per agent account. `refresh` asks the accounts again instead of using the last reading.
    #[serde(rename = "agents.usage")]
    AgentsUsage { #[serde(default)] #[ts(optional)] refresh: Option<bool> },
    #[serde(rename = "features.list")]
    FeaturesList { repo: String },
    #[serde(rename = "feature.get")]
    FeatureGet { repo: String, id: FeatureId },
    #[serde(rename = "feature.thread")]
    FeatureThread { repo: String, id: FeatureId },
    #[serde(rename = "feature.create")]
    FeatureCreate {
        repo: String,
        description: String,
        #[serde(default)]
        #[ts(optional)]
        from: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        on: Option<FeatureId>,
        /// Check out only these folders in the feature's folder (git sparse-checkout).
        #[serde(default)]
        #[ts(optional)]
        only: Option<Vec<String>>,
        /// Other repositories of the project the feature works in too.
        #[serde(default)]
        #[ts(optional)]
        repos: Option<Vec<tl_core::project::RepoPick>>,
    },
    /// The repository's tracked folders, and whether it's big enough to offer a partial checkout.
    #[serde(rename = "repo.layout")]
    RepoLayout { repo: String },
    /// Checks out only `folders` in the feature's folder; empty checks out everything again.
    #[serde(rename = "feature.partial_checkout")]
    FeaturePartialCheckout { repo: String, id: FeatureId, folders: Vec<String> },
    #[serde(rename = "spec.edit")]
    SpecEdit {
        repo: String,
        id: FeatureId,
        body: String,
        /// The spec this text was typed over; what was added to the spec since is kept.
        #[serde(default)]
        base: Option<String>,
    },
    #[serde(rename = "spec.review")]
    SpecReview { repo: String, id: FeatureId },
    #[serde(rename = "spec.draft")]
    SpecDraft { repo: String, id: FeatureId },
    #[serde(rename = "spec.answer")]
    SpecAnswer { repo: String, id: FeatureId, question: String, answer: String },
    #[serde(rename = "spec.ask")]
    SpecAsk { repo: String, id: FeatureId, question: String },
    #[serde(rename = "spec.add")]
    SpecAdd { repo: String, id: FeatureId, suggestion: tl_core::spec::SpecSuggestion },
    #[serde(rename = "spec.verify")]
    SpecVerify { repo: String, id: FeatureId },
    #[serde(rename = "spec.approve")]
    SpecApprove { repo: String, id: FeatureId },
    #[serde(rename = "message.send")]
    MessageSend { repo: String, id: FeatureId, text: String, agent: Option<String>, allow_commands: Option<bool>, #[serde(default)] attachments: Vec<String>, #[serde(default)] #[ts(optional)] target: Option<tl_core::VariantTarget>, #[serde(default)] #[ts(optional)] model: Option<tl_core::ModelChoice> },
    #[serde(rename = "message.send_queued")]
    MessageSendQueued { repo: String, id: FeatureId },
    #[serde(rename = "message.cancel")]
    MessageCancel { repo: String, id: FeatureId, #[ts(type = "number")] seq: i64 },
    #[serde(rename = "message.edit_queued")]
    MessageEditQueued { repo: String, id: FeatureId, #[ts(type = "number")] seq: i64, text: String },
    #[serde(rename = "message.reorder_queued")]
    MessageReorderQueued { repo: String, id: FeatureId, #[ts(type = "number[]")] seqs: Vec<i64> },
    #[serde(rename = "models.list")]
    ModelsList { repo: String },
    #[serde(rename = "models.set_default")]
    ModelsSetDefault { repo: String, agent: String, choice: tl_core::ModelChoice },
    #[serde(rename = "attach.paste")]
    AttachPaste { repo: String, id: FeatureId, png_base64: String },
    #[serde(rename = "term.run")]
    TermRun { repo: String, id: FeatureId, command: String },
    #[serde(rename = "process.get")]
    ProcessGet { repo: String, id: FeatureId, kind: tl_core::workspace::ProcessKind },
    #[serde(rename = "process.stop")]
    ProcessStop { repo: String, id: FeatureId, kind: tl_core::workspace::ProcessKind },
    #[serde(rename = "preview.get")]
    PreviewGet { repo: String, id: FeatureId },
    #[serde(rename = "preview.start")]
    PreviewStart { repo: String, id: FeatureId },
    #[serde(rename = "term.open")]
    TermOpen { repo: String, id: FeatureId, resume: bool },
    #[serde(rename = "term.layout")]
    TermLayout { repo: String, id: FeatureId },
    #[serde(rename = "term.save")]
    TermSave { repo: String, id: FeatureId, layout: tl_core::terminal::TermLayout },
    #[serde(rename = "term.attach")]
    TermAttach { repo: String, id: FeatureId, pane: String, cols: u16, rows: u16, #[serde(default)] restart: bool },
    #[serde(rename = "term.write")]
    TermWrite { repo: String, pane: String, data: String },
    #[serde(rename = "term.resize")]
    TermResize { repo: String, pane: String, cols: u16, rows: u16 },
    /// `ignore_whitespace` leaves whitespace-only changes out; `full` adds the whole file as context; `since` diffs from a review point.
    #[serde(rename = "feature.diff")]
    FeatureDiff { repo: String, id: FeatureId, path: String, #[serde(default)] #[ts(optional)] ignore_whitespace: Option<bool>, #[serde(default)] #[ts(optional)] full: Option<bool>, #[serde(default)] #[ts(optional)] since: Option<String> },
    /// An image changed by the feature, as it was (`old`) or is now, as a data URL; `since` compares with a review point.
    #[serde(rename = "feature.image")]
    FeatureImage { repo: String, id: FeatureId, path: String, old: bool, #[serde(default)] #[ts(optional)] since: Option<String> },
    #[serde(rename = "review.point")]
    ReviewPointGet { repo: String, id: FeatureId },
    #[serde(rename = "review.mark")]
    ReviewMark { repo: String, id: FeatureId },
    #[serde(rename = "review.files")]
    ReviewFiles { repo: String, id: FeatureId, since: String },
    #[serde(rename = "feature.kinds")]
    FeatureKinds { repo: String, id: FeatureId },
    #[serde(rename = "commit.status")]
    CommitStatus { repo: String, id: FeatureId },
    #[serde(rename = "commit.diff")]
    CommitDiff { repo: String, id: FeatureId, path: String, staged: bool },
    #[serde(rename = "commit.stage")]
    CommitStage { repo: String, id: FeatureId, paths: Vec<String> },
    #[serde(rename = "commit.unstage")]
    CommitUnstage { repo: String, id: FeatureId, paths: Vec<String> },
    /// Stages the parts of a file given as a patch, or takes them back out with `unstage`.
    #[serde(rename = "commit.part")]
    CommitPart { repo: String, id: FeatureId, patch: String, unstage: bool },
    #[serde(rename = "commit.draft")]
    CommitDraft { repo: String, id: FeatureId },
    #[serde(rename = "commit.create")]
    CommitCreate { repo: String, id: FeatureId, message: String, amend: bool },
    /// Shortcut changes from the defaults; a null binding turns the shortcut off.
    #[serde(rename = "keys.get")]
    KeysGet,
    #[serde(rename = "keys.set")]
    KeysSet { bindings: Keybindings },
    #[serde(rename = "checks.suggest")]
    ChecksSuggest { repo: String, id: FeatureId },
    #[serde(rename = "checks.run")]
    ChecksRun { repo: String, id: FeatureId, command: String },
    #[serde(rename = "qa.verify")]
    QaVerify { repo: String, id: FeatureId },
    #[serde(rename = "ship.options")]
    ShipOptions { repo: String, id: FeatureId },
    #[serde(rename = "ship.run")]
    ShipRun { repo: String, id: FeatureId, method: ShipMethod, #[serde(default)] text: Option<tl_core::PrDraft>, #[serde(default)] #[ts(optional)] draft: Option<bool>, /// Rule checks a person lets through for this ship; the override is logged.
        #[serde(default)] #[ts(optional)] allow_rules: Option<Vec<String>> },
    #[serde(rename = "worktrees.list")]
    WorktreesList { repo: String },
    #[serde(rename = "worktrees.checkouts")]
    WorktreeCheckouts { repo: String },
    #[serde(rename = "worktrees.copy")]
    WorktreeCopy { repo: String, path: String, description: String },
    #[serde(rename = "worktrees.keep")]
    WorktreesKeep { repo: String, id: FeatureId, keep: bool },
    #[serde(rename = "worktrees.remove")]
    WorktreesRemove { repo: String, id: FeatureId },
    /// Agent runs, newest first, with tokens, time and cost; `feature` limits them to one feature.
    #[serde(rename = "runs.list")]
    RunsList {
        repo: String,
        #[serde(default)]
        #[ts(optional)]
        feature: Option<FeatureId>,
    },
    /// The price table costs are estimated with, and the file that changes it.
    #[serde(rename = "usage.prices")]
    UsagePrices,
    /// Builds, checks, pull requests and map runs that ended in the last two weeks, newest first.
    #[serde(rename = "work.finished")]
    WorkFinished { repo: String },
    /// A finished feature on one page: what was asked, the diff by area, the screens it changed, a replay, checks and the pull request.
    #[serde(rename = "work.review_pack")]
    WorkReviewPack { repo: String, id: tl_core::FeatureId },
    #[serde(rename = "repo.clone")]
    RepoClone { url: String, parent: String },
    /// Makes a folder that isn't a repository yet, or has no commits, into one with a first commit, then opens it.
    #[serde(rename = "repo.init")]
    RepoInit { path: String },
    /// Gives a repository without `origin` one: `url`, or with no url a new private GitHub repository through gh. Pushes the checked-out branch.
    #[serde(rename = "repo.add_origin")]
    RepoAddOrigin { repo: String, #[serde(default)] #[ts(optional)] url: Option<String> },
    #[serde(rename = "issues.trackers")]
    IssuesTrackers { repo: String },
    #[serde(rename = "issues.list")]
    IssuesList { repo: String, source: tl_core::IssueSource, query: String },
    #[serde(rename = "issues.connect")]
    IssuesConnect { repo: String, source: tl_core::IssueSource, fields: std::collections::BTreeMap<String, String> },
    #[serde(rename = "feature.from_issue")]
    FeatureFromIssue { repo: String, issue: tl_core::Issue, #[serde(default)] #[ts(optional)] from: Option<String>, #[serde(default)] #[ts(optional)] on: Option<FeatureId>, #[serde(default)] #[ts(optional)] repos: Option<Vec<tl_core::project::RepoPick>> },
    /// Features and collected threads tied to a pull request or issue address, an issue key or `#12`.
    #[serde(rename = "links.find")]
    LinksFind { repo: String, query: String },
    /// Starts a feature from a pull request address (on top of its branch) or an issue address or key.
    #[serde(rename = "feature.from_link")]
    FeatureFromLink { repo: String, url: String },
    /// Attaches an address to a feature; a second time with another title renames it.
    #[serde(rename = "references.add")]
    ReferencesAdd { repo: String, id: FeatureId, url: String, #[serde(default)] #[ts(optional)] title: Option<String> },
    #[serde(rename = "references.remove")]
    ReferencesRemove { repo: String, id: FeatureId, url: String },
    #[serde(rename = "design.reopen")]
    DesignReopen { repo: String, id: FeatureId },
    #[serde(rename = "design.import")]
    DesignImport { repo: String, id: FeatureId, image: String },
    /// Asks the agent to rebuild an image as one editable design. `agent` overrides the feature's agent for this run.
    #[serde(rename = "design.from_image")]
    DesignFromImage { repo: String, id: FeatureId, image: String, #[serde(default)] #[ts(optional)] note: Option<String>, #[serde(default)] #[ts(optional)] agent: Option<String>, #[serde(default)] #[ts(optional)] allow_commands: Option<bool> },
    /// Whether the feature's agent can work from an image, and which installed agents can.
    #[serde(rename = "design.image_ready")]
    DesignImageReady { repo: String, id: FeatureId },
    /// An image a design round started from, or one waiting among the feature's attachments, as a `data:` URL.
    #[serde(rename = "design.image")]
    DesignImage { repo: String, id: FeatureId, path: String },
    /// Every agent account with who is signed in, its plan and limits.
    #[serde(rename = "accounts.list")]
    AccountsList { #[serde(default)] #[ts(optional)] refresh: Option<bool> },
    /// Adds an account in its own folder, waiting for its sign-in.
    #[serde(rename = "accounts.add")]
    AccountsAdd { agent: String },
    /// Opens Terminal.app on the agent's sign-in for the account.
    #[serde(rename = "accounts.sign_in")]
    AccountsSignIn { agent: String, id: String },
    /// Runs the agent's sign-in for the account in an in-app terminal pane, and hands back its output so far.
    #[serde(rename = "accounts.pane")]
    AccountsPane { agent: String, id: String, cols: u16, rows: u16, #[serde(default)] restart: bool },
    #[serde(rename = "accounts.pane_write")]
    AccountsPaneWrite { pane: String, data: String },
    #[serde(rename = "accounts.pane_resize")]
    AccountsPaneResize { pane: String, cols: u16, rows: u16 },
    #[serde(rename = "accounts.pane_close")]
    AccountsPaneClose { pane: String },
    #[serde(rename = "accounts.remove")]
    AccountsRemove { agent: String, id: String },
    /// The order switching tries an agent's accounts in.
    #[serde(rename = "accounts.order")]
    AccountsOrder { agent: String, ids: Vec<String> },
    #[serde(rename = "accounts.default")]
    AccountsDefault { agent: String, id: String },
    #[serde(rename = "accounts.prefs")]
    AccountsPrefs { prefs: tl_core::AccountPrefs },
    /// The account a feature's runs of `agent` use.
    #[serde(rename = "feature.account")]
    FeatureAccount { repo: String, id: FeatureId, agent: String, account: String },
    #[serde(rename = "machine.get")]
    MachineGet,
    #[serde(rename = "machine.set")]
    MachineSet { prefs: tl_core::MachinePrefs },
    #[serde(rename = "open.apps")]
    OpenApps,
    #[serde(rename = "open.in")]
    OpenIn { repo: String, id: FeatureId, app: tl_core::OpenApp },
    #[serde(rename = "agents.tools")]
    AgentsTools { repo: Option<String> },
    #[serde(rename = "tools.allow")]
    ToolsAllow { repo: String, id: FeatureId, rule: String, always: bool, allow_commands: Option<bool> },
    #[serde(rename = "tools.remember")]
    ToolsRemember { repo: String, rule: String },
    #[serde(rename = "tools.forget")]
    ToolsForget { repo: String, rule: String },
    #[serde(rename = "settings.locale")]
    SettingsLocale { lang: String },
    #[serde(rename = "map.get")]
    MapGet { repo: String },
    #[serde(rename = "map.draft")]
    MapDraft { repo: String },
    /// `drafted` saves a fresh draft, which then gets looked over for clean-ups.
    #[serde(rename = "map.save")]
    MapSave { repo: String, map: tl_core::map::FeatureMap, #[serde(default)] drafted: Option<bool> },
    #[serde(rename = "map.run")]
    MapRun { repo: String, screen: String },
    #[serde(rename = "map.runs")]
    MapRuns { repo: String, screen: String, feature: Option<tl_core::FeatureId> },
    /// A feature's newest capture of a screen next to the repository's, with the changed areas.
    #[serde(rename = "map.visual")]
    MapVisual { repo: String, screen: String, feature: tl_core::FeatureId },
    #[serde(rename = "map.cancel")]
    MapCancel { repo: String, feature: Option<tl_core::FeatureId>, screen: String },
    #[serde(rename = "map.run_all")]
    MapRunAll { repo: String, #[serde(default)] scope: tl_core::RunScope },
    #[serde(rename = "map.stop_all")]
    MapStopAll { repo: String },
    /// Photographs the map's screens in the running web app, or one screen.
    #[serde(rename = "map.photos_take")]
    MapPhotosTake { repo: String, #[serde(default)] screen: Option<String> },
    /// Stops taking photos, or puts the finished notice away.
    #[serde(rename = "map.photos_stop")]
    MapPhotosStop { repo: String },
    #[serde(rename = "map.photos_sign_in")]
    MapPhotosSignIn { repo: String },
    #[serde(rename = "map.test_account")]
    MapTestAccount { repo: String },
    /// Keeps the account photos sign in with, or forgets it.
    #[serde(rename = "map.set_test_account")]
    MapSetTestAccount { repo: String, account: Option<tl_core::test_account::TestAccountPick> },
    #[serde(rename = "map.photo")]
    MapPhoto { repo: String, screen: String, #[serde(default)] full: bool },
    #[serde(rename = "map.clear_batch")]
    MapClearBatch { repo: String },
    /// Checks what the goal's runs need. Everything ready: `go`. Otherwise starts what starts by itself, asks for the rest (`consent` says yes), waits and starts the runs.
    #[serde(rename = "map.get_ready")]
    MapGetReady { repo: String, goal: tl_core::ready::ReadyGoal, #[serde(default)] consent: bool },
    #[serde(rename = "map.ready_cancel")]
    MapReadyCancel { repo: String },
    #[serde(rename = "map.ready_anyway")]
    MapReadyAnyway { repo: String },
    /// What getting ready may do without asking in this repository.
    #[serde(rename = "map.ready_settings")]
    MapReadySettings { repo: String },
    #[serde(rename = "map.set_ready_settings")]
    MapSetReadySettings { repo: String, settings: tl_core::ready::ReadySettings },
    /// How much disk the repository's runs use, and how much is kept.
    #[serde(rename = "map.storage")]
    MapStorage { repo: String },
    #[serde(rename = "map.set_storage_settings")]
    MapSetStorageSettings { repo: String, settings: tl_core::storage::StorageSettings },
    #[serde(rename = "map.clean_storage")]
    MapCleanStorage { repo: String },
    /// Keeps a run, with its recording, out of cleanup.
    #[serde(rename = "map.pin_run")]
    MapPinRun { repo: String, run: String, pinned: bool },
    /// Cards for what a failure needs: `needs` from a run's manifest, what `text` (its output) points at, and `probes` to check.
    /// `command` is the run's journey command, so a fix the harness only sketched can be completed from it.
    #[serde(rename = "blockers.find")]
    /// `feature`: the failure is that feature's checks, so a folder whose packages were never installed is named too.
    BlockersFind { repo: String, #[serde(default)] text: String, #[serde(default)] needs: Vec<tl_core::blocker::Blocker>, #[serde(default)] probes: Vec<tl_core::blocker::Probe>, #[serde(default)] #[ts(optional)] command: Option<String>, #[serde(default)] #[ts(optional)] feature: Option<FeatureId> },
    /// Runs one of a card's fixes; only ever sent when the person pressed it or allowed it for the repository.
    #[serde(rename = "blockers.fix")]
    BlockersFix { repo: String, blocker: tl_core::blocker::Blocker, fix: u32 },
    #[serde(rename = "blockers.auto")]
    BlockersAuto { repo: String, id: String, on: bool },
    #[serde(rename = "map.compare")]
    MapCompare { repo: String, screen: String, run: String },
    #[serde(rename = "qa.screens")]
    QaScreens { repo: String, id: tl_core::FeatureId },
    #[serde(rename = "qa.run_screens")]
    QaRunScreens { repo: String, id: tl_core::FeatureId, #[serde(default)] #[ts(optional)] screen: Option<String> },
    #[serde(rename = "map.run_file")]
    MapRunFile { repo: String, run: String, name: String },
    #[serde(rename = "map.send_back")]
    MapSendBack {
        repo: String,
        screen: String,
        run: String,
        step: u32,
        #[serde(default)]
        #[ts(optional)]
        review_thread: Option<String>,
        /// Send it to the worker whose saved result the failed run checked.
        #[serde(default)]
        #[ts(optional)]
        to_source_worker: Option<bool>,
    },
    #[serde(rename = "map.prototype")]
    MapPrototype { repo: String },
    #[serde(rename = "map.prototype_export")]
    MapPrototypeExport { repo: String, path: String },
    /// Looks at the repository now; when it moved, the map takes in new and removed routes and marks changed screens.
    #[serde(rename = "map.follow")]
    MapFollow { repo: String },
    #[serde(rename = "map.undo_update")]
    MapUndoUpdate { repo: String, id: u32 },
    #[serde(rename = "map.seen_update")]
    MapSeenUpdate { repo: String, id: u32 },
    /// A screen whose route is gone: `remove` takes it off the map, otherwise it stays without the flag.
    #[serde(rename = "map.resolve_removed")]
    MapResolveRemoved { repo: String, screen: String, remove: bool },
    /// Starts an agent on updating a screen's journeys after a change broke them.
    #[serde(rename = "map.update_journey")]
    MapUpdateJourney { repo: String, screen: String },
    /// The checkout against its upstream, fetched quietly first, so a run doesn't test old code.
    #[serde(rename = "map.checkout")]
    MapCheckout { repo: String },
    /// Fast-forwards the checkout, or checks out the upstream detached; refused when it has uncommitted changes.
    /// With `auto`, only when the repository's **Fix the Mac without asking** is on, and the move is listed with what was fixed.
    #[serde(rename = "map.update_checkout")]
    MapUpdateCheckout { repo: String, #[serde(default)] #[ts(optional)] auto: Option<bool> },
    #[serde(rename = "setup.starters")]
    SetupStarters { repo: String },
    /// The Android SDK, virtual devices and devices on this Mac, and what to fix before a map run can drive one.
    #[serde(rename = "setup.android")]
    SetupAndroid { repo: String },
    #[serde(rename = "setup.write_starter")]
    SetupWriteStarter { repo: String, kind: tl_core::StarterKind, use_on_map: bool },
    #[serde(rename = "ship.draft")]
    ShipDraft { repo: String, id: FeatureId },
    #[serde(rename = "pr.status")]
    PrStatus { repo: String, id: FeatureId },
    #[serde(rename = "pr.feedback")]
    PrFeedback { repo: String, id: FeatureId },
    #[serde(rename = "pr.merge")]
    PrMerge { repo: String, id: FeatureId, method: tl_core::MergeStyle, auto: bool },
    #[serde(rename = "pr.auto_off")]
    PrAutoOff { repo: String, id: FeatureId },
    #[serde(rename = "pr.ready")]
    PrReady { repo: String, id: FeatureId },
    #[serde(rename = "pr.request_review")]
    PrRequestReview { repo: String, id: FeatureId, reviewer: String, head: String },
    #[serde(rename = "pr.threads")]
    PrThreads { repo: String, id: FeatureId },
    #[serde(rename = "pr.reply")]
    PrReply { repo: String, id: FeatureId, thread: Option<String>, body: String },
    #[serde(rename = "pr.resolve")]
    PrResolve { repo: String, id: FeatureId, thread: String, resolved: bool },
    #[serde(rename = "pr.react")]
    PrReact { repo: String, id: FeatureId, comment: String, reaction: tl_core::Reaction, on: bool },
    #[serde(rename = "pr.thread_to_agent")]
    PrThreadToAgent { repo: String, id: FeatureId, thread: String },
    #[serde(rename = "pr.draft_reply")]
    PrDraftReply { repo: String, id: FeatureId, thread: String },
    #[serde(rename = "pr.draft_reply_stop")]
    PrDraftReplyStop { repo: String, id: FeatureId, thread: String },
    #[serde(rename = "feature.stack")]
    FeatureStack { repo: String, id: FeatureId },
    /// Every git host and issue tracker with who is signed in and how to sign in with one click.
    #[serde(rename = "connect.list")]
    ConnectList,
    /// Starts a browser sign-in; open the returned page and ask `connect.status` until it's done.
    #[serde(rename = "connect.start")]
    ConnectStart { service: tl_core::Service, #[serde(default)] #[ts(optional)] server: Option<String> },
    #[serde(rename = "connect.status")]
    ConnectStatus { id: String },
    #[serde(rename = "connect.cancel")]
    ConnectCancel { id: String },
    /// Connects with a sign-in already on this Mac, such as glab or an environment variable.
    #[serde(rename = "connect.use")]
    ConnectUse { service: tl_core::Service, id: String },
    /// Saves the app registered with the service once, so browser sign-ins can start.
    #[serde(rename = "connect.register")]
    ConnectRegister { service: tl_core::Service, client_id: String, #[serde(default)] #[ts(optional)] client_secret: Option<String>, #[serde(default)] #[ts(optional)] server: Option<String> },
    #[serde(rename = "connect.disconnect")]
    ConnectDisconnect { service: tl_core::Service },
    /// Whether the person already starred Threadline on GitHub, asked through gh; null when gh can't say.
    #[serde(rename = "star.get")]
    StarGet,
    /// Stars Threadline on GitHub with the person's gh sign-in; false when gh couldn't.
    #[serde(rename = "star.give")]
    StarGive,
    #[serde(rename = "hosts.list")]
    HostsList { repo: String },
    #[serde(rename = "hosts.connect")]
    HostsConnect { repo: String, host: tl_core::GitHost, fields: std::collections::BTreeMap<String, String> },
    #[serde(rename = "branches.list")]
    BranchesList { repo: String },
    #[serde(rename = "branch.status")]
    BranchStatus { repo: String, id: FeatureId },
    #[serde(rename = "branch.update")]
    BranchUpdate { repo: String, id: FeatureId },
    #[serde(rename = "branch.send_conflicts")]
    BranchSendConflicts { repo: String, id: FeatureId, files: Vec<String> },
    #[serde(rename = "design.start")]
    DesignStart { repo: String, id: FeatureId, brief: String, allow_commands: Option<bool>, references: Option<Vec<String>>, #[serde(default)] #[ts(optional)] set: Option<String> },
    #[serde(rename = "design.set_pick")]
    DesignSetPick { repo: String, id: FeatureId, set: String },
    #[serde(rename = "design.variants")]
    DesignVariants { repo: String, id: FeatureId, round: u32 },
    #[serde(rename = "design.file")]
    DesignFile { repo: String, id: FeatureId, path: String },
    #[serde(rename = "design.approve")]
    DesignApprove { repo: String, id: FeatureId, round: u32, key: String },
    #[serde(rename = "design.skip")]
    DesignSkip { repo: String, id: FeatureId },
    #[serde(rename = "designs.library")]
    DesignsLibrary { repo: String },
    #[serde(rename = "designs.capture")]
    DesignsCapture { repo: String, screen: String, url: String },
    #[serde(rename = "design.capture")]
    DesignCapture { repo: String, id: FeatureId, url: String, reference: Option<bool> },
    #[serde(rename = "designs.sign_in")]
    DesignsSignIn { repo: String, url: String },
    #[serde(rename = "designs.last_capture")]
    DesignsLastCapture { repo: String, screen: String },
    #[serde(rename = "ds.get")]
    DsGet { repo: String, #[serde(default)] #[ts(optional)] set: Option<String> },
    #[serde(rename = "ds.sets")]
    DsSets { repo: String, #[serde(default)] #[ts(optional)] feature: Option<FeatureId> },
    #[serde(rename = "ds.set_create")]
    DsSetCreate { repo: String, name: String, from: tl_core::SetFrom },
    #[serde(rename = "ds.set_rename")]
    DsSetRename { repo: String, set: String, name: String },
    #[serde(rename = "ds.set_delete")]
    DsSetDelete { repo: String, set: String },
    #[serde(rename = "ds.set_default")]
    DsSetDefault { repo: String, set: String },
    #[serde(rename = "ds.set_app")]
    DsSetApp { repo: String, set: String, app: Option<String> },
    #[serde(rename = "ds.set_notes")]
    DsSetNotes { repo: String, set: String, notes: String },
    #[serde(rename = "ds.set_save")]
    DsSetSave { repo: String, set: String, theme: Option<String>, tokens: Vec<TokenValue> },
    #[serde(rename = "ds.set_export")]
    DsSetExport { repo: String, set: String, file: String },
    #[serde(rename = "ds.set_map")]
    DsSetMap { repo: String, from: String, to: String, token: String, target: Option<String> },
    #[serde(rename = "ds.presets")]
    DsPresets,
    #[serde(rename = "ds.fork")]
    DsFork { repo: String, preset: String, name: String },
    #[serde(rename = "ds.save")]
    DsSave { repo: String, tokens: Vec<TokenValue> },
    #[serde(rename = "ds.import")]
    DsImport { repo: String, file: String },
    #[serde(rename = "ds.fix")]
    DsFix { repo: String },
    #[serde(rename = "design.pin_add")]
    DesignPinAdd { repo: String, id: FeatureId, round: u32, key: String, x: u32, y: u32, text: String },
    #[serde(rename = "design.pin_resolve")]
    DesignPinResolve { repo: String, id: FeatureId, pin: String },
    #[serde(rename = "design.pins_send")]
    DesignPinsSend { repo: String, id: FeatureId, allow_commands: Option<bool> },
    #[serde(rename = "design.edit_save")]
    DesignEditSave { repo: String, id: FeatureId, round: u32, key: String, revision: Option<u32>, html: String, edits: Vec<tl_core::DesignEdit>, timeline: Option<tl_core::timeline::Timeline> },
    #[serde(rename = "design.build")]
    DesignBuild { repo: String, id: FeatureId, #[ts(type = "number | null")] since: Option<u64> },
    #[serde(rename = "design.timeline")]
    DesignTimeline { repo: String, id: FeatureId, path: String },
    #[serde(rename = "design.edits_send")]
    DesignEditsSend { repo: String, id: FeatureId, round: u32, key: String, allow_commands: Option<bool> },
    #[serde(rename = "preview.pick_shot")]
    PreviewPickShot { repo: String, id: FeatureId, url: String, width: u32, height: u32 },
    #[serde(rename = "preview.save_pick")]
    PreviewSavePick { repo: String, id: FeatureId, png_base64: String },
    #[serde(rename = "browser.get")]
    BrowserGet { repo: String },
    #[serde(rename = "browser.add")]
    BrowserAdd { repo: String, name: String },
    #[serde(rename = "browser.rename")]
    BrowserRename { repo: String, profile: String, name: String },
    #[serde(rename = "browser.remove")]
    BrowserRemove { repo: String, profile: String },
    #[serde(rename = "browser.clear")]
    BrowserClear { repo: String, profile: String },
    #[serde(rename = "browser.select")]
    BrowserSelect { repo: String, profile: String },
    /// Copies cookies for `domain` from another browser on this Mac; the person agreed first.
    #[serde(rename = "browser.import")]
    BrowserImport { repo: String, profile: String, source: String, #[serde(default)] #[ts(optional)] from_profile: Option<String>, domain: String },
    #[serde(rename = "env.get")]
    EnvGet { repo: String, #[serde(default)] #[ts(optional)] id: Option<FeatureId> },
    /// For `keychain`, `value` is the secret and an empty value keeps the stored one.
    #[serde(rename = "env.set")]
    EnvSet { repo: String, name: String, source: tl_core::EnvSource, value: String },
    #[serde(rename = "env.remove")]
    EnvRemove { repo: String, name: String },
    /// Without `id`, the repository's default files; with `id` and no `files`, the feature goes back to the default.
    #[serde(rename = "env.files")]
    EnvFiles { repo: String, #[serde(default)] #[ts(optional)] id: Option<FeatureId>, #[serde(default)] #[ts(optional)] files: Option<Vec<String>> },
    #[serde(rename = "env.agents")]
    EnvAgents { repo: String, #[serde(default)] #[ts(optional)] id: Option<FeatureId>, name: String, on: bool },
    #[serde(rename = "env.mark")]
    EnvMark { repo: String, #[serde(default)] #[ts(optional)] id: Option<FeatureId>, name: String, secret: bool },
    /// Asked of a service on an SSH host by this Mac's service: the keychain names and references to read here.
    #[serde(rename = "env.needs")]
    EnvNeeds { repo: String },
    /// Sent by this Mac's service to one on an SSH host: values read here, kept in memory there.
    #[serde(rename = "env.lend")]
    EnvLend { repo: String, #[serde(default)] keychain: std::collections::BTreeMap<String, String>, #[serde(default)] refs: std::collections::BTreeMap<String, String> },
    #[serde(rename = "releases.get")]
    ReleasesGet { repo: String },
    #[serde(rename = "release.draft")]
    ReleaseDraft { repo: String },
    #[serde(rename = "release.start")]
    ReleaseStart { repo: String, note: String },
    #[serde(rename = "release.preview")]
    ReleasePreview { repo: String, branch: String },
    #[serde(rename = "release.promote")]
    ReleasePromote { repo: String, id: u32 },
    #[serde(rename = "release.cancel")]
    ReleaseCancel { repo: String, id: u32 },
    #[serde(rename = "release.rollback")]
    ReleaseRollback { repo: String, to: u32 },
    #[serde(rename = "release.note")]
    ReleaseNote { repo: String, id: u32, note: String },
    #[serde(rename = "run.stop")]
    RunStop { repo: String, id: FeatureId },
    #[serde(rename = "run.cancel_resume")]
    RunCancelResume { repo: String, id: FeatureId },
    /// Whether Confluence is connected, to which site and as whom.
    #[serde(rename = "confluence.connection")]
    ConfluenceConnection,
    /// Connects with a site, the account's email and an API token; they are checked with Confluence and kept in the keychain.
    #[serde(rename = "confluence.connect")]
    ConfluenceConnect { site: String, email: String, token: String },
    /// Saves an OAuth 2.0 (3LO) app's client ID and secret in the keychain, so browser sign-in can start.
    #[serde(rename = "confluence.register")]
    ConfluenceRegister { client_id: String, client_secret: String },
    #[serde(rename = "confluence.signin")]
    ConfluenceSignin,
    #[serde(rename = "confluence.signin_status")]
    ConfluenceSigninStatus { id: String },
    #[serde(rename = "confluence.signin_cancel")]
    ConfluenceSigninCancel { id: String },
    #[serde(rename = "confluence.disconnect")]
    ConfluenceDisconnect,
    /// The spaces this account can see and the pages matching what was typed (plain words or CQL).
    #[serde(rename = "confluence.find")]
    ConfluenceFind { query: String },
    #[serde(rename = "confluence.get")]
    ConfluenceGet { repo: String },
    /// Picks the spaces and pages this repository reads as docs, then reads them.
    #[serde(rename = "confluence.sources")]
    ConfluenceSources { repo: String, sources: Vec<tl_core::confluence::ConfluencePlace> },
    #[serde(rename = "confluence.sync")]
    ConfluenceSync { repo: String },
    /// A doc read from Confluence as the page it is there: its document tree, labels, version and the pages around it.
    #[serde(rename = "confluence.page")]
    ConfluencePage { repo: String, path: String },
    /// An attachment of a page as a `data:` address, by the id the page's document names it by.
    #[serde(rename = "confluence.file")]
    ConfluenceFile { repo: String, page: String, id: String },
    /// Saves a page to Confluence as its next version. `base` is the version the edit started from; when Confluence has a newer one, nothing is written and the conflict comes back.
    #[serde(rename = "confluence.save")]
    ConfluenceSave { repo: String, path: String, #[ts(type = "unknown")] adf: serde_json::Value, base: u32, #[serde(default)] #[ts(optional)] title: Option<String> },
    /// Reads one page again, taking Confluence's version.
    #[serde(rename = "confluence.refresh")]
    ConfluenceRefresh { repo: String, path: String },
    /// Makes a page below a page read here (by page id or doc path). Nothing is made without `confirm`.
    #[serde(rename = "confluence.create")]
    ConfluenceCreate { repo: String, parent: String, title: String, #[ts(type = "unknown")] adf: serde_json::Value, confirm: bool },
    /// Copies a page into the repository's `docs/` as Markdown and returns the new doc's path.
    #[serde(rename = "confluence.copy_in")]
    ConfluenceCopyIn { repo: String, path: String },
    /// The comments on a page read from Confluence: below it and on pieces of its text, each with its replies.
    #[serde(rename = "confluence.comments")]
    ConfluenceComments { repo: String, path: String },
    /// Adds a comment below a page, or a reply when `reply_to` names a comment. Nothing is written without `confirm`.
    #[serde(rename = "confluence.comment")]
    ConfluenceComment { repo: String, path: String, text: String, #[serde(default)] #[ts(optional)] reply_to: Option<String>, confirm: bool },
    /// Resolves or reopens a comment on a piece of the page's text. Nothing is written without `confirm`.
    #[serde(rename = "confluence.comment_resolve")]
    ConfluenceCommentResolve { repo: String, path: String, id: String, resolved: bool, confirm: bool },
    /// Publishes a repository doc to Confluence as a new page under `parent` or as the next version of `page`. Without `confirm`, only the plan.
    #[serde(rename = "confluence.publish")]
    ConfluencePublish { repo: String, path: String, #[serde(default)] #[ts(optional)] parent: Option<String>, #[serde(default)] #[ts(optional)] page: Option<String>, #[serde(default)] #[ts(optional)] title: Option<String>, confirm: bool },
    /// A page as Markdown: a doc read from Confluence, a page id or a link.
    #[serde(rename = "confluence.read")]
    ConfluenceRead { #[serde(default)] #[ts(optional)] repo: Option<String>, target: String },
    /// Whether Notion is connected, to which workspace, and what the integration can see.
    #[serde(rename = "notion.connection")]
    NotionConnection,
    /// Connects with an internal integration's token; it is checked with Notion and kept in the keychain.
    #[serde(rename = "notion.connect")]
    NotionConnect { token: String },
    /// Saves a public integration's client ID and secret in the keychain, so browser sign-in can start.
    #[serde(rename = "notion.register")]
    NotionRegister { client_id: String, client_secret: String },
    #[serde(rename = "notion.signin")]
    NotionSignin,
    #[serde(rename = "notion.signin_status")]
    NotionSigninStatus { id: String },
    #[serde(rename = "notion.signin_cancel")]
    NotionSigninCancel { id: String },
    /// Removes the token and any client secret from the keychain.
    #[serde(rename = "notion.disconnect")]
    NotionDisconnect,
    /// Counts again what the integration can see, after pages were shared with it.
    #[serde(rename = "notion.recount")]
    NotionRecount,
    /// Pages and databases the integration can see that match `query`.
    #[serde(rename = "notion.search")]
    NotionSearch { query: String, #[serde(default)] #[ts(optional)] cursor: Option<String> },
    #[serde(rename = "notion.get")]
    NotionGet { repo: String },
    /// Picks the pages and databases read in as docs, then reads them.
    #[serde(rename = "notion.sources")]
    NotionSources { repo: String, sources: Vec<tl_core::notion::NotionPlace> },
    #[serde(rename = "notion.sync")]
    NotionSync { repo: String, /** Walks every page again, whatever its edit time says, to find pages added below one. */ #[serde(default)] #[ts(optional)] full: Option<bool> },
    /// Everything shared with the integration as a tree, with what this repository reads ticked.
    #[serde(rename = "notion.shared")]
    NotionShared { repo: String },
    /// Reads the ticked pages and databases of that tree and nothing else, and starts a sync.
    #[serde(rename = "notion.pick")]
    NotionPick { repo: String, ids: Vec<String> },
    #[serde(rename = "notion.settings")]
    NotionSettings { repo: String, #[serde(default)] #[ts(optional)] in_repo: Option<bool>, #[serde(default)] #[ts(optional)] keep_in_sync: Option<bool> },
    /// Switches one kind of doc on or off for publishing, and says where it goes.
    #[serde(rename = "notion.kind")]
    NotionKind { repo: String, kind: tl_core::notion::PublishKind, on: bool, #[serde(default)] #[ts(optional)] place: Option<tl_core::notion::NotionPlace> },
    /// What publishing would do. `paths` limits it to those docs.
    #[serde(rename = "notion.plan")]
    NotionPlan { repo: String, #[serde(default)] #[ts(optional)] paths: Option<Vec<String>> },
    /// Publishes the named docs. Refused without `confirm`. `wait` answers once it is done instead of right away.
    #[serde(rename = "notion.publish")]
    NotionPublish { repo: String, paths: Vec<String>, confirm: bool, #[serde(default)] #[ts(optional)] wait: Option<bool> },
    #[serde(rename = "notion.diff")]
    NotionDiff { repo: String, path: String },
    #[serde(rename = "notion.resolve")]
    NotionResolve { repo: String, path: String, how: tl_core::notion::NotionResolve },
    /// Links a doc to a page that exists already, by id or link.
    #[serde(rename = "notion.link")]
    NotionLink { repo: String, path: String, page: String },
    #[serde(rename = "notion.unlink")]
    NotionUnlink { repo: String, path: String },
    /// A doc read from Notion as the page it is there: its blocks, icon, cover and the pages above it.
    #[serde(rename = "notion.page")]
    NotionPage { repo: String, path: String },
    /// A database read from Notion as a table, by its data source id.
    #[serde(rename = "notion.database")]
    NotionDatabase { repo: String, id: String },
    /// Keeps a page read from Notion as it was just edited here and sends only the changed blocks to Notion in the background.
    #[serde(rename = "notion.save_page")]
    NotionSavePage { repo: String, path: String, #[ts(type = "unknown[]")] blocks: serde_json::Value },
    /// Sends edits that still wait to Notion now.
    #[serde(rename = "notion.push")]
    NotionPush { repo: String },
    /// Makes a page in Notion under a page or database, with Markdown as its content, and reads it in as a doc.
    #[serde(rename = "notion.create_page")]
    NotionCreatePage { repo: String, parent: tl_core::notion::NotionPlace, title: String, #[serde(default)] #[ts(optional)] markdown: Option<String> },
    /// A page as Markdown: a doc read from Notion, a page id or a link.
    #[serde(rename = "notion.read")]
    NotionRead { #[serde(default)] #[ts(optional)] repo: Option<String>, target: String },
    /// Linear as the repository's Issues screen shows it, from what is kept on this Mac; nothing is asked of Linear.
    #[serde(rename = "linear.get")]
    LinearGet { repo: String },
    /// Reads what changed in Linear in the background; a read that just ran is not repeated unless `force` is set.
    #[serde(rename = "linear.sync")]
    LinearSync { repo: String, #[serde(default)] #[ts(optional)] force: Option<bool> },
    /// Connects with a personal API key; it is checked with Linear and kept in the keychain.
    #[serde(rename = "linear.connect")]
    LinearConnect { repo: String, key: String },
    #[serde(rename = "linear.disconnect")]
    LinearDisconnect { repo: String },
    /// Sets the teams whose issues the repository shows.
    #[serde(rename = "linear.teams")]
    LinearTeams { repo: String, teams: Vec<String> },
    /// Switches a team's own status moves for a repository: a pull request opened moves the issue to review, a merge to done. Both are off until set here.
    #[serde(rename = "linear.auto")]
    LinearAuto { repo: String, team: String, auto: tl_core::linear::LinearAuto },
    /// One issue as a page, by id or key: description, comments, relations, links and history.
    #[serde(rename = "linear.issue")]
    LinearIssue { id: String },
    /// Changes an issue in Linear right away and answers with the issue as Linear has it.
    #[serde(rename = "linear.update")]
    LinearUpdate { id: String, patch: tl_core::linear::LinearPatch },
    #[serde(rename = "linear.create")]
    LinearCreate { draft: tl_core::linear::LinearDraft },
    #[serde(rename = "linear.comment")]
    LinearComment { issue: String, body: String, #[serde(default)] #[ts(optional)] parent: Option<String> },
    #[serde(rename = "linear.comment_edit")]
    LinearCommentEdit { id: String, body: String },
    #[serde(rename = "linear.comment_delete")]
    LinearCommentDelete { id: String },
    #[serde(rename = "linear.relate")]
    LinearRelate { issue: String, other: String, kind: tl_core::linear::LinearRelationKind },
    #[serde(rename = "linear.unrelate")]
    LinearUnrelate { issue: String, relation: String },
    #[serde(rename = "linear.link_add")]
    LinearLinkAdd { issue: String, url: String, #[serde(default)] #[ts(optional)] title: Option<String> },
    #[serde(rename = "linear.link_remove")]
    LinearLinkRemove { issue: String, attachment: String },
    /// The workspace's issue templates.
    #[serde(rename = "linear.templates")]
    LinearTemplates,
    #[serde(rename = "docs.get")]
    DocsGet { repo: String },
    #[serde(rename = "docs.read")]
    DocsRead { repo: String, path: String },
    /// Saves a doc edited by hand. `base` is the hash of the text the edit started from; a file that changed since is not overwritten.
    #[serde(rename = "docs.save")]
    DocsSave { repo: String, path: String, text: String, #[serde(default)] #[ts(optional)] base: Option<String> },
    /// Removes a doc's file from the working tree, after it moved somewhere else.
    #[serde(rename = "docs.remove")]
    DocsRemove { repo: String, path: String },
    #[serde(rename = "docs.image")]
    DocsImage { repo: String, path: String },
    #[serde(rename = "docs.search")]
    DocsSearch { repo: String, query: String },
    /// Files a doc under a kind and/or a map screen by hand; saved in `threadline/docs.json`.
    #[serde(rename = "docs.file")]
    DocsFile { repo: String, path: String, #[serde(default)] kind: Option<tl_core::doc_index::DocKind>, #[serde(default)] screen: Option<String>, #[serde(default)] purpose: Option<tl_core::doc_health::Purpose> },
    /// Reads the code again and rewrites the generated reference pages (API, database, environment, commands).
    /// Pins a paragraph to code, unpins it, keeps it as still true, or drafts a rewrite of just that paragraph.
    #[serde(rename = "docs.pin")]
    DocsPin { repo: String, path: String, op: tl_core::doc_pins::PinOp },
    /// Stale pinned paragraphs, broken links and anchors, references to code that is gone and the style rules, over every doc.
    #[serde(rename = "docs.check")]
    DocsCheck { repo: String },
    /// The same check as a feature's change leaves the docs: its pinned code and the docs it touches.
    #[serde(rename = "docs.check_feature")]
    DocsCheckFeature { repo: String, id: FeatureId },
    #[serde(rename = "docs.regenerate")]
    DocsRegenerate { repo: String },
    /// What exporting the docs as a static site for a tool would write: sidebar, files and a preview. Nothing is written.
    #[serde(rename = "docs.site_plan")]
    DocsSitePlan { repo: String, tool: tl_core::doc_site::SiteTool },
    /// Writes the docs as a site into a folder on this Mac. Nothing is built, published or deployed.
    #[serde(rename = "docs.site_export")]
    DocsSiteExport { repo: String, tool: tl_core::doc_site::SiteTool, dir: String },
    /// Release notes drafted from what shipped since the last tag (or `since`), in the changelog's own style. Nothing is written.
    #[serde(rename = "release.notes")]
    ReleaseNotes { repo: String, #[serde(default)] #[ts(optional)] since: Option<String> },
    /// Writes reviewed notes into the changelog's Unreleased section.
    #[serde(rename = "release.notes_write")]
    ReleaseNotesWrite { repo: String, notes: String },
    /// Asks a question of the docs, rules, decisions and code: the passages found, and the agent's answer from them with citations.
    /// `passages_only` skips the agent. The answer arrives later: read it with `docs.asked`.
    #[serde(rename = "docs.ask")]
    DocsAsk { repo: String, question: String, #[serde(default)] #[ts(optional)] passages_only: Option<bool> },
    #[serde(rename = "docs.asked")]
    DocsAsked { repo: String, id: String },
    #[serde(rename = "docs.ask_stop")]
    DocsAskStop { repo: String, id: String },
    /// Drafts a how-to page from an answer; reviewed on the Docs screen.
    #[serde(rename = "docs.ask_save")]
    DocsAskSave { repo: String, id: String },
    /// Drafts the prose of one wiki page (the overview, the tour or an area) from the code it lists; reviewed before it is saved.
    #[serde(rename = "docs.wiki_draft")]
    DocsWikiDraft { repo: String, path: String },
    /// Drafts docs for one gap of an area: a missing overview, reference or how-to, its stale docs or its broken links.
    #[serde(rename = "docs.gap")]
    DocsGap { repo: String, area: String, need: tl_core::doc_health::GapKind },
    /// Marks a doc as checked against the current commit.
    #[serde(rename = "docs.reviewed")]
    DocsReviewed { repo: String, path: String },
    /// Drafts an update of one doc from the files it points at that changed.
    #[serde(rename = "docs.update")]
    DocsUpdate { repo: String, path: String },
    /// Sorts the docs no rule could place with one read-only agent run.
    #[serde(rename = "docs.sort")]
    DocsSort { repo: String },
    /// Clean-ups of the map and docs index waiting for review.
    #[serde(rename = "tidy.get")]
    TidyGet { repo: String },
    /// Asks the agent for clean-ups of the map and docs index; nothing changes until they are accepted.
    #[serde(rename = "tidy.run")]
    TidyRun { repo: String },
    /// Applies the proposals with these ids and commits them.
    #[serde(rename = "tidy.accept")]
    TidyAccept { repo: String, ids: Vec<String> },
    /// Turns these proposals down for good.
    #[serde(rename = "tidy.reject")]
    TidyReject { repo: String, ids: Vec<String> },
    /// A backend's domain map: areas of domains with their endpoint, table, doc and recent-work counts.
    #[serde(rename = "domains.get")]
    DomainsGet { repo: String },
    /// One domain with a page of 100 endpoints from `offset`, filtered by text and HTTP method.
    #[serde(rename = "domains.domain")]
    DomainsDomain {
        repo: String,
        id: String,
        #[serde(default)]
        #[ts(optional)]
        query: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        method: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        offset: Option<u32>,
    },
    /// One endpoint by method and full path.
    #[serde(rename = "domains.endpoint")]
    DomainsEndpoint {
        repo: String,
        method: String,
        path: String,
        /// The domain it was listed under: two services of one repository may both answer `GET /health`.
        #[serde(default)]
        #[ts(optional)]
        domain: Option<String>,
        /// The file that answers it, when two files of a domain do.
        #[serde(default)]
        #[ts(optional)]
        file: Option<String>,
    },
    /// The lines of a repository file around a line: a handler, an entity or a task.
    #[serde(rename = "domains.source")]
    DomainsSource { repo: String, path: String, line: u32 },
    /// Domains by name, endpoints by path and tables by name.
    #[serde(rename = "domains.search")]
    DomainsSearch {
        repo: String,
        query: String,
        #[serde(default)]
        #[ts(optional)]
        limit: Option<u32>,
    },
    /// Renames, moves, merges or splits a domain by hand.
    #[serde(rename = "domains.edit")]
    DomainsEdit { repo: String, edit: tl_core::domains::DomainEdit },
    /// Reads the code again now.
    #[serde(rename = "domains.rescan")]
    DomainsRescan { repo: String },
    /// Closes an update's note; 0 closes all of them.
    #[serde(rename = "domains.seen")]
    DomainsSeen { repo: String, id: u32 },
    /// How this repository's endpoints and calls meet the other repositories of its project, and repositories that seem to belong with it.
    #[serde(rename = "api_links.get")]
    ApiLinksGet { repo: String },
    /// The endpoints a screen's code requests, placed in the backends of the project.
    #[serde(rename = "api_links.screen")]
    ApiLinksScreen { repo: String, screen: String },
    /// What a change does across the project: a feature's, a collected thread's, or a branch, commit or `base..head`; the working folder when none is named.
    #[serde(rename = "api_links.impact")]
    ApiLinksImpact {
        repo: String,
        #[serde(default)]
        #[ts(optional)]
        id: Option<FeatureId>,
        #[serde(default)]
        #[ts(optional)]
        thread: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        reference: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        fresh: Option<bool>,
    },
    /// Reads the repository's requests again now.
    #[serde(rename = "api_links.rescan")]
    ApiLinksRescan { repo: String },
    /// Drafts starter docs for a repository with none.
    #[serde(rename = "docs.start")]
    DocsStart { repo: String },
    /// Agent rule files by layer, with what they point to, where they apply, and what needs a decision.
    #[serde(rename = "rules.get")]
    RulesGet { repo: String },
    /// The text of one rule file Threadline has read, by the path `rules.get` lists it under.
    #[serde(rename = "rules.read")]
    RulesRead { repo: String, path: String },
    /// Answers a consent card for a folder outside the repository: allow, refuse, or forget the answer (null). Only ever sent when the person pressed it.
    #[serde(rename = "rules.consent")]
    RulesConsent { repo: String, folder: String, #[serde(default)] allow: Option<bool> },
    /// The same answer for every folder on the grouped consent card, as the person saw them listed.
    #[serde(rename = "rules.consent_all")]
    RulesConsentAll { repo: String, folders: Vec<String>, allow: bool },
    #[serde(rename = "rules.dismiss")]
    RulesDismiss { repo: String, id: String },
    /// Points a broken pointer at the file it most likely means.
    #[serde(rename = "rules.repoint")]
    RulesRepoint { repo: String, id: String },
    /// Starts a feature that settles a conflict, a restatement or a broken pointer in the repository's rule files.
    #[serde(rename = "rules.settle")]
    RulesSettle { repo: String, id: String },
    /// The rule files that apply to a map area, a screen, a doc or a feature, most specific first.
    #[serde(rename = "rules.here")]
    RulesHere { repo: String, #[serde(default)] #[ts(optional)] area: Option<String>, #[serde(default)] #[ts(optional)] screen: Option<String>, #[serde(default)] #[ts(optional)] doc: Option<String>, #[serde(default)] #[ts(optional)] feature: Option<FeatureId> },
    /// Asks the agent for a short summary of one rule file.
    #[serde(rename = "rules.summarise")]
    RulesSummarise { repo: String, path: String },
    /// Drafts an AGENTS.md from the repository's conventions; reviewed on the Docs screen.
    #[serde(rename = "rules.draft")]
    RulesDraft { repo: String },
    /// One briefing about an area, a path, an issue or some words, cut to about `budget` tokens.
    /// Rules turned into checks, the git hooks that run them, and corrections that could become rules.
    #[serde(rename = "rules.enforce")]
    RulesEnforce { repo: String },
    /// Adds a check, or changes the one with the same id.
    #[serde(rename = "rules.check.save")]
    RulesCheckSave { repo: String, check: tl_core::rule_checks::RuleCheck },
    #[serde(rename = "rules.check.remove")]
    RulesCheckRemove { repo: String, id: String },
    /// A check that would enforce this rule, guessed from its words.
    #[serde(rename = "rules.check.suggest")]
    RulesCheckSuggest { repo: String, rule: String },
    /// The id a new check for this rule would get.
    #[serde(rename = "rules.check.id")]
    RulesCheckId { repo: String, rule: String },
    /// Adds the checks to the repository's git hooks, or takes them out.
    #[serde(rename = "rules.hooks")]
    RulesHooks { repo: String, on: bool },
    /// Writes a correction's rule line into the layer's instruction file.
    #[serde(rename = "rules.correction.accept")]
    RulesCorrectionAccept { repo: String, id: String, layer: tl_core::rules::RuleLayer, #[serde(default)] #[ts(optional)] line: Option<String> },
    #[serde(rename = "rules.correction.dismiss")]
    RulesCorrectionDismiss { repo: String, id: String },
    /// Asks the agent to name the rule a group of corrections amounts to.
    #[serde(rename = "rules.correction.name")]
    RulesCorrectionName { repo: String, id: String },
    /// Decision records with their status, and decisions caught in sessions, spec answers and pull requests waiting to be written.
    #[serde(rename = "decisions.get")]
    DecisionsGet { repo: String },
    /// Writes a proposal, as edited, as a decision record in the repository's style.
    #[serde(rename = "decisions.accept")]
    DecisionsAccept { repo: String, draft: tl_core::decisions::DecisionDraft },
    #[serde(rename = "decisions.dismiss")]
    DecisionsDismiss { repo: String, id: String },
    #[serde(rename = "decisions.status")]
    DecisionsStatus { repo: String, path: String, status: tl_core::decisions::DecisionStatus },
    #[serde(rename = "context.get")]
    ContextGet { repo: String, #[serde(default)] query: String, #[serde(default)] #[ts(optional)] budget: Option<u32> },
    /// The few lines an agent gets when a session starts in the repository; null unless the repository turned it on.
    #[serde(rename = "context.pointer")]
    ContextPointer { repo: String },
    /// Whether agents get that pointer in this repository, and where their session-start hook lives.
    #[serde(rename = "context.hook")]
    ContextHookGet { repo: String },
    /// Turns the pointer on or off for the repository; the hook goes into the agents' own hook settings next to whatever is there.
    #[serde(rename = "context.on_start")]
    ContextOnStart { repo: String, on: bool, #[serde(default)] #[ts(optional)] consent: Option<String> },
    /// What turning the pointer on would write into the agents' settings, to show before asking.
    #[serde(rename = "context.hook_plan")]
    ContextHookPlan { repo: String },
    /// Features, map screens, docs and their headings, and designs, ranked by how well they fit.
    #[serde(rename = "search.all")]
    SearchAll { repo: String, query: String },
    #[serde(rename = "docs.draft")]
    DocsDraft { repo: String, id: FeatureId },
    #[serde(rename = "docs.stop")]
    DocsStop { repo: String, id: FeatureId },
    #[serde(rename = "docs.accept")]
    DocsAccept { repo: String, id: FeatureId, path: String, #[serde(default)] text: Option<String> },
    #[serde(rename = "docs.dismiss")]
    DocsDismiss { repo: String, id: FeatureId, path: String },
    #[serde(rename = "docs.restore")]
    DocsRestore { repo: String, id: FeatureId, path: String },
    #[serde(rename = "pins.list")]
    PinsList { repo: String },
    #[serde(rename = "prompts.list")]
    PromptsList { repo: String },
    #[serde(rename = "prompts.save")]
    PromptsSave { repo: String, text: String, #[serde(default)] #[ts(optional)] name: Option<String> },
    #[serde(rename = "prompts.remove")]
    PromptsRemove { repo: String, id: String },
    #[serde(rename = "pins.set")]
    PinsSet { repo: String, ids: Vec<FeatureId> },
    #[serde(rename = "session.rewind_preview")]
    SessionRewindPreview { repo: String, id: FeatureId, #[ts(type = "number")] seq: i64 },
    #[serde(rename = "session.rewind")]
    SessionRewind { repo: String, id: FeatureId, #[ts(type = "number")] seq: i64, chat: bool, files: bool, #[serde(default)] #[ts(optional)] paths: Option<Vec<String>> },
    #[serde(rename = "session.undo_rewind")]
    SessionUndoRewind { repo: String, id: FeatureId },
    #[serde(rename = "session.fork")]
    SessionFork { repo: String, id: FeatureId, #[ts(type = "number")] seq: i64 },
    #[serde(rename = "task.stop")]
    TaskStop { repo: String, id: FeatureId, task: String },
    #[serde(rename = "sessions.list")]
    SessionsList { repo: String, query: String },
    #[serde(rename = "sessions.get")]
    SessionsGet { repo: String, agent: String, id: String, #[serde(default)] #[ts(optional)] around: Option<u32> },
    /// Full-text search over every agent session of the repositories asked, grouped by session. Reads new and grown session files into the index first, a few seconds' worth per call.
    #[serde(rename = "sessions.search")]
    SessionsSearch { search: tl_core::session_search::SessionSearchQuery },
    /// Empties the search index; the next search reads the session files again.
    #[serde(rename = "sessions.reindex")]
    SessionsReindex,
    #[serde(rename = "sessions.adopt")]
    SessionsAdopt { repo: String, agent: String, id: String, into: Option<FeatureId> },
    #[serde(rename = "files.list")]
    FilesList { repo: String, id: FeatureId, dir: String },
    #[serde(rename = "files.read")]
    FilesRead { repo: String, id: FeatureId, path: String },
    #[serde(rename = "files.write")]
    FilesWrite { repo: String, id: FeatureId, path: String, text: String, version: String },
    #[serde(rename = "files.create")]
    FilesCreate { repo: String, id: FeatureId, path: String, dir: bool },
    #[serde(rename = "files.rename")]
    FilesRename { repo: String, id: FeatureId, from: String, to: String },
    #[serde(rename = "files.delete")]
    FilesDelete { repo: String, id: FeatureId, path: String },
    #[serde(rename = "files.restore")]
    FilesRestore { repo: String, id: FeatureId, token: String },
    #[serde(rename = "files.trashed")]
    FilesTrashed { repo: String, id: FeatureId },
    #[serde(rename = "files.import")]
    FilesImport { repo: String, id: FeatureId, paths: Vec<String>, dir: String },
    #[serde(rename = "files.base")]
    FilesBase { repo: String, id: FeatureId, path: String },
    /// Fuzzy file search over a feature's folder, or the repository without `id`; for quick open and file mentions.
    #[serde(rename = "files.search")]
    FilesSearch { repo: String, #[serde(default)] #[ts(optional)] id: Option<FeatureId>, query: String, #[serde(default)] #[ts(optional)] limit: Option<u32> },
    #[serde(rename = "projects.list")]
    ProjectsList,
    #[serde(rename = "projects.create")]
    ProjectsCreate { name: String, repos: Vec<String> },
    #[serde(rename = "projects.rename")]
    ProjectsRename { project: String, name: String },
    #[serde(rename = "projects.add_repo")]
    ProjectsAddRepo { project: String, other: String },
    #[serde(rename = "projects.remove_repo")]
    ProjectsRemoveRepo { project: String, other: String },
    #[serde(rename = "projects.delete")]
    ProjectsDelete { project: String },
    /// Adds another repository of the project to a feature (`other` is its key).
    #[serde(rename = "linked.add")]
    LinkedAdd { repo: String, id: FeatureId, other: String },
    #[serde(rename = "linked.remove")]
    LinkedRemove { repo: String, id: FeatureId, other: String },
    #[serde(rename = "linked.status")]
    LinkedStatus { repo: String, id: FeatureId },
    #[serde(rename = "linked.diff")]
    LinkedDiff { repo: String, id: FeatureId, other: String, path: String },
    #[serde(rename = "linked.checks")]
    LinkedChecks { repo: String, id: FeatureId, other: String, #[serde(default)] #[ts(optional)] command: Option<String> },
    /// The feature's folder path, made if needed; opening it on an SSH host goes through this.
    #[serde(rename = "feature.folder")]
    FeatureFolder { repo: String, id: FeatureId },
    /// Apps on this Mac that open a folder on an SSH host.
    #[serde(rename = "remote.apps")]
    RemoteApps,
    #[serde(rename = "remote.list")]
    RemoteList,
    #[serde(rename = "remote.test")]
    RemoteTest { alias: String },
    #[serde(rename = "remote.add")]
    RemoteAdd { alias: String },
    #[serde(rename = "remote.remove")]
    RemoteRemove { alias: String },
    #[serde(rename = "remote.connect")]
    RemoteConnect { alias: String },
    #[serde(rename = "remote.disconnect")]
    RemoteDisconnect { alias: String },
    /// Repositories the host opened lately, keyed `ssh://`.
    #[serde(rename = "remote.recent")]
    RemoteRecent { alias: String },
    #[serde(rename = "crash.list")]
    CrashList,
    #[serde(rename = "crash.delete")]
    CrashDelete { id: String },
    /// Deletes every crash report kept on this Mac.
    #[serde(rename = "crash.clear")]
    CrashClear,
    /// Places a feature can run other than this Mac, and whether each can be used now.
    #[serde(rename = "cloud.providers")]
    CloudProviders { repo: String },
    #[serde(rename = "cloud.start")]
    CloudStart { repo: String, id: FeatureId, provider: String, idle_min: u32 },
    #[serde(rename = "cloud.stop")]
    CloudStop { repo: String, id: FeatureId },
    #[serde(rename = "cloud.resume")]
    CloudResume { repo: String, id: FeatureId },
    /// Brings the changes back, deletes the machine, and the feature runs on this Mac again.
    #[serde(rename = "cloud.back")]
    CloudBack { repo: String, id: FeatureId },
    #[serde(rename = "cloud.remove")]
    CloudRemove { repo: String, id: FeatureId },
    #[serde(rename = "cloud.install")]
    CloudInstall { repo: String, id: FeatureId, agent: String },
    /// Opens Terminal with a shell on the feature's cloud machine.
    #[serde(rename = "cloud.shell")]
    CloudShell { repo: String, id: FeatureId },
    /// Asked by the computer-use tool before each action: may the feature's agent drive `app`?
    #[serde(rename = "computer.gate")]
    ComputerGate { repo: String, id: FeatureId, app: String },
    #[serde(rename = "computer.record")]
    ComputerRecord {
        repo: String,
        id: FeatureId,
        run: String,
        app: String,
        action: String,
        name: String,
        ok: bool,
        detail: String,
        #[serde(default)]
        #[ts(optional)]
        shot: Option<String>,
        #[ts(type = "number")]
        ms: u64,
    },
    #[serde(rename = "computer.answer")]
    ComputerAnswer { repo: String, id: FeatureId, app: String, answer: tl_core::computer::ComputerAnswer },
    #[serde(rename = "computer.always")]
    ComputerAlways { repo: String },
    #[serde(rename = "computer.forget")]
    ComputerForget { repo: String, app: String },
    #[serde(rename = "companion.get")]
    CompanionGet,
    /// Changes only the fields given; the Mac also sends its command permission and mutes here so phones follow them.
    #[serde(rename = "companion.set")]
    CompanionSet {
        #[serde(default)] #[ts(optional)] enabled: Option<bool>,
        #[serde(default)] #[ts(optional)] allow_commands: Option<bool>,
        #[serde(default)] #[ts(optional)] notify: Option<bool>,
        #[serde(default)] #[ts(optional)] tunnel: Option<bool>,
        #[serde(default)] #[ts(optional)] muted: Option<Vec<String>>,
    },
    /// A fresh one-time code for `host` (one of the view's addresses), replacing the last one.
    #[serde(rename = "companion.pair")]
    CompanionPair { host: String },
    #[serde(rename = "companion.revoke")]
    CompanionRevoke { device: String },
    #[serde(rename = "companion.test_push")]
    CompanionTestPush { device: String },
    #[serde(rename = "pings.get")]
    PingsGet,
    #[serde(rename = "pings.save")]
    PingsSave { prefs: tl_core::ping::PingPrefs },
    /// Saves a Discord or Slack webhook address in the keychain; an empty one removes it. The address is never sent back.
    #[serde(rename = "pings.hook")]
    PingsHook { target: tl_core::ping::PingTarget, url: String },
    #[serde(rename = "pings.test")]
    PingsTest { target: tl_core::ping::PingTarget },
    /// Sends the daily brief now, to every place that is on.
    #[serde(rename = "pings.brief")]
    PingsBrief,
    #[serde(rename = "bots.get")]
    BotsGet,
    #[serde(rename = "bots.save")]
    BotsSave { settings: tl_core::BotSettings },
    /// Saves a bot's credentials in the keychain after checking them; empty fields remove them.
    #[serde(rename = "bots.connect")]
    BotsConnect { kind: tl_core::BotKind, fields: std::collections::BTreeMap<String, String> },
    /// Starts or turns down a request that waited for an OK.
    #[serde(rename = "bots.decide")]
    BotsDecide { id: String, start: bool },
    #[serde(rename = "automations.list")]
    AutomationsList { repo: String },
    /// Adds the automation, or replaces the one with its id. An empty id adds a new one.
    #[serde(rename = "automation.save")]
    AutomationSave { repo: String, automation: tl_core::Automation },
    #[serde(rename = "automation.delete")]
    AutomationDelete { repo: String, id: String },
    /// Runs it on this Mac or pauses it here; the committed list stays as it is.
    #[serde(rename = "automation.set_on")]
    AutomationSetOn { repo: String, id: String, on: bool },
    #[serde(rename = "automation.run")]
    AutomationRun { repo: String, id: String },
    /// Starts a worker feature for part of `parent`'s work; its agent starts right away.
    #[serde(rename = "worker.start")]
    WorkerStart {
        repo: String,
        parent: FeatureId,
        task: String,
        #[serde(default)]
        #[ts(optional)]
        title: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        agent: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        from: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        after: Option<Vec<FeatureId>>,
        /// A worker of the same lead to start from: its saved result, once it is done.
        #[serde(default)]
        #[ts(optional)]
        input_from: Option<FeatureId>,
        #[serde(default)]
        #[ts(optional)]
        read_only: Option<bool>,
    },
    #[serde(rename = "workers.get")]
    WorkersGet { repo: String, id: FeatureId },
    #[serde(rename = "worker.changes")]
    WorkerChanges { repo: String, parent: FeatureId, worker: FeatureId },
    #[serde(rename = "worker.apply")]
    WorkerApply { repo: String, parent: FeatureId, worker: FeatureId, snapshot: String },
    /// Waits up to `timeout_s` for the answer; replies with `answer: null` when none came.
    #[serde(rename = "worker.ask")]
    WorkerAsk { repo: String, id: FeatureId, question: String, #[serde(default)] #[ts(optional)] timeout_s: Option<u32> },
    #[serde(rename = "worker.reply")]
    WorkerReply { repo: String, id: FeatureId, answer: String },
    /// Posts in the lead's mailbox and wakes the recipient. No `from` means the person wrote it.
    #[serde(rename = "mail.send")]
    MailSend {
        repo: String,
        #[serde(default)]
        #[ts(optional)]
        from: Option<FeatureId>,
        to: FeatureId,
        kind: tl_core::mailbox::MailKind,
        text: String,
        #[serde(default)]
        #[ts(optional, type = "number")]
        reply_to: Option<i64>,
    },
    /// Asks the lead (or `to`) and waits up to `timeout_s` for its reply; `answer: null` when none came.
    #[serde(rename = "mail.ask")]
    MailAsk {
        repo: String,
        from: FeatureId,
        #[serde(default)]
        #[ts(optional)]
        to: Option<FeatureId>,
        text: String,
        #[serde(default)]
        #[ts(optional)]
        timeout_s: Option<u32>,
    },
    /// The feature's messages; `read` marks what it got as read.
    #[serde(rename = "mail.inbox")]
    MailInbox { repo: String, id: FeatureId, #[serde(default)] #[ts(optional)] read: Option<bool> },
    /// Stops the feature's task for the person's decision and waits up to `timeout_s` for it; `choice: null` when none came.
    #[serde(rename = "gate.open")]
    GateOpen {
        repo: String,
        id: FeatureId,
        question: String,
        #[serde(default)]
        options: Vec<String>,
        #[serde(default)]
        #[ts(optional)]
        timeout_s: Option<u32>,
    },
    #[serde(rename = "gate.resolve")]
    GateResolve { repo: String, id: FeatureId, choice: String, #[serde(default)] #[ts(optional)] note: Option<String> },
    #[serde(rename = "lead.note")]
    LeadNote { repo: String, id: FeatureId, text: String },
    /// Stops the feature's agent and its workers' agents.
    #[serde(rename = "workers.stop")]
    WorkersStop { repo: String, id: FeatureId },
    /// Runs the same task on 2–4 attempts at once, each a worker feature in its own folder. An empty task is the spec.
    #[serde(rename = "attempts.start")]
    AttemptsStart {
        repo: String,
        id: FeatureId,
        attempts: Vec<tl_core::attempts::AttemptAgent>,
        #[serde(default)]
        #[ts(optional)]
        task: Option<String>,
    },
    #[serde(rename = "attempts.get")]
    AttemptsGet { repo: String, id: FeatureId },
    /// One attempt's changes as a patch.
    #[serde(rename = "attempts.diff")]
    AttemptsDiff { repo: String, id: FeatureId, attempt: FeatureId },
    /// A read-only agent compares the settled attempts and recommends one.
    #[serde(rename = "attempts.compare")]
    AttemptsCompare { repo: String, id: FeatureId, #[serde(default)] #[ts(optional)] agent: Option<String> },
    /// Takes the winner's changes into the feature (none: drops every attempt), keeps the `keep` folders and removes the rest.
    #[serde(rename = "attempts.pick")]
    AttemptsPick {
        repo: String,
        id: FeatureId,
        #[serde(default)]
        #[ts(optional)]
        winner: Option<FeatureId>,
        #[serde(default)]
        #[ts(optional)]
        keep: Option<Vec<FeatureId>>,
    },
    /// The note another agent, or a fresh session, would start with.
    #[serde(rename = "handoff.draft")]
    HandoffDraft { repo: String, id: FeatureId, #[serde(default)] #[ts(optional)] agent: Option<String> },
    /// Hands the feature to `agent` (or a fresh session of the same one) with the note. `stop` stops a running agent first; otherwise the note waits for its turn to end.
    #[serde(rename = "handoff.send")]
    HandoffSend {
        repo: String,
        id: FeatureId,
        note: String,
        #[serde(default)]
        #[ts(optional)]
        agent: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        stop: Option<bool>,
        #[serde(default)]
        #[ts(optional)]
        model: Option<tl_core::ModelChoice>,
    },
    /// Opens a new terminal tab in the feature's folder; replies with its pane id.
    #[serde(rename = "term.new")]
    TermNew { repo: String, id: FeatureId, #[serde(default)] #[ts(optional)] agent: Option<String>, #[serde(default)] #[ts(optional)] title: Option<String> },
    /// A pane's output as plain text; with `after`, only what it wrote past that byte count.
    #[serde(rename = "term.read")]
    TermRead { repo: String, pane: String, #[serde(default)] #[ts(optional, type = "number")] after: Option<u64> },
    /// Splits a pane (the focused one without `pane`) and starts a shell or agent in the new half; replies with its pane id.
    #[serde(rename = "term.split")]
    TermSplit { repo: String, id: FeatureId, #[serde(default)] #[ts(optional)] pane: Option<String>, dir: tl_core::terminal::SplitDir, #[serde(default)] #[ts(optional)] agent: Option<String> },
    /// Closes one pane and stops what runs in it; replies with the layout left.
    #[serde(rename = "term.close")]
    TermClose { repo: String, id: FeatureId, pane: String },
    /// Names a pane; no title goes back to showing what runs in it.
    #[serde(rename = "term.rename")]
    TermRename { repo: String, id: FeatureId, pane: String, #[serde(default)] #[ts(optional)] title: Option<String> },
    /// Saved terminal commands and the scripts the folder declares, with variables filled in for the feature.
    #[serde(rename = "quick.list")]
    QuickList { repo: String, #[serde(default)] #[ts(optional)] id: Option<FeatureId> },
    #[serde(rename = "quick.save")]
    QuickSave { repo: String, command: String, #[serde(default)] #[ts(optional)] name: Option<String> },
    #[serde(rename = "quick.remove")]
    QuickRemove { repo: String, id: String },
    #[serde(rename = "cli.status")]
    CliStatus,
    #[serde(rename = "cli.install")]
    CliInstall,
    #[serde(rename = "cli.uninstall")]
    CliUninstall,
    /// Agents on this Mac that can use Threadline over MCP, and whether each is connected.
    #[serde(rename = "mcp.clients")]
    McpClients,
    /// Adds Threadline's MCP server to the agent's settings and installs the guide where it reads skills.
    #[serde(rename = "mcp.connect")]
    McpConnect { client: String },
    #[serde(rename = "mcp.disconnect")]
    McpDisconnect { client: String },
    /// Every agent's MCP servers and skills on this Mac, plus the repository's own when `repo` is given.
    #[serde(rename = "tools_hub.get")]
    ToolsHubGet { #[serde(default)] #[ts(optional)] repo: Option<String> },
    /// What adding (or removing) `server` would change in each agent's settings, without writing anything.
    #[serde(rename = "tools_hub.plan")]
    ToolsHubPlan { change: HubChangeInput },
    /// Writes the change into each agent's settings; secret values go to the Keychain. Undo puts the files back.
    #[serde(rename = "tools_hub.apply")]
    ToolsHubApply { change: HubChangeInput, #[serde(default)] #[ts(optional)] repo: Option<String> },
    #[serde(rename = "tools_hub.undo")]
    ToolsHubUndo { #[serde(default)] #[ts(optional)] repo: Option<String> },
    /// Copies a skill from a folder or a Git URL into a staging folder and lists what it holds; nothing in it runs.
    #[serde(rename = "tools_hub.skill_review")]
    ToolsHubSkillReview { source: String },
    #[serde(rename = "tools_hub.skill_install")]
    ToolsHubSkillInstall { review: String, agents: Vec<String>, #[serde(default)] #[ts(optional)] repo: Option<String> },
    /// Copies the chosen skills into `dest`, as a folder or one zip file.
    #[serde(rename = "tools_hub.skill_export")]
    ToolsHubSkillExport { paths: Vec<String>, dest: String, zip: bool },
    /// What agent CLIs in Threadline's terminals are doing, from their hooks.
    #[serde(rename = "term_agents.list")]
    TermAgentsList,
    /// Sent by an agent CLI's hook (through `threadline agent-hook`) from inside a Threadline terminal.
    #[serde(rename = "term_agents.report")]
    TermAgentReport {
        pane: String,
        agent: String,
        event: String,
        #[serde(default)]
        #[ts(optional)]
        prompt: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        message: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        kind: Option<String>,
    },
    /// Whether each agent CLI reports to Threadline from its hooks.
    #[serde(rename = "agent_hooks.status")]
    AgentHooksStatus,
    /// What installing would write into the agents' settings, to show before asking.
    #[serde(rename = "agent_hooks.plan")]
    AgentHooksPlan { #[serde(default)] #[ts(optional)] agents: Option<Vec<String>> },
    /// Adds Threadline's hooks to the agents' own hook settings, next to whatever is there. `consent` is the token of the plan the person agreed to.
    #[serde(rename = "agent_hooks.install")]
    AgentHooksInstall { #[serde(default)] #[ts(optional)] agents: Option<Vec<String>>, #[serde(default)] #[ts(optional)] consent: Option<String> },
    /// Tells Codex to trust Threadline's own hooks, through Codex's own trust record. Only after the person asks for it.
    #[serde(rename = "agent_hooks.trust")]
    AgentHooksTrust,
    /// Takes out only Threadline's hooks.
    #[serde(rename = "agent_hooks.uninstall")]
    AgentHooksUninstall { #[serde(default)] #[ts(optional)] agents: Option<Vec<String>> },
    /// What is collected for a repository from work done outside Threadline, and how much is stored.
    #[serde(rename = "capture.get")]
    CaptureGet { repo: String },
    /// Saves the choice. Turning it on starts reading history, pull requests and saved sessions; the agents' hooks go in only with `consent`,
    /// the token of the `agent_hooks.plan` the person agreed to, or when they agreed to the same hooks before.
    #[serde(rename = "capture.set")]
    CaptureSet { repo: String, settings: tl_core::capture::CaptureSettings, #[serde(default)] #[ts(optional)] consent: Option<String> },
    /// Reads history, pull requests and saved sessions again now.
    #[serde(rename = "capture.collect")]
    CaptureCollect { repo: String },
    /// Deletes what was collected for the repository; the choice stays.
    #[serde(rename = "capture.forget")]
    CaptureForget { repo: String },
    /// Outside sessions working or waiting right now, in every collected repository.
    #[serde(rename = "capture.live")]
    CaptureLive,
    /// Sent by an agent CLI's hook (through `threadline agent-hook`) from a session outside Threadline's terminals.
    #[serde(rename = "capture.report")]
    CaptureReport {
        repo: String,
        worktree: String,
        cwd: String,
        agent: String,
        session: String,
        event: String,
        #[serde(default)]
        #[ts(optional)]
        branch: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        prompt: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        message: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        kind: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        file: Option<String>,
        #[serde(default)]
        #[ts(optional, type = "number")]
        at_ms: Option<i64>,
    },
    /// Threads of work collected outside Threadline: sessions, commits and pull requests grouped by issue key, branch or pull request.
    #[serde(rename = "threads.list")]
    ThreadsList { repo: String },
    #[serde(rename = "threads.get")]
    ThreadsGet { repo: String, id: String },
    /// Threads for an issue key, a pull request number or address, or text in a title or branch.
    #[serde(rename = "threads.find")]
    ThreadsFind { repo: String, query: String },
    /// Makes a feature out of a collected thread; the thread keeps its history.
    #[serde(rename = "threads.adopt")]
    ThreadsAdopt { repo: String, id: String },
    /// Remote checks of your open pull requests in a repository; `refresh` asks the host now.
    #[serde(rename = "ci.list")]
    CiList { repo: String, #[serde(default)] #[ts(optional)] refresh: Option<bool> },
    /// One pull request (a number, `#12`, its address or its branch) with what failed and the relevant part of the failing jobs' logs.
    #[serde(rename = "ci.get")]
    CiGet { repo: String, pr: String },
    /// Sends the failing log to the session that can fix it: the feature's agent, an agent in a Threadline terminal, or back to copy.
    #[serde(rename = "ci.send")]
    CiSend { repo: String, pr: String },
    /// Saves whether checks are watched and whether ready pull requests are merged for the repository.
    #[serde(rename = "ci.set")]
    CiSet { repo: String, settings: tl_core::ci::CiSettings },
    /// A report of what was done, what is in progress and what is next, from the repository's features and collected threads.
    /// `from` and `to` (`2026-03-02`, local days, both included) pick a range of their own; `all` covers every repository in the sidebar.
    #[serde(rename = "report.get")]
    ReportGet {
        repo: String,
        #[serde(default)]
        #[ts(optional)]
        period: Option<tl_core::report::Period>,
        #[serde(default)]
        #[ts(optional)]
        all: Option<bool>,
        #[serde(default)]
        #[ts(optional)]
        from: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        to: Option<String>,
    },
    /// The repository's report template, schedule and the report last prepared on schedule.
    #[serde(rename = "report.settings")]
    ReportSettings { repo: String },
    #[serde(rename = "report.set")]
    ReportSet { repo: String, settings: tl_core::report::ReportSettings },
    /// Remembers where the report just copied ended, for "since the last report".
    #[serde(rename = "report.mark")]
    ReportMark { repo: String, #[ts(type = "number")] to_ms: i64 },
    /// Asks the repository's agent to reword a report; the answer is used only when every entry, number and link is still there.
    #[serde(rename = "report.polish")]
    ReportPolish { repo: String, markdown: String },
    /// The feature's agent browser as its pane shows it.
    #[serde(rename = "agent_browser.get")]
    AgentBrowserGet { repo: String, id: FeatureId },
    /// Runs one browser command; `you` when the person did it from the pane.
    #[serde(rename = "agent_browser.run")]
    AgentBrowserRun { repo: String, id: FeatureId, cmd: tl_core::agent_browser::BrowserCmd, #[serde(default)] #[ts(optional)] you: Option<bool> },
    /// The person's clicks and keys on the live picture; this takes over from the agent.
    #[serde(rename = "agent_browser.input")]
    AgentBrowserInput { repo: String, id: FeatureId, input: tl_core::agent_browser::BrowserInput },
    /// `you: true` takes over from agents, `false` hands the browser back.
    #[serde(rename = "agent_browser.control")]
    AgentBrowserControl { repo: String, id: FeatureId, you: bool },
    /// The newest picture of the active tab after `after`, or null when there's none newer.
    #[serde(rename = "agent_browser.frame")]
    AgentBrowserFrame { repo: String, id: FeatureId, #[ts(type = "number")] after: u64 },
    /// The element under a point of the browser's window, for a note; `deep` also looks for its source file. Reading only: it doesn't take over.
    #[serde(rename = "agent_browser.probe")]
    AgentBrowserProbe { repo: String, id: FeatureId, x: f64, y: f64, #[serde(default)] #[ts(optional)] deep: Option<bool> },
    /// Where the feature's open notes are in the browser's window now.
    #[serde(rename = "agent_browser.pins")]
    AgentBrowserPins { repo: String, id: FeatureId },
    /// The notes pinned to elements of the feature's running app.
    #[serde(rename = "app_notes.get")]
    AppNotesGet { repo: String, id: FeatureId },
    /// Pins a note; a note from the Browser pane gets its picture from the browser.
    #[serde(rename = "app_notes.add")]
    AppNotesAdd { repo: String, id: FeatureId, note: tl_core::app_notes::AppNoteDraft },
    #[serde(rename = "app_notes.resolve")]
    AppNotesResolve { repo: String, id: FeatureId, note: u32, resolved: bool },
    #[serde(rename = "app_notes.remove")]
    AppNotesRemove { repo: String, id: FeatureId, note: u32 },
    /// Sends the unsent notes, or the ones in `notes`, to the feature's agent as one message.
    #[serde(rename = "app_notes.send")]
    AppNotesSend { repo: String, id: FeatureId, #[serde(default)] #[ts(optional)] notes: Option<Vec<u32>> },
    /// A note's picture as a data URL, or null.
    #[serde(rename = "app_notes.shot")]
    AppNotesShot { repo: String, id: FeatureId, note: u32 },
    /// The person lets agent browsers in this repository start with the preview's cookies, or stops it. Agents can't.
    #[serde(rename = "agent_browser.preview_cookies")]
    AgentBrowserPreviewCookies { repo: String, id: FeatureId, on: bool },
    /// The feature's device (simulator, emulator or Android device) as its pane shows it. Only with `look` are the Mac's tools asked which devices there are.
    #[serde(rename = "device.get")]
    DeviceGet { repo: String, id: FeatureId, #[serde(default)] #[ts(optional)] look: Option<bool> },
    /// Runs one device command; `you` when the person did it from the pane.
    #[serde(rename = "device.run")]
    DeviceRun { repo: String, id: FeatureId, cmd: tl_core::device::DeviceCmd, #[serde(default)] #[ts(optional)] you: Option<bool> },
    /// A tap, a swipe or typing from the person on the live picture.
    #[serde(rename = "device.input")]
    DeviceInput { repo: String, id: FeatureId, input: tl_core::device::DeviceInput },
    /// `you: true` takes over from agents, `false` hands the device back.
    #[serde(rename = "device.control")]
    DeviceControl { repo: String, id: FeatureId, you: bool },
    /// The newest picture of the device's screen after `after`, or none when nothing changed.
    #[serde(rename = "device.frame")]
    DeviceFrame { repo: String, id: FeatureId, #[ts(type = "number")] after: u64 },
    /// Every agent CLI: the native drivers, the presets and the person's own, with where each was found.
    #[serde(rename = "agents.clis")]
    AgentsClis,
    /// Adds an agent for the generic driver, or replaces `editing` (a preset or one added before).
    #[serde(rename = "agents.save")]
    AgentsSave { spec: tl_core::agent_cli::AgentSpec, #[serde(default)] #[ts(optional)] editing: Option<String> },
    /// Removes an agent the person added; a preset they changed goes back to how it shipped.
    #[serde(rename = "agents.remove")]
    AgentsRemove { agent: String },
    /// Runs an agent entry once on a scratch folder, before it is saved.
    #[serde(rename = "agents.try")]
    AgentsTry {
        spec: tl_core::agent_cli::AgentSpec,
        /// The open repository, whose run ledger lists the trial.
        #[serde(default)]
        #[ts(optional)]
        repo: Option<String>,
    },
    /// Installed against newest versions. Kept for an hour unless `refresh`.
    #[serde(rename = "agents.updates")]
    AgentsUpdates { #[serde(default)] #[ts(optional)] refresh: Option<bool> },
    #[serde(rename = "agents.update")]
    AgentsUpdate { agent: String },
    #[serde(rename = "plugins.list")]
    PluginsList,
    /// Adds the plugin in `folder` (it holds threadline-plugin.json). It starts switched off.
    #[serde(rename = "plugins.add")]
    PluginsAdd { folder: String },
    /// Adds the example plugin that ships with the app.
    #[serde(rename = "plugins.add_example")]
    PluginsAddExample,
    #[serde(rename = "plugins.enable")]
    PluginsEnable { id: String, enabled: bool },
    #[serde(rename = "plugins.remove")]
    PluginsRemove { id: String },
    /// Runs one of a plugin's commands, from the command palette or a panel button.
    #[serde(rename = "plugins.run")]
    PluginsRun { id: String, command: String, #[serde(default)] #[ts(optional)] repo: Option<String>, #[serde(default)] #[ts(optional)] feature: Option<FeatureId> },
    /// A plugin's first message on its connection; the token scopes the connection to its permissions.
    #[serde(rename = "plugin.hello")]
    PluginHello { token: String },
    /// A plugin sets what its sidebar panel shows.
    #[serde(rename = "plugin.panel")]
    PluginPanel { nodes: Vec<tl_core::plugin::UiNode> },
    /// What Threadline runs now. `full` is the Resources screen: sampled every 2 s while it asks, with feature folder sizes.
    #[serde(rename = "resources.get")]
    ResourcesGet { #[serde(default)] #[ts(optional)] full: Option<bool> },
    #[serde(rename = "resources.stop")]
    ResourcesStop { repo: String, id: String },
    #[serde(rename = "resources.wake")]
    ResourcesWake { repo: String, id: String },
    /// Puts every preview and agent terminal idle for a minute or more to sleep now.
    #[serde(rename = "resources.sleep_idle")]
    ResourcesSleepIdle,
    /// Threadline's own programs and what it runs, with their memory and a text report (Settings → This Mac → Memory).
    #[serde(rename = "memory.get")]
    MemoryGet,
    /// Listening TCP ports of what features run, with the ports two features want. Every repository unless `repo`; one feature with `id`.
    #[serde(rename = "ports.get")]
    PortsGet { #[serde(default)] #[ts(optional)] repo: Option<String>, #[serde(default)] #[ts(optional)] id: Option<FeatureId> },
    /// Stops what listens on a port from `ports.get`: the preview or command that owns it, else the process.
    #[serde(rename = "ports.stop")]
    PortsStop { repo: String, #[serde(default)] #[ts(optional)] id: Option<FeatureId>, pid: u32, port: u16 },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentTrial {
    pub ok: bool,
    /// What the run reported, one line per event.
    pub lines: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentUpdateRun {
    pub ok: bool,
    pub output: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PluginHello {
    pub id: String,
    pub permissions: Vec<tl_core::plugin::PluginPermission>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AskAnswer {
    pub answer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MailAsked {
    pub mail: tl_core::mailbox::Mail,
    pub answer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GateOpened {
    pub gate: tl_core::mailbox::GateView,
    pub choice: Option<String>,
}

/// A terminal's output so far as plain text.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TermText {
    pub text: String,
    pub running: bool,
    pub exit_code: Option<i32>,
    /// Bytes the pane has written since it started; pass it back as `after` to read only what comes next.
    #[serde(default)]
    #[ts(type = "number")]
    pub end: u64,
}

/// The `threadline` command: where the app keeps it and whether a terminal can find it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CliStatus {
    /// The command that comes with the app; none when it's missing.
    pub bundled: Option<String>,
    /// The link that puts it on the PATH, once installed.
    pub installed: Option<String>,
    /// Where Install puts the link.
    pub target: String,
    /// `target`'s folder is on the PATH of a new terminal.
    pub on_path: bool,
}

/// One agent that can drive Threadline through `threadline mcp`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentLink {
    pub id: String,
    pub name: String,
    /// Installed on this Mac.
    pub found: bool,
    /// Its settings have a `threadline` server.
    pub connected: bool,
    /// That server runs this copy of Threadline.
    pub current: bool,
    /// The settings file Connect changes.
    pub config: String,
    /// Where the guide goes as a skill, for agents that read skills.
    pub guide: Option<String>,
    pub guide_installed: bool,
    /// The settings file couldn't be read; Threadline leaves it alone.
    pub error: Option<String>,
}

/// An agent whose MCP servers and skills Threadline can read and change.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubAgent {
    pub id: String,
    pub name: String,
    pub found: bool,
    /// The settings file that holds its MCP servers.
    pub config: String,
    /// Where its own skills live, for agents that read skills.
    pub skills: Option<String>,
    /// Can use servers reached over HTTP.
    pub http: bool,
    /// The settings file couldn't be read; Threadline leaves it alone.
    pub error: Option<String>,
}

/// One MCP server, by name, and which agents have it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubServer {
    pub name: String,
    /// `user` (every repository) or `project` (this repository's `.mcp.json`).
    pub scope: String,
    /// `stdio` or `http`.
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    /// Names of its environment variables; values are never shown.
    pub env: Vec<String>,
    /// Variables kept in the Keychain and handed over at start.
    pub secrets: Vec<String>,
    /// Agent ids whose settings have it.
    pub agents: Vec<String>,
    /// Agents have it with different commands or addresses.
    pub differs: bool,
    /// Threadline's own server, managed in Settings → AI agents.
    pub ours: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubSkill {
    pub name: String,
    pub description: String,
    pub agent: String,
    /// `user` or `project`.
    pub scope: String,
    pub path: String,
    pub files: u32,
    /// Files that look runnable; Threadline never runs them.
    pub scripts: u32,
}

/// The last change Threadline made, which Undo puts back.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubUndo {
    pub label: String,
    #[ts(type = "number")]
    pub at_ms: i64,
    pub files: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ToolsHub {
    pub agents: Vec<HubAgent>,
    pub servers: Vec<HubServer>,
    pub skills: Vec<HubSkill>,
    pub undo: Option<HubUndo>,
    /// Secret values can be kept in the Keychain (this copy has its command-line tool).
    pub keychain: bool,
    /// A folder to suggest for exports.
    pub downloads: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubEnvInput {
    pub key: String,
    pub value: String,
    pub secret: bool,
}

/// A server to add to (or remove from) some agents. Copying one an agent already has names it with `copy_from`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubChangeInput {
    pub name: String,
    pub agents: Vec<String>,
    #[serde(default)]
    pub remove: bool,
    #[serde(default)]
    #[ts(optional)]
    pub copy_from: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    #[ts(optional)]
    pub url: Option<String>,
    #[serde(default)]
    pub env: Vec<HubEnvInput>,
}

/// One settings file a change touches.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubFileChange {
    pub agent: String,
    pub path: String,
    /// A unified diff of the lines that change, with a little context.
    pub diff: String,
    pub added: u32,
    pub removed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubPlan {
    pub files: Vec<HubFileChange>,
    /// Agents left out, and why.
    pub skipped: Vec<String>,
    /// Variables that will go to the Keychain instead of the file.
    pub secrets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubSkillFile {
    pub path: String,
    #[ts(type = "number")]
    pub bytes: u64,
    pub script: bool,
}

/// A skill copied into a staging folder, for the person to look over before it is installed.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubSkillReview {
    pub id: String,
    pub source: String,
    pub name: String,
    pub description: String,
    pub files: Vec<HubSkillFile>,
    /// Agents that already have a skill by this name.
    pub exists_for: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HubExport {
    pub path: String,
    pub skills: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentLinks {
    /// The command agents run; none when this copy has no command-line tool.
    pub command: Option<String>,
    pub clients: Vec<AgentLink>,
}

/// One agent CLI's hook settings as far as Threadline's hooks go.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentHook {
    pub agent: String,
    pub name: String,
    /// The agent's settings folder exists on this Mac.
    pub found: bool,
    pub installed: bool,
    /// The hooks also report from sessions outside Threadline's terminals, for repositories that are collected.
    #[serde(default)]
    pub anywhere: bool,
    /// The settings file the hooks live in.
    pub config: String,
    /// The hooks are in, but the agent won't run them until it is told to trust them (Codex).
    #[serde(default)]
    pub untrusted: bool,
    /// The hooks are in and work, but a hook Threadline added since isn't.
    #[serde(default)]
    pub outdated: bool,
    #[ts(optional)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentHooks {
    /// False when this copy of Threadline has no command-line tool for the hooks to call.
    pub ready: bool,
    pub agents: Vec<AgentHook>,
}

/// The session-start pointer for one repository.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ContextHook {
    pub on: bool,
    /// False when this copy of Threadline has no command-line tool for the hook to call.
    pub ready: bool,
    pub agents: Vec<AgentHook>,
}

/// A hook Threadline would add to an agent's settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HookAdded {
    pub event: String,
    pub command: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum HookDiffKind {
    Same,
    Add,
    Del,
    /// Unchanged lines left out between two stretches.
    Gap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HookDiffLine {
    pub kind: HookDiffKind,
    pub text: String,
}

/// One agent settings file Threadline would change, and exactly how.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HookPlanFile {
    pub agent: String,
    pub name: String,
    pub path: String,
    /// The file doesn't exist yet.
    pub creates: bool,
    pub hooks: Vec<HookAdded>,
    pub diff: Vec<HookDiffLine>,
}

/// What turning something on would write into the agents' own settings, shown before anything is written.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HookPlan {
    /// Hand this back as `consent` to write exactly what was shown.
    pub token: String,
    /// False when nothing changes, or the person agreed to these same hooks in these files before.
    pub needs_consent: bool,
    pub files: Vec<HookPlanFile>,
}

pub type Keybindings = std::collections::BTreeMap<String, Option<String>>;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DaemonInfo {
    pub version: String,
    pub exe: String,
    #[ts(type = "number")]
    pub started_ms: i64,
    #[ts(type = "number")]
    pub running: usize,
}

/// A sign-in running in an in-app terminal pane.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccountPane {
    pub pane: String,
    pub command: String,
    pub attached: tl_core::terminal::TermAttached,
}

/// A sign-in started in Terminal. `command` is what runs there, for running it by hand when Terminal didn't open.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccountSignIn {
    pub agent: String,
    pub account: String,
    pub command: String,
    pub opened: bool,
    pub error: Option<String>,
}

/// What a try of an SSH host found, before it's added.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HostTest {
    pub ok: bool,
    pub platform: Option<String>,
    pub agents: Vec<tl_core::remote::HostAgent>,
    pub latency_ms: Option<u32>,
    pub error: Option<String>,
    /// This build can run its service there.
    pub supported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SampleCreated {
    pub repo: RepoInfo,
    pub feature: FeatureId,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RepoInfo {
    pub path: String,
    pub name: String,
    pub branch: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum RepoState {
    Ready,
    /// The folder was moved or deleted.
    Missing,
    /// The folder is there but no longer a git repository.
    NotRepo,
    NoCommits,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RepoHealth {
    pub state: RepoState,
    /// The checked-out branch, or the short commit of a detached checkout.
    pub head: Option<String>,
    /// More than one commit: someone's real project rather than a fresh one.
    pub history: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonEvent {
    Thread { repo: String, event: Event },
    /// Live output of a terminal pane, base64; `at` is the pane's byte count before it.
    TermData { pane: String, #[ts(type = "number")] at: u64, data: String },
    /// A bot received something, posted something or its settings changed.
    Bots,
    TermExit { pane: String, code: Option<i32>, #[serde(default)] asleep: bool },
    /// An SSH host's connection changed: state, latency, agents.
    Host { host: tl_core::remote::HostView },
    /// A plugin was added, switched, failed, or changed its panel.
    Plugins,
    /// Sent only to the plugin's own connection: run this command.
    PluginCommand { command: String, repo: Option<String>, feature: Option<FeatureId> },
    /// A repository's automations changed; `notice` when a run finished, failed or needs you.
    Automations { repo: String, notice: Option<tl_core::AutomationNotice> },
    /// An agent CLI in a terminal changed what it's doing; `status` is none once it has left.
    TermAgent { pane: String, status: Option<tl_core::term_agent::TermAgentStatus> },
    /// A feature's agent browser changed: a page, a tab, its log or who's in control.
    AgentBrowser { repo: String, id: String },
    /// A feature's device changed: attached, its log or who's in control.
    Device { repo: String, id: String },
    /// A feature's terminal panes changed outside the window: an agent or the command line opened, split, named or closed one.
    TermLayout { repo: String, id: String },
    /// What is collected for a repository from outside Threadline changed: a session, its state, or the threads.
    Capture { repo: String },
    /// The checks of a repository's open pull requests changed; `notice` when one failed, became ready to merge or was merged.
    Ci { repo: String, notice: Option<tl_core::ci::CiNotice> },
    /// A report was prepared on schedule for a repository; it waits in the app and was sent nowhere.
    Report { repo: String, #[ts(type = "number")] from_ms: i64, #[ts(type = "number")] to_ms: i64 },
}

/// Where a phone request may go.
#[derive(Debug, PartialEq, Eq)]
pub enum PhoneScope<'a> {
    Anywhere,
    /// A repository already open on the Mac.
    Repo(&'a str),
}

impl Request {
    /// What a paired phone may ask: reading and answering features, nothing that reaches files, terminals, accounts or settings.
    pub fn for_phone(&self) -> Option<PhoneScope<'_>> {
        use Request::*;
        match self {
            DaemonInfo | RepoRecent | AgentsDetect | AgentsUsage { .. } => Some(PhoneScope::Anywhere),
            FeaturesList { repo }
            | FeatureGet { repo, .. }
            | FeatureThread { repo, .. }
            | FeatureCreate { repo, repos: None, .. }
            | SpecAnswer { repo, .. }
            | SpecApprove { repo, .. }
            | MessageSend { repo, .. }
            | MessageSendQueued { repo, .. }
            | RunStop { repo, .. }
            | ToolsAllow { repo, .. }
            | RunsList { repo, .. }
            | WorkFinished { repo }
            | WorkReviewPack { repo, .. }
            | QaScreens { repo, .. }
            | MapRuns { repo, .. }
            | MapVisual { repo, .. }
            | MapRunFile { repo, .. } => Some(PhoneScope::Repo(repo)),
            _ => None,
        }
    }

    /// The method name on the wire, e.g. `features.list`.
    pub fn method(&self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v.get("method").and_then(serde_json::Value::as_str).map(str::to_string)).unwrap_or_default()
    }

    /// Typing and resizing must reach a terminal in the order they were sent.
    pub fn ordered(&self) -> bool {
        matches!(self, Request::TermWrite { .. } | Request::TermResize { .. } | Request::AccountsPaneWrite { .. } | Request::AccountsPaneResize { .. } | Request::AgentBrowserInput { .. } | Request::DeviceInput { .. })
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ServerMessage {
    Reply { id: u64, ok: bool, result: serde_json::Value },
    Event { event: DaemonEvent },
}

pub fn split_request(line: &str) -> Result<(u64, Request), String> {
    let mut value: serde_json::Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let id = value.get("id").and_then(serde_json::Value::as_u64).ok_or("missing id")?;
    if let Some(obj) = value.as_object_mut() {
        obj.remove("id");
    }
    let request = serde_json::from_value(value).map_err(|e| format!("bad request: {e}"))?;
    Ok((id, request))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_reach_features_but_not_files_or_terminals() {
        let req = |line: &str| split_request(line).expect("request").1;
        assert_eq!(req(r#"{"id":1,"method":"features.list","params":{"repo":"/r"}}"#).for_phone(), Some(PhoneScope::Repo("/r")));
        assert_eq!(req(r#"{"id":1,"method":"repo.recent"}"#).for_phone(), Some(PhoneScope::Anywhere));
        for line in [
            r#"{"id":1,"method":"term.write","params":{"repo":"/r","pane":"p","data":"ls"}}"#,
            r#"{"id":1,"method":"repo.open","params":{"path":"/"}}"#,
            r#"{"id":1,"method":"files.read","params":{"repo":"/r","id":"FEAT-1","path":"a"}}"#,
            r#"{"id":1,"method":"companion.pair","params":{"host":"h"}}"#,
        ] {
            assert_eq!(req(line).for_phone(), None, "{line}");
        }
    }

    #[test]
    fn parses_requests_with_and_without_params() {
        let (id, req) = split_request(r#"{"id":7,"method":"repo.recent"}"#).expect("parses");
        assert_eq!(id, 7);
        assert!(matches!(req, Request::RepoRecent));
        let (_, req) =
            split_request(r#"{"id":8,"method":"message.send","params":{"repo":"/r","id":"FEAT-2","text":"hi","agent":null,"allow_commands":true}}"#)
                .expect("parses");
        assert!(matches!(req, Request::MessageSend { .. }));
        assert!(split_request(r#"{"method":"repo.recent"}"#).is_err());
    }
}
