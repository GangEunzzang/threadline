use crate::{App, AppError, AppResult};
use tl_core::capture::ThreadState;
use tl_core::release_notes::{self, Change, NotesDraft, CHANGELOG};
use tl_core::t;

impl App {
    fn changelog_text(&self) -> Option<String> {
        self.inner.ports.files.read(self.repo(), CHANGELOG).ok().and_then(|c| c.body).filter(|b| !b.starts_with("data:"))
    }

    /// Release notes drafted from what shipped since the last tag (or `since`): shipped features, collected work that landed,
    /// and commits that belong to neither, grouped by kind in the changelog's own style. Nothing is written.
    pub fn release_notes(&self, since: Option<&str>) -> AppResult<NotesDraft> {
        let vcs = &self.inner.ports.vcs;
        let root = self.repo();
        let since = match since.map(str::trim).filter(|s| !s.is_empty()) {
            Some(tag) => Some((tag.to_string(), vcs.commit_time(root, tag).ok_or_else(|| AppError::Rejected(t!("{tag} isn't a tag or commit in this repository.", "{tag}은(는) 이 저장소의 태그나 커밋이 아니에요.")))?)),
            None => vcs.last_tag(root),
        };
        let after = since.as_ref().map(|(_, at)| *at).unwrap_or(0);
        let mut work: Vec<(i64, Change)> = Vec::new();
        for f in self.list_features()? {
            let Ok(view) = self.load(&f.id) else { continue };
            let Some(shipped) = view.shipped.as_ref().filter(|s| !s.closed) else { continue };
            let at = shipped.merged_ms.unwrap_or(shipped.at_ms);
            if at <= after || tl_core::docs::update_for(&self.inner.ports.store.events(&f.id).unwrap_or_default()).is_some() {
                continue;
            }
            let mut also: Vec<String> = view.last_run.as_ref().map(|r| r.branch.clone()).into_iter().collect();
            also.extend(shipped.url.as_deref().and_then(|u| u.rsplit('/').next()).filter(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()).map(|n| format!("#{n}")));
            work.push((at, Change { title: view.title.clone(), from: f.id.to_string(), also: also.into_iter().filter(|a| !a.is_empty()).collect() }));
        }
        for th in self.work_threads().into_iter().filter(|th| th.state == ThreadState::Merged && th.adopted.is_none() && th.updated_ms > after) {
            let from = th.issue_key.clone().or_else(|| th.prs.first().map(|p| format!("#{}", p.number))).unwrap_or_else(|| th.id.clone());
            let mut also = th.branches.clone();
            also.extend(th.prs.iter().map(|p| format!("#{}", p.number)));
            also.extend(th.issue_key.clone());
            work.push((th.updated_ms, Change { title: th.title.clone(), from, also }));
        }
        work.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let work: Vec<Change> = work.into_iter().map(|(_, c)| c).collect();
        let commits: Vec<(String, String)> = match &since {
            Some((tag, _)) => vcs.commits_since(root, tag).unwrap_or_default().into_iter().rev().map(|c| (c.id, c.subject)).collect(),
            None => Vec::new(),
        };
        let changelog = self.changelog_text();
        let style = release_notes::detect_style(changelog.as_deref());
        let items = release_notes::collect(&work, &commits);
        let text = release_notes::render(&items, style, changelog.as_deref());
        Ok(NotesDraft { since: since.map(|(tag, _)| tag), style, items, text, path: CHANGELOG.into(), exists: changelog.is_some() })
    }

    /// Writes reviewed notes into the changelog's Unreleased section, in the main checkout. Committing is left to the person.
    pub fn write_release_notes(&self, notes: &str) -> AppResult<NotesDraft> {
        if notes.trim().is_empty() {
            return Err(AppError::Rejected(t!("The notes are empty.", "적을 내용이 비어 있어요.")));
        }
        let changelog = self.changelog_text();
        let style = release_notes::detect_style(changelog.as_deref());
        let text = release_notes::insert(changelog.as_deref(), notes, style);
        self.inner.ports.docs.write(self.repo(), CHANGELOG, &text)?;
        self.forget_doc_index();
        Ok(NotesDraft { since: None, style, items: Vec::new(), text: notes.trim().to_string() + "\n", path: CHANGELOG.into(), exists: true })
    }
}
