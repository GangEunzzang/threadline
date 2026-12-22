//! Every feature's browser on this Mac, with the log the pane shows and who is in control.

use crate::browser::{Browser, OnChange, HEIGHT, WIDTH};
use crate::engine;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tl_core::app_notes::{page_key, AppNote, NoteAnchor, NoteBox, NotePin};
use tl_core::agent_browser::{BrowserActor, BrowserCmd, BrowserFrame, BrowserInput, BrowserLogEntry, BrowserReply, BrowserState};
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
}

#[derive(Default)]
struct Slot {
    browser: Option<Arc<Browser>>,
    log: VecDeque<BrowserLogEntry>,
    you: bool,
    agent_ms: i64,
    used_ms: i64,
    watched_ms: i64,
}

type Key = (String, String);
type Shared = Arc<Mutex<Slot>>;

pub type Notify = Arc<dyn Fn(&str, &str) + Send + Sync>;

pub struct Browsers {
    root: PathBuf,
    slots: Mutex<HashMap<Key, Shared>>,
    notify: Notify,
    /// Opening a browser takes a second or two; one at a time per feature.
    opening: Mutex<()>,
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
        Self { root, slots: Mutex::default(), notify, opening: Mutex::new(()) }
    }

    fn slot(&self, repo: &str, id: &str) -> Shared {
        lock(&self.slots).entry((repo.to_string(), id.to_string())).or_default().clone()
    }

    fn profile(&self, repo: &str, id: &str) -> PathBuf {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        repo.hash(&mut h);
        self.root.join(format!("{:016x}-{id}", h.finish()))
    }

    fn live(&self, repo: &str, id: &str) -> Option<Arc<Browser>> {
        let slot = self.slot(repo, id);
        let mut s = lock(&slot);
        if s.browser.as_ref().is_some_and(|b| !b.alive()) {
            s.browser = None;
        }
        s.browser.clone()
    }

    fn open(&self, repo: &str, id: &str) -> Result<Arc<Browser>, String> {
        if let Some(b) = self.live(repo, id) {
            return Ok(b);
        }
        let _one = lock(&self.opening);
        if let Some(b) = self.live(repo, id) {
            return Ok(b);
        }
        let engine = engine::find().ok_or("There's no browser on this Mac for agents to drive. Install Google Chrome, or run: npx -y playwright@latest install --only-shell chromium")?;
        let notify = self.notify.clone();
        let (r, i) = (repo.to_string(), id.to_string());
        let on_change: OnChange = Arc::new(move || notify(&r, &i));
        let browser = Arc::new(Browser::launch(engine, &self.profile(repo, id), on_change)?);
        lock(&self.slot(repo, id)).browser = Some(browser.clone());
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
        }
        state
    }

    /// Runs a command from an agent or from the pane, and logs it.
    pub fn run(&self, repo: &str, id: &str, cmd: &BrowserCmd, by: BrowserActor, preview: &Preview) -> Result<BrowserReply, String> {
        let slot = self.slot(repo, id);
        if by == BrowserActor::Agent && !cmd.reads_only() && lock(&slot).you {
            return Err("The person took over this browser. Wait for them to hand it back, or ask them; reading (snapshot, screenshot, console) still works.".into());
        }
        if let BrowserCmd::Close = cmd {
            let b = lock(&slot).browser.take();
            drop(b);
            self.log(repo, id, BrowserLogEntry { at_ms: now_ms(), by, kind: "close".into(), target: None, ok: true, detail: None });
            return Ok(BrowserReply { text: "Closed the browser.".into(), data: Value::Null });
        }
        let browser = match cmd {
            BrowserCmd::Open { .. } | BrowserCmd::Goto { .. } | BrowserCmd::TabNew { .. } => self.open(repo, id)?,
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
        if !matches!(cmd, BrowserCmd::Snapshot { .. } | BrowserCmd::Console { .. } | BrowserCmd::Network { .. } | BrowserCmd::Tabs) {
            let (ok, target, detail) = match &result {
                Ok((reply, target)) => (true, target.clone(), matches!(cmd, BrowserCmd::Eval { .. }).then(|| reply.text.lines().next().unwrap_or("").to_string())),
                Err(e) => (false, None, Some(e.lines().next().unwrap_or("").to_string())),
            };
            self.log(repo, id, BrowserLogEntry { at_ms: now_ms(), by, kind: cmd.kind().into(), target, ok, detail });
        }
        result.map(|(reply, _)| reply)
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

    pub fn crop(&self, repo: &str, id: &str, rect: &NoteBox) -> Option<String> {
        self.live(repo, id)?.crop(rect).ok()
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
