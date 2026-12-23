use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use tl_core::feature::title_from_description;
use tl_core::session::{session_ids, SessionPoint, SessionRow, Transcript, TurnRole};
use tl_core::{t, EventKind, FeatureId, FeatureView};

impl App {
    /// Every agent session saved for this repository or its feature folders, newest first, wherever it was started.
    pub fn agent_sessions(&self, query: &str) -> AppResult<Vec<SessionRow>> {
        let store = &self.inner.ports.store;
        let mut linked: HashMap<String, (FeatureId, String, bool)> = HashMap::new();
        for id in store.feature_ids()? {
            let events = store.events(&id)?;
            let Some(view) = FeatureView::project(&id, &events) else { continue };
            for (session, here) in session_ids(&events) {
                linked.entry(session).or_insert((id.clone(), view.title.clone(), here));
            }
        }
        let side: HashMap<String, tl_core::system_text::SystemRun> = self.side_runs().into_iter().filter_map(|r| Some((r.session?, r.kind.into()))).collect();
        let mut rows: Vec<SessionRow> = self
            .inner
            .ports
            .agents
            .all()
            .into_iter()
            .flat_map(|driver| {
                let resumable = driver.can_resume();
                driver.sessions(&self.inner.repo, query).into_iter().map(move |summary| (summary, resumable))
            })
            .map(|(mut summary, resumable)| {
                let link = linked.get(&summary.id);
                if let Some(run) = side.get(&summary.id) {
                    summary.system = Some(*run);
                } else if link.is_some() {
                    summary.system = None;
                }
                // A session Threadline started opens with the prompt it sent; the feature's title says what the chat is.
                if let Some((_, title, true)) = link {
                    summary.title = title.clone();
                }
                SessionRow { feature: link.map(|l| l.0.clone()), feature_title: link.map(|l| l.1.clone()), started_here: link.is_some_and(|l| l.2), resumable, summary }
            })
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.summary.updated_ms));
        // Each rewind, fork or resume of a feature's chat leaves a new session file; the feature's chat is its newest one.
        let mut seen = std::collections::HashSet::new();
        rows.retain(|r| !r.started_here || r.feature.as_ref().is_none_or(|f| seen.insert(f.clone())));
        Ok(rows)
    }

    /// The repository and every checkout of it: where its agent sessions ran.
    pub fn session_folders(&self) -> Vec<String> {
        let repo = self.repo();
        let mut folders = self.inner.ports.vcs.checkout_paths(repo).unwrap_or_default();
        let here = repo.to_string_lossy().into_owned();
        if !folders.contains(&here) {
            folders.insert(0, here);
        }
        folders
    }

    /// For each session id, the feature whose chat it is.
    pub fn session_features(&self) -> HashMap<String, (FeatureId, String)> {
        let store = &self.inner.ports.store;
        let mut linked = HashMap::new();
        for id in store.feature_ids().unwrap_or_default() {
            let Ok(events) = store.events(&id) else { continue };
            let Some(view) = FeatureView::project(&id, &events) else { continue };
            for (session, _) in session_ids(&events) {
                linked.entry(session).or_insert((id.clone(), view.title.clone()));
            }
        }
        linked
    }

    /// For each collected session id, the thread it belongs to; empty while the repository isn't collected.
    pub fn session_threads(&self) -> HashMap<String, String> {
        self.work_threads().into_iter().flat_map(|t| t.sessions.iter().map(|s| (s.id.clone(), t.id.clone())).collect::<Vec<_>>()).collect()
    }

    /// `around` asks for the stretch of a long session that holds that message.
    pub fn agent_session(&self, agent: &str, id: &str, around: Option<u32>) -> AppResult<Transcript> {
        let driver = self.agent_driver(Some(agent))?;
        around.map_or_else(|| driver.transcript(id), |n| driver.transcript_around(id, n)).ok_or_else(|| AppError::Rejected(t!("That session's file is gone.", "그 세션 파일이 없어요.")))
    }

    /// Continues a saved session in a feature: a new one by default, or `into` when it is free.
    pub fn adopt_session(&self, agent: &str, id: &str, into: Option<&FeatureId>) -> AppResult<FeatureView> {
        let driver = self.agent_driver(Some(agent))?;
        if !driver.can_resume() {
            let label = driver.label();
            return Err(AppError::Rejected(t!("{label} sessions can't be continued here yet.", "{label} 세션은 아직 여기서 이어 갈 수 없어요.")));
        }
        let transcript = driver.transcript(id).ok_or_else(|| AppError::Rejected(t!("That session's file is gone.", "그 세션 파일이 없어요.")))?;
        let session = SessionPoint { agent: agent.into(), id: id.into(), at: None, fork: true };
        let title = transcript.summary.title.clone();
        let turns = transcript.turns.len() as u32 + transcript.omitted;
        let feature = match into {
            Some(f) => {
                self.idle(f)?;
                f.clone()
            }
            None => {
                let f = self.next_feature_id()?;
                let first = transcript.turns.iter().find(|t| t.role == TurnRole::User).map_or(title.as_str(), |t| t.text.as_str());
                let name = if title.trim().is_empty() { title_from_description(first) } else { title_from_description(&title) };
                self.record(&f, EventKind::FeatureCreated { title: name, description: tl_core::spec::template(first) })?;
                self.record(&f, EventKind::SpecApproved)?;
                self.record(&f, EventKind::DesignSkipped)?;
                f
            }
        };
        self.record(&feature, EventKind::SessionAdopted { session: Box::new(session), title, turns })?;
        self.load(&feature)
    }
}
