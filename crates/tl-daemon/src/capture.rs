use crate::repos::{Repos, SystemClock};
use std::path::Path;
use tl_core::capture::{CaptureAgent, CaptureCall, CaptureSettings, CaptureView, LiveSession};
use tl_core::ports::Clock;
use tl_core::term_agent::HookCall;

/// One hook call as `threadline agent-hook` sends it from outside Threadline's terminals.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Report {
    pub repo: String,
    pub worktree: String,
    pub cwd: String,
    pub agent: String,
    pub session: String,
    pub event: String,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub at_ms: Option<i64>,
}

impl Repos {
    fn collects(&self, repo: &str) -> bool {
        self.capture.collected().iter().any(|r| r == Path::new(repo))
    }

    /// Takes a hook call in. Calls for repositories that aren't collected are dropped without opening anything.
    pub fn capture_report(&self, r: Report) -> Result<(), String> {
        if !self.collects(&r.repo) {
            return Ok(());
        }
        let call = CaptureCall {
            agent: r.agent,
            session: r.session,
            cwd: r.cwd,
            worktree: r.worktree,
            branch: r.branch.filter(|b| !b.is_empty()),
            hook: HookCall { event: r.event, prompt: r.prompt, message: r.message, kind: r.kind },
            file: r.file,
            at_ms: r.at_ms.unwrap_or_else(|| SystemClock.now_ms()),
        };
        self.get(&r.repo)?.capture_report(&call).map_err(|e| e.to_string())
    }

    /// Hook calls made while this service wasn't running, oldest first.
    pub fn capture_catch_up(&self) {
        for line in self.capture.take_spool() {
            if let Ok(report) = serde_json::from_str::<Report>(&line) {
                let _ = self.capture_report(report);
            }
        }
    }

    pub fn capture_live(&self) -> Vec<LiveSession> {
        self.capture_catch_up();
        let mut all: Vec<LiveSession> = self.capture.collected().iter().filter(|r| r.join(".git").exists()).filter_map(|r| self.get(&r.to_string_lossy()).ok()).flat_map(|app| app.live_sessions()).collect();
        all.sort_by_key(|s| (s.state != tl_core::term_agent::TermAgentState::Waiting, std::cmp::Reverse(s.at_ms)));
        all
    }

    pub fn capture_view(&self, repo: &str) -> Result<CaptureView, String> {
        let hooks = crate::agent_hooks::status();
        let agents = hooks.agents.into_iter().map(|a| CaptureAgent { agent: a.agent, name: a.name, found: a.found, ready: a.anywhere && !a.untrusted, untrusted: a.anywhere && a.untrusted }).collect();
        Ok(self.get(repo)?.capture_view(agents))
    }

    /// Turning collecting on puts the agents' hooks in, in the form that reports from outside Threadline's terminals, when the person
    /// agreed to them: now (`consent`) or before. Without that it collects commits, pull requests and saved sessions only.
    pub fn capture_set(&self, repo: &str, settings: CaptureSettings, consent: Option<&str>) -> Result<CaptureView, String> {
        let app = self.get(repo)?;
        let turning_on = settings.on && !app.capture_settings().on;
        let hooks = turning_on && crate::cli::bundled().is_some() && (consent.is_some() || !crate::agent_hooks::asks(&self.data_dir, None)?);
        if hooks && settings.clone().cleaned().is_ok() {
            crate::agent_hooks::install(&self.data_dir, None, consent)?;
        }
        app.set_capture(settings).map_err(|e| e.to_string())?;
        self.capture_view(repo)
    }
}
