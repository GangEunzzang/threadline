use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use tl_core::context::BriefItem;
use tl_core::decisions::{self, Convention, Decision, DecisionDraft, DecisionStatus, DecisionsView, Source, SourceKind, PRIVATE_DIR};
use tl_core::record::RecordMode;
use tl_core::rules::{covers, Area};
use tl_core::{t, EventKind};

/// The area most of `files` sit in.
fn area_of(areas: &[Area], files: &[String]) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for f in files {
        for a in areas.iter().filter(|a| a.paths.iter().any(|p| covers(p, f))) {
            *counts.entry(a.name.as_str()).or_default() += 1;
        }
    }
    counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0))).map(|(n, _)| n.to_string())
}

fn number_title(d: &Decision) -> String {
    match d.number {
        Some(n) => format!("{n}. {}", d.title),
        None => d.title.clone(),
    }
}

impl App {
    /// Record files that may be decisions: the repository's, or the record kept on this Mac.
    fn decision_files(&self) -> Vec<String> {
        let ports = &self.inner.ports;
        if self.record_private() {
            return ports.records.files(self.repo(), RecordMode::Private).into_iter().filter(|f| f.starts_with(&format!("{PRIVATE_DIR}/"))).collect();
        }
        let mut files = ports.files.index(self.repo()).map(|f| f.as_ref().clone()).unwrap_or_default();
        if let Ok(written) = self.inner.decisions_written.lock() {
            for w in written.iter() {
                if !files.contains(w) {
                    files.push(w.clone());
                }
            }
        }
        files
    }

    fn decision_convention(&self, files: &[String]) -> Convention {
        if self.record_private() {
            return Convention { dir: PRIVATE_DIR.into(), style: decisions::AdrStyle::Threadline, dated: false, digits: 4, found: !files.is_empty() };
        }
        let ports = &self.inner.ports;
        let repo = self.repo();
        decisions::convention(files, &|p| ports.files.read(repo, p).ok().and_then(|c| c.body))
    }

    fn read_decision(&self, path: &str) -> Option<String> {
        if self.record_private() {
            return self.inner.ports.records.read_text(self.repo(), path);
        }
        self.inner.ports.docs.read(self.repo(), path).ok().flatten()
    }

    fn write_decision(&self, path: &str, text: &str) -> AppResult<()> {
        if self.record_private() {
            self.inner.ports.records.write_text(self.repo(), path, text)?;
        } else {
            self.inner.ports.docs.write(self.repo(), path, text)?;
            if let Ok(mut w) = self.inner.decisions_written.lock()
                && !w.iter().any(|p| p == path)
            {
                w.push(path.to_string());
            }
        }
        self.forget_doc_index();
        Ok(())
    }

    /// The decision records, newest first, with what replaces what.
    pub fn decisions(&self) -> (Convention, Vec<Decision>) {
        let files = self.decision_files();
        let conv = self.decision_convention(&files);
        let prefix = format!("{}/", conv.dir);
        let mut out: Vec<Decision> = files
            .iter()
            .filter(|f| f.ends_with(".md") && f.strip_prefix(&prefix).is_some_and(|n| !n.contains('/')))
            .filter(|f| {
                let name = f.rsplit('/').next().unwrap_or("").to_lowercase();
                !matches!(name.as_str(), "readme.md" | "index.md" | "template.md") && !name.starts_with("template") && !name.starts_with('_')
            })
            .filter_map(|f| self.read_decision(f).map(|text| decisions::parse(f, &text)))
            .collect();
        decisions::link(&mut out);
        out.sort_by(|a, b| (b.date.clone(), b.number, &b.path).cmp(&(a.date.clone(), a.number, &a.path)));
        (conv, out)
    }

    /// Everything said that may hold a decision: messages and spec answers in features, prompts of collected sessions, pull requests.
    fn decision_sources(&self) -> Vec<Source> {
        let store = &self.inner.ports.store;
        let areas = self.rules_built().areas.clone();
        let mut out: Vec<Source> = Vec::new();
        for id in store.feature_ids().unwrap_or_default() {
            let Ok(events) = store.events(&id) else { continue };
            let files: Vec<String> = self.load(&id).map(|f| f.files.into_iter().map(|c| c.path).collect()).unwrap_or_default();
            let area = area_of(&areas, &files);
            let mut title = String::new();
            let mut before: Option<String> = None;
            let mut questions: HashMap<String, tl_core::spec::Question> = HashMap::new();
            for e in &events {
                let from = || format!("{id} {title}");
                match &e.kind {
                    EventKind::FeatureCreated { title: t, description } => {
                        title = t.clone();
                        before = Some(description.clone());
                    }
                    EventKind::SpecQuestions { questions: q } => questions.extend(q.iter().map(|q| (q.id.clone(), q.clone()))),
                    EventKind::SpecAnswered { id: q, answer } => {
                        if let Some(q) = questions.get(q).filter(|q| !q.options.is_empty()) {
                            out.push(Source { at_ms: e.at_ms, text: answer.clone(), before: Some(q.question.clone()), from: from(), link: Some(format!("feature:{id}")), area: area.clone(), kind: Some(SourceKind::Spec) });
                        }
                    }
                    EventKind::MessageSent { text } => {
                        out.push(Source { at_ms: e.at_ms, text: text.clone(), before: before.take(), from: from(), link: Some(format!("feature:{id}")), area: area.clone(), kind: Some(SourceKind::Feature) });
                        before = Some(text.clone());
                    }
                    EventKind::AgentAsked { question, .. } => before = Some(question.clone()),
                    _ => {}
                }
            }
        }
        if self.capture_settings().on {
            let threads = self.work_threads();
            let thread_of: HashMap<&str, &str> = threads.iter().flat_map(|t| t.sessions.iter().map(move |s| (s.id.as_str(), t.id.as_str()))).collect();
            for s in self.inner.ports.capture.sessions(self.repo()).iter() {
                let area = area_of(&areas, &s.files);
                let agent = tl_core::agent_cli::known_label(&s.agent).unwrap_or(&s.agent);
                let from = match &s.branch {
                    Some(b) => format!("{agent} on {b}"),
                    None => agent.to_string(),
                };
                let mut before: Option<String> = None;
                for p in &s.prompts {
                    out.push(Source { at_ms: p.at_ms.unwrap_or(s.started_ms), text: p.text.clone(), before: before.take(), from: from.clone(), link: thread_of.get(s.id.as_str()).map(|t| format!("thread:{t}")), area: area.clone(), kind: Some(SourceKind::Session) });
                    before = Some(p.text.clone());
                }
            }
            let backfill = self.inner.ports.capture.backfill(self.repo()).unwrap_or_default();
            for pr in &backfill.prs {
                let Some(body) = pr.body.as_deref().filter(|b| !b.trim().is_empty()) else { continue };
                let link = (!pr.url.is_empty()).then(|| pr.url.clone());
                out.push(Source { at_ms: pr.at_ms, text: body.to_string(), before: Some(pr.title.clone()), from: format!("PR #{} {}", pr.number, pr.title), link, area: None, kind: Some(SourceKind::PullRequest) });
            }
        }
        out
    }

