//! What the background service reads on launch: recent repositories stay closed unless they're known to have automations.

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Daemon {
    child: Child,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start(data: &Path) -> Daemon {
    let child = Command::new(env!("CARGO_BIN_EXE_threadline-daemon"))
        .env("THREADLINE_DATA_DIR", data)
        .env("THREADLINE_PATH_READY", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("starts the daemon");
    let deadline = Instant::now() + Duration::from_secs(20);
    while UnixStream::connect(data.join("daemon.sock")).is_err() {
        assert!(Instant::now() < deadline, "daemon never listened");
        std::thread::sleep(Duration::from_millis(50));
    }
    Daemon { child }
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(args).stdout(Stdio::null()).stderr(Stdio::null()).status().expect("git").success();
    assert!(ok, "git {args:?}");
}

fn setup(name: &str, automations: bool) -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("tl-start-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (data, repo) = (base.join("d"), base.join("repo"));
    std::fs::create_dir_all(&data).expect("data dir");
    std::fs::create_dir_all(repo.join("threadline")).expect("repo dir");
    let list = if automations { r#"[{"id":"a1","name":"Weekly","prompt":"Tidy up","schedule":"0 9 * * 1"}]"# } else { "[]" };
    std::fs::write(repo.join("threadline/config.json"), format!(r#"{{"automations":{list}}}"#)).expect("config");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "first"]);
    let repo = repo.canonicalize().expect("canonical");
    let recent = serde_json::json!([{ "name": "repo", "branch": "main", "path": repo.to_string_lossy() }]);
    std::fs::write(data.join("recent.json"), recent.to_string()).expect("recent");
    (base, data, repo)
}

fn opened(data: &Path) -> usize {
    std::fs::read_dir(data.join("repos")).map(|d| d.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "db")).count()).unwrap_or(0)
}

fn listed(data: &Path) -> Option<Vec<String>> {
    std::fs::read_to_string(data.join("automated.json")).ok().and_then(|s| serde_json::from_str(&s).ok())
}

#[test]
fn a_data_folder_from_before_the_list_is_scanned_once() {
    let (base, data, repo) = setup("scan", true);
    let _d = start(&data);
    let deadline = Instant::now() + Duration::from_secs(20);
    while listed(&data).is_none() {
        assert!(Instant::now() < deadline, "automated.json never written");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(listed(&data), Some(vec![repo.to_string_lossy().into_owned()]));
    assert_eq!(opened(&data), 1, "the repository with automations is opened so they run");
    drop(_d);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn recent_repositories_without_known_automations_stay_closed() {
    let (base, data, _repo) = setup("lazy", true);
    std::fs::write(data.join("automated.json"), "[]").expect("list");
    let _d = start(&data);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(opened(&data), 0, "launch reads no recent repository");
    assert_eq!(listed(&data), Some(Vec::new()));
    drop(_d);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_known_repository_that_dropped_its_automations_leaves_the_list() {
    let (base, data, repo) = setup("dropped", false);
    std::fs::write(data.join("automated.json"), serde_json::json!([repo.to_string_lossy()]).to_string()).expect("list");
    let _d = start(&data);
    let deadline = Instant::now() + Duration::from_secs(20);
    while listed(&data) != Some(Vec::new()) {
        assert!(Instant::now() < deadline, "the repository stayed listed");
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(_d);
    let _ = std::fs::remove_dir_all(base);
}
