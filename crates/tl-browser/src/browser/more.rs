//! The commands beyond navigating and clicking: forms, files, dialogs, storage, finding things and emulating devices.

use super::{js, lock, short, Browser, Emulation};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tl_core::agent_browser::{device_preset, device_presets, BrowserCmd, BrowserReply};

type Out = Result<(BrowserReply, Option<String>), String>;

fn ok(text: String, data: Value, target: Option<String>) -> Out {
    Ok((BrowserReply { text, data }, target))
}

const FIND_LIMIT: usize = 20;

impl Browser {
    fn press_at(&self, x: f64, y: f64, clicks: u32) -> Result<(), String> {
        self.mouse("mousePressed", x, y, clicks)?;
        self.mouse("mouseReleased", x, y, clicks)
    }

    /// A mouse event that keeps the left button held from `mousePressed` until `mouseReleased`, as drags need.
    fn mouse_button(&self, kind: &str, x: f64, y: f64) -> Result<(), String> {
        let held = {
            let mut st = lock(&self.state);
            match kind {
                "mousePressed" => st.held = true,
                "mouseReleased" => st.held = false,
                _ => {}
            }
            st.held || kind == "mouseReleased"
        };
        let button = if kind == "mouseMoved" && !held { "none" } else { "left" };
        let buttons = if held && kind != "mouseReleased" { 1 } else { 0 };
        self.call("Input.dispatchMouseEvent", json!({ "type": kind, "x": x, "y": y, "button": button, "buttons": buttons, "clickCount": 1 })).map(|_| ())
    }

    /// The element as a backend node, from a JavaScript object.
    fn node_of(&self, object_id: &Value) -> Option<i64> {
        self.call("DOM.describeNode", json!({ "objectId": object_id })).ok()?["node"]["backendNodeId"].as_i64()
    }

    /// Runs `function` in the page and gives each element of the array it returns a ref.
    fn refs_from(&self, function: &str, args: &[Value]) -> Result<Vec<(u32, String)>, String> {
        let args_js = args.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ");
        let r = self.call("Runtime.evaluate", json!({ "expression": format!("({function})({args_js})"), "returnByValue": false }))?;
        if let Some(e) = r.get("exceptionDetails") {
            return Err(e["exception"]["description"].as_str().unwrap_or("It threw an error.").lines().next().unwrap_or("").to_string());
        }
        let Some(array) = r["result"]["objectId"].as_str().map(str::to_string) else { return Ok(Vec::new()) };
        let props = self.call("Runtime.getProperties", json!({ "objectId": array, "ownProperties": true }))?;
        let mut found = Vec::new();
        for p in props["result"].as_array().cloned().unwrap_or_default() {
            if p["name"].as_str().is_none_or(|n| n.parse::<usize>().is_err()) {
                continue;
            }
            let Some(node) = self.node_of(&p["value"]["objectId"]) else { continue };
            let label = self
                .call_on(node, "element", "function(){ const r = this.getAttribute('role') || ({A:'link',BUTTON:'button',INPUT:(this.type==='checkbox'?'checkbox':this.type==='radio'?'radio':'textbox'),TEXTAREA:'textbox',SELECT:'combobox',H1:'heading',H2:'heading',H3:'heading',IMG:'img',LABEL:'label'})[this.tagName] || this.tagName.toLowerCase(); const n = (this.getAttribute('aria-label') || this.labels?.[0]?.innerText || this.placeholder || this.alt || this.innerText || this.value || '').trim().replace(/\\s+/g,' ').slice(0, 80); return [r, n]; }", &[])
                .ok()
                .and_then(|v| serde_json::from_value::<(String, String)>(v).ok())
                .unwrap_or_else(|| ("element".into(), String::new()));
            let n = self.remember(node, &label.0, &label.1);
            found.push((n, if label.1.is_empty() { label.0 } else { format!("{} \"{}\"", label.0, label.1) }));
            if found.len() >= FIND_LIMIT {
                break;
            }
        }
        Ok(found)
    }

