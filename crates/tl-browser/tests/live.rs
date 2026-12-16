//! Drives a real headless Chromium. Run with `cargo test -p tl-browser -- --ignored` on a Mac with Chrome or Playwright's Chromium.

use std::sync::Arc;
use tl_browser::{Browsers, Preview};
use tl_core::agent_browser::{BrowserActor, BrowserCmd};

const PAGE: &str = "data:text/html,<title>Pocket</title><h1>Sign in</h1><label>Email <input id=email></label><select id=plan><option>Free</option><option>Pro</option></select><button onclick=\"document.querySelector('h1').textContent='Welcome '+email.value;console.error('boom')\">Continue</button>";

#[test]
#[ignore]
fn drives_a_page_by_refs() {
    let dir = std::env::temp_dir().join(format!("tl-browser-live-{}", std::process::id()));
    let browsers = Browsers::new(dir.clone(), Arc::new(|_, _| {}));
    let preview = Preview::default();
    let run = |cmd: BrowserCmd| browsers.run("/repo", "FEAT-1", &cmd, BrowserActor::Agent, &preview).map(|r| r.text);
    run(BrowserCmd::Open { url: Some(PAGE.into()) }).expect("open");
    let snap = run(BrowserCmd::Snapshot { interactive: false }).expect("snapshot");
    println!("{snap}");
    assert!(snap.contains("textbox \"Email\" [ref=e1]"), "{snap}");
    assert!(snap.contains("combobox [expanded=false] [ref=e2]: \"Free\" options: \"Free\", \"Pro\""), "{snap}");
    assert!(snap.contains("button \"Continue\" [ref=e3]"), "{snap}");
    assert!(!snap.contains("text \"Email\""), "{snap}");
    assert!(snap.contains("Page: Pocket — data:"), "{snap}");
    run(BrowserCmd::Fill { target: "e1".into(), value: "ada@example.com".into() }).expect("fill");
    println!("{}", run(BrowserCmd::Select { target: "#plan".into(), value: "Pro".into() }).expect("select"));
    let clicked = run(BrowserCmd::Click { target: "e3".into() }).expect("click");
    println!("{clicked}");
    assert!(clicked.contains("1 new console error: boom"), "{clicked}");
    run(BrowserCmd::Wait { text: Some("Welcome ada@example.com".into()), gone: None, selector: None, url: None, navigation: false, timeout_ms: Some(3000) }).expect("wait");
    let shot = dir.join("shot.png");
    run(BrowserCmd::Screenshot { path: Some(shot.to_string_lossy().into()), full: false }).expect("shot");
    assert!(std::fs::metadata(&shot).map(|m| m.len() > 1000).unwrap_or(false));
    assert!(run(BrowserCmd::Eval { expression: "1+1".into() }).is_err(), "eval on a data: page must be refused");
    println!("{}", run(BrowserCmd::Console { errors: true, clear: false }).expect("console"));
    println!("{}", run(BrowserCmd::Press { key: "Tab".into(), target: None }).expect("press"));
    run(BrowserCmd::TabNew { url: Some("about:blank".into()) }).expect("tab");
    println!("{}", run(BrowserCmd::Tabs).expect("tabs"));
    run(BrowserCmd::TabClose { index: None }).expect("tab close");
    let frame = browsers.frame("/repo", "FEAT-1", 0);
    assert!(frame.is_some_and(|f| !f.jpeg_base64.is_empty()));
    run(BrowserCmd::Close).expect("close");
    let _ = std::fs::remove_dir_all(dir);
}
