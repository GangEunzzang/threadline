use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tl_api::{DaemonEvent, ServerMessage};
use tl_core::plugin::{check_panel, PluginManifest, PluginPanelView, PluginState, PluginView, UiNode, MANIFEST};
use tl_core::{t, FeatureId};
use tokio::sync::{broadcast, mpsc};

const LOG_LINES: usize = 40;
const HELLO_WAIT: Duration = Duration::from_secs(15);
const RESTARTS: u32 = 3;

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    folder: PathBuf,
    enabled: bool,
}

struct Slot {
    manifest: PluginManifest,
    folder: PathBuf,
    enabled: bool,
    state: PluginState,
    error: Option<String>,
    token: Option<String>,
    child: Option<Child>,
    /// Bumped on every start, so a watcher of an old process leaves the new one alone.
    generation: u64,
    restarts: u32,
    panel: Vec<UiNode>,
    panel_ms: Option<i64>,
    log: Arc<Mutex<Vec<String>>>,
    conn: Option<mpsc::UnboundedSender<String>>,
}

/// Plugins run as child processes of the daemon and talk to it over its socket, scoped by a token.
pub struct Plugins {
    file: PathBuf,
    home: PathBuf,
    socket: PathBuf,
    slots: Mutex<BTreeMap<String, Slot>>,
    events: broadcast::Sender<String>,
    me: Mutex<Weak<Plugins>>,
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn token() -> String {
    let mut bytes = [0u8; 24];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn read_manifest(folder: &Path) -> Result<PluginManifest, String> {
    let text = std::fs::read_to_string(folder.join(MANIFEST)).map_err(|_| t!("No {MANIFEST} in that folder.", "그 폴더에 {MANIFEST}이(가) 없어요."))?;
    PluginManifest::parse(&text)
}

impl Plugins {
    pub fn load(data_dir: &Path, socket: PathBuf, events: broadcast::Sender<String>) -> Arc<Self> {
        let file = data_dir.join("plugins.json");
        let entries: Vec<Entry> = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut slots = BTreeMap::new();
        for e in entries {
            match read_manifest(&e.folder) {
                Ok(manifest) => {
                    slots.insert(manifest.id.clone(), Slot::new(manifest, e.folder, e.enabled));
                }
                Err(err) => eprintln!("threadline-daemon: plugin in {} skipped: {err}", e.folder.display()),
            }
        }
        let plugins = Arc::new(Self { file, home: data_dir.join("plugins"), socket, slots: Mutex::new(slots), events, me: Mutex::new(Weak::new()) });
        if let Ok(mut me) = plugins.me.lock() {
            *me = Arc::downgrade(&plugins);
        }
        let ids: Vec<String> = plugins.slots.lock().map(|s| s.iter().filter(|(_, v)| v.enabled).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
        for id in ids {
            plugins.start(&id);
        }
        plugins
    }

    fn changed(&self) {
        if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event: DaemonEvent::Plugins }) {
            let _ = self.events.send(line);
        }
    }

    fn save(&self) {
        let entries: Vec<Entry> = self.slots.lock().map(|s| s.values().map(|v| Entry { folder: v.folder.clone(), enabled: v.enabled }).collect()).unwrap_or_default();
        if let Ok(json) = serde_json::to_string_pretty(&entries) {
            let _ = std::fs::write(&self.file, json);
        }
    }

    pub fn list(&self) -> Vec<PluginView> {
        self.slots.lock().map(|s| s.values().map(Slot::view).collect()).unwrap_or_default()
    }

    fn one(&self, id: &str) -> Result<PluginView, String> {
        self.slots.lock().ok().and_then(|s| s.get(id).map(Slot::view)).ok_or_else(|| t!("No plugin {id}.", "{id} 플러그인이 없어요."))
    }

    pub fn add(&self, folder: &Path) -> Result<PluginView, String> {
        let folder = std::fs::canonicalize(folder).map_err(|_| t!("That folder doesn't exist.", "그 폴더가 없어요."))?;
        let manifest = read_manifest(&folder)?;
        let id = manifest.id.clone();
        {
            let mut slots = self.slots.lock().map_err(|_| "plugins lock")?;
            if slots.contains_key(&id) {
                return Err(t!("{id} is already added.", "{id}은(는) 이미 추가돼 있어요."));
            }
            slots.insert(id.clone(), Slot::new(manifest, folder, false));
        }
        self.save();
        self.changed();
        self.one(&id)
    }

    /// Writes the example plugin into the app data folder and adds it.
    pub fn add_example(&self) -> Result<PluginView, String> {
        let dir = self.home.join("feature-pulse");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (name, text) in EXAMPLE {
            std::fs::write(dir.join(name), text).map_err(|e| e.to_string())?;
        }
        if self.slots.lock().map(|s| s.contains_key("feature-pulse")).unwrap_or(false) {
            return self.one("feature-pulse");
        }
        self.add(&dir)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<PluginView, String> {
        {
            let mut slots = self.slots.lock().map_err(|_| "plugins lock")?;
            let slot = slots.get_mut(id).ok_or_else(|| t!("No plugin {id}.", "{id} 플러그인이 없어요."))?;
            slot.enabled = enabled;
            slot.restarts = 0;
            if !enabled {
                slot.stop();
            }
        }
        if enabled {
            self.start(id);
        }
        self.save();
        self.changed();
        self.one(id)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let slot = self.slots.lock().map_err(|_| "plugins lock")?.remove(id);
        let Some(mut slot) = slot else { return Err(t!("No plugin {id}.", "{id} 플러그인이 없어요.")) };
        slot.stop();
        if slot.folder.starts_with(&self.home) {
            let _ = std::fs::remove_dir_all(&slot.folder);
        }
        self.save();
        self.changed();
        Ok(())
    }

    fn start(&self, id: &str) {
        let Ok(mut slots) = self.slots.lock() else { return };
        let Some(slot) = slots.get_mut(id) else { return };
        slot.stop();
        if let Ok(manifest) = read_manifest(&slot.folder) {
            slot.manifest = manifest;
        }
        let token = token();
        let spawned = Command::new(&slot.manifest.command)
            .args(&slot.manifest.args)
            .current_dir(&slot.folder)
            .env("THREADLINE_SOCKET", &self.socket)
            .env("THREADLINE_PLUGIN_TOKEN", &token)
            .env("THREADLINE_PLUGIN_ID", id)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        slot.generation += 1;
        let generation = slot.generation;
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => {
                slot.state = PluginState::Failed;
                slot.error = Some(t!("Couldn't start {}: {e}", "{}을(를) 시작하지 못했어요: {e}", slot.manifest.command));
                drop(slots);
                self.changed();
                return;
            }
        };
        for out in [child.stdout.take().map(|o| Box::new(o) as Box<dyn Read + Send>), child.stderr.take().map(|e| Box::new(e) as Box<dyn Read + Send>)].into_iter().flatten() {
            let log = slot.log.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Ok(mut l) = log.lock() {
                        l.push(line);
                        let extra = l.len().saturating_sub(LOG_LINES);
                        l.drain(..extra);
                    }
                }
            });
        }
        slot.child = Some(child);
        slot.token = Some(token);
        slot.state = PluginState::Starting;
        slot.error = None;
        drop(slots);
        self.changed();
        self.watch(id.to_string(), generation);
    }

    /// Notices when the plugin exits or never says hello, and starts it again a few times.
    fn watch(&self, id: String, generation: u64) {
        let me = self.me.lock().map(|m| m.clone()).unwrap_or_default();
        std::thread::spawn(move || {
            let started = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(250));
                let Some(plugins) = me.upgrade() else { return };
                let mut restart = false;
                {
                    let Ok(mut slots) = plugins.slots.lock() else { return };
                    let Some(slot) = slots.get_mut(&id) else { return };
                    if slot.generation != generation || slot.child.is_none() {
                        return;
                    }
                    let exited = slot.child.as_mut().and_then(|c| c.try_wait().ok().flatten());
                    if let Some(status) = exited {
                        slot.child = None;
                        slot.token = None;
                        slot.conn = None;
                        slot.state = PluginState::Failed;
                        let tail = slot.log.lock().map(|l| l.last().cloned().unwrap_or_default()).unwrap_or_default();
                        slot.error = Some(match status.code() {
                            Some(code) => t!("It exited with code {code}. {tail}", "종료 코드 {code}(으)로 끝났어요. {tail}"),
                            None => t!("It was stopped. {tail}", "중지됐어요. {tail}"),
                        });
                        restart = slot.enabled && slot.restarts < RESTARTS;
                        if restart {
                            slot.restarts += 1;
                        }
                    } else if slot.state == PluginState::Starting && started.elapsed() > HELLO_WAIT {
                        slot.stop();
                        slot.state = PluginState::Failed;
                        slot.error = Some(t!("It didn't connect within 15 seconds.", "15초 안에 연결하지 않았어요."));
                    } else {
                        continue;
                    }
                }
                plugins.changed();
                if restart {
                    std::thread::sleep(Duration::from_secs(2));
                    plugins.start(&id);
                }
                return;
            }
        });
    }

    /// The plugin a token belongs to, which marks it running.
    pub fn hello(&self, token: &str, conn: mpsc::UnboundedSender<String>) -> Option<PluginManifest> {
        let manifest = {
            let mut slots = self.slots.lock().ok()?;
            let slot = slots.values_mut().find(|s| s.token.as_deref() == Some(token) && !token.is_empty())?;
            slot.state = PluginState::Running;
            slot.error = None;
            slot.conn = Some(conn);
            slot.manifest.clone()
        };
        self.changed();
        Some(manifest)
    }

    pub fn disconnected(&self, id: &str) {
        if let Ok(mut slots) = self.slots.lock()
            && let Some(slot) = slots.get_mut(id)
        {
            slot.conn = None;
        }
    }

    pub fn set_panel(&self, id: &str, nodes: Vec<UiNode>) -> Result<(), String> {
        {
            let mut slots = self.slots.lock().map_err(|_| "plugins lock")?;
            let slot = slots.get_mut(id).ok_or("unknown plugin")?;
            if slot.manifest.panel.is_none() {
                return Err("the manifest declares no panel".into());
            }
            check_panel(&nodes, &slot.manifest)?;
            slot.panel = nodes;
            slot.panel_ms = Some(now_ms());
        }
        self.changed();
        Ok(())
    }

    pub fn run(&self, id: &str, command: &str, repo: Option<String>, feature: Option<FeatureId>) -> Result<(), String> {
        let slots = self.slots.lock().map_err(|_| "plugins lock")?;
        let slot = slots.get(id).ok_or_else(|| t!("No plugin {id}.", "{id} 플러그인이 없어요."))?;
        if !slot.manifest.commands.iter().any(|c| c.id == command) {
            return Err(t!("{} has no command {command}.", "{}에는 {command} 명령이 없어요.", slot.manifest.name));
        }
        let conn = slot.conn.as_ref().ok_or_else(|| t!("{} isn't running.", "{}이(가) 실행 중이 아니에요.", slot.manifest.name))?;
        let line = serde_json::to_string(&ServerMessage::Event { event: DaemonEvent::PluginCommand { command: command.into(), repo, feature } }).map_err(|e| e.to_string())?;
        conn.send(line).map_err(|_| t!("{} isn't running.", "{}이(가) 실행 중이 아니에요.", slot.manifest.name))
    }

    pub fn stop_all(&self) {
        if let Ok(mut slots) = self.slots.lock() {
            for slot in slots.values_mut() {
                slot.stop();
            }
        }
    }
}

