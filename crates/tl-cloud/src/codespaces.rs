use crate::run::{installed, must, run, words, ENSURE_GIT};
use std::path::Path;
use tl_core::cloud::{shell_quote, CloudProvider, RemoteExec};
use tl_core::ports::{Exec, Machine, MachineState, PortError, PortResult, WorkspaceProvider};
use tl_core::t;

/// A GitHub Codespace of the repository, made with `gh codespace` and the person's GitHub account.
pub struct Codespaces;

/// The smallest machine type: 2 cores, 8 GB. GitHub bills it at $0.18 an hour (plus storage).
const MACHINE: &str = "basicLinux32gb";
const COST_PER_HOUR: f64 = 0.18;
pub const SCOPE_FIX: &str = "gh auth refresh -h github.com -s codespace";

fn gh(args: &[&str]) -> Vec<String> {
    let mut v = words(&["gh"]);
    v.extend(words(args));
    v
}

/// Why the account can't make codespaces, from what `gh` said.
pub fn scope_problem(said: &str) -> bool {
    let s = said.to_ascii_lowercase();
    s.contains("codespace") && (s.contains("scope") || s.contains("403") || s.contains("permission")) || s.contains("http 403")
}

impl WorkspaceProvider for Codespaces {
    fn id(&self) -> &'static str {
        "codespaces"
    }

    fn info(&self, repo: &Path) -> CloudProvider {
        let mut p = CloudProvider {
            id: self.id().into(),
            label: "GitHub Codespaces".into(),
            machine: t!("2 cores · 8 GB · Linux", "코어 2개 · 8 GB · Linux"),
            ready: false,
            reason: None,
            fix: None,
            cost_per_hour: Some(COST_PER_HOUR),
            free: false,
            tested: false,
        };
        if !installed("gh") {
            p.reason = Some(t!("The GitHub CLI isn’t installed.", "GitHub CLI가 설치돼 있지 않아요."));
            p.fix = Some("brew install gh".into());
            return p;
        }
        if must(&gh(&["repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"]), Some(repo)).is_err() {
            p.reason = Some(t!("This repository isn’t on GitHub, or gh isn’t signed in.", "이 저장소가 GitHub에 없거나 gh에 로그인돼 있지 않아요."));
            p.fix = Some("gh auth login".into());
            return p;
        }
        match run(&gh(&["api", "user/codespaces?per_page=1", "--silent"]), Some(repo), &[]) {
            Ok(out) if out.ok => p.ready = true,
            Ok(out) if scope_problem(&out.stderr) => {
                p.reason = Some(t!("Your GitHub sign-in doesn’t allow Codespaces yet.", "GitHub 로그인에 Codespaces 권한이 아직 없어요."));
                p.fix = Some(SCOPE_FIX.into());
            }
            Ok(out) => p.reason = Some(out.stderr.trim().to_string()),
            Err(e) => p.reason = Some(e.to_string()),
        }
        p
    }

    fn create(&self, repo: &Path, _name: &str, feature: &str, idle_min: u32, log: &dyn Fn(&str)) -> PortResult<Machine> {
        let slug = must(&gh(&["repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"]), Some(repo))?;
        log(&t!("Creating a codespace for {slug}", "{slug} 코드스페이스 만드는 중"));
        let idle = format!("{idle_min}m");
        let made = must(&gh(&["codespace", "create", "-R", &slug, "-m", MACHINE, "--idle-timeout", &idle, "--retention-period", "1d", "--default-permissions"]), Some(repo))?;
        let name = made.lines().last().unwrap_or_default().trim().to_string();
        if name.is_empty() {
            return Err(PortError::new(t!("gh didn’t say which codespace it made.", "gh가 만든 코드스페이스 이름을 알려 주지 않았어요.")));
        }
        let machine = Machine { name, dir: String::new() };
        log(&t!("Checking for git", "git 확인 중"));
        self.exec(&machine, ENSURE_GIT, &[])?;
        let home = self.exec(&machine, "printf %s \"$HOME\"", &[])?;
        let home = String::from_utf8_lossy(&home.stdout).trim().to_string();
        Ok(Machine { dir: crate::feature_dir(if home.is_empty() { "/home/codespace" } else { &home }, feature), ..machine })
    }

    fn state(&self, machine: &Machine) -> MachineState {
        match must(&gh(&["codespace", "view", "-c", &machine.name, "--json", "state", "-q", ".state"]), None) {
            Ok(s) if s == "Available" || s == "Starting" => MachineState::Running,
            Ok(_) => MachineState::Stopped,
            Err(_) => MachineState::Gone,
        }
    }

    fn start(&self, machine: &Machine) -> PortResult<()> {
        self.exec(machine, "true", &[]).map(|_| ())
    }

    fn stop(&self, machine: &Machine) -> PortResult<()> {
        must(&gh(&["codespace", "stop", "-c", &machine.name]), None).map(|_| ())
    }

    fn destroy(&self, machine: &Machine) -> PortResult<()> {
        must(&gh(&["codespace", "delete", "-c", &machine.name, "--force"]), None).map(|_| ())
    }

    fn exec(&self, machine: &Machine, script: &str, input: &[u8]) -> PortResult<Exec> {
        run(&gh(&["codespace", "ssh", "-c", &machine.name, "--", &format!("sh -c {}", shell_quote(script))]), None, input)
    }

    fn remote(&self, machine: &Machine) -> RemoteExec {
        RemoteExec { prefix: gh(&["codespace", "ssh", "-c", &machine.name, "--"]), dir: machine.dir.clone(), line: true }
    }

    fn shell(&self, machine: &Machine) -> String {
        format!("gh codespace ssh -c {}", machine.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_codespace_scope_is_recognised() {
        assert!(scope_problem("HTTP 403: Must have admin rights to Repository. This API operation needs the \"codespace\" scope."));
        assert!(!scope_problem("could not resolve host"));
    }
}
