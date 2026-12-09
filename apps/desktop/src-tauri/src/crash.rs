use serde_json::json;
use std::path::PathBuf;

const MAX_TEXT: usize = 64 * 1024;

fn folder() -> PathBuf {
    crate::bridge::data_dir().join("logs").join("crashes")
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => format!("{}\n…", &text[..at]),
        None => text.to_string(),
    }
}

/// Same file shape as the daemon's `tl_core::crash::CrashRecord`; nothing leaves this Mac from here.
pub fn write(source: &str, kind: &str, message: &str, details: &str) {
    let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let record = json!({
        "source": source,
        "kind": kind,
        "at_ms": at_ms,
        "version": env!("CARGO_PKG_VERSION"),
        "os": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        "message": clip(message),
        "details": clip(details),
    });
    let dir = folder();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(text) = serde_json::to_string_pretty(&record) {
        let _ = std::fs::write(dir.join(format!("{at_ms}-{source}.json")), text);
    }
}

pub fn record_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write("shell", "panic", &info.to_string(), &std::backtrace::Backtrace::force_capture().to_string());
        previous(info);
    }));
}

#[tauri::command]
pub fn record_crash(kind: String, message: String, details: String) -> Result<(), String> {
    if !matches!(kind.as_str(), "error" | "hang") {
        return Err("unknown crash kind".into());
    }
    write("app", &kind, &message, &details);
    Ok(())
}
