//! One-click sign-ins: the browser with PKCE and a loopback redirect, another tool's sign-in on this Mac, or a variable
//! already set. Tokens go to the keychain items the hosts and trackers already read, and browser sign-ins renew on their own.

pub mod oauth;
mod star;
pub mod tools;
mod who;

#[cfg(test)]
mod tests;

use crate::http::Http;
use oauth::{Callback, Client, Endpoints, Loopback, Pkce, RefreshError, Tokens};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::ports::{PortError, PortResult};
use tl_core::{t, Connection, FoundLogin, LinkState, LinkVia, LinkedAccount, RegisterHelp, Service, SignInStarted, SignInStatus, SignInWay};
use tools::{Tools, Vault};

/// Client IDs Threadline ships with, one per service; empty until an app is registered for it.
const SHIPPED: &str = include_str!("clients.json");
/// Browser sign-ins are renewed this long before they run out.
const RENEW_AHEAD_MS: i64 = 60 * 60 * 1000;
const SIGN_IN_LIMIT: Duration = Duration::from_secs(10 * 60);

/// What a connection keeps beside the token the host or tracker reads.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Record {
    via: Option<LinkVia>,
    #[serde(default)]
    source: String,
    #[serde(default)]
    access: String,
    #[serde(default)]
    refresh: Option<String>,
    #[serde(default)]
    expires_at: Option<i64>,
    #[serde(default)]
    redirect: String,
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    place: Option<String>,
    #[serde(default)]
    account: Option<LinkedAccount>,
    #[serde(default)]
    expired: bool,
    #[serde(default)]
    extra: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Registered {
    id: String,
    #[serde(default)]
    secret: Option<String>,
    #[serde(default)]
    server: Option<String>,
}

fn record_name(s: Service) -> String {
    format!("connect.{}", s.key())
}

fn client_name(s: Service) -> String {
    format!("connect.client.{}", s.key())
}

/// The keychain item the host or tracker itself reads.
fn slot(s: Service) -> String {
    match s.host() {
        Some(h) => format!("host.{}", h.key()),
        None => s.key().to_string(),
    }
}

type Found = BTreeMap<Service, Vec<FoundLogin>>;

/// A found sign-in's token, how it's sent, its server and what else it carries.
type FoundToken = (String, who::Auth, Option<String>, BTreeMap<String, String>);

