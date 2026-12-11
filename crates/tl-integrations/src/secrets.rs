use std::collections::BTreeMap;
use std::sync::Mutex;
use tl_core::ports::{PortError, PortResult};
use tl_core::GitHost;

pub type Fields = BTreeMap<String, String>;

/// The `Authorization` value for a token from a browser sign-in, which every host takes as a bearer token.
pub fn bearer(fields: &Fields) -> Option<String> {
    (fields.get("auth").map(String::as_str) == Some("bearer")).then(|| fields.get("token").map(|t| format!("Bearer {t}"))).flatten()
}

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
        serde_json::from_str(&tl_keychain::get(&service(host), "threadline")?).ok()
    }

    fn set(&self, host: GitHost, fields: Option<&Fields>) -> PortResult<()> {
        tl_keychain::delete(&service(host), "threadline");
        let Some(fields) = fields else { return Ok(()) };
        let value = serde_json::Value::Object(fields.iter().map(|(k, v)| (k.clone(), v.clone().into())).collect()).to_string();
        tl_keychain::set(&service(host), "threadline", &value).map_err(PortError::new)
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
