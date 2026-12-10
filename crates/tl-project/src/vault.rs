use crate::browser::{repo_key, write_private};
use base64::Engine;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tl_core::ports::{PortError, PortResult, Vault};
use tl_core::secrets::{EnvSettings, ProviderStatus};
use tl_core::t;

/// Values are stored base64-encoded so multi-line secrets survive `security`'s text output.
const PREFIX: &str = "b64:";
/// 1Password may ask for Touch ID before it answers.
const OP_LIMIT: Duration = Duration::from_secs(90);

/// A keychain service name for an item Threadline owns, honoring [`tl_core::secrets::KEYCHAIN_ENV`].
pub(crate) fn keychain_service(name: &str) -> String {
    tl_core::secrets::keychain_service(std::env::var(tl_core::secrets::KEYCHAIN_ENV).ok().as_deref(), name)
}

/// Environment settings in the data folder, secrets in the login keychain.
pub struct LocalVault {
    dir: PathBuf,
    op: Option<PathBuf>,
    doppler: Option<PathBuf>,
    /// On an SSH host (started with `THREADLINE_HOSTED`), secrets come from the Mac and live only in memory: keychain values by account, 1Password and Doppler values by reference.
    lent: Option<Mutex<HashMap<String, String>>>,
}

fn find_bin(set: &Option<PathBuf>, name: &str) -> Option<PathBuf> {
    if let Some(p) = set {
        return p.exists().then(|| p.clone());
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from)).map(|d| d.join(name)).find(|p| p.is_file())
}

impl LocalVault {
    pub fn new(data_dir: &Path) -> Self {
        let lent = std::env::var_os("THREADLINE_HOSTED").is_some().then(Mutex::default);
        Self { dir: data_dir.join("env"), op: std::env::var_os("THREADLINE_OP").map(PathBuf::from), doppler: std::env::var_os("THREADLINE_DOPPLER").map(PathBuf::from), lent }
    }

    /// A vault for a service on an SSH host: it never reads or writes the host's keychain.
    pub fn hosted(data_dir: &Path) -> Self {
        Self { lent: Some(Mutex::default()), ..Self::new(data_dir) }
    }

    fn lent(&self, key: &str) -> Option<Option<String>> {
        let lent = self.lent.as_ref()?;
        Some(lent.lock().ok().and_then(|m| m.get(key).cloned()))
    }

    fn has_lent(&self, scheme: &str) -> bool {
        self.lent.as_ref().and_then(|l| l.lock().ok()).is_some_and(|m| m.keys().any(|k| k.starts_with(scheme)))
    }

    /// Uses these `op` and `doppler` programs instead of the ones on the PATH.
    pub fn with_clis(data_dir: &Path, op: &Path, doppler: &Path) -> Self {
        Self { dir: data_dir.join("env"), op: Some(op.to_path_buf()), doppler: Some(doppler.to_path_buf()), lent: None }
    }

    fn op_bin(&self) -> Option<PathBuf> {
        find_bin(&self.op, "op")
    }

    fn file(&self, repo: &Path) -> PathBuf {
        self.dir.join(format!("{}.json", repo_key(repo)))
    }
}

fn account(repo: &Path, name: &str) -> String {
    format!("{}/{name}", repo_key(repo))
}

fn run_limited(mut cmd: Command, limit: Duration) -> Option<(bool, String, String)> {
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = String::new();
                let mut err = String::new();
                child.stdout.take().map(|mut s| s.read_to_string(&mut out));
                child.stderr.take().map(|mut s| s.read_to_string(&mut err));
                return Some((status.success(), out, err));
            }
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return None,
        }
    }
}

