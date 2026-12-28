use tl_core::t;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tl_api::{DaemonEvent, RepoInfo, ServerMessage};
use tl_app::{App, Ports};
use tl_core::ports::Clock;
use tl_git::GitCli;
use tl_store::{LocalCapture, LocalRecords, RepoConfigFile, RepoDesignFiles, RepoSpecFiles, SqliteEventStore};
use tokio::sync::broadcast;

const ACCOUNT_PANE: &str = "account-sign-in-";

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
    }

    fn local_offset_ms(&self, at_ms: i64) -> i64 {
        use chrono::{Offset, TimeZone};
        chrono::Local.timestamp_millis_opt(at_ms).single().map(|d| i64::from(d.offset().fix().local_minus_utc()) * 1000).unwrap_or(0)
    }
}

/// Bytes held back at the end of a pane's output because they might be the start of a secret.
#[derive(Default)]
struct Held {
    at: u64,
    bytes: Vec<u8>,
}

fn term_sink(tx: broadcast::Sender<String>, redactor: Arc<tl_core::Redactor>) -> tl_checks::TermSink {
    use base64::Engine;
    let held: Mutex<HashMap<String, Held>> = Mutex::new(HashMap::new());
    let send = move |event: DaemonEvent| {
        if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event }) {
            let _ = tx.send(line);
        }
    };
    let data = |pane: String, at: u64, bytes: &[u8]| DaemonEvent::TermData { pane, at, data: base64::engine::general_purpose::STANDARD.encode(bytes) };
    Arc::new(move |out: tl_core::ports::TermOutput| match out {
        tl_core::ports::TermOutput::Data { pane, at, bytes } => {
            let Ok(mut held) = held.lock() else { return };
            let h = held.entry(pane.clone()).or_default();
            if h.bytes.is_empty() || h.at + h.bytes.len() as u64 != at {
                h.bytes.clear();
                h.at = at;
            }
            h.bytes.extend_from_slice(&bytes);
            redactor.mask_bytes(&mut h.bytes);
            let keep = redactor.hold(&h.bytes);
            let ready: Vec<u8> = h.bytes.drain(..h.bytes.len() - keep).collect();
            let start = h.at;
            h.at += ready.len() as u64;
            if !ready.is_empty() {
                send(data(pane, start, &ready));
            }
        }
        tl_core::ports::TermOutput::Exit { pane, code, asleep } => {
            let rest = held.lock().ok().and_then(|mut h| h.remove(&pane));
            if let Some(rest) = rest.filter(|r| !r.bytes.is_empty()) {
                send(data(pane.clone(), rest.at, &rest.bytes));
            }
            send(DaemonEvent::TermExit { pane, code, asleep });
        }
    })
}

/// What a Threadline terminal carries so an agent's hook inside it can reach this service.
fn pane_env(data_dir: &Path) -> Vec<(String, String)> {
    let mut env = vec![
        ("THREADLINE_SOCKET".to_string(), crate::server::socket_path(data_dir).to_string_lossy().into_owned()),
        ("THREADLINE_DATA_DIR".to_string(), data_dir.to_string_lossy().into_owned()),
    ];
    if let Some(bin) = crate::cli::bundled() {
        env.push((crate::agent_hooks::ENV.to_string(), bin.to_string_lossy().into_owned()));
    }
    env
}

/// Tells every window, and macOS itself when no window is connected.
fn automation_listener(tx: broadcast::Sender<String>, repo: String, clients: Arc<std::sync::atomic::AtomicUsize>) -> tl_app::automations::AutomationListener {
    Arc::new(move |notice: Option<tl_core::AutomationNotice>| {
        if let Some(n) = &notice
            && clients.load(std::sync::atomic::Ordering::Relaxed) == 0
        {
            crate::notify::post(n);
        }
        let msg = ServerMessage::Event { event: DaemonEvent::Automations { repo: repo.clone(), notice } };
        if let Ok(line) = serde_json::to_string(&msg) {
            let _ = tx.send(line);
        }
    })
}

fn agent_label(agent: &str) -> &str {
    match agent {
        "claude_code" => "Claude Code",
        "codex" => "Codex",
        other => other,
    }
}

