//! Notes a person pins to elements of the running app, for the feature's agent.
use serde::{Deserialize, Serialize};

pub const NOTE_CHARS: usize = 2000;
pub const NOTES_KEPT: usize = 200;

/// The script that names an element, finds it again and looks for its source file, in the page.
pub const ANCHOR_JS: &str = include_str!("anchor.js");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NoteSurface {
    #[default]
    Preview,
    Browser,
}

/// A rectangle in the page's CSS pixels, from the window's top-left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NoteBox {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Where a note is pinned: enough to find the element again and to tell an agent which one it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NoteAnchor {
    pub selector: String,
    pub tag: String,
    /// The element's own words, shortened.
    pub text: String,
    pub rect: NoteBox,
    #[serde(default)]
    pub scroll_x: i32,
    #[serde(default)]
    pub scroll_y: i32,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub url: String,
    /// The file that renders it, `src/Cart.tsx:42`, when the page says.
    #[serde(default)]
    pub source: Option<String>,
    /// The nearest component's name.
    #[serde(default)]
    pub component: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AppNote {
    pub id: u32,
    pub text: String,
    pub anchor: NoteAnchor,
    pub surface: NoteSurface,
    /// A picture of the element, as a file the agent can read.
    pub shot: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub sent_ms: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub resolved_ms: Option<i64>,
}

impl AppNote {
    pub fn unsent(&self) -> bool {
        self.sent_ms.is_none() && self.resolved_ms.is_none()
    }
}

/// What the person typed and where they clicked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AppNoteDraft {
    pub text: String,
    pub anchor: NoteAnchor,
    pub surface: NoteSurface,
    /// The element's picture as a PNG, when the pane has one.
    #[serde(default)]
    pub png_base64: Option<String>,
}

/// A feature's notes as this Mac keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppNotes {
    #[serde(default)]
    pub next: u32,
    #[serde(default)]
    pub notes: Vec<AppNote>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AppNotesView {
    pub notes: Vec<AppNote>,
    pub unsent: u32,
}

/// Where a note's element is on the page now; no rectangle when it's gone or on another page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotePin {
    pub id: u32,
    pub rect: Option<NoteBox>,
}

fn clip(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect()
}

impl AppNotes {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Adds a note and returns its number; the oldest resolved or sent notes make room past the limit.
    pub fn add(&mut self, text: &str, mut anchor: NoteAnchor, surface: NoteSurface, shot: Option<String>, now_ms: i64) -> Option<u32> {
        let text = clip(text, NOTE_CHARS);
        if text.is_empty() || anchor.selector.trim().is_empty() {
            return None;
        }
        anchor.selector = clip(&anchor.selector, 500);
        anchor.text = clip(&anchor.text.split_whitespace().collect::<Vec<_>>().join(" "), 200);
        anchor.component = anchor.component.map(|c| clip(&c, 80)).filter(|c| !c.is_empty());
        self.next = self.next.max(self.notes.iter().map(|n| n.id).max().unwrap_or(0)) + 1;
        let id = self.next;
        self.notes.push(AppNote { id, text, anchor, surface, shot, at_ms: now_ms, sent_ms: None, resolved_ms: None });
        while self.notes.len() > NOTES_KEPT {
            let drop = self.notes.iter().position(|n| !n.unsent()).unwrap_or(0);
            self.notes.remove(drop);
        }
        Some(id)
    }

