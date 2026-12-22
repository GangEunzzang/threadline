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
        other => return Err(Fail::usage(format!("Unknown browser command: {other}."))),
    })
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
}
