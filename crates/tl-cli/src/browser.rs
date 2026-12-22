//! `threadline browser …`: the feature's headless browser, for agents.

use crate::args::Args;
use crate::fail::Fail;
use tl_core::agent_browser::{parse_ref, BrowserCmd};
use tl_core::app_notes::{listing, AppNote, AppNotesView};

fn looks_like_target(w: &str) -> bool {
    parse_ref(w).is_some() || w.starts_with(['#', '.', '[']) || w.contains("::")
}

fn rest(words: &[&str], from: usize) -> String {
    words.get(from..).map(|w| w.join(" ")).unwrap_or_default()
}

fn need<'a>(words: &[&'a str], i: usize, what: &str) -> Result<&'a str, Fail> {
    words.get(i).copied().ok_or_else(|| Fail::usage(format!("Missing {what}: threadline help browser {}", words.first().copied().unwrap_or(""))))
}

fn number(w: &str, what: &str) -> Result<u32, Fail> {
    w.parse::<u32>().map_err(|_| Fail::usage(format!("{what} takes a number, not {w}.")))
}

/// The words after `browser`, as a command.
pub fn parse(words: &[&str], args: &Args) -> Result<BrowserCmd, Fail> {
    let sub = words.first().copied().ok_or_else(|| Fail::usage("Name a browser command, like open, snapshot or click. threadline help lists them."))?;
    Ok(match sub {
        "open" => BrowserCmd::Open { url: words.get(1).map(|u| u.to_string()).or_else(|| args.value("url").map(str::to_string)) },
        "goto" | "navigate" => BrowserCmd::Goto { url: need(words, 1, "the address")?.to_string() },
        "back" => BrowserCmd::Back,
        "forward" => BrowserCmd::Forward,
        "reload" => BrowserCmd::Reload,
        "snapshot" => BrowserCmd::Snapshot { interactive: args.flag("interactive") },
        "click" => BrowserCmd::Click { target: need(words, 1, "the element (a ref like e3, or a CSS selector)")?.to_string() },
        "hover" => BrowserCmd::Hover { target: need(words, 1, "the element")?.to_string() },
        "type" => {
            let (target, from) = match words.get(1) {
                Some(w) if words.len() > 2 && looks_like_target(w) => (Some(w.to_string()), 2),
                _ => (None, 1),
            };
            let text = rest(words, from);
            if text.is_empty() {
                return Err(Fail::usage("Write the text: threadline browser type [e3] \"<text>\""));
            }
            BrowserCmd::Type { target, text }
        }
        "fill" => BrowserCmd::Fill { target: need(words, 1, "the field")?.to_string(), value: rest(words, 2) },
        "select" => {
            let value = rest(words, 2);
            if value.is_empty() {
                return Err(Fail::usage("Name the option: threadline browser select e4 \"Pro\""));
            }
            BrowserCmd::Select { target: need(words, 1, "the select box")?.to_string(), value }
        }
        "press" => BrowserCmd::Press { key: need(words, 1, "the key, like Enter")?.to_string(), target: words.get(2).map(|w| w.to_string()) },
        "scroll" => match words.get(1).copied() {
            None => BrowserCmd::Scroll { target: None, dy: 600 },
            Some(dir @ ("down" | "up")) => {
                let px = words.get(2).map(|w| number(w, "scroll")).transpose()?.unwrap_or(600) as i32;
                BrowserCmd::Scroll { target: None, dy: if dir == "up" { -px } else { px } }
            }
            Some(t) => BrowserCmd::Scroll { target: Some(t.to_string()), dy: 0 },
        },
        "screenshot" => BrowserCmd::Screenshot { path: words.get(1).map(|p| absolute(p)), full: args.flag("full") },
        "console" => BrowserCmd::Console { errors: args.flag("errors"), clear: args.flag("clear") },
        "network" => BrowserCmd::Network { clear: args.flag("clear") },
        "wait" => {
            let timeout_ms = match args.value("timeout") {
                Some(t) => Some(t.parse::<f64>().map(|s| (s * 1000.0) as u32).map_err(|_| Fail::usage("--timeout takes seconds, like 10."))?),
                None => None,
            };
            let cmd = BrowserCmd::Wait {
                text: args.value("text").map(str::to_string),
                gone: args.value("gone").map(str::to_string),
                selector: args.value("selector").map(str::to_string),
                url: args.value("url").map(str::to_string),
                navigation: args.flag("navigation"),
                timeout_ms,
            };
            if let BrowserCmd::Wait { text: None, gone: None, selector: None, url: None, navigation: false, .. } = cmd {
                return Err(Fail::usage("Say what to wait for: --text, --gone, --selector, --url or --navigation."));
            }
            cmd
        }
        "tabs" => BrowserCmd::Tabs,
        "tab" => match words.get(1).copied() {
            Some("new") => BrowserCmd::TabNew { url: words.get(2).map(|u| u.to_string()) },
            Some("switch") => BrowserCmd::TabSwitch { index: number(need(words, 2, "the tab number")?, "tab switch")? },
            Some("close") => BrowserCmd::TabClose { index: words.get(2).map(|w| number(w, "tab close")).transpose()? },
            Some(n) if n.parse::<u32>().is_ok() => BrowserCmd::TabSwitch { index: number(n, "tab")? },
            None | Some("list") => BrowserCmd::Tabs,
            Some(other) => return Err(Fail::usage(format!("tab takes new, switch <n> or close [n], not {other}."))),
        },
        "eval" => {
            let expression = rest(words, 1);
            if expression.trim().is_empty() {
                return Err(Fail::usage("Write the JavaScript: threadline browser eval \"document.title\""));
            }
            BrowserCmd::Eval { expression }
        }
        "close" => BrowserCmd::Close,
        "dblclick" => BrowserCmd::Dblclick { target: need(words, 1, "the element")?.to_string() },
        "check" => BrowserCmd::Check { target: need(words, 1, "the checkbox")?.to_string() },
        "uncheck" => BrowserCmd::Uncheck { target: need(words, 1, "the checkbox")?.to_string() },
        "focus" => BrowserCmd::Focus { target: need(words, 1, "the element")?.to_string() },
        "clear" => BrowserCmd::Clear { target: need(words, 1, "the field")?.to_string() },
        "scrollintoview" => BrowserCmd::Scroll { target: Some(need(words, 1, "the element")?.to_string()), dy: 0 },
        "inserttext" => BrowserCmd::Type { target: None, text: need(words, 1, "the text").map(|_| rest(words, 1))? },
        "keypress" => BrowserCmd::Press { key: need(words, 1, "the key, like Enter")?.to_string(), target: words.get(2).map(|w| w.to_string()) },
        "drag" => BrowserCmd::Drag { from: need(words, 1, "the element to drag")?.to_string(), to: need(words, 2, "where to drop it")?.to_string() },
        "upload" => {
            let target = need(words, 1, "the file input")?.to_string();
            let files: Vec<String> = words.get(2..).unwrap_or_default().iter().map(|f| absolute(f)).collect();
            if files.is_empty() {
                return Err(Fail::usage("Name the files: threadline browser upload e5 ./photo.png"));
            }
            BrowserCmd::Upload { target, files }
        }
        "download" => BrowserCmd::Download { target: words.get(1).map(|w| w.to_string()), dir: args.value("to").map(absolute) },
        "get" => {
            let what = need(words, 1, "what to get: text, html, value, attr, box, url or title")?.to_string();
            BrowserCmd::Get { target: words.get(2).map(|w| w.to_string()), name: words.get(3).map(|w| w.to_string()).or_else(|| args.value("name").map(str::to_string)), what }
        }
        "is" => BrowserCmd::Is { what: need(words, 1, "what to check: visible, enabled, checked, focused or editable")?.to_string(), target: need(words, 2, "the element")?.to_string() },
        "find" => {
            let by = need(words, 1, "how to find: role, text, label, placeholder or testid")?.to_string();
            let value = rest(words, 2);
            if value.is_empty() {
                return Err(Fail::usage("Say what to find: threadline browser find text \"Add to cart\""));
            }
            BrowserCmd::Find { by, value, name: args.value("name").map(str::to_string) }
        }
        "highlight" => BrowserCmd::Highlight { target: need(words, 1, "the element")?.to_string() },
        "mouse" => {
            let action = need(words, 1, "move, down, up, click or wheel")?.to_string();
            let num = |w: Option<&&str>, what: &str| -> Result<Option<f64>, Fail> { w.map(|w| w.parse::<f64>().map_err(|_| Fail::usage(format!("{what} takes a number, not {w}.")))).transpose() };
            let float = |name: &str| -> Result<Option<f64>, Fail> { args.value(name).map(|v| v.parse::<f64>().map_err(|_| Fail::usage(format!("--{name} takes a number.")))).transpose() };
            if action == "wheel" {
                BrowserCmd::Mouse { action, x: float("x")?, y: float("y")?, dy: num(words.get(2), "wheel")?.or(float("dy")?), dx: num(words.get(3), "wheel")?.or(float("dx")?) }
            } else {
                BrowserCmd::Mouse { action, x: num(words.get(2), "x")?.or(float("x")?), y: num(words.get(3), "y")?.or(float("y")?), dx: None, dy: None }
            }
        }
        "device" => device(words.get(1).copied(), args)?,
        "offline" => BrowserCmd::Offline { on: on_off(words.get(1).copied().unwrap_or("on"))? },
        "media" => media(words, 1, args)?,
        "set" => match need(words, 1, "what to set: device, offline, media, headers, credentials or downloads")? {
            "device" => device(words.get(2).copied(), args)?,
            "offline" => BrowserCmd::Offline { on: on_off(need(words, 2, "on or off")?)? },
            "media" => media(words, 2, args)?,
            "headers" => {
                if args.flag("clear") {
                    BrowserCmd::Headers { headers: Default::default(), clear: true }
                } else {
                    let raw = rest(words, 2);
                    let headers = serde_json::from_str(&raw).map_err(|_| Fail::usage("Pass the headers as JSON: threadline browser set headers '{\"X-Team\":\"blue\"}'"))?;
                    BrowserCmd::Headers { headers, clear: false }
                }
            }
            "credentials" => {
                if args.flag("clear") {
                    BrowserCmd::Credentials { user: None, pass: None, clear: true }
                } else {
                    let user = need(words, 2, "the user name")?.to_string();
                    let pass = match words.get(3) {
                        Some(p) => p.to_string(),
                        None if args.flag("password-stdin") => {
                            let mut line = String::new();
                            std::io::stdin().read_line(&mut line).map_err(|e| Fail::from(e.to_string()))?;
                            line.trim_end_matches(['\n', '\r']).to_string()
                        }
                        None => return Err(Fail::usage("Pass the password, or pipe it in with --password-stdin.")),
                    };
                    BrowserCmd::Credentials { user: Some(user), pass: Some(pass), clear: false }
                }
            }
            "downloads" => BrowserCmd::Download { target: None, dir: Some(absolute(need(words, 2, "the folder")?)) },
            other => return Err(Fail::usage(format!("set takes device, offline, media, headers, credentials or downloads, not {other}."))),
        },
        "clipboard" => match words.get(1).copied() {
            None | Some("read") => BrowserCmd::Clipboard { text: None },
            Some("write") => BrowserCmd::Clipboard { text: Some(need(words, 2, "the text").map(|_| rest(words, 2))?) },
            Some(other) => return Err(Fail::usage(format!("clipboard takes read or write <text>, not {other}."))),
        },
        "dialog" => match need(words, 1, "accept or dismiss")? {
            "accept" => BrowserCmd::Dialog { accept: true, text: Some(rest(words, 2)).filter(|t| !t.is_empty()) },
            "dismiss" => BrowserCmd::Dialog { accept: false, text: None },
            other => return Err(Fail::usage(format!("dialog takes accept [text] or dismiss, not {other}."))),
        },
        "storage" => {
            let area = need(words, 1, "local or session")?.to_string();
            let op = words.get(2).copied().unwrap_or("list").to_string();
            BrowserCmd::Storage { area, op, key: words.get(3).map(|w| w.to_string()), value: Some(rest(words, 4)).filter(|v| !v.is_empty()) }
        }
        "profile" | "profiles" => {
            let action = words.get(1).copied().unwrap_or("list").to_string();
            BrowserCmd::Profile { action, name: words.get(2).map(|w| w.to_string()), from: args.value("from").map(str::to_string) }
        }
        other => return Err(Fail::usage(format!("Unknown browser command: {other}."))),
    })
}