    /// Resolves a note, or reopens it: a reopened note waits to be sent again.
    pub fn set_resolved(&mut self, id: u32, resolved: bool, now_ms: i64) -> bool {
        match self.notes.iter_mut().find(|n| n.id == id) {
            Some(n) => {
                n.resolved_ms = resolved.then_some(now_ms);
                if !resolved {
                    n.sent_ms = None;
                }
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: u32) -> Option<AppNote> {
        let i = self.notes.iter().position(|n| n.id == id)?;
        Some(self.notes.remove(i))
    }

    pub fn unsent(&self) -> Vec<&AppNote> {
        self.notes.iter().filter(|n| n.unsent()).collect()
    }

    /// The notes to send: the named ones that are still open, or every unsent one.
    pub fn to_send(&self, ids: Option<&[u32]>) -> Vec<&AppNote> {
        match ids {
            Some(ids) => self.notes.iter().filter(|n| ids.contains(&n.id) && n.resolved_ms.is_none()).collect(),
            None => self.unsent(),
        }
    }

    pub fn mark_sent(&mut self, ids: &[u32], now_ms: i64) {
        for n in self.notes.iter_mut().filter(|n| ids.contains(&n.id)) {
            n.sent_ms = Some(now_ms);
        }
    }
}

/// The page a URL names, whatever host serves it: the preview's proxy and the app itself show the same page.
pub fn page_key(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let path = rest.find('/').map_or("/", |i| &rest[i..]);
    let path = path.split(['?', '#']).next().unwrap_or("/").trim_end_matches('/');
    if path.is_empty() { "/".into() } else { path.to_string() }
}

const SOURCE_EXT: [&str; 12] = ["tsx", "jsx", "ts", "js", "vue", "svelte", "astro", "mjs", "cjs", "html", "mdx", "erb"];

fn split_line(raw: &str) -> (&str, Option<u32>) {
    let mut path = raw;
    let mut line = None;
    for _ in 0..2 {
        match path.rsplit_once(':') {
            Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) && !head.is_empty() => {
                line = tail.parse().ok();
                path = head;
            }
            _ => break,
        }
    }
    (path, line)
}

/// The repository file a page's own hint names, as `path` or `path:line`.
///
/// `raw` is whatever the page had: a data attribute, React's debug source, a dev server address or a source map
/// name (`webpack://app/./src/Cart.tsx`, `/@fs/Users/…/src/Cart.tsx`, `http://localhost:5173/src/Cart.tsx?t=1:42:7`).
/// `dir` is the feature's folder and `files` what is in it; a hint that names no file there gives nothing.
pub fn resolve_source(raw: &str, files: &[String], dir: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 1000 {
        return None;
    }
    let (path, line) = split_line(raw);
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let path = match path.split_once("://") {
        Some((scheme, rest)) if scheme.starts_with("webpack") || scheme == "rsc" => match rest.find("./") {
            Some(i) if !rest[..i].ends_with('.') => rest[i + 2..].to_string(),
            _ => rest.trim_start_matches('/').split_once('/').map_or(rest, |(_, tail)| tail).to_string(),
        },
        Some(("file", rest)) => rest.to_string(),
        Some((_, rest)) => rest.find('/').map_or("", |i| &rest[i..]).to_string(),
        None => path.to_string(),
    };
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("/@fs").unwrap_or(&path);
    let dir = dir.trim_end_matches('/');
    let relative = if dir.is_empty() { path } else { path.strip_prefix(dir).filter(|p| p.starts_with('/')).unwrap_or(path) };
    let mut clean: Vec<&str> = Vec::new();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                clean.pop()?;
            }
            p => clean.push(p),
        }
    }
    if clean.is_empty() || clean.iter().any(|p| *p == "node_modules" || p.starts_with("@vite") || p.starts_with("@react-refresh") || *p == ".vite") {
        return None;
    }
    let ext = clean.last().and_then(|f| f.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase())?;
    if !SOURCE_EXT.contains(&ext.as_str()) {
        return None;
    }
    let mut found = None;
    for skip in 0..clean.len().saturating_sub(1).max(1) {
        let tail = clean[skip..].join("/");
        if skip == 0 && files.contains(&tail) {
            found = Some(tail);
            break;
        }
        let suffix = format!("/{tail}");
        let mut hits = files.iter().filter(|f| **f == tail || f.ends_with(&suffix));
        if let (Some(hit), None) = (hits.next(), hits.next()) {
            found = Some(hit.clone());
            break;
        }
    }
    let file = found?;
    Some(match line.filter(|l| *l > 0) {
        Some(l) => format!("{file}:{l}"),
        None => file,
    })
}

fn element_line(a: &NoteAnchor) -> String {
    if a.text.is_empty() {
        format!("`{}`", a.selector)
    } else {
        format!("`{}` \"{}\"", a.selector, a.text)
    }
}

fn source_line(a: &NoteAnchor) -> Option<String> {
    match (&a.source, &a.component) {
        (Some(s), Some(c)) => Some(format!("`{s}` (component {c})")),
        (Some(s), None) => Some(format!("`{s}`")),
        (None, Some(c)) => Some(format!("component {c}; the page didn't say which file")),
        (None, None) => None,
    }
}

