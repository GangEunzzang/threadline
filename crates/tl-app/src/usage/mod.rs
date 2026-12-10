mod accounts;

pub use accounts::SignInCommand;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tl_core::account::{AccountBook, SYSTEM_ACCOUNT};
use tl_core::ports::{AccountFiles, AgentDriver, Clock, UsageReading};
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
    /// Who was signed in at the last look; a change asks the account again.
    email: Option<String>,
}

/// Plan limits per agent account, shared by every repository. Readings are kept for five minutes,
/// and a failed one waits longer each time before the account is asked again.
pub struct UsageBook {
    agents: Vec<Arc<dyn AgentDriver>>,
    clock: Arc<dyn Clock>,
    entries: Mutex<HashMap<String, Entry>>,
    files: Option<Arc<dyn AccountFiles>>,
    book: Mutex<AccountBook>,
}

fn key(agent: &str, account: &str) -> String {
    format!("{agent}/{account}")
}

/// One account to read: its agent, its id and its config folder.
type Target = (Arc<dyn AgentDriver>, String, Option<PathBuf>);

impl UsageBook {
    /// Each agent with only its own sign-in, kept in memory.
    pub fn new(agents: Vec<Arc<dyn AgentDriver>>, clock: Arc<dyn Clock>) -> Self {
        let ids: Vec<&str> = agents.iter().map(|a| a.id()).collect();
        let book = AccountBook::default().with_system(&ids);
        Self { agents, clock, entries: Mutex::new(HashMap::new()), files: None, book: Mutex::new(book) }
    }

    /// Accounts added in Threadline are kept in `files` across restarts.
    pub fn with_accounts(agents: Vec<Arc<dyn AgentDriver>>, clock: Arc<dyn Clock>, files: Arc<dyn AccountFiles>) -> Self {
        let ids: Vec<&str> = agents.iter().map(|a| a.id()).collect();
        let book = files.load().with_system(&ids);
        Self { agents, clock, entries: Mutex::new(HashMap::new()), files: Some(files), book: Mutex::new(book) }
    }

    fn driver(&self, agent: &str) -> Option<Arc<dyn AgentDriver>> {
        self.agents.iter().find(|a| a.id() == agent).cloned()
    }

    fn target(&self, agent: &str, account: &str) -> Option<Target> {
        Some((self.driver(agent)?, account.to_string(), self.home(agent, account)))
    }

    /// The config folder of an account; None for the agent's own sign-in.
    pub fn home(&self, agent: &str, account: &str) -> Option<PathBuf> {
        self.book.lock().ok()?.get(agent, account)?.dir.as_ref().map(PathBuf::from)
    }

    pub fn default_account(&self, agent: &str) -> String {
        self.book.lock().map(|b| b.default_for(agent)).unwrap_or_else(|_| SYSTEM_ACCOUNT.into())
    }

    /// Every agent's limits on its default account. `refresh` asks the accounts again unless they were asked moments ago.
    pub fn reports(&self, refresh: bool) -> Vec<UsageReport> {
        let targets: Vec<Target> = self.agents.iter().filter_map(|a| self.target(a.id(), &self.default_account(a.id()))).collect();
        self.fetch_due(&targets, refresh);
        let Ok(entries) = self.entries.lock() else { return Vec::new() };
        targets.iter().filter_map(|(a, id, _)| entries.get(&key(a.id(), id)).and_then(|e| e.report.clone())).collect()
    }

    pub fn report(&self, agent: &str) -> Option<UsageReport> {
        self.report_on(agent, &self.default_account(agent))
    }

    pub fn report_on(&self, agent: &str, account: &str) -> Option<UsageReport> {
        let target = self.target(agent, account)?;
        self.fetch_due(&[target], false);
        self.entries.lock().ok()?.get(&key(agent, account))?.report.clone()
    }

    /// When the agent's default account can work again, if one of its limits is used up.
    pub fn blocked_until(&self, agent: &str) -> Option<i64> {
        self.blocked_until_on(agent, &self.default_account(agent))
    }

    pub fn blocked_until_on(&self, agent: &str, account: &str) -> Option<i64> {
        self.report_on(agent, account)?.blocked_until(self.clock.now_ms())
    }

    /// Limits the agent reported while it ran replace the same windows of the last reading.
    pub fn note_run(&self, agent: &str, windows: &[LimitWindow]) {
        self.note_run_on(agent, &self.default_account(agent), windows);
    }

    pub fn note_run_on(&self, agent: &str, account: &str, windows: &[LimitWindow]) {
        if windows.is_empty() {
            return;
        }
        let now = self.clock.now_ms();
        if let Ok(mut entries) = self.entries.lock() {
            let entry = entries.entry(key(agent, account)).or_default();
            let keep = entry.report.as_ref().filter(|r| r.status == UsageStatus::Ok);
            entry.report = Some(merge(keep, agent, windows, now));
            entry.reports = true;
        }
    }

    /// A run just ended, so the next look asks the account again.
    pub fn ran(&self, agent: &str) {
        self.ran_on(agent, &self.default_account(agent));
    }

    pub fn ran_on(&self, agent: &str, account: &str) {
        if let Ok(mut entries) = self.entries.lock()
            && let Some(entry) = entries.get_mut(&key(agent, account))
        {
            entry.fresh_until = 0;
        }
    }

    fn fetch_due(&self, targets: &[Target], refresh: bool) {
        let now = self.clock.now_ms();
        let due: Vec<&Target> = {
            let Ok(mut entries) = self.entries.lock() else { return };
            targets
                .iter()
                .filter(|(a, id, _)| {
                    let e = entries.entry(key(a.id(), id)).or_default();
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
            for (agent, id, home) in due {
                s.spawn(move || {
                    let reading = agent.usage(home.as_deref());
                    self.store(&key(agent.id(), id), reading);
                });
            }
        });
    }

    fn store(&self, key: &str, reading: Option<UsageReading>) {
        let now = self.clock.now_ms();
        let Ok(mut entries) = self.entries.lock() else { return };
        let e = entries.entry(key.to_string()).or_default();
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
                let from_run = e.reports && e.report.as_ref().is_some_and(|r| r.status == UsageStatus::Ok && !r.windows.is_empty());
                if !from_run {
                    e.report = Some(report);
                }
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
        fn usage(&self, _: Option<&std::path::Path>) -> Option<UsageReading> {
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
        (UsageBook::new(vec![account.clone()], clock.clone()), account, clock)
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

    #[test]
    fn a_signed_out_account_keeps_what_the_run_reported() {
        let (book, account, _) = book();
        *account.status.lock().expect("status") = UsageStatus::SignedOut;
        assert_eq!(book.reports(false)[0].status, UsageStatus::SignedOut);
        book.note_run("claude_code", &[LimitWindow::new(300, 42.0, Some(5_000_000))]);
        book.ran("claude_code");
        let report = &book.reports(false)[0];
        assert_eq!(account.calls.load(Ordering::SeqCst), 2, "the account was asked again");
        assert_eq!((report.status, report.windows[0].used_percent), (UsageStatus::Ok, 42.0));
    }
}
