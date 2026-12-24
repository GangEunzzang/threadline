use crate::bridge::{data_dir, Bridge};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

pub const PROGRESS: &str = "update://progress";
const MANIFESTS: &str = "https://github.com/GangEunzzang/threadline/releases/download/update-manifests";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Auto,
    #[default]
    Ask,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    Beta,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub channel: Channel,
}

#[derive(Serialize)]
pub struct UpdateState {
    version: String,
    prefs: Prefs,
    /// The checkout this app was built from with `pnpm app:install`; such builds update from source.
    source: Option<String>,
    /// Commits a source build has on top of the release `version` names.
    ahead: Option<u32>,
}

#[derive(Serialize, Default)]
pub struct Available {
    available: bool,
    version: String,
    notes: Option<String>,
    from_source: bool,
    /// New commits on origin/main, for a source build.
    behind: u32,
    /// The commit this app was built from, for a source build.
    current: Option<String>,
}

/// The update found by the last check, and its bytes once downloaded. A source build installs itself when it builds.
#[derive(Default)]
pub struct Pending {
    update: Mutex<Option<Update>>,
    bytes: Mutex<Option<Vec<u8>>>,
}

/// Whole percents only, so a large download does not flood the window with events.
pub fn percent(done: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|t| *t > 0)?;
    Some((done.min(total) * 100 / total) as u8)
}

fn restart_marker() -> PathBuf {
    data_dir().join("restarted-for-update")
}

/// The relaunched app can open behind other windows, and its page stays blank until it is in front.
pub fn come_forward_after_update(app: &AppHandle) {
    if take_marker(&restart_marker())
        && let Some(window) = app.get_webview_window("main")
    {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn take_marker(path: &Path) -> bool {
    std::fs::remove_file(path).is_ok()
}

fn prefs_path() -> PathBuf {
    data_dir().join("update.json")
}

pub fn load_prefs(path: &Path) -> Prefs {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn manifest_url(channel: Channel) -> String {
    let name = match channel {
        Channel::Stable => "stable",
        Channel::Beta => "beta",
    };
    format!("{MANIFESTS}/{name}.json")
}

fn source_dir() -> Option<PathBuf> {
    option_env!("THREADLINE_SOURCE_DIR").map(PathBuf::from).filter(|p| p.join(".git").exists())
}

/// The commit the running app was built from. The checkout's HEAD is not it: a checkout can move on while the build of it fails.
fn running_commit(dir: &Path, built: Option<&str>) -> Result<String, String> {
    if let Some(built) = built.filter(|c| !c.is_empty())
        && let Ok(commit) = git(dir, &["rev-parse", "--verify", "--quiet", &format!("{built}^{{commit}}")])
    {
        return Ok(commit);
    }
    git(dir, &["rev-parse", "HEAD"])
}

fn check_source(dir: &Path, built: Option<&str>) -> Result<Available, String> {
    git(dir, &["fetch", "-q", "origin", "main"])?;
    let running = running_commit(dir, built)?;
    let range = format!("{running}..origin/main");
    let behind: u32 = git(dir, &["rev-list", "--count", &range])?.parse().unwrap_or(0);
    let version = git(dir, &["rev-parse", "--short", "origin/main"])?;
    let notes = git(dir, &["log", "--format=%s", "-n", "5", &range]).ok().filter(|s| !s.is_empty());
    let current = git(dir, &["rev-parse", "--short", &running]).ok();
    Ok(Available { available: behind > 0, version, notes, from_source: true, behind, current })
}

/// A GUI app does not inherit the shell PATH (nvm, volta and friends live there), so take the login shell's and add the usual places.
fn tool_path() -> String {
    static PATH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let login = Command::new(shell)
            .args(["-ilc", "printf '\\036%s' \"$PATH\""])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).rsplit('\u{1e}').next().unwrap_or_default().trim().to_string())
            .unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        let login = match newest_nvm_bin(&home) {
            Some(nvm) => format!("{login}:{nvm}"),
            None => login,
        };
        merge_path(&login, &std::env::var("PATH").unwrap_or_default(), &home)
    })
    .clone()
}

/// nvm is often loaded lazily in .zshrc, so a non-interactive shell never puts node on PATH.
fn newest_nvm_bin(home: &str) -> Option<String> {
    let mut versions: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(format!("{home}/.nvm/versions/node"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().trim_start_matches('v').to_string();
            let key = name.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>()?;
            Some((key, e.path().join("bin")))
        })
        .collect();
    versions.sort();
    versions.pop().map(|(_, bin)| bin.to_string_lossy().into_owned())
}

