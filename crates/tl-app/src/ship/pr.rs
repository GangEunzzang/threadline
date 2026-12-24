use crate::{App, AppError, AppResult};
use tl_core::{t, EventKind, FeatureId, FeatureView, MergeStyle, PrStatus};

/// When a feature's pull request is next looked at, and how many looks in a row failed.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Poll {
    next_ms: i64,
    failures: u32,
}

const WHILE_CHECKS_RUN_MS: i64 = 30_000;
const WHILE_OPEN_MS: i64 = 120_000;
const MAX_BACKOFF_MS: i64 = 15 * 60_000;

pub(crate) fn pr_url(feature: &FeatureView) -> AppResult<String> {
    feature
        .shipped
        .as_ref()
        .and_then(|s| s.url.clone())
        .ok_or_else(|| AppError::Rejected(t!("There's no pull request for this feature yet.", "이 기능에는 아직 PR이 없어요.")))
}

fn open_pr_url(feature: &FeatureView) -> AppResult<String> {
    feature
        .shipped
        .as_ref()
        .and_then(|s| s.open_pr())
        .map(str::to_string)
        .ok_or_else(|| AppError::Rejected(t!("The pull request isn't open anymore.", "PR이 더 이상 열려 있지 않아요.")))
}

fn linked_open(feature: &FeatureView) -> bool {
    feature.linked.iter().any(|l| l.shipped.as_ref().is_some_and(|s| s.open_pr().is_some()))
}

/// The wait before the next look: short while checks run, long while nothing changes, longer after each failure.
pub(crate) fn next_wait(status: Option<&PrStatus>, failures: u32) -> i64 {
    match status {
        Some(s) if s.checks_pending() || s.auto_merge.is_some() => WHILE_CHECKS_RUN_MS,
        Some(_) => WHILE_OPEN_MS,
        None => (60_000_i64 << failures.min(8)).min(MAX_BACKOFF_MS),
    }
}

impl App {
    /// Merges the pull request now, or with `auto` once GitHub's requirements pass.
    pub fn merge_pr(&self, id: &FeatureId, style: MergeStyle, auto: bool) -> AppResult<PrStatus> {
        let feature = self.load(id)?;
        if feature.shipped.as_ref().is_some_and(|s| s.stale) {
            return Err(AppError::Rejected(t!("The feature changed after the last push. Push the changes first.", "마지막 푸시 뒤에 기능이 바뀌었어요. 먼저 변경을 푸시해 주세요.")));
        }
        if linked_open(&feature) {
            if auto {
                self.queue_merges(id, style)?;
            } else {
                self.merge_in_order(id, &feature, style)?;
            }
            return self.home_status(id);
        }
        let url = open_pr_url(&feature)?;
        self.inner.ports.prs.merge(&self.inner.repo, &url, style, auto)?;
        self.pr_status(id)
    }

    /// The home repository's pull request, or an empty status when only other repositories have one.
    fn home_status(&self, id: &FeatureId) -> AppResult<PrStatus> {
        if self.load(id)?.shipped.is_some_and(|s| s.url.is_some()) { self.pr_status(id) } else { Ok(PrStatus::default()) }
    }

    pub fn cancel_auto_merge(&self, id: &FeatureId) -> AppResult<PrStatus> {
        let feature = self.load(id)?;
        if feature.merge_queue.is_some() {
            self.stop_merges(id, &feature)?;
            return self.home_status(id);
        }
        let url = open_pr_url(&feature)?;
        self.inner.ports.prs.cancel_auto_merge(&self.inner.repo, &url)?;
        self.pr_status(id)
    }

    pub fn mark_pr_ready(&self, id: &FeatureId) -> AppResult<PrStatus> {
        let feature = self.load(id)?;
        let url = open_pr_url(&feature)?;
        for l in &feature.linked {
            if let Some(url) = l.shipped.as_ref().and_then(|s| s.open_pr()) {
                self.inner.ports.prs.mark_ready(std::path::Path::new(&l.repo), url).map_err(|e| AppError::Rejected(format!("{}: {e}", l.name)))?;
            }
        }
        self.inner.ports.prs.mark_ready(&self.inner.repo, &url)?;
        self.pr_status(id)
    }

