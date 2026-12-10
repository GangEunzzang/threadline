use std::path::{Path, PathBuf};
use tl_api::CliStatus;
use tl_app::orchestration::CliSetup;
use tl_core::t;

const NAME: &str = "threadline";

/// The `threadline` command built next to this daemon.
pub fn bundled() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join(NAME);
    candidate.is_file().then_some(candidate)
}

/// What agent runs get: the command on their PATH, the socket it talks to, and the guide it points at.
pub fn setup(data_dir: &Path, socket: &Path) -> CliSetup {
    let mut env = vec![
        ("THREADLINE_SOCKET".to_string(), socket.to_string_lossy().into_owned()),
        ("THREADLINE_DATA_DIR".to_string(), data_dir.to_string_lossy().into_owned()),
    ];
    let Some(bin) = bundled() else { return CliSetup { env, guide: None } };
    if let Some(dir) = bin.parent() {
        let path = std::env::var("PATH").unwrap_or_default();
        env.push(("PATH".to_string(), format!("{}:{path}", dir.to_string_lossy())));
    }
    let guide = data_dir.join("cli").join("threadline-guide.md");
    let written = guide.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&guide, tl_core::orchestration::AGENT_GUIDE).is_ok();
    CliSetup { env, guide: written.then(|| guide.to_string_lossy().into_owned()) }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Where a link may go, in the order Install tries them.
fn link_dirs() -> Vec<PathBuf> {
    if let Some(dir) = std::env::var_os("THREADLINE_CLI_LINK_DIR") {
        return vec![PathBuf::from(dir)];
    }
    let mut dirs = vec![PathBuf::from("/usr/local/bin")];
    dirs.extend(home().map(|h| h.join(".local").join("bin")));
    dirs
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".threadline-probe-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

fn ours(link: &Path, bin: Option<&Path>) -> bool {
    let is_link = std::fs::symlink_metadata(link).is_ok_and(|m| m.file_type().is_symlink());
    let target = std::fs::canonicalize(link).ok();
    is_link && match bin {
        Some(bin) => target == std::fs::canonicalize(bin).ok(),
        None => target.is_none_or(|t| t.file_name().is_some_and(|n| n == NAME)),
    }
}

fn installed(bin: Option<&Path>) -> Option<PathBuf> {
    link_dirs().into_iter().map(|d| d.join(NAME)).find(|l| ours(l, bin))
}

pub fn status() -> CliStatus {
    let bin = bundled();
    let installed = installed(bin.as_deref());
    let target = installed.clone().unwrap_or_else(|| {
        let dirs = link_dirs();
        let dir = dirs.iter().find(|d| writable(d)).or(dirs.last()).cloned().unwrap_or_default();
        dir.join(NAME)
    });
    let login = crate::env::login_shell_path().unwrap_or_default();
    let on_path = target.parent().is_some_and(|dir| login.split(':').any(|p| Path::new(p) == dir));
    CliStatus {
        bundled: bin.map(|b| b.to_string_lossy().into_owned()),
        installed: installed.map(|i| i.to_string_lossy().into_owned()),
        target: target.to_string_lossy().into_owned(),
        on_path,
    }
}

pub fn install() -> Result<CliStatus, String> {
    let bin = bundled().ok_or_else(|| t!("This copy of Threadline has no command-line tool.", "이 Threadline에는 명령줄 도구가 없어요."))?;
    if installed(Some(&bin)).is_some() {
        return Ok(status());
    }
    let mut last = String::new();
    for dir in link_dirs() {
        let link = dir.join(NAME);
        if std::fs::symlink_metadata(&link).is_ok() {
            if !ours(&link, None) {
                last = t!("{path} already exists and isn’t Threadline’s.", "{path}에 Threadline 것이 아닌 파일이 이미 있어요.", path = link.display());
                continue;
            }
            let _ = std::fs::remove_file(&link);
        }
        if std::fs::create_dir_all(&dir).is_err() || !writable(&dir) {
            continue;
        }
        match std::os::unix::fs::symlink(&bin, &link) {
            Ok(()) => return Ok(status()),
            Err(e) => last = e.to_string(),
        }
    }
    Err(if last.is_empty() { t!("Couldn’t write to /usr/local/bin or ~/.local/bin.", "/usr/local/bin과 ~/.local/bin에 쓸 수 없어요.") } else { last })
}

pub fn uninstall() -> Result<CliStatus, String> {
    while let Some(link) = installed(bundled().as_deref()).or_else(|| installed(None)) {
        std::fs::remove_file(&link).map_err(|e| e.to_string())?;
    }
    Ok(status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_links_to_threadline_count_as_installed() {
        let dir = std::env::temp_dir().join(format!("tl-cli-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let bin = dir.join("app").join(NAME);
        std::fs::create_dir_all(bin.parent().expect("parent")).expect("app dir");
        std::fs::write(&bin, b"#!/bin/sh\n").expect("bin");
        let link = dir.join("link");
        std::os::unix::fs::symlink(&bin, &link).expect("link");
        assert!(ours(&link, Some(&bin)));
        let other = dir.join("other");
        std::fs::write(&other, b"").expect("other");
        let stray = dir.join("stray");
        std::os::unix::fs::symlink(&other, &stray).expect("stray");
        assert!(!ours(&stray, Some(&bin)));
        assert!(!ours(&stray, None));
        assert!(!ours(&other, None));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
