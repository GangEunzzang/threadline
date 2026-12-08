use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use tl_core::ports::{
    AgentDriver, AgentEvent, AgentSink, Clock, Detection, PortResult, RunHandle, RunRequest, SpecFiles, Vcs,
};
use tl_core::{FeatureId, FileChange};

#[derive(Default)]
pub struct FixedClock(AtomicI64);

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.0.fetch_add(1000, Ordering::SeqCst)
    }
}

#[derive(Default)]
pub struct MemorySpecs(pub Mutex<Vec<(FeatureId, String, bool)>>);

impl SpecFiles for MemorySpecs {
    fn write(&self, feature: &FeatureId, _title: &str, body: &str, approved: bool) -> PortResult<()> {
        if let Ok(mut v) = self.0.lock() {
            v.push((feature.clone(), body.into(), approved));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeVcs {
    pub worktrees: Mutex<Vec<String>>,
}

impl Vcs for FakeVcs {
    fn head(&self, _repo: &Path) -> PortResult<String> {
        Ok("c0ffee".into())
    }
    fn create_worktree(&self, _repo: &Path, _path: &Path, branch: &str, _base: &str) -> PortResult<()> {
        if let Ok(mut w) = self.worktrees.lock() {
            w.push(branch.into());
        }
        Ok(())
    }
    fn changed_files(&self, _worktree: &Path, _base: &str) -> PortResult<Vec<FileChange>> {
        Ok(vec![FileChange { path: "src/lib.rs".into(), added: 4, removed: 1 }])
    }
    fn ignore_locally(&self, _repo: &Path, _pattern: &str) -> PortResult<()> {
        Ok(())
    }
    fn file_diff(&self, _worktree: &Path, _base: &str, path: &str) -> PortResult<String> {
        Ok(format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+new"))
    }
}

pub type Prompts = Arc<Mutex<Vec<(String, Option<String>)>>>;

pub struct ScriptedAgent {
    pub script: Vec<AgentEvent>,
    pub prompts: Prompts,
}

struct NoopHandle;
impl RunHandle for NoopHandle {
    fn cancel(&self) {}
}

impl AgentDriver for ScriptedAgent {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Scripted"
    }
    fn detect(&self) -> Detection {
        Detection { agent: "claude_code".into(), label: "Scripted".into(), installed: true, version: Some("test".into()) }
    }
    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        if let Ok(mut p) = self.prompts.lock() {
            p.push((req.prompt, req.resume_session));
        }
        for e in &self.script {
            sink(e.clone());
        }
        Ok(Box::new(NoopHandle))
    }
}
