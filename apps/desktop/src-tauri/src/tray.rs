//! The menu bar item. The window builds the model (counts, entries, labels); this only draws it and reports clicks.
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};

pub const ACTION: &str = "tray://action";
const ID: &str = "main";
/// The window beats every second; hidden or napping it may slow down a lot, so only long silence counts.
const STALE: Duration = Duration::from_secs(180);
const ICON: &[u8] = include_bytes!("../icons/tray@2x.png");

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    Separator,
    Info { label: String },
    Link { label: String, url: String },
    Action { label: String, id: String },
    Open { label: String },
    Quit { label: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Model {
    pub show: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub tooltip: String,
    #[serde(default)]
    pub entries: Vec<Entry>,
    /// What to offer when the window stops updating, in the app's language.
    #[serde(default)]
    pub idle: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Click {
    Open,
    Quit,
    Link(String),
    Action(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub title: Option<String>,
    pub tooltip: String,
    pub items: Vec<Item>,
}

/// Menu ids carry the whole click, so a menu left open while the model changed still does what its row says.
pub fn items(entries: &[Entry]) -> Vec<Item> {
    let row = |id: String, label: &str, enabled: bool| Item { id, label: label.replace('&', "&&"), enabled, separator: false };
    entries
        .iter()
        .enumerate()
        .map(|(n, e)| match e {
            Entry::Separator => Item { id: format!("separator:{n}"), label: String::new(), enabled: false, separator: true },
            Entry::Info { label } => row(format!("info:{n}"), label, false),
            Entry::Link { label, url } => row(format!("link:{url}"), label, true),
            Entry::Action { label, id } => row(format!("action:{id}"), label, true),
            Entry::Open { label } => row("open".into(), label, true),
            Entry::Quit { label } => row("quit".into(), label, true),
        })
        .collect()
}

pub fn click_of(id: &str) -> Option<Click> {
    match id {
        "open" => Some(Click::Open),
        "quit" => Some(Click::Quit),
        _ => match id.split_once(':')? {
            ("link", url) if url.starts_with("threadline://") => Some(Click::Link(url.to_string())),
            ("action", name) if !name.is_empty() => Some(Click::Action(name.to_string())),
            _ => None,
        },
    }
}

fn fallback() -> Vec<Entry> {
    vec![Entry::Open { label: "Open Threadline".into() }, Entry::Quit { label: "Quit Threadline".into() }]
}

/// What the menu bar shows: nothing until the window asks for it or when it is off, and no counts once the window went silent.
pub fn view(model: Option<&Model>, fresh: bool) -> Option<View> {
    let model = model.filter(|m| m.show)?;
    if fresh {
        return Some(View { title: Some(model.title.clone()).filter(|t| !t.is_empty()), tooltip: model.tooltip.clone(), items: items(&model.entries) });
    }
    let idle = if model.idle.is_empty() { fallback() } else { model.idle.clone() };
    Some(View { title: None, tooltip: "Threadline".into(), items: items(&idle) })
}

fn icon() -> Option<tauri::image::Image<'static>> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(ICON)).read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut rgba).ok()?;
    (info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight).then(|| tauri::image::Image::new_owned(rgba, info.width, info.height))
}

#[derive(Default)]
pub struct Tray {
    model: Mutex<Option<Model>>,
    seen: Mutex<Option<Instant>>,
    drawn: Mutex<Option<View>>,
}

impl Tray {
    /// The window is alive, so its last model still stands.
    pub fn alive(&self) {
        if let Ok(mut seen) = self.seen.lock() {
            *seen = Some(Instant::now());
        }
    }

    fn wanted(&self) -> Option<View> {
        let fresh = self.seen.lock().ok().and_then(|s| *s).is_some_and(|at| at.elapsed() < STALE);
        view(self.model.lock().ok()?.as_ref(), fresh)
    }
}

/// `THREADLINE_NO_TRAY=1` keeps a test copy of the app out of the menu bar.
fn off() -> bool {
    cfg!(test) || std::env::var_os("THREADLINE_NO_TRAY").is_some_and(|v| !v.is_empty() && v != "0")
}

fn click(app: &AppHandle, id: &str) {
    match click_of(id) {
        Some(Click::Open) => crate::come_forward(app),
        Some(Click::Quit) => app.exit(0),
        Some(Click::Link(url)) => crate::open_links(app, vec![url]),
        Some(Click::Action(name)) => {
            let _ = app.emit(ACTION, name);
        }
        None => {}
    }
}

fn draw(app: &AppHandle, view: &View) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    for item in &view.items {
        if item.separator {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        } else {
            menu.append(&MenuItem::with_id(app, item.id.as_str(), &item.label, item.enabled, None::<&str>)?)?;
        }
    }
    let tray = match app.tray_by_id(ID) {
        Some(tray) => {
            tray.set_menu(Some(menu))?;
            tray
        }
        None => {
            let mut builder = TrayIconBuilder::with_id(ID).menu(&menu).show_menu_on_left_click(true).on_menu_event(|app, event| click(app, event.id().as_ref()));
            if let Some(icon) = icon() {
                builder = builder.icon_templated(icon);
            }
            builder.build(app)?
        }
    };
    tray.set_title(Some(view.title.as_deref().unwrap_or_default()))?;
    tray.set_tooltip(Some(&view.tooltip))
}

/// Runs on the main thread only, so two redraws never wait on each other.
fn sync(app: &AppHandle) {
    let Some(tray) = app.try_state::<Arc<Tray>>() else { return };
    let want = if off() { None } else { tray.wanted() };
    let Ok(mut drawn) = tray.drawn.lock() else { return };
    if *drawn == want {
        return;
    }
    match &want {
        Some(view) => {
            if let Err(e) = draw(app, view) {
                eprintln!("threadline: menu bar item: {e}");
                return;
            }
        }
        None => drop(app.remove_tray_by_id(ID)),
    }
    *drawn = want;
}

fn sync_soon(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || sync(&handle));
}

