//! One headless browser for one feature: its tabs, what they logged, and the commands agents send it.

mod more;

use crate::cdp::{Cdp, Poster, STOPPED};
use crate::engine::{self, Engine, Process};
use crate::keys;
use crate::snapshot::{self, RefBook};
use base64::Engine as _;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tl_core::agent_browser::{parse_ref, BrowserCmd, BrowserDialog, BrowserDownload, BrowserFrame, BrowserInput, BrowserReply, BrowserTab};
use tl_core::app_notes::{NoteAnchor, NoteBox, NotePin};

pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 800;
const KEEP: usize = 200;

#[derive(Clone, Debug)]
struct ConsoleLine {
    level: String,
    text: String,
    at: Option<String>,
}

#[derive(Clone, Debug)]
struct NetLine {
    method: String,
    status: Option<u32>,
    error: Option<String>,
    url: String,
}

#[derive(Default)]
struct Tab {
    target: String,
    session: String,
    title: String,
    url: String,
    refs: RefBook,
    console: VecDeque<ConsoleLine>,
    network: VecDeque<NetLine>,
    requests: HashMap<String, (String, String)>,
    loads: u64,
}

/// What every tab is set up with: the device, the network and the page's own clipboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Emulation {
    pub device: String,
    pub width: u32,
    pub height: u32,
    pub dpr: f64,
    pub mobile: bool,
    pub touch: bool,
    pub user_agent: Option<String>,
    pub offline: bool,
    pub color_scheme: Option<String>,
    pub reduced_motion: Option<String>,
}

impl Default for Emulation {
    fn default() -> Self {
        Self { device: "desktop".into(), width: WIDTH, height: HEIGHT, dpr: 1.0, mobile: false, touch: false, user_agent: None, offline: false, color_scheme: None, reduced_motion: None }
    }
}

/// Headers and HTTP sign-in from the keychain, applied to every tab.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Secrets {
    pub headers: BTreeMap<String, String>,
    pub auth: Option<(String, String)>,
}

#[derive(Default)]
struct State {
    tabs: Vec<Tab>,
    active: usize,
    frame: Option<BrowserFrame>,
    seq: u64,
    casting: Option<String>,
    emu: Emulation,
    secrets: Secrets,
    default_ua: String,
    auth_tries: HashMap<String, u32>,
    dialog: Option<(String, BrowserDialog)>,
    downloads: Vec<(String, BrowserDownload)>,
    download_dir: PathBuf,
    chooser: Option<i64>,
    drag: Option<Value>,
    held: bool,
    clipboard: String,
}

impl State {
    fn tab_by_session(&mut self, session: Option<&str>) -> Option<&mut Tab> {
        let s = session?;
        self.tabs.iter_mut().find(|t| t.session == s)
    }
}

pub type OnChange = Arc<dyn Fn() + Send + Sync>;
type Check = Box<dyn Fn(&Browser) -> bool>;

