use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tl_core::browser::{BrowserProfile, BrowserView, Cookie, CookieSource, Jar, SourceProfile, DEFAULT_PROFILE, GUEST_PROFILE};
use tl_core::ports::{Browser, CookieJar, PortError, PortResult};
use tl_core::t;

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub(crate) fn repo_key(repo: &Path) -> String {
    let mut h = DefaultHasher::new();
    repo.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Only the owner may read files holding cookies or settings.
pub(crate) fn write_private(path: &Path, body: &[u8]) -> PortResult<()> {
    use std::os::unix::fs::OpenOptionsExt;
    use std::io::Write;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| PortError::new(e.to_string()))?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).map_err(|e| PortError::new(e.to_string()))?;
    f.write_all(body).map_err(|e| PortError::new(e.to_string()))?;
    fs::rename(&tmp, path).map_err(|e| PortError::new(e.to_string()))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Profiles {
    active: String,
    profiles: Vec<Stored>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Stored {
    id: String,
    /// Empty for the two built-in profiles, which are named in the interface language.
    name: String,
    #[serde(default)]
    guest: bool,
}

impl Profiles {
    fn fresh() -> Self {
        Self {
            active: DEFAULT_PROFILE.into(),
            profiles: vec![
                Stored { id: DEFAULT_PROFILE.into(), name: String::new(), guest: false },
                Stored { id: GUEST_PROFILE.into(), name: String::new(), guest: true },
            ],
        }
    }
}

struct FileJar {
    id: String,
    path: PathBuf,
    jar: Mutex<Jar>,
}

impl FileJar {
    fn save(&self, jar: &Jar) {
        if let Ok(body) = serde_json::to_vec(jar) {
            let _ = write_private(&self.path, &body);
        }
    }

    fn update(&self, f: impl FnOnce(&mut Jar)) {
        if let Ok(mut jar) = self.jar.lock() {
            f(&mut jar);
            self.save(&jar);
        }
    }
}

impl CookieJar for FileJar {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn header(&self, host: &str, path: &str, secure: bool) -> Option<String> {
        self.jar.lock().ok()?.header(host, path, secure, now_ms())
    }

    fn keep(&self, host: &str, path: &str, set_cookies: &[String]) {
        let now = now_ms();
        self.update(|jar| {
            for c in set_cookies {
                jar.set(c, host, path, now);
            }
        });
    }
}

/// Browser profiles and their cookies, under Threadline's data folder.
pub struct LocalBrowser {
    dir: PathBuf,
    jars: Mutex<HashMap<String, Arc<FileJar>>>,
    lock: Mutex<()>,
}

impl LocalBrowser {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("browser"), jars: Mutex::new(HashMap::new()), lock: Mutex::new(()) }
    }

    fn folder(&self, repo: &Path) -> PathBuf {
        self.dir.join(repo_key(repo))
    }

    fn load(&self, repo: &Path) -> Profiles {
        fs::read(self.folder(repo).join("profiles.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(Profiles::fresh)
    }

    fn store(&self, repo: &Path, p: &Profiles) -> PortResult<()> {
        let body = serde_json::to_vec_pretty(p).map_err(|e| PortError::new(e.to_string()))?;
        write_private(&self.folder(repo).join("profiles.json"), &body)
    }

    fn file_jar(&self, repo: &Path, id: &str) -> Arc<FileJar> {
        let key = format!("{}/{id}", repo_key(repo));
        let mut jars = self.jars.lock().unwrap_or_else(|e| e.into_inner());
        jars.entry(key.clone())
            .or_insert_with(|| {
                let path = self.folder(repo).join(format!("{id}.cookies.json"));
                let jar = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                Arc::new(FileJar { id: key, path, jar: Mutex::new(jar) })
            })
            .clone()
    }

    fn edit(&self, repo: &Path, f: impl FnOnce(&mut Profiles) -> PortResult<()>) -> PortResult<()> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut p = self.load(repo);
        f(&mut p)?;
        self.store(repo, &p)
    }
}

fn shown_name(s: &Stored) -> String {
    match (s.name.trim().is_empty(), s.id.as_str()) {
        (true, DEFAULT_PROFILE) => t!("Default", "기본"),
        (true, GUEST_PROFILE) => t!("Guest", "게스트"),
        _ => s.name.clone(),
    }
}

