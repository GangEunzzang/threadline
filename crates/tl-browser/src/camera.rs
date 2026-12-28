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
use tl_core::t;
use tl_core::test_account::TestAccount;

const LOOK_EVERY: Duration = Duration::from_millis(400);
/// A page that never settles, such as one with a moving picture, is taken as it is after this long.
const PATIENCE: Duration = Duration::from_secs(25);
/// The form stays on screen while a dev server builds the page after it.
const SIGN_IN_LIMIT: Duration = Duration::from_secs(90);
/// Looks with the form still there, new words on it and nothing loading before it counts as refused.
const REFUSED: u32 = 10;
const ANSWER: Duration = Duration::from_secs(10);
/// Equal looks in a row before a page counts as still.
const STILL: u32 = 2;
/// Equal looks in a row that make a page still though a request never ends, as with a page that keeps a line open to its server.
const STILL_BUSY: u32 = 12;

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
                // The page left behind may never say its open requests ended.
                "Page.frameNavigated" if p["frame"]["parentId"].is_null() => {
                    if let Ok(mut b) = seen.lock() {
                        b.clear();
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

/// A page that has a password field to fill, `hostname`, and `form` with its fields. Hidden fields don't count.
const FORM: &str = r#"
const shown = (e) => e.getClientRects().length > 0 && !e.disabled && !e.readOnly;
const password = [...document.querySelectorAll('input[type="password"]')].find(shown);
const scope = password && (password.form || document);
const id = password && [...scope.querySelectorAll('input')].filter((e) => shown(e) && ['text', 'email', 'tel', 'number'].includes(e.type) && (e.compareDocumentPosition(password) & Node.DOCUMENT_POSITION_FOLLOWING)).pop();
const choose = (e) => { e.focus(); e.select && e.select(); return document.activeElement === e; };
"#;

/// Where a tab is and whether it still loads or asks for a password.
struct Now {
    /// The document is all there.
    loaded: bool,
    /// Nothing is being fetched either.
    ready: bool,
    href: String,
    host: String,
    asks_password: bool,
}

struct Tab<'a> {
    open: &'a Open,
    session: String,
}

impl Tab<'_> {
    fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
        self.open.cdp.call_for(Some(&self.session), method, params, ANSWER)
    }

    fn run(&self, body: &str) -> Result<Value, String> {
        Ok(self.ask("Runtime.evaluate", json!({ "expression": format!("(() => {{ {FORM} {body} }})()"), "returnByValue": true }))?["result"]["value"].clone())
    }

    fn now(&self) -> Now {
        let v = self.run("return { ready: document.readyState === 'complete', href: location.href, host: location.hostname, password: !!password };").unwrap_or_default();
        let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let quiet = self.open.busy.lock().is_ok_and(|b| b.is_empty());
        Now { loaded: v["ready"] == true, ready: quiet && v["ready"] == true, href: text("href"), host: text("host"), asks_password: v["password"] == true }
    }

    fn go(&self, url: &str) -> Result<(), String> {
        // A dev server builds a page on its first visit, so the answer may take long.
        let went = self.open.cdp.call_for(Some(&self.session), "Page.navigate", json!({ "url": url }), Duration::from_secs(120))?;
        match went["errorText"].as_str().filter(|e| !e.is_empty()) {
            Some(e) => Err(e.to_string()),
            None => Ok(()),
        }
    }

    /// The page once it has stopped loading and moving, as it looks then.
    fn settled(&self) -> Result<(String, Now), String> {
        let begun = Instant::now();
        let mut last = String::new();
        let mut same = 0;
        loop {
            std::thread::sleep(LOOK_EVERY);
            let late = begun.elapsed() > PATIENCE;
            let now = self.now();
            if !now.loaded && !late {
                same = 0;
                continue;
            }
            let picture = self.ask("Page.captureScreenshot", json!({ "format": "png" }))?["data"].as_str().unwrap_or_default().to_string();
            same = if picture == last { same + 1 } else { 0 };
            if same >= (if now.ready { STILL } else { STILL_BUSY }) || late {
                return Ok((picture, now));
            }
            last = picture;
        }
    }

    /// The lines of text on the page.
    fn words(&self) -> Vec<String> {
        let text = self.run("return document.body ? document.body.innerText : '';").unwrap_or_default();
        text.as_str().unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
    }

    fn write(&self, field: &str, text: &str) -> Result<(), String> {
        if self.run(&format!("return !!{field} && choose({field});"))? != true {
            return Err(no_form());
        }
        self.ask("Input.insertText", json!({ "text": text })).map(|_| ())
    }
}

fn no_form() -> String {
    t!("No sign-in form with an ID and a password was found.", "아이디와 비밀번호를 넣는 로그인 칸을 찾지 못했어요.")
}

fn host_of(url: &str) -> &str {
    let host = url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or_default();
    if host.starts_with('[') { host.split_inclusive(']').next().unwrap_or(host) } else { host.split(':').next().unwrap_or(host) }
}

fn same_place(a: &str, b: &str) -> bool {
    let here = |h: &str| ["localhost", "127.0.0.1", "[::1]", "0.0.0.0"].contains(&h);
    a == b || (here(a) && here(b))
}