pub struct Browser {
    pub engine: Engine,
    _process: Process,
    cdp: Cdp,
    state: Arc<Mutex<State>>,
    shots: PathBuf,
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn push<T>(q: &mut VecDeque<T>, v: T) {
    if q.len() >= KEEP {
        q.pop_front();
    }
    q.push_back(v);
}

fn console_text(params: &Value) -> String {
    let args = params.get("args").and_then(Value::as_array).cloned().unwrap_or_default();
    args.iter()
        .map(|a| match a.get("value") {
            Some(Value::String(s)) => s.clone(),
            Some(v) if !v.is_null() => v.to_string(),
            _ => a.get("description").and_then(Value::as_str).unwrap_or_else(|| a.get("type").and_then(Value::as_str).unwrap_or("")).to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One rectangle of a PNG, given as fractions of its width and height.
fn cut_png(bytes: &[u8], (left, top, width, height): (f64, f64, f64, f64)) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("The picture is too large.")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (full_w, full_h) = (frame.width as usize, frame.height as usize);
    let px = frame.line_size / full_w.max(1);
    let x = ((left * full_w as f64).round() as usize).min(full_w.saturating_sub(1));
    let y = ((top * full_h as f64).round() as usize).min(full_h.saturating_sub(1));
    let w = ((width * full_w as f64).round() as usize).clamp(1, full_w - x);
    let h = ((height * full_h as f64).round() as usize).clamp(1, full_h - y);
    let rows: Vec<u8> = buf.chunks_exact(frame.line_size).skip(y).take(h).flat_map(|row| &row[x * px..(x + w) * px]).copied().collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
    enc.set_color(frame.color_type);
    enc.set_depth(frame.bit_depth);
    enc.write_header().and_then(|mut wr| wr.write_image_data(&rows)).map_err(|e| e.to_string())?;
    Ok(out)
}

fn handle_event(state: &Mutex<State>, on_change: &OnChange, poster: &Poster, session: Option<&str>, method: &str, p: &Value) {
    let mut changed = false;
    {
        let mut st = lock(state);
        match method {
            "Target.attachedToTarget" => {
                let info = &p["targetInfo"];
                let target = info["targetId"].as_str().unwrap_or_default().to_string();
                let sid = p["sessionId"].as_str().unwrap_or_default().to_string();
                if info["type"] == "page" && !st.tabs.iter().any(|t| t.target == target) {
                    for (m, params) in [("Page.enable", json!({})), ("Runtime.enable", json!({})), ("Network.enable", json!({})), ("Log.enable", json!({}))] {
                        poster.post(Some(&sid), m, params);
                    }
                    for (m, params) in tab_setup(&st) {
                        poster.post(Some(&sid), m, params);
                    }
                    st.tabs.push(Tab { target, session: sid, title: info["title"].as_str().unwrap_or_default().into(), url: info["url"].as_str().unwrap_or_default().into(), ..Tab::default() });
                    changed = true;
                }
            }
            "Target.targetCreated" => {
                let info = &p["targetInfo"];
                if info["type"] == "page" && info["attached"] != true {
                    poster.post(None, "Target.attachToTarget", json!({ "targetId": info["targetId"], "flatten": true }));
                }
            }
            "Target.targetInfoChanged" => {
                let info = &p["targetInfo"];
                if let Some(tab) = st.tabs.iter_mut().find(|t| info["targetId"].as_str() == Some(t.target.as_str())) {
                    tab.title = info["title"].as_str().unwrap_or_default().into();
                    tab.url = info["url"].as_str().unwrap_or_default().into();
                    changed = true;
                }
            }
            "Target.targetDestroyed" | "Target.detachedFromTarget" => {
                let gone = p["targetId"].as_str().map(str::to_string);
                let before = st.tabs.len();
                st.tabs.retain(|t| Some(&t.target) != gone.as_ref() && p["sessionId"].as_str() != Some(t.session.as_str()));
                if st.tabs.len() != before {
                    st.active = st.active.min(st.tabs.len().saturating_sub(1));
                    changed = true;
                }
            }
            "Page.screencastFrame" => {
                poster.post(session, "Page.screencastFrameAck", json!({ "sessionId": p["sessionId"] }));
                if st.casting.as_deref() == session {
                    st.seq += 1;
                    let seq = st.seq;
                    let width = p["metadata"]["deviceWidth"].as_f64().unwrap_or(f64::from(WIDTH)) as u32;
                    let height = p["metadata"]["deviceHeight"].as_f64().unwrap_or(f64::from(HEIGHT)) as u32;
                    st.frame = Some(BrowserFrame { seq, jpeg_base64: p["data"].as_str().unwrap_or_default().into(), width, height });
                }
            }
            "Page.loadEventFired" => {
                if let Some(tab) = st.tab_by_session(session) {
                    tab.loads += 1;
                    changed = true;
                }
            }
            "Page.frameNavigated" => {
                if p["frame"].get("parentId").is_none()
                    && let Some(tab) = st.tab_by_session(session)
                {
                    tab.url = p["frame"]["url"].as_str().unwrap_or_default().into();
                    changed = true;
                }
            }
            "Runtime.consoleAPICalled" => {
                if let Some(tab) = st.tab_by_session(session) {
                    let level = match p["type"].as_str().unwrap_or("log") {
                        "error" | "assert" => "error",
                        "warning" => "warning",
                        "debug" => "debug",
                        _ => "log",
                    };
                    let frame = &p["stackTrace"]["callFrames"][0];
                    let at = frame["url"].as_str().filter(|u| !u.is_empty()).map(|u| format!("{u}:{}", frame["lineNumber"].as_i64().unwrap_or(0) + 1));
                    push(&mut tab.console, ConsoleLine { level: level.into(), text: console_text(p), at });
                    changed = level == "error";
                }
            }
            "Runtime.exceptionThrown" => {
                if let Some(tab) = st.tab_by_session(session) {
                    let d = &p["exceptionDetails"];
                    let text = d["exception"]["description"].as_str().or(d["text"].as_str()).unwrap_or("Uncaught error").lines().next().unwrap_or("").to_string();
                    let at = d["url"].as_str().filter(|u| !u.is_empty()).map(|u| format!("{u}:{}", d["lineNumber"].as_i64().unwrap_or(0) + 1));
                    push(&mut tab.console, ConsoleLine { level: "error".into(), text, at });
                    changed = true;
                }
            }
            "Log.entryAdded" => {
                if let Some(tab) = st.tab_by_session(session) {
                    let e = &p["entry"];
                    if e["source"] != "network" {
                        let level = if e["level"] == "error" { "error" } else if e["level"] == "warning" { "warning" } else { "log" };
                        push(&mut tab.console, ConsoleLine { level: level.into(), text: e["text"].as_str().unwrap_or_default().into(), at: e["url"].as_str().map(str::to_string) });
                    }
                }
            }
            "Network.requestWillBeSent" => {
                if let Some(tab) = st.tab_by_session(session) {
                    if tab.requests.len() > 2000 {
                        tab.requests.clear();
                    }
                    let r = &p["request"];
                    tab.requests.insert(p["requestId"].as_str().unwrap_or_default().into(), (r["method"].as_str().unwrap_or("GET").into(), r["url"].as_str().unwrap_or_default().into()));
                }
            }
            "Network.responseReceived" => {
                if let Some(tab) = st.tab_by_session(session) {
                    let status = p["response"]["status"].as_u64().unwrap_or(0) as u32;
                    if status >= 400 {
                        let id = p["requestId"].as_str().unwrap_or_default();
                        let method = tab.requests.get(id).map(|r| r.0.clone()).unwrap_or_else(|| "GET".into());
                        push(&mut tab.network, NetLine { method, status: Some(status), error: None, url: p["response"]["url"].as_str().unwrap_or_default().into() });
                    }
                }
            }
            "Page.javascriptDialogOpening" => {
                if let Some(s) = session {
                    let dialog = BrowserDialog {
                        kind: p["type"].as_str().unwrap_or("alert").into(),
                        message: p["message"].as_str().unwrap_or_default().into(),
                        default_prompt: p["defaultPrompt"].as_str().filter(|d| !d.is_empty()).map(str::to_string),
                    };
                    st.dialog = Some((s.to_string(), dialog));
                    changed = true;
                }
            }
            "Page.javascriptDialogClosed" => {
                if st.dialog.take().is_some() {
                    changed = true;
                }
            }
            "Page.fileChooserOpened" => {
                st.chooser = p["backendNodeId"].as_i64();
            }
            "Input.dragIntercepted" => {
                st.drag = Some(p["data"].clone());
            }
            "Browser.downloadWillBegin" | "Page.downloadWillBegin" => {
                let guid = p["guid"].as_str().unwrap_or_default().to_string();
                if !st.downloads.iter().any(|(g, _)| *g == guid) {
                    let name = p["suggestedFilename"].as_str().unwrap_or("download").to_string();
                    let path = st.download_dir.join(&name).display().to_string();
                    if st.downloads.len() >= 50 {
                        st.downloads.remove(0);
                    }
                    st.downloads.push((guid, BrowserDownload { name, path, state: "inProgress".into() }));
                    changed = true;
                }
            }
            "Browser.downloadProgress" | "Page.downloadProgress" => {
                let state = p["state"].as_str().unwrap_or("inProgress").to_string();
                if let Some((_, d)) = st.downloads.iter_mut().find(|(g, _)| Some(g.as_str()) == p["guid"].as_str())
                    && d.state != state
                {
                    if let Some(file) = p["filePath"].as_str() {
                        d.path = file.to_string();
                    }
                    d.state = state;
                    changed = true;
                }
            }
            "Fetch.requestPaused" => {
                poster.post(session, "Fetch.continueRequest", json!({ "requestId": p["requestId"] }));
            }
            "Fetch.authRequired" => {
                let id = p["requestId"].as_str().unwrap_or_default().to_string();
                let tries = {
                    let t = st.auth_tries.entry(id).or_insert(0);
                    *t += 1;
                    *t
                };
                let response = match (&st.secrets.auth, tries) {
                    (Some((user, pass)), 1) => json!({ "response": "ProvideCredentials", "username": user, "password": pass }),
                    _ => json!({ "response": "CancelAuth" }),
                };
                if st.auth_tries.len() > 500 {
                    st.auth_tries.clear();
                }
                poster.post(session, "Fetch.continueWithAuth", json!({ "requestId": p["requestId"], "authChallengeResponse": response }));
            }
            "Runtime.bindingCalled" => {
                if p["name"] == "__tlClipboard" {
                    st.clipboard = p["payload"].as_str().unwrap_or_default().to_string();
                }
            }
            "Page.domContentEventFired" => {
                if !st.clipboard.is_empty() {
                    poster.post(session, "Runtime.evaluate", json!({ "expression": format!("window.__tlClipText = {}", js(&st.clipboard)) }));
                }
            }
            "Network.loadingFailed" => {
                if p["canceled"] != true
                    && let Some(tab) = st.tab_by_session(session)
                {
                    let id = p["requestId"].as_str().unwrap_or_default();
                    let (method, url) = tab.requests.get(id).cloned().unwrap_or_else(|| ("GET".into(), String::new()));
                    push(&mut tab.network, NetLine { method, status: None, error: p["errorText"].as_str().map(str::to_string), url });
                }
            }
            _ => {}
        }
    }
    if changed {
        on_change();
    }
}

/// Keeps clipboard reads and writes inside the page: the Mac's own clipboard is never touched.
const CLIPBOARD_SHIM: &str = r#"(() => {
  if (window.__tlClipShim) return; window.__tlClipShim = true;
  const keep = (t) => { window.__tlClipText = String(t); try { window.__tlClipboard(String(t)); } catch (e) {} };
  const clip = { writeText: async (t) => keep(t), readText: async () => window.__tlClipText ?? '',
    write: async (items) => { for (const i of items) { if (i.types.includes('text/plain')) keep(await (await i.getType('text/plain')).text()); } },
    read: async () => [new ClipboardItem({ 'text/plain': new Blob([window.__tlClipText ?? ''], { type: 'text/plain' }) })] };
  try { Object.defineProperty(Navigator.prototype, 'clipboard', { get: () => clip, configurable: true }); } catch (e) {}
  document.addEventListener('copy', (e) => { const t = e.clipboardData && e.clipboardData.getData('text/plain'); keep(t || String(getSelection())); }, true);
  document.addEventListener('cut', () => keep(String(getSelection())), true);
})()"#;

/// The calls that set a tab up the way the browser is set up now.
fn tab_setup(st: &State) -> Vec<(&'static str, Value)> {
    let e = &st.emu;
    let ua = e.user_agent.clone().unwrap_or_else(|| st.default_ua.clone());
    let mut calls = vec![
        ("Emulation.setDeviceMetricsOverride", json!({ "width": e.width, "height": e.height, "deviceScaleFactor": e.dpr, "mobile": e.mobile })),
        ("Emulation.setTouchEmulationEnabled", json!({ "enabled": e.touch, "maxTouchPoints": if e.touch { 5 } else { 1 } })),
        ("Emulation.setEmitTouchEventsForMouse", json!({ "enabled": e.touch, "configuration": if e.mobile { "mobile" } else { "desktop" } })),
        ("Emulation.setEmulatedMedia", json!({ "features": [
            { "name": "prefers-color-scheme", "value": e.color_scheme.clone().unwrap_or_default() },
            { "name": "prefers-reduced-motion", "value": e.reduced_motion.clone().unwrap_or_default() },
        ] })),
        ("Network.emulateNetworkConditions", json!({ "offline": e.offline, "latency": 0, "downloadThroughput": -1, "uploadThroughput": -1 })),
        ("Network.setExtraHTTPHeaders", json!({ "headers": st.secrets.headers })),
        ("Emulation.setFocusEmulationEnabled", json!({ "enabled": true })),
        ("Runtime.addBinding", json!({ "name": "__tlClipboard" })),
        ("Page.addScriptToEvaluateOnNewDocument", json!({ "source": CLIPBOARD_SHIM })),
        ("Runtime.evaluate", json!({ "expression": CLIPBOARD_SHIM })),
    ];
    if !ua.is_empty() {
        calls.push(("Emulation.setUserAgentOverride", json!({ "userAgent": ua })));
    }
    calls.push(if st.secrets.auth.is_some() { ("Fetch.enable", json!({ "handleAuthRequests": true, "patterns": [{ "urlPattern": "*" }] })) } else { ("Fetch.disable", json!({})) });
    calls
}

fn dialog_line(d: &BrowserDialog) -> String {
    format!(
        "The page opened a{} {}: {}\nAnswer it with: threadline browser dialog accept{} | dismiss",
        if d.kind.starts_with(['a', 'e', 'i', 'o', 'u']) { "n" } else { "" },
        d.kind,
        js(&d.message),
        if d.kind == "prompt" { " [text]" } else { "" }
    )
}

/// A URL as typed: `localhost:3000` and `example.com` get a scheme.
pub fn normalize_url(url: &str) -> String {
    let u = url.trim();
    if u.contains("://") || u.starts_with("about:") || u.starts_with("data:") {
        return u.to_string();
    }
    let host = u.split(['/', ':']).next().unwrap_or("");
    if host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::Ipv4Addr>().is_ok() { format!("http://{u}") } else { format!("https://{u}") }
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", s.chars().take(n).collect::<String>()) } else { s.to_string() }
}

fn js(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// How long one ask for a picture may take before the next one tries again.
const FIRST_PICTURE: Duration = Duration::from_secs(5);

impl Browser {
    pub fn launch(engine: Engine, profile: &Path, secrets: Secrets, on_change: OnChange) -> Result<Self, String> {
        let process = engine::launch(&engine, profile, WIDTH, HEIGHT)?;
        let state: Arc<Mutex<State>> = Arc::default();
        {
            let mut st = lock(&state);
            st.secrets = secrets;
            st.download_dir = profile.join("downloads");
        }
        let events = state.clone();
        let cdp = Cdp::connect(&process.ws, Box::new(move |poster, session, method, params| handle_event(&events, &on_change, poster, session, method, params)))?;
        if let Ok(v) = cdp.call(None, "Browser.getVersion", json!({})) {
            lock(&state).default_ua = v["userAgent"].as_str().unwrap_or_default().replace("HeadlessChrome", "Chrome");
        }
        let downloads = profile.join("downloads");
        let _ = cdp.call(None, "Browser.setDownloadBehavior", json!({ "behavior": "allow", "downloadPath": downloads.display().to_string(), "eventsEnabled": true }));
        cdp.call(None, "Target.setDiscoverTargets", json!({ "discover": true }))?;
        let targets = cdp.call(None, "Target.getTargets", json!({}))?;
        for t in targets["targetInfos"].as_array().cloned().unwrap_or_default() {
            if t["type"] == "page" {
                cdp.call(None, "Target.attachToTarget", json!({ "targetId": t["targetId"], "flatten": true }))?;
            }
        }
        let browser = Self { engine, _process: process, cdp, state, shots: profile.join("screenshots") };
        browser.until(Duration::from_secs(5), |st| !st.tabs.is_empty())?;
        let first = lock(&browser.state).tabs.first().map(|t| t.session.clone());
        let answers = first.is_some_and(|s| browser.cdp.call_for(Some(&s), "Runtime.evaluate", json!({ "expression": "1" }), Duration::from_secs(5)).is_ok());
        if !answers {
            browser.new_tab(None)?;
        }
        Ok(browser)
    }

    pub fn alive(&self) -> bool {
        self.cdp.alive()
    }

    fn until(&self, wait: Duration, mut done: impl FnMut(&State) -> bool) -> Result<bool, String> {
        let started = Instant::now();
        loop {
            if done(&lock(&self.state)) {
                return Ok(true);
            }
            if !self.alive() {
                return Err("The browser closed.".into());
            }
            if started.elapsed() > wait {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn session(&self) -> Result<String, String> {
        let st = lock(&self.state);
        st.tabs.get(st.active).map(|t| t.session.clone()).ok_or_else(|| "The browser has no tab open. Open one with: threadline browser open <url>".into())
    }

    fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let s = self.session()?;
        let state = self.state.clone();
        self.cdp.call_unless(Some(&s), method, params, Duration::from_secs(30), &move || lock(&state).dialog.is_some())
    }

    pub fn dialog(&self) -> Option<BrowserDialog> {
        lock(&self.state).dialog.as_ref().map(|(_, d)| d.clone())
    }

    pub fn emulation(&self) -> Emulation {
        lock(&self.state).emu.clone()
    }

    pub fn secrets(&self) -> Secrets {
        lock(&self.state).secrets.clone()
    }

    pub fn downloads(&self) -> (Vec<BrowserDownload>, PathBuf) {
        let st = lock(&self.state);
        (st.downloads.iter().map(|(_, d)| d.clone()).collect(), st.download_dir.clone())
    }

    /// Sets every open tab up again after the device, network or secrets changed.
    fn apply(&self) -> Result<(), String> {
        let (sessions, calls) = {
            let st = lock(&self.state);
            (st.tabs.iter().map(|t| t.session.clone()).collect::<Vec<_>>(), tab_setup(&st))
        };
        for s in sessions {
            for (m, params) in &calls {
                if *m == "Page.addScriptToEvaluateOnNewDocument" || *m == "Runtime.addBinding" || *m == "Runtime.evaluate" {
                    continue;
                }
                self.cdp.call(Some(&s), m, params.clone())?;
            }
        }
        Ok(())
    }

    pub fn set_secrets(&self, secrets: Secrets) -> Result<(), String> {
        lock(&self.state).secrets = secrets;
        self.apply()
    }

    /// Cookies the browser starts with, such as the preview's.
    pub fn seed_cookies(&self, cookies: &[Value]) -> Result<(), String> {
        if cookies.is_empty() {
            return Ok(());
        }
        self.cdp.call(None, "Storage.setCookies", json!({ "cookies": cookies })).map(|_| ())
    }

    pub fn cookies(&self) -> Vec<Value> {
        self.cdp.call(None, "Storage.getCookies", json!({})).ok().and_then(|v| v["cookies"].as_array().cloned()).unwrap_or_default()
    }

    fn eval(&self, expression: &str) -> Result<Value, String> {
        let r = self.call("Runtime.evaluate", json!({ "expression": expression, "returnByValue": true, "awaitPromise": true }))?;
        if let Some(e) = r.get("exceptionDetails") {
            let msg = e["exception"]["description"].as_str().or(e["text"].as_str()).unwrap_or("It threw an error.");
            return Err(msg.lines().next().unwrap_or(msg).to_string());
        }
        Ok(r["result"]["value"].clone())
    }

    pub fn page(&self) -> (String, String) {
        let st = lock(&self.state);
        st.tabs.get(st.active).map(|t| (t.title.clone(), t.url.clone())).unwrap_or_default()
    }

    /// Reads the title and address from the page itself; target events can lag behind a navigation.
    fn refresh_page(&self) {
        let fresh = self.eval("JSON.stringify([document.title, location.href])").ok().and_then(|v| v.as_str().and_then(|s| serde_json::from_str::<(String, String)>(s).ok()));
        if let Some((title, url)) = fresh {
            let mut st = lock(&self.state);
            let active = st.active;
            if let Some(tab) = st.tabs.get_mut(active) {
                tab.title = title;
                tab.url = url;
            }
        }
    }

    fn page_line(&self) -> String {
        self.refresh_page();
        let (title, url) = self.page();
        let url = short(&url, 160);
        if title.is_empty() || title == url { format!("Page: {url}") } else { format!("Page: {title} — {url}") }
    }

    pub fn tabs(&self) -> Vec<BrowserTab> {
        let st = lock(&self.state);
        st.tabs.iter().enumerate().map(|(i, t)| BrowserTab { index: i as u32 + 1, title: t.title.clone(), url: t.url.clone(), active: i == st.active }).collect()
    }

    pub fn errors(&self) -> u32 {
        let st = lock(&self.state);
        st.tabs.get(st.active).map(|t| t.console.iter().filter(|c| c.level == "error").count() as u32).unwrap_or(0)
    }

    pub fn history(&self) -> (bool, bool) {
        let Ok(h) = self.call("Page.getNavigationHistory", json!({})) else { return (false, false) };
        let i = h["currentIndex"].as_i64().unwrap_or(0);
        let n = h["entries"].as_array().map_or(0, |e| e.len() as i64);
        (i > 0, i + 1 < n)
    }

    /// Starts sending pictures of the active tab, once per tab.
    pub fn watch(&self) {
        let Ok(session) = self.session() else { return };
        let old = {
            let mut st = lock(&self.state);
            if st.casting.as_deref() == Some(session.as_str()) {
                // A page that is still loading can refuse the first still, and one that never repaints sends no frame: ask again until there is a picture.
                let blank = st.frame.is_none();
                drop(st);
                if blank
                    && let Err(e) = self.refresh_frame()
                {
                    eprintln!("threadline-daemon: no first browser picture yet: {e}");
                }
                return;
            }
            st.casting.replace(session.clone())
        };
        if let Some(old) = old {
            let _ = self.cdp.call(Some(&old), "Page.stopScreencast", json!({}));
        }
        if let Err(e) = self.cdp.call_for(Some(&session), "Page.startScreencast", json!({ "format": "jpeg", "quality": 70, "maxWidth": 1600, "maxHeight": 1600, "everyNthFrame": 1 }), FIRST_PICTURE) {
            // Not casting after all: the next ask starts it again.
            eprintln!("threadline-daemon: browser pictures did not start: {e}");
            let mut st = lock(&self.state);
            if st.casting.as_deref() == Some(session.as_str()) {
                st.casting = None;
            }
            return;
        }
        if lock(&self.state).frame.is_none()
            && let Err(e) = self.refresh_frame()
        {
            eprintln!("threadline-daemon: no first browser picture yet: {e}");
        }
    }

    pub fn unwatch(&self) {
        let old = lock(&self.state).casting.take();
        if let Some(old) = old {
            let _ = self.cdp.call(Some(&old), "Page.stopScreencast", json!({}));
        }
    }

    pub fn watching(&self) -> bool {
        lock(&self.state).casting.is_some()
    }

    /// A still picture, for when the page hasn't painted since the pane opened.
    fn refresh_frame(&self) -> Result<(), String> {
        // The pane asks again several times a second, so a still that doesn't come is given up on soon, not after the usual half minute.
        let session = self.session()?;
        let shot = self.cdp.call_for(Some(&session), "Page.captureScreenshot", json!({ "format": "jpeg", "quality": 70 }), FIRST_PICTURE)?;
        let mut st = lock(&self.state);
        st.seq += 1;
        let seq = st.seq;
        let (width, height) = (st.emu.width, st.emu.height);
        st.frame = Some(BrowserFrame { seq, jpeg_base64: shot["data"].as_str().unwrap_or_default().into(), width, height });
        Ok(())
    }

    pub fn frame(&self, after: u64) -> Option<BrowserFrame> {
        let st = lock(&self.state);
        st.frame.as_ref().filter(|f| f.seq > after).cloned()
    }

    pub fn frame_seq(&self) -> u64 {
        lock(&self.state).seq
    }

    fn loads(&self) -> u64 {
        let st = lock(&self.state);
        st.tabs.get(st.active).map_or(0, |t| t.loads)
    }

    /// Lets a click's navigation or re-render land before answering.
    fn settle(&self) {
        std::thread::sleep(Duration::from_millis(120));
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            if self.dialog().is_some() {
                return;
            }
            match self.eval("document.readyState") {
                Ok(Value::String(s)) if s == "complete" => break,
                Err(_) => {}
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        self.refresh_page();
        if self.watching() {
            let _ = self.refresh_frame();
        }
    }

    fn navigate(&self, url: &str) -> Result<(), String> {
        let r = self.call("Page.navigate", json!({ "url": url }))?;
        if let Some(err) = r.get("errorText").and_then(Value::as_str) {
            return Err(format!("Couldn't open {url}: {err}"));
        }
        self.settle();
        Ok(())
    }

    /// The element a ref or a CSS selector names, as a DOM backend node, with a label for logs.
    fn resolve(&self, target: &str) -> Result<(i64, String), String> {
        if let Some(n) = parse_ref(target) {
            let st = lock(&self.state);
            let tab = st.tabs.get(st.active).ok_or("No tab is open.")?;
            let e = tab.refs.get(n).ok_or_else(|| format!("e{n} isn't from a snapshot of this tab. Take one with: threadline browser snapshot"))?;
            return Ok((e.node, e.label()));
        }
        let doc = self.call("DOM.getDocument", json!({ "depth": 0 }))?;
        let root = doc["root"]["nodeId"].clone();
        let found = self.call("DOM.querySelector", json!({ "nodeId": root, "selector": target })).map_err(|e| format!("{target} isn't a ref (like e3) or a CSS selector: {e}"))?;
        let node = found["nodeId"].as_i64().unwrap_or(0);
        if node == 0 {
            return Err(format!("Nothing on the page matches {target}."));
        }
        let d = self.call("DOM.describeNode", json!({ "nodeId": node }))?;
        Ok((d["node"]["backendNodeId"].as_i64().unwrap_or(0), target.to_string()))
    }

    fn gone(label: &str) -> String {
        format!("{label} isn't on the page any more. Take a new snapshot.")
    }

    fn center(&self, node: i64, label: &str) -> Result<(f64, f64), String> {
        self.call("DOM.scrollIntoViewIfNeeded", json!({ "backendNodeId": node })).map_err(|_| Self::gone(label))?;
        let q = self.call("DOM.getContentQuads", json!({ "backendNodeId": node })).map_err(|_| Self::gone(label))?;
        let quad = q["quads"].as_array().and_then(|a| a.first()).and_then(Value::as_array).ok_or_else(|| format!("{label} isn't visible, so it can't be clicked."))?;
        let n: Vec<f64> = quad.iter().filter_map(Value::as_f64).collect();
        if n.len() < 8 {
            return Err(format!("{label} isn't visible."));
        }
        Ok(((n[0] + n[2] + n[4] + n[6]) / 4.0, (n[1] + n[3] + n[5] + n[7]) / 4.0))
    }

    fn call_on(&self, node: i64, label: &str, function: &str, args: &[Value]) -> Result<Value, String> {
        let obj = self.call("DOM.resolveNode", json!({ "backendNodeId": node })).map_err(|_| Self::gone(label))?;
        let id = obj["object"]["objectId"].clone();
        let args: Vec<Value> = args.iter().map(|a| json!({ "value": a })).collect();
        let r = self.call("Runtime.callFunctionOn", json!({ "objectId": id, "functionDeclaration": function, "arguments": args, "returnByValue": true, "awaitPromise": true }))?;
        if let Some(e) = r.get("exceptionDetails") {
            return Err(e["exception"]["description"].as_str().unwrap_or("It threw an error.").lines().next().unwrap_or("").to_string());
        }
        Ok(r["result"]["value"].clone())
    }

    fn mouse(&self, kind: &str, x: f64, y: f64, clicks: u32) -> Result<(), String> {
        let button = if kind == "mouseMoved" { "none" } else { "left" };
        self.call("Input.dispatchMouseEvent", json!({ "type": kind, "x": x, "y": y, "button": button, "clickCount": clicks })).map(|_| ())
    }

    pub fn click_at(&self, x: f64, y: f64) -> Result<(), String> {
        self.mouse("mouseMoved", x, y, 0)?;
        self.mouse("mousePressed", x, y, 1)?;
        self.mouse("mouseReleased", x, y, 1)
    }

    fn focus(&self, node: i64, label: &str) -> Result<(), String> {
        self.call("DOM.focus", json!({ "backendNodeId": node })).map(|_| ()).map_err(|_| format!("{label} can't take typing."))
    }

    pub fn key(&self, spec: &str) -> Result<(), String> {
        let k = keys::parse(spec)?;
        let mut down = json!({ "type": if k.text.is_some() { "keyDown" } else { "rawKeyDown" }, "key": k.key, "code": k.code, "windowsVirtualKeyCode": k.key_code, "modifiers": k.modifiers });
        if let Some(t) = &k.text {
            down["text"] = json!(t);
            down["unmodifiedText"] = json!(t);
        }
        self.call("Input.dispatchKeyEvent", down)?;
        self.call("Input.dispatchKeyEvent", json!({ "type": "keyUp", "key": k.key, "code": k.code, "windowsVirtualKeyCode": k.key_code, "modifiers": k.modifiers })).map(|_| ())
    }

    pub fn insert(&self, text: &str) -> Result<(), String> {
        self.call("Input.insertText", json!({ "text": text })).map(|_| ())
    }

    pub fn wheel(&self, x: f64, y: f64, dx: f64, dy: f64) -> Result<(), String> {
        self.call("Input.dispatchMouseEvent", json!({ "type": "mouseWheel", "x": x, "y": y, "deltaX": dx, "deltaY": dy })).map(|_| ())
    }

    fn new_tab(&self, url: Option<&str>) -> Result<(), String> {
        let r = self.cdp.call(None, "Target.createTarget", json!({ "url": url.unwrap_or("about:blank") }))?;
        let target = r["targetId"].as_str().unwrap_or_default().to_string();
        if !self.until(Duration::from_secs(5), |st| st.tabs.iter().any(|t| t.target == target))? {
            self.cdp.call(None, "Target.attachToTarget", json!({ "targetId": target, "flatten": true }))?;
            self.until(Duration::from_secs(5), |st| st.tabs.iter().any(|t| t.target == target))?;
        }
        let mut st = lock(&self.state);
        if let Some(i) = st.tabs.iter().position(|t| t.target == target) {
            st.active = i;
        }
        Ok(())
    }

    fn pick_tab(&self, index: u32) -> Result<String, String> {
        let st = lock(&self.state);
        let i = index.checked_sub(1).map(|i| i as usize).filter(|i| *i < st.tabs.len()).ok_or_else(|| format!("There's no tab {index}; {} open. List them with: threadline browser tabs", st.tabs.len()))?;
        Ok(st.tabs[i].target.clone())
    }

    fn new_errors(&self, before: usize) -> String {
        let st = lock(&self.state);
        let Some(tab) = st.tabs.get(st.active) else { return String::new() };
        let errs: Vec<&ConsoleLine> = tab.console.iter().filter(|c| c.level == "error").collect();
        let fresh = &errs[before.min(errs.len())..];
        match fresh.len() {
            0 => String::new(),
            1 => format!("\n1 new console error: {}", short(&fresh[0].text, 200)),
            n => format!("\n{n} new console errors; the last: {}", short(&fresh[n - 1].text, 200)),
        }
    }

    /// Runs one command. `local_ok` says whether the page may run JavaScript from an agent (it's the app under development).
    pub fn run(&self, cmd: &BrowserCmd, default_url: Option<&str>, local_ok: &dyn Fn(&str) -> bool) -> Result<(BrowserReply, Option<String>), String> {
        if !matches!(cmd, BrowserCmd::Dialog { .. } | BrowserCmd::Snapshot { .. } | BrowserCmd::Console { .. } | BrowserCmd::Network { .. } | BrowserCmd::Tabs | BrowserCmd::Screenshot { .. })
            && let Some(d) = self.dialog()
        {
            return Err(format!("{}\nAnswer it first.", dialog_line(&d)));
        }
        let result = self.run_one(cmd, default_url, local_ok);
        let dialog = if matches!(cmd, BrowserCmd::Dialog { .. }) { None } else { self.dialog() };
        match (result, dialog) {
            (Err(_), Some(d)) => Ok((BrowserReply { text: dialog_line(&d), data: json!({ "dialog": d }) }, Some(d.kind))),
            (Ok((mut reply, target)), Some(d)) => {
                reply.text = format!("{}\n{}", reply.text, dialog_line(&d));
                Ok((reply, target))
            }
            (Err(e), None) if e == STOPPED => Err("The page stopped answering.".into()),
            (other, _) => other,
        }
    }

    fn run_one(&self, cmd: &BrowserCmd, default_url: Option<&str>, local_ok: &dyn Fn(&str) -> bool) -> Result<(BrowserReply, Option<String>), String> {
        let errors_before = self.errors() as usize;
        let ok = |text: String, data: Value, target: Option<String>| Ok((BrowserReply { text, data }, target));
        match cmd {
            BrowserCmd::Open { url } => {
                let url = url.as_deref().or(default_url).map(normalize_url).ok_or("Name a URL: threadline browser open <url>. This feature has no preview set up to open by default.")?;
                self.navigate(&url)?;
                ok(format!("Opened {url}.\n{}{}", self.page_line(), self.new_errors(errors_before)), json!({ "url": self.page().1, "title": self.page().0 }), Some(url))
            }
            BrowserCmd::Goto { url } => {
                let url = normalize_url(url);
                self.navigate(&url)?;
                ok(format!("{}{}", self.page_line(), self.new_errors(errors_before)), json!({ "url": self.page().1, "title": self.page().0 }), Some(url))
            }
            BrowserCmd::Back | BrowserCmd::Forward => {
                let h = self.call("Page.getNavigationHistory", json!({}))?;
                let i = h["currentIndex"].as_i64().unwrap_or(0) + if matches!(cmd, BrowserCmd::Back) { -1 } else { 1 };
                let entry = h["entries"].as_array().and_then(|e| usize::try_from(i).ok().and_then(|i| e.get(i))).ok_or_else(|| format!("There's no page to go {}.", if matches!(cmd, BrowserCmd::Back) { "back to" } else { "forward to" }))?;
                self.call("Page.navigateToHistoryEntry", json!({ "entryId": entry["id"] }))?;
                self.settle();
                ok(self.page_line(), json!({ "url": self.page().1 }), Some(self.page().1))
            }
            BrowserCmd::Reload => {
                self.call("Page.reload", json!({}))?;
                self.settle();
                ok(format!("Reloaded.\n{}{}", self.page_line(), self.new_errors(errors_before)), json!({ "url": self.page().1 }), Some(self.page().1))
            }
            BrowserCmd::Snapshot { interactive } => {
                let tree = self.call("Accessibility.getFullAXTree", json!({}))?;
                let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
                let snap = {
                    let mut st = lock(&self.state);
                    let active = st.active;
                    let tab = st.tabs.get_mut(active).ok_or("No tab is open.")?;
                    snapshot::render(&nodes, &mut tab.refs, *interactive)
                };
                let body = if snap.text.is_empty() { "(the page is empty)".to_string() } else { snap.text.clone() };
                let (title, url) = self.page();
                ok(format!("{}\n{body}", self.page_line()), json!({ "url": url, "title": title, "refs": snap.refs, "cut": snap.cut, "snapshot": snap.text }), None)
            }
            BrowserCmd::Click { target } => {
                let (node, label) = self.resolve(target)?;
                let (x, y) = self.center(node, &label)?;
                self.click_at(x, y)?;
                self.settle();
                ok(format!("Clicked {label}.\n{}{}", self.page_line(), self.new_errors(errors_before)), json!({ "url": self.page().1 }), Some(label))
            }
            BrowserCmd::Hover { target } => {
                let (node, label) = self.resolve(target)?;
                let (x, y) = self.center(node, &label)?;
                self.mouse("mouseMoved", x, y, 0)?;
                ok(format!("Hovering {label}."), Value::Null, Some(label))
            }
            BrowserCmd::Type { target, text } => {
                let label = match target {
                    Some(t) => {
                        let (node, label) = self.resolve(t)?;
                        self.focus(node, &label)?;
                        Some(label)
                    }
                    None => None,
                };
                self.insert(text)?;
                self.settle();
                ok(format!("Typed {} characters{}.{}", text.chars().count(), label.as_deref().map(|l| format!(" into {l}")).unwrap_or_default(), self.new_errors(errors_before)), Value::Null, label)
            }
            BrowserCmd::Fill { target, value } => {
                let (node, label) = self.resolve(target)?;
                let kind = self.call_on(node, &label, "function(){ if (this.tagName === 'SELECT') return 'select'; this.focus(); if (typeof this.select === 'function') { this.select(); } else { const r = document.createRange(); r.selectNodeContents(this); const s = getSelection(); s.removeAllRanges(); s.addRange(r); } return ''; }", &[])?;
                if kind == "select" {
                    return self.run(&BrowserCmd::Select { target: target.clone(), value: value.clone() }, default_url, local_ok);
                }
                if value.is_empty() {
                    self.key("Delete")?;
                } else {
                    self.insert(value)?;
                }
                self.settle();
                let now = self.call_on(node, &label, "function(){ return 'value' in this ? String(this.value) : this.textContent; }", &[]).unwrap_or(Value::Null);
                ok(format!("Filled {label}: {}{}", js(now.as_str().unwrap_or(value)), self.new_errors(errors_before)), json!({ "value": now }), Some(label))
            }
            BrowserCmd::Select { target, value } => {
                let (node, label) = self.resolve(target)?;
                let r = self.call_on(
                    node,
                    &label,
                    "function(v){ if (this.tagName !== 'SELECT') return 'not a select box'; const o = [...this.options].find(o => o.value === v || o.label === v || o.text.trim() === v); if (!o) return 'has no option ' + JSON.stringify(v) + '; it has: ' + [...this.options].map(o => o.label).join(', '); this.value = o.value; this.dispatchEvent(new Event('input', { bubbles: true })); this.dispatchEvent(new Event('change', { bubbles: true })); return ''; }",
                    &[json!(value)],
                )?;
                if let Some(why) = r.as_str().filter(|s| !s.is_empty()) {
                    return Err(format!("{label} {why}."));
                }
                self.settle();
                ok(format!("Selected {} in {label}.{}", js(value), self.new_errors(errors_before)), Value::Null, Some(label))
            }
            BrowserCmd::Press { key, target } => {
                let label = match target {
                    Some(t) => {
                        let (node, label) = self.resolve(t)?;
                        self.focus(node, &label)?;
                        Some(label)
                    }
                    None => None,
                };
                self.key(key)?;
                self.settle();
                ok(format!("Pressed {key}{}.\n{}{}", label.as_deref().map(|l| format!(" in {l}")).unwrap_or_default(), self.page_line(), self.new_errors(errors_before)), Value::Null, Some(key.clone()))
            }
            BrowserCmd::Scroll { target, dy } => {
                if let Some(t) = target {
                    let (node, label) = self.resolve(t)?;
                    self.call("DOM.scrollIntoViewIfNeeded", json!({ "backendNodeId": node })).map_err(|_| Self::gone(&label))?;
                    self.settle();
                    return ok(format!("Scrolled {label} into view."), Value::Null, Some(label));
                }
                let dy = if *dy == 0 { 600 } else { *dy };
                let e = self.emulation();
                self.wheel(f64::from(e.width) / 2.0, f64::from(e.height) / 2.0, 0.0, f64::from(dy))?;
                std::thread::sleep(Duration::from_millis(250));
                let at = self.eval("JSON.stringify([Math.round(scrollY), Math.max(0, document.documentElement.scrollHeight - innerHeight)])").unwrap_or(Value::Null);
                let pair: Vec<i64> = at.as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
                let text = match pair.as_slice() {
                    [y, max] => format!("Scrolled {} {} px; now at {y} of {max}.", if dy > 0 { "down" } else { "up" }, dy.abs()),
                    _ => format!("Scrolled {} px.", dy),
                };
                if self.watching() {
                    let _ = self.refresh_frame();
                }
                ok(text, json!({ "y": pair.first(), "max": pair.get(1) }), Some(format!("{dy} px")))
            }
            BrowserCmd::Screenshot { path, full } => {
                let shot = self.call("Page.captureScreenshot", json!({ "format": "png", "captureBeyondViewport": full }))?;
                let bytes = base64::engine::general_purpose::STANDARD.decode(shot["data"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
                let out = match path {
                    Some(p) => PathBuf::from(p),
                    None => {
                        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                        self.shots.join(format!("shot-{ms}.png"))
                    }
                };
                if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't make {}: {e}", dir.display()))?;
                }
                std::fs::write(&out, &bytes).map_err(|e| format!("Couldn't write {}: {e}", out.display()))?;
                let shown = out.display().to_string();
                ok(format!("Saved a screenshot of {} to {shown}", self.page().1), json!({ "path": shown, "bytes": bytes.len() }), Some(shown))
            }
            BrowserCmd::Console { errors, clear } => {
                let mut st = lock(&self.state);
                let active = st.active;
                let tab = st.tabs.get_mut(active).ok_or("No tab is open.")?;
                let lines: Vec<ConsoleLine> = tab.console.iter().filter(|c| !errors || c.level == "error").cloned().collect();
                if *clear {
                    tab.console.clear();
                }
                let shown: Vec<&ConsoleLine> = lines.iter().rev().take(50).collect::<Vec<_>>().into_iter().rev().collect();
                let text = if shown.is_empty() {
                    if *errors { "No console errors.".to_string() } else { "The console is empty.".to_string() }
                } else {
                    let mut t = shown.iter().map(|c| format!("[{}] {}{}", c.level, short(&c.text, 300), c.at.as_deref().map(|a| format!(" ({a})")).unwrap_or_default())).collect::<Vec<_>>().join("\n");
                    if lines.len() > shown.len() {
                        t = format!("… {} earlier lines\n{t}", lines.len() - shown.len());
                    }
                    t
                };
                let data: Vec<Value> = shown.iter().map(|c| json!({ "level": c.level, "text": c.text, "at": c.at })).collect();
                ok(text, Value::Array(data), None)
            }
            BrowserCmd::Network { clear } => {
                let mut st = lock(&self.state);
                let active = st.active;
                let tab = st.tabs.get_mut(active).ok_or("No tab is open.")?;
                let lines: Vec<NetLine> = tab.network.iter().rev().take(50).cloned().collect::<Vec<_>>().into_iter().rev().collect();
                if *clear {
                    tab.network.clear();
                }
                let text = if lines.is_empty() {
                    "No failed requests.".to_string()
                } else {
                    lines.iter().map(|n| format!("{} {} {}", n.method, n.status.map(|s| s.to_string()).or_else(|| n.error.clone()).unwrap_or_else(|| "failed".into()), short(&n.url, 200))).collect::<Vec<_>>().join("\n")
                };
                let data: Vec<Value> = lines.iter().map(|n| json!({ "method": n.method, "status": n.status, "error": n.error, "url": n.url })).collect();
                ok(text, Value::Array(data), None)
            }
            BrowserCmd::Wait { text, gone, selector, url, navigation, timeout_ms } => {
                let wait = Duration::from_millis(u64::from(timeout_ms.unwrap_or(10_000).clamp(100, 60_000)));
                let loads = self.loads();
                let (what, check): (String, Check) = if let Some(t) = text {
                    let expr = format!("!!document.body && document.body.innerText.includes({})", js(t));
                    (format!("text {}", js(t)), Box::new(move |b: &Self| b.eval(&expr).ok() == Some(Value::Bool(true))))
                } else if let Some(t) = gone {
                    let expr = format!("!document.body || !document.body.innerText.includes({})", js(t));
                    (format!("{} to go", js(t)), Box::new(move |b: &Self| b.eval(&expr).ok() == Some(Value::Bool(true))))
                } else if let Some(s) = selector {
                    let expr = format!("(() => {{ const e = document.querySelector({}); return !!e && !!(e.offsetWidth || e.offsetHeight || e.getClientRects().length); }})()", js(s));
                    (format!("an element matching {s}"), Box::new(move |b: &Self| b.eval(&expr).ok() == Some(Value::Bool(true))))
                } else if let Some(u) = url {
                    let u = u.clone();
                    (format!("an address with {u}"), Box::new(move |b: &Self| b.page().1.contains(&u)))
                } else if *navigation {
                    ("the next page load".to_string(), Box::new(move |b: &Self| b.loads() > loads))
                } else {
                    return Err("Say what to wait for: --text, --gone, --selector, --url or --navigation.".into());
                };
                let started = Instant::now();
                loop {
                    if check(self) {
                        if self.watching() {
                            let _ = self.refresh_frame();
                        }
                        return ok(format!("Saw {what} after {:.1} s.\n{}", started.elapsed().as_secs_f32(), self.page_line()), json!({ "met": true, "ms": started.elapsed().as_millis() as u64 }), Some(what));
                    }
                    if started.elapsed() > wait {
                        return Err(format!("Didn't see {what} in {} s.\n{}", wait.as_secs_f32(), self.page_line()));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            BrowserCmd::Tabs => {
                let tabs = self.tabs();
                let text = tabs
                    .iter()
                    .map(|t| {
                        let url = short(&t.url, 120);
                        let mark = if t.active { "*" } else { " " };
                        if t.title.is_empty() || t.title == t.url { format!("{}{mark} {url}", t.index) } else { format!("{}{mark} {} — {url}", t.index, short(&t.title, 80)) }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ok(text, serde_json::to_value(&tabs).unwrap_or_default(), None)
            }
            BrowserCmd::TabNew { url } => {
                let url = url.as_deref().map(normalize_url);
                self.new_tab(None)?;
                if self.watching() {
                    self.watch();
                }
                if let Some(u) = &url {
                    self.navigate(u)?;
                }
                let n = self.tabs().len();
                ok(format!("Opened tab {n}.\n{}", self.page_line()), json!({ "index": n }), url)
            }
            BrowserCmd::TabSwitch { index } => {
                let target = self.pick_tab(*index)?;
                self.cdp.call(None, "Target.activateTarget", json!({ "targetId": target }))?;
                {
                    let mut st = lock(&self.state);
                    if let Some(i) = st.tabs.iter().position(|t| t.target == target) {
                        st.active = i;
                    }
                }
                if self.watching() {
                    self.watch();
                }
                ok(format!("Switched to tab {index}.\n{}", self.page_line()), json!({ "index": index }), Some(format!("tab {index}")))
            }
            BrowserCmd::TabClose { index } => {
                let index = match index {
                    Some(i) => *i,
                    None => lock(&self.state).active as u32 + 1,
                };
                if self.tabs().len() <= 1 {
                    return Err("That's the only tab. Close the browser instead with: threadline browser close".into());
                }
                let target = self.pick_tab(index)?;
                self.cdp.call(None, "Target.closeTarget", json!({ "targetId": target }))?;
                self.until(Duration::from_secs(3), |st| !st.tabs.iter().any(|t| t.target == target))?;
                if self.watching() {
                    self.watch();
                }
                ok(format!("Closed tab {index}.\n{}", self.page_line()), Value::Null, Some(format!("tab {index}")))
            }
            BrowserCmd::Eval { expression } => {
                let url = self.page().1;
                if !local_ok(&url) {
                    return Err(format!("JavaScript runs only on the app you're building (localhost or the preview), not on {url}."));
                }
                let v = self.eval(expression)?;
                let shown = match &v {
                    Value::String(s) => s.clone(),
                    Value::Null => "undefined".to_string(),
                    other => other.to_string(),
                };
                ok(short(&shown, 4000), json!({ "value": v }), Some(short(expression, 80)))
            }
            BrowserCmd::Close => ok("Closed the browser.".into(), Value::Null, None),
            other => self.run_more(other, local_ok, errors_before),
        }
    }

    fn anchored(&self, body: &str) -> Result<Value, String> {
        let script = format!("(async () => {{ {}\nconst A = window.__threadlineAnchor; {body} }})()", tl_core::app_notes::ANCHOR_JS);
        match self.eval(&script)? {
            Value::String(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
            _ => Ok(Value::Null),
        }
    }

    /// The element under a point of the window, named so it can be found again; `deep` also looks for its source file.
    pub fn anchor_at(&self, x: f64, y: f64, deep: bool) -> Result<Option<NoteAnchor>, String> {
        let source = if deep { "Object.assign(d, await A.source(el));" } else { "" };
        let v = self.anchored(&format!("const el = A.at({x}, {y}); if (!el) return 'null'; const d = A.describe(el); {source} return JSON.stringify(d);"))?;
        Ok(serde_json::from_value(v).ok())
    }

    /// Where each note's element is in the window now.
    pub fn locate(&self, notes: &[(u32, &NoteAnchor)]) -> Result<Vec<NotePin>, String> {
        let list: Vec<Value> = notes.iter().map(|(id, a)| json!({ "id": id, "selector": a.selector, "text": a.text, "tag": a.tag })).collect();
        let v = self.anchored(&format!("return JSON.stringify(A.locate({}));", Value::Array(list)))?;
        serde_json::from_value(v).map_err(|e| e.to_string())
    }

    /// A PNG of one rectangle of the window, with a little room around it.
    pub fn crop(&self, rect: &NoteBox, window: (u32, u32)) -> Result<String, String> {
        const PAD: f64 = 12.0;
        let x = (f64::from(rect.x) - PAD).max(0.0);
        let y = (f64::from(rect.y) - PAD).max(0.0);
        let width = (f64::from(rect.x) + f64::from(rect.width) + PAD).min(f64::from(window.0)) - x;
        let height = (f64::from(rect.y) + f64::from(rect.height) + PAD).min(f64::from(window.1)) - y;
        if width < 1.0 || height < 1.0 {
            return Err("That element isn't in the window.".into());
        }
        // No `clip`: Chrome resizes what it draws to take one, and the live picture then shows that piece instead of the window.
        let shot = self.call("Page.captureScreenshot", json!({ "format": "png" }))?;
        let png = shot["data"].as_str().and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok()).ok_or("The browser gave no picture.")?;
        let (w, h) = (f64::from(window.0), f64::from(window.1));
        let piece = cut_png(&png, (x / w, y / h, width / w, height / h))?;
        Ok(base64::engine::general_purpose::STANDARD.encode(piece))
    }

    pub fn input(&self, input: &BrowserInput) -> Result<String, String> {
        match input {
            BrowserInput::Click { x, y } => {
                self.click_at(*x, *y)?;
                Ok(format!("click at {}, {}", x.round(), y.round()))
            }
            BrowserInput::Wheel { x, y, dx, dy } => {
                self.wheel(*x, *y, *dx, *dy)?;
                Ok("scroll".into())
            }
            BrowserInput::Key { key } => {
                self.key(key)?;
                Ok(key.clone())
            }
            BrowserInput::Text { text } => {
                self.insert(text)?;
                Ok(format!("typed {}", text.chars().count()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_of_a_picture_is_cut_out_of_the_whole_one() {
        let (w, h) = (8u32, 4u32);
        let mut whole = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut whole, w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let pixels: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| [x as u8, y as u8, 0])).collect();
            enc.write_header().expect("header").write_image_data(&pixels).expect("data");
        }
        let piece = cut_png(&whole, (0.25, 0.5, 0.5, 0.5)).expect("cut");
        let mut reader = png::Decoder::new(std::io::Cursor::new(&piece)).read_info().expect("png");
        let mut buf = vec![0; reader.output_buffer_size().expect("size")];
        let frame = reader.next_frame(&mut buf).expect("frame");
        assert_eq!((frame.width, frame.height), (4, 2));
        assert_eq!(&buf[..6], &[2, 2, 0, 3, 2, 0], "it starts at the rectangle's corner");
        assert_eq!(&buf[frame.buffer_size() - 3..frame.buffer_size()], &[5, 3, 0]);
        let edge = cut_png(&whole, (0.75, 0.75, 2.0, 2.0)).expect("cut");
        let reader = png::Decoder::new(std::io::Cursor::new(&edge)).read_info().expect("png");
        assert_eq!((reader.info().width, reader.info().height), (2, 1), "a rectangle past the edge stops at it");
        assert!(cut_png(b"not a picture", (0.0, 0.0, 1.0, 1.0)).is_err());
    }

    #[test]
    fn typed_addresses_get_a_scheme() {
        assert_eq!(normalize_url("localhost:3000/cart"), "http://localhost:3000/cart");
        assert_eq!(normalize_url("127.0.0.1:5173"), "http://127.0.0.1:5173");
        assert_eq!(normalize_url("example.com"), "https://example.com");
        assert_eq!(normalize_url(" https://a.dev/x "), "https://a.dev/x");
        assert_eq!(normalize_url("about:blank"), "about:blank");
    }

    #[test]
    fn console_arguments_read_like_the_console() {
        let p = json!({ "args": [{ "type": "string", "value": "Failed" }, { "type": "number", "value": 3 }, { "type": "object", "description": "Error: boom" }] });
        assert_eq!(console_text(&p), "Failed 3 Error: boom");
    }
}