    /// Records what changed on GitHub since the thread last heard: merged, closed, or checks finished on a new commit.
    pub(crate) fn observe_pr(&self, id: &FeatureId, feature: &FeatureView, status: &PrStatus) {
        if let Ok(mut seen) = self.inner.pr_seen.lock() {
            seen.insert(id.clone(), status.clone());
        }
        let Some(ship) = feature.shipped.as_ref() else { return };
        let Some(url) = ship.open_pr().map(str::to_string) else { return };
        if status.url != url {
            return;
        }
        let kind = if status.merged() {
            Some(EventKind::PrMerged { url })
        } else if status.closed() {
            Some(EventKind::PrClosed { url })
        } else {
            status
                .settled_failures()
                .filter(|failing| ship.checks_commit.as_deref() != Some(status.head.as_str()) || ship.failing != *failing)
                .map(|failing| EventKind::PrChecks { url, commit: status.head.clone(), failing })
        };
        if let Some(kind) = kind {
            let _ = self.record(id, kind);
        }
    }

    /// Looks at each linked repository's open pull request and records what changed. True while any of their checks still run.
    fn poll_linked_prs(&self, id: &FeatureId, feature: &FeatureView) -> bool {
        let mut pending = false;
        for l in &feature.linked {
            let Some(ship) = l.shipped.as_ref() else { continue };
            let Some(url) = ship.open_pr() else { continue };
            let Ok(status) = self.inner.ports.prs.status(std::path::Path::new(&l.repo), url) else { continue };
            pending |= status.checks_pending();
            self.observe_linked(id, l, &status);
        }
        pending
    }

    pub(crate) fn observe_linked(&self, id: &FeatureId, l: &tl_core::project::LinkedRepo, status: &PrStatus) {
        let Some(ship) = l.shipped.as_ref() else { return };
        let failing = status.settled_failures().unwrap_or_else(|| ship.failing.clone());
        let now = (status.merged(), status.closed(), status.checks_pending(), failing);
        if now != (ship.merged, ship.closed, ship.pending, ship.failing.clone()) {
            let _ = self.record(id, EventKind::LinkedPrChecked { repo: l.repo.clone(), merged: now.0, closed: now.1, pending: now.2, failing: now.3 });
        }
    }

    /// Looks at every open pull request that is due. The daemon calls this on a timer, so merges land without the Ship screen open.
    pub fn poll_prs(&self) -> usize {
        let now = self.inner.ports.clock.now_ms();
        let Ok(ids) = self.inner.ports.store.feature_ids() else { return 0 };
        let mut looked = 0;
        for id in ids {
            let Ok(feature) = self.load(&id) else { continue };
            let url = feature.shipped.as_ref().and_then(|s| s.open_pr()).map(str::to_string);
            let linked_open = linked_open(&feature);
            if url.is_none() && !linked_open {
                if let Ok(mut polls) = self.inner.pr_polls.lock() {
                    polls.remove(&id);
                }
                continue;
            }
            let poll = self.inner.pr_polls.lock().ok().and_then(|p| p.get(&id).copied()).unwrap_or_default();
            if poll.next_ms > now {
                continue;
            }
            looked += 1;
            let linked_pending = self.poll_linked_prs(&id, &feature);
            let queued = feature.merge_queue.as_ref().is_some_and(|q| q.running);
            let linked_pending = linked_pending || queued;
            let next = match url.map(|u| self.inner.ports.prs.status(&self.inner.repo, &u)) {
                Some(Ok(status)) => {
                    self.observe_pr(&id, &feature, &status);
                    let wait = if linked_pending { WHILE_CHECKS_RUN_MS } else { next_wait(Some(&status), 0) };
                    Poll { next_ms: now + wait, failures: 0 }
                }
                Some(Err(_)) => Poll { next_ms: now + next_wait(None, poll.failures + 1), failures: poll.failures + 1 },
                None => Poll { next_ms: now + if linked_pending { WHILE_CHECKS_RUN_MS } else { WHILE_OPEN_MS }, failures: 0 },
            };
            if queued {
                self.advance_merges(&id);
            }
            if let Ok(mut polls) = self.inner.pr_polls.lock() {
                polls.insert(id, next);
            }
        }
        looked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_less_while_checks_run_and_backs_off_on_errors() {
        let pending = PrStatus { checks: vec![tl_core::PrCheck { name: "ci".into(), state: tl_core::CheckState::Pending, url: None }], ..PrStatus::default() };
        assert_eq!(next_wait(Some(&pending), 0), WHILE_CHECKS_RUN_MS);
        assert_eq!(next_wait(Some(&PrStatus::default()), 0), WHILE_OPEN_MS);
        assert_eq!(next_wait(None, 1), 120_000);
        assert_eq!(next_wait(None, 20), MAX_BACKOFF_MS);
    }
}
