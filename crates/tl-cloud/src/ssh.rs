use crate::run::{last_line, must, probe, run, words, Probe, PROBE_NETWORK};
use std::path::Path;
use tl_core::cloud::{shell_quote, CloudProvider, RemoteExec};
use tl_core::ports::{Exec, Machine, MachineState, PortError, PortResult, WorkspaceProvider};
use tl_core::t;

/// A remote host added under Settings → Remote hosts, reached with the person's own `ssh`. The feature gets a
/// folder in the host's home; the host itself is never started, stopped or billed.
pub struct SshHost {
    alias: String,
}

impl SshHost {
    pub fn new(alias: &str) -> Self {
        Self { alias: alias.to_string() }
    }

    fn ssh(&self) -> Vec<String> {
        let mut v = words(&["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-T"]);
        v.push(self.alias.clone());
        v.push("--".into());
        v
    }

    fn sh(&self, script: &str) -> Vec<String> {
        let mut v = self.ssh();
        v.push(format!("sh -c {}", shell_quote(script)));
        v
    }
}

/// The hosts added to Threadline, from `hosts.json` in its data folder.
pub fn hosts(data_dir: &Path) -> Vec<SshHost> {
    std::fs::read_to_string(data_dir.join("hosts.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .unwrap_or_default()
        .iter()
        .map(|a| SshHost::new(a))
        .collect()
}

impl WorkspaceProvider for SshHost {
    fn id(&self) -> String {
        format!("ssh:{}", self.alias)
    }

    fn info(&self, _repo: &Path) -> CloudProvider {
        let mut p = CloudProvider {
            id: self.id(),
            label: self.alias.clone(),
            machine: t!("SSH host", "SSH 호스트"),
            ready: false,
            reason: None,
            fix: None,
            cost_per_hour: None,
            free: true,
            tested: false,
        };
        match probe(&self.sh("uname -sm; command -v git >/dev/null || echo NO_GIT"), None, PROBE_NETWORK) {
            Probe::Done(out) if out.ok => {
                let text = String::from_utf8_lossy(&out.stdout);
                if text.contains("NO_GIT") {
                    p.reason = Some(t!("git isn’t installed on {}.", "{}에 git이 설치돼 있지 않아요.", self.alias));
                } else {
                    p.ready = true;
                    if let Some(first) = text.lines().next().filter(|l| !l.trim().is_empty()) {
                        p.machine = t!("SSH host · {}", "SSH 호스트 · {}", first.trim());
                    }
                }
            }
            Probe::Done(out) => {
                p.reason = Some(t!("{} can’t be reached: {}", "{}에 연결하지 못했어요: {}", self.alias, last_line(&out.stderr)));
                p.fix = Some(format!("ssh {}", self.alias));
            }
            Probe::Slow => {
                p.reason = Some(t!("{} isn’t answering.", "{}이(가) 응답하지 않아요.", self.alias));
                p.fix = Some(format!("ssh {}", self.alias));
            }
            Probe::Missing => p.reason = Some(t!("ssh isn’t installed.", "ssh가 설치돼 있지 않아요.")),
        }
        p
    }

    fn create(&self, _repo: &Path, name: &str, _feature: &str, _idle_min: u32, log: &dyn Fn(&str)) -> PortResult<Machine> {
        log(&t!("Making a folder on {}", "{}에 폴더 만드는 중", self.alias));
        let home = self.exec(&Machine { name: name.into(), dir: String::new() }, "printf %s \"$HOME\"", &[])?;
        if !home.ok {
            return Err(PortError::new(home.stderr.trim().to_string()));
        }
        let home = String::from_utf8_lossy(&home.stdout).trim().to_string();
        let dir = crate::feature_dir(&home, name);
        let made = self.exec(&Machine { name: name.into(), dir: dir.clone() }, &format!("mkdir -p {}", shell_quote(&dir)), &[])?;
        if !made.ok {
            return Err(PortError::new(made.stderr.trim().to_string()));
        }
        Ok(Machine { name: name.into(), dir })
    }

    fn state(&self, machine: &Machine) -> MachineState {
        match run(&self.sh(&format!("test -d {}", shell_quote(&machine.dir))), None, &[]) {
            Ok(out) if out.ok => MachineState::Running,
            Ok(out) if out.stderr.trim().is_empty() => MachineState::Gone,
            _ => MachineState::Stopped,
        }
    }

    fn start(&self, _machine: &Machine) -> PortResult<()> {
        Ok(())
    }

    fn stop(&self, _machine: &Machine) -> PortResult<()> {
        Ok(())
    }

    fn destroy(&self, machine: &Machine) -> PortResult<()> {
        must(&self.sh(&format!("rm -rf {}", shell_quote(&machine.dir))), None).map(|_| ())
    }

    fn exec(&self, _machine: &Machine, script: &str, input: &[u8]) -> PortResult<Exec> {
        run(&self.sh(script), None, input)
    }

    fn remote(&self, machine: &Machine) -> RemoteExec {
        RemoteExec { prefix: self.ssh(), dir: machine.dir.clone(), line: true }
    }

    fn shell(&self, machine: &Machine) -> String {
        format!("ssh -t {} {}", self.alias, shell_quote(&format!("cd {} && exec \"$SHELL\" -l", shell_quote(&machine.dir))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_runs_in_the_feature_folder_over_ssh() {
        let host = SshHost::new("build-box");
        let m = Machine { name: "tl-shop-feat-1".into(), dir: "/home/me/threadline/tl-shop-feat-1".into() };
        assert_eq!(host.id(), "ssh:build-box");
        let argv = host.remote(&m).argv("claude", &["-p".into()]);
        assert_eq!(argv[..8], ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-T", "build-box", "--"]);
        assert_eq!(argv[8], "cd /home/me/threadline/tl-shop-feat-1 && exec claude -p");
        assert_eq!(host.shell(&m), "ssh -t build-box 'cd /home/me/threadline/tl-shop-feat-1 && exec \"$SHELL\" -l'");
    }

    #[test]
    fn hosts_come_from_the_saved_list() {
        let dir = std::env::temp_dir().join(format!("tl-ssh-hosts-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("hosts.json"), r#"["build-box","gpu"]"#).expect("write");
        assert_eq!(hosts(&dir).iter().map(|h| h.id()).collect::<Vec<_>>(), vec!["ssh:build-box", "ssh:gpu"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