impl Vault for LocalVault {
    fn settings(&self, repo: &Path) -> EnvSettings {
        fs::read(self.file(repo)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save(&self, repo: &Path, settings: &EnvSettings) -> PortResult<()> {
        let body = serde_json::to_vec_pretty(settings).map_err(|e| PortError::new(e.to_string()))?;
        write_private(&self.file(repo), &body)
    }

    fn secret(&self, repo: &Path, name: &str) -> Option<String> {
        if let Some(lent) = self.lent(&account(repo, name)) {
            return lent;
        }
        let out = Command::new("security").args(["find-generic-password", "-s", &keychain_service("env"), "-a", &account(repo, name), "-w"]).output().ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let raw = text.strip_prefix(PREFIX)?;
        base64::engine::general_purpose::STANDARD.decode(raw).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// Goes through `security -i` on stdin so the value never appears in the process list.
    fn set_secret(&self, repo: &Path, name: &str, value: &str) -> PortResult<()> {
        if let Some(lent) = &self.lent {
            lent.lock().map_err(|_| PortError::new("lock"))?.insert(account(repo, name), value.to_string());
            return Ok(());
        }
        let encoded = format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(value));
        let line = format!("add-generic-password -U -s \"{}\" -a \"{}\" -l \"Threadline: {name}\" -w \"{encoded}\"\n", keychain_service("env"), account(repo, name));
        let mut child = Command::new("security").arg("-i").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| PortError::new(e.to_string()))?;
        child.stdin.take().map(|mut s| s.write_all(line.as_bytes()));
        let out = child.wait_with_output().map_err(|e| PortError::new(e.to_string()))?;
        let err = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() || !err.trim().is_empty() {
            return Err(PortError::new(t!("The keychain didn't take the value: {}", "키체인에 값을 넣지 못했어요: {}", err.trim())));
        }
        if self.secret(repo, name).as_deref() != Some(value) {
            return Err(PortError::new(t!("The keychain didn't keep the value.", "키체인에 값이 남지 않았어요.")));
        }
        Ok(())
    }

    fn remove_secret(&self, repo: &Path, name: &str) {
        if let Some(lent) = &self.lent {
            if let Ok(mut m) = lent.lock() {
                m.remove(&account(repo, name));
            }
            return;
        }
        let _ = Command::new("security").args(["delete-generic-password", "-s", &keychain_service("env"), "-a", &account(repo, name)]).output();
    }

    fn one_password(&self) -> ProviderStatus {
        if self.has_lent("op://") {
            return ProviderStatus::Ready;
        }
        let Some(op) = self.op_bin() else { return ProviderStatus::Missing };
        let mut who = Command::new(&op);
        who.arg("whoami");
        if run_limited(who, Duration::from_secs(5)).is_some_and(|(ok, _, _)| ok) {
            return ProviderStatus::Ready;
        }
        let mut accounts = Command::new(&op);
        accounts.args(["account", "list", "--format", "json"]);
        match run_limited(accounts, Duration::from_secs(5)) {
            Some((true, out, _)) if out.trim().starts_with('[') && out.trim() != "[]" => ProviderStatus::Ready,
            _ => ProviderStatus::SignedOut,
        }
    }

    fn op_read(&self, reference: &str) -> PortResult<String> {
        if let Some(Some(value)) = self.lent(reference) {
            return Ok(value);
        }
        if !reference.starts_with("op://") {
            return Err(PortError::new(t!("1Password references start with op://", "1Password 참조는 op://로 시작해요.")));
        }
        let op = self.op_bin().ok_or_else(|| PortError::new(t!("Install the 1Password CLI (op) to read {reference}.", "{reference}를 읽으려면 1Password CLI(op)를 설치해 주세요.")))?;
        let mut cmd = Command::new(op);
        cmd.args(["read", "--no-newline", reference]);
        match run_limited(cmd, OP_LIMIT) {
            Some((true, out, _)) => Ok(out),
            Some((false, _, err)) => Err(PortError::new(err.trim().trim_start_matches("[ERROR]").trim().to_string())),
            None => Err(PortError::new(t!("1Password didn't answer in time.", "1Password가 제때 답하지 않았어요."))),
        }
    }

    fn doppler(&self) -> ProviderStatus {
        if self.has_lent("doppler://") {
            return ProviderStatus::Ready;
        }
        let Some(bin) = find_bin(&self.doppler, "doppler") else { return ProviderStatus::Missing };
        let mut me = Command::new(bin);
        me.args(["me", "--json"]);
        if run_limited(me, Duration::from_secs(5)).is_some_and(|(ok, _, _)| ok) { ProviderStatus::Ready } else { ProviderStatus::SignedOut }
    }

    fn doppler_read(&self, reference: &str) -> PortResult<String> {
        if let Some(Some(value)) = self.lent(reference) {
            return Ok(value);
        }
        let (project, config, name) = tl_core::secrets::doppler_ref(reference)
            .ok_or_else(|| PortError::new(t!("Doppler references look like doppler://project/config/NAME", "Doppler 참조는 doppler://project/config/NAME 형식이에요.")))?;
        let bin = find_bin(&self.doppler, "doppler").ok_or_else(|| PortError::new(t!("Install the Doppler CLI to read {reference}.", "{reference}를 읽으려면 Doppler CLI를 설치해 주세요.")))?;
        let mut cmd = Command::new(bin);
        cmd.args(["secrets", "get", name, "--plain", "--project", project, "--config", config]);
        match run_limited(cmd, Duration::from_secs(30)) {
            Some((true, out, _)) => Ok(out.strip_suffix('\n').unwrap_or(&out).to_string()),
            Some((false, _, err)) => Err(PortError::new(err.trim().trim_start_matches("Doppler Error:").trim().to_string())),
            None => Err(PortError::new(t!("Doppler didn't answer in time.", "Doppler가 제때 답하지 않았어요."))),
        }
    }

    fn env_files(&self, dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file() || t.is_symlink()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| (n == ".env" || n.starts_with(".env.")) && !n.ends_with(".swp"))
            .collect();
        names.sort();
        names
    }

    fn read_env_file(&self, dir: &Path, name: &str) -> Option<String> {
        if name.contains('/') || !(name == ".env" || name.starts_with(".env.")) {
            return None;
        }
        fs::read_to_string(dir.join(name)).ok()
    }