pub struct Repos {
    pub data_dir: PathBuf,
    apps: Mutex<HashMap<PathBuf, App>>,
    pub events: broadcast::Sender<String>,
    pub started_ms: i64,
    processes: Arc<tl_checks::ShellProcesses>,
    pub usage: Arc<tl_app::usage::UsageBook>,
    pub machine: Arc<crate::machine::Machine>,
    pub claude: Arc<tl_agents::ClaudeSetup>,
    pub agents: tl_core::ports::AgentList,
    pub clis: Arc<crate::agents::Agents>,
    pub plugins: Arc<crate::plugins::Plugins>,
    pub monitor: Arc<crate::monitor::Monitor>,
    pub session_search: crate::session_search::SessionSearch,
    terminals: Arc<tl_checks::PtyTerminals>,
    pub companion: Arc<crate::companion::Companion>,
    pub pings: Arc<crate::pings::Pings>,
    pub desk: std::sync::OnceLock<Arc<tl_app::bots::BotDesk>>,
    pub projects: crate::projects::Projects,
    pub suggester: Arc<crate::api_links::Suggester>,
    pub remotes: Arc<crate::remote::Remotes>,
    /// Sign-ins to git hosts and issue trackers.
    pub connections: tl_integrations::connect::Connections,
    /// Notion as a source of docs and a place to publish them.
    pub notion: Arc<crate::notion::NotionDesk>,
    /// Confluence as a source of docs.
    pub confluence: Arc<crate::confluence::ConfluenceDesk>,
    /// Linear as the Issues screen: the workspace kept on this Mac and every write to it.
    pub linear: Arc<crate::linear::LinearDesk>,
    browser: Arc<tl_project::LocalBrowser>,
    probes: Arc<tl_checks::LocalProbes>,
    passages: Arc<dyn tl_core::ports::PassageIndex>,
    vault: Arc<tl_project::LocalVault>,
    redactor: Arc<tl_core::Redactor>,
    /// Windows connected right now; with none, automation notices go to macOS directly.
    pub clients: Arc<std::sync::atomic::AtomicUsize>,
    cli: tl_app::orchestration::CliSetup,
    pub term_agents: Arc<crate::term_agents::TermAgents>,
    pub browsers: Arc<tl_browser::Browsers>,
    pub devices: Arc<tl_device::Devices>,
    /// Where each repository's `threadline/` record is kept.
    records: Arc<LocalRecords>,
    /// Work collected from agent sessions, commits and pull requests outside Threadline.
    pub capture: Arc<LocalCapture>,
}

impl Repos {
    pub fn bots(&self) -> Result<&tl_app::bots::BotDesk, String> {
        self.desk.get().map(|d| d.as_ref()).ok_or_else(|| "bots are starting".to_string())
    }

