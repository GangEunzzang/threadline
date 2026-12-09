use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tl_core::account::AccountBook;
use tl_core::ports::{AccountFiles, PortError, PortResult};

/// What a new profile borrows from the person's own agent setup, so runs behave the same on every account.
const CLAUDE_SHARED: [&str; 7] = ["settings.json", "CLAUDE.md", "agents", "commands", "skills", "plugins", "output-styles"];
const CODEX_SHARED: [&str; 5] = ["config.toml", "AGENTS.md", "skills", "rules", "prompts"];

/// Accounts in `<data>/accounts.json`, and each added account's own config folder under `<data>/accounts/`.
pub struct LocalAccounts {
    root: PathBuf,
    home: Option<PathBuf>,
}

impl LocalAccounts {
    pub fn new(data_dir: &Path) -> Self {
        Self { root: data_dir.to_path_buf(), home: std::env::var_os("HOME").map(PathBuf::from) }
    }

    fn file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }

    fn own_folder(&self, agent: &str) -> Option<PathBuf> {
        let (var, name) = match agent {
            "claude_code" => ("CLAUDE_CONFIG_DIR", ".claude"),
            "codex" => ("CODEX_HOME", ".codex"),
            _ => return None,
        };
        std::env::var_os(var).filter(|d| !d.is_empty()).map(PathBuf::from).or_else(|| self.home.as_ref().map(|h| h.join(name)))
    }
}

impl AccountFiles for LocalAccounts {
    fn load(&self) -> AccountBook {
        std::fs::read_to_string(self.file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, book: &AccountBook) -> PortResult<()> {
        let json = serde_json::to_string_pretty(book).map_err(|e| PortError::new(e.to_string()))?;
        std::fs::create_dir_all(&self.root).map_err(|e| PortError::new(e.to_string()))?;
        let tmp = self.file().with_extension("json.tmp");
        std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, self.file())).map_err(|e| PortError::new(e.to_string()))
    }

    fn create_profile(&self, agent: &str, id: &str) -> PortResult<PathBuf> {
        let dir = self.root.join("accounts").join(agent).join(id);
        std::fs::create_dir_all(&dir).map_err(|e| PortError::new(e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        }
        let shared: &[&str] = match agent {
            "claude_code" => &CLAUDE_SHARED,
            "codex" => &CODEX_SHARED,
            _ => &[],
        };
        if let Some(own) = self.own_folder(agent) {
            link_shared(&own, &dir, shared);
        }
        Ok(dir)
    }

    fn remove_profile(&self, dir: &Path) {
        // Only folders this book made are ever deleted.
        if dir.starts_with(self.root.join("accounts")) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(unix)]
fn link_shared(own: &Path, profile: &Path, names: &[&str]) {
    for name in names {
        let from = own.join(name);
        let to = profile.join(name);
        if from.exists() && std::fs::symlink_metadata(&to).is_err() {
            let _ = std::os::unix::fs::symlink(&from, &to);
        }
    }
}

#[cfg(not(unix))]
fn link_shared(_own: &Path, _profile: &Path, _names: &[&str]) {}

/// Copies a Claude Code session transcript (and its folder of tool results) from one config folder's
/// `projects/` to another's, so `--resume` finds it there. True when the session is in place.
pub(crate) fn carry_session_file(from_projects: &Path, to_projects: &Path, session: &str) -> bool {
    if session.is_empty() || session.contains(['/', '\\']) || session.contains("..") {
        return false;
    }
    let file = format!("{session}.jsonl");
    let Some(project) = std::fs::read_dir(from_projects).ok().into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).find(|p| p.join(&file).is_file()) else {
        return to_has(to_projects, &file);
    };
    if from_projects == to_projects {
        return true;
    }
    let Some(name) = project.file_name() else { return false };
    let target = to_projects.join(name);
    if !copy_if_newer(&project.join(&file), &target.join(&file)) {
        return false;
    }
    let extras = project.join(session);
    if extras.is_dir() {
        copy_dir(&extras, &target.join(session));
    }
    true
}

