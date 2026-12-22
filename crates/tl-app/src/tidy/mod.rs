mod prompt;

use crate::{App, AppError, AppResult};
use std::sync::{Arc, Mutex};
use tl_core::docs::DocEntry;
use tl_core::map::FeatureMap;
use tl_core::ports::{AgentEvent, RunRequest};
use tl_core::t;
use tl_core::tidy::{self, TidyApplied, TidyGroup, TidyState, TidyView};

impl App {
    fn tidy_state(&self) -> TidyState {
        self.inner.ports.store.tidy().unwrap_or_default()
    }

    fn tidy_inputs(&self) -> AppResult<(FeatureMap, Vec<DocEntry>, bool)> {
        let saved = self.inner.ports.maps.read(self.repo()).ok().flatten();
        let has_map = saved.as_ref().is_some_and(|m| m.areas.iter().any(|a| !a.screens.is_empty())) || !self.domain_map().is_empty();
        let docs = self.doc_entries()?;
        Ok((saved.unwrap_or_default(), docs, has_map))
    }

    pub fn tidy_view(&self) -> AppResult<TidyView> {
        let (map, docs, has_map) = self.tidy_inputs()?;
        let state = self.tidy_state();
        Ok(TidyView {
            proposals: tidy::view(&state.pending, &map, &docs, &self.domain_map()),
            running: self.inner.tidying.lock().is_ok_and(|r| *r),
            ran_ms: state.ran_ms,
            note: state.note,
            has_map,
            has_docs: !docs.is_empty(),
            agent_ready: self.agent_found(),
        })
    }

    /// Whether the repository's agent is installed; once found, checked again after a minute.
    fn agent_found(&self) -> bool {
        let Ok(driver) = self.agent_driver(None) else { return false };
        if let Some((at, id, true)) = self.inner.agent_found.lock().ok().and_then(|c| c.clone())
            && id == driver.id()
            && at.elapsed() < std::time::Duration::from_secs(60)
        {
            return true;
        }
        let found = driver.detect().installed;
        if let Ok(mut c) = self.inner.agent_found.lock() {
            *c = Some((std::time::Instant::now(), driver.id().to_string(), found));
        }
        found
    }

    /// Asks the agent for clean-ups of the map and the docs index; they wait for review and change nothing on their own.
    pub fn tidy(&self) -> AppResult<TidyView> {
        let (map, docs, has_map) = self.tidy_inputs()?;
        if !has_map && docs.is_empty() {
            return Err(AppError::Rejected(t!("There's no map or docs to tidy yet. Draft the map first.", "정리할 지도나 문서가 아직 없어요. 먼저 지도를 만들어 주세요.")));
        }
        self.start_tidy(&map, &docs, false)?;
        self.tidy_view()
    }

    /// Starts a run by itself when the map or docs index changed since the last one looked, if the team asked for that in setup.
    pub(crate) fn tidy_soon(&self, map: &FeatureMap, docs: &[DocEntry]) {
        if !self.repo_config().ok().flatten().is_some_and(|c| c.tidy_auto) || self.inner.tidying.lock().map_or(true, |r| *r) {
            return;
        }
        let domains = self.domain_map();
        if map.areas.iter().all(|a| a.screens.is_empty()) && docs.is_empty() && domains.is_empty() {
            return;
        }
        if self.tidy_state().seen.as_deref() == Some(tidy::fingerprint(map, docs, &domains).as_str()) {
            return;
        }
        let _ = self.start_tidy(map, docs, true);
    }

    /// A fresh draft of the map was saved from the map editor.
    pub fn after_map_drafted(&self) {
        self.tidy_map_soon();
    }

    pub(crate) fn tidy_map_soon(&self) {
        let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        if let Ok(docs) = self.doc_entries() {
            self.tidy_soon(&map, &docs);
        }
    }

