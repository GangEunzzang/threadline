mod bridge;
mod crash;
mod tray;
mod update;
mod voice;
mod watchdog;

use bridge::Bridge;
use serde_json::Value;
use std::sync::Arc;
use tauri::{Emitter, Manager, State};

#[tauri::command]
async fn rpc(method: String, params: Option<Value>, bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    bridge.call(&method, params).await
}

/// The web inspector of the window, which also reaches the preview inside it.
#[tauri::command]
fn open_devtools(window: tauri::WebviewWindow) {
    window.open_devtools();
}

#[tauri::command]
async fn daemon_connected(bridge: State<'_, Arc<Bridge>>) -> Result<bool, String> {
    Ok(bridge.is_connected().await)
}

/// `threadline://` links that arrived before the window was listening; the window takes them once.
#[derive(Default)]
struct Links(std::sync::Mutex<Vec<String>>);

#[tauri::command]
fn take_links(links: State<'_, Arc<Links>>) -> Vec<String> {
    links.0.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default()
}

fn open_links(app: &tauri::AppHandle, urls: Vec<String>) {
    let urls: Vec<String> = urls.into_iter().filter(|u| u.starts_with("threadline://")).collect();
    if urls.is_empty() {
        return;
    }
    if let Some(links) = app.try_state::<Arc<Links>>()
        && let Ok(mut l) = links.0.lock()
    {
        l.extend(urls.iter().cloned());
    }
    come_forward(app);
    let _ = app.emit("threadline://link", ());
}

fn come_forward(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn run() {
    crash::record_panics();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let bridge = Arc::new(Bridge::new(app.handle().clone()));
            app.manage(bridge.clone());
            app.manage(Arc::new(update::Pending::default()));
            app.manage(Arc::new(Links::default()));
            app.manage(Arc::new(voice::Voice::default()));
            app.manage(Arc::new(tray::Tray::default()));
            tray::watch(app.handle());
            tauri::async_runtime::spawn(async move { bridge.run().await });
            let hangs = Arc::new(crash::Hangs::default());
            app.manage(hangs.clone());
            hangs.clone().watch();
            crash::crash_test(app.handle(), hangs);
            update::come_forward_after_update(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![rpc, daemon_connected, open_devtools, take_links, update::update_state, update::update_prefs, update::update_check, update::update_download, update::update_restart, crash::record_crash, crash::heartbeat, tray::tray_set, voice::voice_status, voice::voice_start, voice::voice_stop, voice::voice_cancel])
        .build(tauri::generate_context!())
        .map(|app| {
            app.run(|_handle, _event| {
                #[cfg(target_os = "macos")]
                if let tauri::RunEvent::Opened { urls } = _event {
                    open_links(_handle, urls.into_iter().map(|u| u.to_string()).collect());
                }
            })
        })
        .unwrap_or_else(|e| eprintln!("threadline: {e}"));
}
