//! SSH hosts: a Threadline service runs on each host under the person's account, and this
//! service reaches it over a Unix socket forwarded by `ssh -L`. Requests for `ssh://` repositories
//! are passed through, and the host's events come back with their paths turned into `ssh://` keys.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_api::{DaemonEvent, ServerMessage};
use tl_core::ports::Vault;
use tl_core::remote::{self, HostAgent, HostState, HostView, HostsView, SshConfigHost};
use tl_core::t;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::OwnedWriteHalf;
use tokio::net::UnixStream;
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, oneshot, Notify};

const REMOTE_DIR: &str = ".threadline";
const PING_EVERY: Duration = Duration::from_secs(5);
const PING_LIMIT: Duration = Duration::from_secs(8);

type Pending = Mutex<HashMap<u64, oneshot::Sender<(bool, Value)>>>;

struct Link {
    alias: String,
    view: Mutex<HostView>,
    writer: tokio::sync::Mutex<Option<OwnedWriteHalf>>,
    pending: Pending,
    next: AtomicU64,
    roots: Mutex<Vec<String>>,
    wanted: AtomicBool,
    wake: Notify,
    tunnel: tokio::sync::Mutex<Option<Child>>,
    /// Preview ports forwarded from the host: its port → (this Mac's port, the `ssh -L` doing it).
    ports: tokio::sync::Mutex<HashMap<u16, (u16, Child)>>,
    /// Repositories (`ssh://` keys) whose secrets were lent to the host on this connection.
    lent: Mutex<HashSet<String>>,
}

pub struct Remotes {
    data_dir: PathBuf,
    events: broadcast::Sender<String>,
    links: Mutex<HashMap<String, Arc<Link>>>,
    /// This Mac's keychain, 1Password and Doppler: a host repository's secrets are read here and lent to the host.
    vault: Arc<dyn Vault>,
    runtime: tokio::runtime::Handle,
}

fn ssh_config_file() -> Option<PathBuf> {
    std::env::var_os("THREADLINE_SSH_CONFIG").map(PathBuf::from)
}

fn ssh_config() -> Vec<SshConfigHost> {
    let file = ssh_config_file().or_else(|| dirs::home_dir().map(|h| h.join(".ssh").join("config")));
    file.and_then(|f| std::fs::read_to_string(f).ok()).map(|text| remote::parse_ssh_config(&text)).unwrap_or_default()
}

fn ssh(alias: &str) -> Command {
    let mut cmd = Command::new("ssh");
    if let Some(file) = ssh_config_file() {
        cmd.arg("-F").arg(file);
    }
    cmd.args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "StrictHostKeyChecking=accept-new", "-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=3"]);
    cmd.arg(alias);
    cmd.stdin(std::process::Stdio::null()).kill_on_drop(true);
    cmd
}

/// What went wrong in words, and whether trying again by itself can help.
pub fn explain(stderr: &str) -> (String, bool) {
    let text = stderr.trim();
    if text.contains("Permission denied") {
        return (t!("Key rejected. Add your key to the host or to ssh-agent, then connect again.", "키가 거부됐어요. 호스트나 ssh-agent에 키를 추가한 뒤 다시 연결해 주세요."), false);
    }
    if text.contains("Host key verification failed") || text.contains("IDENTIFICATION HAS CHANGED") {
        return (t!("The host's key changed. Check it, update known_hosts, then connect again.", "호스트 키가 바뀌었어요. 확인하고 known_hosts를 고친 뒤 다시 연결해 주세요."), false);
    }
    if text.contains("Could not resolve hostname") {
        return (t!("Couldn't find the host. Check the address or your network.", "호스트를 찾지 못했어요. 주소나 네트워크를 확인해 주세요."), true);
    }
    if text.contains("Connection refused") {
        return (t!("The host refused the connection. Is SSH running there?", "호스트가 연결을 거부했어요. SSH가 켜져 있는지 확인해 주세요."), true);
    }
    if text.contains("timed out") || text.contains("No route to host") || text.contains("Network is unreachable") {
        return (t!("Can't reach the host right now.", "지금은 호스트에 닿지 않아요."), true);
    }
    let last = text.lines().rev().find(|l| !l.trim().is_empty() && !l.starts_with("Warning:")).unwrap_or("").trim();
    if last.is_empty() {
        (t!("The SSH connection closed.", "SSH 연결이 끊겼어요."), true)
    } else {
        (last.to_string(), true)
    }
}

struct Connection {
    reader: tokio::task::JoinHandle<()>,
    closed: oneshot::Receiver<()>,
}

struct Failure {
    message: String,
    retry: bool,
}

impl Failure {
    fn new(message: String, retry: bool) -> Self {
        Self { message, retry }
    }
}

