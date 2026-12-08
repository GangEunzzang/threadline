use std::process::Command;

const READY: &str = "THREADLINE_PATH_READY";

pub fn login_shell_path() -> Option<String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let out = Command::new(shell).args(["-lc", "printf %s \"$PATH\""]).output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!path.is_empty()).then_some(path)
}

#[cfg(unix)]
pub fn reexec_with_login_path() {
    use std::os::unix::process::CommandExt;
    if std::env::var_os(READY).is_some() {
        return;
    }
    let Some(login) = login_shell_path() else { return };
    let merged = match std::env::var("PATH") {
        Ok(current) if !current.is_empty() => format!("{login}:{current}"),
        _ => login,
    };
    let Ok(exe) = std::env::current_exe() else { return };
    let err = Command::new(exe).args(std::env::args().skip(1)).env("PATH", merged).env(READY, "1").exec();
    eprintln!("threadline-daemon: could not restart with the login PATH: {err}");
}

#[cfg(not(unix))]
pub fn reexec_with_login_path() {}