fn not_found() -> PortError {
    PortError::new(t!("That profile is gone.", "그 프로필은 없어요."))
}

impl Browser for LocalBrowser {
    fn view(&self, repo: &Path) -> BrowserView {
        let p = self.load(repo);
        let now = now_ms();
        let profiles = p
            .profiles
            .iter()
            .map(|s| {
                let cookies = self.file_jar(repo, &s.id).jar.lock().map(|j| j.live(now).count() as u32).unwrap_or(0);
                BrowserProfile { id: s.id.clone(), name: shown_name(s), guest: s.guest, cookies }
            })
            .collect();
        BrowserView { profiles, active: p.active, sources: sources() }
    }

    fn add(&self, repo: &Path, name: &str) -> PortResult<BrowserProfile> {
        let name = name.trim();
        if name.is_empty() {
            return Err(PortError::new(t!("Name the profile first.", "먼저 프로필 이름을 넣어 주세요.")));
        }
        let id = format!("p{}", now_ms());
        self.edit(repo, |p| {
            p.profiles.push(Stored { id: id.clone(), name: name.into(), guest: false });
            p.active = id.clone();
            Ok(())
        })?;
        Ok(BrowserProfile { id, name: name.into(), guest: false, cookies: 0 })
    }

    fn rename(&self, repo: &Path, id: &str, name: &str) -> PortResult<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(PortError::new(t!("Name the profile first.", "먼저 프로필 이름을 넣어 주세요.")));
        }
        self.edit(repo, |p| {
            let s = p.profiles.iter_mut().find(|s| s.id == id).ok_or_else(not_found)?;
            s.name = name.into();
            Ok(())
        })
    }

    fn remove(&self, repo: &Path, id: &str) -> PortResult<()> {
        if id == DEFAULT_PROFILE || id == GUEST_PROFILE {
            return Err(PortError::new(t!("The default and guest profiles stay.", "기본·게스트 프로필은 지울 수 없어요.")));
        }
        self.edit(repo, |p| {
            p.profiles.retain(|s| s.id != id);
            if p.active == id {
                p.active = DEFAULT_PROFILE.into();
            }
            Ok(())
        })?;
        self.file_jar(repo, id).update(|j| j.cookies.clear());
        let _ = fs::remove_file(self.folder(repo).join(format!("{id}.cookies.json")));
        Ok(())
    }

    fn clear(&self, repo: &Path, id: &str) -> PortResult<()> {
        if !self.load(repo).profiles.iter().any(|s| s.id == id) {
            return Err(not_found());
        }
        self.file_jar(repo, id).update(|j| j.cookies.clear());
        Ok(())
    }

    fn select(&self, repo: &Path, id: &str) -> PortResult<()> {
        self.edit(repo, |p| {
            if !p.profiles.iter().any(|s| s.id == id) {
                return Err(not_found());
            }
            p.active = id.into();
            Ok(())
        })
    }

    fn cookies(&self, repo: &Path, id: &str) -> Vec<Cookie> {
        let now = now_ms();
        self.file_jar(repo, id).jar.lock().map(|j| j.live(now).cloned().collect()).unwrap_or_default()
    }

    fn jar(&self, repo: &Path, id: &str) -> Option<Arc<dyn CookieJar>> {
        self.load(repo).profiles.iter().any(|s| s.id == id).then(|| self.file_jar(repo, id) as Arc<dyn CookieJar>)
    }

    fn import(&self, repo: &Path, id: &str, source: &str, from_profile: Option<&str>, domain: &str) -> PortResult<u32> {
        let domain = host_of(domain).ok_or_else(|| PortError::new(t!("Type a site such as localhost or shop.test.", "localhost나 shop.test 같은 사이트를 넣어 주세요.")))?;
        self.jar(repo, id).ok_or_else(not_found)?;
        let cookies = match source {
            "safari" => safari(&domain)?,
            other => {
                let b = CHROMIUM.iter().find(|b| b.id == other).ok_or_else(|| PortError::new(t!("Threadline can't read that browser.", "그 브라우저는 읽을 수 없어요.")))?;
                chromium(b, from_profile.unwrap_or("Default"), &domain)?
            }
        };
        let count = cookies.len() as u32;
        let now = now_ms();
        self.file_jar(repo, id).update(|j| cookies.into_iter().for_each(|c| j.put(c, now)));
        Ok(count)
    }
}