pub fn merge_path(login: &str, current: &str, home: &str) -> String {
    let extra = [format!("{home}/.cargo/bin"), "/opt/homebrew/opt/rustup/bin".into(), "/opt/homebrew/bin".into(), "/usr/local/bin".into(), format!("{home}/Library/pnpm"), format!("{home}/.local/bin"), format!("{home}/.volta/bin")];
    let mut parts: Vec<String> = Vec::new();
    for p in login.split(':').chain(extra.iter().map(String::as_str)).chain(current.split(':')) {
        if !p.is_empty() && !parts.iter().any(|q| q == p) {
            parts.push(p.to_string());
        }
    }
    parts.join(":")
}

fn run(dir: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(program).args(args).current_dir(dir).env("PATH", tool_path()).output().map_err(|e| format!("build:{program}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let log = if out.stderr.iter().any(|b| !b.is_ascii_whitespace()) { &out.stderr } else { &out.stdout };
    let text = String::from_utf8_lossy(log);
    let mut tail: Vec<&str> = text.lines().rev().filter(|l| !l.trim().is_empty()).take(12).collect();
    tail.reverse();
    Err(format!("build:{}", tail.join("\n")))
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).env("PATH", tool_path()).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// How the source checkout moves to origin/main: a detached checkout follows it, `main` fast-forwards, anything else is left alone.
pub fn source_plan(branch: &str, dirty: bool) -> Result<&'static [&'static str], &'static str> {
    if dirty {
        return Err("dirty");
    }
    match branch {
        "HEAD" => Ok(&["checkout", "--detach", "origin/main"]),
        "main" => Ok(&["merge", "--ff-only", "origin/main"]),
        _ => Err("branch"),
    }
}

async fn busy(bridge: &Bridge) -> usize {
    bridge.call("daemon.info", None).await.ok().and_then(|v| v.get("running").and_then(|r| r.as_u64())).unwrap_or(0) as usize
}

/// Stop the old background service so the relaunched app starts the new one, then relaunch.
async fn restart(app: &AppHandle, bridge: &Bridge) {
    let _ = std::fs::write(restart_marker(), b"");
    let _ = bridge.call("daemon.shutdown", None).await;
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    app.restart();
}

#[tauri::command]
pub fn update_state(app: AppHandle) -> UpdateState {
    UpdateState {
        version: app.package_info().version.to_string(),
        prefs: load_prefs(&prefs_path()),
        source: source_dir().map(|p| p.display().to_string()),
        ahead: option_env!("THREADLINE_SOURCE_AHEAD").and_then(|n| n.parse().ok()),
    }
}

#[tauri::command]
pub fn update_prefs(prefs: Prefs) -> Result<(), String> {
    let path = prefs_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, serde_json::to_string_pretty(&prefs).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_check(app: AppHandle, pending: State<'_, Arc<Pending>>) -> Result<Available, String> {
    if let Some(dir) = source_dir() {
        return tokio::task::spawn_blocking(move || check_source(&dir, option_env!("THREADLINE_SOURCE_COMMIT"))).await.map_err(|e| e.to_string())?;
    }
    let prefs = load_prefs(&prefs_path());
    let url = tauri::Url::parse(&manifest_url(prefs.channel)).map_err(|e| e.to_string())?;
    let updater = app.updater_builder().endpoints(vec![url]).map_err(|e| e.to_string())?.build().map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| e.to_string())?;
    let out = found.as_ref().map(|u| Available { available: true, version: u.version.clone(), notes: u.body.clone(), ..Available::default() }).unwrap_or_default();
    *pending.update.lock().await = found;
    *pending.bytes.lock().await = None;
    Ok(out)
}

