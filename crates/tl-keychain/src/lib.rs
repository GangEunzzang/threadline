//! The one place Threadline talks to the macOS keychain through `/usr/bin/security`.
//!
//! A test copy of the app (a [`KEYCHAIN_ENV`] other than the real one, or `THREADLINE_SECRETS=file`)
//! keeps secrets in a private file instead: `security` under a throwaway HOME finds no keychain and
//! macOS answers with a "Keychain Not Found" dialog on the person's screen.

use serde_json::{Map, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

pub const KEYCHAIN_ENV: &str = "THREADLINE_KEYCHAIN";
pub const SECRETS_ENV: &str = "THREADLINE_SECRETS";
const REAL_PREFIX: &str = "dev.threadline";
const FILE_NAME: &str = "secrets.json";

static DIR: OnceLock<PathBuf> = OnceLock::new();
static FILE_LOCK: Mutex<()> = Mutex::new(());

/// Where the file store lives; the daemon passes its data folder at start.
pub fn use_dir(dir: &Path) {
    let _ = DIR.set(dir.to_path_buf());
}

fn uses_file(keychain: Option<&str>, secrets: Option<&str>) -> bool {
    secrets.map(str::trim) == Some("file") || keychain.map(str::trim).is_some_and(|p| !p.is_empty() && p != REAL_PREFIX)
}

/// True when secrets go to the file store and `security` must never run.
pub fn file_mode() -> bool {
    uses_file(std::env::var(KEYCHAIN_ENV).ok().as_deref(), std::env::var(SECRETS_ENV).ok().as_deref())
}

fn store_dir() -> PathBuf {
    DIR.get()
        .cloned()
        .or_else(|| std::env::var_os("THREADLINE_DATA_DIR").map(PathBuf::from))
        .unwrap_or_else(|| std::env::temp_dir().join("threadline-secrets"))
}

/// The login user's home from the account database, so an overridden HOME can't point `security` at no keychain.
fn real_home() -> Option<&'static Path> {
    static HOME: OnceLock<Option<PathBuf>> = OnceLock::new();
    HOME.get_or_init(|| {
        let out = Command::new("/usr/bin/id").arg("-P").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        let line = String::from_utf8_lossy(&out.stdout);
        let home = line.trim().split(':').nth(8)?;
        (!home.is_empty() && Path::new(home).is_dir()).then(|| PathBuf::from(home))
    })
    .as_deref()
}

/// A `security` command for the real login keychain, or None in file mode.
/// Use it directly only for items other apps own (Claude Code, browsers); Threadline's own go through [`get`]/[`set`].
pub fn command() -> Option<Command> {
    if file_mode() || !cfg!(target_os = "macos") {
        return None;
    }
    let mut cmd = Command::new("/usr/bin/security");
    if let Some(home) = real_home() {
        cmd.env("HOME", home);
    }
    Some(cmd)
}

