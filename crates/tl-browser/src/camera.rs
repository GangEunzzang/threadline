//! One headless browser that photographs page after page, each once it has stopped loading and moving.

use crate::cdp::Cdp;
use crate::engine::{self, Process};
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::ports::{PageCamera, PageShot, PortError, PortResult};

const LOOK_EVERY: Duration = Duration::from_millis(400);
/// A page that never settles, such as one with a moving picture, is taken as it is after this long.
const PATIENCE: Duration = Duration::from_secs(25);
const ANSWER: Duration = Duration::from_secs(10);
/// Equal looks in a row before a page counts as still.
const STILL: u32 = 2;

struct Open {
    cdp: Cdp,
    busy: Arc<Mutex<HashSet<String>>>,
    _process: Process,
}

#[derive(Default)]
pub struct HeadlessCamera(Mutex<Option<Open>>);

fn open(profile: &Path) -> Result<Open, String> {
    let engine = engine::find().ok_or("Photos need Google Chrome, Chromium, Edge or Brave on this Mac.")?;
    let process = engine::launch(&engine, profile, 1440, 900)?;
    let busy: Arc<Mutex<HashSet<String>>> = Arc::default();
    let seen = busy.clone();
    let cdp = Cdp::connect(
        &process.ws,
        Box::new(move |poster, session, method, p| {
            let id = p["requestId"].as_str().unwrap_or_default().to_string();
            match method {
                "Network.requestWillBeSent" if p["type"] != "EventSource" => {
                    if let Ok(mut b) = seen.lock() {
                        b.insert(id);
                    }
                }
                "Network.loadingFinished" | "Network.loadingFailed" => {
                    if let Ok(mut b) = seen.lock() {
                        b.remove(&id);
                    }
                }
                // An alert stops the page, and every answer from it, until it is closed.
                "Page.javascriptDialogOpening" => poster.post(session, "Page.handleJavaScriptDialog", json!({ "accept": p["type"] == "beforeunload" })),
                _ => {}
            }
        }),
    )?;
    Ok(Open { cdp, busy, _process: process })
}

impl Open {
    fn shoot(&self, url: &str) -> Result<PageShot, String> {
        if let Ok(mut b) = self.busy.lock() {
            b.clear();
        }
        let target = self.cdp.call(None, "Target.createTarget", json!({ "url": "about:blank" }))?;
        let id = target["targetId"].clone();
        let shot = self.shoot_in(&id, url);
        let _ = self.cdp.call_for(None, "Target.closeTarget", json!({ "targetId": id }), ANSWER);
        shot
    }

    fn shoot_in(&self, target: &Value, url: &str) -> Result<PageShot, String> {
        let attached = self.cdp.call(None, "Target.attachToTarget", json!({ "targetId": target, "flatten": true }))?;
        let session = attached["sessionId"].as_str().ok_or("The browser gave no page.")?;
        let ask = |method: &str, params: Value| self.cdp.call_for(Some(session), method, params, ANSWER);
        ask("Page.enable", json!({}))?;
        ask("Network.enable", json!({}))?;
        ask("Emulation.setDeviceMetricsOverride", json!({ "width": 1440, "height": 900, "deviceScaleFactor": 1, "mobile": false }))?;
        // A dev server builds a page on its first visit, so the answer may take long.
        let went = self.cdp.call_for(Some(session), "Page.navigate", json!({ "url": url }), Duration::from_secs(120))?;
        if let Some(e) = went["errorText"].as_str().filter(|e| !e.is_empty()) {
            return Err(e.to_string());
        }
        let begun = Instant::now();
        let mut last = String::new();
        let mut same = 0;
        loop {
            std::thread::sleep(LOOK_EVERY);
            let late = begun.elapsed() > PATIENCE;
            let page = ask("Runtime.evaluate", json!({ "expression": "[document.readyState, location.href].join(' ')", "returnByValue": true }));
            let page = page.ok().and_then(|v| v["result"]["value"].as_str().map(str::to_string)).unwrap_or_default();
            let (ready, href) = page.split_once(' ').unwrap_or_default();
            let quiet = ready == "complete" && self.busy.lock().is_ok_and(|b| b.is_empty());
            if !quiet && !late {
                same = 0;
                continue;
            }
            let picture = ask("Page.captureScreenshot", json!({ "format": "png" }))?["data"].as_str().unwrap_or_default().to_string();
            same = if picture == last { same + 1 } else { 0 };
            if same >= STILL || late {
                let png = base64::engine::general_purpose::STANDARD.decode(&picture).map_err(|e| e.to_string())?;
                return Ok(PageShot { png, url: href.to_string() });
            }
            last = picture;
        }
    }
}

impl PageCamera for HeadlessCamera {
    fn shoot(&self, profile: &Path, url: &str) -> PortResult<PageShot> {
        let mut held = self.0.lock().map_err(|_| PortError::new("the camera broke"))?;
        if held.as_ref().is_none_or(|o| !o.cdp.alive()) {
            *held = Some(open(profile).map_err(PortError::new)?);
        }
        let shot = held.as_ref().map(|o| o.shoot(url)).unwrap_or_else(|| Err("The browser closed.".into()));
        if shot.is_err() {
            *held = None;
        }
        shot.map_err(PortError::new)
    }

    fn close(&self) {
        if let Ok(mut held) = self.0.lock()
            && let Some(o) = held.take()
        {
            // Asked to quit rather than killed, so the profile keeps what the pages stored.
            let _ = o.cdp.call_for(None, "Browser.close", json!({}), Duration::from_secs(5));
        }
    }
}