    fn start_tidy(&self, map: &FeatureMap, docs: &[DocEntry], auto: bool) -> AppResult<()> {
        {
            let mut running = self.inner.tidying.lock().map_err(|_| AppError::Rejected("lock".into()))?;
            if *running {
                return Err(AppError::Rejected(t!("Already looking for clean-ups.", "이미 정리할 곳을 찾고 있어요.")));
            }
            *running = true;
        }
        let mut state = self.tidy_state();
        let found = self.domain_details();
        let domains = found.as_ref().map(|f| f.map.clone()).unwrap_or_default();
        state.seen = Some(tidy::fingerprint(map, docs, &domains));
        state.note = None;
        let _ = self.inner.ports.store.set_tidy(&state);
        let mut text = prompt::tidy(map, docs, found.as_deref());
        if tl_core::i18n::korean() {
            text.push_str("\n\n(Write each reason in Korean. Keep the JSON keys and ids in English.)");
        }
        let started = (|| -> AppResult<()> {
            let driver = self.agent_driver(None)?;
            let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
            let app = self.clone();
            let said = Arc::new(Mutex::new(String::new()));
            let sink = Arc::new(move |ev: AgentEvent| match ev {
                AgentEvent::Text(text) => {
                    if let Ok(mut s) = said.lock() {
                        s.push_str(&text);
                        s.push('\n');
                    }
                }
                AgentEvent::Finished { ok, summary, .. } => {
                    let reply = summary.unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                    app.take_tidy(ok, &reply);
                    if let Ok(mut r) = app.inner.tidying.lock() {
                        *r = false;
                    }
                }
                _ => {}
            });
            let cwd = self.repo().to_path_buf();
            let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
            let request = RunRequest { env: self.repo_agent_env(&cwd).unwrap_or_default(), cwd, prompt: text, resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
            self.start_side(tl_core::housekeeping::SideKind::Tidy, auto, None, &driver, request, sink)?;
            Ok(())
        })();
        if let Err(e) = &started {
            if let Ok(mut r) = self.inner.tidying.lock() {
                *r = false;
            }
            let mut state = self.tidy_state();
            state.note = Some(t!("The agent couldn't start: {e}", "에이전트를 시작하지 못했어요: {e}"));
            let _ = self.inner.ports.store.set_tidy(&state);
        }
        started
    }

    fn take_tidy(&self, ok: bool, reply: &str) {
        let Ok((map, docs, _)) = self.tidy_inputs() else { return };
        let mut state = self.tidy_state();
        state.ran_ms = Some(self.inner.ports.clock.now_ms());
        match tidy::tidy_block(reply) {
            Some(said) => {
                let domains = self.domain_map();
                let fresh = tidy::propose(&said, &map, &docs, &domains, &state);
                state.pending.retain(|p| tidy::check_in(&p.change, &map, &docs, &domains).is_some());
                state.pending.extend(fresh);
                state.note = None;
            }
            None => {
                let text: String = reply.trim().chars().take(300).collect();
                state.note = Some(if ok { t!("The agent didn't return clean-ups.", "에이전트가 정리안을 돌려주지 않았어요.") } else if text.is_empty() { t!("The agent stopped before it finished.", "에이전트가 끝내기 전에 멈췄어요.") } else { text });
            }
        }
        let _ = self.inner.ports.store.set_tidy(&state);
    }

    pub fn reject_tidy(&self, ids: &[String]) -> AppResult<TidyView> {
        let mut state = self.tidy_state();
        for id in ids {
            state.reject(id);
        }
        self.inner.ports.store.set_tidy(&state)?;
        self.tidy_view()
    }

    /// Applies the accepted proposals in the order shown, through the map editor's and the docs index's own saving,
    /// then commits `threadline/map.json` and `threadline/docs.json` the way map updates are committed.
    pub fn accept_tidy(&self, ids: &[String]) -> AppResult<TidyApplied> {
        let (mut map, docs, _) = self.tidy_inputs()?;
        let mut state = self.tidy_state();
        let picked: Vec<tidy::Pending> = tidy::view(&state.pending, &map, &docs, &self.domain_map()).into_iter().filter(|p| ids.contains(&p.id)).filter_map(|p| state.pending.iter().find(|x| x.id == p.id).cloned()).collect();
        let (mut applied, mut skipped) = (0u32, ids.len() as u32 - picked.len().min(ids.len()) as u32);
        let mut map_changed = false;
        for p in picked.iter().filter(|p| p.change.group() == TidyGroup::Map) {
            if tidy::apply_map(&mut map, &p.change) {
                applied += 1;
                map_changed = true;
            } else {
                skipped += 1;
            }
        }
        if map_changed {
            self.save_map(&map)?;
        }
        let doc_changes: Vec<&tidy::Pending> = picked.iter().filter(|p| p.change.group() == TidyGroup::Docs).collect();
        let mut docs_changed = false;
        if !doc_changes.is_empty() {
            let done = self.edit_doc_index(|docs, index| doc_changes.iter().filter(|p| tidy::apply_docs(index, docs, &map, &p.change)).count())?;
            applied += done as u32;
            skipped += (doc_changes.len() - done) as u32;
            docs_changed = done > 0;
        }
        let edits: Vec<tl_core::domains::DomainEdit> = picked.iter().filter_map(|p| p.change.domain_edit()).collect();
        if !edits.is_empty() {
            let done = self.apply_domain_edits(&edits, false, "Tidy the domain map")?;
            applied += done;
            skipped += edits.len() as u32 - done;
        }
        state.pending.retain(|p| !ids.contains(&p.id));
        if !edits.is_empty() && !(map_changed || docs_changed) {
            let docs = self.doc_entries().unwrap_or_default();
            state.seen = Some(tidy::fingerprint(&map, &docs, &self.domain_map()));
        }
        if map_changed || docs_changed {
            let message = match (map_changed, docs_changed) {
                (true, true) => "Tidy the map and docs",
                (true, false) => "Tidy the map",
                _ => "Tidy the docs index",
            };
            self.commit_tidy(message);
            let docs = self.doc_entries().unwrap_or_default();
            state.seen = Some(tidy::fingerprint(&self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default(), &docs, &self.domain_map()));
        }
        self.inner.ports.store.set_tidy(&state)?;
        Ok(TidyApplied { applied, skipped, view: self.tidy_view()? })
    }
}
