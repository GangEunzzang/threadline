use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::branch::short_name;
use tl_core::{t, EventKind, FeatureId, FeatureView, MergeIn, ShipMethod, StackEntry, StackState};

fn state(f: &FeatureView) -> StackState {
    match f.shipped.as_ref().filter(|s| !s.stale) {
        Some(s) if s.landed() => StackState::Merged,
        Some(s) if s.method == ShipMethod::PullRequest && s.closed => StackState::Closed,
        Some(s) if s.open_pr().is_some() => StackState::Open,
        _ => StackState::NotShipped,
    }
}

impl App {
    /// Checks that a new feature can start on `parent`'s branch, committing what the parent's agent left so the new one starts from it.
    pub fn can_stack_on(&self, parent: &FeatureId) -> AppResult<()> {
        let p = self.load(parent)?;
        let Some(run) = p.last_run.as_ref() else {
            return Err(AppError::Rejected(t!("{parent} has no branch yet. Build it first, then start a feature on top of it.", "{parent}에 아직 브랜치가 없어요. 먼저 빌드한 뒤 그 위에 기능을 시작해 주세요.")));
        };
        if p.shipped.as_ref().is_some_and(|s| s.landed()) {
            return Err(AppError::Rejected(t!("{parent} already landed. Start from the default branch instead.", "{parent}은(는) 이미 병합됐어요. 기본 브랜치에서 시작해 주세요.")));
        }
        if run.running {
            return Err(AppError::Rejected(t!("{parent}'s agent is still working. Stack on it when it finishes.", "{parent}의 에이전트가 아직 작업 중이에요. 끝난 뒤 그 위에 쌓아 주세요.")));
        }
        let dir = Path::new(&run.worktree);
        if self.inner.ports.vcs.has_uncommitted(dir).unwrap_or(false) {
            self.inner.ports.vcs.commit_all(dir, &format!("{parent}: {}", p.title))?;
        }
        Ok(())
    }

    /// Starts `id` on top of `parent`: its folder branches off the parent's branch and its pull request goes into it.
    pub fn stack_on(&self, id: &FeatureId, parent: &FeatureId) -> AppResult<FeatureView> {
        if id == parent {
            return Err(AppError::Rejected(t!("A feature can't build on itself.", "기능은 자기 자신 위에 쌓을 수 없어요.")));
        }
        self.can_stack_on(parent)?;
        let branch = self.load(parent)?.last_run.map(|r| r.branch).unwrap_or_default();
        self.record(id, EventKind::StackedOn { parent: parent.clone(), branch })?;
        self.load(id)
    }

    /// The features stacked with this one, top of the stack first.
    pub fn stack(&self, id: &FeatureId) -> AppResult<Vec<StackEntry>> {
        let all = self.list_features()?;
        let find = |x: &FeatureId| all.iter().find(|f| &f.id == x);
        let entry = |f: &FeatureView, current: bool| StackEntry {
            id: f.id.clone(),
            title: f.title.clone(),
            on: match &f.stacked_on {
                Some(p) => p.to_string(),
                None => f.shipped.as_ref().map(|s| s.target.clone()).unwrap_or_else(|| short_name(&self.upstream(f)).to_string()),
            },
            url: f.shipped.as_ref().and_then(|s| s.url.clone()),
            state: state(f),
            current,
            draft: false,
            auto_merge: false,
            checks: None,
        };
        let Some(me) = find(id) else { return Err(AppError::NotFound(id.clone())) };
        let mut below = Vec::new();
        let mut at = me.stacked_on.clone();
        while let Some(p) = at.and_then(|p| find(&p)) {
            if below.iter().any(|e: &StackEntry| e.id == p.id) {
                break;
            }
            below.push(entry(p, false));
            at = p.stacked_on.clone();
        }
        let mut above = Vec::new();
        let mut frontier = vec![id.clone()];
        while let Some(parent) = frontier.pop() {
            for child in all.iter().filter(|f| f.stacked_on.as_ref() == Some(&parent)) {
                if child.id != *id && !above.iter().any(|e: &StackEntry| e.id == child.id) {
                    above.push(entry(child, false));
                    frontier.push(child.id.clone());
                }
            }
        }
        if below.is_empty() && above.is_empty() {
            return Ok(Vec::new());
        }
        above.reverse();
        above.push(entry(me, true));
        above.extend(below);
        for e in above.iter_mut().filter(|e| e.state == StackState::Open) {
            if let Some(s) = self.seen_status(&e.id, &all) {
                e.draft = s.draft;
                e.auto_merge = s.auto_merge.is_some();
                e.checks = s.checks_summary();
            }
        }
        Ok(above)
    }