/// `localhost`, `localhost:5173` or a full address, down to the lowercase host.
pub(crate) fn host_of(text: &str) -> Option<String> {
    let t = text.trim();
    let rest = t.split_once("://").map_or(t, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if host.starts_with('[') { host } else { host.split(':').next()? };
    let host = host.trim_start_matches('.').to_ascii_lowercase();
    (!host.is_empty() && !host.contains(char::is_whitespace)).then_some(host)
}

struct Chromium {
    id: &'static str,
    label: &'static str,
    service: &'static str,
    account: &'static str,
    root: &'static str,
}

const CHROMIUM: &[Chromium] = &[
    Chromium { id: "chrome", label: "Google Chrome", service: "Chrome Safe Storage", account: "Chrome", root: "Google/Chrome" },
    Chromium { id: "arc", label: "Arc", service: "Arc Safe Storage", account: "Arc", root: "Arc/User Data" },
    Chromium { id: "brave", label: "Brave", service: "Brave Safe Storage", account: "Brave", root: "BraveSoftware/Brave-Browser" },
    Chromium { id: "edge", label: "Microsoft Edge", service: "Microsoft Edge Safe Storage", account: "Microsoft Edge", root: "Microsoft Edge" },
];

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn chromium_root(b: &Chromium) -> PathBuf {
    home().join("Library/Application Support").join(b.root)
}

fn chromium_db(b: &Chromium, profile: &str) -> Option<PathBuf> {
    if profile.contains('/') || profile.starts_with('.') {
        return None;
    }
    let base = chromium_root(b).join(profile);
    [base.join("Cookies"), base.join("Network/Cookies")].into_iter().find(|p| p.exists())
}

/// The browser's own profiles that have cookies, named as the browser names them in `Local State`.
pub(crate) fn chromium_profiles(root: &Path) -> Vec<SourceProfile> {
    let names: serde_json::Value = fs::read(root.join("Local State")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut out: Vec<SourceProfile> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|d| !d.starts_with('.') && [root.join(d).join("Cookies"), root.join(d).join("Network/Cookies")].iter().any(|p| p.exists()))
        .map(|d| {
            let name = names["profile"]["info_cache"][&d]["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| d.clone());
            SourceProfile { id: d, name }
        })
        .collect();
    out.sort_by_key(|p| (p.id != "Default", p.id.clone()));
    out
}

fn safari_files() -> Vec<PathBuf> {
    let h = home();
    vec![h.join("Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies"), h.join("Library/Cookies/Cookies.binarycookies")]
}

fn sources() -> Vec<CookieSource> {
    let mut out: Vec<CookieSource> = CHROMIUM
        .iter()
        .map(|b| CookieSource { id: b.id.into(), label: b.label.into(), profiles: chromium_profiles(&chromium_root(b)) })
        .filter(|s| !s.profiles.is_empty())
        .collect();
    if Path::new("/Applications/Safari.app").exists() || safari_files().iter().any(|p| p.exists()) {
        out.push(CookieSource { id: "safari".into(), label: "Safari".into(), profiles: Vec::new() });
    }
    out
}

fn chromium(b: &Chromium, profile: &str, domain: &str) -> PortResult<Vec<Cookie>> {
    let db = chromium_db(b, profile).ok_or_else(|| PortError::new(t!("{} has no cookies on this Mac.", "이 Mac의 {}에 쿠키가 없어요.", b.label)))?;
    let mut security = tl_keychain::command().ok_or_else(|| PortError::new(t!("{}'s cookie key isn't available here.", "여기서는 {}의 쿠키 키를 쓸 수 없어요.", b.label)))?;
    let out = security
        .args(["find-generic-password", "-w", "-s", b.service, "-a", b.account])
        .output()
        .map_err(|e| PortError::new(e.to_string()))?;
    if !out.status.success() {
        return Err(PortError::new(t!(
            "Threadline couldn't open {}'s cookie key. Choose Allow when macOS asks.",
            "{}의 쿠키 키를 열지 못했어요. macOS가 물으면 허용을 눌러 주세요.",
            b.label
        )));
    }
    let password = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let copy = std::env::temp_dir().join(format!("threadline-cookies-{}-{}", std::process::id(), now_ms()));
    fs::copy(&db, &copy).map_err(|e| PortError::new(e.to_string()))?;
    let wal = PathBuf::from(format!("{}-wal", db.display()));
    if wal.exists() {
        let _ = fs::copy(&wal, format!("{}-wal", copy.display()));
    }
    let read = read_chromium(&copy, &password, domain);
    let _ = fs::remove_file(&copy);
    let _ = fs::remove_file(format!("{}-wal", copy.display()));
    let _ = fs::remove_file(format!("{}-shm", copy.display()));
    read
}

/// Chromium on macOS: AES-128-CBC with a key made from the keychain password; newer databases put a hash of the host before the value.
pub(crate) fn read_chromium(db: &Path, password: &str, domain: &str) -> PortResult<Vec<Cookie>> {
    use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
    use sha2::Digest;
    let err = |e: rusqlite::Error| PortError::new(t!("Couldn't read the browser's cookies: {e}", "브라우저 쿠키를 읽지 못했어요: {e}"));
    let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)?;
    let version: i64 = conn.query_row("SELECT value FROM meta WHERE key = 'version'", [], |r| r.get::<_, String>(0)).ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut key = [0u8; 16];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(password.as_bytes(), b"saltysalt", 1003, &mut key);
    let mut stmt = conn
        .prepare("SELECT host_key, name, value, encrypted_value, path, expires_utc, is_secure, is_httponly FROM cookies WHERE host_key = ?1 OR host_key = ?2 OR host_key LIKE ?3 OR (substr(host_key, 1, 1) = '.' AND ?1 LIKE '%' || host_key)")
        .map_err(err)?;
    let rows = stmt
        .query_map([domain.to_string(), format!(".{domain}"), format!("%.{domain}")], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Vec<u8>>(3)?, r.get::<_, String>(4)?, r.get::<_, i64>(5)?, r.get::<_, i64>(6)?, r.get::<_, i64>(7)?))
        })
        .map_err(err)?;
    let mut out = Vec::new();
    for row in rows {
        let (host, name, plain, enc, path, expires, secure, http_only) = row.map_err(err)?;
        let value = if enc.starts_with(b"v10") {
            let mut buf = enc[3..].to_vec();
            let Ok(dec) = cbc::Decryptor::<aes::Aes128>::new(&key.into(), &[b' '; 16].into()).decrypt_padded_mut::<Pkcs7>(&mut buf) else { continue };
            let dec = if version >= 24 && dec.len() >= 32 && dec[..32] == sha2::Sha256::digest(host.as_bytes())[..] { &dec[32..] } else { dec };
            String::from_utf8_lossy(dec).into_owned()
        } else {
            plain
        };
        let expires_ms = (expires > 0).then(|| expires / 1000 - 11_644_473_600_000);
        out.push(Cookie { host_only: !host.starts_with('.'), domain: host.trim_start_matches('.').into(), name, value, path, secure: secure != 0, http_only: http_only != 0, expires_ms });
    }
    Ok(out)
}

