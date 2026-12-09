mod bridge;
mod crash;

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
    crash::record_panics();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let bridge = Arc::new(Bridge::new(app.handle().clone()));
            app.manage(bridge.clone());
            tauri::async_runtime::spawn(async move { bridge.run().await });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![rpc, daemon_connected, crash::record_crash])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| eprintln!("threadline: {e}"));
}
