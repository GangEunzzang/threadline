//! Every feature's browser on this Mac, with the log the pane shows and who is in control.

use crate::browser::{Browser, OnChange, Secrets, HEIGHT, WIDTH};
use crate::engine;
use crate::profiles::{self, Store, DEFAULT};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tl_core::agent_browser::{device_presets, AgentProfile, BrowserActor, BrowserCmd, BrowserFrame, BrowserInput, BrowserLogEntry, BrowserReply, BrowserSetup, BrowserState};
use tl_core::app_notes::{page_key, AppNote, NoteAnchor, NotePin};
use tl_core::blocker::{Blocker, BlockerFix, FixAction};
use tl_core::t;

const LOG: usize = 200;
/// How long the agent counts as driving after its last command.
const ACTIVE_MS: i64 = 8_000;
/// The live picture stops when no pane has asked for it this long.
const UNWATCHED_MS: i64 = 10_000;
/// A browser nobody used this long is closed to free memory.
const IDLE_MS: i64 = 30 * 60_000;

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The feature's preview, as the browser needs it.
#[derive(Clone, Debug, Default)]
pub struct Preview {
    pub url: Option<String>,
    pub running: bool,
    pub configured: bool,
    /// The preview's cookies, for a browser that starts with them when the person allowed it.
    pub cookies: Vec<tl_core::browser::Cookie>,
}

#[derive(Default)]
struct Slot {
    browser: Option<Arc<Browser>>,
    /// The profile the open browser runs on.
    profile: String,
    log: VecDeque<BrowserLogEntry>,
    you: bool,
    agent_ms: i64,
    used_ms: i64,
    watched_ms: i64,
}

type Key = (String, String);
type Shared = Arc<Mutex<Slot>>;

pub type Notify = Arc<dyn Fn(&str, &str) + Send + Sync>;
/// Hears secret values as they're loaded or set, so terminals and logs can hide them.
pub type Redact = Arc<dyn Fn(Vec<String>) + Send + Sync>;

pub struct Browsers {
    store: Store,
    slots: Mutex<HashMap<Key, Shared>>,
    notify: Notify,
    /// Opening a browser takes a second or two; one at a time per feature.
    opening: Mutex<()>,
    secrets: Mutex<HashMap<Key, Secrets>>,
    redact: Mutex<Option<Redact>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The ask-and-fix card for a Mac with no browser to drive.
pub fn engine_blocker() -> Blocker {
    Blocker {
        id: "agent-browser-engine".into(),
        title: t!("No browser for agents to drive", "에이전트가 쓸 브라우저가 없어요"),
        detail: t!(
            "Agents drive a headless Chrome. Install Google Chrome, or a small headless Chromium with Playwright (about 100 MB).",
            "에이전트는 화면 없는 Chrome을 몰아요. Google Chrome을 설치하거나, Playwright로 작은 헤드리스 Chromium(약 100MB)을 설치해 주세요."
        ),
        fixes: vec![
            BlockerFix { label: t!("Install headless Chromium", "헤드리스 Chromium 설치"), action: FixAction::Command { command: engine::INSTALL.into() } },
            BlockerFix { label: t!("Get Google Chrome", "Google Chrome 받기"), action: FixAction::Url { url: engine::DOWNLOAD_URL.into() } },
        ],
        probe: None,
    }
}

impl Browsers {
    pub fn new(root: PathBuf, notify: Notify) -> Self {
        Self { store: Store::new(root), slots: Mutex::default(), notify, opening: Mutex::new(()), secrets: Mutex::default(), redact: Mutex::default() }
    }

    pub fn with_redact(self, redact: Redact) -> Self {
        *lock(&self.redact) = Some(redact);
        self
    }

    fn slot(&self, repo: &str, id: &str) -> Shared {
        lock(&self.slots).entry((repo.to_string(), id.to_string())).or_default().clone()
    }

    fn secrets(&self, repo: &str, profile: &str) -> Secrets {
        let key = (repo.to_string(), profile.to_string());
        if let Some(s) = lock(&self.secrets).get(&key) {
            return s.clone();
        }
        let s = self.store.secrets(repo, profile);
        self.hide(&s);
        lock(&self.secrets).insert(key, s.clone());
        s
    }

