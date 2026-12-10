use std::path::Path;
use std::process::Command;
use tl_core::ports::{PortError, PortResult};
use tl_core::{t, OpenApp};

/// Apps that can open a folder on an SSH host: editors through their Remote-SSH, Terminal through `ssh -t`.
pub const REMOTE_APPS: [OpenApp; 3] = [OpenApp::VsCode, OpenApp::Cursor, OpenApp::Terminal];

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The `ssh` line Terminal runs to land in the folder on the host.
pub fn ssh_line(host: &str, path: &str, config: Option<&Path>) -> String {
    let config = config.map(|c| format!("-F {} ", quote(&c.to_string_lossy()))).unwrap_or_default();
    let inner = format!("cd {} && exec \"$SHELL\" -l", quote(path));
    format!("ssh {config}-t {} {}", quote(host), quote(&inner))
}

/// The editor's own command-line tool inside its app bundle, which takes `--remote ssh-remote+<host>`.
fn editor_cli(app: OpenApp) -> Option<std::path::PathBuf> {
    let (bundle, tool) = match app {
        OpenApp::VsCode => ("Visual Studio Code.app", "code"),
        OpenApp::Cursor => ("Cursor.app", "cursor"),
        _ => return None,
    };
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    [Some(std::path::PathBuf::from("/Applications")), home.map(|h| h.join("Applications"))]
        .into_iter()
        .flatten()
        .map(|d| d.join(bundle).join("Contents/Resources/app/bin").join(tool))
        .find(|p| p.is_file())
}

/// Opens `path` on `host` in an app on this Mac.
pub fn open_remote(app: OpenApp, host: &str, path: &str, config: Option<&Path>) -> PortResult<()> {
    let status = match app {
        OpenApp::VsCode | OpenApp::Cursor => match editor_cli(app) {
            Some(cli) => Command::new(cli).arg("--remote").arg(format!("ssh-remote+{host}")).arg(path).status(),
            None => {
                let scheme = if app == OpenApp::VsCode { "vscode" } else { "cursor" };
                Command::new("open").arg(format!("{scheme}://vscode-remote/ssh-remote+{host}{path}")).status()
            }
        },
        OpenApp::Terminal => {
            let script = std::env::temp_dir().join(format!("threadline-ssh-{}-{}.command", std::process::id(), host.replace(|c: char| !c.is_ascii_alphanumeric(), "-")));
            std::fs::write(&script, format!("#!/bin/sh\n{}\n", ssh_line(host, path, config))).map_err(|e| PortError(e.to_string()))?;
            let _ = Command::new("chmod").arg("+x").arg(&script).status();
            Command::new("open").args(["-a", "Terminal"]).arg(&script).status()
        }
        _ => return Err(PortError(t!("Only VS Code, Cursor and Terminal can open a folder on an SSH host.", "SSH 호스트의 폴더는 VS Code, Cursor, 터미널에서만 열 수 있어요."))),
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err(PortError(t!("{} didn't open.", "{}이(가) 열리지 않았어요.", app.app_name()))),
        Err(e) => Err(PortError(t!("{} isn't installed. ({e})", "{}이(가) 설치돼 있지 않아요. ({e})", app.app_name()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_lands_in_the_folder_on_the_host() {
        assert_eq!(ssh_line("build-box", "/home/k/api", None), "ssh -t 'build-box' 'cd '\\''/home/k/api'\\'' && exec \"$SHELL\" -l'");
        assert!(ssh_line("b", "/x", Some(Path::new("/tmp/c f"))).starts_with("ssh -F '/tmp/c f' -t"));
        assert!(open_remote(OpenApp::Finder, "b", "/x", None).is_err());
    }
}
