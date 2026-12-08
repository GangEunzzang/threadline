mod env;
mod handler;
mod repos;
mod sample;
mod server;

use std::path::PathBuf;

fn data_dir() -> PathBuf {
    std::env::var_os("THREADLINE_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|d| d.join("dev.threadline")))
        .unwrap_or_else(|| PathBuf::from(".threadline-data"))
}

fn main() {
    env::reexec_with_login_path();
    let dir = data_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("threadline-daemon: cannot create {}: {e}", dir.display());
        std::process::exit(1);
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