/// Gets the new version ready without touching running work: downloads a release, or builds and installs a source checkout.
#[tauri::command]
pub async fn update_download(app: AppHandle, pending: State<'_, Arc<Pending>>) -> Result<(), String> {
    if let Some(dir) = source_dir() {
        let emit = app.clone();
        let say = move |step: &str| {
            let _ = emit.emit(PROGRESS, step.to_string());
        };
        return tokio::task::spawn_blocking(move || -> Result<(), String> {
            say("fetch");
            git(&dir, &["fetch", "-q", "origin", "main"])?;
            let branch = git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"])?;
            // Untracked files (agent worktrees, scratch output) don't stop a fast-forward; only changes to tracked files do.
            let dirty = !git(&dir, &["status", "--porcelain", "--untracked-files=no"])?.is_empty();
            let plan = source_plan(&branch, dirty)?;
            git(&dir, plan)?;
            say("build");
            run(&dir, "pnpm", &["install", "--frozen-lockfile"])?;
            run(&dir, "pnpm", &["app:install"])
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    if pending.bytes.lock().await.is_some() {
        return Ok(());
    }
    let guard = pending.update.lock().await;
    let update = guard.as_ref().ok_or("Check for updates first.")?;
    let emit = app.clone();
    let mut done = 0u64;
    let mut last = None;
    let _ = app.emit(PROGRESS, "download:0");
    let bytes = update
        .download(
            |chunk, total| {
                done += chunk as u64;
                let now = percent(done, total);
                if now != last {
                    last = now;
                    if let Some(p) = now {
                        let _ = emit.emit(PROGRESS, format!("download:{p}"));
                    }
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    drop(guard);
    *pending.bytes.lock().await = Some(bytes);
    Ok(())
}

/// Puts the downloaded version in place and restarts the app and its background service, but never while work is running.
#[tauri::command]
pub async fn update_restart(app: AppHandle, bridge: State<'_, Arc<Bridge>>, pending: State<'_, Arc<Pending>>) -> Result<(), String> {
    let running = busy(&bridge).await;
    if running > 0 {
        return Err(format!("busy:{running}"));
    }
    if source_dir().is_none() {
        let update = pending.update.lock().await;
        let update = update.as_ref().ok_or("Check for updates first.")?;
        let bytes = pending.bytes.lock().await;
        let bytes = bytes.as_ref().ok_or("Download the update first.")?;
        update.install(bytes).map_err(|e| e.to_string())?;
    }
    let _ = app.emit(PROGRESS, "restart");
    restart(&app, &bridge).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_restart_marker_is_taken_once() {
        let path = std::env::temp_dir().join(format!("tl-marker-{}", std::process::id()));
        assert!(!take_marker(&path), "a normal launch has no marker");
        std::fs::write(&path, b"").expect("write");
        assert!(take_marker(&path), "the launch after an update restart finds it");
        assert!(!take_marker(&path), "and the next launch is normal again");
    }

    #[test]
    fn prefs_default_to_ask_on_stable_and_survive_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("tl-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("update.json");
        assert_eq!(load_prefs(&path), Prefs { mode: Mode::Ask, channel: Channel::Stable });
        std::fs::write(&path, "not json").expect("write");
        assert_eq!(load_prefs(&path), Prefs::default());
        std::fs::write(&path, r#"{"mode":"auto","channel":"beta"}"#).expect("write");
        assert_eq!(load_prefs(&path), Prefs { mode: Mode::Auto, channel: Channel::Beta });
        std::fs::write(&path, r#"{"mode":"off"}"#).expect("write");
        assert_eq!(load_prefs(&path).channel, Channel::Stable, "a missing channel stays stable");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn download_progress_moves_in_whole_percents() {
        assert_eq!(percent(0, Some(200)), Some(0));
        assert_eq!(percent(124, Some(200)), Some(62));
        assert_eq!(percent(300, Some(200)), Some(100));
        assert_eq!(percent(10, None), None);
        assert_eq!(percent(10, Some(0)), None);
    }

    #[test]
    fn each_channel_reads_its_own_manifest() {
        assert!(manifest_url(Channel::Stable).ends_with("/update-manifests/stable.json"));
        assert!(manifest_url(Channel::Beta).ends_with("/update-manifests/beta.json"));
    }

    #[test]
    fn tool_path_puts_the_login_shell_first_without_repeats() {
        let p = merge_path("/Users/a/.nvm/versions/node/v24/bin:/usr/bin", "/usr/bin:/bin", "/Users/a");
        assert!(p.starts_with("/Users/a/.nvm/versions/node/v24/bin:/usr/bin:"));
        assert!(p.ends_with(":/bin"));
        assert_eq!(p.matches("/usr/bin").count(), 1);
    }

    #[test]
    fn a_checkout_that_moved_on_does_not_make_the_running_app_up_to_date() {
        let root = std::env::temp_dir().join(format!("tl-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let origin = root.join("origin");
        std::fs::create_dir_all(&origin).expect("dir");
        let commit = |name: &str| {
            git(&origin, &["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", name]).expect("commit");
            git(&origin, &["rev-parse", "HEAD"]).expect("head")
        };
        git(&origin, &["init", "-q", "-b", "main"]).expect("init");
        let built = commit("one");
        git(&root, &["clone", "-q", "origin", "work"]).expect("clone");
        let work = root.join("work");
        let newest = commit("two");
        git(&work, &["pull", "-q", "--ff-only"]).expect("pull");

        let old_app = check_source(&work, Some(&built)).expect("check");
        assert!(old_app.available, "the checkout is on main but the app is not");
        assert_eq!((old_app.behind, old_app.notes.as_deref()), (1, Some("two")));
        assert!(built.starts_with(old_app.current.as_deref().expect("current")));

        assert!(!check_source(&work, Some(&newest)).expect("check").available);
        assert!(!check_source(&work, Some("0000000000000000000000000000000000000000")).expect("check").available, "an unknown commit falls back to the checkout");
        assert!(!check_source(&work, None).expect("check").available);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_source_checkout_moves_only_when_it_is_safe() {
        assert_eq!(source_plan("HEAD", false), Ok(&["checkout", "--detach", "origin/main"][..]));
        assert_eq!(source_plan("main", false), Ok(&["merge", "--ff-only", "origin/main"][..]));
        assert_eq!(source_plan("main", true), Err("dirty"));
        assert_eq!(source_plan("feat/x", false), Err("branch"));
    }
}
