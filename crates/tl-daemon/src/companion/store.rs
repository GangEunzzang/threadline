use super::push::Subscription;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tl_core::companion::{self, CODE_TRIES, CODE_TTL_MS, CompanionPrefs, DeviceView};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Only the token's SHA-256 is kept; the phone holds the token.
    pub token_sha256: String,
    pub paired_ms: i64,
    pub seen_ms: i64,
    #[serde(default)]
    pub push: Option<Subscription>,
}

impl Device {
    pub fn view(&self) -> DeviceView {
        DeviceView { id: self.id.clone(), name: self.name.clone(), paired_ms: self.paired_ms, seen_ms: self.seen_ms, push: self.push.is_some() }
    }
}

struct Code {
    code: String,
    expires_ms: i64,
    wrong: u32,
}

/// Paired phones, the current pairing code and the companion's settings, kept in `companion/`.
pub struct Store {
    dir: PathBuf,
    pub prefs: CompanionPrefs,
    pub devices: Vec<Device>,
    code: Option<Code>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn random(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n];
    let _ = SystemRandom::new().fill(&mut out);
    out
}

fn sha256(text: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, text.as_bytes()).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Only this user can read keys and tokens.
pub fn private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[derive(Debug, PartialEq, Eq)]
pub enum Redeem {
    Paired { token: String, device: Box<Device> },
    Wrong,
    Expired,
}

impl Store {
    pub fn load(dir: &Path) -> Self {
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        Self {
            dir: dir.to_path_buf(),
            prefs: read("prefs.json").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            devices: read("devices.json").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            code: None,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn save(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let write = |name: &str, text: String| -> Result<(), String> {
            let file = self.dir.join(name);
            std::fs::write(&file, text).map_err(|e| e.to_string())?;
            private(&file);
            Ok(())
        };
        write("prefs.json", serde_json::to_string_pretty(&self.prefs).map_err(|e| e.to_string())?)?;
        write("devices.json", serde_json::to_string_pretty(&self.devices).map_err(|e| e.to_string())?)
    }

    pub fn new_code(&mut self, now: i64) -> (String, i64) {
        let code = companion::make_code(&random(8));
        let expires_ms = now + CODE_TTL_MS;
        self.code = Some(Code { code: code.clone(), expires_ms, wrong: 0 });
        (code, expires_ms)
    }

    /// Turns a pairing code into a device token. A code works once; too many wrong tries throw it away.
    pub fn redeem(&mut self, input: &str, name: &str, now: i64) -> Redeem {
        let Some(code) = self.code.as_mut() else { return Redeem::Expired };
        if now > code.expires_ms {
            self.code = None;
            return Redeem::Expired;
        }
        if companion::normalize_code(input) != code.code {
            code.wrong += 1;
            if code.wrong >= CODE_TRIES {
                self.code = None;
            }
            return Redeem::Wrong;
        }
        self.code = None;
        let token = B64.encode(random(32));
        let device = Device { id: B64.encode(random(9)), name: name.to_string(), token_sha256: sha256(&token), paired_ms: now, seen_ms: now, push: None };
        self.devices.push(device.clone());
        Redeem::Paired { token, device: Box::new(device) }
    }

    pub fn device_for(&mut self, token: &str, now: i64) -> Option<Device> {
        let hash = sha256(token);
        let device = self.devices.iter_mut().find(|d| d.token_sha256 == hash)?;
        if now - device.seen_ms > 60_000 {
            device.seen_ms = now;
        }
        Some(device.clone())
    }

    pub fn revoke(&mut self, id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| d.id != id);
        self.devices.len() != before
    }

    pub fn set_push(&mut self, id: &str, push: Option<Subscription>) -> bool {
        let Some(device) = self.devices.iter_mut().find(|d| d.id == id) else { return false };
        device.push = push;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store { dir: std::env::temp_dir(), prefs: CompanionPrefs::default(), devices: vec![], code: None }
    }

    #[test]
    fn a_code_pairs_one_phone_once() {
        let mut s = store();
        let (code, _) = s.new_code(0);
        let Redeem::Paired { token, device } = s.redeem(&tl_core::companion::show_code(&code).to_lowercase(), "iPhone", 10) else { panic!("not paired") };
        assert_eq!(s.device_for(&token, 20).map(|d| d.id), Some(device.id.clone()));
        assert!(!s.devices[0].token_sha256.contains(&token));
        assert_eq!(s.redeem(&code, "iPhone", 30), Redeem::Expired);
        assert!(s.revoke(&device.id));
        assert!(s.device_for(&token, 40).is_none());
    }

    #[test]
    fn codes_expire_and_wrong_guesses_burn_them() {
        let mut s = store();
        let (code, expires) = s.new_code(0);
        assert_eq!(s.redeem(&code, "x", expires + 1), Redeem::Expired);
        let (code, _) = s.new_code(0);
        for _ in 0..CODE_TRIES {
            assert_eq!(s.redeem("WRONG000", "x", 1), Redeem::Wrong);
        }
        assert_eq!(s.redeem(&code, "x", 2), Redeem::Expired);
    }
}