fn safari(domain: &str) -> PortResult<Vec<Cookie>> {
    let mut denied = false;
    for f in safari_files() {
        match fs::read(&f) {
            Ok(bytes) => return read_binarycookies(&bytes, domain).ok_or_else(|| PortError::new(t!("Safari's cookie file couldn't be read.", "Safari 쿠키 파일을 읽지 못했어요."))),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => denied = true,
            Err(_) => {}
        }
    }
    Err(PortError::new(if denied {
        t!(
            "Safari keeps its cookies private. Give Threadline Full Disk Access in System Settings → Privacy & Security, then try again.",
            "Safari 쿠키는 보호돼 있어요. 시스템 설정 → 개인정보 보호 및 보안 → 전체 디스크 접근 권한에서 Threadline을 켠 뒤 다시 해 주세요."
        )
    } else {
        t!("Safari has no cookies on this Mac.", "이 Mac의 Safari에 쿠키가 없어요.")
    }))
}

/// The cookie is for the site itself, one of its subdomains, or a parent domain that shares with it.
fn applies(host: &str, domain: &str) -> bool {
    let bare = host.trim_start_matches('.').to_ascii_lowercase();
    bare == domain || bare.ends_with(&format!(".{domain}")) || (host.starts_with('.') && domain.ends_with(&format!(".{bare}")))
}

