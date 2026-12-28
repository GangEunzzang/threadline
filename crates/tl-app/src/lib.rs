pub mod api_links;
pub mod blockers;
pub mod bots;
pub mod capture;
pub mod automations;
pub mod changes;
pub mod cloud;
pub mod computer;
pub mod design;
pub mod design_system;
pub mod docs;
pub mod domains;
pub mod files;
pub mod features;
pub mod library;
pub mod qa;
pub mod record;
pub mod release;
pub mod report;
pub mod resources;
pub mod housekeeping;
pub mod issues;
pub mod links;
pub mod notion;
pub mod confluence;
pub mod map;
pub mod projects;
pub mod orchestration;
pub mod review;
pub mod workspace;
pub mod session;
pub mod setup;
pub mod ship;
pub mod spec;
pub mod tidy;
pub mod rules;
pub mod decisions;
pub mod usage;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tl_core::ports::{
    Captures, Checks, Clock, ConfigFile, DesignFiles, DocFiles, DesignSystems, EventStore, PortError, Project, PullRequests, RunHandle, SpecFiles, Vcs, Processes, IssueTrackers, FeatureMaps, MapRuns,
};
use tl_core::{Event, EventKind, FeatureId, FeatureView};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{}", not_found(.0))]
    NotFound(FeatureId),
    #[error("{0}")]
    Rejected(String),
    #[error(transparent)]
    Port(#[from] PortError),
}

fn not_found(id: &FeatureId) -> String {
    tl_core::t!("{id} was not found", "{id} 기능을 찾지 못했어요")
}

pub type AppResult<T> = Result<T, AppError>;

pub type Publish = Arc<dyn Fn(&Event) + Send + Sync>;

pub struct Ports {
    pub store: Arc<dyn EventStore>,
    /// Where the repository's `threadline/` record is kept.
    pub records: Arc<dyn tl_core::ports::Records>,
    /// Work collected from outside Threadline.
    pub capture: Arc<dyn tl_core::ports::CaptureStore>,
    pub specs: Arc<dyn SpecFiles>,
    pub vcs: Arc<dyn Vcs>,
    pub clock: Arc<dyn Clock>,
    pub agents: tl_core::ports::AgentList,
    pub checks: Arc<dyn Checks>,
    pub prs: Arc<dyn PullRequests>,
    pub project: Arc<dyn Project>,
    pub config: Arc<dyn ConfigFile>,
    pub designs: Arc<dyn DesignFiles>,
    pub captures: Arc<dyn Captures>,
    pub systems: Arc<dyn DesignSystems>,
    pub processes: Arc<dyn Processes>,
    pub issues: Arc<dyn IssueTrackers>,
    pub maps: Arc<dyn FeatureMaps>,
    pub runs: Arc<dyn MapRuns>,
    pub docs: Arc<dyn DocFiles>,
    pub files: Arc<dyn tl_core::ports::WorkFiles>,
    /// Passages of the docs and code, for questions asked of them.
    pub passages: Arc<dyn tl_core::ports::PassageIndex>,
    pub deployer: Arc<dyn tl_core::ports::Deployer>,
    pub releases: Arc<dyn tl_core::ports::ReleaseStore>,
    pub terminals: Arc<dyn tl_core::ports::Terminals>,
    pub browser: Arc<dyn tl_core::ports::Browser>,
    pub vault: Arc<dyn tl_core::ports::Vault>,
    /// Secret values seen so far, shared by every repository.
    pub redactor: Arc<tl_core::Redactor>,
    /// Plan limits per agent account, shared by every repository.
    pub usage: Arc<usage::UsageBook>,
    /// Places a feature can run other than this Mac.
    pub providers: tl_core::ports::Providers,
    pub computer: Arc<dyn tl_core::ports::ComputerPrefs>,
    pub probes: Arc<dyn tl_core::ports::MachineProbes>,
    /// Variables every agent run gets, e.g. the folder with Threadline's tools on PATH.
    pub agent_env: Vec<(String, String)>,
}

