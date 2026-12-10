//! The phone companion: an HTTPS server on the local network that serves the phone app and passes a paired phone's requests to the same handler the Mac uses.
mod certs;
mod http;
mod net;
pub mod push;
pub mod store;

use crate::repos::Repos;
use certs::Authority;
use push::{Subscription, Vapid};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock, Weak};
use store::{Device, Redeem, Store, now_ms};
use tl_core::companion::{AddressKind, CompanionAddress, CompanionPrefs, CompanionView, PairCode, show_code};
use tl_core::t;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

#[derive(Default)]
struct Server {
    tasks: Vec<JoinHandle<()>>,
    error: Option<String>,
    hosts: Vec<IpAddr>,
}

pub struct Companion {
    store: Mutex<Store>,
    server: Mutex<Server>,
    acceptor: RwLock<Option<TlsAcceptor>>,
    authority: OnceLock<Authority>,
    vapid: OnceLock<Vapid>,
    /// Ids of phones just unpaired; their open event streams end.
    pub revoked: broadcast::Sender<String>,
    repos: OnceLock<Weak<Repos>>,
    runtime: tokio::runtime::Handle,
    web: Option<PathBuf>,
}

/// The companion listens only on this Mac's private addresses (and loopback, which `tailscale serve` forwards to), never on every interface.
fn listen_hosts(reachable: &[(IpAddr, AddressKind)]) -> Vec<IpAddr> {
    let mut hosts = vec![IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)];
    for (ip, _) in reachable {
        if !hosts.contains(ip) {
            hosts.push(*ip);
        }
    }
    hosts
}

/// Joining another Wi-Fi changes the Mac's address; listen on the new one.
async fn watch_addresses(c: Arc<Companion>, listening: Vec<IpAddr>) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        if listen_hosts(&c.reachable()) != listening {
            let c = c.clone();
            tokio::spawn(async move {
                c.stop();
                let started = c.start();
                c.set_error(started.err());
            });
            return;
        }
    }
}

/// Where the built phone app is: next to the daemon in the app bundle, or the source checkout's build in development.
fn web_dir() -> Option<PathBuf> {
    let from_env = std::env::var_os("THREADLINE_MOBILE_DIR").map(PathBuf::from);
    let bundled = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("../Resources/mobile")));
    let source = cfg!(debug_assertions).then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/mobile/dist"));
    [from_env, bundled, source].into_iter().flatten().find(|d| d.join("index.html").exists())
}

impl Companion {
    pub fn new(data_dir: &Path, runtime: tokio::runtime::Handle) -> Self {
        let (revoked, _) = broadcast::channel(16);
        Self {
            store: Mutex::new(Store::load(&data_dir.join("companion"))),
            server: Mutex::new(Server::default()),
            acceptor: RwLock::new(None),
            authority: OnceLock::new(),
            vapid: OnceLock::new(),
            revoked,
            repos: OnceLock::new(),
            runtime,
            web: web_dir(),
        }
    }

    pub fn attach(self: &Arc<Self>, repos: &Arc<Repos>) {
        let _ = self.repos.set(Arc::downgrade(repos));
        if self.prefs().enabled
            && let Err(e) = self.start()
        {
            self.set_error(Some(e));
        }
        http::watch_for_push(self.clone(), repos.clone());
    }

    fn repos(&self) -> Option<Arc<Repos>> {
        self.repos.get().and_then(Weak::upgrade)
    }

    fn dir(&self) -> PathBuf {
        self.store.lock().map(|s| s.dir().to_path_buf()).unwrap_or_default()
    }

    pub fn prefs(&self) -> CompanionPrefs {
        self.store.lock().map(|s| s.prefs.clone()).unwrap_or_default()
    }

    fn authority(&self) -> Result<&Authority, String> {
        if let Some(a) = self.authority.get() {
            return Ok(a);
        }
        let a = Authority::load_or_create(&self.dir())?;
        Ok(self.authority.get_or_init(|| a))
    }

    pub fn vapid(&self) -> Result<&Vapid, String> {
        if let Some(v) = self.vapid.get() {
            return Ok(v);
        }
        let v = Vapid::load_or_create(&self.dir())?;
        Ok(self.vapid.get_or_init(|| v))
    }

    fn set_error(&self, error: Option<String>) {
        if let Ok(mut s) = self.server.lock() {
            s.error = error;
        }
    }

    fn running(&self) -> bool {
        self.server.lock().map(|s| !s.tasks.is_empty()).unwrap_or(false)
    }

    fn reachable(&self) -> Vec<(IpAddr, AddressKind)> {
        let tunnel = self.prefs().tunnel;
        net::addresses().into_iter().filter(|(_, kind)| tunnel || *kind == AddressKind::Lan).collect()
    }

