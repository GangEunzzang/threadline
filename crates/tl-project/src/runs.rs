use base64::Engine;
use std::fs;
use std::path::{Path, PathBuf};
use tl_core::evidence::{inside_run, parse_manifest, Manifest, MapRun, Pixels};
use tl_core::ports::{MapRuns, PortError, PortResult};
use tl_core::storage::{is_video, RunDisk};
use tl_core::t;

/// Map runs as folders in the repository's `.threadline/runs/`, which Threadline keeps out of git.
pub struct LocalRuns;

const RECORD: &str = "run.json";
const MAX_TEXT: usize = 200_000;

fn root(repo: &Path) -> PathBuf {
    repo.join(".threadline").join("runs")
}

fn safe_id(id: &str) -> PortResult<&str> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        Ok(id)
    } else {
        Err(PortError(t!("That isn't a run.", "실행 기록이 아니에요.")))
    }
}

fn mime(name: &str) -> Option<&'static str> {
    match name.rsplit('.').next()?.to_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        _ => None,
    }
}

fn walk(dir: &Path, prefix: &str, d: &mut RunDisk) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        let name = format!("{prefix}{}", e.file_name().to_string_lossy());
        if meta.is_dir() {
            walk(&e.path(), &format!("{name}/"), d);
        } else {
            d.bytes += meta.len();
            if is_video(&name) {
                d.videos.push((name, meta.len()));
            }
        }
    }
}

