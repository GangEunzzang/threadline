use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use tl_core::ports::{Exec, PortError, PortResult};

/// Runs a program to its end, feeding it `input`; a missing program is an error, a failing one is `ok: false`.
pub fn run(argv: &[String], dir: Option<&Path>, input: &[u8]) -> PortResult<Exec> {
    let (bin, args) = argv.split_first().ok_or_else(|| PortError::new("empty command"))?;
    let mut cmd = Command::new(bin);
    cmd.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().map_err(|e| PortError::new(format!("{bin}: {e}")))?;
    let mut stdin = child.stdin.take();
    let data = input.to_vec();
    let writer = std::thread::spawn(move || {
        if let Some(s) = stdin.as_mut() {
            let _ = s.write_all(&data);
        }
        drop(stdin);
    });
    let mut stderr = child.stderr.take();
    let errs = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(e) = stderr.as_mut() {
            let _ = e.read_to_string(&mut text);
        }
        text
    });
    let mut stdout = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_end(&mut stdout);
    }
    let status = child.wait().map_err(|e| PortError::new(e.to_string()))?;
    let _ = writer.join();
    let stderr = errs.join().unwrap_or_default();
    Ok(Exec { ok: status.success(), stdout, stderr })
}

pub fn words(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

/// Runs and fails with what the program said when it fails.
pub fn must(argv: &[String], dir: Option<&Path>) -> PortResult<String> {
    let out = run(argv, dir, &[])?;
    if !out.ok {
        let said = out.stderr.trim();
        let said = if said.is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { said.to_string() };
        return Err(PortError::new(format!("{}: {said}", argv.iter().take(3).cloned().collect::<Vec<_>>().join(" "))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn installed(bin: &str) -> bool {
    Command::new(bin).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok()
}

/// A script that makes sure git is there, on Alpine, Debian or Ubuntu images.
pub const ENSURE_GIT: &str = "command -v git >/dev/null 2>&1 || { (apk add --no-cache git || (apt-get update -qq && apt-get install -y -qq git) || (sudo apt-get update -qq && sudo apt-get install -y -qq git)) >/dev/null 2>&1; }; git --version";