    pub fn view(&self) -> CompanionView {
        let prefs = self.prefs();
        let found = self.reachable();
        let (running, error) = self.server.lock().map(|s| (!s.tasks.is_empty(), s.error.clone())).unwrap_or((false, None));
        let tailnet = if prefs.tunnel { net::tailnet(prefs.port) } else { None };
        let mut addresses = net::views(&found, net::local_name().as_deref());
        if let Some(t) = &tailnet {
            addresses.push(CompanionAddress { kind: AddressKind::Tailscale, host: t.name.clone() });
        }
        CompanionView {
            addresses,
            devices: self.store.lock().map(|s| s.devices.iter().map(Device::view).collect()).unwrap_or_default(),
            fingerprint: if prefs.enabled { self.authority().map(Authority::fingerprint).unwrap_or_default() } else { String::new() },
            tailnet,
            prefs,
            running,
            error,
        }
    }

    pub fn update(self: &Arc<Self>, change: impl FnOnce(&mut CompanionPrefs)) -> Result<CompanionView, String> {
        let (was, now) = {
            let mut store = self.store.lock().map_err(|_| "companion lock poisoned")?;
            let was = store.prefs.clone();
            change(&mut store.prefs);
            store.save()?;
            (was, store.prefs.clone())
        };
        if now.enabled && (!was.enabled || was.port != now.port || was.tunnel != now.tunnel) {
            self.stop();
            let started = self.start();
            self.set_error(started.err());
        } else if !now.enabled && was.enabled {
            self.stop();
            self.set_error(None);
        }
        Ok(self.view())
    }

    /// Puts a fresh certificate in place when the Mac's addresses changed since the last one.
    fn refresh_cert(&self) -> Result<(), String> {
        let hosts: Vec<IpAddr> = self.reachable().into_iter().map(|(ip, _)| ip).collect();
        let same = self.server.lock().map(|s| s.hosts == hosts).unwrap_or(false);
        if same && self.acceptor.read().map(|a| a.is_some()).unwrap_or(false) {
            return Ok(());
        }
        let names: Vec<String> = net::local_name().into_iter().collect();
        let (chain, key) = self.authority()?.server_cert(&hosts, &names)?;
        // ring keeps the build free of aws-lc's C toolchain; post-quantum key exchange doesn't matter on a home network.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(chain.into_iter().map(Into::into).collect(), rustls::pki_types::PrivateKeyDer::Pkcs8(key.into()))
            .map_err(|e| e.to_string())?;
        if let Ok(mut a) = self.acceptor.write() {
            *a = Some(TlsAcceptor::from(Arc::new(config)));
        }
        if let Ok(mut s) = self.server.lock() {
            s.hosts = hosts;
        }
        Ok(())
    }

    pub fn acceptor(&self) -> Option<TlsAcceptor> {
        self.acceptor.read().ok().and_then(|a| a.clone())
    }

    fn start(self: &Arc<Self>) -> Result<(), String> {
        self.refresh_cert()?;
        let port = self.prefs().port;
        let hosts = listen_hosts(&self.reachable());
        let _guard = self.runtime.enter();
        let bind = |ip: IpAddr, p: u16| -> Result<Option<tokio::net::TcpListener>, String> {
            let std = match std::net::TcpListener::bind((ip, p)) {
                Ok(l) => l,
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => return Err(t!("Port {p} is in use by another app.", "{p}번 포트를 다른 앱이 쓰고 있어요.")),
                // An address that went away between listing and binding; the watch below picks up the new ones.
                Err(_) if !ip.is_loopback() => return Ok(None),
                Err(e) => return Err(e.to_string()),
            };
            std.set_nonblocking(true).map_err(|e| e.to_string())?;
            tokio::net::TcpListener::from_std(std).map(Some).map_err(|e| e.to_string())
        };
        let mut listeners = Vec::new();
        for ip in &hosts {
            listeners.push((bind(*ip, port)?, bind(*ip, port.saturating_add(1))?));
        }
        let mut tasks: Vec<JoinHandle<()>> = Vec::new();
        for (https, plain) in listeners {
            if let Some(l) = https {
                tasks.push(self.runtime.spawn(http::accept_https(l, self.clone())));
            }
            if let Some(l) = plain {
                tasks.push(self.runtime.spawn(http::accept_setup(l, self.clone())));
            }
        }
        tasks.push(self.runtime.spawn(watch_addresses(self.clone(), hosts)));
        if let Ok(mut s) = self.server.lock() {
            s.tasks = tasks;
            s.error = None;
        }
        Ok(())
    }

    fn stop(&self) {
        if let Ok(mut s) = self.server.lock() {
            for task in s.tasks.drain(..) {
                task.abort();
            }
        }
    }