    pub fn new(data_dir: PathBuf) -> Self {
        let (events, _) = broadcast::channel(4096);
        let machine = Arc::new(crate::machine::Machine::load(&data_dir));
        let claude = Arc::new(tl_agents::ClaudeSetup::new(data_dir.join("agent-tools")));
        claude.set(machine.prefs().user_tools);
        let processes = Arc::new(tl_checks::ShellProcesses::recording_to(data_dir.join("processes.json")));
        let redactor = Arc::new(tl_core::Redactor::default());
        let terminals = Arc::new(tl_checks::PtyTerminals::saving_to(term_sink(events.clone(), redactor.clone()), data_dir.join("terminals")).with_env(pane_env(&data_dir)));
        claude.set_allow_user_mcp(machine.prefs().allow_user_mcp);
        let clis = Arc::new(crate::agents::Agents::load(&data_dir, claude.clone()));
        let agents = clis.list.clone();
        let plugins = crate::plugins::Plugins::load(&data_dir, crate::server::socket_path(&data_dir), events.clone());
        let cli = crate::cli::setup(&data_dir, &crate::server::socket_path(&data_dir));
        let accounts = Arc::new(tl_agents::LocalAccounts::new(&data_dir));
        let companion = Arc::new(crate::companion::Companion::new(&data_dir, tokio::runtime::Handle::current()));
        let vault = Arc::new(tl_project::LocalVault::new(&data_dir));
        let remotes = crate::remote::Remotes::new(data_dir.clone(), events.clone(), vault.clone(), tokio::runtime::Handle::current());
        let projects = crate::projects::Projects::new(&data_dir);
        let records = Arc::new(LocalRecords::new(&data_dir));
        let capture = Arc::new(LocalCapture::new(&data_dir));
        let browser_events = events.clone();
        let browsers = Arc::new(tl_browser::Browsers::new(
            data_dir.join("agent-browser"),
            Arc::new(move |repo: &str, id: &str| {
                let msg = ServerMessage::Event { event: DaemonEvent::AgentBrowser { repo: repo.to_string(), id: id.to_string() } };
                if let Ok(line) = serde_json::to_string(&msg) {
                    let _ = browser_events.send(line);
                }
            }),
        )
        .with_redact({
            let redactor = redactor.clone();
            Arc::new(move |values: Vec<String>| redactor.add(values))
        }));
        browsers.keep_tidy();
        let device_events = events.clone();
        let devices = Arc::new(tl_device::Devices::new(
            data_dir.join("device"),
            Arc::new(move |repo: &str, id: &str| {
                let msg = ServerMessage::Event { event: DaemonEvent::Device { repo: repo.to_string(), id: id.to_string() } };
                if let Ok(line) = serde_json::to_string(&msg) {
                    let _ = device_events.send(line);
                }
            }),
        ));
        Self {
            browsers,
            devices,
            connections: tl_integrations::connect::Connections::system(),
            notion: Arc::new(crate::notion::NotionDesk::system()),
            confluence: Arc::new(crate::confluence::ConfluenceDesk::system()),
            linear: Arc::new(crate::linear::LinearDesk::system(&data_dir)),
            projects,
            suggester: Arc::default(),
            remotes,
            clis,
            plugins,
            apps: Mutex::new(HashMap::new()),
            events,
            started_ms: SystemClock.now_ms(),
            processes,
            usage: Arc::new(tl_app::usage::UsageBook::with_accounts(tl_agents::builtin(claude.clone()), Arc::new(SystemClock), accounts)),
            agents,
            machine,
            claude,
            monitor: Arc::default(),
            session_search: crate::session_search::SessionSearch::new(&data_dir),
            terminals,
            companion,
            pings: Arc::new(crate::pings::Pings::load(&data_dir)),
            desk: std::sync::OnceLock::new(),
            browser: Arc::new(tl_project::LocalBrowser::new(&data_dir)),
            probes: Arc::default(),
            passages: match tl_store::PassageStore::open(&data_dir.join("docs-index.db")) {
                Ok(index) => Arc::new(index),
                Err(_) => Arc::new(tl_core::ports::NoPassages),
            },
            vault,
            redactor,
            data_dir,
            clients: Arc::default(),
            cli,
            term_agents: Arc::default(),
            records,
            capture,
        }
    }

    pub fn agents_at_once(&self) -> u32 {
        self.machine.prefs().parallel_agents.max(1)
    }

    /// Repositories that have automations: the ones open here and the closed ones last seen with some.
    /// Closed ones come from a list in the data folder rather than from reading every recent folder,
    /// so a launch doesn't reach into Desktop or Documents (macOS asks for access to those).
    pub fn automated(&self) -> Vec<App> {
        let known = self.automated_paths();
        let candidates = known.clone().unwrap_or_else(|| self.scan_recent_for_automations());
        let open = self.apps();
        let mut out: Vec<App> = open.iter().filter(|a| a.has_automations()).cloned().collect();
        let mut keep: Vec<String> = out.iter().map(|a| a.repo().to_string_lossy().into_owned()).collect();
        let saved = self.saved_recent();
        for path in candidates {
            if open.iter().any(|a| a.repo() == Path::new(&path)) || !saved.iter().any(|r| r.path == path) {
                continue;
            }
            match self.get(&path) {
                Ok(app) if app.has_automations() => out.push(app),
                Ok(_) => continue,
                Err(_) => {}
            }
            keep.push(path);
        }
        if known.as_ref() != Some(&keep)
            && let Ok(json) = serde_json::to_string_pretty(&keep)
        {
            let _ = std::fs::write(self.automated_file(), json);
        }
        out
    }

    fn automated_file(&self) -> PathBuf {
        self.data_dir.join("automated.json")
    }

    fn automated_paths(&self) -> Option<Vec<String>> {
        std::fs::read_to_string(self.automated_file()).ok().and_then(|s| serde_json::from_str(&s).ok())
    }

    /// Builds the list once, for a data folder from before it existed.
    fn scan_recent_for_automations(&self) -> Vec<String> {
        self.recent()
            .into_iter()
            .filter(|info| tl_core::ports::ConfigFile::read(&RepoConfigFile::new(self.records.clone()), Path::new(&info.path)).ok().flatten().is_some_and(|c| !c.automations.is_empty()))
            .map(|info| info.path)
            .collect()
    }