    fn remember(&self, node: i64, role: &str, name: &str) -> u32 {
        let mut st = lock(&self.state);
        let active = st.active;
        st.tabs.get_mut(active).map(|t| t.refs.remember(node, role, name)).unwrap_or(0)
    }

    fn by_role(&self, role: &str, name: Option<&str>) -> Result<Vec<(u32, String)>, String> {
        let tree = self.call("Accessibility.getFullAXTree", json!({}))?;
        let want = role.to_ascii_lowercase();
        let name = name.map(str::to_lowercase);
        let mut found = Vec::new();
        for n in tree["nodes"].as_array().cloned().unwrap_or_default() {
            if n["ignored"] == true {
                continue;
            }
            let r = n["role"]["value"].as_str().unwrap_or_default();
            let label = n["name"]["value"].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
            if r.to_ascii_lowercase() != want || name.as_ref().is_some_and(|w| !label.to_lowercase().contains(w)) {
                continue;
            }
            let Some(node) = n["backendDOMNodeId"].as_i64() else { continue };
            let k = self.remember(node, r, &label);
            found.push((k, if label.is_empty() { r.to_string() } else { format!("{r} \"{}\"", short(&label, 80)) }));
            if found.len() >= FIND_LIMIT {
                break;
            }
        }
        Ok(found)
    }

    fn element_value(&self, target: &str, function: &str) -> Result<(Value, String), String> {
        let (node, label) = self.resolve(target)?;
        Ok((self.call_on(node, &label, function, &[])?, label))
    }

    fn set_emulation(&self, emu: Emulation) -> Result<(), String> {
        let resized = {
            let mut st = lock(&self.state);
            let resized = (st.emu.width, st.emu.height) != (emu.width, emu.height);
            st.emu = emu;
            resized
        };
        self.apply()?;
        if resized && self.watching() {
            self.unwatch();
            self.watch();
        }
        if self.watching() {
            std::thread::sleep(Duration::from_millis(150));
            let _ = self.refresh_frame();
        }
        Ok(())
    }

