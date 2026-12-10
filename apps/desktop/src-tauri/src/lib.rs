mod bridge;
mod crash;
mod update;
mod voice;
mod watchdog;

use bridge::Bridge;
use serde_json::Value;
use std::sync::Arc;
use tauri::{Manager, State};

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
            app.manage(Arc::new(voice::Voice::default()));
            tauri::async_runtime::spawn(async move { bridge.run().await });
            let hangs = Arc::new(crash::Hangs::default());
            app.manage(hangs.clone());
            hangs.clone().watch();
            crash::crash_test(app.handle(), hangs);
            update::come_forward_after_update(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![rpc, daemon_connected, open_devtools, update::update_state, update::update_prefs, update::update_check, update::update_download, update::update_restart, crash::record_crash, crash::heartbeat, voice::voice_status, voice::voice_start, voice::voice_stop, voice::voice_cancel])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| eprintln!("threadline: {e}"));
}
