use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_real_daemon_panic_leaves_a_report() {
    let data = std::env::temp_dir().join(format!("tl-daemon-panic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let mut child = Command::new(env!("CARGO_BIN_EXE_threadline-daemon"))
        .env("THREADLINE_DATA_DIR", &data)
        .env("THREADLINE_CRASH_TEST", "daemon-panic")
        .env("THREADLINE_PATH_READY", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("starts the daemon");
    let folder = data.join("logs").join("crashes");
    let deadline = Instant::now() + Duration::from_secs(20);
    let report = loop {
        let found = std::fs::read_dir(&folder).ok().and_then(|it| it.flatten().map(|e| e.path()).find(|p| p.to_string_lossy().ends_with("-daemon.json")));
        if let Some(text) = found.and_then(|p| std::fs::read_to_string(p).ok()).filter(|t| serde_json::from_str::<serde_json::Value>(t).is_ok()) {
            break text;
        }
        assert!(Instant::now() < deadline, "no crash report was written");
        std::thread::sleep(Duration::from_millis(100));
    };
    let record: serde_json::Value = serde_json::from_str(&report).expect("json");
    assert_eq!(record["source"], "daemon");
    assert_eq!(record["kind"], "panic");
    assert!(record["message"].as_str().unwrap_or_default().contains("crash test: daemon panic"));
    assert!(!record["details"].as_str().unwrap_or_default().is_empty(), "has a backtrace");
    let log = data.join("logs").join("daemon.log");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !std::fs::read_to_string(&log).unwrap_or_default().contains("crash test: daemon panic") {
        assert!(Instant::now() < deadline, "daemon.log never got the panic");
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&data);
}
