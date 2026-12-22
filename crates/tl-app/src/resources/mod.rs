//! What this repository runs (agent runs, terminals, previews, commands, journeys) and putting idle parts to sleep.
mod listening;
pub use listening::{ports_view, stop_port};

use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use tl_core::resources::{should_sleep, AsleepPart, ResourceKind, Sleeper};
use tl_core::terminal::{PaneKind, TermPane};
use tl_core::{t, FeatureId};

/// A process tree Threadline started, and what it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct Owner {
    pub id: String,
    pub feature: Option<FeatureId>,
    pub title: Option<String>,
    pub kind: ResourceKind,
    pub label: String,
    pub pid: u32,
    pub idle_ms: Option<u64>,
}

pub type Asleep = AsleepPart;

/// Feature screens seen lately and the parts that are asleep, by id.
#[derive(Default)]
pub(crate) struct Sleep {
    seen: HashMap<FeatureId, i64>,
    asleep: HashMap<String, Asleep>,
}

impl Sleep {
    /// What was asleep when the background service last stopped.
    pub(crate) fn load(store: &dyn tl_core::ports::EventStore) -> Self {
        let asleep = store.asleep().unwrap_or_default().into_iter().map(|a| (a.id.clone(), a)).collect();
        Self { seen: HashMap::new(), asleep }
    }
}

enum Part {
    Run(FeatureId),
    Process { key: String, kind: ResourceKind, feature: Option<FeatureId> },
    Pane { pane: String, feature: FeatureId, spec: TermPane },
}

fn agent_name(agent: &str) -> String {
    if agent == "codex" { "Codex".into() } else { "Claude Code".into() }
}

impl App {
    fn sleep_state(&self) -> std::sync::MutexGuard<'_, Sleep> {
        self.inner.sleep.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The person has the feature open; its preview counts as in use.
    pub(crate) fn touch(&self, id: &FeatureId) {
        let now = self.inner.ports.clock.now_ms();
        self.sleep_state().seen.insert(id.clone(), now);
    }

    pub(crate) fn wake_mark(&self, id: &str) -> bool {
        let removed = self.sleep_state().asleep.remove(id).is_some();
        if removed {
            self.save_asleep();
        }
        removed
    }

    fn save_asleep(&self) {
        let parts: Vec<Asleep> = self.sleep_state().asleep.values().cloned().collect();
        if let Err(e) = self.inner.ports.store.set_asleep(&parts) {
            eprintln!("threadline-daemon: could not keep what is hibernated: {e}");
        }
    }

    pub(crate) fn is_asleep(&self, id: &str) -> bool {
        self.sleep_state().asleep.contains_key(id)
    }

    pub(crate) fn preview_part(&self, id: &FeatureId) -> String {
        format!("proc:{}", self.process_key(id, tl_core::workspace::ProcessKind::Preview))
    }

    fn process_part(&self, key: &str) -> Option<(ResourceKind, Option<FeatureId>)> {
        let rest = key.strip_prefix(&format!("{}#", self.repo().display()))?;
        if let Some(map) = rest.strip_prefix("map#") {
            return Some((ResourceKind::Journey, map.rsplit('#').next().and_then(FeatureId::parse)));
        }
        let (feature, kind) = rest.split_once('#')?;
        let kind = match kind {
            "Preview" => ResourceKind::Preview,
            _ => ResourceKind::Command,
        };
        Some((kind, FeatureId::parse(feature)))
    }

    /// Every pane in this repository's saved terminal layouts, with its feature.
    pub(crate) fn panes(&self) -> HashMap<String, (FeatureId, TermPane)> {
        let store = &self.inner.ports.store;
        let mut out = HashMap::new();
        for id in store.feature_ids().unwrap_or_default() {
            if let Ok(Some(layout)) = store.term_layout(&id) {
                for pane in layout.panes() {
                    out.insert(pane.id.clone(), (id.clone(), pane.clone()));
                }
            }
        }
        out
    }

    fn part(&self, id: &str) -> AppResult<Part> {
        let missing = || AppError::Rejected(t!("That has already stopped.", "이미 멈췄어요."));
        if let Some(f) = id.strip_prefix("run:") {
            return FeatureId::parse(f).map(Part::Run).ok_or_else(missing);
        }
        if let Some(key) = id.strip_prefix("proc:") {
            let (kind, feature) = self.process_part(key).ok_or_else(missing)?;
            return Ok(Part::Process { key: key.to_string(), kind, feature });
        }
        if let Some(pane) = id.strip_prefix("pane:") {
            let (feature, spec) = self.panes().remove(pane).ok_or_else(missing)?;
            return Ok(Part::Pane { pane: pane.to_string(), feature, spec });
        }
        Err(missing())
    }

    fn title_of(&self, id: &FeatureId, titles: &mut HashMap<FeatureId, Option<String>>) -> Option<String> {
        titles.entry(id.clone()).or_insert_with(|| self.load(id).ok().map(|f| f.title)).clone()
    }