struct Pending {
    stop: AtomicBool,
    status: Mutex<SignInStatus>,
    cancel: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

struct Inner {
    http: Arc<dyn Http>,
    vault: Arc<dyn Vault>,
    tools: Arc<dyn Tools>,
    /// A stand-in OAuth server for tests, in place of every service's own.
    base: Option<String>,
    port: u16,
    pending: Mutex<HashMap<String, Arc<Pending>>>,
    found: Mutex<Option<(Instant, Found)>>,
    seq: AtomicU64,
}

#[derive(Clone)]
pub struct Connections {
    inner: Arc<Inner>,
}

impl Connections {
    /// The keychain, curl and the tools on this Mac. `THREADLINE_OAUTH_BASE` and `THREADLINE_OAUTH_PORT` point sign-ins at a stand-in server.
    pub fn system() -> Self {
        let base = std::env::var("THREADLINE_OAUTH_BASE").ok().filter(|b| !b.is_empty());
        let port = std::env::var("THREADLINE_OAUTH_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(oauth::PORT);
        Self::new(Arc::new(crate::http::Curl), Arc::new(tools::KeychainVault), Arc::new(tools::SystemTools::default()), base, port)
    }

    pub fn new(http: Arc<dyn Http>, vault: Arc<dyn Vault>, tools: Arc<dyn Tools>, base: Option<String>, port: u16) -> Self {
        Self { inner: Arc::new(Inner { http, vault, tools, base, port, pending: Mutex::default(), found: Mutex::default(), seq: AtomicU64::new(1) }) }
    }

    pub fn list(&self) -> Vec<Connection> {
        let found = self.inner.found();
        Service::ALL.into_iter().map(|s| self.inner.view(s, found.get(&s).cloned().unwrap_or_default())).collect()
    }

    pub fn get(&self, service: Service) -> Connection {
        let found = self.inner.found();
        self.inner.view(service, found.get(&service).cloned().unwrap_or_default())
    }

    /// Starts signing in; the caller opens `url` in the browser and asks [`Self::status`] until it's done.
    pub fn start(&self, service: Service, server: Option<&str>) -> PortResult<SignInStarted> {
        self.cancel_all();
        let id = format!("signin-{}-{}", service.key(), self.inner.seq.fetch_add(1, Ordering::SeqCst));
        let pending = Arc::new(Pending { stop: AtomicBool::new(false), status: Mutex::new(SignInStatus::Waiting), cancel: Mutex::new(None) });
        let inner = self.inner.clone();
        let started = if service == Service::Github {
            let login = self.inner.tools.github_login()?;
            if let Ok(mut c) = pending.cancel.lock() {
                *c = Some(login.cancel);
            }
            let p = pending.clone();
            let wait = login.wait;
            std::thread::spawn(move || {
                let result = wait().map(|_| {
                    let _ = inner.vault.set(&record_name(Service::Github), None);
                    inner.view(Service::Github, Vec::new())
                });
                finish(&p, result);
            });
            SignInStarted { id: id.clone(), url: login.url, code: Some(login.code) }
        } else {
            let (client, server) = self.inner.client(service, server)?;
            if service.self_hosted() && server.is_none() {
                return Err(PortError::new(t!("Enter the server address first.", "먼저 서버 주소를 입력해 주세요.")));
            }
            let ends = self.inner.endpoints(service, server.as_deref());
            let loopback = Loopback::bind(self.inner.port)?;
            let pkce = Pkce::new();
            let url = oauth::authorize_url(service, &ends, &client, &loopback.redirect, &pkce);
            let p = pending.clone();
            std::thread::spawn(move || {
                let result = loopback.wait(&pkce.state, &p.stop, SIGN_IN_LIMIT).and_then(|cb| match cb {
                    Callback::Code(code) => {
                        let tokens = oauth::exchange(inner.http.as_ref(), service, &ends, &client, &code, &loopback.redirect, &pkce.verifier)?;
                        inner.connect_browser(service, &tokens, &loopback.redirect, server.as_deref())
                    }
                    Callback::Denied(why) => Err(PortError::new(if why.is_empty() { t!("The sign-in was declined.", "로그인을 거절했어요.") } else { why })),
                });
                finish(&p, result);
            });
            SignInStarted { id: id.clone(), url, code: None }
        };
        if let Ok(mut all) = self.inner.pending.lock() {
            all.insert(id, pending);
        }
        Ok(started)
    }

    pub fn status(&self, id: &str) -> SignInStatus {
        let pending = self.inner.pending.lock().ok().and_then(|all| all.get(id).cloned());
        match pending.and_then(|p| p.status.lock().ok().map(|s| s.clone())) {
            Some(s) => s,
            None => SignInStatus::Failed { message: t!("That sign-in is gone. Start again.", "그 로그인은 끝났어요. 다시 시작해 주세요.") },
        }
    }

    pub fn cancel(&self, id: &str) {
        let pending = self.inner.pending.lock().ok().and_then(|mut all| all.remove(id));
        if let Some(p) = pending {
            stop(&p);
        }
    }

    fn cancel_all(&self) {
        let all: Vec<Arc<Pending>> = self.inner.pending.lock().map(|mut m| m.drain().map(|(_, p)| p).collect()).unwrap_or_default();
        for p in all {
            stop(&p);
        }
    }

    /// Connects with a sign-in already on this Mac, from [`Connection::found`].
    pub fn use_found(&self, service: Service, id: &str) -> PortResult<Connection> {
        let found = self.inner.found().get(&service).cloned().unwrap_or_default();
        let login = found.into_iter().find(|f| f.id == id).ok_or_else(|| PortError::new(t!("That sign-in isn't on this Mac any more.", "그 로그인은 이제 이 Mac에 없어요.")))?;
        self.inner.connect_found(service, &login)?;
        Ok(self.get(service))
    }

    /// Saves the app registered with the service, so browser sign-ins can start.
    pub fn register(&self, service: Service, client_id: &str, secret: Option<&str>, server: Option<&str>) -> PortResult<Connection> {
        let id = client_id.trim();
        if id.is_empty() {
            return Err(PortError::new(t!("Enter the client ID.", "클라이언트 ID를 입력해 주세요.")));
        }
        let secret = secret.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        if oauth::needs_secret(service) && secret.is_none() {
            return Err(PortError::new(t!("{} needs the client secret too.", "{}는 클라이언트 시크릿도 필요해요.", service.label())));
        }
        let server = clean_server(server);
        if service.self_hosted() && server.is_none() {
            return Err(PortError::new(t!("Enter the server address first.", "먼저 서버 주소를 입력해 주세요.")));
        }
        let reg = Registered { id: id.to_string(), secret, server };
        self.inner.vault.set(&client_name(service), Some(&serde_json::to_string(&reg).unwrap_or_default()))?;
        Ok(self.get(service))
    }

    /// Removes the account's token from this Mac; a browser sign-in is revoked where the service allows it.
    pub fn disconnect(&self, service: Service) -> PortResult<Connection> {
        if service == Service::Github {
            return Err(PortError::new(t!("GitHub uses the GitHub CLI sign-in. Run gh auth logout in a terminal to sign out.", "GitHub는 GitHub CLI 로그인을 써요. 로그아웃하려면 터미널에서 gh auth logout을 실행해 주세요.")));
        }
        let inner = &self.inner;
        if let Some(rec) = inner.record(service)
            && rec.via == Some(LinkVia::Browser)
            && service == Service::Linear
        {
            let ends = inner.endpoints(service, None);
            let revoke = ends.token.replace("/oauth/token", "/oauth/revoke");
            let _ = inner.http.send(&crate::http::Request::new("POST", revoke).form(&[("token", &rec.access)]));
        }
        inner.vault.set(&record_name(service), None)?;
        inner.vault.set(&slot(service), None)?;
        Ok(self.get(service))
    }

    /// Renews browser sign-ins close to running out and reads other tools' tokens again; marks the ones that can't be renewed.
    pub fn refresh_due(&self) {
        for s in Service::ALL {
            let _ = self.inner.renew(s, false);
        }
    }
}

fn finish(p: &Pending, result: PortResult<Connection>) {
    if p.stop.load(Ordering::SeqCst) {
        return;
    }
    if let Ok(mut s) = p.status.lock() {
        *s = match result {
            Ok(connection) => SignInStatus::Done { connection: Box::new(connection) },
            Err(e) => SignInStatus::Failed { message: e.0 },
        };
    }
}

fn stop(p: &Pending) {
    p.stop.store(true, Ordering::SeqCst);
    if let Some(cancel) = p.cancel.lock().ok().and_then(|mut c| c.take()) {
        cancel();
    }
}

fn clean_server(server: Option<&str>) -> Option<String> {
    let s = server?.trim().trim_end_matches('/');
    if s.is_empty() {
        return None;
    }
    Some(if s.starts_with("http://") || s.starts_with("https://") { s.to_string() } else { format!("https://{s}") })
}

impl Inner {
    fn endpoints(&self, service: Service, server: Option<&str>) -> Endpoints {
        oauth::endpoints(service, server, self.base.as_deref())
    }

