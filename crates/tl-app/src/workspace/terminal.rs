use crate::{App, AppError, AppResult};
use base64::Engine;
use tl_core::terminal::{plain_text, PaneKind, PaneNode, TermAttached, TermLayout, TermPane, TermTab};
use tl_core::{t, FeatureId};

impl App {
    pub fn term_layout(&self, id: &FeatureId) -> AppResult<TermLayout> {
        self.load(id)?;
        Ok(self.inner.ports.store.term_layout(id)?.unwrap_or_default())
    }

    /// Saves the tabs the person arranged; panes left out of them are closed.
    pub fn save_term_layout(&self, id: &FeatureId, mut layout: TermLayout) -> AppResult<TermLayout> {
        let saved = self.term_layout(id)?;
        layout.carry_started(&saved);
        self.inner.ports.store.set_term_layout(id, &layout)?;
        for pane in saved.removed_in(&layout) {
            self.inner.ports.terminals.close(&pane);
        }
        Ok(layout)
    }

    /// Opens a saved pane: starts its program when it isn't running yet, and hands back the output it has so far.
    pub fn attach_pane(&self, id: &FeatureId, pane: &str, cols: u16, rows: u16, restart: bool) -> AppResult<TermAttached> {
        let mut layout = self.term_layout(id)?;
        let spec = layout.pane(pane).cloned().ok_or_else(|| AppError::Rejected(t!("This terminal has closed.", "이 터미널은 닫혔어요.")))?;
        let terminals = &self.inner.ports.terminals;
        self.touch(id);
        let was_asleep = self.wake_mark(&format!("pane:{pane}"));
        if restart && !was_asleep {
            terminals.close(pane);
        }
        let generic = match &spec.kind {
            PaneKind::Agent { agent, session, started } => self.inner.ports.agents.find(agent).and_then(|d| d.terminal_command(session.as_deref().filter(|_| *started))),
            PaneKind::Shell => None,
        };
        let command = match (&spec.kind, generic.or_else(|| spec.kind.command())) {
            (PaneKind::Agent { agent, .. }, Some(command)) => {
                let feature = self.load(id)?;
                let account = feature
                    .last_run
                    .as_ref()
                    .filter(|r| r.agent == *agent)
                    .and_then(|r| r.account.clone())
                    .or_else(|| feature.accounts.iter().find(|p| p.agent == *agent).map(|p| p.account.clone()))
                    .unwrap_or_else(|| self.inner.ports.usage.default_account(agent));
                Some(self.with_account(agent, &account, command))
            }
            (_, command) => command,
        };
        let started = terminals.open(pane, &self.feature_dir(id)?, command.as_deref(), cols, rows)?;
        if started {
            if matches!(spec.kind, PaneKind::Agent { started: false, .. }) {
                layout.mark_started(pane);
                self.inner.ports.store.set_term_layout(id, &layout)?;
            }
        } else {
            let _ = terminals.resize(pane, cols, rows);
            if command.is_some() {
                terminals.redraw(pane);
            }
        }
        let mut snap = terminals.snapshot(pane).ok_or_else(|| AppError::Rejected(t!("This terminal has closed.", "이 터미널은 닫혔어요.")))?;
        self.inner.ports.redactor.mask_bytes(&mut snap.data);
        let restored = Some(self.inner.ports.redactor.mask(&plain_text(&snap.before))).filter(|t| !t.is_empty());
        Ok(TermAttached { data: base64::engine::general_purpose::STANDARD.encode(&snap.data), end: snap.end, running: snap.running, exit_code: snap.exit_code, restored })
    }

    /// Adds a tab with one pane to the feature's terminals and starts it in the background service, with no window needed.
    pub fn new_pane(&self, id: &FeatureId, agent: Option<String>) -> AppResult<String> {
        let mut layout = self.term_layout(id)?;
        let pane = format!("cli-{}-{}-{}", id.as_str().to_lowercase(), self.inner.ports.clock.now_ms(), layout.tabs.len() + 1);
        let kind = match agent {
            Some(agent) => PaneKind::Agent { agent, session: None, started: false },
            None => PaneKind::Shell,
        };
        layout.tabs.push(TermTab { id: format!("tab-{pane}"), root: PaneNode::Pane { pane: TermPane { id: pane.clone(), kind } }, focus: pane.clone() });
        layout.active = Some(format!("tab-{pane}"));
        self.inner.ports.store.set_term_layout(id, &layout)?;
        self.attach_pane(id, &pane, 120, 32, false)?;
        Ok(pane)
    }

    /// A pane's output as plain text, with whether its program still runs.
    pub fn read_pane(&self, pane: &str) -> AppResult<(String, bool, Option<i32>)> {
        let snap = self.inner.ports.terminals.snapshot(pane).ok_or_else(|| AppError::Rejected(t!("This terminal isn’t open. Open it in the app first.", "이 터미널은 열려 있지 않아요. 먼저 앱에서 열어 주세요.")))?;
        Ok((plain_text(&snap.data), snap.running, snap.exit_code))
    }

    pub fn write_pane(&self, pane: &str, data: &str) -> AppResult<()> {
        Ok(self.inner.ports.terminals.write(pane, data.as_bytes())?)
    }

    pub fn resize_pane(&self, pane: &str, cols: u16, rows: u16) -> AppResult<()> {
        Ok(self.inner.ports.terminals.resize(pane, cols, rows)?)
    }
}
