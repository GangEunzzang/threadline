//! Connecting Notion: an internal integration's token pasted once, or a browser sign-in with a public integration.
//! Notion's token endpoint wants the client secret, so nothing is shipped: a public integration's ID and secret are the person's own, kept in the keychain.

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
use tl_core::notion::{NotionConnection, NotionItem, NotionLink, NotionSignIn, NotionSignInStarted, NotionVia};
use tl_core::t;

const TOKEN: &str = "notion";
const APP: &str = "notion.client";
const SHIPPED: &str = include_str!("../connect/clients.json");
const SIGN_IN_LIMIT: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Saved {
    token: String,
    #[serde(default)]
    via: NotionVia,
    #[serde(default)]
    workspace: Option<String>,
    /// The workspace's emoji or the address of its picture, when Notion gave one at sign-in.
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    integration: Option<String>,
    #[serde(default)]
    refresh: Option<String>,
    #[serde(default)]
    revoked: bool,
    #[serde(default)]
    pages: u32,
    #[serde(default)]
    databases: u32,
    #[serde(default)]
    more: bool,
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
    base: String,
    port: u16,
    pending: Mutex<HashMap<String, Arc<Pending>>>,
    seq: AtomicU64,
}

#[derive(Clone)]
pub struct Notion {
    inner: Arc<Inner>,
}

