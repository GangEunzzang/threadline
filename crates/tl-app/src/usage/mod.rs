use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tl_core::ports::{AgentDriver, AgentList, Clock, UsageReading};
use tl_core::usage::{backoff_ms, merge, LimitWindow, UsageReport, UsageStatus};

const FRESH_MS: i64 = 5 * 60_000;
/// A refused keychain read isn't asked again for a while, so macOS doesn't keep prompting.
const DENIED_MS: i64 = 60 * 60_000;
const MANUAL_GAP_MS: i64 = 30_000;

#[derive(Default)]
struct Entry {
    report: Option<UsageReport>,
    fresh_until: i64,
    next_try: i64,
    last_try: i64,
    failures: u32,
    fetching: bool,
    reports: bool,
}

/// Plan limits per agent account, shared by every repository. Readings are kept for five minutes,
/// and a failed one waits longer each time before the account is asked again.
pub struct UsageBook {
    agents: AgentList,
    clock: Arc<dyn Clock>,
    entries: Mutex<HashMap<String, Entry>>,
}

impl UsageBook {
    pub fn new(agents: AgentList, clock: Arc<dyn Clock>) -> Self {
        Self { agents, clock, entries: Mutex::new(HashMap::new()) }
    }

    /// Every agent's limits. `refresh` asks the accounts again unless they were asked moments ago.
    pub fn reports(&self, refresh: bool) -> Vec<UsageReport> {
        let ids: Vec<String> = self.agents.all().iter().map(|a| a.id().to_string()).collect();
        self.fetch_due(&ids, refresh);
        let entries = self.entries.lock().map(|e| ids.iter().filter_map(|id| e.get(id).and_then(|x| x.report.clone())).collect());
        entries.unwrap_or_default()
    }

    pub fn report(&self, agent: &str) -> Option<UsageReport> {
        let id = self.agents.find(agent)?.id().to_string();
        self.fetch_due(&[id], false);
        self.entries.lock().ok()?.get(agent)?.report.clone()
    }

    /// When the agent can work again, if one of its limits is used up.
    pub fn blocked_until(&self, agent: &str) -> Option<i64> {
        self.report(agent)?.blocked_until(self.clock.now_ms())
    }

    /// Limits the agent reported while it ran replace the same windows of the last reading.
    pub fn note_run(&self, agent: &str, windows: &[LimitWindow]) {
        if windows.is_empty() {
            return;
        }
        let now = self.clock.now_ms();
        if let Ok(mut entries) = self.entries.lock() {
            let entry = entries.entry(agent.to_string()).or_default();
            let keep = entry.report.as_ref().filter(|r| r.status == UsageStatus::Ok);
            entry.report = Some(merge(keep, agent, windows, now));
            entry.reports = true;
        }
    }

    /// A run just ended, so the next look asks the account again.
    pub fn ran(&self, agent: &str) {
        if let Ok(mut entries) = self.entries.lock()
            && let Some(entry) = entries.get_mut(agent)
        {
            entry.fresh_until = 0;
        }
    }

    fn fetch_due(&self, ids: &[String], refresh: bool) {
        let now = self.clock.now_ms();
        let due: Vec<Arc<dyn AgentDriver>> = {
            let Ok(mut entries) = self.entries.lock() else { return };
            self.agents
                .all()
                .into_iter()
                .filter(|a| ids.iter().any(|id| id == a.id()))
                .filter(|a| {
                    let e = entries.entry(a.id().to_string()).or_default();
                    let due = !e.fetching && if refresh { now - e.last_try >= MANUAL_GAP_MS } else { now >= e.fresh_until && now >= e.next_try };
                    if due {
                        e.fetching = true;
                        e.last_try = now;
                    }
                    due
                })
                .collect()
        };
        std::thread::scope(|s| {
            for agent in &due {
                s.spawn(move || {
                    let reading = agent.usage();
                    self.store(agent.id(), reading);
                });
            }
        });
    }

