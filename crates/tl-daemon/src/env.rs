use std::process::Command;

const READY: &str = "THREADLINE_PATH_READY";

pub fn login_shell_path() -> Option<String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let out = Command::new(shell).args(["-lc", "printf %s \"$PATH\""]).output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!path.is_empty()).then_some(path)
}

/// Folders agent CLIs install into that a login shell's PATH often leaves out (they're added in .zshrc).
fn agent_dirs() -> Vec<String> {
    let Some(home) = std::env::var_os("HOME").map(|h| h.to_string_lossy().into_owned()) else { return Vec::new() };
    [".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", ".volta/bin", ".cargo/bin", "Library/pnpm"]
        .iter()
        .map(|d| format!("{home}/{d}"))
        .chain(["/opt/homebrew/bin".to_string(), "/usr/local/bin".to_string()])
        .filter(|d| std::path::Path::new(d).is_dir())
        .collect()
}

fn with_agent_dirs(path: String) -> String {
    let mut parts: Vec<String> = path.split(':').filter(|p| !p.is_empty()).map(String::from).collect();
    for dir in agent_dirs() {
        if !parts.contains(&dir) {
            parts.push(dir);
        }
    }
    parts.join(":")
}

#[cfg(unix)]
pub fn reexec_with_login_path() {
    use std::os::unix::process::CommandExt;
    if std::env::var_os(READY).is_some() {
        return;
    }
    let login = login_shell_path().unwrap_or_default();
    let merged = with_agent_dirs(match std::env::var("PATH") {
        Ok(current) if !current.is_empty() => format!("{login}:{current}"),
        _ => login,
    });
    let Ok(exe) = std::env::current_exe() else { return };
    let err = Command::new(exe).args(std::env::args().skip(1)).env("PATH", merged).env(READY, "1").exec();
    eprintln!("threadline-daemon: could not restart with the login PATH: {err}");
}

#[cfg(not(unix))]
pub fn reexec_with_login_path() {}

#[cfg(test)]
mod tests {
    #[test]
    fn adds_agent_folders_once() {
        let home = std::env::var("HOME").unwrap_or_default();
        let local = format!("{home}/.local/bin");
        let merged = super::with_agent_dirs(format!("/usr/bin:{local}"));
        assert!(merged.starts_with("/usr/bin"));
        assert!(merged.matches(&local).count() <= 1);
    }
}
