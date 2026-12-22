//! Connecting Confluence Cloud: an API token pasted once with the site and the account's email, or a browser sign-in with an OAuth 2.0 (3LO) app.
//! Atlassian's token endpoint wants the client secret, so nothing is shipped: the OAuth app's ID and secret are the person's own, kept in the keychain.

use super::{Client, Fail, Res};
use crate::connect::oauth::{self, Callback, Loopback, Pkce};
use crate::connect::tools::Vault;
use crate::http::{basic, encode, Http, Request};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tl_core::confluence::ConfluenceConnection;
use tl_core::notion::{NotionLink, NotionSignIn, NotionSignInStarted, NotionVia};
use tl_core::t;

const TOKEN: &str = "confluence";
const APP: &str = "confluence.client";
const SIGN_IN_LIMIT: Duration = Duration::from_secs(10 * 60);
const AUTH: &str = "https://auth.atlassian.com";
const GATEWAY: &str = "https://api.atlassian.com";
/// What the browser sign-in asks for: pages, spaces, comments, attachments and search, and a refresh token.
pub const SCOPES: &str = "read:page:confluence write:page:confluence read:space:confluence read:comment:confluence write:comment:confluence read:attachment:confluence read:user:confluence read:hierarchical-content:confluence read:content.metadata:confluence search:confluence offline_access";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Saved {
    site: String,
    #[serde(default)]
    email: String,
    token: String,
    #[serde(default)]
    via: NotionVia,
    /// The site's cloud id, when requests go through Atlassian's gateway instead of the site itself.
    #[serde(default)]
    cloud: Option<String>,
    #[serde(default)]
    refresh: Option<String>,
    #[serde(default)]
    user: Option<String>,
    #[serde(default)]
    spaces: u32,
    #[serde(default)]
    revoked: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct App {
    id: String,
    secret: String,
}

struct Pending {
    stop: AtomicBool,
    status: Mutex<NotionSignIn>,
}

struct Inner {
    http: Arc<dyn Http>,
    vault: Arc<dyn Vault>,
    /// A stand-in server every request goes to instead of Atlassian.
    base: Option<String>,
    port: u16,
    pending: Mutex<HashMap<String, Arc<Pending>>>,
    seq: AtomicU64,
}

#[derive(Clone)]
pub struct Confluence {
    inner: Arc<Inner>,
}

/// A site address out of what was typed: `acme`, `acme.atlassian.net`, or a link to any page of it.
pub fn site_of(typed: &str) -> Option<String> {
    let s = typed.trim().trim_start_matches("https://").trim_start_matches("http://");
    let host = s.split(['/', '?', '#']).next().unwrap_or_default().to_lowercase();
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
        return None;
    }
    Some(if host.contains('.') || host.contains(':') { format!("https://{host}") } else { format!("https://{host}.atlassian.net") })
}

