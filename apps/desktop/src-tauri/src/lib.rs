mod bridge;
mod update;

use bridge::Bridge;
use serde_json::Value;
use std::sync::Arc;
use tauri::{Manager, State};

#[tauri::command]
async fn rpc(method: String, params: Option<Value>, bridge: State<'_, Arc<Bridge>>) -> Result<Value, String> {
    bridge.call(&method, params).await
}

#[tauri::command]
async fn daemon_connected(bridge: State<'_, Arc<Bridge>>) -> Result<bool, String> {
    Ok(bridge.is_connected().await)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let bridge = Arc::new(Bridge::new(app.handle().clone()));
            app.manage(bridge.clone());
            app.manage(Arc::new(update::Pending::default()));
            tauri::async_runtime::spawn(async move { bridge.run().await });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![rpc, daemon_connected, update::update_state, update::update_prefs, update::update_check, update::update_download, update::update_restart])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| eprintln!("threadline: {e}"));
}