async fn run_ssh(alias: &str, script: &str, input: Option<Vec<u8>>, limit: Duration) -> Result<String, Failure> {
    let mut cmd = ssh(alias);
    cmd.arg(script).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    if input.is_some() {
        cmd.stdin(std::process::Stdio::piped());
    }
    let mut child = cmd.spawn().map_err(|e| Failure::new(t!("Couldn't start ssh: {e}", "ssh를 시작하지 못했어요: {e}"), false))?;
    if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(&bytes).await.map_err(|e| Failure::new(e.to_string(), true))?;
        drop(stdin);
    }
    let out = tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| Failure::new(t!("Can't reach the host right now.", "지금은 호스트에 닿지 않아요."), true))?
        .map_err(|e| Failure::new(e.to_string(), true))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let (message, retry) = explain(&String::from_utf8_lossy(&out.stderr));
        Err(Failure::new(message, retry))
    }
}

/// The service binary built for the host's system and CPU: this one when they match this Mac, else one shipped next to it.
fn binary_for(platform: (&str, &str)) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if platform == (std::env::consts::OS, std::env::consts::ARCH) {
        return Some(exe);
    }
    bundled(&format!("threadline-daemon-{}-{}", platform.0, platform.1))
}

/// The `threadline` command for the host, so agents running there can use it too.
fn cli_for(platform: (&str, &str)) -> Option<PathBuf> {
    if platform == (std::env::consts::OS, std::env::consts::ARCH) {
        let path = std::env::current_exe().ok()?.parent()?.join("threadline");
        return path.is_file().then_some(path);
    }
    bundled(&format!("threadline-{}-{}", platform.0, platform.1))
}

/// Other systems' binaries live in the app's Resources/linux, since codesign rejects non-Mac files in Contents/MacOS.
fn bundled(name: &str) -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [dir.join(name), dir.join("../Resources/linux").join(name)].into_iter().find(|p| p.is_file())
}

/// Names the installed binary by version and content, so a rebuilt service is installed again.
fn install_name(binary: &Path) -> std::io::Result<String> {
    use std::hash::{Hash, Hasher};
    let bytes = std::fs::read(binary)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    Ok(format!("threadline-daemon-{}-{:012x}", env!("CARGO_PKG_VERSION"), h.finish() & 0xffff_ffff_ffff))
}

struct Probe {
    platform: String,
    home: String,
    installed: Vec<String>,
}

async fn probe(alias: &str) -> Result<Probe, Failure> {
    let out = run_ssh(alias, &format!("uname -sm; printf '%s\\n' \"$HOME\"; ls \"$HOME/{REMOTE_DIR}/bin\" 2>/dev/null; true"), None, Duration::from_secs(20)).await?;
    let mut lines = out.lines();
    let platform = lines.next().unwrap_or_default().trim().to_string();
    let home = lines.next().unwrap_or_default().trim().to_string();
    if home.is_empty() {
        return Err(Failure::new(t!("The host didn't say where its home folder is.", "호스트가 홈 폴더를 알려 주지 않았어요."), false));
    }
    Ok(Probe { platform, home, installed: lines.map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect() })
}

impl Link {
    fn new(alias: &str, address: String) -> Self {
        Self {
            alias: alias.to_string(),
            view: Mutex::new(HostView {
                alias: alias.to_string(),
                address,
                state: HostState::Offline,
                latency_ms: None,
                agents: Vec::new(),
                version: None,
                platform: None,
                home: None,
                error: None,
                attempts: 0,
            }),
            writer: tokio::sync::Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
            roots: Mutex::new(Vec::new()),
            wanted: AtomicBool::new(false),
            wake: Notify::new(),
            tunnel: tokio::sync::Mutex::new(None),
            ports: tokio::sync::Mutex::new(HashMap::new()),
            lent: Mutex::new(HashSet::new()),
        }
    }

    /// The host port a port on this Mac forwards to.
    async fn remote_port(&self, local: u16) -> Option<u16> {
        self.ports.lock().await.iter().find(|(_, (l, _))| *l == local).map(|(r, _)| *r)
    }

    fn view(&self) -> HostView {
        self.view.lock().map(|v| v.clone()).unwrap_or_else(|p| p.into_inner().clone())
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let rx = self.send(json!({ "method": method, "params": params })).await?;
        match tokio::time::timeout(PING_LIMIT, rx).await {
            Ok(Ok((true, v))) => Ok(v),
            Ok(Ok((false, v))) => Err(v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())),
            _ => Err(t!("The host stopped answering.", "호스트가 응답하지 않아요.")),
        }
    }

    async fn send(&self, mut msg: Value) -> Result<oneshot::Receiver<(bool, Value)>, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        msg["id"] = json!(id);
        let (tx, rx) = oneshot::channel();
        if let Ok(mut p) = self.pending.lock() {
            p.insert(id, tx);
        }
        let mut guard = self.writer.lock().await;
        let Some(writer) = guard.as_mut() else {
            self.forget(id);
            return Err(self.not_connected());
        };
        let mut line = msg.to_string();
        line.push('\n');
        if writer.write_all(line.as_bytes()).await.is_err() {
            *guard = None;
            self.forget(id);
            return Err(self.not_connected());
        }
        Ok(rx)
    }

    fn forget(&self, id: u64) {
        if let Ok(mut p) = self.pending.lock() {
            p.remove(&id);
        }
    }

    fn not_connected(&self) -> String {
        match self.view().state {
            HostState::Connecting | HostState::Installing | HostState::Reconnecting => t!("{} is reconnecting. Try again in a moment.", "{}에 다시 연결하는 중이에요. 잠시 뒤 다시 시도해 주세요.", self.alias),
            _ => t!("{} isn't connected. Connect it in Settings → Remote hosts.", "{}에 연결되어 있지 않아요. 설정 → 원격 호스트에서 연결해 주세요.", self.alias),
        }
    }

    fn fail_pending(&self) {
        if let Ok(mut p) = self.pending.lock() {
            for (_, tx) in p.drain() {
                let _ = tx.send((false, Value::String(t!("Lost the connection to the host.", "호스트와 연결이 끊겼어요."))));
            }
        }
    }

    fn roots(&self) -> Vec<String> {
        self.roots.lock().map(|r| r.clone()).unwrap_or_default()
    }

    fn remember_roots(&self, seen: Vec<String>) {
        if let Ok(mut roots) = self.roots.lock() {
            for r in seen {
                if !roots.contains(&r) {
                    roots.push(r);
                }
            }
        }
    }
}