impl Open {
    fn in_tab<T>(&self, work: impl FnOnce(&Tab) -> Result<T, String>) -> Result<T, String> {
        if let Ok(mut b) = self.busy.lock() {
            b.clear();
        }
        let target = self.cdp.call(None, "Target.createTarget", json!({ "url": "about:blank" }))?;
        let id = target["targetId"].clone();
        let done = self.attach(&id).and_then(|tab| work(&tab));
        let _ = self.cdp.call_for(None, "Target.closeTarget", json!({ "targetId": id }), ANSWER);
        done
    }

    fn attach(&self, target: &Value) -> Result<Tab<'_>, String> {
        let attached = self.cdp.call(None, "Target.attachToTarget", json!({ "targetId": target, "flatten": true }))?;
        let tab = Tab { open: self, session: attached["sessionId"].as_str().ok_or("The browser gave no page.")?.to_string() };
        tab.ask("Page.enable", json!({}))?;
        tab.ask("Network.enable", json!({}))?;
        tab.ask("Emulation.setDeviceMetricsOverride", json!({ "width": 1440, "height": 900, "deviceScaleFactor": 1, "mobile": false }))?;
        Ok(tab)
    }

    fn shoot(&self, url: &str) -> Result<PageShot, String> {
        self.in_tab(|tab| {
            tab.go(url)?;
            let (picture, now) = tab.settled()?;
            let png = base64::engine::general_purpose::STANDARD.decode(&picture).map_err(|e| e.to_string())?;
            Ok(PageShot { png, url: now.href, asks_password: now.asks_password })
        })
    }

    fn sign_in(&self, url: &str, account: &TestAccount) -> Result<(), String> {
        self.in_tab(|tab| {
            tab.go(url)?;
            let (_, form) = tab.settled()?;
            if !form.asks_password {
                return Err(no_form());
            }
            // The account is for this app; a form on another site never gets it.
            if !same_place(&form.host, host_of(url)) {
                return Err(t!("The app signs in on another site ({}), so the account wasn't filled in there.", "로그인 화면이 다른 사이트({})에 있어서 계정을 넣지 않았어요.", form.host));
            }
            tab.write("id", &account.id)?;
            tab.write("password", &account.password)?;
            let before = tab.words();
            let pressed = tab.run("const b = password.form && password.form.querySelector('button[type=\"submit\"], input[type=\"submit\"], button:not([type])'); if (b && shown(b)) { b.click(); return true; } return false;")?;
            if pressed != true {
                for kind in ["keyDown", "keyUp"] {
                    let mut key = json!({ "type": kind, "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13 });
                    if kind == "keyDown" {
                        key["text"] = json!("\r");
                    }
                    tab.ask("Input.dispatchKeyEvent", key)?;
                }
            }
            let begun = Instant::now();
            let (mut gone, mut refused) = (0, 0);
            let mut said = String::new();
            while begun.elapsed() < SIGN_IN_LIMIT && refused < REFUSED {
                std::thread::sleep(LOOK_EVERY);
                let now = tab.now();
                gone = if now.loaded && !now.asks_password && !now.href.is_empty() { gone + 1 } else { 0 };
                if gone > STILL {
                    return Ok(());
                }
                let words = if now.asks_password { tab.words() } else { Vec::new() };
                said = words.into_iter().filter(|w| !before.contains(w)).collect::<Vec<_>>().join(" ").replace(&account.password, "•••").chars().take(160).collect();
                refused = if now.ready && !said.is_empty() { refused + 1 } else { 0 };
            }
            Err(if said.is_empty() {
                t!("The sign-in page stayed open for 90 seconds without saying why.", "로그인을 눌렀지만 90초 동안 로그인 화면에서 넘어가지 않았어요.")
            } else {
                t!("The app said: “{said}”", "앱에 이렇게 나왔어요: “{said}”")
            })
        })
    }
}

impl HeadlessCamera {
    fn with<T>(&self, profile: &Path, work: impl FnOnce(&Open) -> Result<T, String>) -> PortResult<T> {
        let mut held = self.0.lock().map_err(|_| PortError::new("the camera broke"))?;
        if held.as_ref().is_none_or(|o| !o.cdp.alive()) {
            *held = Some(open(profile).map_err(PortError::new)?);
        }
        held.as_ref().map_or_else(|| Err("The browser closed.".into()), work).map_err(PortError::new)
    }
}

impl PageCamera for HeadlessCamera {
    fn shoot(&self, profile: &Path, url: &str) -> PortResult<PageShot> {
        let shot = self.with(profile, |o| o.shoot(url));
        if shot.is_err()
            && let Ok(mut held) = self.0.lock()
        {
            *held = None;
        }
        shot
    }

    fn sign_in(&self, profile: &Path, url: &str, account: &TestAccount) -> PortResult<()> {
        self.with(profile, |o| o.sign_in(url, account))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_goes_only_to_the_apps_own_host() {
        assert_eq!(host_of("http://localhost:3000/login?x=1"), "localhost");
        assert_eq!(host_of("http://[::1]:3000/"), "[::1]");
        assert!(same_place("127.0.0.1", host_of("http://localhost:3000")));
        assert!(same_place("shop.test", host_of("https://shop.test/login")));
        assert!(!same_place("accounts.example.com", host_of("http://localhost:3000")));
    }
}