    fn record(&self, service: Service) -> Option<Record> {
        self.vault.get(&record_name(service)).and_then(|v| serde_json::from_str(&v).ok())
    }

    fn save(&self, service: Service, rec: &Record) -> PortResult<()> {
        self.vault.set(&record_name(service), Some(&serde_json::to_string(rec).unwrap_or_default()))
    }

    fn registered(&self, service: Service) -> Option<Registered> {
        self.vault.get(&client_name(service)).and_then(|v| serde_json::from_str(&v).ok())
    }

    /// The app to sign in with: an environment override, the one registered here, or the one Threadline ships.
    fn client(&self, service: Service, server: Option<&str>) -> PortResult<(Client, Option<String>)> {
        let upper = service.key().to_uppercase();
        if let Ok(id) = std::env::var(format!("THREADLINE_CLIENT_ID_{upper}"))
            && !id.is_empty()
        {
            let secret = std::env::var(format!("THREADLINE_CLIENT_SECRET_{upper}")).ok().filter(|s| !s.is_empty());
            return Ok((Client { id, secret }, clean_server(server)));
        }
        if let Some(r) = self.registered(service) {
            let server = clean_server(server).or(r.server);
            return Ok((Client { id: r.id, secret: r.secret }, server));
        }
        let shipped: serde_json::Value = serde_json::from_str(SHIPPED).unwrap_or_default();
        let entry = &shipped[service.key()];
        match entry["client_id"].as_str().filter(|s| !s.is_empty()) {
            Some(id) => Ok((Client { id: id.into(), secret: entry["client_secret"].as_str().filter(|s| !s.is_empty()).map(String::from) }, clean_server(server))),
            None => Err(PortError::new(t!("Register Threadline with {} once to sign in from the browser.", "브라우저로 로그인하려면 {}에 Threadline을 한 번 등록해 주세요.", service.label()))),
        }
    }