impl Confluence {
    pub fn system() -> Self {
        let port = std::env::var("THREADLINE_OAUTH_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(oauth::PORT);
        Self::new(Arc::new(crate::http::Curl), Arc::new(crate::connect::tools::KeychainVault), super::stand_in(), port)
    }

    pub fn new(http: Arc<dyn Http>, vault: Arc<dyn Vault>, base: Option<String>, port: u16) -> Self {
        Self { inner: Arc::new(Inner { http, vault, base, port, pending: Mutex::default(), seq: AtomicU64::new(1) }) }
    }

    fn saved(&self) -> Option<Saved> {
        self.inner.vault.get(TOKEN).and_then(|v| serde_json::from_str::<Saved>(&v).ok()).filter(|s| !s.token.is_empty())
    }

    fn save(&self, s: &Saved) -> Result<(), String> {
        self.inner.vault.set(TOKEN, Some(&serde_json::to_string(s).unwrap_or_default())).map_err(|e| e.0)
    }

    fn app(&self) -> Option<App> {
        if let (Ok(id), Ok(secret)) = (std::env::var("THREADLINE_CLIENT_ID_CONFLUENCE"), std::env::var("THREADLINE_CLIENT_SECRET_CONFLUENCE"))
            && !id.is_empty()
            && !secret.is_empty()
        {
            return Some(App { id, secret });
        }
        self.inner.vault.get(APP).and_then(|v| serde_json::from_str::<App>(&v).ok()).filter(|a| !a.id.is_empty() && !a.secret.is_empty())
    }

    fn auth_base(&self) -> String {
        self.inner.base.clone().unwrap_or_else(|| AUTH.to_string())
    }

    fn gateway(&self) -> String {
        self.inner.base.clone().unwrap_or_else(|| GATEWAY.to_string())
    }

    pub fn redirect(&self) -> String {
        format!("http://localhost:{}/callback", if self.inner.port == 0 { oauth::PORT } else { self.inner.port })
    }

    pub fn connection(&self) -> ConfluenceConnection {
        let mut c = ConfluenceConnection { browser_ready: self.app().is_some(), redirect: self.redirect(), ..ConfluenceConnection::default() };
        if let Some(s) = self.saved() {
            c.state = if s.revoked { NotionLink::Revoked } else { NotionLink::Connected };
            c.via = Some(s.via);
            c.site = Some(s.site);
            c.user = s.user;
            c.email = Some(s.email).filter(|e| !e.is_empty());
            c.spaces = s.spaces;
            if s.revoked {
                c.issue = Some(Fail::Unauthorized.issue(None));
            }
        }
        c
    }

    fn client_for(&self, s: &Saved) -> Client {
        let root = match (&self.inner.base, &s.cloud) {
            (Some(base), _) => format!("{base}/wiki"),
            (None, Some(cloud)) => format!("{GATEWAY}/ex/confluence/{cloud}/wiki"),
            (None, None) => format!("{}/wiki", s.site),
        };
        let auth = match s.via {
            NotionVia::Token => basic(&s.email, &s.token),
            NotionVia::Browser => format!("Bearer {}", s.token),
        };
        Client::new(self.inner.http.clone(), &root, &s.site, &auth, self.inner.base.is_some())
    }

    pub fn client(&self) -> Res<Client> {
        match self.saved() {
            Some(s) if s.revoked && !self.renew() => Err(Fail::Unauthorized),
            Some(_) => self.saved().map(|s| self.client_for(&s)).ok_or(Fail::NotConnected),
            None => Err(Fail::NotConnected),
        }
    }

    /// Trades a browser sign-in's refresh token for a new access token; Atlassian hands out a new refresh token each time.
    pub fn renew(&self) -> bool {
        let Some(mut saved) = self.saved().filter(|s| s.via == NotionVia::Browser) else { return false };
        let (Some(refresh), Some(app)) = (saved.refresh.clone(), self.app()) else { return false };
        let req = Request::new("POST", format!("{}/oauth/token", self.auth_base())).json(json!({ "grant_type": "refresh_token", "client_id": app.id, "client_secret": app.secret, "refresh_token": refresh }));
        let Ok(v) = crate::http::call(self.inner.http.as_ref(), req) else { return false };
        let Some(token) = v["access_token"].as_str().filter(|t| !t.is_empty()) else { return false };
        saved.token = token.to_string();
        saved.refresh = v["refresh_token"].as_str().map(String::from).or(saved.refresh);
        saved.revoked = false;
        self.save(&saved).is_ok()
    }

    /// Runs `f` with the client. A browser sign-in that ran out is renewed once and `f` runs again; a token still turned down is remembered.
    pub fn with<T>(&self, mut f: impl FnMut(&Client) -> Res<T>) -> Res<T> {
        let first = self.client().and_then(|c| f(&c));
        let out = match first {
            Err(Fail::Unauthorized) if self.renew() => self.client().and_then(|c| f(&c)),
            other => other,
        };
        if let Err(fail) = &out {
            self.note(fail);
        }
        out
    }

    pub fn note(&self, fail: &Fail) {
        if *fail == Fail::Unauthorized
            && let Some(mut s) = self.saved()
            && !s.revoked
        {
            s.revoked = true;
            let _ = self.save(&s);
        }
    }

    fn finish(&self, mut saved: Saved) -> Result<ConfluenceConnection, String> {
        let site = saved.site.clone();
        let wrong = || t!("Confluence didn't accept that email and token for {}. Check the email is the one you sign in with, and copy the token again.", "Confluence가 {}에서 그 이메일과 토큰을 받지 않았어요. 로그인에 쓰는 이메일인지 확인하고 토큰을 다시 복사해 주세요.", site);
        let mut who = self.client_for(&saved).me();
        // A token made with scopes only works through Atlassian's gateway, which needs the site's cloud id.
        if matches!(who, Err(Fail::Unauthorized | Fail::NotFound(_))) && saved.via == NotionVia::Token && saved.cloud.is_none() && self.inner.base.is_none() {
            let asked = crate::http::call(self.inner.http.as_ref(), Request::new("GET", format!("{}/_edge/tenant_info", saved.site)));
            if let Some(cloud) = asked.ok().and_then(|v| v["cloudId"].as_str().map(String::from)) {
                let through = Saved { cloud: Some(cloud), ..saved.clone() };
                if let Ok(found) = self.client_for(&through).me() {
                    saved = through;
                    who = Ok(found);
                }
            }
        }
        let (name, email) = who.map_err(|f| match f {
            Fail::Unauthorized | Fail::NotFound(_) => wrong(),
            other => other.text(),
        })?;
        saved.user = name;
        if saved.email.is_empty() {
            saved.email = email.unwrap_or_default();
        }
        saved.revoked = false;
        saved.spaces = self.client_for(&saved).spaces(250).map(|s| s.len() as u32).unwrap_or(0);
        self.save(&saved)?;
        Ok(self.connection())
    }

    /// Checks a site, email and API token with Confluence and saves them in the keychain.
    pub fn connect_token(&self, site: &str, email: &str, token: &str) -> Result<ConfluenceConnection, String> {
        let (email, token) = (email.trim(), token.trim());
        let site = site_of(site).ok_or_else(|| t!("Enter your site's address, like acme.atlassian.net.", "acme.atlassian.net처럼 사이트 주소를 입력해 주세요."))?;
        if email.is_empty() || token.is_empty() {
            return Err(t!("Enter the email you sign in to Atlassian with, and paste the API token.", "Atlassian에 로그인하는 이메일을 입력하고 API 토큰을 붙여 넣어 주세요."));
        }
        if !site.ends_with(".atlassian.net") && self.inner.base.is_none() {
            return Err(t!("Only Confluence Cloud sites (…atlassian.net) can be connected. Data Center and Server aren't supported yet.", "Confluence Cloud 사이트(…atlassian.net)만 연결할 수 있어요. Data Center와 Server는 아직 지원하지 않아요."));
        }
        self.finish(Saved { site, email: email.to_string(), token: token.to_string(), via: NotionVia::Token, ..Saved::default() })
    }

    /// Counts the spaces again.
    pub fn recount(&self) -> Result<ConfluenceConnection, String> {
        match self.saved() {
            Some(s) => self.finish(Saved { revoked: false, ..s }),
            None => Ok(self.connection()),
        }
    }

    /// Saves an OAuth app's client ID and secret, so browser sign-in can start.
    pub fn register(&self, id: &str, secret: &str) -> Result<ConfluenceConnection, String> {
        let (id, secret) = (id.trim(), secret.trim());
        if id.is_empty() || secret.is_empty() {
            return Err(t!("Enter both the client ID and the secret.", "클라이언트 ID와 시크릿을 모두 입력해 주세요."));
        }
        self.inner.vault.set(APP, Some(&serde_json::to_string(&App { id: id.into(), secret: secret.into() }).unwrap_or_default())).map_err(|e| e.0)?;
        Ok(self.connection())
    }

    pub fn start(&self) -> Result<NotionSignInStarted, String> {
        let app = self.app().ok_or_else(|| t!("Save your OAuth app's client ID and secret first.", "먼저 OAuth 앱의 클라이언트 ID와 시크릿을 저장해 주세요."))?;
        self.cancel_all();
        let loopback = Loopback::bind(self.inner.port).map_err(|e| e.0)?;
        let redirect = loopback.redirect.replace("127.0.0.1", "localhost");
        let state = Pkce::new().state;
        let url = format!("{}/authorize?audience=api.atlassian.com&client_id={}&scope={}&redirect_uri={}&state={}&response_type=code&prompt=consent", self.auth_base(), encode(&app.id), encode(SCOPES), encode(&redirect), encode(&state));
        let id = format!("confluence-{}", self.inner.seq.fetch_add(1, Ordering::SeqCst));
        let pending = Arc::new(Pending { stop: AtomicBool::new(false), status: Mutex::new(NotionSignIn::Waiting) });
        let (me, p) = (self.clone(), pending.clone());
        std::thread::spawn(move || {
            let result = loopback.wait(&state, &p.stop, SIGN_IN_LIMIT).map_err(|e| e.0).and_then(|cb| match cb {
                Callback::Code(code) => me.exchange(&app, &code, &redirect),
                Callback::Denied(why) => Err(if why.is_empty() { t!("The sign-in was declined.", "로그인을 거절했어요.") } else { why }),
            });
            if !p.stop.load(Ordering::SeqCst)
                && let Ok(mut s) = p.status.lock()
            {
                *s = match result {
                    Ok(_) => NotionSignIn::Done,
                    Err(message) => NotionSignIn::Failed { message },
                };
            }
        });
        if let Ok(mut all) = self.inner.pending.lock() {
            all.insert(id.clone(), pending);
        }
        Ok(NotionSignInStarted { id, url })
    }

    fn exchange(&self, app: &App, code: &str, redirect: &str) -> Result<ConfluenceConnection, String> {
        let failed = |e: String| t!("Atlassian didn't finish the sign-in: {e}", "Atlassian이 로그인을 마치지 못했어요: {e}");
        let req = Request::new("POST", format!("{}/oauth/token", self.auth_base())).json(json!({ "grant_type": "authorization_code", "client_id": app.id, "client_secret": app.secret, "code": code, "redirect_uri": redirect }));
        let v = crate::http::call(self.inner.http.as_ref(), req).map_err(|e| failed(e.0))?;
        let token = v["access_token"].as_str().filter(|t| !t.is_empty()).ok_or_else(|| failed(t!("no token came back", "토큰이 오지 않았어요")))?.to_string();
        let sites = crate::http::call(self.inner.http.as_ref(), Request::new("GET", format!("{}/oauth/token/accessible-resources", self.gateway())).header("Authorization", format!("Bearer {token}")).header("Accept", "application/json")).map_err(|e| failed(e.0))?;
        let site = sites.as_array().into_iter().flatten().find(|s| s["scopes"].as_array().is_some_and(|sc| sc.iter().any(|x| x.as_str().is_some_and(|x| x.contains("confluence"))))).or_else(|| sites.as_array().and_then(|a| a.first()));
        let site = site.ok_or_else(|| t!("That Atlassian account has no Confluence site this app may open.", "그 Atlassian 계정에는 이 앱이 열 수 있는 Confluence 사이트가 없어요."))?;
        self.finish(Saved { site: site["url"].as_str().unwrap_or_default().trim_end_matches('/').to_string(), token, via: NotionVia::Browser, cloud: site["id"].as_str().map(String::from), refresh: v["refresh_token"].as_str().map(String::from), ..Saved::default() })
    }

    pub fn status(&self, id: &str) -> NotionSignIn {
        let pending = self.inner.pending.lock().ok().and_then(|all| all.get(id).cloned());
        pending.and_then(|p| p.status.lock().ok().map(|s| s.clone())).unwrap_or_else(|| NotionSignIn::Failed { message: t!("That sign-in is gone. Start again.", "그 로그인은 끝났어요. 다시 시작해 주세요.") })
    }

    pub fn cancel(&self, id: &str) {
        if let Some(p) = self.inner.pending.lock().ok().and_then(|mut all| all.remove(id)) {
            p.stop.store(true, Ordering::SeqCst);
        }
    }

    fn cancel_all(&self) {
        for (_, p) in self.inner.pending.lock().map(|mut m| m.drain().collect::<Vec<_>>()).unwrap_or_default() {
            p.stop.store(true, Ordering::SeqCst);
        }
    }

    /// Removes the token and the OAuth app's secret from the keychain.
    pub fn disconnect(&self) -> Result<ConfluenceConnection, String> {
        self.cancel_all();
        self.inner.vault.set(TOKEN, None).map_err(|e| e.0)?;
        self.inner.vault.set(APP, None).map_err(|e| e.0)?;
        Ok(self.connection())
    }
}
