use std::collections::BTreeMap;
use std::process::Command;
use std::sync::Mutex;
use tl_core::ports::{PortError, PortResult};
use tl_core::GitHost;

pub type Fields = BTreeMap<String, String>;

pub trait Secrets: Send + Sync {
    fn get(&self, host: GitHost) -> Option<Fields>;
    /// None removes the host's saved fields.
    fn set(&self, host: GitHost, fields: Option<&Fields>) -> PortResult<()>;
}

/// The macOS keychain, one item per host holding its fields as JSON.
pub struct Keychain;

/// A keychain service name for an item Threadline owns, honoring [`tl_core::secrets::KEYCHAIN_ENV`].
pub fn keychain_service(name: &str) -> String {
    tl_core::secrets::keychain_service(std::env::var(tl_core::secrets::KEYCHAIN_ENV).ok().as_deref(), name)
}

fn service(host: GitHost) -> String {
    keychain_service(&format!("host.{}", host.key()))
}

impl Secrets for Keychain {
    fn get(&self, host: GitHost) -> Option<Fields> {
        let out = Command::new("security").args(["find-generic-password", "-a", "threadline", "-s", &service(host), "-w"]).output().ok()?;
        if !out.status.success() {
            return None;
        }
        serde_json::from_slice(String::from_utf8_lossy(&out.stdout).trim().as_bytes()).ok()
    }

    fn set(&self, host: GitHost, fields: Option<&Fields>) -> PortResult<()> {
        let _ = Command::new("security").args(["delete-generic-password", "-a", "threadline", "-s", &service(host)]).output();
        let Some(fields) = fields else { return Ok(()) };
        let value = serde_json::Value::Object(fields.iter().map(|(k, v)| (k.clone(), v.clone().into())).collect()).to_string();
        let out = Command::new("security")
            .args(["add-generic-password", "-a", "threadline", "-s", &service(host), "-U", "-w", &value])
            .output()
            .map_err(|e| PortError::new(format!("security: {e}")))?;
        if !out.status.success() {
            return Err(PortError::new(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct MemorySecrets(pub Mutex<BTreeMap<GitHost, Fields>>);

impl Secrets for MemorySecrets {
    fn get(&self, host: GitHost) -> Option<Fields> {
        self.0.lock().ok()?.get(&host).cloned()
    }

    fn set(&self, host: GitHost, fields: Option<&Fields>) -> PortResult<()> {
        let mut all = self.0.lock().map_err(|_| PortError::new("lock"))?;
        match fields {
            Some(f) => all.insert(host, f.clone()),
            None => all.remove(&host),
        };
        Ok(())
    }
}
