use crate::run::{installed, must, probe, run, Probe, ENSURE_GIT, PROBE_NETWORK};
use std::path::Path;
use tl_core::cloud::{shell_quote, CloudProvider, RemoteExec};
use tl_core::ports::{Exec, Machine, MachineState, PortResult, WorkspaceProvider};
use tl_core::t;

/// The commands one CLI provider is driven with. `{name}`, `{image}` and `{idle}` are filled in;
/// `exec` and `shell` get the command to run there appended as one shell line.
#[derive(Clone, Copy, Debug)]
pub struct Templates {
    pub id: &'static str,
    pub label: &'static str,
    pub bin: &'static str,
    pub install: &'static str,
    /// Succeeds when the CLI is signed in.
    pub whoami: &'static str,
    pub sign_in: &'static str,
    pub create: &'static str,
    pub exec: &'static str,
    pub state: &'static str,
    pub start: &'static str,
    pub stop: &'static str,
    pub destroy: &'static str,
    pub shell: &'static str,
    pub machine_en: &'static str,
    pub machine_ko: &'static str,
}

pub const FLY: Templates = Templates {
    id: "fly",
    label: "Fly.io",
    bin: "fly",
    install: "brew install flyctl",
    whoami: "fly auth whoami",
    sign_in: "fly auth login",
    create: "fly apps create {name} && fly machine run {image} tail -f /dev/null --app {name} --name {name} --detach",
    exec: "fly ssh console --quiet --app {name} --command",
    state: "fly status --app {name}",
    start: "fly scale count 1 --yes --app {name}",
    stop: "fly scale count 0 --yes --app {name}",
    destroy: "fly apps destroy {name} --yes",
    shell: "fly ssh console --app {name}",
    machine_en: "Shared CPU machine · billed by Fly.io",
    machine_ko: "공유 CPU 머신 · Fly.io 요금",
};

pub const DAYTONA: Templates = Templates {
    id: "daytona",
    label: "Daytona",
    bin: "daytona",
    install: "brew install daytonaio/cli/daytona",
    whoami: "daytona list",
    sign_in: "daytona login",
    create: "daytona create --name {name}",
    exec: "daytona exec {name} --",
    state: "daytona info {name}",
    start: "daytona start {name}",
    stop: "daytona stop {name}",
    destroy: "daytona delete {name}",
    shell: "daytona ssh {name}",
    machine_en: "Daytona sandbox · billed by Daytona",
    machine_ko: "Daytona 샌드박스 · Daytona 요금",
};

pub const E2B: Templates = Templates {
    id: "e2b",
    label: "E2B",
    bin: "e2b",
    install: "npm i -g @e2b/cli",
    whoami: "e2b auth info",
    sign_in: "e2b auth login",
    create: "e2b sandbox create --name {name} base",
    exec: "e2b sandbox exec {name} --",
    state: "e2b sandbox list",
    start: "true",
    stop: "e2b sandbox kill {name}",
    destroy: "e2b sandbox kill {name}",
    shell: "e2b sandbox connect {name}",
    machine_en: "E2B sandbox · billed by E2B",
    machine_ko: "E2B 샌드박스 · E2B 요금",
};

/// A provider driven by its CLI through `Templates`. Not tried end to end; the commands follow each CLI's docs.
pub struct CommandProvider {
    t: Templates,
}

impl CommandProvider {
    pub fn new(t: Templates) -> Self {
        Self { t }
    }

    fn fill(&self, template: &str, name: &str, idle_min: u32, repo: Option<&Path>) -> String {
        let image = repo.map(crate::docker::image_for).unwrap_or_else(|| crate::docker::DEFAULT_IMAGE.into());
        template.replace("{name}", name).replace("{image}", &image).replace("{idle}", &idle_min.to_string())
    }

    fn sh(&self, line: &str) -> Vec<String> {
        vec!["sh".into(), "-c".into(), line.into()]
    }
}

impl WorkspaceProvider for CommandProvider {
    fn id(&self) -> String {
        self.t.id.into()
    }