/// Safari's `Cookies.binarycookies`: big-endian page table, little-endian pages, times counted from 2001.
pub(crate) fn read_binarycookies(b: &[u8], domain: &str) -> Option<Vec<Cookie>> {
    let be = |i: usize| b.get(i..i + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]) as usize);
    if b.get(..4)? != b"cook" {
        return None;
    }
    let pages = be(4)?;
    let mut at = 8 + pages * 4;
    let mut out = Vec::new();
    for p in 0..pages {
        let size = be(8 + p * 4)?;
        let page = b.get(at..at + size)?;
        at += size;
        let le = |i: usize| page.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
        let count = le(4)?;
        for c in 0..count {
            let off = le(8 + c * 4)?;
            let rec = page.get(off..)?;
            let rle = |i: usize| rec.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
            let flags = rle(8)?;
            let text = |i: usize| -> Option<String> {
                let start = rle(i)?;
                let s = rec.get(start..)?;
                let end = s.iter().position(|&x| x == 0)?;
                Some(String::from_utf8_lossy(&s[..end]).into_owned())
            };
            let (host, name, path, value) = (text(16)?, text(20)?, text(24)?, text(28)?);
            let expiry = rec.get(40..48).map(|s| f64::from_le_bytes(s.try_into().unwrap_or([0; 8])))?;
            let bare = host.trim_start_matches('.').to_ascii_lowercase();
            if !applies(&host, domain) {
                continue;
            }
            out.push(Cookie {
                host_only: !host.starts_with('.'),
                domain: bare,
                name,
                value,
                path,
                secure: flags & 1 != 0,
                http_only: flags & 4 != 0,
                expires_ms: (expiry > 0.0).then_some(((expiry + 978_307_200.0) * 1000.0) as i64),
            });
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_keep_their_own_cookies() {
        let dir = std::env::temp_dir().join(format!("tl-browser-{}", now_ms()));
        let b = LocalBrowser::new(&dir);
        let repo = Path::new("/tmp/shop");
        assert_eq!(b.view(repo).profiles.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["default", "guest"]);
        let admin = b.add(repo, "Admin").expect("adds");
        assert_eq!(b.view(repo).active, admin.id);
        b.jar(repo, &admin.id).expect("jar").keep("localhost", "/", &["sid=a1; Path=/".into()]);
        assert_eq!(b.jar(repo, DEFAULT_PROFILE).expect("jar").header("localhost", "/", false), None);
        let again = LocalBrowser::new(&dir);
        assert_eq!(again.jar(repo, &admin.id).expect("jar").header("localhost", "/", false).as_deref(), Some("sid=a1"));
        assert_eq!(again.view(repo).profiles.iter().find(|p| p.id == admin.id).map(|p| p.cookies), Some(1));
        again.clear(repo, &admin.id).expect("clears");
        assert_eq!(again.jar(repo, &admin.id).expect("jar").header("localhost", "/", false), None);
        assert!(again.remove(repo, DEFAULT_PROFILE).is_err());
        again.remove(repo, &admin.id).expect("removes");
        assert_eq!(again.view(repo).active, DEFAULT_PROFILE);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn lists_a_browsers_own_profiles() {
        let root = std::env::temp_dir().join(format!("tl-chromium-root-{}", now_ms()));
        for (dir, file) in [("Default", "Cookies"), ("Profile 2", "Network/Cookies"), ("System Profile", ""), ("Crashpad", "")] {
            let d = root.join(dir);
            fs::create_dir_all(d.join("Network")).expect("dir");
            if !file.is_empty() {
                fs::write(d.join(file), b"").expect("file");
            }
        }
        fs::write(root.join("Local State"), r#"{"profile":{"info_cache":{"Default":{"name":"Personal"},"Profile 2":{"name":"Work"}}}}"#).expect("state");
        let got: Vec<(String, String)> = chromium_profiles(&root).into_iter().map(|p| (p.id, p.name)).collect();
        assert_eq!(got, vec![("Default".into(), "Personal".into()), ("Profile 2".into(), "Work".into())]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn reads_hosts_from_what_people_type() {
        assert_eq!(host_of("localhost:5173").as_deref(), Some("localhost"));
        assert_eq!(host_of("https://Shop.test/cart?x=1").as_deref(), Some("shop.test"));
        assert_eq!(host_of(".shop.test").as_deref(), Some("shop.test"));
        assert_eq!(host_of("  "), None);
    }

    #[test]
    fn decrypts_chromium_cookies() {
        use aes::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
        use sha2::Digest;
        let db = std::env::temp_dir().join(format!("tl-chromium-{}.db", now_ms()));
        let conn = rusqlite::Connection::open(&db).expect("db");
        conn.execute_batch(
            "CREATE TABLE meta (key TEXT, value TEXT); INSERT INTO meta VALUES ('version', '24');
             CREATE TABLE cookies (host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT, expires_utc INTEGER, is_secure INTEGER, is_httponly INTEGER);",
        )
        .expect("schema");
        let mut key = [0u8; 16];
        pbkdf2::pbkdf2_hmac::<sha1::Sha1>(b"pw", b"saltysalt", 1003, &mut key);
        let mut plain = sha2::Sha256::digest(b"localhost").to_vec();
        plain.extend_from_slice(b"admin-session");
        let len = plain.len();
        plain.resize(len + 16, 0);
        let enc = cbc::Encryptor::<aes::Aes128>::new(&key.into(), &[b' '; 16].into()).encrypt_padded_mut::<Pkcs7>(&mut plain, len).expect("encrypts").to_vec();
        let mut blob = b"v10".to_vec();
        blob.extend(enc);
        conn.execute("INSERT INTO cookies VALUES ('localhost', 'sid', '', ?1, '/', 13_400_000_000_000_000, 0, 1)", [blob]).expect("row");
        conn.execute("INSERT INTO cookies VALUES ('.example.com', 'x', 'y', X'', '/', 0, 0, 0)", []).expect("row");
        drop(conn);
        let got = read_chromium(&db, "pw", "localhost").expect("reads");
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].name.as_str(), got[0].value.as_str(), got[0].http_only, got[0].host_only), ("sid", "admin-session", true, true));
        assert_eq!(got[0].expires_ms, Some(13_400_000_000_000 - 11_644_473_600_000));
        let _ = fs::remove_file(db);
    }

    #[test]
    fn reads_safari_cookies() {
        let mut rec = vec![0u8; 56];
        let strings = [".shop.test\0", "sid\0", "/\0", "v1\0"];
        let mut off = 56;
        for (i, s) in strings.iter().enumerate() {
            rec[16 + i * 4..20 + i * 4].copy_from_slice(&(off as u32).to_le_bytes());
            off += s.len();
        }
        rec[8..12].copy_from_slice(&5u32.to_le_bytes());
        rec[40..48].copy_from_slice(&100.0f64.to_le_bytes());
        for s in strings {
            rec.extend_from_slice(s.as_bytes());
        }
        let size = rec.len() as u32;
        rec[0..4].copy_from_slice(&size.to_le_bytes());
        let mut page = vec![0, 0, 1, 0];
        page.extend_from_slice(&1u32.to_le_bytes());
        page.extend_from_slice(&16u32.to_le_bytes());
        page.extend_from_slice(&[0, 0, 0, 0]);
        page.extend_from_slice(&rec);
        let mut file = b"cook".to_vec();
        file.extend_from_slice(&1u32.to_be_bytes());
        file.extend_from_slice(&(page.len() as u32).to_be_bytes());
        file.extend_from_slice(&page);
        assert_eq!(read_binarycookies(&file, "app.shop.test").expect("parses").len(), 1);
        assert!(read_binarycookies(&file, "other.test").expect("parses").is_empty());
        let got = read_binarycookies(&file, "shop.test").expect("parses");
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].name.as_str(), got[0].value.as_str(), got[0].secure, got[0].http_only, got[0].host_only), ("sid", "v1", true, true, false));
        assert_eq!(got[0].expires_ms, Some(978_307_300_000));
    }
}
