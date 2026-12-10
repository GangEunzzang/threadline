use crate::run::{installed, must, probe, run, words, Probe, ENSURE_GIT, PROBE};
use std::path::Path;
use tl_core::cloud::{CloudProvider, RemoteExec};
use tl_core::ports::{Exec, Machine, MachineState, PortError, PortResult, WorkspaceProvider};
use tl_core::t;

/// A container on this Mac's Docker, from the repository's dev container image or a small Node image.
pub struct Docker;

pub const DEFAULT_IMAGE: &str = "node:22-alpine";
/// Sign-in variables the agent CLIs read, passed on to the container when they are set here.
const PASS_ENV: [&str; 3] = ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN", "OPENAI_API_KEY"];

fn docker(args: &[&str]) -> Vec<String> {
    let mut v = words(&["docker"]);
    v.extend(words(args));
    v
}

/// The image named in `.devcontainer/devcontainer.json`, if it names one; `THREADLINE_CLOUD_IMAGE` wins over both.
pub fn image_for(repo: &Path) -> String {
    if let Ok(image) = std::env::var("THREADLINE_CLOUD_IMAGE")
        && !image.trim().is_empty()
    {
        return image;
    }
    std::fs::read_to_string(repo.join(".devcontainer").join("devcontainer.json"))
        .ok()
        .and_then(|text| devcontainer_image(&text))
        .unwrap_or_else(|| DEFAULT_IMAGE.to_string())
}

/// The `image` of a devcontainer.json, which may have `//` comments.
pub fn devcontainer_image(text: &str) -> Option<String> {
    let clean: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let json: serde_json::Value = serde_json::from_str(&clean).ok()?;
    json.get("image")?.as_str().map(str::to_string).filter(|s| !s.is_empty())
}

const DESKTOP_APP: &str = "/Applications/Docker.app";

/// What `docker info` says about using Docker now: its output, or why not and the command that fixes it.
/// What Docker printed is left out; a stopped Docker Desktop prints a long connection error.
fn readiness(found: Probe, desktop_app: bool) -> Result<String, (String, Option<String>)> {
    let start = desktop_app.then(|| "open -a Docker".to_string());
    match found {
        Probe::Missing => Err((t!("Docker isn’t installed.", "Docker가 설치돼 있지 않아요."), Some("brew install --cask docker".into()))),
        Probe::Slow => Err((t!("Docker isn’t answering. Restart Docker Desktop.", "Docker가 응답하지 않아요. Docker Desktop을 다시 시작해 주세요."), start)),
        Probe::Done(out) if !out.ok => Err((t!("Docker isn’t running.", "Docker가 꺼져 있어요."), start)),
        Probe::Done(out) => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
    }
}

impl WorkspaceProvider for Docker {
    fn id(&self) -> String {
        "docker".into()
    }

    fn info(&self, repo: &Path) -> CloudProvider {
        let image = image_for(repo);
        let mut p = CloudProvider {
            id: self.id(),
            label: "Docker".into(),
            machine: t!("Container on this Mac · {image}", "이 Mac의 컨테이너 · {image}"),
            ready: false,
            reason: None,
            fix: None,
            cost_per_hour: None,
            free: true,
            tested: true,
        };
        let found = if installed("docker") { probe(&docker(&["info", "--format", "{{.NCPU}} {{.MemTotal}}"]), None, PROBE) } else { Probe::Missing };
        match readiness(found, Path::new(DESKTOP_APP).exists()) {
            Err((reason, fix)) => {
                p.reason = Some(reason);
                p.fix = fix;
            }
            Ok(stdout) => {
                p.ready = true;
                let mut parts = stdout.split_whitespace();
                if let (Some(cpu), Some(mem)) = (parts.next(), parts.next().and_then(|m| m.parse::<f64>().ok())) {
                    let gb = (mem / 1_073_741_824.0 * 10.0).round() / 10.0;
                    p.machine = t!("{cpu} CPU · {gb} GB · {image}", "CPU {cpu}개 · {gb} GB · {image}");
                }
            }
        }
        p
    }

    fn create(&self, repo: &Path, name: &str, feature: &str, _idle_min: u32, log: &dyn Fn(&str)) -> PortResult<Machine> {
        let image = image_for(repo);
        let _ = run(&docker(&["rm", "-f", name]), None, &[]);
        if !run(&docker(&["image", "inspect", &image]), None, &[])?.ok {
            log(&t!("Getting the image {image}", "이미지 {image} 받는 중"));
            must(&docker(&["pull", "--quiet", &image]), None)?;
        }
        log(&t!("Starting the container", "컨테이너 시작 중"));
        let label = format!("dev.threadline.feature={feature}");
        must(&docker(&["run", "-d", "--init", "--name", name, "--label", &label, &image, "tail", "-f", "/dev/null"]), None)?;
        let machine = Machine { name: name.into(), dir: String::new() };
        log(&t!("Checking for git", "git 확인 중"));
        let git = self.exec(&machine, ENSURE_GIT, &[])?;
        if !git.ok {
            return Err(PortError::new(t!("git couldn’t be installed in {image}.", "{image}에 git을 설치하지 못했어요.")));
        }
        let home = self.exec(&machine, "printf %s \"$HOME\"", &[])?;
        let home = String::from_utf8_lossy(&home.stdout).trim().to_string();
        Ok(Machine { name: name.into(), dir: crate::feature_dir(if home.is_empty() { "/root" } else { &home }, feature) })
    }