#[tauri::command]
pub fn tray_set(app: AppHandle, model: Model, tray: tauri::State<'_, Arc<Tray>>) {
    if let Ok(mut m) = tray.model.lock() {
        *m = Some(model);
    }
    tray.alive();
    sync_soon(&app);
}

/// Drops the counts once the window has been silent for a while; it never shows or focuses anything.
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(15));
        sync_soon(&app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Model {
        serde_json::from_value(serde_json::json!({
            "show": true,
            "title": "3",
            "tooltip": "Threadline · 3 waiting on you",
            "counts": { "waiting": 2, "running": 1, "failed": 1 },
            "held": null,
            "entries": [
                { "kind": "info", "label": "2 waiting on you · 1 running · 1 failed" },
                { "kind": "separator" },
                { "kind": "link", "label": "acme-shop · FEAT-2 · Search & filters — Ready to ship", "url": "threadline://open?repo=%2Fr%2Facme%20shop&feature=FEAT-2" },
                { "kind": "link", "label": "3 more in the Brief…", "url": "threadline://brief" },
                { "kind": "separator" },
                { "kind": "link", "label": "New feature…", "url": "threadline://new" },
                { "kind": "open", "label": "Open Threadline" },
                { "kind": "action", "label": "Pause notifications for 1 hour", "id": "pause" },
                { "kind": "quit", "label": "Quit Threadline" }
            ],
            "idle": [{ "kind": "info", "label": "Not updating. Open Threadline to refresh." }, { "kind": "open", "label": "Threadline 열기" }, { "kind": "quit", "label": "Threadline 종료" }]
        }))
        .expect("the window's model")
    }

    #[test]
    fn the_model_becomes_menu_rows_and_every_click_finds_its_way_back() {
        let v = view(Some(&sample()), true).expect("shown");
        assert_eq!(v.title.as_deref(), Some("3"));
        assert_eq!(v.tooltip, "Threadline · 3 waiting on you");
        let rows: Vec<(&str, bool, bool)> = v.items.iter().map(|i| (i.label.as_str(), i.enabled, i.separator)).collect();
        assert_eq!(rows[0], ("2 waiting on you · 1 running · 1 failed", false, false));
        assert_eq!(rows[1], ("", false, true));
        assert_eq!(rows[2], ("acme-shop · FEAT-2 · Search && filters — Ready to ship", true, false));
        let clicks: Vec<Option<Click>> = v.items.iter().map(|i| click_of(&i.id)).collect();
        assert_eq!(
            clicks,
            vec![
                None,
                None,
                Some(Click::Link("threadline://open?repo=%2Fr%2Facme%20shop&feature=FEAT-2".into())),
                Some(Click::Link("threadline://brief".into())),
                None,
                Some(Click::Link("threadline://new".into())),
                Some(Click::Open),
                Some(Click::Action("pause".into())),
                Some(Click::Quit),
            ]
        );
        let ids: std::collections::HashSet<&str> = v.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids.len(), v.items.len());
    }

    #[test]
    fn only_threadline_links_and_named_actions_are_clicks() {
        assert_eq!(click_of("link:https://example.com"), None);
        assert_eq!(click_of("link:file:///etc/passwd"), None);
        assert_eq!(click_of("action:"), None);
        assert_eq!(click_of("info:0"), None);
        assert_eq!(click_of("nonsense"), None);
    }

    #[test]
    fn a_silent_window_leaves_no_counts_only_open_and_quit() {
        let v = view(Some(&sample()), false).expect("still there");
        assert_eq!(v.title, None);
        assert_eq!(v.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), vec!["Not updating. Open Threadline to refresh.", "Threadline 열기", "Threadline 종료"]);
        assert_eq!(v.items.iter().filter_map(|i| click_of(&i.id)).collect::<Vec<_>>(), vec![Click::Open, Click::Quit]);
        let bare = Model { show: true, title: "9".into(), ..Default::default() };
        let v = view(Some(&bare), false).expect("still there");
        assert_eq!(v.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), vec!["Open Threadline", "Quit Threadline"]);
    }

    #[test]
    fn nothing_is_drawn_before_the_window_asks_when_off_or_under_test() {
        assert_eq!(view(None, true), None);
        assert_eq!(view(Some(&Model { show: false, title: "3".into(), ..Default::default() }), true), None);
        let zero = Model { show: true, ..Default::default() };
        assert_eq!(view(Some(&zero), true).expect("shown").title, None);
        assert!(off());
        let tray = Tray::default();
        *tray.model.lock().expect("model") = Some(sample());
        assert_eq!(tray.wanted().expect("shown").title, None);
        tray.alive();
        assert_eq!(tray.wanted().expect("shown").title.as_deref(), Some("3"));
    }

    #[test]
    fn the_icon_is_a_black_template_at_twice_the_menu_bar_size() {
        let image = icon().expect("an 8-bit RGBA png");
        assert_eq!((image.width(), image.height()), (36, 36));
        let pixels: Vec<&[u8]> = image.rgba().chunks(4).collect();
        assert!(pixels.iter().all(|p| p[3] == 0 || (p[0] == 0 && p[1] == 0 && p[2] == 0)));
        assert!(pixels.iter().any(|p| p[3] == 255) && pixels.iter().any(|p| p[3] == 0));
    }
}