    fn way(&self, service: Service) -> SignInWay {
        match self.client(service, None) {
            _ if service == Service::Github => SignInWay::Code,
            Ok((_, server)) if !service.self_hosted() || server.is_some() => SignInWay::Browser,
            _ => SignInWay::Register,
        }
    }

    fn view(&self, service: Service, found: Vec<FoundLogin>) -> Connection {
        let _ = self.renew(service, false);
        let way = self.way(service);
        let register = (way == SignInWay::Register).then(|| RegisterHelp {
            url: oauth::register_url(service, self.registered(service).and_then(|r| r.server).as_deref()),
            redirect: format!("http://127.0.0.1:{}/callback", oauth::PORT),
            scopes: oauth::scopes(service).to_string(),
            secret: oauth::needs_secret(service),
        });
        let mut c = Connection { service, state: LinkState::Off, via: None, source: None, account: None, place: None, way, found, register, needs_server: service.self_hosted() };
        if service == Service::Github {
            if self.tools.run("gh", &["auth", "status", "--hostname", "github.com"]).is_some() {
                c.state = LinkState::Connected;
                c.via = Some(LinkVia::Cli);
                c.source = Some("gh".into());
                c.account = self.github_account();
                c.found.clear();
            }
            return c;
        }
        let rec = self.record(service).filter(|r| self.slot_matches(service, r));
        match rec {
            Some(r) => {
                c.state = if r.expired { LinkState::Expired } else { LinkState::Connected };
                c.via = r.via;
                c.source = matches!(r.via, Some(LinkVia::Cli | LinkVia::Env)).then(|| r.source.trim_start_matches("env:").to_string());
                c.account = r.account;
                c.place = r.place.or(r.server);
            }
            None if self.vault.get(&slot(service)).is_some() => {
                c.state = LinkState::Connected;
                c.via = Some(LinkVia::Key);
            }
            None => {}
        }
        c
    }

    fn github_account(&self) -> Option<LinkedAccount> {
        if let Some(a) = self.record(Service::Github).and_then(|r| r.account) {
            return Some(a);
        }
        let v: serde_json::Value = serde_json::from_str(&self.tools.run("gh", &["api", "user"])?).ok()?;
        let account = who::account(v["name"].as_str(), v["login"].as_str(), v["avatar_url"].as_str())?;
        let rec = Record { via: Some(LinkVia::Cli), source: "gh".into(), account: Some(account.clone()), ..Record::default() };
        let _ = self.save(Service::Github, &rec);
        Some(account)
    }

    /// A key pasted in Settings later replaces the sign-in; its record no longer describes what's saved.
    fn slot_matches(&self, service: Service, rec: &Record) -> bool {
        let Some(saved) = self.vault.get(&slot(service)) else { return false };
        match service {
            Service::Linear => saved.trim_start_matches("Bearer ") == rec.access,
            _ => serde_json::from_str::<BTreeMap<String, String>>(&saved).ok().and_then(|f| f.get("token").or_else(|| f.get("bearer")).cloned()).as_deref() == Some(rec.access.as_str()),
        }
    }

    /// Writes the token where the host or tracker reads it.
    fn apply(&self, service: Service, token: &str, bearer: bool, rec: &Record) -> PortResult<()> {
        let value = match service {
            Service::Linear => {
                if bearer {
                    format!("Bearer {token}")
                } else {
                    token.to_string()
                }
            }
            Service::Github => return Ok(()),
            _ => {
                let mut f: BTreeMap<String, String> = BTreeMap::new();
                f.insert("token".into(), token.into());
                if bearer {
                    f.insert("auth".into(), "bearer".into());
                }
                match service {
                    Service::Gitlab => {
                        f.insert("url".into(), rec.server.clone().unwrap_or_else(|| "https://gitlab.com".into()));
                    }
                    Service::Gitea => {
                        f.insert("url".into(), rec.server.clone().unwrap_or_default());
                    }
                    Service::Azure => {
                        f.insert("organization".into(), rec.place.clone().unwrap_or_default());
                    }
                    Service::Jira => {
                        f.remove("token");
                        f.remove("auth");
                        f.insert("site".into(), rec.place.clone().unwrap_or_default());
                        if bearer {
                            f.insert("bearer".into(), token.into());
                            f.insert("cloud".into(), rec.extra.get("cloud").cloned().unwrap_or_default());
                        } else {
                            f.insert("token".into(), token.into());
                            f.insert("email".into(), rec.extra.get("email").cloned().unwrap_or_default());
                        }
                    }
                    _ => {}
                }
                serde_json::to_string(&f).unwrap_or_default()
            }
        };
        self.vault.set(&slot(service), Some(&value))
    }