fn block(n: &AppNote) -> String {
    let a = &n.anchor;
    let mut lines = vec![format!("{}. {}", n.id, n.text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "))];
    lines.push(format!("   - page: {} ({}×{} window)", a.url, a.viewport_width, a.viewport_height));
    lines.push(format!("   - element: {}", element_line(a)));
    lines.push(format!("   - box: x {}, y {}, {}×{} px", a.rect.x, a.rect.y, a.rect.width, a.rect.height));
    if let Some(s) = source_line(a) {
        lines.push(format!("   - source: {s}"));
    }
    if let Some(shot) = &n.shot {
        lines.push(format!("   - picture of it: {shot}"));
    }
    lines.join("\n")
}

/// One message for the agent about every note, each with what it needs to find the element in the code.
pub fn compose(notes: &[&AppNote]) -> String {
    let head = match notes.len() {
        1 => "1 note on the running app, pinned to the element it is about.".to_string(),
        n => format!("{n} notes on the running app, each pinned to the element it is about."),
    };
    let body = notes.iter().map(|n| block(n)).collect::<Vec<_>>().join("\n\n");
    format!("{head}\n\n{body}\n\nDo what each note asks. When one is done, mark it with `threadline browser notes resolve <number>`.")
}

/// What `threadline browser notes` prints.
pub fn listing(notes: &[&AppNote], all: bool) -> String {
    if notes.is_empty() {
        return if all { "No notes on this feature's app yet.".into() } else { "No notes waiting. The person pins them in the Preview or Browser pane with Annotate.".into() };
    }
    let body = notes
        .iter()
        .map(|n| {
            let state = if n.resolved_ms.is_some() {
                " (resolved)"
            } else if n.sent_ms.is_some() {
                " (sent)"
            } else {
                ""
            };
            block(n).replacen(&format!("{}. ", n.id), &format!("{}.{state} ", n.id), 1)
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    format!("{body}\n\nMark one done with: threadline browser notes resolve <number>")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(selector: &str, text: &str) -> NoteAnchor {
        NoteAnchor { selector: selector.into(), tag: "button".into(), text: text.into(), rect: NoteBox { x: 10, y: 20, width: 120, height: 32 }, viewport_width: 1280, viewport_height: 800, url: "http://localhost:5173/cart".into(), ..NoteAnchor::default() }
    }

    #[test]
    fn notes_are_numbered_and_only_open_ones_are_unsent() {
        let mut notes = AppNotes::default();
        assert_eq!(notes.add("  Make this primary  ", anchor("main > button.pay", " Pay \n now "), NoteSurface::Browser, None, 1), Some(1));
        assert_eq!(notes.add("Too close to the edge", anchor("#total", "Total"), NoteSurface::Preview, None, 2), Some(2));
        assert_eq!(notes.add("   ", anchor("#x", ""), NoteSurface::Preview, None, 3), None, "an empty note isn't kept");
        assert_eq!(notes.add("no element", anchor(" ", ""), NoteSurface::Preview, None, 3), None);
        assert_eq!(notes.notes[0].text, "Make this primary");
        assert_eq!(notes.notes[0].anchor.text, "Pay now");
        assert!(notes.set_resolved(1, true, 5));
        assert_eq!(notes.unsent().iter().map(|n| n.id).collect::<Vec<_>>(), [2]);
        notes.mark_sent(&[2], 6);
        assert!(notes.unsent().is_empty());
        assert!(notes.set_resolved(1, false, 7));
        assert_eq!(notes.unsent().len(), 1, "a reopened note waits again");
        assert!(notes.remove(1).is_some());
        assert_eq!(notes.add("Third", anchor("#y", ""), NoteSurface::Preview, None, 8), Some(3), "numbers aren't reused");
        assert!(!notes.set_resolved(9, true, 9));
    }

    #[test]
    fn sent_notes_can_be_sent_again_by_number() {
        let mut notes = AppNotes::default();
        notes.add("a", anchor("#a", ""), NoteSurface::Preview, None, 1);
        notes.add("b", anchor("#b", ""), NoteSurface::Preview, None, 1);
        notes.mark_sent(&[1], 2);
        assert_eq!(notes.to_send(None).iter().map(|n| n.id).collect::<Vec<_>>(), [2]);
        assert_eq!(notes.to_send(Some(&[1, 2])).len(), 2);
        notes.set_resolved(2, true, 3);
        assert_eq!(notes.to_send(Some(&[1, 2])).iter().map(|n| n.id).collect::<Vec<_>>(), [1]);
        notes.set_resolved(1, true, 4);
        notes.set_resolved(1, false, 5);
        assert_eq!(notes.unsent().iter().map(|n| n.id).collect::<Vec<_>>(), [1], "reopening a sent note makes it wait again");
    }

    #[test]
    fn old_closed_notes_make_room() {
        let mut notes = AppNotes::default();
        for i in 0..NOTES_KEPT {
            notes.add(&format!("n{i}"), anchor("#a", ""), NoteSurface::Preview, None, i as i64);
        }
        notes.set_resolved(5, true, 1);
        notes.add("one more", anchor("#a", ""), NoteSurface::Preview, None, 999);
        assert_eq!(notes.notes.len(), NOTES_KEPT);
        assert!(!notes.notes.iter().any(|n| n.id == 5));
        assert!(notes.notes.iter().any(|n| n.id == 1));
    }

    #[test]
    fn pages_match_across_hosts() {
        assert_eq!(page_key("http://localhost:5173/cart?x=1#top"), "/cart");
        assert_eq!(page_key("http://127.0.0.1:49152/cart/"), "/cart");
        assert_eq!(page_key("http://localhost:5173"), "/");
        assert_eq!(page_key("http://localhost:5173/"), "/");
        assert_ne!(page_key("http://localhost:5173/cart/2"), page_key("http://localhost:5173/cart"));
    }

    #[test]
    fn finds_the_source_file_from_what_the_page_says() {
        let files: Vec<String> = ["src/Cart.tsx", "src/components/Button.tsx", "apps/web/src/App.tsx", "apps/admin/src/App.tsx", "README.md", "src/pages/index.vue"].iter().map(|s| s.to_string()).collect();
        let dir = "/Users/ada/work/shop";
        let r = |raw: &str| resolve_source(raw, &files, dir);
        assert_eq!(r("src/Cart.tsx:42:7").as_deref(), Some("src/Cart.tsx:42"));
        assert_eq!(r("/Users/ada/work/shop/src/Cart.tsx:42").as_deref(), Some("src/Cart.tsx:42"));
        assert_eq!(r("http://localhost:5173/src/Cart.tsx?t=1712:18:3").as_deref(), Some("src/Cart.tsx:18"));
        assert_eq!(r("http://localhost:5173/@fs/Users/ada/work/shop/src/components/Button.tsx").as_deref(), Some("src/components/Button.tsx"));
        assert_eq!(r("webpack://shop/./src/Cart.tsx").as_deref(), Some("src/Cart.tsx"));
        assert_eq!(r("webpack-internal:///./src/components/Button.tsx:9").as_deref(), Some("src/components/Button.tsx:9"));
        assert_eq!(r("./components/Button.tsx").as_deref(), Some("src/components/Button.tsx"), "a path under the app's own root");
        assert_eq!(r("/pages/index.vue:3").as_deref(), Some("src/pages/index.vue:3"));
        assert_eq!(r("src/App.tsx"), None, "two apps have one: no guess");
        assert_eq!(r("apps/web/src/App.tsx:1").as_deref(), Some("apps/web/src/App.tsx:1"));
        assert_eq!(r("http://localhost:5173/node_modules/.vite/deps/react.js?v=1:10:2"), None);
        assert_eq!(r("http://localhost:5173/@vite/client"), None);
        assert_eq!(r("src/Missing.tsx:1"), None);
        assert_eq!(r("README.md"), None);
        assert_eq!(r("/Users/ada/work/shop/../other/src/Cart.tsx"), None, "outside the folder");
        assert_eq!(r(""), None);
    }

    #[test]
    fn one_message_carries_every_note() {
        let mut notes = AppNotes::default();
        let mut a = anchor("main > button.pay", "Pay now");
        a.source = Some("src/Cart.tsx:42".into());
        a.component = Some("CartSummary".into());
        notes.add("Make this\nthe primary button", a, NoteSurface::Browser, Some("/tmp/picks/note-1.png".into()), 1);
        notes.add("Align with the total", anchor("#total", ""), NoteSurface::Preview, None, 2);
        let text = compose(&notes.unsent());
        assert!(text.starts_with("2 notes on the running app"));
        assert!(text.contains("1. Make this the primary button\n   - page: http://localhost:5173/cart (1280×800 window)\n   - element: `main > button.pay` \"Pay now\"\n   - box: x 10, y 20, 120×32 px\n   - source: `src/Cart.tsx:42` (component CartSummary)\n   - picture of it: /tmp/picks/note-1.png"));
        assert!(text.contains("2. Align with the total\n"));
        assert!(text.contains("   - element: `#total`\n"));
        assert!(text.ends_with("`threadline browser notes resolve <number>`."));
        assert!(compose(&notes.unsent()[..1]).starts_with("1 note on the running app"));
        notes.set_resolved(2, true, 3);
        let all: Vec<&AppNote> = notes.notes.iter().collect();
        assert!(listing(&all, true).contains("2. (resolved) Align with the total"));
        assert!(listing(&[], false).starts_with("No notes waiting"));
    }
}
