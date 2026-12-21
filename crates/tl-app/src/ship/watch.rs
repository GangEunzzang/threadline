use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tl_core::ci::{self, CiDetail, CiNotice, CiProblem, CiSettings, CiSnapshot, CiState, CiView, LogExcerpt, PrWatch};
use tl_core::ports::{load_local, save_local};
use tl_core::{t, FeatureId};

/// Told when the checks of the repository's pull requests changed; the notice is set when it is worth a notification.
pub type CiListener = Arc<dyn Fn(Option<CiNotice>) + Send + Sync>;

const SETTINGS: &str = "ci_settings";
const SNAPSHOT: &str = "ci_snapshot";

/// What the watcher knows about the repository's open pull requests between looks.
#[derive(Default)]
pub(crate) struct CiBook {
    loaded: bool,
    snapshot: CiSnapshot,
    problem: Option<CiProblem>,
    next_ms: i64,
    failures: u32,
    /// Excerpts already cut, by pull request, commit and check.
    logs: HashMap<(u64, String, String), LogExcerpt>,
}

fn pr_number(url: &str) -> Option<u64> {
    ci::pr_number(url)
}

impl App {
    pub fn on_ci(&self, listener: CiListener) {
        if let Ok(mut l) = self.inner.ci_listener.lock() {
            *l = Some(listener);
        }
    }

    fn ci_changed(&self, notice: Option<CiNotice>) {
        let listener = self.inner.ci_listener.lock().ok().and_then(|l| l.clone());
        if let Some(l) = listener {
            l(notice);
        }
    }

    pub fn ci_settings(&self) -> CiSettings {
        load_local(self.inner.ports.store.as_ref(), SETTINGS)
    }

    /// Saves the choice. Turning watching on looks right away; turning it off forgets what was seen.
    pub fn set_ci_settings(&self, settings: CiSettings) -> AppResult<CiView> {
        let before = self.ci_settings();
        save_local(self.inner.ports.store.as_ref(), SETTINGS, &settings)?;
        if !settings.watch {
            if let Ok(mut book) = self.inner.ci.lock() {
                *book = CiBook { loaded: true, ..CiBook::default() };
            }
            let _ = save_local(self.inner.ports.store.as_ref(), SNAPSHOT, &CiSnapshot::default());
        } else if !before.watch || (settings.auto_merge && !before.auto_merge) {
            self.poll_ci(true);
        }
        self.ci_changed(None);
        Ok(self.ci_view())
    }

    fn with_ci<T>(&self, f: impl FnOnce(&mut CiBook) -> T) -> Option<T> {
        let mut book = self.inner.ci.lock().ok()?;
        if !book.loaded {
            book.snapshot = load_local(self.inner.ports.store.as_ref(), SNAPSHOT);
            book.loaded = true;
        }
        Some(f(&mut book))
    }

    pub fn ci_view(&self) -> CiView {
        let settings = self.ci_settings();
        let (snapshot, problem) = self.with_ci(|b| (b.snapshot.clone(), b.problem.clone())).unwrap_or_default();
        let method = settings.method(&snapshot.methods);
        CiView { prs: if settings.watch { snapshot.prs } else { Vec::new() }, problem: problem.filter(|_| settings.watch), checked_ms: snapshot.checked_ms, methods: snapshot.methods, method, settings }
    }

    /// The feature each open pull request belongs to: the one that shipped it, else the one working on its branch.
    fn pr_owners(&self) -> (HashMap<u64, FeatureId>, HashMap<String, FeatureId>) {
        let (mut by_number, mut by_branch) = (HashMap::new(), HashMap::new());
        for f in self.list_features().unwrap_or_default() {
            if let Some(n) = f.shipped.as_ref().and_then(|s| s.open_pr()).and_then(pr_number) {
                by_number.insert(n, f.id.clone());
            }
            if let Some(run) = f.last_run.as_ref().filter(|_| f.shipped.as_ref().is_none_or(|s| !s.landed())) {
                by_branch.entry(run.branch.clone()).or_insert_with(|| f.id.clone());
            }
        }
        (by_number, by_branch)
    }

    /// The feature working on a pull request's branch without having shipped it, e.g. from one of its terminals.
    pub fn ci_branch_feature(&self, pr: &PrWatch) -> Option<FeatureId> {
        self.pr_owners().1.get(&pr.branch).cloned()
    }

