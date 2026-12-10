use super::{key, Target, UsageBook};
use crate::{AppError, AppResult};
use std::path::PathBuf;
use tl_core::account::{pick, ready, Account, AccountIdentity, AccountPrefs, AccountView, AccountsView, SYSTEM_ACCOUNT};
use tl_core::t;
use tl_core::usage::UsageStatus;

/// What it takes to sign an account in: where Terminal opens and the command it runs there.
#[derive(Clone, Debug, PartialEq)]
pub struct SignInCommand {
    pub dir: PathBuf,
    pub command: String,
}

fn quote(path: &std::path::Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

impl UsageBook {
    pub fn prefs(&self) -> AccountPrefs {
        self.book.lock().map(|b| b.prefs).unwrap_or_default()
    }

    fn save(&self) -> AppResult<()> {
        let Some(files) = &self.files else { return Ok(()) };
        let book = self.book.lock().map_err(|_| AppError::Rejected("accounts lock".into()))?.clone();
        Ok(files.save(&book)?)
    }

    fn edit(&self, change: impl FnOnce(&mut tl_core::account::AccountBook)) -> AppResult<()> {
        {
            let mut book = self.book.lock().map_err(|_| AppError::Rejected("accounts lock".into()))?;
            change(&mut book);
        }
        self.save()
    }

    fn identity(&self, agent: &str, account: &str) -> AccountIdentity {
        self.driver(agent).map(|d| d.identity(self.home(agent, account).as_deref())).unwrap_or_default()
    }

    /// How an account is shown: its email, else the agent's name and its place in the list.
    pub fn label(&self, agent: &str, account: &str) -> String {
        if let Some(email) = self.identity(agent, account).email {
            return email;
        }
        let name = self.driver(agent).map(|d| d.label().to_string()).unwrap_or_else(|| "Agent".into());
        let place = self.book.lock().ok().and_then(|b| b.of(agent).iter().position(|a| a.id == account)).unwrap_or(0);
        if place == 0 { name.to_string() } else { format!("{name} {}", place + 1) }
    }

    /// Every account with who is signed in, its plan and its limits.
    pub fn accounts(&self, refresh: bool) -> AccountsView {
        let (list, prefs, defaults) = match self.book.lock() {
            Ok(b) => {
                let defaults: Vec<(String, String)> = self.agents.iter().map(|a| (a.id().to_string(), b.default_for(a.id()))).collect();
                (b.accounts.clone(), b.prefs, defaults)
            }
            Err(_) => return AccountsView { accounts: Vec::new(), prefs: AccountPrefs::default() },
        };
        let list: Vec<Account> = list.into_iter().filter(|a| self.driver(&a.agent).is_some()).collect();
        let identities: Vec<AccountIdentity> = list.iter().map(|a| self.identity(&a.agent, &a.id)).collect();
        if let Ok(mut entries) = self.entries.lock() {
            for (a, who) in list.iter().zip(&identities) {
                let e = entries.entry(key(&a.agent, &a.id)).or_default();
                if e.email != who.email {
                    e.email = who.email.clone();
                    e.fresh_until = 0;
                    e.next_try = 0;
                    e.last_try = 0;
                }
            }
        }
        let targets: Vec<Target> = list.iter().filter_map(|a| self.target(&a.agent, &a.id)).collect();
        self.fetch_due(&targets, refresh);
        let now = self.clock.now_ms();
        let entries = self.entries.lock().ok();
        let accounts = list
            .iter()
            .zip(identities)
            .map(|(a, who)| {
                let usage = entries.as_ref().and_then(|e| e.get(&key(&a.agent, &a.id))).and_then(|e| e.report.clone());
                let system = a.id == SYSTEM_ACCOUNT;
                let signed_out = usage.as_ref().is_some_and(|r| r.status == UsageStatus::SignedOut);
                let pending = !system && who.email.is_none() && (signed_out || usage.is_none());
                AccountView {
                    id: a.id.clone(),
                    agent: a.agent.clone(),
                    email: who.email,
                    org: who.org,
                    plan: usage.as_ref().and_then(|u| u.plan.clone()).or(who.plan),
                    system,
                    default: defaults.iter().any(|(agent, id)| *agent == a.agent && *id == a.id),
                    pending,
                    ready: !pending && ready(usage.as_ref(), now),
                    blocked_until: usage.as_ref().and_then(|u| u.blocked_until(now)),
                    usage,
                    dir: a.dir.clone(),
                }
            })
            .collect();
        AccountsView { accounts, prefs }
    }

    /// A new account for `agent`, in its own folder, waiting for the person to sign in.
    pub fn add_account(&self, agent: &str) -> AppResult<String> {
        let files = self.files.clone().ok_or_else(|| AppError::Rejected(t!("Accounts can't be added here.", "여기서는 계정을 추가할 수 없어요.")))?;
        let driver = self.driver(agent).ok_or_else(|| AppError::Rejected(t!("Unknown agent: {agent}", "알 수 없는 에이전트예요: {agent}")))?;
        if driver.sign_in().is_none() {
            return Err(AppError::Rejected(t!("{} has no sign-in to add.", "{}에는 추가할 로그인이 없어요.", driver.label())));
        }
        let id = format!("a{:x}", self.clock.now_ms());
        let dir = files.create_profile(agent, &id)?;
        let added_ms = self.clock.now_ms();
        self.edit(|b| b.accounts.push(Account { id: id.clone(), agent: agent.into(), dir: Some(dir.to_string_lossy().into_owned()), added_ms }))?;
        Ok(id)
    }

    /// The command that signs `account` in, in its own folder.
    pub fn sign_in_command(&self, agent: &str, account: &str) -> AppResult<SignInCommand> {
        let sign_in = self.driver(agent).and_then(|d| d.sign_in()).ok_or_else(|| AppError::Rejected(t!("Unknown agent: {agent}", "알 수 없는 에이전트예요: {agent}")))?;
        let exists = self.book.lock().ok().is_some_and(|b| b.get(agent, account).is_some());
        if !exists {
            return Err(AppError::Rejected(t!("That account was removed.", "삭제된 계정이에요.")));
        }
        self.ran_on(agent, account);
        Ok(match self.home(agent, account) {
            Some(dir) => SignInCommand { command: format!("{}={} {}", sign_in.env, quote(&dir), sign_in.command), dir },
            None => SignInCommand { dir: std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default(), command: sign_in.command.to_string() },
        })
    }

    /// Signs an added account out and deletes its folder. The agent's own sign-in stays.
    pub fn remove_account(&self, agent: &str, account: &str) -> AppResult<()> {
        if account == SYSTEM_ACCOUNT {
            return Err(AppError::Rejected(t!("The agent's own sign-in can't be removed here.", "에이전트 자체 로그인은 여기서 지울 수 없어요.")));
        }
        let home = self.home(agent, account);
        self.edit(|b| {
            b.accounts.retain(|a| !(a.agent == agent && a.id == account));
            b.defaults.retain(|(a, id)| !(a == agent && id == account));
        })?;
        if let Ok(mut entries) = self.entries.lock() {
            entries.remove(&key(agent, account));
        }
        if let Some(dir) = home {
            if let Some(driver) = self.driver(agent) {
                driver.sign_out(&dir);
            }
            if let Some(files) = &self.files {
                files.remove_profile(&dir);
            }
        }
        Ok(())
    }

    pub fn reorder_accounts(&self, agent: &str, ids: &[String]) -> AppResult<()> {
        self.edit(|b| b.reorder(agent, ids))
    }

    pub fn set_default_account(&self, agent: &str, account: &str) -> AppResult<()> {
        let exists = self.book.lock().ok().is_some_and(|b| b.get(agent, account).is_some());
        if !exists {
            return Err(AppError::Rejected(t!("That account was removed.", "삭제된 계정이에요.")));
        }
        self.edit(|b| b.set_default(agent, account))
    }

    pub fn set_prefs(&self, prefs: AccountPrefs) -> AppResult<()> {
        self.edit(|b| b.prefs = prefs)
    }

    /// The account a run of `agent` should use: `wanted` (else the default) while it's ready, otherwise
    /// the next ready one down the list when switching is on. `avoid` just hit its limit.
    pub fn choose(&self, agent: &str, wanted: Option<&str>, avoid: Option<&str>) -> String {
        let (ids, auto_switch, fallback) = match self.book.lock() {
            Ok(b) => (b.of(agent).iter().map(|a| a.id.clone()).collect::<Vec<_>>(), b.prefs.auto_switch, b.default_for(agent)),
            Err(_) => return SYSTEM_ACCOUNT.into(),
        };
        let wanted = wanted.filter(|w| ids.iter().any(|id| id == w)).map(str::to_string).unwrap_or(fallback);
        if ids.len() < 2 {
            return wanted;
        }
        let now = self.clock.now_ms();
        let order: Vec<(String, bool)> = ids
            .iter()
            .map(|id| {
                let signed_in = id == SYSTEM_ACCOUNT || self.identity(agent, id).email.is_some();
                let ok = signed_in && ready(self.report_on(agent, id).as_ref(), now);
                (id.clone(), ok)
            })
            .collect();
        let borrowed: Vec<(&str, bool)> = order.iter().map(|(id, ok)| (id.as_str(), *ok)).collect();
        pick(&borrowed, &wanted, avoid, auto_switch).to_string()
    }

    /// When `account` (or, with switching on, any account of the agent) can work again.
    pub fn next_ready_at(&self, agent: &str, account: &str) -> Option<i64> {
        let own = self.blocked_until_on(agent, account);
        if !self.prefs().auto_switch {
            return own;
        }
        let ids: Vec<String> = self.book.lock().map(|b| b.of(agent).iter().map(|a| a.id.clone()).collect()).unwrap_or_default();
        ids.iter()
            .filter(|id| id.as_str() == account || self.identity(agent, id).email.is_some() || id.as_str() == SYSTEM_ACCOUNT)
            .filter_map(|id| if id == account { own } else { self.blocked_until_on(agent, id) })
            .min()
            .or(own)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::{Arc, Mutex};
    use tl_core::account::AccountBook;
    use tl_core::ports::{AccountFiles, AgentDriver, AgentSink, Clock, Detection, PortResult, RunHandle, RunRequest, SignIn, UsageReading};
    use tl_core::usage::{LimitWindow, UsageReport, UsageSource};

    struct Clockwork(AtomicI64);
    impl Clock for Clockwork {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    /// Accounts whose folder name says who they are and how much they've used.
    struct Codex;
    impl AgentDriver for Codex {
        fn id(&self) -> &'static str {
            "codex"
        }
        fn label(&self) -> &'static str {
            "Codex"
        }
        fn detect(&self) -> Detection {
            Detection { agent: "codex".into(), label: "Codex".into(), installed: true, version: None, live_input: false }
        }
        fn start(&self, _: RunRequest, _: AgentSink) -> PortResult<Box<dyn RunHandle>> {
            Err(tl_core::ports::PortError::new("not here"))
        }
        fn usage(&self, home: Option<&Path>) -> Option<UsageReading> {
            if home.is_some_and(|h| h.ends_with("new")) {
                return Some(UsageReading { report: UsageReport::failed("codex", UsageStatus::SignedOut, None, 0), retry_after_ms: None });
            }
            let used = if home.is_some_and(|h| h.ends_with("free")) { 10.0 } else { 100.0 };
            let report = UsageReport::ok("codex", vec![LimitWindow::new(300, used, Some(9_000))], Some("Plus".into()), UsageSource::Account, 0);
            Some(UsageReading { report, retry_after_ms: None })
        }
        fn identity(&self, home: Option<&Path>) -> AccountIdentity {
            let name = home.and_then(|h| h.file_name()).map(|n| n.to_string_lossy().into_owned());
            let email = match name.as_deref() {
                None => Some("me@own.dev".to_string()),
                Some("new") => None,
                Some(other) => Some(format!("{other}@work.dev")),
            };
            AccountIdentity { email, ..Default::default() }
        }
        fn sign_in(&self) -> Option<SignIn> {
            Some(SignIn { env: "CODEX_HOME", command: "codex login" })
        }
    }

    #[derive(Default)]
    struct Files(Mutex<Vec<String>>, Mutex<Vec<PathBuf>>);
    impl AccountFiles for Files {
        fn load(&self) -> AccountBook {
            AccountBook::default()
        }
        fn save(&self, _: &AccountBook) -> PortResult<()> {
            Ok(())
        }
        fn create_profile(&self, agent: &str, id: &str) -> PortResult<PathBuf> {
            self.0.lock().expect("lock").push(id.into());
            Ok(PathBuf::from(format!("/data/accounts/{agent}/{id}")))
        }
        fn remove_profile(&self, dir: &Path) {
            self.1.lock().expect("lock").push(dir.to_path_buf());
        }
    }

    fn book() -> (UsageBook, Arc<Files>) {
        let files = Arc::new(Files::default());
        let book = UsageBook::with_accounts(vec![Arc::new(Codex)], Arc::new(Clockwork(AtomicI64::new(1_000))), files.clone());
        (book, files)
    }

    fn with_dir(book: &UsageBook, id: &str, dir: &str) {
        book.edit(|b| {
            if let Some(a) = b.accounts.iter_mut().find(|a| a.id == id) {
                a.dir = Some(dir.into());
            }
        })
        .expect("edit");
    }

    #[test]
    fn an_added_account_waits_for_its_sign_in() {
        let (book, files) = book();
        let id = book.add_account("codex").expect("adds");
        with_dir(&book, &id, "/data/accounts/codex/new");
        let view = book.accounts(false);
        assert_eq!(view.accounts.len(), 2);
        assert!(view.accounts[0].system && view.accounts[0].default);
        let added = &view.accounts[1];
        assert!(added.pending && !added.ready);
        let sign_in = book.sign_in_command("codex", &id).expect("command");
        assert_eq!(sign_in.command, "CODEX_HOME='/data/accounts/codex/new' codex login");
        assert_eq!(book.sign_in_command("codex", SYSTEM_ACCOUNT).expect("own").command, "codex login");
        book.remove_account("codex", &id).expect("removes");
        assert_eq!(*files.1.lock().expect("lock"), [PathBuf::from("/data/accounts/codex/new")], "its folder is gone");
        assert_eq!(book.accounts(false).accounts.len(), 1);
        assert!(book.remove_account("codex", SYSTEM_ACCOUNT).is_err());
    }

    #[test]
    fn a_used_up_account_hands_over_to_the_next_ready_one() {
        let (book, _) = book();
        let work = book.add_account("codex").expect("adds");
        with_dir(&book, &work, "/data/accounts/codex/free");
        assert_eq!(book.label("codex", &work), "free@work.dev");
        assert_eq!(book.choose("codex", None, None), work, "the own sign-in is used up, the next one is ready");
        assert_eq!(book.choose("codex", Some(&work), None), work);
        assert_eq!(book.choose("codex", Some(&work), Some(&work)), work, "nothing else ready keeps the wanted one");
        book.set_prefs(AccountPrefs { auto_switch: false, ..AccountPrefs::default() }).expect("prefs");
        assert_eq!(book.choose("codex", None, None), SYSTEM_ACCOUNT, "switching off");
        assert_eq!(book.next_ready_at("codex", SYSTEM_ACCOUNT), Some(9_000));
        book.reorder_accounts("codex", std::slice::from_ref(&work)).expect("order");
        assert_eq!(book.default_account("codex"), work, "the first account is the default");
        book.set_default_account("codex", SYSTEM_ACCOUNT).expect("default");
        assert_eq!(book.default_account("codex"), SYSTEM_ACCOUNT);
        let view = book.accounts(false);
        assert_eq!(view.accounts.iter().map(|a| a.ready).collect::<Vec<_>>(), [true, false]);
        assert_eq!(view.accounts[1].blocked_until, Some(9_000));
        assert_eq!(view.accounts[1].plan.as_deref(), Some("Plus"));
    }
}