    /// The processes this repository started that are running now.
    pub fn resource_owners(&self) -> Vec<Owner> {
        let now = self.inner.ports.clock.now_ms();
        let mut titles = HashMap::new();
        let mut out = Vec::new();
        let runs: Vec<(FeatureId, Option<u32>)> = self.inner.runs.lock().map(|r| r.iter().map(|(f, h)| (f.clone(), h.pid())).collect()).unwrap_or_default();
        let drafts: Vec<(FeatureId, Option<u32>)> =
            self.inner.doc_drafts.lock().map(|d| d.iter().map(|(f, h)| (f.clone(), h.as_ref().and_then(|h| h.pid()))).collect()).unwrap_or_default();
        for (feature, pid) in runs.into_iter().chain(drafts) {
            let Some(pid) = pid else { continue };
            let label = self.load(&feature).ok().and_then(|f| f.last_run).map(|r| agent_name(&r.agent)).unwrap_or_else(|| agent_name(""));
            out.push(Owner { id: format!("run:{feature}"), title: self.title_of(&feature, &mut titles), feature: Some(feature), kind: ResourceKind::Agent, label, pid, idle_ms: None });
        }
        let seen = self.sleep_state().seen.clone();
        for (key, pid) in self.inner.ports.processes.running() {
            let Some((kind, feature)) = self.process_part(&key) else { continue };
            let label = self.inner.ports.processes.view(&key).map(|v| v.command).unwrap_or_default();
            let idle_ms = (kind == ResourceKind::Preview).then(|| feature.as_ref().and_then(|f| seen.get(f)).map_or(u64::MAX, |at| (now - at).max(0) as u64));
            let title = feature.as_ref().and_then(|f| self.title_of(f, &mut titles));
            out.push(Owner { id: format!("proc:{key}"), feature, title, kind, label, pid, idle_ms });
        }
        let activity = self.inner.ports.terminals.activity();
        if !activity.is_empty() {
            let panes = self.panes();
            for a in activity {
                let (Some((feature, spec)), Some(pid)) = (panes.get(&a.pane), a.pid) else { continue };
                let (kind, label) = match &spec.kind {
                    PaneKind::Agent { agent, .. } => (ResourceKind::AgentPane, agent_name(agent)),
                    PaneKind::Shell => (ResourceKind::Terminal, String::new()),
                };
                out.push(Owner { id: format!("pane:{}", a.pane), title: self.title_of(feature, &mut titles), feature: Some(feature.clone()), kind, label, pid, idle_ms: Some(a.idle_ms) });
            }
        }
        out
    }

    pub fn asleep_parts(&self) -> Vec<Asleep> {
        let mut list: Vec<Asleep> = self.sleep_state().asleep.values().cloned().collect();
        list.sort_by_key(|a| std::cmp::Reverse(a.since_ms));
        list
    }

    fn working(&self, id: &FeatureId) -> bool {
        self.inner.runs.lock().is_ok_and(|r| r.contains_key(id))
    }

    fn put_to_sleep(&self, owner: &Owner, feature: &FeatureId, session: Option<String>) {
        match owner.kind {
            ResourceKind::Preview => {
                if let Some(key) = owner.id.strip_prefix("proc:") {
                    self.inner.ports.processes.stop(key);
                }
            }
            ResourceKind::AgentPane => {
                if let Some(pane) = owner.id.strip_prefix("pane:") {
                    self.inner.ports.terminals.sleep(pane);
                }
            }
            _ => return,
        }
        let since_ms = self.inner.ports.clock.now_ms();
        self.sleep_state().asleep.insert(owner.id.clone(), Asleep { id: owner.id.clone(), feature: feature.clone(), kind: owner.kind, label: owner.label.clone(), since_ms, session });
        self.save_asleep();
    }

    /// The session an agent terminal resumes, from its saved layout.
    fn pane_session(&self, id: &str) -> Option<String> {
        let pane = id.strip_prefix("pane:")?;
        match self.panes().remove(pane)?.1.kind {
            PaneKind::Agent { session, .. } => session,
            PaneKind::Shell => None,
        }
    }

    /// Puts preview servers and agent terminals idle for `after_ms` to sleep; never while the feature's agent works.
    pub fn sleep_idle(&self, after_ms: u64) -> usize {
        let mut n = 0;
        for owner in self.resource_owners() {
            let sleeper = match owner.kind {
                ResourceKind::Preview => Sleeper::Preview,
                ResourceKind::AgentPane => Sleeper::AgentPane { resumable: true },
                _ => continue,
            };
            let (Some(feature), Some(idle)) = (owner.feature.as_ref(), owner.idle_ms) else { continue };
            if should_sleep(sleeper, idle, after_ms, self.working(feature)) {
                let session = self.pane_session(&owner.id);
                self.put_to_sleep(&owner, feature, session);
                n += 1;
            }
        }
        n
    }

    /// Stops one part: an agent run, a command, or a terminal. Agent terminals go to sleep so they can pick up again.
    pub fn stop_resource(&self, id: &str) -> AppResult<()> {
        match self.part(id)? {
            Part::Run(feature) => self.stop_run(&feature),
            Part::Process { key, .. } => {
                self.inner.ports.processes.stop(&key);
                Ok(())
            }
            Part::Pane { pane, feature, spec } => {
                match &spec.kind {
                    PaneKind::Agent { agent, session, .. } => {
                        let owner = Owner { id: id.to_string(), feature: Some(feature.clone()), title: None, kind: ResourceKind::AgentPane, label: agent_name(agent), pid: 0, idle_ms: None };
                        self.put_to_sleep(&owner, &feature, session.clone());
                    }
                    PaneKind::Shell => self.inner.ports.terminals.close(&pane),
                }
                Ok(())
            }
        }
    }

    /// Starts a part that was put to sleep: the preview runs again, an agent terminal resumes its session.
    pub fn wake(&self, id: &str) -> AppResult<()> {
        let part = match self.part(id) {
            Ok(p) => p,
            Err(e) => {
                self.wake_mark(id);
                return Err(e);
            }
        };
        match part {
            Part::Process { kind: ResourceKind::Preview, feature: Some(feature), .. } => {
                self.start_preview(&feature)?;
            }
            Part::Pane { pane, feature, .. } => {
                self.attach_pane(&feature, &pane, 120, 32, false)?;
            }
            _ => return Err(AppError::Rejected(t!("Only previews and agent terminals sleep.", "미리보기와 에이전트 터미널만 잠들어요."))),
        }
        self.wake_mark(id);
        Ok(())
    }
}