    /// Replaces what the Mac lent for this repository.
    fn lend(&self, repo: &Path, keychain: &BTreeMap<String, String>, refs: &BTreeMap<String, String>) -> PortResult<()> {
        let Some(lent) = &self.lent else {
            return Err(PortError::new(t!("This service reads its own secrets.", "이 서비스는 비밀 값을 직접 읽어요.")));
        };
        let mut m = lent.lock().map_err(|_| PortError::new("lock"))?;
        let prefix = account(repo, "");
        m.retain(|k, _| !k.starts_with(&prefix));
        m.extend(keychain.iter().map(|(name, v)| (account(repo, name), v.clone())));
        m.extend(refs.iter().map(|(r, v)| (r.clone(), v.clone())));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_settings_and_lists_env_files() {
        let dir = std::env::temp_dir().join(format!("tl-vault-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        for f in [".env", ".env.local", ".envrc", "README.md"] {
            fs::write(dir.join(f), "A=1\n").expect("write");
        }
        let v = LocalVault::new(&dir.join("data"));
        assert_eq!(v.env_files(&dir), vec![".env".to_string(), ".env.local".to_string()]);
        assert!(v.read_env_file(&dir, "../.env").is_none() && v.read_env_file(&dir, "README.md").is_none());
        let mut s = EnvSettings::default();
        s.files.push(".env.local".into());
        v.save(&dir, &s).expect("saves");
        assert_eq!(v.settings(&dir), s);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(v.file(&dir)).expect("meta").permissions().mode() & 0o777, 0o600);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_1password_references_through_op() {
        let dir = std::env::temp_dir().join(format!("tl-op-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        let op = dir.join("op");
        fs::write(&op, "#!/bin/sh\nif [ \"$1\" = read ]; then [ \"$3\" = op://dev/stripe/key ] && printf sk_test_FROM_OP && exit 0; echo '[ERROR] no item' >&2; exit 1; fi\nexit 0\n").expect("write");
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&op, fs::Permissions::from_mode(0o755)).expect("chmod");
        let doppler = dir.join("doppler");
        fs::write(&doppler, "#!/bin/sh\nif [ \"$1\" = secrets ]; then [ \"$3\" = STRIPE_KEY ] && [ \"$6\" = shop ] && [ \"$8\" = dev ] && echo sk_test_FROM_DOPPLER && exit 0; echo 'Doppler Error: Could not find requested secret' >&2; exit 1; fi\nexit 1\n").expect("write");
        fs::set_permissions(&doppler, fs::Permissions::from_mode(0o755)).expect("chmod");
        let v = LocalVault::with_clis(&dir, &op, &doppler);
        assert_eq!(v.one_password(), ProviderStatus::Ready);
        assert_eq!(v.doppler(), ProviderStatus::SignedOut);
        assert_eq!(v.doppler_read("doppler://shop/dev/STRIPE_KEY").expect("reads"), "sk_test_FROM_DOPPLER");
        assert_eq!(v.doppler_read("doppler://shop/dev/OTHER").expect_err("fails").0, "Could not find requested secret");
        assert_eq!(LocalVault::with_clis(&dir, &op, &dir.join("none")).doppler(), ProviderStatus::Missing);
        assert_eq!(v.op_read("op://dev/stripe/key").expect("reads"), "sk_test_FROM_OP");
        assert_eq!(v.op_read("op://dev/none/key").expect_err("fails").0, "no item");
        assert!(v.op_read("plain").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hosted_vault_keeps_lent_secrets_in_memory_only() {
        let dir = std::env::temp_dir().join(format!("tl-hosted-{}", std::process::id()));
        let repo = Path::new("/home/k/api");
        let v = LocalVault::hosted(&dir.join("data"));
        assert_eq!(v.secret(repo, "STRIPE_KEY"), None);
        let keychain = BTreeMap::from([("STRIPE_KEY".to_string(), "sk_test_LENT".to_string())]);
        let refs = BTreeMap::from([("op://dev/db/url".to_string(), "postgres://lent".to_string())]);
        v.lend(repo, &keychain, &refs).expect("lends");
        assert_eq!(v.secret(repo, "STRIPE_KEY").as_deref(), Some("sk_test_LENT"));
        assert_eq!(v.secret(Path::new("/home/k/web"), "STRIPE_KEY"), None);
        assert_eq!(v.op_read("op://dev/db/url").expect("lent"), "postgres://lent");
        assert_eq!(v.one_password(), ProviderStatus::Ready);
        v.set_secret(repo, "OTHER", "typed-on-mac").expect("sets");
        assert_eq!(v.secret(repo, "OTHER").as_deref(), Some("typed-on-mac"));
        v.lend(repo, &keychain, &BTreeMap::new()).expect("lends again");
        assert_eq!(v.secret(repo, "OTHER"), None, "a new lend replaces the repository's values");
        v.remove_secret(repo, "STRIPE_KEY");
        assert_eq!(v.secret(repo, "STRIPE_KEY"), None);
        assert!(!dir.exists(), "nothing is written on the host");
        assert!(LocalVault::with_clis(&dir, &dir.join("op"), &dir.join("doppler")).lend(repo, &keychain, &refs).is_err());
    }
}
