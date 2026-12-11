use crate::secrets::keychain_service;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tl_core::ports::{PortError, PortResult};
use tl_core::t;

/// Named secrets: browser sign-ins, registered apps, and the items hosts and trackers read.
pub trait Vault: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    /// None removes the item.
    fn set(&self, name: &str, value: Option<&str>) -> PortResult<()>;
}

/// Every keychain item tl-integrations reads or writes goes through here.
pub struct KeychainVault;

impl Vault for KeychainVault {
    fn get(&self, name: &str) -> Option<String> {
        let out = Command::new("security").args(["find-generic-password", "-a", "threadline", "-s", &keychain_service(name), "-w"]).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    }

    fn set(&self, name: &str, value: Option<&str>) -> PortResult<()> {
        let service = keychain_service(name);
        let _ = Command::new("security").args(["delete-generic-password", "-a", "threadline", "-s", &service]).output();
        let Some(value) = value else { return Ok(()) };
        let out = Command::new("security").args(["add-generic-password", "-U", "-a", "threadline", "-s", &service, "-w", value]).output().map_err(|e| PortError::new(format!("security: {e}")))?;
        if !out.status.success() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryVault(pub Mutex<BTreeMap<String, String>>);

impl Vault for MemoryVault {
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().ok()?.get(name).cloned()
    }

    fn set(&self, name: &str, value: Option<&str>) -> PortResult<()> {
        let mut all = self.0.lock().map_err(|_| PortError::new("lock"))?;
        match value {
            Some(v) => all.insert(name.to_string(), v.to_string()),
            None => all.remove(name),
        };
        Ok(())
    }
}

/// A sign-in that shows a one-time code to enter in the browser, then finishes on its own.
pub struct CodeLogin {
    pub code: String,
    pub url: String,
    pub wait: Box<dyn FnOnce() -> PortResult<()> + Send>,
    pub cancel: Box<dyn Fn() + Send + Sync>,
}

/// Other tools on this Mac: their sign-ins, and variables set in the login shell.
pub trait Tools: Send + Sync {
    fn env(&self, name: &str) -> Option<String>;
    /// The tool's trimmed output when it succeeds.
    fn run(&self, program: &str, args: &[&str]) -> Option<String>;
    /// A file under the home folder.
    fn home_file(&self, path: &str) -> Option<String>;
    /// `gh auth login` in the browser.
    fn github_login(&self) -> PortResult<CodeLogin>;
}

/// Variables people set for these tools; read once from a login shell, since apps started from the Dock don't get them.
pub const ENV_NAMES: [&str; 5] = ["LINEAR_API_KEY", "GITLAB_TOKEN", "AZURE_DEVOPS_EXT_PAT", "JIRA_API_TOKEN", "GITEA_TOKEN"];

#[derive(Default)]
pub struct SystemTools {
    shell_env: Mutex<Option<(Instant, BTreeMap<String, String>)>>,
}

impl SystemTools {
    fn shell_env(&self) -> BTreeMap<String, String> {
        let mut cache = match self.shell_env.lock() {
            Ok(c) => c,
            Err(_) => return BTreeMap::new(),
        };
        if let Some((at, vars)) = cache.as_ref()
            && at.elapsed() < Duration::from_secs(60)
        {
            return vars.clone();
        }
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let script = ENV_NAMES.iter().map(|n| format!("\"${n}\"")).collect::<Vec<_>>().join(" ");
        let child = Command::new(shell).args(["-ilc", &format!("printf '\\036%s' {script}")]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let vars: BTreeMap<String, String> = child
            .ok()
            .and_then(within(Duration::from_secs(5)))
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .map(|text| text.split('\u{1e}').skip(1).zip(ENV_NAMES).filter(|(v, _)| !v.trim().is_empty()).map(|(v, n)| (n.to_string(), v.trim().to_string())).collect())
            .unwrap_or_default();
        *cache = Some((Instant::now(), vars.clone()));
        vars
    }
}

/// A shell whose startup files hang is stopped instead of holding up the screen.
fn within(limit: Duration) -> impl FnOnce(std::process::Child) -> Option<std::process::Output> {
    move |mut child| {
        let until = Instant::now() + limit;
        while Instant::now() < until {
            match child.try_wait() {
                Ok(Some(_)) => return child.wait_with_output().ok(),
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => return None,
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        None
    }
}

impl Tools for SystemTools {
    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.trim().is_empty()).or_else(|| self.shell_env().get(name).cloned())
    }

    fn run(&self, program: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(program).args(args).stdin(Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    fn home_file(&self, path: &str) -> Option<String> {
        let home = std::env::var_os("HOME")?;
        std::fs::read_to_string(std::path::Path::new(&home).join(path)).ok()
    }

    fn github_login(&self) -> PortResult<CodeLogin> {
        let mut child = Command::new("gh")
            .args(["auth", "login", "--web", "--hostname", "github.com", "--git-protocol", "https", "--skip-ssh-key"])
            .env("GH_PROMPT_DISABLED", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| PortError::new(t!("Install the GitHub CLI (gh) first.", "먼저 GitHub CLI(gh)를 설치해 주세요.")))?;
        let stderr = child.stderr.take().ok_or_else(|| PortError::new("gh"))?;
        let mut lines = BufReader::new(stderr).lines();
        let (mut code, mut url) = (None, None);
        let mut seen = String::new();
        while code.is_none() || url.is_none() {
            let Some(Ok(line)) = lines.next() else { break };
            seen.push_str(&line);
            seen.push('\n');
            if let Some((_, c)) = line.split_once("one-time code: ") {
                code = Some(c.trim().to_string());
            }
            if let Some(i) = line.find("https://") {
                url = Some(line[i..].trim().to_string());
            }
        }
        let (Some(code), Some(url)) = (code, url) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(PortError::new(seen.trim().lines().last().unwrap_or("gh auth login").to_string()));
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b"\n");
        }
        let pid = child.id();
        Ok(CodeLogin {
            code,
            url,
            wait: Box::new(move || {
                let rest: Vec<String> = lines.map_while(Result::ok).collect();
                let status = child.wait().map_err(|e| PortError::new(e.to_string()))?;
                if status.success() {
                    Ok(())
                } else {
                    Err(PortError::new(rest.last().cloned().unwrap_or_else(|| t!("GitHub sign-in didn't finish.", "GitHub 로그인이 끝나지 않았어요."))))
                }
            }),
            cancel: Box::new(move || {
                let _ = Command::new("kill").arg(pid.to_string()).output();
            }),
        })
    }
}