/// Copies `source` to `dest` unless `dest` is already as new. True when `dest` is in place.
pub(crate) fn copy_if_newer(source: &Path, dest: &Path) -> bool {
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified());
    if let (Ok(a), Ok(b)) = (modified(source), modified(dest))
        && a <= b
    {
        return true;
    }
    dest.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::copy(source, dest).is_ok()
}

fn to_has(to_projects: &Path, file: &str) -> bool {
    std::fs::read_dir(to_projects).ok().into_iter().flatten().filter_map(Result::ok).any(|e| e.path().join(file).is_file())
}

fn copy_dir(from: &Path, to: &Path) {
    let _ = std::fs::create_dir_all(to);
    for entry in std::fs::read_dir(from).into_iter().flatten().filter_map(Result::ok) {
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            let _ = std::fs::copy(&path, &dest);
        }
    }
}

/// Runs a short CLI command against one account folder, without showing or keeping its output.
pub(crate) fn run_quietly(bin: &str, args: &[&str], env: (&str, &Path)) {
    let Ok(mut child) = Command::new(bin).args(args).env(env.0, env.1).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return };
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(15) {
        if child.try_wait().ok().flatten().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// The claims of a JWT, without checking its signature; used only to show who signed in.
pub(crate) fn jwt_claims(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    serde_json::from_slice(&base64url(payload)?).ok()
}

fn base64url(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tl_core::account::Account;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tl-accounts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn the_book_survives_a_restart_and_profiles_borrow_the_own_setup() {
        let data = temp("book");
        let home = temp("home");
        std::fs::create_dir_all(home.join(".claude/skills")).expect("dir");
        std::fs::write(home.join(".claude/settings.json"), "{}").expect("write");
        let files = LocalAccounts { root: data.clone(), home: Some(home.clone()) };
        assert_eq!(files.load(), AccountBook::default());
        let mut book = AccountBook::default();
        book.accounts.push(Account { id: "a1".into(), agent: "claude_code".into(), dir: Some("/x".into()), added_ms: 5 });
        files.save(&book).expect("save");
        assert_eq!(files.load(), book);
        if std::env::var_os("CLAUDE_CONFIG_DIR").is_none() {
            let dir = files.create_profile("claude_code", "a1").expect("profile");
            assert!(dir.starts_with(data.join("accounts")));
            assert!(std::fs::symlink_metadata(dir.join("skills")).is_ok_and(|m| m.file_type().is_symlink()));
            assert!(std::fs::symlink_metadata(dir.join("settings.json")).is_ok());
            assert!(std::fs::symlink_metadata(dir.join("CLAUDE.md")).is_err(), "only what exists is linked");
            files.remove_profile(&dir);
            assert!(!dir.exists());
            assert!(home.join(".claude/skills").is_dir(), "removing a profile leaves the linked folders alone");
        }
        files.remove_profile(&home);
        assert!(home.exists(), "folders outside the book are never deleted");
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_session_moves_to_the_next_account() {
        let from = temp("from");
        let to = temp("to");
        let project = from.join("-repo-feat-1");
        std::fs::create_dir_all(project.join("s1/tool-results")).expect("dir");
        std::fs::write(project.join("s1.jsonl"), "{}\n").expect("write");
        std::fs::write(project.join("s1/tool-results/a.txt"), "x").expect("write");
        assert!(carry_session_file(&from, &to, "s1"));
        assert!(to.join("-repo-feat-1/s1.jsonl").is_file());
        assert!(to.join("-repo-feat-1/s1/tool-results/a.txt").is_file());
        assert!(carry_session_file(&from, &to, "s1"), "already there");
        assert!(!carry_session_file(&from, &to, "missing"));
        assert!(!carry_session_file(&from, &to, "../s1"));
        let _ = std::fs::remove_dir_all(&from);
        let _ = std::fs::remove_dir_all(&to);
    }

    #[test]
    fn reads_jwt_claims() {
        let claims = jwt_claims("e30.eyJlbWFpbCI6ImEiLCJ4IjoxfQ.sig").expect("claims");
        assert_eq!(claims, serde_json::json!({"email": "a", "x": 1}));
        assert!(jwt_claims("nope").is_none());
    }
}