    fn hide(&self, s: &Secrets) {
        let values: Vec<String> = s.headers.values().cloned().chain(s.auth.iter().map(|(_, p)| p.clone())).collect();
        if let (false, Some(r)) = (values.is_empty(), lock(&self.redact).clone()) {
            r(values);
        }
    }

    /// The feature whose open browser uses a shared profile, other than `id`.
    fn open_in(&self, repo: &str, profile: &str, except: Option<&str>) -> Option<String> {
        if profile == DEFAULT {
            return None;
        }
        let slots: Vec<(Key, Shared)> = lock(&self.slots).iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        slots.into_iter().find_map(|((r, i), slot)| {
            let s = lock(&slot);
            (r == repo && Some(i.as_str()) != except && s.profile == profile && s.browser.as_ref().is_some_and(|b| b.alive())).then_some(i)
        })
    }

    /// Whether the person let agent browsers start with the preview's cookies.
    pub fn preview_cookies(&self, repo: &str) -> bool {
        self.store.preview_cookies(repo)
    }

    pub fn set_preview_cookies(&self, repo: &str, on: bool) -> Result<(), String> {
        self.store.set_preview_cookies(repo, on)
    }

    fn live(&self, repo: &str, id: &str) -> Option<Arc<Browser>> {
        let slot = self.slot(repo, id);
        let mut s = lock(&slot);
        if s.browser.as_ref().is_some_and(|b| !b.alive()) {
            s.browser = None;
        }
        s.browser.clone()
    }

    fn open(&self, repo: &str, id: &str, preview: &Preview) -> Result<Arc<Browser>, String> {
        if let Some(b) = self.live(repo, id) {
            return Ok(b);
        }
        let _one = lock(&self.opening);
        if let Some(b) = self.live(repo, id) {
            return Ok(b);
        }
        let profile = self.store.chosen(repo, id);
        if let Some(other) = self.open_in(repo, &profile, Some(id)) {
            return Err(format!("The {profile} profile is open in {other}'s browser, and a profile runs in one browser at a time. Close it there, or switch this feature to another profile with: threadline browser profile use <name>"));
        }
        let engine = engine::find().ok_or("There's no browser on this Mac for agents to drive. Install Google Chrome, or run: npx -y playwright@latest install --only-shell chromium")?;
        let notify = self.notify.clone();
        let (r, i) = (repo.to_string(), id.to_string());
        let on_change: OnChange = Arc::new(move || notify(&r, &i));
        let dir = self.store.dir(repo, id, &profile);
        let browser = Arc::new(Browser::launch(engine, &dir, self.secrets(repo, &profile), on_change)?);
        let mut seed = self.store.take_seed(&dir);
        if self.store.preview_cookies(repo) {
            seed.extend(preview.cookies.iter().map(profiles::cdp_cookie));
        }
        let _ = browser.seed_cookies(&seed);
        let slot = self.slot(repo, id);
        let mut s = lock(&slot);
        s.browser = Some(browser.clone());
        s.profile = profile;
        Ok(browser)
    }

    fn log(&self, repo: &str, id: &str, entry: BrowserLogEntry) {
        let slot = self.slot(repo, id);
        {
            let mut s = lock(&slot);
            if s.log.len() >= LOG {
                s.log.pop_front();
            }
            s.log.push_back(entry);
        }
        (self.notify)(repo, id);
    }

