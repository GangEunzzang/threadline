pub mod changes;
pub mod cloud;
pub mod computer;
pub mod design;
pub mod design_system;
pub mod docs;
pub mod files;
pub mod features;
pub mod library;
pub mod qa;
pub mod release;
pub mod housekeeping;
pub mod issues;
pub mod map;
pub mod review;
pub mod workspace;
pub mod session;
pub mod setup;
pub mod ship;
pub mod spec;
pub mod usage;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tl_core::ports::{
    AgentDriver, Captures, Checks, Clock, ConfigFile, DesignFiles, DocFiles, DesignSystems, EventStore, PortError, Project, PullRequests, RunHandle, SpecFiles, Vcs, Processes, IssueTrackers, FeatureMaps, MapRuns,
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
    pub specs: Arc<dyn SpecFiles>,
    pub vcs: Arc<dyn Vcs>,
    pub clock: Arc<dyn Clock>,
    pub agents: Vec<Arc<dyn AgentDriver>>,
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
    pub deployer: Arc<dyn tl_core::ports::Deployer>,
    pub releases: Arc<dyn tl_core::ports::ReleaseStore>,
    pub terminals: Arc<dyn tl_core::ports::Terminals>,
    /// Plan limits per agent account, shared by every repository.
    pub usage: Arc<usage::UsageBook>,
    /// Places a feature can run other than this Mac.
    pub providers: Vec<Arc<dyn tl_core::ports::WorkspaceProvider>>,
    pub computer: Arc<dyn tl_core::ports::ComputerPrefs>,
    /// Variables every agent run gets, e.g. the folder with Threadline's tools on PATH.
    pub agent_env: Vec<(String, String)>,
}

struct Inner {
    repo: PathBuf,
    ports: Ports,
    publish: Publish,
    runs: Mutex<HashMap<FeatureId, Box<dyn RunHandle>>>,
    /// Doc drafts in progress; the handle arrives once the agent has started.
    doc_drafts: Mutex<HashMap<FeatureId, Option<Box<dyn RunHandle>>>>,
    queue: Mutex<map::Queue>,
    /// Held while map runs are finished and saved, so each finish is recorded once.
    settling: Mutex<()>,
    jobs: release::Jobs,
    /// Held while deciding whether a message joins the current run or waits for the next one.
    turns: Mutex<()>,
    /// Runs the person stopped; what they queued stays queued instead of going out.
    stopped: Mutex<std::collections::HashSet<FeatureId>>,
    /// Runs stopped so the queue can go out now; what is queued goes out as soon as they end.
    steering: Mutex<std::collections::HashSet<FeatureId>>,
    /// When each remote branch was last fetched, by name.
    fetched: Mutex<HashMap<String, i64>>,
    pr_polls: Mutex<HashMap<FeatureId, ship::Poll>>,
    /// Tool rules allowed once, used by the feature's next run.
    allowed_once: Mutex<HashMap<FeatureId, Vec<String>>>,
    /// The snapshot each feature's cloud machine last got.
    cloud_synced: Mutex<HashMap<FeatureId, String>>,
    /// Features with a cloud job (create, stop, bring back) under way.
    cloud_busy: Mutex<std::collections::HashSet<FeatureId>>,
    cloud_watching: std::sync::atomic::AtomicBool,
    /// Computer-use evidence runs by id, with their folders.
    computer_runs: Mutex<HashMap<String, (tl_core::evidence::MapRun, String)>>,
}

#[derive(Clone)]
pub struct App {
    inner: Arc<Inner>,
}

impl App {
    pub fn new(repo: &Path, ports: Ports, publish: Publish) -> AppResult<Self> {
        ports.vcs.ignore_locally(repo, ".threadline/")?;
        Ok(Self {
            inner: Arc::new(Inner {
                repo: repo.to_path_buf(),
                ports,
                publish,
                runs: Mutex::new(HashMap::new()),
                queue: Mutex::new(map::Queue::default()),
                settling: Mutex::new(()),
                jobs: release::Jobs::default(),
                turns: Mutex::new(()),
                stopped: Mutex::new(Default::default()),
                steering: Mutex::new(Default::default()),
                allowed_once: Mutex::new(HashMap::new()),
                doc_drafts: Mutex::new(HashMap::new()),
                fetched: Mutex::new(HashMap::new()),
                pr_polls: Mutex::new(HashMap::new()),
                cloud_synced: Mutex::new(HashMap::new()),
                cloud_busy: Mutex::new(Default::default()),
                cloud_watching: std::sync::atomic::AtomicBool::new(false),
                computer_runs: Mutex::new(HashMap::new()),
            }),
        })
    }

    pub fn running_runs(&self) -> usize {
        self.inner.runs.lock().map(|r| r.len()).unwrap_or(0) + self.inner.jobs.running() + self.inner.doc_drafts.lock().map(|r| r.len()).unwrap_or(0)
    }

    pub fn repo(&self) -> &Path {
        &self.inner.repo
    }

    fn record(&self, feature: &FeatureId, kind: EventKind) -> AppResult<Event> {
        let event = self.inner.ports.store.append(feature, kind, self.inner.ports.clock.now_ms())?;
        (self.inner.publish)(&event);
        self.react(&event);
        Ok(event)
    }

    /// Where one area's event starts work in another.
    fn react(&self, event: &Event) {
        if matches!(event.kind, EventKind::Shipped { .. }) {
            self.draft_docs_after_ship(&event.feature_id);
        }
    }

    fn load(&self, feature: &FeatureId) -> AppResult<FeatureView> {
        let events = self.inner.ports.store.events(feature)?;
        FeatureView::project(feature, &events).ok_or_else(|| AppError::NotFound(feature.clone()))
    }
}