fn on_off(w: &str) -> Result<bool, Fail> {
    match w {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        other => Err(Fail::usage(format!("Say on or off, not {other}."))),
    }
}

fn device(name: Option<&str>, args: &Args) -> Result<BrowserCmd, Fail> {
    let int = |n: &str| -> Result<Option<u32>, Fail> { args.value(n).map(|v| number(v, &format!("--{n}"))).transpose() };
    let dpr = args.value("dpr").map(|v| v.parse::<f64>().map_err(|_| Fail::usage("--dpr takes a number, like 2."))).transpose()?;
    Ok(BrowserCmd::Device {
        name: name.map(str::to_string),
        width: int("width")?,
        height: int("height")?,
        dpr,
        touch: args.flag("touch").then_some(true).or(args.flag("no-touch").then_some(false)),
        user_agent: args.value("ua").map(str::to_string),
    })
}

fn media(words: &[&str], from: usize, args: &Args) -> Result<BrowserCmd, Fail> {
    let mut color_scheme = args.value("color-scheme").map(str::to_string);
    let mut reduced_motion = args.value("reduced-motion").map(str::to_string);
    for w in words.get(from..).unwrap_or_default() {
        match *w {
            "dark" | "light" => color_scheme = Some(w.to_string()),
            "reduce" | "no-preference" => reduced_motion = Some(w.to_string()),
            "reset" => {
                color_scheme = Some("none".into());
                reduced_motion = Some("none".into());
            }
            other => return Err(Fail::usage(format!("media takes dark, light, reduce, no-preference or reset, not {other}."))),
        }
    }
    if color_scheme.is_none() && reduced_motion.is_none() {
        return Err(Fail::usage("Say what to emulate: threadline browser media dark reduce"));
    }
    Ok(BrowserCmd::Media { color_scheme, reduced_motion })
}

