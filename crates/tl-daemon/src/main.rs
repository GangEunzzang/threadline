mod computer_cli;
mod bots;
mod capture;
mod ci;
mod agents;
mod api_links;
mod agent_links;
mod agent_hooks;
mod codex_trust;
mod hook_consent;
mod context_hook;
mod term_agents;
mod cli;
mod companion;
mod crashes;
mod env;
mod handler;
mod login;
mod keys;
mod machine;
mod projects;
mod remote;
mod report;
mod plugins;
mod notify;
mod confluence;
mod linear;
mod notion;
mod prices;
mod pings;
mod monitor;
mod repos;
mod sample;
mod server;
mod tools_hub;
mod session_search;

use std::path::PathBuf;

fn data_dir() -> PathBuf {
    std::env::var_os("THREADLINE_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|d| d.join("dev.threadline")))
        .unwrap_or_else(|| PathBuf::from(".threadline-data"))
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("computer") {
        std::process::exit(computer_cli::main(std::env::args().skip(2).collect()));
    }
    env::reexec_with_login_path();
    let dir = data_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("threadline-daemon: cannot create {}: {e}", dir.display());
        std::process::exit(1);
    }
    record_panics(&dir);
    tl_keychain::use_dir(&dir);
    if cfg!(debug_assertions) && std::env::var("THREADLINE_CRASH_TEST").is_ok_and(|v| v.split(',').any(|t| t.trim() == "daemon-panic")) {
        let _ = std::thread::spawn(|| panic!("crash test: daemon panic")).join();
    }
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("threadline-daemon: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = runtime.block_on(server::serve(dir)) {
        eprintln!("threadline-daemon: {e}");
        std::process::exit(1);
    }
}

/// Crashes stay on this Mac: they're appended to `logs/daemon.log` and kept as a report in `logs/crashes/`.
fn record_panics(dir: &std::path::Path) {
    let log = dir.join("logs").join("daemon.log");
    let data = dir.to_path_buf();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        crashes::write(&data, tl_core::crash::CrashSource::Daemon, tl_core::crash::CrashKind::Panic, info.to_string(), trace.clone());
        if let Some(parent) = log.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let line = format!("{secs} panic: {info}\n{trace}\n");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
            use std::io::Write;
            let _ = f.write_all(line.as_bytes());
        }
        previous(info);
    }));
}