struct Inner {
    repo: PathBuf,
    ports: Ports,
    publish: Publish,
    runs: Mutex<HashMap<FeatureId, Box<dyn RunHandle>>>,
    /// Design runs whose option files are being followed as the agent writes them.
    builds: Mutex<HashMap<FeatureId, Arc<design::DesignBuild>>>,
    /// Doc drafts in progress; the handle arrives once the agent has started.
    doc_drafts: Mutex<HashMap<FeatureId, Option<Box<dyn RunHandle>>>>,
    /// The docs index, kept until HEAD, a doc, the map or the features change.
    docs_cache: Mutex<Option<docs::DocsCache>>,
    /// Counts every time the docs were told to be read again, so an index built from an older listing is never kept.
    docs_gen: std::sync::atomic::AtomicU64,
    /// An agent is sorting docs no rule could place.
    docs_sorting: Mutex<bool>,
    /// Questions asked of the docs and code, newest last.
    doc_asks: Mutex<docs::AskBook>,
    /// The reference pages as last read from the code, and whether a read is going.
    reference: Mutex<docs::RefState>,
    /// Held while deciding whether to start starter docs, so two requests at once start one round.
    docs_starting: Mutex<()>,
    /// The last reading of a backend's code and what is derived from it.
    domains: Mutex<domains::DomainsCache>,
    calls: Mutex<api_links::CallsCache>,
    /// An agent is looking for clean-ups of the map and docs index.
    tidying: Mutex<bool>,
    /// The rule files as last read, and the summaries being written.
    rules: Mutex<rules::RulesState>,
    enforce: Mutex<rules::EnforceState>,
    /// Decision records written here, until the file index catches up.
    decisions_written: Mutex<Vec<String>>,
    /// Whether the repository's agent was found, by agent, and when that was checked.
    agent_found: Mutex<Option<(std::time::Instant, String, bool)>>,
    queue: Mutex<map::Queue>,
    photos: Mutex<map::Photos>,
    /// Held while map runs are finished and saved, so each finish is recorded once.
    settling: Mutex<()>,
    /// Held while the map follows the code, so two updates don't overwrite each other.
    living: Mutex<()>,
    /// When the checkout was last fetched before a map run, and whether the remote answered.
    checkout_fetch: Mutex<Option<(i64, bool)>>,
    /// The map run this service started under each process key; a run another service started is never finished with this one's output.
    map_runs: Mutex<HashMap<String, String>>,
    jobs: release::Jobs,
    /// Held while deciding whether a message joins the current run or waits for the next one.
    turns: Mutex<()>,
    /// Runs the person stopped; what they queued stays queued instead of going out.
    stopped: Mutex<std::collections::HashSet<FeatureId>>,
    /// Runs stopped so the queue can go out now; what is queued goes out as soon as they end.
    steering: Mutex<std::collections::HashSet<FeatureId>>,
    /// Handoffs waiting for the running agent to stop or finish its turn.
    handoffs: Mutex<HashMap<FeatureId, session::PendingHandoff>>,
    /// When each remote branch was last fetched, by name.
    fetched: Mutex<HashMap<String, i64>>,
    pr_polls: Mutex<HashMap<FeatureId, ship::Poll>>,
    /// The host's last answer per open pull request, for features shown next to another one.
    pr_seen: Mutex<HashMap<FeatureId, tl_core::PrStatus>>,
    /// Remote checks of your open pull requests, whoever opened them and wherever.
    ci: Mutex<ship::CiBook>,
    ci_listener: Mutex<Option<ship::CiListener>>,
    ci_polling: std::sync::atomic::AtomicBool,
    report_listener: Mutex<Option<report::ReportListener>>,
    /// Reply drafts in progress by feature and thread; the handle arrives once the agent has started.
    reply_drafts: Mutex<HashMap<(FeatureId, String), PendingRun>>,
    /// Tool rules allowed once, used by the feature's next run.
    allowed_once: Mutex<HashMap<FeatureId, Vec<String>>>,
    /// The snapshot each feature's cloud machine last got.
    cloud_synced: Mutex<HashMap<FeatureId, String>>,
    /// Features with a cloud job (create, stop, bring back) under way.
    cloud_busy: Mutex<std::collections::HashSet<FeatureId>>,
    cloud_watching: std::sync::atomic::AtomicBool,
    /// Computer-use evidence runs by id, with their folders.
    computer_runs: Mutex<HashMap<String, (tl_core::evidence::MapRun, String)>>,
    /// Fixes started from a blocker card, by blocker id.
    fixes: Mutex<HashMap<String, blockers::Started>>,
    /// Held while this Mac's automation state is read and saved.
    automations: Mutex<()>,
    automation_listener: Mutex<Option<automations::AutomationListener>>,
    capture_listener: Mutex<Option<capture::CaptureListener>>,
    /// History, pull requests or saved sessions are being read for the collected threads.
    collecting: std::sync::atomic::AtomicBool,
    /// When pushes and pull requests were last looked for.
    events_polled_ms: Mutex<i64>,
    /// Runs started before this were cut off by a restart.
    opened_ms: i64,
    cli: Mutex<Option<orchestration::CliSetup>>,
    /// Agents waiting on `threadline ask` for an answer.
    asks: Mutex<HashMap<FeatureId, orchestration::PendingAsk>>,
    ask_tokens: std::sync::atomic::AtomicU64,
    /// Held while waiting workers are started; `reschedule` asks the holder to look again.
    scheduling: Mutex<()>,
    reschedule: std::sync::atomic::AtomicBool,
    parallel: std::sync::atomic::AtomicUsize,
    sleep: Mutex<resources::Sleep>,
}