/// A generic password as `security -w` prints it, trimmed.
pub fn get(service: &str, account: &str) -> Option<String> {
    if file_mode() {
        return FileStore::new(&store_dir()).get(service, account);
    }
    let out = command()?.args(["find-generic-password", "-s", service, "-a", account, "-w"]).stdin(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Adds or replaces a generic password.
pub fn set(service: &str, account: &str, value: &str) -> Result<(), String> {
    if file_mode() {
        return FileStore::new(&store_dir()).set(service, account, Some(value));
    }
    let Some(mut cmd) = command() else { return Err("No keychain on this system.".into()) };
    let out = cmd.args(["add-generic-password", "-U", "-s", service, "-a", account, "-w", value]).stdin(Stdio::null()).output().map_err(|e| format!("security: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

/// Like [`set`], but passes the value on stdin so it never shows in the process list.
/// `value` and `label` must not contain double quotes.
pub fn set_hidden(service: &str, account: &str, label: &str, value: &str) -> Result<(), String> {
    if file_mode() {
        return FileStore::new(&store_dir()).set(service, account, Some(value));
    }
    let Some(mut cmd) = command() else { return Err("No keychain on this system.".into()) };
    let line = format!("add-generic-password -U -s \"{service}\" -a \"{account}\" -l \"{label}\" -w \"{value}\"\n");
    let mut child = cmd.arg("-i").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    child.stdin.take().map(|mut s| s.write_all(line.as_bytes()));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !out.status.success() || !err.is_empty() {
        return Err(err);
    }
    Ok(())
}

pub fn delete(service: &str, account: &str) {
    if file_mode() {
        let _ = FileStore::new(&store_dir()).set(service, account, None);
        return;
    }
    if let Some(mut cmd) = command() {
        let _ = cmd.args(["delete-generic-password", "-s", service, "-a", account]).stdin(Stdio::null()).output();
    }
}

/// Secrets as JSON `{service: {account: value}}`, readable only by the owner.
pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    pub fn new(dir: &Path) -> Self {
        Self { path: dir.join(FILE_NAME) }
    }

    fn load(&self) -> Map<String, Value> {
        fs::read(&self.path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn get(&self, service: &str, account: &str) -> Option<String> {
        let _guard = FILE_LOCK.lock().ok()?;
        self.load().get(service)?.get(account)?.as_str().map(str::to_string)
    }

    /// None removes the item.
    pub fn set(&self, service: &str, account: &str, value: Option<&str>) -> Result<(), String> {
        let _guard = FILE_LOCK.lock().map_err(|_| "lock".to_string())?;
        let mut all = self.load();
        match value {
            Some(v) => {
                let entry = all.entry(service.to_string()).or_insert_with(|| Value::Object(Map::new()));
                if !entry.is_object() {
                    *entry = Value::Object(Map::new());
                }
                if let Some(m) = entry.as_object_mut() {
                    m.insert(account.to_string(), Value::String(v.to_string()));
                }
            }
            None => {
                let empty = all.get_mut(service).and_then(Value::as_object_mut).map(|m| {
                    m.remove(account);
                    m.is_empty()
                });
                if empty == Some(true) {
                    all.remove(service);
                }
            }
        }
        self.write(&serde_json::to_vec_pretty(&Value::Object(all)).map_err(|e| e.to_string())?)
    }

    fn write(&self, body: &[u8]) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension(format!("json.{}", std::process::id()));
        let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).map_err(|e| e.to_string())?;
        f.write_all(body).map_err(|e| e.to_string())?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-keychain-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn only_the_real_prefix_uses_the_keychain() {
        assert!(!uses_file(None, None));
        assert!(!uses_file(Some(""), None));
        assert!(!uses_file(Some(" dev.threadline "), None));
        assert!(uses_file(Some("dev.threadline.e2e"), None));
        assert!(uses_file(None, Some("file")));
        assert!(!uses_file(None, Some("keychain")));
    }

    #[test]
    fn file_store_keeps_values_by_service_and_account() {
        let dir = scratch("roundtrip");
        let store = FileStore::new(&dir);
        assert_eq!(store.get("svc", "a"), None);
        store.set("svc", "a", Some("one")).expect("set a");
        store.set("svc", "b", Some("two \"quoted\"\nlines")).expect("set b");
        store.set("other", "a", Some("three")).expect("set other");
        store.set("svc", "a", Some("uno")).expect("replace a");
        assert_eq!(store.get("svc", "a").as_deref(), Some("uno"));
        assert_eq!(store.get("svc", "b").as_deref(), Some("two \"quoted\"\nlines"));
        assert_eq!(FileStore::new(&dir).get("other", "a").as_deref(), Some("three"));
        store.set("svc", "a", None).expect("remove a");
        store.set("other", "a", None).expect("remove other");
        assert_eq!(store.get("svc", "a"), None);
        let text = fs::read_to_string(dir.join(FILE_NAME)).expect("file");
        assert!(!text.contains("other"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_store_is_private() {
        let dir = scratch("mode");
        FileStore::new(&dir).set("svc", "a", Some("x")).expect("set");
        let mode = fs::metadata(dir.join(FILE_NAME)).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_file_reads_as_empty() {
        let dir = scratch("broken");
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join(FILE_NAME), b"not json").expect("write");
        let store = FileStore::new(&dir);
        assert_eq!(store.get("svc", "a"), None);
        store.set("svc", "a", Some("ok")).expect("set");
        assert_eq!(store.get("svc", "a").as_deref(), Some("ok"));
        let _ = fs::remove_dir_all(&dir);
    }
}