    /// The host's last answer for a feature's open pull request, asking it when there's none yet.
    fn seen_status(&self, id: &FeatureId, all: &[FeatureView]) -> Option<tl_core::PrStatus> {
        if let Some(s) = self.inner.pr_seen.lock().ok().and_then(|m| m.get(id).cloned()) {
            return Some(s);
        }
        let feature = all.iter().find(|f| &f.id == id)?;
        let url = feature.shipped.as_ref()?.open_pr()?.to_string();
        let status = self.inner.ports.prs.status(&self.inner.repo, &url).ok()?;
        self.observe_pr(id, feature, &status);
        Some(status)
    }

    /// After `parent` landed, the features on top of it move to where it landed: their branch is replayed there and their pull request retargeted.
    pub(crate) fn restack_children(&self, parent: &FeatureId) {
        let Ok(p) = self.load(parent) else { return };
        let Ok(all) = self.list_features() else { return };
        for child in all.into_iter().filter(|f| f.stacked_on.as_ref() == Some(parent)) {
            let _ = self.restack(&child, &p);
        }
    }

    fn restack(&self, child: &FeatureView, parent: &FeatureView) -> AppResult<()> {
        let ports = &self.inner.ports;
        let grandparent = parent.stacked_on.as_ref().and_then(|g| self.load(g).ok()).filter(|g| !g.shipped.as_ref().is_some_and(|s| s.landed()));
        match &grandparent {
            Some(g) => {
                let branch = g.last_run.as_ref().map(|r| r.branch.clone()).unwrap_or_default();
                self.record(&child.id, EventKind::StackedOn { parent: g.id.clone(), branch })?;
            }
            None => {
                let onto = short_name(&self.default_upstream()).to_string();
                self.record(&child.id, EventKind::Restacked { onto })?;
            }
        }
        let child = self.load(&child.id)?;
        let upstream = self.upstream(&child);
        let open = child.shipped.as_ref().and_then(|s| s.open_pr()).map(str::to_string);
        if let Some(url) = &open {
            ports.prs.retarget(&self.inner.repo, url, short_name(&upstream))?;
        }
        if let Some(run) = child.last_run.as_ref().filter(|r| !r.running) {
            // A branch that can't be moved (its folder is gone, or the replay conflicts) is left for "Update from main".
            let _ = self.move_branch(&child, run, &upstream, open.as_deref());
        }
        Ok(())
    }

    fn move_branch(&self, child: &FeatureView, run: &tl_core::RunState, upstream: &str, open: Option<&str>) -> AppResult<()> {
        let ports = &self.inner.ports;
        let dir = Path::new(&run.worktree);
        if let Some(remote_branch) = upstream.strip_prefix("origin/") {
            let _ = ports.vcs.fetch(&self.inner.repo, Some(remote_branch));
        }
        ports.vcs.commit_all(dir, &format!("{}: {}", child.id, child.title))?;
        if let MergeIn::Conflicts(_) = ports.vcs.rebase_onto(dir, upstream, &run.base)? {
            return Ok(());
        }
        let tip = ports.vcs.resolve(dir, upstream)?;
        self.record(&child.id, EventKind::BranchUpdated { from: short_name(upstream).to_string(), commit: tip.clone() })?;
        if let Ok(files) = ports.vcs.changed_files(dir, &tip) {
            self.record(&child.id, EventKind::FilesChanged { run_id: run.run_id.clone(), files })?;
        }
        if let Some(url) = open {
            ports.vcs.force_push(dir, &run.branch)?;
            let commit = ports.vcs.head(dir)?;
            self.record(&child.id, EventKind::Shipped { method: ShipMethod::PullRequest, commit, target: short_name(upstream).to_string(), url: Some(url.to_string()) })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_where_a_stacked_feature_stands() {
        let mut f = FeatureView::project(&FeatureId::from_number(1), &[tl_core::Event { seq: 1, feature_id: FeatureId::from_number(1), at_ms: 1, v: 1, kind: EventKind::FeatureCreated { title: "A".into(), description: "A".into() } }]).expect("view");
        assert_eq!(state(&f), StackState::NotShipped);
        f.shipped = Some(tl_core::ShipView { method: ShipMethod::PullRequest, commit: "c".into(), target: "main".into(), url: Some("u".into()), at_ms: 1, stale: false, merged_ms: None, closed: false, failing: vec![], checks_commit: None });
        assert_eq!(state(&f), StackState::Open);
        f.shipped.as_mut().expect("ship").merged_ms = Some(2);
        assert_eq!(state(&f), StackState::Merged);
    }
}