/// A run whose handle arrives once the agent has started.
type PendingRun = Option<Box<dyn RunHandle>>;

#[derive(Clone)]
pub struct App {
    inner: Arc<Inner>,
}

impl App {
    pub fn new(repo: &Path, ports: Ports, publish: Publish) -> AppResult<Self> {
        ports.vcs.ignore_locally(repo, ".threadline/")?;
        let opened_ms = ports.clock.now_ms();
        let ports_store = ports.store.clone();
        Ok(Self {
            inner: Arc::new(Inner {
                repo: repo.to_path_buf(),
                ports,
                publish,
                runs: Mutex::new(HashMap::new()),
                queue: Mutex::new(map::Queue::default()),
                photos: Mutex::new(map::Photos::default()),
                settling: Mutex::new(()),
                living: Mutex::new(()),
                checkout_fetch: Mutex::new(None),
                map_runs: Mutex::new(HashMap::new()),
                jobs: release::Jobs::default(),
                turns: Mutex::new(()),
                stopped: Mutex::new(Default::default()),
                steering: Mutex::new(Default::default()),
                handoffs: Mutex::new(HashMap::new()),
                allowed_once: Mutex::new(HashMap::new()),
                builds: Mutex::new(HashMap::new()),
                doc_drafts: Mutex::new(HashMap::new()),
                docs_cache: Mutex::new(None),
                docs_gen: std::sync::atomic::AtomicU64::new(0),
                docs_sorting: Mutex::new(false),
                doc_asks: Mutex::new(Default::default()),
                reference: Mutex::new(Default::default()),
                docs_starting: Mutex::new(()),
                domains: Mutex::new(Default::default()),
                calls: Mutex::new(Default::default()),
                tidying: Mutex::new(false),
                rules: Mutex::new(Default::default()),
                enforce: Mutex::new(Default::default()),
                decisions_written: Mutex::new(Vec::new()),
                agent_found: Mutex::new(None),
                fetched: Mutex::new(HashMap::new()),
                pr_polls: Mutex::new(HashMap::new()),
                cloud_synced: Mutex::new(HashMap::new()),
                cloud_busy: Mutex::new(Default::default()),
                cloud_watching: std::sync::atomic::AtomicBool::new(false),
                computer_runs: Mutex::new(HashMap::new()),
                fixes: Mutex::new(HashMap::new()),
                automations: Mutex::new(()),
                automation_listener: Mutex::new(None),
                capture_listener: Mutex::new(None),
                collecting: std::sync::atomic::AtomicBool::new(false),
                events_polled_ms: Mutex::new(i64::MIN / 2),
                opened_ms,
                cli: Mutex::new(None),
                asks: Mutex::new(HashMap::new()),
                ask_tokens: std::sync::atomic::AtomicU64::new(1),
                scheduling: Mutex::new(()),
                reschedule: std::sync::atomic::AtomicBool::new(false),
                parallel: std::sync::atomic::AtomicUsize::new(tl_core::machine::PARALLEL_AGENTS_DEFAULT as usize),
                pr_seen: Mutex::new(HashMap::new()),
                ci: Mutex::new(ship::CiBook::default()),
                ci_listener: Mutex::new(None),
                ci_polling: std::sync::atomic::AtomicBool::new(false),
                report_listener: Mutex::new(None),
                reply_drafts: Mutex::new(HashMap::new()),
                sleep: Mutex::new(resources::Sleep::load(ports_store.as_ref())),
            }),
        })
    }