    pub fn state(&self, repo: &str, id: &str, preview: &Preview) -> BrowserState {
        let slot = self.slot(repo, id);
        let (log, you, agent_ms) = {
            let s = lock(&slot);
            (s.log.iter().cloned().collect(), s.you, s.agent_ms)
        };
        let browser = self.live(repo, id);
        let engine = browser.as_ref().map(|b| b.engine.name.clone()).or_else(|| engine::find().map(|e| e.name));
        let profile = self.store.chosen(repo, id);
        let secrets = self.secrets(repo, &profile);
        let emu = browser.as_ref().map(|b| b.emulation()).unwrap_or_default();
        let (downloads, download_dir) = browser.as_ref().map(|b| b.downloads()).unwrap_or_else(|| (Vec::new(), self.store.dir(repo, id, &profile).join("downloads")));
        let setup = BrowserSetup {
            profiles: self.store.names(repo).into_iter().map(|name| AgentProfile { open_in: self.open_in(repo, &name, Some(id)), name }).collect(),
            profile,
            preview_cookies: self.store.preview_cookies(repo),
            device: emu.device.clone(),
            devices: device_presets(),
            offline: emu.offline,
            color_scheme: emu.color_scheme.clone(),
            reduced_motion: emu.reduced_motion.clone(),
            header_names: secrets.headers.keys().cloned().collect(),
            http_auth: secrets.auth.is_some(),
            download_dir: download_dir.display().to_string(),
        };
        let needs = if engine.is_none() { vec![engine_blocker()] } else { Vec::new() };
        let mut state = BrowserState {
            open: browser.is_some(),
            engine,
            needs,
            you_control: you,
            agent_active: !you && now_ms() - agent_ms < ACTIVE_MS,
            log,
            width: WIDTH,
            height: HEIGHT,
            preview_url: preview.url.clone(),
            preview_running: preview.running,
            preview_configured: preview.configured,
            setup,
            downloads,
            ..BrowserState::default()
        };
        if let Some(b) = browser {
            let (title, url) = b.page();
            let (back, forward) = b.history();
            state.tabs = b.tabs();
            state.title = title;
            state.url = url;
            state.can_back = back;
            state.can_forward = forward;
            state.frame_seq = b.frame_seq();
            state.console_errors = b.errors();
            state.dialog = b.dialog();
            state.width = emu.width;
            state.height = emu.height;
        }
        state
    }

    /// Runs a command from an agent or from the pane, and logs it.
    pub fn run(&self, repo: &str, id: &str, cmd: &BrowserCmd, by: BrowserActor, preview: &Preview) -> Result<BrowserReply, String> {
        let slot = self.slot(repo, id);
        if by == BrowserActor::Agent && !cmd.reads_only() && lock(&slot).you {
            return Err("The person took over this browser. Wait for them to hand it back, or ask them; reading (snapshot, screenshot, console) still works.".into());
        }
        if matches!(cmd, BrowserCmd::Profile { .. } | BrowserCmd::Headers { .. } | BrowserCmd::Credentials { .. }) {
            lock(&slot).used_ms = now_ms();
            let result = self.settings_cmd(repo, id, cmd, preview);
            let (ok, target, detail) = match &result {
                Ok((_, target)) => (true, target.clone(), None),
                Err(e) => (false, None, Some(e.lines().next().unwrap_or("").to_string())),
            };
            if !(cmd.reads_only() && ok) {
                self.log(repo, id, BrowserLogEntry { at_ms: now_ms(), by, kind: cmd.kind().into(), target, ok, detail });
            }
            return result.map(|(r, _)| r);
        }
        if let BrowserCmd::Close = cmd {
            let b = lock(&slot).browser.take();
            drop(b);
            self.log(repo, id, BrowserLogEntry { at_ms: now_ms(), by, kind: "close".into(), target: None, ok: true, detail: None });
            return Ok(BrowserReply { text: "Closed the browser.".into(), data: Value::Null });
        }
        let browser = match cmd {
            BrowserCmd::Open { .. } | BrowserCmd::Goto { .. } | BrowserCmd::TabNew { .. } => self.open(repo, id, preview)?,
            _ => self.live(repo, id).ok_or("The browser isn't open. Open it with: threadline browser open [url]")?,
        };
        {
            let mut s = lock(&slot);
            s.used_ms = now_ms();
            if by == BrowserActor::Agent && !cmd.reads_only() {
                s.agent_ms = now_ms();
            }
        }
        if by == BrowserActor::Agent && !cmd.reads_only() {
            (self.notify)(repo, id);
        }
        let preview_url = preview.url.clone();
        let local_ok = move |url: &str| {
            tl_core::agent_browser::is_local_url(url) || preview_url.as_deref().is_some_and(|p| origin(p).is_some() && origin(p) == origin(url))
        };
        let result = browser.run(cmd, preview.url.as_deref(), &local_ok);
        if !matches!(cmd, BrowserCmd::Snapshot { .. } | BrowserCmd::Console { .. } | BrowserCmd::Network { .. } | BrowserCmd::Tabs | BrowserCmd::Get { .. } | BrowserCmd::Is { .. } | BrowserCmd::Find { .. }) {
            let (ok, target, detail) = match &result {
                Ok((reply, target)) => (true, target.clone(), matches!(cmd, BrowserCmd::Eval { .. }).then(|| reply.text.lines().next().unwrap_or("").to_string())),
                Err(e) => (false, None, Some(e.lines().next().unwrap_or("").to_string())),
            };
            self.log(repo, id, BrowserLogEntry { at_ms: now_ms(), by, kind: cmd.kind().into(), target, ok, detail });
        }
        result.map(|(reply, _)| reply)
    }

