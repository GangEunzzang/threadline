use crate::{App, AppError, AppResult};
use base64::Engine;
use tl_core::quick::{QuickCommand, QuickVars, QuickView};
use tl_core::terminal::{plain_text, PaneKind, SplitDir, TermAttached, TermLayout, TermPane, TermTab};
use tl_core::{t, FeatureId};

/// Terminals one feature may have open at once, so a script or an agent can't fill the Mac with shells.
const MAX_PANES: usize = 24;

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

    fn fresh_pane(&self, id: &FeatureId, layout: &TermLayout, agent: Option<String>) -> AppResult<TermPane> {
        if layout.panes().len() >= MAX_PANES {
            return Err(AppError::Rejected(t!("This feature already has {MAX_PANES} terminals. Close one first.", "이 기능에는 터미널이 이미 {MAX_PANES}개 있어요. 하나를 먼저 닫아 주세요.")));
        }
        let pane = format!("cli-{}-{}-{}", id.as_str().to_lowercase(), self.inner.ports.clock.now_ms(), layout.panes().len() + 1);
        let kind = match agent {
            Some(agent) => PaneKind::Agent { agent, session: None, started: false },
            None => PaneKind::Shell,
        };
        Ok(TermPane::new(pane, kind))
    }

    /// Adds a tab with one pane to the feature's terminals and starts it in the background service, with no window needed.
    pub fn new_pane(&self, id: &FeatureId, agent: Option<String>, title: Option<&str>) -> AppResult<String> {
        let mut layout = self.term_layout(id)?;
        let pane = self.fresh_pane(id, &layout, agent)?;
        let name = pane.id.clone();
        let tab = TermTab::single(pane);
        layout.active = Some(tab.id.clone());
        layout.tabs.push(tab);
        layout.rename(&name, title);
        self.inner.ports.store.set_term_layout(id, &layout)?;
        self.attach_pane(id, &name, 120, 32, false)?;
        Ok(name)
    }

    /// Splits `target` (the focused pane without one) and starts a shell or agent in the new half.
    pub fn split_pane(&self, id: &FeatureId, target: Option<&str>, dir: SplitDir, agent: Option<String>) -> AppResult<String> {
        let mut layout = self.term_layout(id)?;
        let target = match target {
            Some(t) => t.to_string(),
            None => match layout.focused() {
                Some(p) => p.id.clone(),
                None => return self.new_pane(id, agent, None),
            },
        };
        let pane = self.fresh_pane(id, &layout, agent)?;
        let name = pane.id.clone();
        if !layout.split(&target, dir, pane) {
            return Err(AppError::Rejected(t!("There's no terminal {target} in this feature.", "이 기능에는 {target} 터미널이 없어요.")));
        }
        self.inner.ports.store.set_term_layout(id, &layout)?;
        self.attach_pane(id, &name, 100, 32, false)?;
        Ok(name)
    }

    /// Closes one pane and stops what runs in it.
    pub fn close_pane(&self, id: &FeatureId, pane: &str) -> AppResult<TermLayout> {
        let mut layout = self.term_layout(id)?;
        if !layout.remove(pane) {
            return Err(AppError::Rejected(t!("There's no terminal {pane} in this feature.", "이 기능에는 {pane} 터미널이 없어요.")));
        }
        self.inner.ports.store.set_term_layout(id, &layout)?;
        self.inner.ports.terminals.close(pane);
        Ok(layout)
    }

    pub fn rename_pane(&self, id: &FeatureId, pane: &str, title: Option<&str>) -> AppResult<TermLayout> {
        let mut layout = self.term_layout(id)?;
        if !layout.rename(pane, title) {
            return Err(AppError::Rejected(t!("There's no terminal {pane} in this feature.", "이 기능에는 {pane} 터미널이 없어요.")));
        }
        self.inner.ports.store.set_term_layout(id, &layout)?;
        Ok(layout)
    }

    /// A pane's output as plain text with secrets masked, whether its program still runs, and how many bytes it has written.
    /// With `after`, only what was written past that byte count.
    pub fn read_pane(&self, pane: &str, after: Option<u64>) -> AppResult<(String, bool, Option<i32>, u64)> {
        let snap = self.inner.ports.terminals.snapshot(pane).ok_or_else(|| AppError::Rejected(t!("This terminal isn’t open. Open it in the app first.", "이 터미널은 열려 있지 않아요. 먼저 앱에서 열어 주세요.")))?;
        let kept_from = snap.end.saturating_sub(snap.data.len() as u64);
        let skip = after.map_or(0, |a| a.saturating_sub(kept_from).min(snap.data.len() as u64)) as usize;
        Ok((self.inner.ports.redactor.mask(&plain_text(&snap.data[skip..])), snap.running, snap.exit_code, snap.end))
    }

    /// Commands saved for this repository, then the scripts its folder declares, filled in for `id`.
    pub fn quick_commands(&self, id: Option<&FeatureId>) -> AppResult<QuickView> {
        let ports = &self.inner.ports;
        let repo = self.repo().display().to_string();
        let (dir, vars) = match id {
            Some(id) => {
                let feature = self.load(id)?;
                let dir = self.feature_dir(id)?;
                let run = feature.last_run.as_ref();
                let vars = QuickVars {
                    branch: run.map(|r| r.branch.clone()).unwrap_or_default(),
                    worktree: dir.display().to_string(),
                    feature: id.as_str().to_string(),
                    repo,
                    base: run.map(|r| r.base.clone()).unwrap_or_default(),
                };
                (dir, vars)
            }
            None => (self.repo().to_path_buf(), QuickVars { worktree: repo.clone(), repo, ..QuickVars::default() }),
        };
        let text = |name: &str| ports.project.has_file(&dir, name).then(|| ports.files.read(&dir, name).ok().and_then(|f| f.body)).flatten();
        let package = text("package.json").map(|json| tl_core::quick::package_scripts(&json, tl_core::quick::runner(|f| ports.project.has_file(&dir, f)))).unwrap_or_default();
        let make = text("Makefile").or_else(|| text("makefile")).map(|t| tl_core::quick::make_targets(&t)).unwrap_or_default();
        let just = text("justfile").or_else(|| text("Justfile")).or_else(|| text(".justfile")).map(|t| tl_core::quick::just_recipes(&t)).unwrap_or_default();
        Ok(tl_core::quick::view(&ports.store.quick_commands()?, &package, &make, &just, vars))
    }

    pub fn save_quick_command(&self, name: Option<&str>, command: &str) -> AppResult<Vec<QuickCommand>> {
        let store = &self.inner.ports.store;
        let saved = store.quick_commands()?;
        let id = format!("q{}-{}", self.inner.ports.clock.now_ms(), saved.len());
        let list = tl_core::quick::add(&saved, name, command, id).ok_or_else(|| AppError::Rejected(t!("Type the command first.", "먼저 명령을 입력해 주세요.")))?;
        store.set_quick_commands(&list)?;
        Ok(list)
    }

    pub fn remove_quick_command(&self, id: &str) -> AppResult<Vec<QuickCommand>> {
        let store = &self.inner.ports.store;
        let list: Vec<_> = store.quick_commands()?.into_iter().filter(|c| c.id != id).collect();
        store.set_quick_commands(&list)?;
        Ok(list)
    }

    /// Types into a pane. An agent terminal put to sleep starts again first, resuming its session, so the input reaches it.
    pub fn write_pane(&self, pane: &str, data: &str) -> AppResult<()> {
        self.wake_for_input(pane)?;
        Ok(self.inner.ports.terminals.write(pane, data.as_bytes())?)
    }

    fn wake_for_input(&self, pane: &str) -> AppResult<()> {
        if !self.is_asleep(&format!("pane:{pane}")) {
            return Ok(());
        }
        let Some((feature, _)) = self.panes().remove(pane) else { return Ok(()) };
        self.attach_pane(&feature, pane, 120, 32, false)?;
        let terminals = &self.inner.ports.terminals;
        let started = std::time::Instant::now();
        let mut last = 0;
        let mut quiet = std::time::Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(15) {
            let end = terminals.snapshot(pane).map_or(0, |s| s.end);
            if end != last {
                last = end;
                quiet = std::time::Instant::now();
            } else if quiet.elapsed() >= std::time::Duration::from_millis(800) && (end > 0 || started.elapsed() >= std::time::Duration::from_millis(1500)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Ok(())
    }

    pub fn resize_pane(&self, pane: &str, cols: u16, rows: u16) -> AppResult<()> {
        Ok(self.inner.ports.terminals.resize(pane, cols, rows)?)
    }
}
