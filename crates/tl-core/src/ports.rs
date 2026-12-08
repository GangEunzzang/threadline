use crate::event::{Event, EventKind, FileChange};
use crate::ids::FeatureId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PortError(pub String);

impl PortError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

pub type PortResult<T> = Result<T, PortError>;

pub trait EventStore: Send + Sync {
    fn append(&self, feature: &FeatureId, kind: EventKind, at_ms: i64) -> PortResult<Event>;
    fn events(&self, feature: &FeatureId) -> PortResult<Vec<Event>>;
    fn feature_ids(&self) -> PortResult<Vec<FeatureId>>;
}

pub trait SpecFiles: Send + Sync {
    fn write(&self, feature: &FeatureId, title: &str, body: &str, approved: bool) -> PortResult<()>;
}

pub trait Vcs: Send + Sync {
    fn head(&self, repo: &Path) -> PortResult<String>;
    fn create_worktree(&self, repo: &Path, path: &Path, branch: &str, base: &str) -> PortResult<()>;
    fn changed_files(&self, worktree: &Path, base: &str) -> PortResult<Vec<FileChange>>;
    fn ignore_locally(&self, repo: &Path, pattern: &str) -> PortResult<()>;
    fn file_diff(&self, worktree: &Path, base: &str, path: &str) -> PortResult<String>;
}

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Detection {
    pub agent: String,
    pub label: String,
    pub installed: bool,
    pub version: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RunRequest {
    pub cwd: PathBuf,
    pub prompt: String,
    pub resume_session: Option<String>,
    pub allow_commands: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AgentEvent {
    Session(String),
    Text(String),
    Tool { name: String, target: String },
    Finished { ok: bool, summary: Option<String>, duration_ms: u64, cost_usd: Option<f64> },
}

pub type AgentSink = Arc<dyn Fn(AgentEvent) + Send + Sync>;

pub trait RunHandle: Send + Sync {
    fn cancel(&self);
}

pub trait AgentDriver: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn detect(&self) -> Detection;
    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>>;
}
