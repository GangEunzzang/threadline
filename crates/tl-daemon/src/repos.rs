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
use tl_store::{RepoConfigFile, RepoDesignFiles, RepoSpecFiles, SqliteEventStore};
use tokio::sync::broadcast;

const ACCOUNT_PANE: &str = "account-sign-in-";

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
    }
}

fn term_sink(tx: broadcast::Sender<String>) -> tl_checks::TermSink {
    use base64::Engine;
    Arc::new(move |out: tl_core::ports::TermOutput| {
        let event = match out {
            tl_core::ports::TermOutput::Data { pane, at, bytes } => DaemonEvent::TermData { pane, at, data: base64::engine::general_purpose::STANDARD.encode(bytes) },
            tl_core::ports::TermOutput::Exit { pane, code } => DaemonEvent::TermExit { pane, code },
        };
        if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event }) {
            let _ = tx.send(line);
        }
    })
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
    terminals: Arc<tl_checks::PtyTerminals>,
}

impl Repos {
    pub fn new(data_dir: PathBuf) -> Self {
        let (events, _) = broadcast::channel(4096);
        let machine = Arc::new(crate::machine::Machine::load(&data_dir));
        let claude = Arc::new(tl_agents::ClaudeSetup::new(data_dir.join("agent-tools")));
        claude.set(machine.prefs().user_tools);
        let terminals = Arc::new(tl_checks::PtyTerminals::saving_to(term_sink(events.clone()), data_dir.join("terminals")));
        claude.set_allow_user_mcp(machine.prefs().allow_user_mcp);
        let clis = Arc::new(crate::agents::Agents::load(&data_dir, claude.clone()));
        let agents = clis.list.clone();
        let plugins = crate::plugins::Plugins::load(&data_dir, crate::server::socket_path(&data_dir), events.clone());
        let accounts = Arc::new(tl_agents::LocalAccounts::new(&data_dir));
        Self {
            clis,
            plugins,
            data_dir,
            apps: Mutex::new(HashMap::new()),
            events,
            started_ms: SystemClock.now_ms(),
            processes: Arc::new(tl_checks::ShellProcesses::default()),
            usage: Arc::new(tl_app::usage::UsageBook::with_accounts(tl_agents::builtin(claude.clone()), Arc::new(SystemClock), accounts)),
            agents,
            machine,
            claude,
            terminals,
        }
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

    pub fn save_terminals(&self) {
        tl_core::ports::Terminals::flush(self.terminals.as_ref());
    }

    pub fn open(&self, path: &str) -> Result<(App, RepoInfo), String> {
        let root = tl_git::repo_root(Path::new(path))
            .map_err(|_| t!("That folder isn’t inside a git repository.", "그 폴더는 git 저장소 안에 있지 않아요."))?;
        let root = PathBuf::from(root);
        if tl_core::ports::Vcs::head(&GitCli, &root).is_err() {
            return Err(t!("This repository has no commits yet. Make a first commit, then open it again.", "이 저장소에는 아직 커밋이 없어요. 첫 커밋을 만든 뒤 다시 열어 주세요."));
        }
        let app = self.app_for(&root)?;
        let info = RepoInfo {
            name: root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            branch: tl_git::current_branch(&root).unwrap_or_else(|_| "HEAD".into()),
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

    fn app_for(&self, root: &Path) -> Result<App, String> {
        let mut apps = self.apps.lock().map_err(|_| "state lock poisoned".to_string())?;
        if let Some(app) = apps.get(root) {
            return Ok(app.clone());
        }
        let mut h = DefaultHasher::new();
        root.hash(&mut h);
        let db = self.data_dir.join("repos").join(format!("{:016x}.db", h.finish()));
        let store = SqliteEventStore::open(&db).map_err(|e| e.to_string())?;
        let ports = Ports {
            store: Arc::new(store),
            specs: Arc::new(RepoSpecFiles),
            vcs: Arc::new(GitCli),
            clock: Arc::new(SystemClock),
            agents: self.agents.clone(),
            checks: Arc::new(tl_checks::ShellChecks),
            prs: Arc::new(tl_git::GhCli),
            project: Arc::new(tl_project::LocalProject),
            config: Arc::new(RepoConfigFile),
            designs: Arc::new(RepoDesignFiles),
            captures: Arc::new(tl_project::ChromeCaptures::new(&self.data_dir)),
            systems: Arc::new(tl_project::LocalDesignSystems),
            processes: self.processes.clone(),
            issues: Arc::new(tl_project::Trackers),
            maps: Arc::new(tl_project::LocalMaps),
            runs: Arc::new(tl_project::LocalRuns),
            docs: Arc::new(tl_project::LocalDocs),
            files: Arc::new(tl_project::LocalFiles::default()),
            deployer: Arc::new(tl_deploy::CommandDeployer::default()),
            releases: Arc::new(tl_deploy::LocalReleases),
            terminals: self.terminals.clone(),
            usage: self.usage.clone(),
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
        if let Err(e) = app.close_unowned_runs() {
            eprintln!("threadline-daemon: could not close runs left open in {}: {e}", root.display());
        }
        if let Err(e) = app.arm_paused_runs() {
            eprintln!("threadline-daemon: could not set up paused runs in {}: {e}", root.display());
        }
        apps.insert(root.to_path_buf(), app.clone());
        Ok(app)
    }

    /// Names of every repository this Mac has opened, so crash reports can leave them out.
    pub fn repo_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.recent().into_iter().map(|r| r.name).collect();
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

    pub fn recent(&self) -> Vec<RepoInfo> {
        std::fs::read_to_string(self.recent_file())
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<RepoInfo>>(&s).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|r| Path::new(&r.path).join(".git").exists())
            .collect()
    }

    fn remember(&self, info: &RepoInfo) {
        let mut list = self.recent();
        list.retain(|r| r.path != info.path);
        list.insert(0, info.clone());
        list.truncate(8);
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            let _ = std::fs::write(self.recent_file(), json);
        }
    }
}