    fn store(&self, agent: &str, reading: Option<UsageReading>) {
        let now = self.clock.now_ms();
        let Ok(mut entries) = self.entries.lock() else { return };
        let e = entries.entry(agent.to_string()).or_default();
        e.fetching = false;
        let Some(UsageReading { report, retry_after_ms }) = reading else {
            e.fresh_until = i64::MAX;
            if !e.reports {
                e.report = None;
            }
            return;
        };
        match report.status {
            UsageStatus::Ok => {
                e.failures = 0;
                e.fresh_until = now + FRESH_MS;
                e.next_try = now;
                e.report = Some(report);
            }
            UsageStatus::Unavailable => {
                e.next_try = now + backoff_ms(e.failures, retry_after_ms);
                e.failures += 1;
                e.fresh_until = e.next_try;
                e.report = Some(match e.report.take().filter(|r| r.status == UsageStatus::Ok) {
                    Some(previous) => UsageReport { detail: report.detail, ..previous },
                    None => report,
                });
            }
            UsageStatus::KeychainDenied => {
                e.fresh_until = now + DENIED_MS;
                e.report = Some(report);
            }
            UsageStatus::ApiKey | UsageStatus::SignedOut | UsageStatus::Expired => {
                e.fresh_until = now + FRESH_MS;
                e.report = Some(report);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
    use tl_core::ports::{AgentSink, Detection, PortResult, RunHandle, RunRequest};
    use tl_core::usage::UsageSource;

    struct Clockwork(AtomicI64);
    impl Clock for Clockwork {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    struct Account {
        calls: AtomicUsize,
        status: Mutex<UsageStatus>,
    }
    impl AgentDriver for Account {
        fn id(&self) -> &'static str {
            "claude_code"
        }
        fn label(&self) -> &'static str {
            "Claude Code"
        }
        fn detect(&self) -> Detection {
            Detection { agent: "claude_code".into(), label: "Claude Code".into(), installed: true, version: None, live_input: true }
        }
        fn start(&self, _: RunRequest, _: AgentSink) -> PortResult<Box<dyn RunHandle>> {
            Err(tl_core::ports::PortError::new("not here"))
        }
        fn usage(&self) -> Option<UsageReading> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let status = *self.status.lock().expect("status");
            let report = match status {
                UsageStatus::Ok => UsageReport::ok("claude_code", vec![LimitWindow::new(300, 40.0, Some(9_000_000))], None, UsageSource::Account, 0),
                other => UsageReport::failed("claude_code", other, Some("offline".into()), 0),
            };
            Some(UsageReading { report, retry_after_ms: None })
        }
    }

    fn book() -> (UsageBook, Arc<Account>, Arc<Clockwork>) {
        let account = Arc::new(Account { calls: AtomicUsize::new(0), status: Mutex::new(UsageStatus::Ok) });
        let clock = Arc::new(Clockwork(AtomicI64::new(1_000)));
        (UsageBook::new(vec![account.clone() as Arc<dyn AgentDriver>].into(), clock.clone()), account, clock)
    }

    #[test]
    fn a_reading_is_kept_for_five_minutes() {
        let (book, account, clock) = book();
        assert_eq!(book.reports(false)[0].windows[0].used_percent, 40.0);
        book.reports(false);
        assert_eq!(account.calls.load(Ordering::SeqCst), 1);
        clock.0.fetch_add(FRESH_MS, Ordering::SeqCst);
        book.reports(false);
        assert_eq!(account.calls.load(Ordering::SeqCst), 2);
        book.ran("claude_code");
        book.reports(false);
        assert_eq!(account.calls.load(Ordering::SeqCst), 3, "a finished run asks again");
    }

    #[test]
    fn failures_keep_the_last_reading_and_back_off() {
        let (book, account, clock) = book();
        book.reports(false);
        *account.status.lock().expect("status") = UsageStatus::Unavailable;
        clock.0.fetch_add(FRESH_MS, Ordering::SeqCst);
        let report = &book.reports(false)[0];
        assert_eq!((report.status, report.windows.len(), report.detail.as_deref()), (UsageStatus::Ok, 1, Some("offline")));
        clock.0.fetch_add(FRESH_MS, Ordering::SeqCst);
        book.reports(false);
        assert_eq!(account.calls.load(Ordering::SeqCst), 3);
        clock.0.fetch_add(FRESH_MS, Ordering::SeqCst);
        book.reports(false);
        assert_eq!(account.calls.load(Ordering::SeqCst), 3, "the second failure waits ten minutes");
    }

    #[test]
    fn run_limits_update_the_reading() {
        let (book, _, _) = book();
        book.reports(false);
        book.note_run("claude_code", &[LimitWindow::new(300, 100.0, Some(5_000_000))]);
        assert_eq!(book.blocked_until("claude_code"), Some(5_000_000));
    }
}