impl Notion {
    /// The keychain and curl. `THREADLINE_NOTION_BASE` points every request at a stand-in server.
    pub fn system() -> Self {
        let port = std::env::var("THREADLINE_OAUTH_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(oauth::PORT);
        Self::new(Arc::new(crate::http::Curl), Arc::new(crate::connect::tools::KeychainVault), &super::base(), port)
    }

    pub fn new(http: Arc<dyn Http>, vault: Arc<dyn Vault>, base: &str, port: u16) -> Self {
        Self { inner: Arc::new(Inner { http, vault, base: base.trim_end_matches('/').to_string(), port, pending: Mutex::default(), seq: AtomicU64::new(1) }) }
    }

    fn saved(&self) -> Option<Saved> {
        self.inner.vault.get(TOKEN).and_then(|v| serde_json::from_str::<Saved>(&v).ok()).filter(|s| !s.token.is_empty())
    }

    fn save(&self, s: &Saved) -> Result<(), String> {
        self.inner.vault.set(TOKEN, Some(&serde_json::to_string(s).unwrap_or_default())).map_err(|e| e.0)
    }

    /// The public integration to sign in with: an environment override, the one saved here, or one shipped with both halves.
    fn app(&self) -> Option<App> {
        if let (Ok(id), Ok(secret)) = (std::env::var("THREADLINE_CLIENT_ID_NOTION"), std::env::var("THREADLINE_CLIENT_SECRET_NOTION"))
            && !id.is_empty()
            && !secret.is_empty()
        {
            return Some(App { id, secret });
        }
        if let Some(a) = self.inner.vault.get(APP).and_then(|v| serde_json::from_str::<App>(&v).ok()).filter(|a| !a.id.is_empty() && !a.secret.is_empty()) {
            return Some(a);
        }
        let shipped: serde_json::Value = serde_json::from_str(SHIPPED).unwrap_or_default();
        let text = |k: &str| shipped["notion"][k].as_str().filter(|s| !s.is_empty()).map(String::from);
        Some(App { id: text("client_id")?, secret: text("client_secret")? })
    }

    pub fn redirect(&self) -> String {
        format!("http://localhost:{}/callback", if self.inner.port == 0 { oauth::PORT } else { self.inner.port })
    }

    pub fn connection(&self) -> NotionConnection {
        let mut c = NotionConnection { browser_ready: self.app().is_some(), redirect: self.redirect(), ..NotionConnection::default() };
        if let Some(s) = self.saved() {
            c.state = if s.revoked { NotionLink::Revoked } else { NotionLink::Connected };
            c.via = Some(s.via);
            c.workspace = s.workspace;
            c.icon = s.icon.map(|i| if i.starts_with('/') { super::view::picture(&i) } else { i });
            c.integration = s.integration;
            c.pages = s.pages;
            c.databases = s.databases;
            c.more = s.more;
            if s.revoked {
                c.issue = Some(Fail::Unauthorized.issue(None));
            }
        }
        c
    }

    pub fn client(&self) -> Res<Client> {
        match self.saved() {
            Some(s) if s.revoked && !self.renew() => Err(Fail::Unauthorized),
            Some(s) => Ok(Client::new(self.inner.http.clone(), &self.inner.base, &s.token)),
            None => Err(Fail::NotConnected),
        }
    }

    /// Trades a browser sign-in's refresh token for a new access token. False when there is nothing to renew with or Notion says no.
    pub fn renew(&self) -> bool {
        let Some(mut saved) = self.saved().filter(|s| s.via == NotionVia::Browser) else { return false };
        let (Some(refresh), Some(app)) = (saved.refresh.clone(), self.app()) else { return false };
        let req = Request::new("POST", format!("{}/v1/oauth/token", self.inner.base)).header("Authorization", basic(&app.id, &app.secret)).header("Notion-Version", super::VERSION).json(json!({ "grant_type": "refresh_token", "refresh_token": refresh }));
        let Ok(v) = crate::http::call(self.inner.http.as_ref(), req) else { return false };
        let Some(token) = v["access_token"].as_str().filter(|t| !t.is_empty()) else { return false };
        saved.token = token.to_string();
        saved.refresh = v["refresh_token"].as_str().map(String::from).or(saved.refresh);
        saved.revoked = false;
        self.save(&saved).is_ok()
    }

    /// Runs `f` with the client. A browser sign-in that ran out is renewed once and `f` runs again; a token Notion still turns down is remembered.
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

    /// Remembers that Notion turned the token down, so every screen offers to connect again.
    pub fn note(&self, fail: &Fail) {
        if *fail == Fail::Unauthorized
            && let Some(mut s) = self.saved()
            && !s.revoked
        {
            s.revoked = true;
            let _ = self.save(&s);
        }
    }

    fn finish(&self, mut saved: Saved) -> Result<NotionConnection, String> {
        let client = Client::new(self.inner.http.clone(), &self.inner.base, &saved.token);
        let (name, workspace) = client.me().map_err(|f| match f {
            Fail::Unauthorized => t!("Notion didn't accept that token. Copy it again from the integration's Configuration tab.", "Notion이 그 토큰을 받지 않았어요. 통합의 구성 탭에서 다시 복사해 주세요."),
            other => other.text(),
        })?;
        saved.integration = name;
        saved.workspace = workspace.or(saved.workspace);
        saved.revoked = false;
        // Notion may hand back fewer than asked for at a time, so the count follows its cursors instead of trusting one answer.
        if let Ok((shared, more)) = client.shared(super::SHARED_LIMIT) {
            saved.pages = shared.iter().filter(|o| o["object"] == "page").count() as u32;
            saved.databases = shared.len() as u32 - saved.pages;
            saved.more = more;
        }
        self.save(&saved)?;
        Ok(self.connection())
    }

    /// Checks an internal integration's token with Notion and saves it in the keychain.
    pub fn connect_token(&self, token: &str) -> Result<NotionConnection, String> {
        let token = token.trim();
        if token.is_empty() {
            return Err(t!("Paste the integration's token first.", "먼저 통합의 토큰을 붙여 넣어 주세요."));
        }
        self.finish(Saved { token: token.to_string(), via: NotionVia::Token, ..Saved::default() })
    }

    /// Counts again what the integration can see, after pages were shared with it.
    pub fn recount(&self) -> Result<NotionConnection, String> {
        match self.saved() {
            Some(s) => self.finish(Saved { revoked: false, ..s }),
            None => Ok(self.connection()),
        }
    }

    /// Saves a public integration's client ID and secret, so browser sign-in can start.
    pub fn register(&self, id: &str, secret: &str) -> Result<NotionConnection, String> {
        let (id, secret) = (id.trim(), secret.trim());
        if id.is_empty() || secret.is_empty() {
            return Err(t!("Enter both the client ID and the client secret.", "클라이언트 ID와 시크릿을 모두 입력해 주세요."));
        }
        self.inner.vault.set(APP, Some(&serde_json::to_string(&App { id: id.into(), secret: secret.into() }).unwrap_or_default())).map_err(|e| e.0)?;
        Ok(self.connection())
    }

    pub fn start(&self) -> Result<NotionSignInStarted, String> {
        let app = self.app().ok_or_else(|| t!("Save a public integration's client ID and secret first.", "먼저 공개 통합의 클라이언트 ID와 시크릿을 저장해 주세요."))?;
        self.cancel_all();
        let loopback = Loopback::bind(self.inner.port).map_err(|e| e.0)?;
        let redirect = loopback.redirect.replace("127.0.0.1", "localhost");
        let state = Pkce::new().state;
        let url = format!("{}/v1/oauth/authorize?client_id={}&response_type=code&owner=user&redirect_uri={}&state={}", self.inner.base, encode(&app.id), encode(&redirect), encode(&state));
        let id = format!("notion-{}", self.inner.seq.fetch_add(1, Ordering::SeqCst));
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

    fn exchange(&self, app: &App, code: &str, redirect: &str) -> Result<NotionConnection, String> {
        let req = Request::new("POST", format!("{}/v1/oauth/token", self.inner.base)).header("Authorization", basic(&app.id, &app.secret)).header("Notion-Version", super::VERSION).json(json!({ "grant_type": "authorization_code", "code": code, "redirect_uri": redirect }));
        let v = crate::http::call(self.inner.http.as_ref(), req).map_err(|e| t!("Notion didn't finish the sign-in: {}", "Notion이 로그인을 마치지 못했어요: {}", e.0))?;
        let token = v["access_token"].as_str().filter(|t| !t.is_empty()).ok_or_else(|| t!("Notion sent no token back.", "Notion이 토큰을 보내지 않았어요."))?;
        self.finish(Saved { token: token.to_string(), via: NotionVia::Browser, workspace: v["workspace_name"].as_str().map(String::from), icon: v["workspace_icon"].as_str().filter(|i| !i.is_empty()).map(String::from), refresh: v["refresh_token"].as_str().map(String::from), ..Saved::default() })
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

    /// Removes the token and the public integration's secret from the keychain.
    pub fn disconnect(&self) -> Result<NotionConnection, String> {
        self.cancel_all();
        self.inner.vault.set(TOKEN, None).map_err(|e| e.0)?;
        self.inner.vault.set(APP, None).map_err(|e| e.0)?;
        Ok(self.connection())
    }

    /// Every page and database shared with the integration, up to `limit`, each with the page it sits in; true when Notion has more.
    pub fn shared(&self, limit: usize) -> Res<(Vec<serde_json::Value>, bool)> {
        self.with(|c| {
            let (mut shared, more) = c.shared(limit)?;
            c.settle_parents(&mut shared);
            Ok((shared, more))
        })
    }

    /// What the integration can see that matches `query`.
    pub fn search(&self, query: &str, cursor: Option<&str>) -> Res<(Vec<NotionItem>, Option<String>)> {
        self.with(|c| c.search(query, cursor, 50))
    }
}