    fn connect_browser(&self, service: Service, tokens: &Tokens, redirect: &str, server: Option<&str>) -> PortResult<Connection> {
        let ends = self.endpoints(service, server);
        let who = who::whoami(self, service, &ends, &who::Auth::Bearer(tokens.access.clone()), server)?;
        let rec = Record {
            via: Some(LinkVia::Browser),
            source: "browser".into(),
            access: tokens.access.clone(),
            refresh: tokens.refresh.clone(),
            expires_at: tokens.expires_at,
            redirect: redirect.into(),
            server: server.map(String::from),
            place: who.place,
            account: Some(who.account),
            expired: false,
            extra: who.extra,
        };
        self.apply(service, &tokens.access, true, &rec)?;
        self.save(service, &rec)?;
        Ok(self.view(service, Vec::new()))
    }

    fn connect_found(&self, service: Service, login: &FoundLogin) -> PortResult<()> {
        let (token, auth, server, mut extra) = self.found_token(service, &login.id)?;
        let bearer = matches!(auth, who::Auth::Bearer(_));
        let ends = self.endpoints(service, server.as_deref());
        let who = who::whoami(self, service, &ends, &auth, server.as_deref()).map_err(|e| PortError::new(t!("{} didn't accept the sign-in from {}: {}", "{}이(가) {}의 로그인을 받지 않았어요: {}", service.label(), login.source, e.0)))?;
        extra.extend(who.extra);
        let rec = Record {
            via: Some(login.via),
            source: login.id.clone(),
            access: token.clone(),
            server,
            place: who.place,
            account: Some(who.account),
            extra,
            ..Record::default()
        };
        self.apply(service, &token, bearer, &rec)?;
        self.save(service, &rec)
    }

    fn found_token(&self, service: Service, id: &str) -> PortResult<FoundToken> {
        let missing = || PortError::new(t!("That sign-in isn't on this Mac any more.", "그 로그인은 이제 이 Mac에 없어요."));
        if let Some(name) = id.strip_prefix("env:") {
            let token = self.tools.env(name).ok_or_else(missing)?;
            let auth = match service {
                Service::Linear => who::Auth::Raw(token.clone()),
                Service::Azure => who::Auth::Basic(String::new(), token.clone()),
                _ => who::Auth::Bearer(token.clone()),
            };
            return Ok((token, auth, None, BTreeMap::new()));
        }
        match (service, id) {
            (Service::Gitlab, "glab") => {
                let token = self.tools.run("glab", &["config", "get", "token", "--host", "gitlab.com"]).filter(|t| !t.is_empty()).ok_or_else(missing)?;
                Ok((token.clone(), who::Auth::Bearer(token), None, BTreeMap::new()))
            }
            (Service::Azure, "az") => {
                let token = self.tools.run("az", &["account", "get-access-token", "--resource", "499b84ac-1321-427f-aa17-267ca6975798", "--query", "accessToken", "-o", "tsv"]).filter(|t| !t.is_empty()).ok_or_else(missing)?;
                Ok((token.clone(), who::Auth::Bearer(token), None, BTreeMap::new()))
            }
            (Service::Jira, "jira-cli") => {
                let (site, email) = jira_cli(self.tools.as_ref()).ok_or_else(missing)?;
                let token = self.tools.env("JIRA_API_TOKEN").ok_or_else(missing)?;
                let extra = BTreeMap::from([("email".to_string(), email.clone()), ("site".to_string(), site.clone())]);
                Ok((token.clone(), who::Auth::Basic(email, token), Some(site), extra))
            }
            _ => Err(missing()),
        }
    }

