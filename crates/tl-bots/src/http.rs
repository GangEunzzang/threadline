use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use tl_core::ports::{PortError, PortResult};

static NEXT: AtomicU64 = AtomicU64::new(0);

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Sends one request with curl. Headers go through a config on stdin, so tokens never show in the process list.
pub fn request(url: &str, headers: &[(&str, &str)], body: Option<&serde_json::Value>) -> PortResult<serde_json::Value> {
    let mut config = format!("url = {}\n", quoted(url));
    for (k, v) in headers {
        config.push_str(&format!("header = {}\n", quoted(&format!("{k}: {v}"))));
    }
    let mut args: Vec<String> = ["-sS", "--max-time", "30", "-K", "-"].iter().map(|s| s.to_string()).collect();
    let file = body.map(|b| {
        let path = std::env::temp_dir().join(format!("threadline-bot-{}-{}.json", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        (path, b.to_string())
    });
    if let Some((path, text)) = &file {
        std::fs::write(path, text).map_err(|e| PortError(e.to_string()))?;
        args.push("--data-binary".into());
        args.push(format!("@{}", path.display()));
    }
    let child = Command::new("curl").args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let result = child.map_err(|e| PortError(format!("curl: {e}"))).and_then(|mut child| {
        if let Some(mut s) = child.stdin.take() {
            let _ = s.write_all(config.as_bytes());
        }
        child.wait_with_output().map_err(|e| PortError(e.to_string()))
    });
    if let Some((path, _)) = &file {
        let _ = std::fs::remove_file(path);
    }
    let out = result?;
    if !out.status.success() {
        return Err(PortError(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    serde_json::from_slice(&out.stdout).map_err(|_| PortError(format!("Unexpected answer: {}", String::from_utf8_lossy(&out.stdout).chars().take(200).collect::<String>())))
}
