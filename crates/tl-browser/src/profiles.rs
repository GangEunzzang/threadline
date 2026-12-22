//! The repository's browser profiles for agents: which one each feature uses, their folders, and their secrets in the keychain.

use crate::browser::Secrets;
use base64::Engine as _;
use serde_json::{json, Map, Value};
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const DEFAULT: &str = "default";

/// Files a running browser holds; never copied into a clone.
const SKIP: &[&str] = &["SingletonLock", "SingletonSocket", "SingletonCookie", "DevToolsActivePort", "threadline.pid", "screenshots", "downloads", "seed-cookies.json"];

pub fn repo_key(repo: &str) -> String {
    let mut h = DefaultHasher::new();
    repo.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// A profile name as typed, as it is kept: lowercase letters, digits and dashes.
pub fn clean_name(name: &str) -> Result<String, String> {
    let slug: String = name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if slug.is_empty() || slug.len() > 40 {
        return Err("Name the profile with 1–40 letters or digits, like admin or shopper.".into());
    }
    Ok(slug)
}

pub struct Store {
    root: PathBuf,
    /// False only in tests, which keep secrets in a file instead of the keychain.
    keychain: bool,
}

fn read_json(path: &Path) -> Map<String, Value> {
    fs::read(path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

fn write_json(path: &Path, v: &Map<String, Value>) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(path, serde_json::to_vec_pretty(v).unwrap_or_default()).map_err(|e| e.to_string())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let name = e.file_name();
        if SKIP.iter().any(|s| name == *s) {
            continue;
        }
        let ty = e.file_type()?;
        if ty.is_dir() {
            copy_dir(&e.path(), &to.join(&name))?;
        } else if ty.is_file() {
            fs::copy(e.path(), to.join(&name))?;
        }
    }
    Ok(())
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root, keychain: true }
    }

    fn get_secret(&self, account: &str) -> Option<String> {
        if self.keychain { tl_keychain::get(&service(), account) } else { read_json(&self.root.join("test-secrets.json")).get(account).and_then(Value::as_str).map(str::to_string) }
    }

    fn put_secret(&self, account: &str, value: Option<&str>) -> Result<(), String> {
        if self.keychain {
            return match value {
                Some(v) => tl_keychain::set_hidden(&service(), account, "Threadline agent browser", v),
                None => {
                    tl_keychain::delete(&service(), account);
                    Ok(())
                }
            };
        }
        let path = self.root.join("test-secrets.json");
        let mut m = read_json(&path);
        match value {
            Some(v) => m.insert(account.into(), json!(v)),
            None => m.remove(account),
        };
        write_json(&path, &m)
    }

    fn repo_dir(&self, repo: &str) -> PathBuf {
        self.root.join(repo_key(repo))
    }

    /// The Chrome data folder: the feature's own for the default profile, the repository's shared one otherwise.
    pub fn dir(&self, repo: &str, id: &str, profile: &str) -> PathBuf {
        if profile == DEFAULT { self.root.join(format!("{}-{id}", repo_key(repo))) } else { self.repo_dir(repo).join("profiles").join(profile) }
    }

    pub fn names(&self, repo: &str) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.repo_dir(repo).join("profiles"))
            .map(|d| d.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        names.sort();
        names.insert(0, DEFAULT.into());
        names
    }

    pub fn exists(&self, repo: &str, name: &str) -> bool {
        name == DEFAULT || self.dir(repo, "", name).is_dir()
    }

    pub fn chosen(&self, repo: &str, id: &str) -> String {
        let c = read_json(&self.repo_dir(repo).join("choices.json"));
        c.get(id).and_then(Value::as_str).filter(|n| self.exists(repo, n)).unwrap_or(DEFAULT).to_string()
    }

    pub fn choose(&self, repo: &str, id: &str, name: &str) -> Result<(), String> {
        let path = self.repo_dir(repo).join("choices.json");
        let mut c = read_json(&path);
        if name == DEFAULT {
            c.remove(id);
        } else {
            c.insert(id.into(), json!(name));
        }
        write_json(&path, &c)
    }

    pub fn create(&self, repo: &str, name: &str) -> Result<String, String> {
        let name = clean_name(name)?;
        if self.exists(repo, &name) {
            return Err(format!("There's already a profile called {name}."));
        }
        fs::create_dir_all(self.dir(repo, "", &name)).map_err(|e| e.to_string())?;
        Ok(name)
    }

    /// Copies a profile's folder (cookies, storage, logins) into a new one; `cookies` from a running browser land on its first start.
    pub fn clone_profile(&self, repo: &str, id: &str, from: &str, to: &str, cookies: Option<Vec<Value>>) -> Result<String, String> {
        let to = self.create(repo, to)?;
        let source = self.dir(repo, id, from);
        let dest = self.dir(repo, id, &to);
        if source.is_dir() {
            copy_dir(&source, &dest).map_err(|e| format!("Couldn't copy {from}: {e}"))?;
        }
        if let Some(c) = cookies.filter(|c| !c.is_empty()) {
            fs::write(dest.join("seed-cookies.json"), serde_json::to_vec(&c).unwrap_or_default()).map_err(|e| e.to_string())?;
        }
        let secrets = self.secrets(repo, from);
        if secrets != Secrets::default() {
            self.save_secrets(repo, &to, &secrets)?;
        }
        Ok(to)
    }

    pub fn delete(&self, repo: &str, name: &str) -> Result<(), String> {
        if name == DEFAULT {
            return Err("The default profile stays.".into());
        }
        if !self.exists(repo, name) {
            return Err(format!("There's no profile called {name}."));
        }
        fs::remove_dir_all(self.dir(repo, "", name)).map_err(|e| e.to_string())?;
        let path = self.repo_dir(repo).join("choices.json");
        let mut c = read_json(&path);
        c.retain(|_, v| v.as_str() != Some(name));
        write_json(&path, &c)?;
        self.put_secret(&account(repo, name), None)
    }

    /// Cookies a clone left for the profile's first start, taken once.
    pub fn take_seed(&self, dir: &Path) -> Vec<Value> {
        let path = dir.join("seed-cookies.json");
        let seed = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let _ = fs::remove_file(path);
        seed
    }

    pub fn preview_cookies(&self, repo: &str) -> bool {
        read_json(&self.repo_dir(repo).join("settings.json")).get("preview_cookies").and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set_preview_cookies(&self, repo: &str, on: bool) -> Result<(), String> {
        let path = self.repo_dir(repo).join("settings.json");
        let mut s = read_json(&path);
        s.insert("preview_cookies".into(), json!(on));
        write_json(&path, &s)
    }

    pub fn secrets(&self, repo: &str, profile: &str) -> Secrets {
        self.get_secret(&account(repo, profile)).and_then(|v| decode(&v)).unwrap_or_default()
    }

    pub fn save_secrets(&self, repo: &str, profile: &str, s: &Secrets) -> Result<(), String> {
        let value = (*s != Secrets::default()).then(|| encode(s));
        self.put_secret(&account(repo, profile), value.as_deref())
    }
}