impl MapRuns for LocalRuns {
    fn folder(&self, repo: &Path, id: &str) -> PortResult<PathBuf> {
        let dir = root(repo).join(safe_id(id)?);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|e| PortError(e.to_string()))?;
        Ok(dir)
    }

    fn save(&self, repo: &Path, run: &MapRun) -> PortResult<()> {
        let dir = root(repo).join(safe_id(&run.id)?);
        fs::create_dir_all(&dir).map_err(|e| PortError(e.to_string()))?;
        let json = serde_json::to_string_pretty(run).map_err(|e| PortError(e.to_string()))?;
        fs::write(dir.join(RECORD), json).map_err(|e| PortError(e.to_string()))
    }

    fn list(&self, repo: &Path, screen: &str) -> Vec<MapRun> {
        let mut runs = self.all(repo);
        runs.retain(|r| r.screen == screen);
        runs
    }

    fn all(&self, repo: &Path) -> Vec<MapRun> {
        let Ok(entries) = fs::read_dir(root(repo)) else { return Vec::new() };
        let mut runs: Vec<MapRun> = entries
            .flatten()
            .filter_map(|e| fs::read_to_string(e.path().join(RECORD)).ok())
            .filter_map(|text| serde_json::from_str::<MapRun>(&text).ok())
            .collect();
        runs.sort_by(|a, b| b.started_ms.cmp(&a.started_ms).then_with(|| b.id.cmp(&a.id)));
        runs
    }

    fn disk(&self, repo: &Path) -> Vec<RunDisk> {
        let Ok(entries) = fs::read_dir(root(repo)) else { return Vec::new() };
        entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| {
                let mut d = RunDisk { id: e.file_name().to_string_lossy().into_owned(), ..RunDisk::default() };
                walk(&e.path(), "", &mut d);
                d
            })
            .collect()
    }

    fn remove_file(&self, repo: &Path, id: &str, name: &str) {
        if let (Ok(id), true) = (safe_id(id), inside_run(name)) {
            let _ = fs::remove_file(root(repo).join(id).join(name));
        }
    }

    /// `stream.json`, written by `threadline live`, stands in for a stream the manifest doesn't name.
    fn manifest(&self, repo: &Path, id: &str) -> Option<Manifest> {
        let dir = root(repo).join(safe_id(id).ok()?);
        let written = fs::read_to_string(dir.join("manifest.json")).ok().and_then(|t| parse_manifest(&t));
        let stream = fs::read_to_string(dir.join("stream.json")).ok().and_then(|t| parse_manifest(&format!("{{\"stream\":{t}}}"))).and_then(|m| m.stream);
        match (written, stream) {
            (Some(m), Some(s)) if m.stream.is_none() => Some(Manifest { stream: Some(s), ..m }),
            (None, Some(s)) => Some(Manifest { stream: Some(s), ..Manifest::default() }),
            (m, _) => m,
        }
    }

    fn file(&self, repo: &Path, id: &str, name: &str) -> PortResult<String> {
        if !inside_run(name) {
            return Err(PortError(t!("Only files from the run can be opened.", "실행 기록의 파일만 열 수 있어요.")));
        }
        let bytes = fs::read(root(repo).join(safe_id(id)?).join(name)).map_err(|_| PortError(t!("The run doesn't have {name}.", "실행 기록에 {name} 파일이 없어요.")))?;
        Ok(match mime(name) {
            Some(m) => format!("data:{m};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)),
            None => String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_TEXT)]).into_owned(),
        })
    }

    fn path(&self, repo: &Path, id: &str, name: &str) -> Option<PathBuf> {
        let path = root(repo).join(safe_id(id).ok()?).join(name);
        (inside_run(name) && path.is_file()).then_some(path)
    }

    fn pixels(&self, repo: &Path, id: &str, name: &str) -> Option<Pixels> {
        crate::pixels::decode(&fs::read(self.path(repo, id, name)?).ok()?)
    }

    fn same_file(&self, repo: &Path, a: (&str, &str), b: (&str, &str)) -> bool {
        match (self.path(repo, a.0, a.1), self.path(repo, b.0, b.1)) {
            (Some(x), Some(y)) => fs::read(x).ok().is_some_and(|x| fs::read(y).ok().is_some_and(|y| x == y)),
            _ => false,
        }
    }

    fn remove(&self, repo: &Path, id: &str) {
        if let Ok(id) = safe_id(id) {
            let _ = fs::remove_dir_all(root(repo).join(id));
        }
    }

    fn export(&self, path: &Path, html: &str) -> PortResult<()> {
        fs::write(path, html).map_err(|e| PortError(e.to_string()))
    }

    fn device_stream(&self, device: &str) -> Option<tl_core::evidence::LiveStream> {
        crate::device_video::stream(device)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_runs_and_their_files_in_the_repo() {
        let repo = std::env::temp_dir().join(format!("tl-runs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&repo);
        let runs = LocalRuns;
        let dir = runs.folder(&repo, "r1").expect("folder");
        assert!(dir.ends_with(".threadline/runs/r1") && dir.is_dir());
        fs::write(dir.join("manifest.json"), r#"{"steps":[{"name":"Opens","status":"pass","screenshot":"a.png"}]}"#).expect("w");
        fs::write(dir.join("a.png"), [0x89, b'P', b'N', b'G']).expect("w");
        fs::write(dir.join("a.tree.txt"), "button Save").expect("w");
        let mut r = MapRun { id: "r1".into(), screen: "home".into(), started_ms: 10, ..MapRun::default() };
        runs.save(&repo, &r).expect("save");
        r.id = "r2".into();
        r.started_ms = 20;
        runs.save(&repo, &r).expect("save");
        runs.save(&repo, &MapRun { id: "r3".into(), screen: "other".into(), ..MapRun::default() }).expect("save");
        let listed: Vec<String> = runs.list(&repo, "home").into_iter().map(|r| r.id).collect();
        assert_eq!(listed, vec!["r2", "r1"], "newest first, one screen only");
        assert_eq!(runs.manifest(&repo, "r1").expect("manifest").steps[0].name, "Opens");
        assert_eq!(runs.manifest(&repo, "r1").and_then(|m| m.stream), None);
        fs::write(dir.join("stream.json"), r#"{"kind":"mjpeg","url":"http://127.0.0.1:5001/"}"#).expect("w");
        let m = runs.manifest(&repo, "r1").expect("manifest");
        assert_eq!((m.steps.len(), m.stream.map(|s| s.url)), (1, Some("http://127.0.0.1:5001/".to_string())));
        assert!(runs.file(&repo, "r1", "a.png").expect("png").starts_with("data:image/png;base64,"));
        assert_eq!(runs.file(&repo, "r1", "a.tree.txt").expect("tree"), "button Save");
        assert!(runs.file(&repo, "r1", "../r2/run.json").is_err());
        assert!(runs.file(&repo, "../x", "a.png").is_err());
        assert_eq!(runs.path(&repo, "r1", "a.png"), Some(dir.join("a.png")));
        assert_eq!(runs.path(&repo, "r1", "missing.png"), None);
        fs::write(dir.join("raw.mp4"), [0u8; 40]).expect("w");
        fs::create_dir_all(dir.join("clips")).expect("dir");
        fs::write(dir.join("clips/run.mp4"), [0u8; 10]).expect("w");
        let d = runs.disk(&repo).into_iter().find(|d| d.id == "r1").expect("disk");
        let mut videos = d.videos.clone();
        videos.sort();
        assert_eq!(videos, vec![("clips/run.mp4".to_string(), 10), ("raw.mp4".to_string(), 40)]);
        assert!(d.bytes > 50);
        runs.remove_file(&repo, "r1", "raw.mp4");
        runs.remove_file(&repo, "r1", "../r2/run.json");
        assert!(!dir.join("raw.mp4").exists() && root(&repo).join("r2/run.json").exists());
        assert_eq!(runs.all(&repo).len(), 3);
        runs.remove(&repo, "r1");
        assert_eq!(runs.list(&repo, "home").len(), 1);
        let _ = fs::remove_dir_all(&repo);
    }
}