    /// Profiles, headers and HTTP sign-in: they belong to the repository's profile, not to one page.
    fn settings_cmd(&self, repo: &str, id: &str, cmd: &BrowserCmd, preview: &Preview) -> Result<(BrowserReply, Option<String>), String> {
        let reply = |text: String, data: Value, target: Option<String>| Ok((BrowserReply { text, data }, target));
        let current = self.store.chosen(repo, id);
        match cmd {
            BrowserCmd::Profile { action, name, from } => match action.as_str() {
                "list" => {
                    let rows: Vec<(String, Option<String>)> = self.store.names(repo).into_iter().map(|n| (n.clone(), self.open_in(repo, &n, Some(id)))).collect();
                    let text = rows
                        .iter()
                        .map(|(n, other)| format!("{}{n}{}{}", if *n == current { "* " } else { "  " }, if n == DEFAULT { " (this feature's own)" } else { "" }, other.as_ref().map(|o| format!(" · open in {o}")).unwrap_or_default()))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let data: Vec<Value> = rows.iter().map(|(n, o)| serde_json::json!({ "name": n, "current": *n == current, "open_in": o })).collect();
                    reply(text, Value::Array(data), None)
                }
                "create" => {
                    let made = self.store.create(repo, name.as_deref().ok_or("Name the profile: profile create <name>")?)?;
                    reply(format!("Made the {made} profile. Use it with: threadline browser profile use {made}"), serde_json::json!({ "name": made }), Some(made))
                }
                "use" => {
                    let want = profiles::clean_name(name.as_deref().ok_or("Name the profile: profile use <name>")?).unwrap_or_default();
                    let want = if want.is_empty() { DEFAULT.to_string() } else { want };
                    if !self.store.exists(repo, &want) {
                        return Err(format!("There's no profile called {want}. Make it with: threadline browser profile create {want}"));
                    }
                    if want == current {
                        return reply(format!("Already on the {want} profile."), Value::Null, Some(want));
                    }
                    if let Some(other) = self.open_in(repo, &want, Some(id)) {
                        return Err(format!("The {want} profile is open in {other}'s browser. Close it there first."));
                    }
                    let slot = self.slot(repo, id);
                    let was = lock(&slot).browser.take();
                    let url = was.as_ref().map(|b| b.page().1).filter(|u| u.starts_with("http"));
                    drop(was);
                    self.store.choose(repo, id, &want)?;
                    let mut text = format!("Switched to the {want} profile.");
                    if let Some(u) = url {
                        let b = self.open(repo, id, preview)?;
                        let local_ok = |_: &str| false;
                        if let Ok((r, _)) = b.run(&BrowserCmd::Goto { url: u }, None, &local_ok) {
                            text = format!("{text}\n{}", r.text);
                        }
                    }
                    reply(text, serde_json::json!({ "profile": want }), Some(want))
                }
                "clone" => {
                    let to = name.as_deref().ok_or("Name the new profile: profile clone <new name> [--from <profile>]")?;
                    let source = from.as_deref().map(|f| profiles::clean_name(f).unwrap_or_else(|_| f.to_string())).unwrap_or_else(|| current.clone());
                    if !self.store.exists(repo, &source) {
                        return Err(format!("There's no profile called {source}."));
                    }
                    let live = if source == current { self.live(repo, id) } else { None };
                    let cookies = live.map(|b| b.cookies());
                    let made = self.store.clone_profile(repo, id, &source, to, cookies)?;
                    lock(&self.secrets).remove(&(repo.to_string(), made.clone()));
                    reply(format!("Copied {source} into a new profile, {made}: its sign-ins, cookies and storage."), serde_json::json!({ "name": made }), Some(format!("{source} → {made}")))
                }
                "delete" => {
                    let gone = profiles::clean_name(name.as_deref().ok_or("Name the profile: profile delete <name>")?)?;
                    if let Some(other) = self.open_in(repo, &gone, None) {
                        return Err(format!("The {gone} profile is open in {other}'s browser. Close it there first."));
                    }
                    self.store.delete(repo, &gone)?;
                    lock(&self.secrets).remove(&(repo.to_string(), gone.clone()));
                    reply(format!("Deleted the {gone} profile and its sign-ins."), Value::Null, Some(gone))
                }
                other => Err(format!("profile takes list, create, use, clone or delete, not {other}.")),
            },
            BrowserCmd::Headers { headers, clear } => {
                let mut s = self.secrets(repo, &current);
                if *clear {
                    s.headers.clear();
                }
                for (k, v) in headers {
                    if k.trim().is_empty() || k.contains([':', '\n', ' ']) {
                        return Err(format!("{k:?} isn't a header name."));
                    }
                    if v.is_empty() {
                        s.headers.remove(k);
                    } else {
                        s.headers.insert(k.clone(), v.clone());
                    }
                }
                self.store.save_secrets(repo, &current, &s)?;
                self.hide(&s);
                lock(&self.secrets).insert((repo.to_string(), current.clone()), s.clone());
                if let Some(b) = self.live(repo, id) {
                    b.set_secrets(s.clone())?;
                }
                let names: Vec<String> = s.headers.keys().cloned().collect();
                let target = if names.is_empty() { "none".to_string() } else { names.join(", ") };
                let text = if names.is_empty() { format!("No extra headers on the {current} profile.") } else { format!("Every request from the {current} profile sends {target}. The values are in the keychain.") };
                reply(text, serde_json::json!({ "headers": names }), Some(target))
            }
            BrowserCmd::Credentials { user, pass, clear } => {
                let mut s = self.secrets(repo, &current);
                s.auth = if *clear {
                    None
                } else {
                    let user = user.as_deref().filter(|u| !u.is_empty()).ok_or("Pass the user name: set credentials <user> <password>")?;
                    Some((user.to_string(), pass.clone().unwrap_or_default()))
                };
                self.store.save_secrets(repo, &current, &s)?;
                self.hide(&s);
                lock(&self.secrets).insert((repo.to_string(), current.clone()), s.clone());
                if let Some(b) = self.live(repo, id) {
                    b.set_secrets(s.clone())?;
                }
                let text = if s.auth.is_some() { format!("Sites that ask for an HTTP sign-in get it from the {current} profile. It's in the keychain.") } else { format!("Removed the HTTP sign-in from the {current} profile.") };
                reply(text, serde_json::json!({ "set": s.auth.is_some() }), None)
            }
            _ => Err("not a settings command".into()),
        }
    }