fn service() -> String {
    tl_core::secrets::keychain_service(std::env::var(tl_core::secrets::KEYCHAIN_ENV).ok().as_deref(), "agent-browser")
}

fn account(repo: &str, profile: &str) -> String {
    format!("{}/{profile}", repo_key(repo))
}

/// Base64 JSON, so the value has no quotes for `security -i`.
fn encode(s: &Secrets) -> String {
    let v = json!({ "headers": s.headers, "auth": s.auth.as_ref().map(|(u, p)| json!({ "user": u, "pass": p })) });
    base64::engine::general_purpose::STANDARD.encode(v.to_string())
}

fn decode(text: &str) -> Option<Secrets> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(text.trim()).ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let headers: BTreeMap<String, String> = serde_json::from_value(v["headers"].clone()).unwrap_or_default();
    let auth = v["auth"].as_object().and_then(|a| Some((a.get("user")?.as_str()?.to_string(), a.get("pass")?.as_str()?.to_string())));
    Some(Secrets { headers, auth })
}

/// A cookie kept for the preview, as the browser takes it.
pub fn cdp_cookie(c: &tl_core::browser::Cookie) -> Value {
    let mut v = json!({
        "name": c.name,
        "value": c.value,
        "domain": if c.host_only { c.domain.clone() } else { format!(".{}", c.domain) },
        "path": c.path,
        "secure": c.secure,
        "httpOnly": c.http_only,
    });
    if let Some(ms) = c.expires_ms {
        v["expires"] = json!(ms as f64 / 1000.0);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (Store, PathBuf) {
        let root = std::env::temp_dir().join(format!("tl-browser-profiles-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = fs::remove_dir_all(&root);
        (Store { root: root.clone(), keychain: false }, root)
    }

    #[test]
    fn names_become_folder_safe() {
        assert_eq!(clean_name(" Admin user ").as_deref(), Ok("admin-user"));
        assert_eq!(clean_name("../../etc").as_deref(), Ok("etc"));
        assert!(clean_name("  ").is_err());
        assert!(clean_name("///").is_err());
    }

    #[test]
    fn profiles_are_made_chosen_cloned_and_deleted() {
        let (s, root) = store();
        let repo = "/work/shop";
        assert_eq!(s.names(repo), vec!["default"]);
        assert_eq!(s.chosen(repo, "FEAT-1"), "default");
        assert_eq!(s.create(repo, "Admin").as_deref(), Ok("admin"));
        assert!(s.create(repo, "admin").is_err());
        s.choose(repo, "FEAT-1", "admin").expect("choose");
        assert_eq!(s.chosen(repo, "FEAT-1"), "admin");
        assert_eq!(s.chosen(repo, "FEAT-2"), "default");
        let admin = s.dir(repo, "FEAT-1", "admin");
        fs::write(admin.join("Cookies"), "c").expect("cookies");
        fs::write(admin.join("SingletonLock"), "lock").expect("lock");
        let cloned = s.clone_profile(repo, "FEAT-1", "admin", "Admin 2", Some(vec![json!({ "name": "sid" })])).expect("clone");
        let dir = s.dir(repo, "FEAT-1", &cloned);
        assert!(dir.join("Cookies").is_file());
        assert!(!dir.join("SingletonLock").exists());
        assert_eq!(s.take_seed(&dir).len(), 1);
        assert!(s.take_seed(&dir).is_empty());
        assert_eq!(s.names(repo), vec!["default", "admin", "admin-2"]);
        let secret = Secrets { headers: BTreeMap::from([("X-Team".into(), "blue".into())]), auth: None };
        s.save_secrets(repo, "admin", &secret).expect("save");
        let again = s.clone_profile(repo, "FEAT-1", "admin", "admin-3", None).expect("clone");
        assert_eq!(s.secrets(repo, &again), secret);
        s.delete(repo, "admin").expect("delete");
        assert_eq!(s.chosen(repo, "FEAT-1"), "default");
        assert!(s.delete(repo, "default").is_err());
        assert_ne!(s.dir(repo, "FEAT-1", "default"), s.dir(repo, "FEAT-2", "default"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn secrets_round_trip_without_quotes() {
        let s = Secrets { headers: BTreeMap::from([("X-Team".into(), "a\"b".into())]), auth: Some(("ada".into(), "pa ss".into())) };
        let text = encode(&s);
        assert!(!text.contains('"'));
        assert_eq!(decode(&text), Some(s));
    }

    #[test]
    fn preview_cookies_keep_their_scope() {
        let c = tl_core::browser::Cookie { name: "sid".into(), value: "1".into(), domain: "shop.test".into(), host_only: false, path: "/".into(), secure: true, http_only: true, expires_ms: Some(2_000) };
        let v = cdp_cookie(&c);
        assert_eq!(v["domain"], ".shop.test");
        assert_eq!(v["expires"], 2.0);
        assert_eq!(cdp_cookie(&tl_core::browser::Cookie { host_only: true, expires_ms: None, ..c })["domain"], "shop.test");
    }
}