    /// Writes every terminal's output to disk, so it shows again after the background service restarts.
    /// Runs an account's sign-in in its own pane, not tied to any feature. The pane is reused while it runs.
    pub fn sign_in_pane(&self, agent: &str, account: &str, cols: u16, rows: u16, restart: bool) -> Result<tl_api::AccountPane, String> {
        use base64::Engine;
        use tl_core::ports::Terminals;
        let cmd = self.usage.sign_in_command(agent, account).map_err(|e| e.to_string())?;
        let pane = format!("{ACCOUNT_PANE}{agent}-{account}");
        if restart {
            self.terminals.close(&pane);
        }
        if !self.terminals.open(&pane, &cmd.dir, Some(&cmd.command), cols, rows).map_err(|e| e.to_string())? {
            let _ = self.terminals.resize(&pane, cols, rows);
            self.terminals.redraw(&pane);
        }
        let snap = self.terminals.snapshot(&pane).ok_or_else(|| t!("The sign-in terminal closed.", "로그인 터미널이 닫혔어요."))?;
        let attached = tl_core::terminal::TermAttached { data: base64::engine::general_purpose::STANDARD.encode(&snap.data), end: snap.end, running: snap.running, exit_code: snap.exit_code, restored: None };
        Ok(tl_api::AccountPane { pane, command: cmd.command, attached })
    }

    pub fn close_sign_in(&self, agent: &str, account: &str) {
        tl_core::ports::Terminals::close(self.terminals.as_ref(), &format!("{ACCOUNT_PANE}{agent}-{account}"));
    }

    /// The terminals, for a pane that belongs to an account sign-in; feature panes can't be reached this way.
    pub fn account_pane(&self, pane: &str) -> Result<&tl_checks::PtyTerminals, String> {
        if pane.starts_with(ACCOUNT_PANE) { Ok(self.terminals.as_ref()) } else { Err("not a sign-in terminal".into()) }
    }

    pub fn term_agent_report(&self, pane: &str, agent: &str, call: &tl_core::term_agent::HookCall) -> Result<(), String> {
        let call = tl_core::term_agent::HookCall {
            prompt: call.prompt.as_deref().map(|p| self.redactor.mask(p)),
            message: call.message.as_deref().map(|m| self.redactor.mask(m)),
            ..call.clone()
        };
        if let Some(change) = self.term_agents.report(pane, agent, &call, SystemClock.now_ms())? {
            if let Some(s) = change.status.as_ref().filter(|_| change.calls_you && self.clients.load(std::sync::atomic::Ordering::Relaxed) == 0) {
                let (title, body) = crate::term_agents::notice(s, agent_label(&s.agent));
                crate::notify::post_text(&title, &body);
            }
            let msg = ServerMessage::Event { event: DaemonEvent::TermAgent { pane: change.pane, status: change.status } };
            if let Ok(line) = serde_json::to_string(&msg) {
                let _ = self.events.send(line);
            }
        }
        Ok(())
    }

    pub fn term_agents_list(&self) -> Vec<tl_core::term_agent::TermAgentStatus> {
        use tl_core::ports::Terminals;
        let running = self.terminals.activity().into_iter().map(|a| a.pane).collect();
        self.term_agents.list(&running)
    }

    pub fn term_layout_changed(&self, repo: &str, id: &tl_core::FeatureId) {
        let msg = ServerMessage::Event { event: DaemonEvent::TermLayout { repo: repo.to_string(), id: id.as_str().to_string() } };
        if let Ok(line) = serde_json::to_string(&msg) {
            let _ = self.events.send(line);
        }
    }

    pub fn save_terminals(&self) {
        tl_core::ports::Terminals::flush(self.terminals.as_ref());
    }

    /// Stops preview servers and other commands, with everything they started, before the background service exits.
    pub fn stop_processes(&self) {
        self.processes.stop_all();
    }

    /// Looks at a repository's folder without opening it or remembering it.
    pub fn check(path: &str) -> tl_api::RepoHealth {
        use tl_api::{RepoHealth, RepoState};
        let gone = |state| RepoHealth { state, head: None, history: false };
        if !Path::new(path).is_dir() {
            return gone(RepoState::Missing);
        }
        let Ok(root) = tl_git::repo_root(Path::new(path)) else { return gone(RepoState::NotRepo) };
        let root = PathBuf::from(root);
        if tl_core::ports::Vcs::head(&GitCli, &root).is_err() {
            return gone(RepoState::NoCommits);
        }
        RepoHealth { state: RepoState::Ready, head: tl_git::head_label(&root), history: tl_git::has_history(&root) }
    }