    /// Sign-ins already on this Mac, looked up at most every half minute.
    fn found(&self) -> BTreeMap<Service, Vec<FoundLogin>> {
        let Ok(mut cache) = self.found.lock() else { return BTreeMap::new() };
        if let Some((at, f)) = cache.as_ref()
            && at.elapsed() < Duration::from_secs(30)
        {
            return f.clone();
        }
        let t = self.tools.as_ref();
        let mut out: BTreeMap<Service, Vec<FoundLogin>> = BTreeMap::new();
        let mut add = |s: Service, id: &str, via: LinkVia, source: &str| out.entry(s).or_default().push(FoundLogin { id: id.into(), via, source: source.into() });
        if t.run("glab", &["config", "get", "token", "--host", "gitlab.com"]).is_some_and(|v| !v.is_empty()) {
            add(Service::Gitlab, "glab", LinkVia::Cli, "glab");
        }
        if t.run("az", &["account", "show", "--query", "user.name", "-o", "tsv"]).is_some_and(|v| !v.is_empty()) {
            add(Service::Azure, "az", LinkVia::Cli, "az");
        }
        if jira_cli(t).is_some() && t.env("JIRA_API_TOKEN").is_some() {
            add(Service::Jira, "jira-cli", LinkVia::Cli, "jira");
        }
        for (s, name) in [(Service::Linear, "LINEAR_API_KEY"), (Service::Gitlab, "GITLAB_TOKEN"), (Service::Azure, "AZURE_DEVOPS_EXT_PAT")] {
            if t.env(name).is_some() {
                add(s, &format!("env:{name}"), LinkVia::Env, name);
            }
        }
        *cache = Some((Instant::now(), out.clone()));
        out
    }

    /// Renews a browser sign-in close to running out, or reads a tool's token again.
    fn renew(&self, service: Service, force: bool) -> PortResult<()> {
        let Some(mut rec) = self.record(service) else { return Ok(()) };
        if rec.expired || !self.slot_matches(service, &rec) {
            return Ok(());
        }
        match rec.via {
            Some(LinkVia::Browser) => {
                let due = rec.expires_at.is_some_and(|at| at - oauth::now_ms() < RENEW_AHEAD_MS);
                if !due && !force {
                    return Ok(());
                }
                let Some(refresh) = rec.refresh.clone() else {
                    if rec.expires_at.is_some_and(|at| at <= oauth::now_ms()) {
                        rec.expired = true;
                        self.save(service, &rec)?;
                    }
                    return Ok(());
                };
                let Ok((client, _)) = self.client(service, rec.server.as_deref()) else { return Ok(()) };
                let ends = self.endpoints(service, rec.server.as_deref());
                match oauth::refresh(self.http.as_ref(), service, &ends, &client, &refresh, &rec.redirect) {
                    Ok(tokens) => {
                        rec.access = tokens.access.clone();
                        rec.refresh = tokens.refresh.or(rec.refresh);
                        rec.expires_at = tokens.expires_at;
                        self.apply(service, &tokens.access, true, &rec)?;
                        self.save(service, &rec)
                    }
                    Err(RefreshError::Refused(_)) => {
                        rec.expired = true;
                        self.save(service, &rec)
                    }
                    Err(RefreshError::Failed(e)) => Err(PortError::new(e)),
                }
            }
            Some(LinkVia::Cli) if matches!(rec.source.as_str(), "glab" | "az") => {
                if !force && rec.extra.get("read_at").and_then(|t| t.parse::<i64>().ok()).is_some_and(|at| oauth::now_ms() - at < 10 * 60 * 1000) {
                    return Ok(());
                }
                match self.found_token(service, &rec.source.clone()) {
                    Ok((token, ..)) => {
                        rec.access = token.clone();
                        rec.extra.insert("read_at".into(), oauth::now_ms().to_string());
                        self.apply(service, &token, true, &rec)?;
                        self.save(service, &rec)
                    }
                    Err(_) => {
                        rec.expired = true;
                        self.save(service, &rec)
                    }
                }
            }
            _ => Ok(()),
        }
    }
}

/// jira-cli's site and email from `~/.config/.jira/.config.yml`.
fn jira_cli(tools: &dyn Tools) -> Option<(String, String)> {
    let text = tools.home_file(".config/.jira/.config.yml")?;
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key).map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())).filter(|v| !v.is_empty());
    let site = value("server:")?;
    Some((site.trim_start_matches("https://").trim_end_matches('/').to_string(), value("login:")?))
}