    pub fn decisions_view(&self) -> AppResult<DecisionsView> {
        let (convention, list) = self.decisions();
        let skip = self.rules_local().decisions_dismissed;
        let proposals = decisions::proposals(&self.decision_sources(), &skip, &list);
        let areas = self.rules_built().areas.iter().map(|a| a.name.clone()).collect();
        Ok(DecisionsView { decisions: list, proposals, convention, private: self.record_private(), areas })
    }

    /// Writes a proposal as a decision record in the repository's style; a record it supersedes is marked so.
    pub fn accept_decision(&self, draft: DecisionDraft) -> AppResult<DecisionsView> {
        if draft.title.trim().is_empty() || draft.decision.trim().is_empty() {
            return Err(AppError::Rejected(t!("A decision needs a title and what was decided.", "결정에는 제목과 결정한 내용이 있어야 해요.")));
        }
        let files = self.decision_files();
        let (conv, list) = self.decisions();
        let old = draft.supersedes.as_deref().and_then(|p| list.iter().find(|d| d.path == p)).cloned();
        if draft.supersedes.is_some() && old.is_none() {
            return Err(AppError::Rejected(t!("The decision it replaces isn't there any more.", "대체할 결정이 더 이상 없어요.")));
        }
        let (path, number) = decisions::next_path(&conv, &files, draft.title.trim(), &draft.date);
        let text = decisions::render(&conv, &draft, number, old.as_ref());
        self.write_decision(&path, &text)?;
        if let Some(old) = old
            && let Some(before) = self.read_decision(&old.path)
        {
            let name = path.rsplit('/').next().unwrap_or(&path).to_string();
            let title = match number {
                Some(n) => format!("{n}. {}", draft.title.trim()),
                None => draft.title.trim().to_string(),
            };
            self.write_decision(&old.path, &decisions::set_status(&before, DecisionStatus::Superseded, Some((&title, &name))))?;
        }
        self.save_rules_local(|l| {
            if !l.decisions_dismissed.contains(&draft.id) {
                l.decisions_dismissed.push(draft.id.clone());
            }
        })?;
        self.decisions_view()
    }

    pub fn dismiss_decision(&self, id: &str) -> AppResult<DecisionsView> {
        self.save_rules_local(|l| {
            if !l.decisions_dismissed.iter().any(|d| d == id) {
                l.decisions_dismissed.push(id.to_string());
            }
        })?;
        self.decisions_view()
    }

    /// Marks a record accepted, deprecated or rejected in its own file.
    pub fn set_decision_status(&self, path: &str, status: DecisionStatus) -> AppResult<DecisionsView> {
        let (_, list) = self.decisions();
        if !list.iter().any(|d| d.path == path) {
            return Err(AppError::Rejected(t!("{path} isn't one of this repository's decisions.", "{path}은(는) 이 저장소의 결정이 아니에요.")));
        }
        let text = self.read_decision(path).ok_or_else(|| AppError::Rejected(t!("{path} can't be read.", "{path}을(를) 읽을 수 없어요.")))?;
        self.write_decision(path, &decisions::set_status(&text, status, None))?;
        self.decisions_view()
    }

    /// The decisions a briefing lists, accepted ones first, with the code of their areas.
    pub(crate) fn decision_items(&self) -> Vec<BriefItem> {
        let (_, list) = self.decisions();
        let areas = self.rules_built().areas.clone();
        let mut items: Vec<(u8, BriefItem)> = list
            .iter()
            .filter(|d| !matches!(d.status, DecisionStatus::Rejected))
            .map(|d| {
                let rank = match d.status {
                    DecisionStatus::Accepted => 0,
                    DecisionStatus::Proposed => 1,
                    _ => 2,
                };
                let paths: Vec<String> = areas.iter().filter(|a| d.areas.iter().any(|x| tl_core::doc_index::name_key(x) == tl_core::doc_index::name_key(&a.name))).flat_map(|a| a.paths.clone()).collect();
                let what = format!("{} ({})", number_title(d), d.status.word());
                let detail = if d.decision.is_empty() { format!("`{}`", d.path) } else { format!("{} `{}`", d.decision.chars().take(140).collect::<String>(), d.path) };
                (rank, BriefItem { what, detail, paths })
            })
            .collect();
        items.sort_by_key(|(r, _)| *r);
        items.into_iter().map(|(_, i)| i).collect()
    }
}