impl Remotes {
    pub fn new(data_dir: PathBuf, events: broadcast::Sender<String>, vault: Arc<dyn Vault>, runtime: tokio::runtime::Handle) -> Arc<Self> {
        let remotes = Arc::new(Self { data_dir, events, links: Mutex::new(HashMap::new()), vault, runtime });
        for alias in remotes.saved() {
            remotes.start(&alias, true);
        }
        remotes
    }

    fn file(&self) -> PathBuf {
        self.data_dir.join("hosts.json")
    }

    fn saved(&self) -> Vec<String> {
        std::fs::read_to_string(self.file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, aliases: &[String]) -> Result<(), String> {
        let text = serde_json::to_string_pretty(aliases).map_err(|e| e.to_string())?;
        std::fs::write(self.file(), text).map_err(|e| e.to_string())
    }

    fn link(&self, alias: &str) -> Option<Arc<Link>> {
        self.links.lock().ok().and_then(|l| l.get(alias).cloned())
    }

    pub fn list(&self) -> HostsView {
        let config = ssh_config();
        let saved = self.saved();
        let hosts = saved.iter().filter_map(|a| self.link(a)).map(|l| l.view()).collect();
        let suggestions = config.into_iter().filter(|h| !saved.contains(&h.alias)).collect();
        HostsView { hosts, suggestions }
    }

    fn publish(&self, link: &Link) {
        let event = DaemonEvent::Host { host: link.view() };
        if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event }) {
            let _ = self.events.send(line);
        }
    }

    fn set(&self, link: &Link, change: impl FnOnce(&mut HostView)) {
        let changed = match link.view.lock() {
            Ok(mut v) => {
                let before = v.clone();
                change(&mut v);
                *v != before
            }
            Err(_) => false,
        };
        if changed {
            self.publish(link);
        }
    }

    pub fn add(self: &Arc<Self>, alias: &str) -> Result<HostView, String> {
        let alias = alias.trim();
        if alias.is_empty() || alias.contains(char::is_whitespace) || alias.starts_with('-') {
            return Err(t!("Type a host name from your SSH config, or user@host.", "SSH 설정의 호스트 이름이나 user@host를 입력해 주세요."));
        }
        let mut saved = self.saved();
        if !saved.iter().any(|a| a == alias) {
            saved.push(alias.to_string());
            self.save(&saved)?;
        }
        Ok(self.start(alias, true))
    }

    /// The `ssh` tunnels would outlive this process, so they're ended before it exits.
    pub fn shutdown(&self) {
        let links: Vec<Arc<Link>> = self.links.lock().map(|l| l.values().cloned().collect()).unwrap_or_default();
        for link in links {
            link.wanted.store(false, Ordering::SeqCst);
            if let Ok(mut tunnel) = link.tunnel.try_lock()
                && let Some(child) = tunnel.as_mut()
            {
                let _ = child.start_kill();
            }
            if let Ok(mut ports) = link.ports.try_lock() {
                for (_, child) in ports.values_mut() {
                    let _ = child.start_kill();
                }
            }
        }
    }

    pub fn remove(&self, alias: &str) -> Result<(), String> {
        let mut saved = self.saved();
        saved.retain(|a| a != alias);
        self.save(&saved)?;
        if let Some(link) = self.links.lock().ok().and_then(|mut l| l.remove(alias)) {
            self.stop(&link);
        }
        Ok(())
    }

    pub fn connect(self: &Arc<Self>, alias: &str) -> Result<HostView, String> {
        if !self.saved().iter().any(|a| a == alias) {
            return Err(t!("Add the host first.", "먼저 호스트를 추가해 주세요."));
        }
        Ok(self.start(alias, true))
    }

    pub fn disconnect(&self, alias: &str) -> Result<HostView, String> {
        let link = self.link(alias).ok_or_else(|| t!("Add the host first.", "먼저 호스트를 추가해 주세요."))?;
        self.stop(&link);
        self.set(&link, |v| {
            v.state = HostState::Offline;
            v.latency_ms = None;
            v.error = None;
            v.attempts = 0;
        });
        Ok(link.view())
    }

    fn stop(&self, link: &Arc<Link>) {
        link.wanted.store(false, Ordering::SeqCst);
        link.wake.notify_one();
        let link = link.clone();
        self.runtime.spawn(async move {
            *link.writer.lock().await = None;
            if let Some(mut child) = link.tunnel.lock().await.take() {
                let _ = child.kill().await;
            }
            for (_, (_, mut child)) in link.ports.lock().await.drain() {
                let _ = child.kill().await;
            }
            link.fail_pending();
        });
    }

    fn start(self: &Arc<Self>, alias: &str, now: bool) -> HostView {
        let address = ssh_config().into_iter().find(|h| h.alias == alias).map(|h| h.address()).unwrap_or_else(|| alias.to_string());
        let (link, fresh) = {
            let mut links = match self.links.lock() {
                Ok(l) => l,
                Err(p) => p.into_inner(),
            };
            match links.get(alias) {
                Some(l) => (l.clone(), false),
                None => {
                    let l = Arc::new(Link::new(alias, address));
                    links.insert(alias.to_string(), l.clone());
                    (l, true)
                }
            }
        };
        let was = link.wanted.swap(now, Ordering::SeqCst);
        if now && matches!(link.view().state, HostState::Offline | HostState::Failed) {
            self.set(&link, |v| {
                v.state = HostState::Connecting;
                v.error = None;
            });
        }
        if fresh {
            let me = self.clone();
            let l = link.clone();
            self.runtime.spawn(async move { me.keep(l).await });
        } else if !was || link.view().state == HostState::Failed {
            if let Ok(mut v) = link.view.lock() {
                v.attempts = 0;
            }
            link.wake.notify_one();
        }
        link.view()
    }

    /// Keeps one host connected while it's wanted: connect, serve, and on a drop try again with a growing wait.
    async fn keep(self: Arc<Self>, link: Arc<Link>) {
        loop {
            if !link.wanted.load(Ordering::SeqCst) {
                link.wake.notified().await;
                continue;
            }
            let attempts = link.view().attempts;
            self.set(&link, |v| v.state = if attempts > 0 { HostState::Reconnecting } else { HostState::Connecting });
            match self.connect_once(&link).await {
                Ok(connection) => {
                    if let Ok(mut lent) = link.lent.lock() {
                        lent.clear();
                    }
                    self.set(&link, |v| {
                        v.state = HostState::Connected;
                        v.error = None;
                        v.attempts = 0;
                    });
                    self.serve(&link, connection).await;
                    *link.writer.lock().await = None;
                    link.fail_pending();
                    if let Some(mut child) = link.tunnel.lock().await.take() {
                        let _ = child.kill().await;
                    }
                    if !link.wanted.load(Ordering::SeqCst) {
                        continue;
                    }
                    self.set(&link, |v| {
                        v.state = HostState::Reconnecting;
                        v.latency_ms = None;
                        v.attempts = 1;
                    });
                }
                Err(f) => {
                    if let Some(mut child) = link.tunnel.lock().await.take() {
                        let _ = child.kill().await;
                    }
                    if !link.wanted.load(Ordering::SeqCst) {
                        continue;
                    }
                    self.set(&link, |v| {
                        v.state = if f.retry { HostState::Reconnecting } else { HostState::Failed };
                        v.error = Some(f.message.clone());
                        v.latency_ms = None;
                        v.attempts += 1;
                    });
                    if !f.retry {
                        link.wanted.store(false, Ordering::SeqCst);
                        continue;
                    }
                }
            }
            let wait = Duration::from_millis(remote::backoff_ms(link.view().attempts.saturating_sub(1)));
            let _ = tokio::time::timeout(wait, link.wake.notified()).await;
        }
    }

    async fn connect_once(&self, link: &Arc<Link>) -> Result<Connection, Failure> {
        let alias = link.alias.clone();
        let found = probe(&alias).await?;
        self.set(link, |v| {
            v.platform = Some(found.platform.clone());
            v.home = Some(found.home.clone());
        });
        let platform = remote::platform(&found.platform)
            .ok_or_else(|| Failure::new(t!("Threadline can't run on {} yet.", "Threadline은 아직 {}에서 실행할 수 없어요.", found.platform), false))?;
        let binary = binary_for(platform).ok_or_else(|| {
            Failure::new(
                t!("This build of Threadline has no service for {} {}. Install Threadline on the host, or use a build that includes it.", "이 Threadline 빌드에는 {} {}용 서비스가 없어요. 호스트에 Threadline을 설치하거나 그 서비스가 들어 있는 빌드를 써 주세요.", platform.0, platform.1),
                false,
            )
        })?;
        let name = install_name(&binary).map_err(|e| Failure::new(e.to_string(), false))?;
        let remote_dir = format!("{}/{REMOTE_DIR}", found.home);
        let remote_bin = format!("{remote_dir}/bin/{name}");
        if !found.installed.contains(&name) {
            self.set(link, |v| v.state = HostState::Installing);
            let bytes = tokio::fs::read(&binary).await.map_err(|e| Failure::new(e.to_string(), false))?;
            let script = format!(
                "mkdir -p '{remote_dir}/bin' && cat > '{remote_bin}.part' && chmod 755 '{remote_bin}.part' && mv '{remote_bin}.part' '{remote_bin}' && find '{remote_dir}/bin' -name 'threadline-daemon-*' ! -name '{name}' -delete; true"
            );
            run_ssh(&alias, &script, Some(bytes), Duration::from_secs(300)).await?;
            if let Some(cli) = cli_for(platform) {
                let bytes = tokio::fs::read(&cli).await.map_err(|e| Failure::new(e.to_string(), false))?;
                let target = format!("{remote_dir}/bin/threadline");
                run_ssh(&alias, &format!("cat > '{target}.part' && chmod 755 '{target}.part' && mv '{target}.part' '{target}'"), Some(bytes), Duration::from_secs(300)).await?;
            }
            self.set(link, |v| v.state = HostState::Connecting);
        }
        let data = format!("{remote_dir}/data");
        let start = format!("mkdir -p '{data}' && cd \"$HOME\" && THREADLINE_DATA_DIR='{data}' THREADLINE_HOSTED=1 '{remote_bin}' >/dev/null 2>>'{data}/daemon.log' </dev/null & sleep 0.3");
        run_ssh(&alias, &start, None, Duration::from_secs(30)).await?;

        let mut connection = self.open_tunnel(link, &format!("{data}/daemon.sock")).await?;
        let info = link.request("daemon.info", Value::Null).await.map_err(|e| Failure::new(e, true))?;
        let running_exe = info.get("exe").and_then(Value::as_str).unwrap_or_default().to_string();
        let idle = info.get("running").and_then(Value::as_u64) == Some(0);
        if running_exe != remote_bin && idle {
            let _ = link.request("daemon.shutdown", Value::Null).await;
            *link.writer.lock().await = None;
            connection.reader.abort();
            if let Some(mut child) = link.tunnel.lock().await.take() {
                let _ = child.kill().await;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
            run_ssh(&alias, &start, None, Duration::from_secs(30)).await?;
            connection = self.open_tunnel(link, &format!("{data}/daemon.sock")).await?;
        }
        let version = link.request("daemon.info", Value::Null).await.ok().and_then(|i| i.get("version").and_then(Value::as_str).map(str::to_string));
        let agents = link
            .request("agents.detect", Value::Null)
            .await
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a.get("installed").and_then(Value::as_bool) == Some(true))
            .map(|a| HostAgent { label: a["label"].as_str().unwrap_or_default().to_string(), version: a["version"].as_str().map(str::to_string) })
            .collect();
        self.set(link, |v| {
            v.version = version;
            v.agents = agents;
        });
        Ok(connection)
    }

    /// Forwards a local socket to the host's service socket and connects to it.
    async fn open_tunnel(&self, link: &Arc<Link>, remote_sock: &str) -> Result<Connection, Failure> {
        let dir = self.data_dir.join("hosts");
        let _ = std::fs::create_dir_all(&dir);
        let local = dir.join(format!("{}.sock", short_hash(&link.alias)));
        let _ = std::fs::remove_file(&local);
        let mut cmd = ssh(&link.alias);
        cmd.args(["-N", "-o", "ExitOnForwardFailure=yes", "-o", "StreamLocalBindUnlink=yes", "-L"])
            .arg(format!("{}:{remote_sock}", local.display()))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        let child = cmd.spawn().map_err(|e| Failure::new(e.to_string(), false))?;
        *link.tunnel.lock().await = Some(child);
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let exited = match link.tunnel.lock().await.as_mut() {
                Some(child) => matches!(child.try_wait(), Ok(Some(_))),
                None => true,
            };
            if exited {
                let mut err = String::new();
                if let Some(mut child) = link.tunnel.lock().await.take()
                    && let Some(mut stderr) = child.stderr.take()
                {
                    use tokio::io::AsyncReadExt;
                    let _ = stderr.read_to_string(&mut err).await;
                }
                let (message, retry) = explain(&err);
                return Err(Failure::new(message, retry));
            }
            if local.exists()
                && let Ok(stream) = UnixStream::connect(&local).await
            {
                let (read, write) = stream.into_split();
                *link.writer.lock().await = Some(write);
                let connection = self.read_from(link.clone(), BufReader::new(read).lines());
                if link.request("daemon.info", Value::Null).await.is_ok() {
                    return Ok(connection);
                }
                *link.writer.lock().await = None;
                connection.reader.abort();
            }
            if Instant::now() > deadline {
                return Err(Failure::new(t!("The host's service didn't answer.", "호스트의 서비스가 응답하지 않았어요."), true));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Reads replies and events from the host until the connection closes.
    fn read_from(&self, link: Arc<Link>, mut lines: tokio::io::Lines<BufReader<tokio::net::unix::OwnedReadHalf>>) -> Connection {
        let (done, closed) = oneshot::channel::<()>();
        let events = self.events.clone();
        let reader = self.runtime.spawn(async move {
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
                if let Some(event) = msg.get("event") {
                    let kind = event.get("kind").and_then(Value::as_str).unwrap_or_default();
                    if !matches!(kind, "thread" | "term_data" | "term_exit" | "automations") {
                        continue;
                    }
                    let mut event = event.clone();
                    remote::add_host(&mut event, &link.alias, &link.roots());
                    let _ = events.send(json!({ "event": event }).to_string());
                } else if let Some(id) = msg.get("id").and_then(Value::as_u64) {
                    let ok = msg.get("ok").and_then(Value::as_bool).unwrap_or(false);
                    let result = msg.get("result").cloned().unwrap_or(Value::Null);
                    if let Some(tx) = link.pending.lock().ok().and_then(|mut p| p.remove(&id)) {
                        let _ = tx.send((ok, result));
                    }
                }
            }
            let _ = done.send(());
        });
        Connection { reader, closed }
    }

    /// Measures the round trip every few seconds; a missed answer or a closed connection ends it, so it's made again.
    async fn serve(&self, link: &Arc<Link>, mut connection: Connection) {
        loop {
            if !link.wanted.load(Ordering::SeqCst) {
                connection.reader.abort();
                return;
            }
            let started = Instant::now();
            match link.request("daemon.info", Value::Null).await {
                Ok(_) => {
                    let ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
                    self.set(link, |v| {
                        let shown = v.latency_ms.unwrap_or(0);
                        if v.latency_ms.is_none() || shown.abs_diff(ms) >= 2.max(shown / 5) {
                            v.latency_ms = Some(ms.max(1));
                        }
                    });
                }
                Err(_) => {
                    connection.reader.abort();
                    return;
                }
            }
            tokio::select! {
                _ = &mut connection.closed => return,
                _ = tokio::time::sleep(PING_EVERY) => {}
                _ = link.wake.notified() => {}
            }
        }
    }

    /// Copies a file or folder from this Mac to the host over SSH; returns where it landed there.
    async fn upload(&self, link: &Link, local: &str) -> Result<String, String> {
        let path = Path::new(local);
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else { return Err(t!("Can't send {local}.", "{local}을(를) 보낼 수 없어요.")) };
        let home = link.view().home.ok_or_else(|| link.not_connected())?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let dest = format!("{home}/{REMOTE_DIR}/uploads/{stamp}");
        let packed = Command::new("tar")
            .env("COPYFILE_DISABLE", "1")
            .arg("-C")
            .arg(parent)
            .arg("-cf")
            .arg("-")
            .arg(name)
            .output()
            .await
            .map_err(|e| e.to_string())?;
        if !packed.status.success() {
            return Err(t!("Couldn't read {local}.", "{local}을(를) 읽지 못했어요."));
        }
        run_ssh(&link.alias, &format!("mkdir -p '{dest}' && tar -C '{dest}' -xf -"), Some(packed.stdout), Duration::from_secs(600))
            .await
            .map_err(|f| f.message)?;
        Ok(format!("{dest}/{}", name.to_string_lossy()))
    }

    /// Files from this Mac named in a request (dropped into the chat, imported into the folder) are copied to the host first.
    async fn upload_params(&self, link: &Link, method: &str, params: &mut Value) -> Result<(), String> {
        let field = match method {
            "message.send" => "attachments",
            "files.import" => "paths",
            "design.import" => "image",
            "ds.import" => "file",
            _ => return Ok(()),
        };
        let local = |v: &Value| v.as_str().filter(|s| s.starts_with('/') && Path::new(s).exists()).map(str::to_string);
        match params.get_mut(field) {
            Some(Value::Array(items)) => {
                for item in items.iter_mut() {
                    if let Some(path) = local(item) {
                        *item = Value::String(self.upload(link, &path).await?);
                    }
                }
            }
            Some(item) => {
                if let Some(path) = local(item) {
                    *item = Value::String(self.upload(link, &path).await?);
                }
            }
            None => {}
        }
        Ok(())
    }

    /// Forwards a port on the host's loopback to a free port here (the same number when it's free), once per port.
    async fn forward_port(&self, link: &Link, remote: u16) -> Option<u16> {
        let mut ports = link.ports.lock().await;
        if let Some((local, child)) = ports.get_mut(&remote)
            && matches!(child.try_wait(), Ok(None))
        {
            return Some(*local);
        }
        let local = std::net::TcpListener::bind(("127.0.0.1", remote))
            .or_else(|_| std::net::TcpListener::bind(("127.0.0.1", 0)))
            .ok()
            .and_then(|l| l.local_addr().ok())
            .map(|a| a.port())?;
        let mut cmd = ssh(&link.alias);
        cmd.args(["-N", "-o", "ExitOnForwardFailure=yes", "-L"])
            .arg(format!("127.0.0.1:{local}:localhost:{remote}"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let child = cmd.spawn().ok()?;
        for _ in 0..60 {
            if tokio::net::TcpStream::connect(("127.0.0.1", local)).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        ports.insert(remote, (local, child));
        Some(local)
    }

    /// A preview on the host answers on its own loopback; its address becomes a forwarded one on this Mac.
    async fn forward_preview(&self, link: &Link, value: &mut Value) {
        for field in ["url", "picker"] {
            let Some(url) = value.get(field).and_then(Value::as_str).map(str::to_string) else { continue };
            let Some(port) = remote::loopback_port(&url) else { continue };
            if let Some(local) = self.forward_port(link, port).await {
                value[field] = Value::String(remote::with_port(&url, local));
            }
        }
    }

    /// Addresses of forwarded previews in a request go back to the host's own ports.
    async fn unforward(&self, link: &Link, params: &mut Value) {
        let Some(url) = params.get("url").and_then(Value::as_str).map(str::to_string) else { return };
        let Some(local) = remote::loopback_port(&url) else { return };
        if let Some(port) = link.remote_port(local).await {
            params["url"] = Value::String(remote::with_port(&url, port));
        }
    }

    /// Turns a host's reply into one for this Mac: `ssh://` keys, and forwarded preview addresses.
    pub async fn finish(&self, alias: &str, method: &str, value: &mut Value) {
        self.localize(alias, method, value);
        if matches!(method, "preview.get" | "preview.start")
            && let Some(link) = self.link(alias)
        {
            self.forward_preview(&link, value).await;
        }
    }

    /// Passes a request on to the host it names; the reply comes back on the receiver.
    pub async fn forward(&self, alias: &str, mut msg: Value) -> Result<oneshot::Receiver<(bool, Value)>, String> {
        let link = self.link(alias).ok_or_else(|| t!("{alias} isn't added. Add it in Settings → Remote hosts.", "{alias} 호스트가 추가되어 있지 않아요. 설정 → 원격 호스트에서 추가해 주세요."))?;
        let method = msg.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
        if let Some(params) = msg.get_mut("params") {
            self.upload_params(&link, &method, params).await?;
            self.unforward(&link, params).await;
        }
        if let Some(params) = msg.get("params") {
            self.lend_secrets(&link, &method, params).await?;
        }
        if let Some(params) = msg.get_mut("params") {
            let mut seen = Vec::new();
            remote::strip_host(params, alias, &mut seen);
            link.remember_roots(seen);
        }
        if msg.get("method").and_then(Value::as_str) == Some("term.open") {
            return Err(t!("Opening a folder on an SSH host in an app on this Mac isn't supported yet. Use the terminal tab.", "SSH 호스트의 폴더를 이 Mac의 앱으로 여는 건 아직 안 돼요. 터미널 탭을 써 주세요."));
        }
        link.send(msg).await
    }

    /// Secrets of a host repository live on this Mac: keychain values typed for it are kept in this Mac's keychain, and before its
    /// first request on each connection the host gets them, with 1Password and Doppler values read here, in memory only.
    async fn lend_secrets(&self, link: &Link, method: &str, params: &Value) -> Result<(), String> {
        let Some(key) = params.get("repo").and_then(Value::as_str).filter(|k| remote::split_key(k).is_some()).map(str::to_string) else { return Ok(()) };
        let name = params.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
        let vault = self.vault.clone();
        let at = PathBuf::from(&key);
        let mut new_ref = None;
        match method {
            "env.set" => {
                let source = params.get("source").and_then(Value::as_str).unwrap_or_default();
                let keychain = source == "keychain";
                let value = params.get("value").and_then(Value::as_str).unwrap_or_default().to_string();
                if matches!(source, "one_password" | "doppler") {
                    new_ref = Some(value.trim().to_string());
                }
                let at = at.clone();
                tokio::task::spawn_blocking(move || match (keychain, value.is_empty()) {
                    (true, false) => vault.set_secret(&at, &name, &value).map_err(|e| e.0),
                    (true, true) => Ok(()),
                    (false, _) => {
                        vault.remove_secret(&at, &name);
                        Ok(())
                    }
                })
                .await
                .map_err(|e| e.to_string())??;
            }
            "env.remove" => {
                tokio::task::spawn_blocking(move || vault.remove_secret(&at, &name)).await.map_err(|e| e.to_string())?;
            }
            _ => {}
        }
        if new_ref.is_none() && link.lent.lock().map(|l| l.contains(&key)).unwrap_or(true) {
            return Ok(());
        }
        let root = remote::split_key(&key).map(|(_, path)| path.to_string()).unwrap_or_default();
        let needs = link.request("env.needs", json!({ "repo": root })).await;
        if let Ok(mut lent) = link.lent.lock() {
            lent.insert(key.clone());
        }
        let Ok(mut needs) = needs.and_then(|n| serde_json::from_value::<tl_core::EnvNeeds>(n).map_err(|e| e.to_string())) else { return Ok(()) };
        needs.refs.extend(new_ref);
        if needs.keychain.is_empty() && needs.refs.is_empty() {
            return Ok(());
        }
        let vault = self.vault.clone();
        let (keychain, refs) = tokio::task::spawn_blocking(move || tl_app::workspace::secrets_to_lend(&*vault, Path::new(&key), &needs)).await.map_err(|e| e.to_string())?;
        let _ = link.request("env.lend", json!({ "repo": root, "keychain": keychain, "refs": refs })).await;
        Ok(())
    }

    /// Opens a remote feature's folder in an editor's Remote-SSH or in Terminal over `ssh -t`.
    pub async fn open_in(&self, alias: &str, params: Value) -> Result<Value, String> {
        let app: tl_core::OpenApp = serde_json::from_value(params.get("app").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
        let ask = json!({ "method": "feature.folder", "params": { "repo": params["repo"], "id": params["id"] } });
        let reply = self.forward(alias, ask).await?.await.map_err(|_| t!("Lost the connection to the host.", "호스트와 연결이 끊겼어요."))?;
        if !reply.0 {
            return Err(reply.1.as_str().map(str::to_string).unwrap_or_else(|| reply.1.to_string()));
        }
        let folder = reply.1.as_str().unwrap_or_default().to_string();
        let host = alias.to_string();
        let config = ssh_config_file();
        let opened = folder.clone();
        tokio::task::spawn_blocking(move || tl_checks::open_remote(app, &host, &opened, config.as_deref()))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        Ok(Value::String(remote::key(alias, &folder)))
    }

    /// Turns paths in a host's reply back into `ssh://` keys. An opened repository's root is the host's own spelling of it (after symlinks), so it's learned first.
    pub fn localize(&self, alias: &str, method: &str, value: &mut Value) {
        if let Some(link) = self.link(alias) {
            if matches!(method, "repo.open" | "repo.clone" | "repo.init")
                && let Some(path) = value.get("path").and_then(Value::as_str)
            {
                link.remember_roots(vec![path.to_string()]);
            }
            remote::add_host(value, alias, &link.roots());
        }
    }

    /// Repositories the host opened lately, as `ssh://` keys.
    pub fn recent(&self, alias: &str) -> Result<Value, String> {
        let link = self.link(alias).ok_or_else(|| t!("Add the host first.", "먼저 호스트를 추가해 주세요."))?;
        let mut list = self.runtime.block_on(link.request("repo.recent", Value::Null))?;
        if let Some(items) = list.as_array_mut() {
            for item in items.iter_mut() {
                if let Some(path) = item.get("path").and_then(Value::as_str).map(str::to_string) {
                    link.remember_roots(vec![path.clone()]);
                    item["path"] = Value::String(remote::key(alias, &path));
                }
            }
        }
        Ok(list)
    }

    /// Tries a host without adding it: can we log in, what system is it, which agents does it have.
    pub fn test(&self, alias: &str) -> Result<tl_api::HostTest, String> {
        let alias = alias.trim().to_string();
        self.runtime.block_on(async move {
            let started = Instant::now();
            match run_ssh(&alias, "uname -sm; for a in claude codex; do v=$(PATH=\"$HOME/.local/bin:$HOME/.npm-global/bin:/opt/homebrew/bin:/usr/local/bin:$PATH\" $a --version 2>/dev/null | head -1); [ -n \"$v\" ] && printf '%s\\t%s\\n' \"$a\" \"$v\"; done; true", None, Duration::from_secs(20)).await {
                Ok(out) => {
                    let mut lines = out.lines();
                    let platform = lines.next().unwrap_or_default().trim().to_string();
                    let agents = lines
                        .filter_map(|l| l.split_once('\t'))
                        .map(|(a, v)| HostAgent { label: if a == "claude" { "Claude Code".into() } else { "Codex".into() }, version: v.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit())).map(str::to_string) })
                        .collect();
                    let supported = remote::platform(&platform).and_then(binary_for).is_some();
                    Ok(tl_api::HostTest { ok: true, platform: Some(platform), agents, latency_ms: Some(started.elapsed().as_millis() as u32), error: None, supported })
                }
                Err(f) => Ok(tl_api::HostTest { ok: false, platform: None, agents: Vec::new(), latency_ms: None, error: Some(f.message), supported: false }),
            }
        })
    }
}

/// Socket paths have a short length limit, so the host gets a short stable name.
fn short_hash(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:08x}", h.finish() & 0xffff_ffff)
}

/// The host a request is for, when its repository is on one.
pub fn target(msg: &Value) -> Option<String> {
    let params = msg.get("params")?;
    ["repo", "path"].iter().find_map(|k| params.get(*k).and_then(Value::as_str).and_then(remote::split_key).map(|(h, _)| h.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_ssh_failures() {
        let (msg, retry) = explain("kang@10.0.4.12: Permission denied (publickey).");
        assert!(msg.contains("Key rejected") && !retry);
        assert!(explain("ssh: Could not resolve hostname nope: nodename nor servname provided").1);
        assert!(explain("ssh: connect to host 10.0.0.1 port 22: Operation timed out").1);
        assert!(!explain("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@").1);
        assert_eq!(explain("Warning: Permanently added x\nsomething odd\n").0, "something odd");
    }

    #[test]
    fn finds_the_host_of_a_request() {
        assert_eq!(target(&json!({ "method": "features.list", "params": { "repo": "ssh://box/home/k/api" } })), Some("box".into()));
        assert_eq!(target(&json!({ "method": "repo.open", "params": { "path": "ssh://box/home/k/api" } })), Some("box".into()));
        assert_eq!(target(&json!({ "method": "features.list", "params": { "repo": "/Users/me/api" } })), None);
        assert_eq!(target(&json!({ "method": "repo.recent" })), None);
    }

    #[test]
    fn the_local_binary_serves_this_platform() {
        assert!(binary_for((std::env::consts::OS, std::env::consts::ARCH)).is_some());
        assert!(binary_for(("linux", "riscv64")).is_none());
        assert_eq!(short_hash("build-box").len(), 8);
    }
}