    /// Clicks and keys from the person on the live picture; using it takes over from the agent.
    pub fn input(&self, repo: &str, id: &str, input: &BrowserInput) -> Result<(), String> {
        let browser = self.live(repo, id).ok_or("The browser isn't open.")?;
        let slot = self.slot(repo, id);
        let took = {
            let mut s = lock(&slot);
            s.used_ms = now_ms();
            let took = !s.you;
            s.you = true;
            took
        };
        let what = browser.input(input)?;
        if took || !matches!(input, BrowserInput::Wheel { .. }) {
            self.log(repo, id, BrowserLogEntry { at_ms: now_ms(), by: BrowserActor::You, kind: "input".into(), target: Some(what), ok: true, detail: None });
        }
        Ok(())
    }

    pub fn control(&self, repo: &str, id: &str, you: bool) {
        let slot = self.slot(repo, id);
        let changed = {
            let mut s = lock(&slot);
            let changed = s.you != you;
            s.you = you;
            changed
        };
        if changed {
            self.log(repo, id, BrowserLogEntry { at_ms: now_ms(), by: BrowserActor::You, kind: if you { "take_over".into() } else { "hand_back".into() }, target: None, ok: true, detail: None });
        }
    }

    /// The element under a point, for a note. Reading the page isn't driving it, so this works while an agent does.
    pub fn probe(&self, repo: &str, id: &str, x: f64, y: f64, deep: bool) -> Result<Option<NoteAnchor>, String> {
        let browser = self.live(repo, id).ok_or("The browser isn't open.")?;
        browser.anchor_at(x, y, deep)
    }

