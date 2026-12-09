use crate::usage::get;
use serde_json::Value;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tl_core::agent_cli::InstallSource;
use tl_core::t;

/// The newest release from npm, GitHub releases, or Homebrew, in that order.
pub fn latest(src: &InstallSource) -> Result<Option<String>, String> {
    if let Some(pkg) = &src.npm {
        let r = get(&format!("https://registry.npmjs.org/{}/latest", pkg.replace('/', "%2F")), &[("Accept", "application/json")])?;
        return Ok(npm_version(r.status, &r.body));
    }
    if let Some(repo) = &src.github {
        let r = get(&format!("https://api.github.com/repos/{repo}/releases/latest"), &[("Accept", "application/vnd.github+json"), ("User-Agent", "threadline")])?;
        return Ok(github_version(r.status, &r.body, src.tag_prefix.as_deref().unwrap_or("")));
    }
    if let Some(formula) = &src.brew {
        let out = Command::new("brew").args(["info", "--json=v2", formula]).stderr(Stdio::null()).output().map_err(|e| format!("brew: {e}"))?;
        let body: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        return Ok(brew_version(&body));
    }
    Ok(None)
}

fn npm_version(status: u16, body: &Value) -> Option<String> {
    (status == 200).then(|| body.get("version").and_then(Value::as_str).map(str::to_string)).flatten()
}

fn github_version(status: u16, body: &Value, prefix: &str) -> Option<String> {
    if status != 200 {
        return None;
    }
    let tag = body.get("tag_name").and_then(Value::as_str)?;
    Some(tag.strip_prefix(prefix).unwrap_or(tag).trim_start_matches('v').to_string())
}

fn brew_version(body: &Value) -> Option<String> {
    body.pointer("/formulae/0/versions/stable").or_else(|| body.pointer("/casks/0/version")).and_then(Value::as_str).map(str::to_string)
}

/// How to update the CLI, judged from where the found binary really lives.
pub fn update_command(found: &Path, command: &str, src: &InstallSource) -> Option<String> {
    let real = std::fs::canonicalize(found).unwrap_or_else(|_| found.to_path_buf());
    let real = real.to_string_lossy();
    if (real.contains("/Cellar/") || real.contains("/Caskroom/"))
        && let Some(formula) = &src.brew
    {
        return Some(format!("brew upgrade {formula}"));
    }
    if real.contains("/node_modules/")
        && let Some(pkg) = &src.npm
    {
        return Some(format!("npm install -g {pkg}@latest"));
    }
    if !src.self_update.is_empty() {
        return Some(std::iter::once(command.to_string()).chain(src.self_update.iter().cloned()).collect::<Vec<_>>().join(" "));
    }
    if let Some(pkg) = &src.npm {
        return Some(format!("npm install -g {pkg}@latest"));
    }
    src.script.clone()
}

/// A command that installs the CLI on a Mac without it.
pub fn install_command(src: &InstallSource) -> Option<String> {
    src.brew
        .as_ref()
        .map(|f| format!("brew install {f}"))
        .or_else(|| src.npm.as_ref().map(|p| format!("npm install -g {p}")))
        .or_else(|| src.script.clone())
}

pub struct UpdateRun {
    pub ok: bool,
    pub output: String,
}

const UPDATE_LIMIT: Duration = Duration::from_secs(600);

/// Runs an update command through the login shell, so npm, brew and the CLI itself are on PATH.
pub fn run_update(command: &str) -> UpdateRun {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let child = Command::new(shell)
        .args(["-lc", command])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("CI", "1")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return UpdateRun { ok: false, output: e.to_string() },
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() > UPDATE_LIMIT => {
                let _ = child.kill();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => break None,
        }
    };
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut text);
    }
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut text);
    }
    let tail: Vec<&str> = text.lines().rev().take(30).collect();
    let output = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
    match status {
        Some(s) => UpdateRun { ok: s.success(), output },
        None => UpdateRun { ok: false, output: t!("Stopped after 10 minutes.", "10분이 지나 멈췄어요.") },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn newest_versions_come_from_each_registry() {
        assert_eq!(npm_version(200, &json!({"name":"@google/gemini-cli","version":"0.73.0"})).as_deref(), Some("0.73.0"));
        assert_eq!(npm_version(404, &json!({"error":"Not found"})), None);
        assert_eq!(github_version(200, &json!({"tag_name":"rust-v0.98.0"}), "rust-v").as_deref(), Some("0.98.0"));
        assert_eq!(github_version(200, &json!({"tag_name":"v1.62.0"}), "").as_deref(), Some("1.62.0"));
        assert_eq!(brew_version(&json!({"formulae":[{"versions":{"stable":"0.105.0"}}],"casks":[]})).as_deref(), Some("0.105.0"));
        assert_eq!(brew_version(&json!({"formulae":[],"casks":[{"version":"1.0.124"}]})).as_deref(), Some("1.0.124"));
    }

    #[test]
    fn the_update_follows_how_it_was_installed() {
        let src = InstallSource { npm: Some("@qwen-code/qwen-code".into()), brew: Some("qwen-code".into()), self_update: vec!["update".into()], ..InstallSource::default() };
        assert_eq!(update_command(Path::new("/opt/homebrew/Cellar/qwen-code/0.29.7/bin/qwen"), "qwen", &src).as_deref(), Some("brew upgrade qwen-code"));
        assert_eq!(update_command(Path::new("/usr/local/lib/node_modules/@qwen-code/qwen-code/cli.js"), "qwen", &src).as_deref(), Some("npm install -g @qwen-code/qwen-code@latest"));
        assert_eq!(update_command(Path::new("/Users/me/.local/bin/qwen"), "qwen", &src).as_deref(), Some("qwen update"));
        let script_only = InstallSource { script: Some("curl -fsSL https://x | bash".into()), ..InstallSource::default() };
        assert_eq!(update_command(Path::new("/Users/me/.local/bin/x"), "x", &script_only).as_deref(), Some("curl -fsSL https://x | bash"));
        assert_eq!(install_command(&src).as_deref(), Some("brew install qwen-code"));
    }
}