    pub(super) fn run_more(&self, cmd: &BrowserCmd, local_ok: &dyn Fn(&str) -> bool, errors_before: usize) -> Out {
        match cmd {
            BrowserCmd::Dblclick { target } => {
                let (node, label) = self.resolve(target)?;
                let (x, y) = self.center(node, &label)?;
                self.mouse("mouseMoved", x, y, 0)?;
                self.press_at(x, y, 1)?;
                self.press_at(x, y, 2)?;
                self.settle();
                ok(format!("Double-clicked {label}.\n{}{}", self.page_line(), self.new_errors(errors_before)), Value::Null, Some(label))
            }
            BrowserCmd::Check { target } | BrowserCmd::Uncheck { target } => {
                let want = matches!(cmd, BrowserCmd::Check { .. });
                let (node, label) = self.resolve(target)?;
                let state = |b: &Self| b.call_on(node, &label, "function(){ const c = this.matches('input[type=checkbox],input[type=radio]') ? this : this.querySelector?.('input[type=checkbox],input[type=radio]'); if (c) return c.checked; const a = this.getAttribute('aria-checked'); return a === null ? null : a === 'true'; }", &[]);
                match state(self)? {
                    Value::Bool(now) if now == want => return ok(format!("{label} was already {}.", if want { "checked" } else { "unchecked" }), json!({ "checked": now }), Some(label)),
                    Value::Null => return Err(format!("{label} isn't a checkbox, radio or switch.")),
                    _ => {}
                }
                let (x, y) = self.center(node, &label)?;
                self.click_at(x, y)?;
                self.settle();
                let now = state(self).unwrap_or(Value::Null);
                if now != Value::Bool(want) {
                    return Err(format!("Clicked {label}, but it's still {}.", if want { "unchecked" } else { "checked" }));
                }
                ok(format!("{} {label}.{}", if want { "Checked" } else { "Unchecked" }, self.new_errors(errors_before)), json!({ "checked": want }), Some(label))
            }
            BrowserCmd::Focus { target } => {
                let (node, label) = self.resolve(target)?;
                self.focus(node, &label)?;
                ok(format!("Focused {label}."), Value::Null, Some(label))
            }
            BrowserCmd::Clear { target } => {
                let (node, label) = self.resolve(target)?;
                self.call_on(node, &label, "function(){ this.focus(); if ('value' in this) { const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(this), 'value')?.set; set ? set.call(this, '') : (this.value = ''); } else if (this.isContentEditable) { this.textContent = ''; } this.dispatchEvent(new Event('input', { bubbles: true })); this.dispatchEvent(new Event('change', { bubbles: true })); }", &[])?;
                self.settle();
                ok(format!("Cleared {label}."), Value::Null, Some(label))
            }
            BrowserCmd::Drag { from, to } => {
                let (a, from_label) = self.resolve(from)?;
                let (b, to_label) = self.resolve(to)?;
                let (x1, y1) = self.center(a, &from_label)?;
                let (x2, y2) = self.center(b, &to_label)?;
                lock(&self.state).drag = None;
                self.call("Input.setInterceptDrags", json!({ "enabled": true }))?;
                let moved = (|| -> Result<(), String> {
                    self.mouse_button("mouseMoved", x1, y1)?;
                    self.mouse_button("mousePressed", x1, y1)?;
                    for i in 1..=8 {
                        let f = f64::from(i) / 8.0;
                        self.mouse_button("mouseMoved", x1 + (x2 - x1) * f, y1 + (y2 - y1) * f)?;
                    }
                    Ok(())
                })();
                let data = lock(&self.state).drag.take();
                if let Some(data) = data {
                    for kind in ["dragEnter", "dragOver", "drop"] {
                        self.call("Input.dispatchDragEvent", json!({ "type": kind, "x": x2, "y": y2, "data": data }))?;
                    }
                }
                let _ = self.call("Input.setInterceptDrags", json!({ "enabled": false }));
                moved?;
                self.mouse_button("mouseReleased", x2, y2)?;
                self.settle();
                let target = format!("{from_label} → {to_label}");
                ok(format!("Dragged {target}.{}", self.new_errors(errors_before)), Value::Null, Some(target))
            }
            BrowserCmd::Upload { target, files } => {
                if files.is_empty() {
                    return Err("Name the files to upload.".into());
                }
                for f in files {
                    if !PathBuf::from(f).is_file() {
                        return Err(format!("There's no file at {f}."));
                    }
                }
                let (node, label) = self.resolve(target)?;
                let is_input = self.call_on(node, &label, "function(){ return this.tagName === 'INPUT' && this.type === 'file'; }", &[])? == Value::Bool(true);
                let input = if is_input {
                    node
                } else {
                    lock(&self.state).chooser = None;
                    self.call("Page.setInterceptFileChooserDialog", json!({ "enabled": true }))?;
                    let (x, y) = self.center(node, &label)?;
                    let clicked = self.click_at(x, y);
                    let started = Instant::now();
                    let mut chooser = None;
                    while clicked.is_ok() && started.elapsed() < Duration::from_secs(3) {
                        chooser = lock(&self.state).chooser.take();
                        if chooser.is_some() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    let _ = self.call("Page.setInterceptFileChooserDialog", json!({ "enabled": false }));
                    clicked?;
                    chooser.ok_or_else(|| format!("{label} isn't a file input and clicking it opened no file picker."))?
                };
                self.call("DOM.setFileInputFiles", json!({ "files": files, "backendNodeId": input }))?;
                self.settle();
                let names: Vec<String> = files.iter().map(|f| PathBuf::from(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect();
                ok(format!("Put {} on {label}: {}.{}", if files.len() == 1 { "1 file".to_string() } else { format!("{} files", files.len()) }, names.join(", "), self.new_errors(errors_before)), json!({ "files": files }), Some(label))
            }
            BrowserCmd::Download { target, dir } => {
                if let Some(dir) = dir {
                    let path = PathBuf::from(dir);
                    std::fs::create_dir_all(&path).map_err(|e| format!("Couldn't make {}: {e}", path.display()))?;
                    self.cdp.call(None, "Browser.setDownloadBehavior", json!({ "behavior": "allow", "downloadPath": path.display().to_string(), "eventsEnabled": true }))?;
                    lock(&self.state).download_dir = path;
                }
                let folder = lock(&self.state).download_dir.display().to_string();
                let Some(target) = target else {
                    return ok(format!("Downloads go to {folder}."), json!({ "dir": folder }), Some(folder));
                };
                let before = lock(&self.state).downloads.len();
                let (node, label) = self.resolve(target)?;
                let (x, y) = self.center(node, &label)?;
                self.click_at(x, y)?;
                let started = Instant::now();
                loop {
                    let done = {
                        let st = lock(&self.state);
                        st.downloads.get(before).map(|(_, d)| d.clone())
                    };
                    match done {
                        Some(d) if d.state == "completed" => return ok(format!("Downloaded {} to {}.", d.name, d.path), json!({ "path": d.path, "name": d.name }), Some(d.name)),
                        Some(d) if d.state == "canceled" => return Err(format!("The download of {} was canceled.", d.name)),
                        None if started.elapsed() > Duration::from_secs(5) => return Err(format!("Clicked {label}, but nothing downloaded.")),
                        _ if started.elapsed() > Duration::from_secs(60) => return Err("The download didn't finish in 60 s.".into()),
                        _ => std::thread::sleep(Duration::from_millis(100)),
                    }
                }
            }
            BrowserCmd::Get { what, target, name } => {
                let what = what.as_str();
                if matches!(what, "url" | "title") {
                    self.refresh_page();
                    let (title, url) = self.page();
                    let v = if what == "url" { url } else { title };
                    return ok(v.clone(), json!({ "value": v }), None);
                }
                let target = target.as_deref().ok_or_else(|| format!("Name the element to get its {what}."))?;
                let function = match what {
                    "text" => "function(){ return this.innerText ?? this.textContent; }".to_string(),
                    "html" => "function(){ return this.outerHTML; }".to_string(),
                    "value" => "function(){ return 'value' in this ? String(this.value) : (this.getAttribute('aria-valuenow') ?? null); }".to_string(),
                    "attr" => format!("function(){{ return this.getAttribute({}); }}", js(name.as_deref().ok_or("Name the attribute: get attr <element> <name>")?)),
                    "box" => "function(){ const r = this.getBoundingClientRect(); return { x: Math.round(r.x), y: Math.round(r.y), width: Math.round(r.width), height: Math.round(r.height) }; }".to_string(),
                    other => return Err(format!("get takes text, html, value, attr, box, url or title, not {other}.")),
                };
                let (v, label) = self.element_value(target, &function)?;
                let shown = match &v {
                    Value::String(s) => short(s, 4000),
                    Value::Null => "(none)".into(),
                    other => other.to_string(),
                };
                ok(shown, json!({ "value": v }), Some(label))
            }
            BrowserCmd::Is { what, target } => {
                let function = match what.as_str() {
                    "visible" => "function(){ const r = this.getBoundingClientRect(); const s = getComputedStyle(this); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) > 0; }",
                    "enabled" => "function(){ return !this.disabled && this.getAttribute('aria-disabled') !== 'true' && !this.closest('fieldset:disabled'); }",
                    "checked" => "function(){ if ('checked' in this && this.matches('input')) return this.checked; return this.getAttribute('aria-checked') === 'true' || this.getAttribute('aria-pressed') === 'true' || this.getAttribute('aria-selected') === 'true'; }",
                    "focused" => "function(){ return document.activeElement === this || this.contains(document.activeElement); }",
                    "editable" => "function(){ return (this.matches('input,textarea,select') && !this.disabled && !this.readOnly) || this.isContentEditable; }",
                    other => return Err(format!("is takes visible, enabled, checked, focused or editable, not {other}.")),
                };
                let (v, label) = match self.element_value(target, function) {
                    Ok(r) => r,
                    Err(e) if what == "visible" && e.contains("Nothing on the page matches") => (Value::Bool(false), target.clone()),
                    Err(e) => return Err(e),
                };
                let yes = v == Value::Bool(true);
                ok(format!("{label} is {}{what}.", if yes { "" } else { "not " }), json!({ "value": yes }), Some(label))
            }
            BrowserCmd::Find { by, value, name } => {
                let found = match by.as_str() {
                    "role" => self.by_role(value, name.as_deref())?,
                    "text" => self.refs_from(
                        "(t) => { const want = t.toLowerCase(); const out = []; const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) { if (n.textContent.toLowerCase().includes(want)) { const e = n.parentElement; const r = e.getBoundingClientRect(); if (r.width && r.height && !out.includes(e)) out.push(e); } } return out.filter((e) => !out.some((o) => o !== e && e.contains(o))); }",
                        &[json!(value)],
                    )?,
                    "label" => self.refs_from(
                        "(t) => { const want = t.toLowerCase(); const out = []; for (const l of document.querySelectorAll('label')) { if (l.innerText.toLowerCase().includes(want) && l.control) out.push(l.control); } for (const e of document.querySelectorAll('[aria-label]')) { if (e.getAttribute('aria-label').toLowerCase().includes(want)) out.push(e); } for (const e of document.querySelectorAll('[aria-labelledby]')) { const txt = e.getAttribute('aria-labelledby').split(/\\s+/).map((id) => document.getElementById(id)?.innerText ?? '').join(' '); if (txt.toLowerCase().includes(want)) out.push(e); } return [...new Set(out)]; }",
                        &[json!(value)],
                    )?,
                    "placeholder" => self.refs_from("(t) => [...document.querySelectorAll('[placeholder]')].filter((e) => e.placeholder.toLowerCase().includes(t.toLowerCase()))", &[json!(value)])?,
                    "testid" => self.refs_from("(t) => [...document.querySelectorAll('[data-testid],[data-test-id],[data-test]')].filter((e) => [e.dataset.testid, e.dataset.testId, e.dataset.test].includes(t))", &[json!(value)])?,
                    other => return Err(format!("find takes role, text, label, placeholder or testid, not {other}.")),
                };
                let what = format!("{by} {}", js(value));
                if found.is_empty() {
                    return ok(format!("Nothing matches {what}."), json!({ "matches": [] }), Some(what));
                }
                let lines: Vec<String> = found.iter().map(|(n, l)| format!("- {l} [ref=e{n}]")).collect();
                let data: Vec<Value> = found.iter().map(|(n, l)| json!({ "ref": format!("e{n}"), "label": l })).collect();
                ok(format!("{} matching {what}:\n{}", found.len(), lines.join("\n")), json!({ "matches": data }), Some(what))
            }
            BrowserCmd::Highlight { target } => {
                let (node, label) = self.resolve(target)?;
                self.call("DOM.scrollIntoViewIfNeeded", json!({ "backendNodeId": node })).map_err(|_| Self::gone(&label))?;
                self.call_on(node, &label, "function(){ const r = this.getBoundingClientRect(); const d = document.createElement('div'); d.setAttribute('data-threadline-highlight', ''); Object.assign(d.style, { position: 'fixed', left: (r.left - 3) + 'px', top: (r.top - 3) + 'px', width: (r.width + 6) + 'px', height: (r.height + 6) + 'px', border: '2px solid #5b56d6', borderRadius: '4px', background: 'rgba(91, 86, 214, 0.12)', pointerEvents: 'none', zIndex: 2147483647 }); document.documentElement.appendChild(d); setTimeout(() => d.remove(), 3000); }", &[])?;
                if self.watching() {
                    std::thread::sleep(Duration::from_millis(80));
                    let _ = self.refresh_frame();
                }
                ok(format!("Highlighted {label} for 3 s."), Value::Null, Some(label))
            }
            BrowserCmd::Mouse { action, x, y, dx, dy } => {
                let (px, py) = {
                    let e = self.emulation();
                    (x.unwrap_or(f64::from(e.width) / 2.0), y.unwrap_or(f64::from(e.height) / 2.0))
                };
                match action.as_str() {
                    "move" => self.mouse_button("mouseMoved", px, py)?,
                    "down" => self.mouse_button("mousePressed", px, py)?,
                    "up" => self.mouse_button("mouseReleased", px, py)?,
                    "click" => self.click_at(px, py)?,
                    "wheel" => self.wheel(px, py, dx.unwrap_or(0.0), dy.unwrap_or(0.0))?,
                    other => return Err(format!("mouse takes move, down, up, click or wheel, not {other}.")),
                }
                if action != "move" {
                    self.settle();
                }
                let at = format!("{}, {}", px.round(), py.round());
                ok(format!("Mouse {action} at {at}.{}", self.new_errors(errors_before)), json!({ "x": px, "y": py }), Some(at))
            }
            BrowserCmd::Device { name, width, height, dpr, touch, user_agent } => {
                let base = self.emulation();
                let mut emu = match name.as_deref() {
                    Some(n) => {
                        let p = device_preset(n).ok_or_else(|| format!("There's no device called {n}. Pick one of: {}.", device_presets().iter().map(|p| p.id.clone()).collect::<Vec<_>>().join(", ")))?;
                        Emulation { device: p.id, width: p.width, height: p.height, dpr: p.dpr, mobile: p.mobile, touch: p.touch, user_agent: p.user_agent, ..base }
                    }
                    None if width.is_none() && height.is_none() && dpr.is_none() && touch.is_none() && user_agent.is_none() => {
                        let e = self.emulation();
                        let text = format!("{} · {} × {} at {}x{}{}", e.device, e.width, e.height, e.dpr, if e.touch { ", touch" } else { "" }, if e.mobile { ", mobile" } else { "" });
                        return ok(text, json!({ "device": e.device, "width": e.width, "height": e.height, "dpr": e.dpr, "touch": e.touch, "mobile": e.mobile }), None);
                    }
                    None => Emulation { device: "custom".into(), ..base },
                };
                if let Some(w) = width {
                    emu.width = (*w).clamp(200, 3840);
                }
                if let Some(h) = height {
                    emu.height = (*h).clamp(200, 3840);
                }
                if let Some(d) = dpr {
                    emu.dpr = d.clamp(0.5, 4.0);
                }
                if let Some(t) = touch {
                    emu.touch = *t;
                }
                if let Some(ua) = user_agent {
                    emu.user_agent = Some(ua.clone()).filter(|u| !u.trim().is_empty());
                }
                let label = format!("{} ({} × {})", emu.device, emu.width, emu.height);
                self.set_emulation(emu)?;
                self.settle();
                ok(format!("Now emulating {label}.\n{}", self.page_line()), Value::Null, Some(label))
            }
            BrowserCmd::Offline { on } => {
                self.set_emulation(Emulation { offline: *on, ..self.emulation() })?;
                ok(if *on { "The browser is offline now.".into() } else { "The browser is online again.".into() }, json!({ "offline": on }), Some(if *on { "on".into() } else { "off".into() }))
            }
            BrowserCmd::Media { color_scheme, reduced_motion } => {
                let mut emu = self.emulation();
                let pick = |v: &Option<String>, allowed: &[&str], what: &str| -> Result<Option<Option<String>>, String> {
                    match v.as_deref() {
                        None => Ok(None),
                        Some("none" | "" | "reset") => Ok(Some(None)),
                        Some(x) if allowed.contains(&x) => Ok(Some(Some(x.to_string()))),
                        Some(x) => Err(format!("{what} takes {} or none, not {x}.", allowed.join(", "))),
                    }
                };
                if let Some(c) = pick(color_scheme, &["light", "dark"], "color_scheme")? {
                    emu.color_scheme = c;
                }
                if let Some(r) = pick(reduced_motion, &["reduce", "no-preference"], "reduced_motion")? {
                    emu.reduced_motion = r;
                }
                let label = format!("colour scheme {}, reduced motion {}", emu.color_scheme.as_deref().unwrap_or("as the system"), emu.reduced_motion.as_deref().unwrap_or("as the system"));
                self.set_emulation(emu)?;
                ok(format!("Set {label}."), Value::Null, Some(label))
            }
            BrowserCmd::Clipboard { text } => match text {
                Some(t) => {
                    lock(&self.state).clipboard = t.clone();
                    let _ = self.eval(&format!("window.__tlClipText = {}", js(t)));
                    ok(format!("Put {} characters on the page's clipboard.", t.chars().count()), Value::Null, None)
                }
                None => {
                    let in_page = self.eval("window.__tlClipText ?? null").ok().and_then(|v| v.as_str().map(str::to_string));
                    let t = in_page.unwrap_or_else(|| lock(&self.state).clipboard.clone());
                    ok(if t.is_empty() { "The page's clipboard is empty.".into() } else { short(&t, 4000) }, json!({ "text": t }), None)
                }
            },
            BrowserCmd::Dialog { accept, text } => {
                let (session, d) = lock(&self.state).dialog.clone().ok_or("No dialog is open.")?;
                let mut params = json!({ "accept": accept });
                if let Some(t) = text {
                    params["promptText"] = json!(t);
                }
                self.cdp.call(Some(&session), "Page.handleJavaScriptDialog", params)?;
                lock(&self.state).dialog = None;
                self.settle();
                let what = format!("{} {}", d.kind, js(&short(&d.message, 80)));
                ok(format!("{} the {what}.\n{}", if *accept { "Accepted" } else { "Dismissed" }, self.page_line()), Value::Null, Some(what))
            }
            BrowserCmd::Storage { area, op, key, value } => {
                let url = self.page().1;
                if !local_ok(&url) {
                    return Err(format!("Storage, like JavaScript, works only on the app you're building (localhost or the preview), not on {url}."));
                }
                let store = match area.as_str() {
                    "local" => "localStorage",
                    "session" => "sessionStorage",
                    other => return Err(format!("storage takes local or session, not {other}.")),
                };
                let need_key = || key.as_deref().ok_or_else(|| format!("Name the key: storage {area} {op} <key>"));
                let (expr, label) = match op.as_str() {
                    "get" => (format!("{store}.getItem({})", js(need_key()?)), need_key()?.to_string()),
                    "set" => (format!("({store}.setItem({}, {}), 'ok')", js(need_key()?), js(value.as_deref().unwrap_or(""))), need_key()?.to_string()),
                    "remove" => (format!("({store}.removeItem({}), 'ok')", js(need_key()?)), need_key()?.to_string()),
                    "clear" => (format!("({store}.clear(), 'ok')"), store.to_string()),
                    "list" => (format!("JSON.stringify(Object.keys({store}))"), store.to_string()),
                    other => return Err(format!("storage takes get, set, remove, clear or list, not {other}.")),
                };
                let v = self.eval(&expr)?;
                let text = match op.as_str() {
                    "get" => v.as_str().map(|s| short(s, 4000)).unwrap_or_else(|| format!("{label} isn't set.")),
                    "set" => format!("Set {label} in {store}."),
                    "remove" => format!("Removed {label} from {store}."),
                    "clear" => format!("Cleared {store}."),
                    _ => {
                        let keys: Vec<String> = v.as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
                        if keys.is_empty() { format!("{store} is empty.") } else { keys.join("\n") }
                    }
                };
                ok(text, json!({ "value": v }), Some(label))
            }
            _ => Err(format!("{} isn't something this browser does.", cmd.kind())),
        }
    }
}