    pub fn open(&self, path: &str) -> Result<(App, RepoInfo), String> {
        match Self::check(path).state {
            tl_api::RepoState::Missing => return Err(t!("That folder is gone. It was moved or deleted.", "그 폴더가 없어요. 옮겨졌거나 지워졌어요.")),
            tl_api::RepoState::NotRepo => return Err(t!("That folder isn’t inside a git repository.", "그 폴더는 git 저장소 안에 있지 않아요.")),
            tl_api::RepoState::NoCommits => {
                return Err(t!("This repository has no commits yet. Make a first commit, then open it again.", "이 저장소에는 아직 커밋이 없어요. 첫 커밋을 만든 뒤 다시 열어 주세요."));
            }
            tl_api::RepoState::Ready => {}
        }
        let root = PathBuf::from(tl_git::repo_root(Path::new(path)).map_err(|e| e.to_string())?);
        let app = self.app_for(&root)?;
        let info = RepoInfo {
            name: root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            branch: tl_git::head_label(&root).unwrap_or_default(),
            path: root.to_string_lossy().into_owned(),
        };
        self.remember(&info);
        Ok((app, info))
    }

    pub fn apps(&self) -> Vec<App> {
        self.apps.lock().map(|a| a.values().cloned().collect()).unwrap_or_default()
    }

    pub fn processes(&self) -> &tl_checks::ShellProcesses {
        &self.processes
    }

    pub fn running(&self) -> usize {
        self.apps.lock().map(|a| a.values().map(|app| app.running_runs() + app.running_map_runs()).sum()).unwrap_or(0)
    }

    pub fn get(&self, path: &str) -> Result<App, String> {
        if let Some(app) = self.apps.lock().ok().and_then(|a| a.get(Path::new(path)).cloned()) {
            return Ok(app);
        }
        self.open(path).map(|(app, _)| app)
    }

    fn db_file(&self, root: &Path) -> PathBuf {
        let mut h = DefaultHasher::new();
        root.hash(&mut h);
        self.data_dir.join("repos").join(format!("{:016x}.db", h.finish()))
    }