    pub fn running_runs(&self) -> usize {
        self.inner.runs.lock().map(|r| r.len()).unwrap_or(0) + self.inner.jobs.running() + self.inner.doc_drafts.lock().map(|r| r.len()).unwrap_or(0) + self.inner.reply_drafts.lock().map(|r| r.len()).unwrap_or(0)
    }

    pub fn repo(&self) -> &Path {
        &self.inner.repo
    }

    fn record(&self, feature: &FeatureId, kind: EventKind) -> AppResult<Event> {
        let kind = self.inner.ports.redactor.mask_value(kind);
        let event = self.inner.ports.store.append(feature, kind, self.inner.ports.clock.now_ms())?;
        (self.inner.publish)(&event);
        self.react(&event);
        Ok(event)
    }

    /// Writes a spec built from the newest one. When anything was written to the feature in between, the body is built again
    /// from what is there now, so two writers never drop each other's lines.
    fn rewrite_spec(&self, id: &FeatureId, body: impl Fn(&FeatureView) -> AppResult<String>) -> AppResult<FeatureView> {
        loop {
            let events = self.inner.ports.store.events(id)?;
            let feature = FeatureView::project(id, &events).ok_or_else(|| AppError::NotFound(id.clone()))?;
            let last = events.last().map(|e| e.seq).unwrap_or(0);
            let kind = self.inner.ports.redactor.mask_value(EventKind::SpecEdited { body: body(&feature)? });
            if let Some(event) = self.inner.ports.store.append_after(id, kind, self.inner.ports.clock.now_ms(), last)? {
                (self.inner.publish)(&event);
                self.react(&event);
                return self.load(id);
            }
        }
    }

    /// Where one area's event starts work in another.
    fn react(&self, event: &Event) {
        if matches!(event.kind, EventKind::Shipped { .. }) {
            self.draft_docs_after_ship(&event.feature_id);
        }
        self.react_for_automation(event);
        if matches!(event.kind, EventKind::PrMerged { .. } | EventKind::Shipped { method: tl_core::ShipMethod::Merge, .. }) {
            self.restack_children(&event.feature_id);
        }
        match &event.kind {
            EventKind::PrMerged { .. } => self.follow_feature(&event.feature_id),
            EventKind::ScreenRunFinished { run, screen, passed, .. } => self.repair_checked(&event.feature_id, screen, run, *passed),
            _ => {}
        }
    }

    fn load(&self, feature: &FeatureId) -> AppResult<FeatureView> {
        let events = self.inner.ports.store.events(feature)?;
        FeatureView::project(feature, &events).ok_or_else(|| AppError::NotFound(feature.clone()))
    }
}