fn absolute(p: &str) -> String {
    let path = std::path::Path::new(p);
    if path.is_absolute() {
        return p.to_string();
    }
    std::env::current_dir().map(|d| d.join(path).to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string())
}

/// What `browser notes` answers: the notes still waiting (every note with `all`), as text and as JSON.
pub fn notes_reply(view: &AppNotesView, all: bool) -> (serde_json::Value, String) {
    let shown: Vec<&AppNote> = view.notes.iter().filter(|n| all || n.unsent()).collect();
    (serde_json::json!({ "notes": shown, "unsent": view.unsent }), listing(&shown, all))
}

/// The note numbers after `resolve` or `reopen`.
pub fn note_numbers(words: &[&str]) -> Result<Vec<u32>, Fail> {
    if words.is_empty() {
        return Err(Fail::usage("Name the note: threadline browser notes resolve 2"));
    }
    words.iter().map(|w| w.trim_start_matches('#').parse::<u32>().map_err(|_| Fail::usage(format!("Notes go by number, like 2, not {w}.")))).collect()
}

/// Flags each browser command takes, beyond the global ones.
pub fn flags(sub: Option<&str>) -> &'static [&'static str] {
    match sub {
        Some("snapshot") => &["interactive"],
        Some("screenshot") => &["full"],
        Some("console") => &["errors", "clear"],
        Some("network") => &["clear"],
        Some("wait") => &["navigation"],
        Some("notes") => &["all"],
        Some("set") => &["clear", "password-stdin", "touch", "no-touch"],
        Some("device") => &["touch", "no-touch"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(line: &str) -> Result<BrowserCmd, Fail> {
        let args = Args::parse(shell_words(line)).expect("args");
        let words: Vec<&str> = args.words.iter().map(String::as_str).collect();
        parse(&words[1..], &args)
    }

    fn shell_words(line: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut quoted = false;
        for c in line.chars() {
            match c {
                '"' => quoted = !quoted,
                ' ' if !quoted => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                c => cur.push(c),
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }

    #[test]
    fn reads_navigation_and_snapshot() {
        assert_eq!(cmd("browser open").ok(), Some(BrowserCmd::Open { url: None }));
        assert_eq!(cmd("browser open localhost:3000").ok(), Some(BrowserCmd::Open { url: Some("localhost:3000".into()) }));
        assert_eq!(cmd("browser goto /cart").ok(), Some(BrowserCmd::Goto { url: "/cart".into() }));
        assert_eq!(cmd("browser snapshot --interactive").ok(), Some(BrowserCmd::Snapshot { interactive: true }));
        assert!(cmd("browser goto").is_err());
        assert!(cmd("browser fly").is_err());
    }

    #[test]
    fn reads_actions_by_ref_or_selector() {
        assert_eq!(cmd("browser click e3").ok(), Some(BrowserCmd::Click { target: "e3".into() }));
        assert_eq!(cmd("browser fill @e1 ada@example.com").ok(), Some(BrowserCmd::Fill { target: "@e1".into(), value: "ada@example.com".into() }));
        assert_eq!(cmd("browser fill e1").ok(), Some(BrowserCmd::Fill { target: "e1".into(), value: String::new() }));
        assert_eq!(cmd("browser type e2 \"hello world\"").ok(), Some(BrowserCmd::Type { target: Some("e2".into()), text: "hello world".into() }));
        assert_eq!(cmd("browser type hello world").ok(), Some(BrowserCmd::Type { target: None, text: "hello world".into() }));
        assert_eq!(cmd("browser type #q milk").ok(), Some(BrowserCmd::Type { target: Some("#q".into()), text: "milk".into() }));
        assert_eq!(cmd("browser select e4 Pro plan").ok(), Some(BrowserCmd::Select { target: "e4".into(), value: "Pro plan".into() }));
        assert_eq!(cmd("browser press Enter").ok(), Some(BrowserCmd::Press { key: "Enter".into(), target: None }));
        assert_eq!(cmd("browser press Tab e2").ok(), Some(BrowserCmd::Press { key: "Tab".into(), target: Some("e2".into()) }));
        assert_eq!(cmd("browser scroll").ok(), Some(BrowserCmd::Scroll { target: None, dy: 600 }));
        assert_eq!(cmd("browser scroll up 200").ok(), Some(BrowserCmd::Scroll { target: None, dy: -200 }));
        assert_eq!(cmd("browser scroll e9").ok(), Some(BrowserCmd::Scroll { target: Some("e9".into()), dy: 0 }));
        assert!(cmd("browser select e4").is_err());
        assert!(cmd("browser scroll down far").is_err());
    }

    #[test]
    fn reads_waits_tabs_and_the_rest() {
        assert_eq!(
            cmd("browser wait --text Saved --timeout 2.5").ok(),
            Some(BrowserCmd::Wait { text: Some("Saved".into()), gone: None, selector: None, url: None, navigation: false, timeout_ms: Some(2500) })
        );
        assert!(matches!(cmd("browser wait --navigation"), Ok(BrowserCmd::Wait { navigation: true, .. })));
        assert!(cmd("browser wait").is_err());
        assert_eq!(cmd("browser tab new localhost:3000").ok(), Some(BrowserCmd::TabNew { url: Some("localhost:3000".into()) }));
        assert_eq!(cmd("browser tab switch 2").ok(), Some(BrowserCmd::TabSwitch { index: 2 }));
        assert_eq!(cmd("browser tab 3").ok(), Some(BrowserCmd::TabSwitch { index: 3 }));
        assert_eq!(cmd("browser tab close").ok(), Some(BrowserCmd::TabClose { index: None }));
        assert_eq!(cmd("browser tabs").ok(), Some(BrowserCmd::Tabs));
        assert_eq!(cmd("browser console --errors").ok(), Some(BrowserCmd::Console { errors: true, clear: false }));
        assert_eq!(cmd("browser eval \"document.title\"").ok(), Some(BrowserCmd::Eval { expression: "document.title".into() }));
        assert_eq!(cmd("browser screenshot /tmp/a.png --full").ok(), Some(BrowserCmd::Screenshot { path: Some("/tmp/a.png".into()), full: true }));
        assert!(matches!(cmd("browser screenshot shot.png"), Ok(BrowserCmd::Screenshot { path: Some(p), .. }) if p.ends_with("/shot.png") && p.starts_with('/')));
        assert_eq!(flags(Some("console")), ["errors", "clear"]);
    }

    #[test]
    fn notes_list_what_waits_and_take_numbers() {
        use tl_core::app_notes::{AppNotes, NoteAnchor, NoteSurface};
        let mut notes = AppNotes::default();
        let anchor = |sel: &str| NoteAnchor { selector: sel.into(), url: "http://localhost:3000/".into(), ..NoteAnchor::default() };
        notes.add("Make it primary", anchor("#pay"), NoteSurface::Browser, None, 1);
        notes.add("Done already", anchor("#total"), NoteSurface::Preview, None, 2);
        notes.set_resolved(2, true, 3);
        let view = AppNotesView { unsent: 1, notes: notes.notes };
        let (data, text) = notes_reply(&view, false);
        assert_eq!(data["notes"].as_array().map(Vec::len), Some(1));
        assert!(text.starts_with("1. Make it primary") && !text.contains("Done already"));
        let (data, text) = notes_reply(&view, true);
        assert_eq!(data["notes"].as_array().map(Vec::len), Some(2));
        assert!(text.contains("2. (resolved) Done already"));
        assert_eq!(note_numbers(&["2", "#3"]).ok(), Some(vec![2, 3]));
        assert!(note_numbers(&[]).is_err());
        assert!(note_numbers(&["two"]).is_err());
        assert_eq!(flags(Some("notes")), ["all"]);
    }

    #[test]
    fn reads_the_orca_sized_command_set() {
        assert_eq!(cmd("browser dblclick e2").ok(), Some(BrowserCmd::Dblclick { target: "e2".into() }));
        assert_eq!(cmd("browser uncheck #terms").ok(), Some(BrowserCmd::Uncheck { target: "#terms".into() }));
        assert_eq!(cmd("browser drag e1 e4").ok(), Some(BrowserCmd::Drag { from: "e1".into(), to: "e4".into() }));
        assert!(matches!(cmd("browser upload e5 a.png /tmp/b.png"), Ok(BrowserCmd::Upload { files, .. }) if files.len() == 2 && files.iter().all(|f| f.starts_with('/'))));
        assert!(cmd("browser upload e5").is_err());
        assert_eq!(cmd("browser get attr e3 href").ok(), Some(BrowserCmd::Get { what: "attr".into(), target: Some("e3".into()), name: Some("href".into()) }));
        assert_eq!(cmd("browser get url").ok(), Some(BrowserCmd::Get { what: "url".into(), target: None, name: None }));
        assert_eq!(cmd("browser is checked e7").ok(), Some(BrowserCmd::Is { what: "checked".into(), target: "e7".into() }));
        assert_eq!(cmd("browser find role button --name Save").ok(), Some(BrowserCmd::Find { by: "role".into(), value: "button".into(), name: Some("Save".into()) }));
        assert_eq!(cmd("browser find text \"Add to cart\"").ok(), Some(BrowserCmd::Find { by: "text".into(), value: "Add to cart".into(), name: None }));
        assert_eq!(cmd("browser mouse click 10 20").ok(), Some(BrowserCmd::Mouse { action: "click".into(), x: Some(10.0), y: Some(20.0), dx: None, dy: None }));
        assert_eq!(cmd("browser mouse wheel 300").ok(), Some(BrowserCmd::Mouse { action: "wheel".into(), x: None, y: None, dx: None, dy: Some(300.0) }));
        assert_eq!(cmd("browser device iphone-16").ok(), Some(BrowserCmd::Device { name: Some("iphone-16".into()), width: None, height: None, dpr: None, touch: None, user_agent: None }));
        assert!(matches!(cmd("browser set device --width 500 --height 900 --dpr 2 --touch"), Ok(BrowserCmd::Device { name: None, width: Some(500), height: Some(900), touch: Some(true), .. })));
        assert_eq!(cmd("browser set offline on").ok(), Some(BrowserCmd::Offline { on: true }));
        assert_eq!(cmd("browser media dark reduce").ok(), Some(BrowserCmd::Media { color_scheme: Some("dark".into()), reduced_motion: Some("reduce".into()) }));
        assert!(cmd("browser media").is_err());
        let raw = Args::parse(["browser", "set", "headers", r#"{"X-Team":"blue"}"#].map(String::from)).expect("args");
        let words: Vec<&str> = raw.words.iter().map(String::as_str).collect();
        assert!(matches!(parse(&words[1..], &raw), Ok(BrowserCmd::Headers { headers, clear: false }) if headers["X-Team"] == "blue"));
        assert!(matches!(cmd("browser set headers --clear"), Ok(BrowserCmd::Headers { clear: true, .. })));
        assert_eq!(cmd("browser set credentials ada s3cret").ok(), Some(BrowserCmd::Credentials { user: Some("ada".into()), pass: Some("s3cret".into()), clear: false }));
        assert_eq!(cmd("browser clipboard write hello there").ok(), Some(BrowserCmd::Clipboard { text: Some("hello there".into()) }));
        assert_eq!(cmd("browser clipboard").ok(), Some(BrowserCmd::Clipboard { text: None }));
        assert_eq!(cmd("browser dialog accept Ada").ok(), Some(BrowserCmd::Dialog { accept: true, text: Some("Ada".into()) }));
        assert_eq!(cmd("browser storage local set theme dark").ok(), Some(BrowserCmd::Storage { area: "local".into(), op: "set".into(), key: Some("theme".into()), value: Some("dark".into()) }));
        assert_eq!(cmd("browser profile clone admin-2 --from admin").ok(), Some(BrowserCmd::Profile { action: "clone".into(), name: Some("admin-2".into()), from: Some("admin".into()) }));
        assert_eq!(cmd("browser profile").ok(), Some(BrowserCmd::Profile { action: "list".into(), name: None, from: None }));
        assert!(matches!(cmd("browser download e3 --to /tmp/dl"), Ok(BrowserCmd::Download { target: Some(_), dir: Some(d) }) if d == "/tmp/dl"));
    }
}