impl Slot {
    fn new(manifest: PluginManifest, folder: PathBuf, enabled: bool) -> Self {
        Self {
            manifest,
            folder,
            enabled,
            state: PluginState::Off,
            error: None,
            token: None,
            child: None,
            generation: 0,
            restarts: 0,
            panel: Vec::new(),
            panel_ms: None,
            log: Arc::default(),
            conn: None,
        }
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.token = None;
        self.conn = None;
        self.state = PluginState::Off;
        self.generation += 1;
    }

    fn view(&self) -> PluginView {
        PluginView {
            manifest: self.manifest.clone(),
            folder: self.folder.to_string_lossy().into_owned(),
            enabled: self.enabled,
            state: self.state,
            error: self.error.clone(),
            permission_labels: self.manifest.permissions.iter().map(|p| p.label()).collect(),
            panel: self.manifest.panel.as_ref().map(|p| PluginPanelView { title: p.title.clone(), nodes: self.panel.clone(), updated_ms: self.panel_ms }),
            log: self.log.lock().map(|l| l.join("\n")).unwrap_or_default(),
        }
    }
}

const EXAMPLE: [(&str, &str); 3] = [
    ("threadline-plugin.json", include_str!("../../../examples/plugins/feature-pulse/threadline-plugin.json")),
    ("index.mjs", include_str!("../../../examples/plugins/feature-pulse/index.mjs")),
    ("README.md", include_str!("../../../examples/plugins/feature-pulse/README.md")),
];