    fn state(&self, machine: &Machine) -> MachineState {
        match run(&docker(&["inspect", "-f", "{{.State.Running}}", &machine.name]), None, &[]) {
            Ok(out) if out.ok && String::from_utf8_lossy(&out.stdout).trim() == "true" => MachineState::Running,
            Ok(out) if out.ok => MachineState::Stopped,
            _ => MachineState::Gone,
        }
    }

    fn start(&self, machine: &Machine) -> PortResult<()> {
        must(&docker(&["start", &machine.name]), None).map(|_| ())
    }

    fn stop(&self, machine: &Machine) -> PortResult<()> {
        must(&docker(&["stop", "-t", "3", &machine.name]), None).map(|_| ())
    }

    fn destroy(&self, machine: &Machine) -> PortResult<()> {
        must(&docker(&["rm", "-f", &machine.name]), None).map(|_| ())
    }

    fn exec(&self, machine: &Machine, script: &str, input: &[u8]) -> PortResult<Exec> {
        run(&docker(&["exec", "-i", &machine.name, "sh", "-c", script]), None, input)
    }

    fn remote(&self, machine: &Machine) -> RemoteExec {
        let mut prefix = docker(&["exec", "-i", "-w", &machine.dir]);
        for key in PASS_ENV {
            prefix.push("-e".into());
            prefix.push(key.into());
        }
        prefix.push(machine.name.clone());
        RemoteExec { prefix, dir: machine.dir.clone(), line: false }
    }

    fn shell(&self, machine: &Machine) -> String {
        format!("docker exec -it -w {} {} sh", tl_core::cloud::shell_quote(&machine.dir), machine.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exec(ok: bool, stdout: &str, stderr: &str) -> Probe {
        Probe::Done(Exec { ok, stdout: stdout.as_bytes().to_vec(), stderr: stderr.into() })
    }

    #[test]
    fn a_stopped_docker_desktop_is_a_short_reason_with_the_command_that_starts_it() {
        tl_core::i18n::set_korean(false);
        let stopped = exec(false, "0 0\n", "Cannot connect to the Docker daemon at unix:///Users/me/.docker/run/docker.sock. Is the docker daemon running?");
        assert_eq!(readiness(stopped, true), Err(("Docker isn’t running.".into(), Some("open -a Docker".into()))));
        assert_eq!(readiness(exec(false, "", "error"), false), Err(("Docker isn’t running.".into(), None)));
    }

    #[test]
    fn missing_hanging_and_running_docker() {
        tl_core::i18n::set_korean(false);
        assert_eq!(readiness(Probe::Missing, false), Err(("Docker isn’t installed.".into(), Some("brew install --cask docker".into()))));
        assert_eq!(readiness(Probe::Slow, true), Err(("Docker isn’t answering. Restart Docker Desktop.".into(), Some("open -a Docker".into()))));
        assert_eq!(readiness(exec(true, "8 8217473024\n", ""), true), Ok("8 8217473024\n".into()));
    }

    #[test]
    fn reads_the_dev_container_image_past_comments() {
        let text = "{\n  // made by VS Code\n  \"name\": \"app\",\n  \"image\": \"mcr.microsoft.com/devcontainers/typescript-node:22\"\n}";
        assert_eq!(devcontainer_image(text).as_deref(), Some("mcr.microsoft.com/devcontainers/typescript-node:22"));
        assert_eq!(devcontainer_image("{\"build\": {\"dockerfile\": \"Dockerfile\"}}"), None);
    }

    #[test]
    fn the_agent_runs_inside_the_feature_folder_with_sign_in_variables() {
        let argv = Docker.remote(&Machine { name: "tl-x".into(), dir: "/root/threadline/FEAT-1".into() }).argv("claude", &["-p".into()]);
        assert_eq!(&argv[..5], &["docker", "exec", "-i", "-w", "/root/threadline/FEAT-1"]);
        assert!(argv.windows(2).any(|w| w == ["-e", "ANTHROPIC_API_KEY"]));
        assert_eq!(&argv[argv.len() - 3..], &["tl-x", "claude", "-p"]);
    }
}