    /// Where the notes written on the page that's open are in the window now.
    pub fn pins(&self, repo: &str, id: &str, notes: &[AppNote]) -> Vec<NotePin> {
        let Some(browser) = self.live(repo, id) else { return Vec::new() };
        let page = page_key(&browser.page().1);
        let here: Vec<(u32, &NoteAnchor)> = notes.iter().filter(|n| n.resolved_ms.is_none() && page_key(&n.anchor.url) == page).map(|n| (n.id, &n.anchor)).collect();
        if here.is_empty() {
            return Vec::new();
        }
        browser.locate(&here).unwrap_or_default()
    }

    pub fn crop(&self, repo: &str, id: &str, anchor: &NoteAnchor) -> Option<String> {
        self.live(repo, id)?.crop(&anchor.rect, (anchor.viewport_width.max(1), anchor.viewport_height.max(1))).ok()
    }

    /// Tells the panes that something they show about this feature's browser changed.
    pub fn changed(&self, repo: &str, id: &str) {
        (self.notify)(repo, id);
    }

    /// The newest picture after `after`; asking keeps the live picture on.
    pub fn frame(&self, repo: &str, id: &str, after: u64) -> Option<BrowserFrame> {
        let browser = self.live(repo, id)?;
        lock(&self.slot(repo, id)).watched_ms = now_ms();
        browser.watch();
        browser.frame(after)
    }

    /// Stops pictures nobody watches and closes browsers nobody used for a while.
    pub fn tick(&self) {
        let slots: Vec<(Key, Shared)> = lock(&self.slots).iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let now = now_ms();
        for ((repo, id), slot) in slots {
            let (browser, watched, used) = {
                let s = lock(&slot);
                (s.browser.clone(), s.watched_ms, s.used_ms.max(s.watched_ms))
            };
            let Some(b) = browser else { continue };
            if !b.alive() || now - used > IDLE_MS {
                lock(&slot).browser = None;
                (self.notify)(&repo, &id);
            } else if b.watching() && now - watched > UNWATCHED_MS {
                b.unwatch();
            }
        }
    }

    pub fn close_all(&self) {
        for slot in lock(&self.slots).values() {
            lock(slot).browser = None;
        }
    }

    /// Runs `tick` every few seconds for as long as the process lives.
    pub fn keep_tidy(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        std::thread::spawn(move || {
            while let Some(b) = me.upgrade() {
                b.tick();
                drop(b);
                std::thread::sleep(Duration::from_secs(3));
            }
        });
    }
}

fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    Some(format!("{}://{}", scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_compare_scheme_and_host() {
        assert_eq!(origin("http://Dev.Test:3000/a?b"), Some("http://dev.test:3000".into()));
        assert_ne!(origin("http://dev.test:3000/"), origin("http://dev.test:3001/"));
        assert_eq!(origin("about:blank"), None);
    }

    #[test]
    fn the_engine_card_offers_an_install_and_a_download() {
        let b = engine_blocker();
        assert!(matches!(&b.fixes[0].action, FixAction::Command { command } if command.contains("playwright")));
        assert!(matches!(&b.fixes[1].action, FixAction::Url { .. }));
    }
}