    /// Opens a repository whose folder moved, carrying its features and history over from where it was.
    pub fn relocate(&self, from: &str, to: &str) -> Result<RepoInfo, String> {
        if Self::check(to).state == tl_api::RepoState::Ready
            && let Ok(root) = tl_git::repo_root(Path::new(to))
        {
            let (old, new) = (self.db_file(Path::new(from)), self.db_file(Path::new(&root)));
            if old != new && old.exists() && !new.exists() {
                if let Ok(mut apps) = self.apps.lock() {
                    apps.remove(Path::new(from));
                }
                for suffix in ["", "-wal", "-shm"] {
                    let (a, b) = (PathBuf::from(format!("{}{suffix}", old.display())), PathBuf::from(format!("{}{suffix}", new.display())));
                    if a.exists() {
                        std::fs::rename(&a, &b).map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        if let Ok(root) = tl_git::repo_root(Path::new(to)) {
            tl_core::ports::Records::moved(self.records.as_ref(), Path::new(from), Path::new(&root));
            self.vault.moved(Path::new(from), Path::new(&root));
        }
        let (_, info) = self.open(to)?;
        self.forget(from);
        Ok(info)
    }

    fn forget(&self, path: &str) {
        let list: Vec<RepoInfo> = self.saved_recent().into_iter().filter(|r| r.path != path).collect();
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            let _ = std::fs::write(self.recent_file(), json);
        }
    }

    fn app_for(&self, root: &Path) -> Result<App, String> {
        let mut apps = self.apps.lock().map_err(|_| "state lock poisoned".to_string())?;
        if let Some(app) = apps.get(root) {
            return Ok(app.clone());
        }
        let db = self.db_file(root);
        let store = SqliteEventStore::open(&db).map_err(|e| e.to_string())?;
        let ports = Ports {
            store: Arc::new(store),
            records: self.records.clone(),
            capture: self.capture.clone(),
            specs: Arc::new(RepoSpecFiles::new(self.records.clone())),
            vcs: Arc::new(GitCli),
            clock: Arc::new(SystemClock),
            agents: self.agents.clone(),
            checks: Arc::new(tl_checks::ShellChecks),
            prs: Arc::new(tl_integrations::Hosts::system()),
            project: Arc::new(tl_project::LocalProject::new(self.records.clone())),
            config: Arc::new(RepoConfigFile::new(self.records.clone())),
            designs: Arc::new(RepoDesignFiles),
            captures: Arc::new(tl_project::ChromeCaptures::new(&self.data_dir).with_camera(Arc::new(tl_browser::HeadlessCamera::default()))),
            systems: Arc::new(tl_project::LocalDesignSystems::new(self.records.clone())),
            processes: self.processes.clone(),
            issues: Arc::new(tl_project::Trackers),
            maps: Arc::new(tl_project::LocalMaps::new(self.records.clone())),
            runs: Arc::new(tl_project::LocalRuns),
            docs: Arc::new(tl_project::LocalDocs::new(self.records.clone())),
            files: Arc::new(tl_project::LocalFiles::default()),
            passages: self.passages.clone(),
            deployer: Arc::new(tl_deploy::CommandDeployer::default()),
            releases: Arc::new(tl_deploy::LocalReleases),
            terminals: self.terminals.clone(),
            browser: self.browser.clone(),
            vault: self.vault.clone(),
            redactor: self.redactor.clone(),
            usage: self.usage.clone(),
            providers: {
                let data = self.data_dir.clone();
                Arc::new(move || tl_cloud::builtin(&data))
            },
            computer: Arc::new(tl_computer::LocalComputerPrefs),
            probes: self.probes.clone(),
            agent_env: crate::computer_cli::agent_env(&self.data_dir),
        };
        let tx = self.events.clone();
        let repo = root.to_string_lossy().into_owned();
        let publish = Arc::new(move |event: &tl_core::Event| {
            let msg = ServerMessage::Event { event: DaemonEvent::Thread { repo: repo.clone(), event: event.clone() } };
            if let Ok(line) = serde_json::to_string(&msg) {
                let _ = tx.send(line);
            }
        });
        let app = App::new(root, ports, publish).map_err(|e| e.to_string())?;
        app.on_automations(automation_listener(self.events.clone(), root.to_string_lossy().into_owned(), self.clients.clone()));
        let (tx, at) = (self.events.clone(), root.to_string_lossy().into_owned());
        app.on_capture(Arc::new(move || {
            if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event: DaemonEvent::Capture { repo: at.clone() } }) {
                let _ = tx.send(line);
            }
        }));
        let (tx, at) = (self.events.clone(), root.to_string_lossy().into_owned());
        app.on_ci(Arc::new(move |notice| {
            if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event: DaemonEvent::Ci { repo: at.clone(), notice } }) {
                let _ = tx.send(line);
            }
        }));
        let (tx, at, clients) = (self.events.clone(), root.to_string_lossy().into_owned(), self.clients.clone());
        app.on_report(Arc::new(move |prepared| {
            if clients.load(std::sync::atomic::Ordering::Relaxed) == 0 {
                let (title, body) = crate::report::notice(&at, prepared);
                crate::notify::post_text(&title, &body);
            }
            if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event: DaemonEvent::Report { repo: at.clone(), from_ms: prepared.from_ms, to_ms: prepared.to_ms } }) {
                let _ = tx.send(line);
            }
        }));
        app.set_cli(self.cli.clone());
        app.set_parallel_agents(self.machine.prefs().parallel_agents as usize);
        if let Err(e) = app.close_unowned_runs() {
            eprintln!("threadline-daemon: could not close runs left open in {}: {e}", root.display());
        }
        app.start_ready_workers();
        app.clean_storage_soon();
        if let Err(e) = app.arm_paused_runs() {
            eprintln!("threadline-daemon: could not set up paused runs in {}: {e}", root.display());
        }
        app.arm_cloud();
        app.learn_secrets(root);
        apps.insert(root.to_path_buf(), app.clone());
        Ok(app)
    }

    /// Names of every repository this Mac has opened, so crash reports can leave them out.
    pub fn maps(&self) -> tl_project::LocalMaps {
        tl_project::LocalMaps::new(self.records.clone())
    }

    pub fn repo_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.saved_recent().into_iter().map(|r| r.name).collect();
        if let Ok(apps) = self.apps.lock() {
            names.extend(apps.keys().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()));
        }
        names.sort();
        names.dedup();
        names
    }

    fn recent_file(&self) -> PathBuf {
        self.data_dir.join("recent.json")
    }

    /// The recent list as saved, without looking into the folders.
    pub fn saved_recent(&self) -> Vec<RepoInfo> {
        std::fs::read_to_string(self.recent_file()).ok().and_then(|s| serde_json::from_str::<Vec<RepoInfo>>(&s).ok()).unwrap_or_default()
    }

    pub fn recent(&self) -> Vec<RepoInfo> {
        self.saved_recent()
            .into_iter()
            .filter(|r| tl_core::remote::split_key(&r.path).is_some() || Path::new(&r.path).join(".git").exists())
            .collect()
    }

    pub fn remember(&self, info: &RepoInfo) {
        let mut list = self.recent();
        list.retain(|r| r.path != info.path);
        list.insert(0, info.clone());
        list.truncate(8);
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            let _ = std::fs::write(self.recent_file(), json);
        }
    }
}