    pub fn pair(&self, host: &str) -> Result<PairCode, String> {
        let prefs = self.prefs();
        if !prefs.enabled || !self.running() {
            return Err(t!("Turn on the phone companion first.", "휴대폰 연결을 먼저 켜 주세요."));
        }
        self.refresh_cert()?;
        let (code, expires_ms) = self.store.lock().map_err(|_| "companion lock poisoned")?.new_code(now_ms());
        // `tailscale serve` answers on 443 with a certificate the phone already trusts, so there is nothing to install.
        let served = host.ends_with(".ts.net");
        let url = if served { format!("https://{host}/#pair={code}") } else { format!("https://{host}:{}/#pair={code}", prefs.port) };
        let setup_url = if served { String::new() } else { format!("http://{host}:{}/", prefs.port.saturating_add(1)) };
        let setup_qr_svg = if served { String::new() } else { qr(&setup_url)? };
        Ok(PairCode { code: show_code(&code), expires_ms, qr_svg: qr(&url)?, setup_qr_svg, url, setup_url })
    }

    pub fn redeem(&self, code: &str, name: &str) -> Result<Redeem, String> {
        let mut store = self.store.lock().map_err(|_| "companion lock poisoned")?;
        let result = store.redeem(code, name, now_ms());
        if matches!(result, Redeem::Paired { .. }) {
            store.save()?;
        }
        Ok(result)
    }

    pub fn device(&self, token: &str) -> Option<Device> {
        self.store.lock().ok()?.device_for(token, now_ms())
    }

    pub fn revoke(&self, id: &str) -> Result<(), String> {
        let mut store = self.store.lock().map_err(|_| "companion lock poisoned")?;
        if store.revoke(id) {
            store.save()?;
            let _ = self.revoked.send(id.to_string());
        }
        Ok(())
    }

    pub fn set_push(&self, id: &str, push: Option<Subscription>) -> Result<(), String> {
        let mut store = self.store.lock().map_err(|_| "companion lock poisoned")?;
        store.set_push(id, push);
        store.save()
    }

    pub fn ca_der(&self) -> Option<Vec<u8>> {
        self.authority().ok().map(|a| a.der.clone())
    }

    pub fn fingerprint(&self) -> String {
        self.authority().map(Authority::fingerprint).unwrap_or_default()
    }

    pub fn web(&self) -> Option<&Path> {
        self.web.as_deref()
    }

    /// Sends a notification to every phone that turned them on, or to one. Gone subscriptions are forgotten.
    pub fn notify(&self, only: Option<&str>, payload: &serde_json::Value) -> Result<usize, String> {
        let targets: Vec<(String, Subscription)> = self
            .store
            .lock()
            .map_err(|_| "companion lock poisoned")?
            .devices
            .iter()
            .filter(|d| only.is_none_or(|id| d.id == id))
            .filter_map(|d| d.push.clone().map(|p| (d.id.clone(), p)))
            .collect();
        let vapid = self.vapid()?;
        let dir = self.dir();
        let mut sent = 0;
        let mut last_error = None;
        for (id, sub) in targets {
            let mut payload = payload.clone();
            payload["lang"] = serde_json::Value::String(sub.lang.clone());
            match vapid.send(&sub, payload.to_string().as_bytes(), &dir) {
                Ok(true) => sent += 1,
                Ok(false) => {
                    let _ = self.set_push(&id, None);
                }
                Err(e) => last_error = Some(e),
            }
        }
        match (sent, last_error) {
            (0, Some(e)) => Err(e),
            _ => Ok(sent),
        }
    }

    pub fn test_push(&self, device: &str) -> Result<(), String> {
        let has = self.store.lock().map(|s| s.devices.iter().any(|d| d.id == device && d.push.is_some())).unwrap_or(false);
        if !has {
            return Err(t!("That phone hasn't turned on notifications.", "그 휴대폰은 알림을 켜지 않았어요."));
        }
        let payload = serde_json::json!({ "title": "Threadline", "say": tl_core::Say::new("test"), "url": "/" });
        self.notify(Some(device), &payload).map(|_| ())
    }
}

fn qr(text: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code.render::<qrcode::render::svg::Color<'_>>().min_dimensions(220, 220).quiet_zone(true).dark_color(qrcode::render::svg::Color("#000000")).light_color(qrcode::render::svg::Color("#ffffff")).build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listens_on_loopback_and_private_addresses_only() {
        let lan: IpAddr = "192.168.0.76".parse().expect("ip");
        let hosts = listen_hosts(&[(lan, AddressKind::Lan)]);
        assert_eq!(hosts, vec![IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), lan]);
        assert!(hosts.iter().all(|ip| !ip.is_unspecified()));
        assert_eq!(listen_hosts(&[]).len(), 1);
    }
}