    fn info(&self, _repo: &Path) -> CloudProvider {
        let mut p = CloudProvider {
            id: self.t.id.into(),
            label: self.t.label.into(),
            machine: if tl_core::i18n::korean() { self.t.machine_ko.into() } else { self.t.machine_en.into() },
            ready: false,
            reason: None,
            fix: None,
            cost_per_hour: None,
            free: false,
            tested: false,
        };
        let label = self.t.label;
        if !installed(self.t.bin) {
            p.reason = Some(t!("The {label} CLI isn’t installed.", "{label} CLI가 설치돼 있지 않아요."));
            p.fix = Some(self.t.install.into());
        } else {
            match probe(&self.sh(self.t.whoami), None, PROBE_NETWORK) {
                found if found.ok() => p.ready = true,
                Probe::Slow => p.reason = Some(t!("The {label} CLI isn’t answering. Try again in a moment.", "{label} CLI가 응답하지 않아요. 잠시 뒤 다시 시도해 주세요.")),
                _ => {
                    p.reason = Some(t!("The {label} CLI isn’t signed in.", "{label} CLI에 로그인돼 있지 않아요."));
                    p.fix = Some(self.t.sign_in.into());
                }
            }
        }
        p
    }

    fn create(&self, repo: &Path, name: &str, feature: &str, idle_min: u32, log: &dyn Fn(&str)) -> PortResult<Machine> {
        let label = self.t.label;
        log(&t!("Creating the {label} machine", "{label} 머신 만드는 중"));
        must(&self.sh(&self.fill(self.t.create, name, idle_min, Some(repo))), Some(repo))?;
        let machine = Machine { name: name.into(), dir: String::new() };
        log(&t!("Checking for git", "git 확인 중"));
        self.exec(&machine, ENSURE_GIT, &[])?;
        let home = self.exec(&machine, "printf %s \"$HOME\"", &[])?;
        let home = String::from_utf8_lossy(&home.stdout).trim().to_string();
        Ok(Machine { dir: crate::feature_dir(if home.is_empty() { "/root" } else { &home }, feature), ..machine })
    }

    fn state(&self, machine: &Machine) -> MachineState {
        match run(&self.sh(&self.fill(self.t.state, &machine.name, 0, None)), None, &[]) {
            Ok(o) if o.ok => MachineState::Running,
            _ => MachineState::Gone,
        }
    }

    fn start(&self, machine: &Machine) -> PortResult<()> {
        must(&self.sh(&self.fill(self.t.start, &machine.name, 0, None)), None).map(|_| ())
    }

    fn stop(&self, machine: &Machine) -> PortResult<()> {
        must(&self.sh(&self.fill(self.t.stop, &machine.name, 0, None)), None).map(|_| ())
    }

    fn destroy(&self, machine: &Machine) -> PortResult<()> {
        must(&self.sh(&self.fill(self.t.destroy, &machine.name, 0, None)), None).map(|_| ())
    }

    fn exec(&self, machine: &Machine, script: &str, input: &[u8]) -> PortResult<Exec> {
        let line = format!("{} {}", self.fill(self.t.exec, &machine.name, 0, None), shell_quote(&format!("sh -c {}", shell_quote(script))));
        run(&self.sh(&line), None, input)
    }

    fn remote(&self, machine: &Machine) -> RemoteExec {
        let prefix = self.fill(self.t.exec, &machine.name, 0, None).split_whitespace().map(str::to_string).collect();
        RemoteExec { prefix, dir: machine.dir.clone(), line: true }
    }

    fn shell(&self, machine: &Machine) -> String {
        self.fill(self.t.shell, &machine.name, 0, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_fill_in_the_machine() {
        let fly = CommandProvider::new(FLY);
        let m = Machine { name: "tl-shop-feat-1".into(), dir: "/root/threadline/FEAT-1".into() };
        assert_eq!(fly.shell(&m), "fly ssh console --app tl-shop-feat-1");
        let argv = fly.remote(&m).argv("claude", &["-p".into()]);
        assert_eq!(argv[..6], ["fly", "ssh", "console", "--quiet", "--app", "tl-shop-feat-1"]);
        assert_eq!(argv.last().map(String::as_str), Some("cd /root/threadline/FEAT-1 && exec claude -p"));
    }
}