const NEARBY_MAX: usize = 60;

/// Repositories next to `path`, newest work first. Worktrees, whose `.git` is a file, are left out.
pub fn nearby(path: &str) -> Vec<RepoInfo> {
    if tl_core::remote::split_key(path).is_some() {
        return Vec::new();
    }
    let own = Path::new(path);
    let Some(parent) = own.parent().filter(|p| p.parent().is_some()) else { return Vec::new() };
    let at_home = std::env::var_os("HOME").is_some_and(|h| Path::new(&h) == parent);
    let Ok(entries) = std::fs::read_dir(parent) else { return Vec::new() };
    let mut found: Vec<(std::time::SystemTime, RepoInfo)> = entries
        .flatten()
        .filter_map(|e| {
            let (dir, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            // macOS asks for permission when these are looked into, and nobody asked for that here.
            let guarded = at_home && matches!(name.as_str(), "Desktop" | "Documents" | "Downloads" | "Library" | "Movies" | "Music" | "Pictures");
            if name.starts_with('.') || guarded || dir == own {
                return None;
            }
            let git = dir.join(".git");
            let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
            let touched = ["index", "HEAD"].iter().filter_map(|f| git.join(f).metadata().ok()?.modified().ok()).max()?;
            let branch = head.trim().strip_prefix("ref: refs/heads/").unwrap_or_default().to_string();
            Some((touched, RepoInfo { path: dir.to_string_lossy().into_owned(), name, branch }))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    found.into_iter().take(NEARBY_MAX).map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tl_api::RepoState;

    #[test]
    fn repositories_next_to_one_are_found_without_worktrees_and_plain_folders() {
        let dir = std::env::temp_dir().join(format!("tl-daemon-nearby-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for name in ["api", "web", "app"] {
            std::fs::create_dir_all(dir.join(name).join(".git")).expect("dir");
            std::fs::write(dir.join(name).join(".git/HEAD"), "ref: refs/heads/feat/x\n").expect("head");
        }
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(dir.join("app/.git/HEAD")).and_then(|f| f.set_modified(old)).expect("older");
        std::fs::create_dir_all(dir.join("notes")).expect("plain folder");
        std::fs::create_dir_all(dir.join("web-worktree")).expect("worktree");
        std::fs::write(dir.join("web-worktree/.git"), "gitdir: ../web/.git/worktrees/x\n").expect("link");
        let found = nearby(&dir.join("api").to_string_lossy());
        assert_eq!(found.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["web", "app"]);
        assert_eq!(found[0].branch, "feat/x");
        assert!(nearby("ssh://box/srv/api").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_moved_folder_is_told_apart_from_a_plain_one() {
        let dir = std::env::temp_dir().join(format!("tl-daemon-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Repos::check(&dir.to_string_lossy()).state, RepoState::Missing);
        std::fs::create_dir_all(&dir).expect("dir");
        assert_eq!(Repos::check(&dir.to_string_lossy()).state, RepoState::NotRepo);
        std::fs::write(dir.join("a.txt"), "a\n").expect("write");
        tl_git::start_repo(&dir).expect("starts");
        let health = Repos::check(&dir.to_string_lossy());
        assert_eq!(health.state, RepoState::Ready);
        assert_eq!(health.head.as_deref(), Some("main"));
        assert!(!health.history);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
