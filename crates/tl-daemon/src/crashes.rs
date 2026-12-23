use std::path::{Path, PathBuf};
use tl_core::crash::{self, CrashKind, CrashList, CrashRecord, CrashSource};

const KEEP: usize = 50;

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs").join("crashes")
}

fn os() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Called from the panic hook, so it stays synchronous and ignores its own errors.
pub fn write(data_dir: &Path, source: CrashSource, kind: CrashKind, message: String, details: String) {
    let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let record = CrashRecord { source, kind, at_ms, version: tl_core::VERSION.into(), os: os(), message, details };
    let folder = dir(data_dir);
    if std::fs::create_dir_all(&folder).is_err() {
        return;
    }
    let source = serde_json::to_value(source).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    if let Ok(json) = serde_json::to_string_pretty(&record) {
        let _ = std::fs::write(folder.join(format!("{at_ms}-{source}.json")), json);
    }
    prune(&folder);
}

fn stamp(path: &Path) -> i64 {
    path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.split('-').next()).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|it| it.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    out.sort_by_key(|p| std::cmp::Reverse(stamp(p)));
    out
}

fn prune(folder: &Path) {
    for old in files(folder).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(old);
    }
}

fn home() -> Option<String> {
    std::env::var("HOME").ok().filter(|h| !h.is_empty())
}

pub fn list(data_dir: &Path, repos: &[String]) -> CrashList {
    let home = home();
    let can_send = !crash::do_not_track(std::env::var("DO_NOT_TRACK").ok().as_deref());
    let reports = files(&dir(data_dir))
        .into_iter()
        .filter_map(|path| {
            let id = path.file_stem()?.to_str()?.to_string();
            let record: CrashRecord = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
            Some(crash::report(&id, &record, home.as_deref(), repos, can_send))
        })
        .collect();
    let folder = dir(data_dir).to_string_lossy().into_owned();
    let folder = match &home {
        Some(h) => folder.replacen(h.as_str(), "~", 1),
        None => folder,
    };
    CrashList { reports, folder, can_send }
}

pub fn delete(data_dir: &Path, id: &str) -> Result<(), String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("bad crash report id".into());
    }
    match std::fs::remove_file(dir(data_dir).join(format!("{id}.json"))) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub fn clear(data_dir: &Path) -> Result<(), String> {
    for path in files(&dir(data_dir)) {
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_lists_and_deletes_reports() {
        let data = std::env::temp_dir().join(format!("tl-crash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        write(&data, CrashSource::Daemon, CrashKind::Panic, "boom in my-shop".into(), "frame".into());
        let found = list(&data, &["my-shop".into()]);
        assert_eq!(found.reports.len(), 1);
        let report = &found.reports[0];
        assert_eq!(report.title, "Crash: boom in <repo>");
        assert!(report.id.ends_with("-daemon"));
        delete(&data, &report.id).expect("deletes");
        assert!(list(&data, &[]).reports.is_empty());
        assert!(delete(&data, "../x").is_err());
        write(&data, CrashSource::Daemon, CrashKind::Panic, "one".into(), String::new());
        std::fs::write(dir(&data).join("notes.txt"), "kept").expect("writes");
        clear(&data).expect("clears");
        assert!(list(&data, &[]).reports.is_empty());
        assert!(dir(&data).join("notes.txt").exists());
        let _ = std::fs::remove_dir_all(&data);
    }
}
