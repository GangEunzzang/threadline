use crate::{App, AppError, AppResult};
use tl_core::evidence::{commit_title, TestedCode};
use tl_core::living::CheckoutView;
use tl_core::ready::ReadyNote;
use tl_core::t;

/// A fetch before a run is skipped when one happened this recently.
const FETCH_EVERY_MS: i64 = 60_000;

impl App {
    /// The commit a run started in `dir` tests.
    pub(crate) fn tested_code(&self, dir: &std::path::Path) -> Option<TestedCode> {
        let vcs = &self.inner.ports.vcs;
        let commit = vcs.head(dir).ok().filter(|c| !c.trim().is_empty())?;
        let title = vcs.message(dir, &commit).map(|m| commit_title(&m)).unwrap_or_default();
        Some(TestedCode { title, dirty: vcs.has_uncommitted(dir).unwrap_or(false), commit: commit.trim().to_string() })
    }

    /// The repository's own checkout against its upstream, or `origin/<default>` when on the default branch or detached.
    pub fn checkout_status(&self) -> AppResult<CheckoutView> {
        let vcs = &self.inner.ports.vcs;
        let repo = self.repo();
        if !vcs.has_remote(repo) {
            return Ok(CheckoutView::default());
        }
        let branch = vcs.current_branch(repo).ok().filter(|b| b != "HEAD");
        let default = vcs.default_branch(repo);
        let against = match (&branch, &default) {
            (Some(b), Some(d)) if b != d => vcs.upstream(repo),
            (Some(_), None) => vcs.upstream(repo),
            (_, Some(d)) => Some(format!("origin/{d}")),
            (None, None) => None,
        };
        let Some(against) = against else { return Ok(CheckoutView { branch, ..CheckoutView::default() }) };
        let now = self.inner.ports.clock.now_ms();
        let last = self.inner.checkout_fetch.lock().ok().and_then(|f| *f);
        let online = match last {
            Some((at, ok)) if now - at < FETCH_EVERY_MS => ok,
            _ => {
                let name = against.split_once('/').map(|(_, b)| b);
                let ok = vcs.fetch_quick(repo, name).is_ok();
                if let Ok(mut f) = self.inner.checkout_fetch.lock() {
                    *f = Some((now, ok));
                }
                ok
            }
        };
        let behind = vcs.behind(repo, &against).unwrap_or(0);
        let dirty = vcs.has_uncommitted(repo).unwrap_or(false);
        Ok(CheckoutView { branch, against: Some(against), behind, dirty, offline: !online })
    }

    /// Before runs, with **Fix the Mac without asking** on: a clean checkout that is behind moves to the latest code by itself, listed with what was fixed on the Mac.
    pub fn catch_up_checkout(&self) -> AppResult<CheckoutView> {
        let before = self.checkout_status()?;
        if before.behind == 0 || before.dirty || !self.ready_settings().fix_without_asking {
            return Ok(before);
        }
        let at_ms = self.inner.ports.clock.now_ms();
        let after = self.update_checkout()?;
        let (n, against) = (before.behind, before.against.clone().unwrap_or_default());
        let item = if n == 1 { t!("The code was 1 commit behind {against}", "코드가 {against}보다 커밋 1개 뒤처짐") } else { t!("The code was {n} commits behind {against}", "코드가 {against}보다 커밋 {n}개 뒤처짐") };
        let took_s = u32::try_from((self.inner.ports.clock.now_ms() - at_ms).max(0) / 1000).ok();
        let note = ReadyNote { at_ms, fix: t!("Updated to latest", "최신으로 업데이트"), item, auto: true, took_s, ok: Some(true) };
        if let Ok(mut q) = self.inner.queue.lock() {
            q.note_fixed(vec![note]);
        }
        Ok(after)
    }

    /// Brings the checkout up to what it is compared with. A checkout with uncommitted changes is never touched.
    pub fn update_checkout(&self) -> AppResult<CheckoutView> {
        let now = self.checkout_status()?;
        let Some(against) = now.against.clone() else {
            return Err(AppError::Rejected(t!("There's no remote branch to update from.", "업데이트할 원격 브랜치 없음")));
        };
        if now.dirty {
            return Err(AppError::Rejected(t!(
                "The checkout has uncommitted changes, so Threadline won't update it. Commit or stash them first.",
                "커밋하지 않은 변경이 있어 업데이트하지 않음. 먼저 커밋하거나 stash 필요"
            )));
        }
        self.inner.ports.vcs.update_to(self.repo(), &against, now.branch.is_none()).map_err(|e| {
            AppError::Rejected(t!(
                "Couldn't move to {against}: the branch has commits it doesn't. Update it by hand. ({e})",
                "{against}(으)로 옮기지 못함: 브랜치에 그쪽에 없는 커밋이 있음. 직접 업데이트 필요 ({e})"
            ))
        })?;
        self.checkout_status()
    }
}