    /// Looks at the checks of your open pull requests when the next look is due; `force` looks now.
    /// The daemon calls this on a timer, so a failure or a merge-ready pull request is told with no screen open.
    pub fn poll_ci(&self, force: bool) -> bool {
        let settings = self.ci_settings();
        if !settings.watch {
            return false;
        }
        let ports = &self.inner.ports;
        let now = ports.clock.now_ms();
        if !force && self.with_ci(|b| b.next_ms > now).unwrap_or(true) {
            return false;
        }
        if self.inner.ci_polling.swap(true, Ordering::SeqCst) {
            return false;
        }
        let looked = ports.prs.mine(self.repo());
        let before = self.with_ci(|b| (b.snapshot.clone(), b.problem.clone())).unwrap_or_default();
        let mut notices = Vec::new();
        let outcome = match looked {
            Ok(mut prs) => {
                let (by_number, _) = self.pr_owners();
                for pr in &mut prs {
                    pr.feature = by_number.get(&pr.number).cloned();
                    pr.merge_error = before.0.prs.iter().find(|p| p.number == pr.number && p.head == pr.head).and_then(|p| p.merge_error.clone());
                }
                let (told_now, told) = ci::notices(&before.0, &prs);
                notices = told_now;
                let mut snapshot = CiSnapshot { prs, checked_ms: Some(now), told, merge_tried: before.0.merge_tried.clone(), methods: before.0.methods.clone() };
                snapshot.merge_tried.retain(|n, _| snapshot.prs.iter().any(|p| p.number == *n));
                if snapshot.methods.is_empty() && snapshot.prs.iter().any(|p| p.state == CiState::Ready) {
                    snapshot.methods = ports.prs.merge_methods(self.repo());
                }
                if settings.auto_merge {
                    self.merge_ready(&settings, &mut snapshot, &mut notices);
                }
                (snapshot, None)
            }
            Err(problem) => {
                let keep = !matches!(problem, CiProblem::NoRemote | CiProblem::OtherHost { .. });
                (CiSnapshot { prs: if keep { before.0.prs.clone() } else { Vec::new() }, ..before.0.clone() }, Some(problem))
            }
        };
        let (snapshot, problem) = outcome;
        let changed = snapshot.prs != before.0.prs || snapshot.methods != before.0.methods || problem != before.1;
        let stored = snapshot.prs != before.0.prs || snapshot.methods != before.0.methods || snapshot.told != before.0.told || snapshot.merge_tried != before.0.merge_tried || before.0.checked_ms.is_none();
        self.with_ci(|b| {
            b.failures = if matches!(problem, Some(CiProblem::Failed { .. })) { b.failures + 1 } else { 0 };
            b.next_ms = now + ci::next_wait(&snapshot.prs, problem.as_ref(), b.failures, now);
            b.logs.retain(|(n, head, _), _| snapshot.prs.iter().any(|p| p.number == *n && p.head == *head));
            b.snapshot = snapshot.clone();
            b.problem = problem;
        });
        if stored {
            let _ = save_local(ports.store.as_ref(), SNAPSHOT, &snapshot);
        }
        self.inner.ci_polling.store(false, Ordering::SeqCst);
        if changed {
            self.ci_changed(None);
        }
        for n in notices {
            self.ci_changed(Some(n));
        }
        true
    }

    /// Merges the pull requests that are ready, once per commit, the way the repository allows.
    fn merge_ready(&self, settings: &CiSettings, snapshot: &mut CiSnapshot, notices: &mut Vec<CiNotice>) {
        let ports = &self.inner.ports;
        let Some(method) = settings.method(&snapshot.methods) else { return };
        for pr in snapshot.prs.iter_mut().filter(|p| p.state == CiState::Ready && !p.host_auto_merge) {
            if snapshot.merge_tried.get(&pr.number) == Some(&pr.head) {
                continue;
            }
            snapshot.merge_tried.insert(pr.number, pr.head.clone());
            match ports.prs.merge(self.repo(), &pr.url, method, false) {
                Ok(()) => {
                    notices.retain(|n| n.number != pr.number);
                    notices.push(ci::merged_notice(pr));
                }
                Err(e) => pr.merge_error = Some(e.to_string()),
            }
        }
    }

    /// One pull request with what failed: a watched one by number, address or branch, or any other by number.
    pub fn ci_detail(&self, wanted: &str) -> AppResult<CiDetail> {
        let ports = &self.inner.ports;
        let wanted = wanted.trim();
        if self.ci_settings().watch && self.with_ci(|b| b.snapshot.checked_ms.is_none() && b.problem.is_none()).unwrap_or(false) {
            self.poll_ci(true);
        }
        let known = self.with_ci(|b| ci::find(&b.snapshot.prs, wanted).cloned()).flatten();
        let pr = match known {
            Some(pr) => pr,
            None => {
                let number = pr_number(wanted).ok_or_else(|| AppError::Rejected(t!("No open pull request of yours matches {wanted}. Give its number.", "{wanted}에 맞는 내 열린 PR이 없어요. 번호를 알려 주세요.")))?;
                let mut pr = ports.prs.watch(self.repo(), number).map_err(|p| AppError::Rejected(p.text()))?;
                pr.feature = self.pr_owners().0.get(&pr.number).cloned();
                pr
            }
        };
        let mut logs = Vec::new();
        let mut log_note = None;
        for check in pr.failing().into_iter().filter(|c| c.job.is_some()).take(ci::LOGS_READ) {
            let key = (pr.number, pr.head.clone(), check.name.clone());
            if let Some(hit) = self.with_ci(|b| b.logs.get(&key).cloned()).flatten() {
                logs.push(hit);
                continue;
            }
            match ports.prs.failed_log(self.repo(), &pr, check) {
                Ok(raw) => {
                    let cut = ci::excerpt(&check.name, &ports.redactor.mask(&raw), check.url.as_deref());
                    self.with_ci(|b| b.logs.insert(key, cut.clone()));
                    logs.push(cut);
                }
                Err(e) => log_note = Some(e.to_string()),
            }
        }
        let prompt = ci::prompt(&pr, &logs);
        Ok(CiDetail { pr, logs, prompt, log_note })
    }

    /// What the failing jobs' logs say about a feature's pull request, for the message that sends its failures back.
    pub(crate) fn ci_log_sections(&self, url: &str) -> String {
        let Some(number) = pr_number(url) else { return String::new() };
        match self.ci_detail(&number.to_string()) {
            Ok(detail) => ci::log_sections(&detail.pr, &detail.logs),
            Err(_) => String::new(),
        }
    }
}
