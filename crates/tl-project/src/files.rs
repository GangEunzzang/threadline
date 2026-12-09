use base64::Engine;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::files::{self, ChangedPath, FileContent, FileKind, FileStatus, FileWrite};
use tl_core::ports::{PortError, PortResult, WorkFiles};
use tl_core::t;

const FRESH: Duration = Duration::from_secs(2);
const WALK_LIMIT: usize = 200_000;

type ChangeKey = (PathBuf, Option<String>);
type Changes = Arc<Mutex<HashMap<ChangeKey, (Instant, Vec<ChangedPath>)>>>;
type Index = Arc<Mutex<HashMap<PathBuf, (Instant, Arc<Vec<String>>)>>>;

/// Files on disk. The per-folder index is kept, and rebuilt in the background once it is a few seconds old, so quick open stays fast on large repositories.
#[derive(Default)]
pub struct LocalFiles {
    cache: Index,
    refreshing: Arc<Mutex<std::collections::HashSet<PathBuf>>>,
    changed: Changes,
    refreshing_changes: Arc<Mutex<std::collections::HashSet<ChangeKey>>>,
}

fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new("git").args(args).current_dir(root).output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn split_z(bytes: &[u8]) -> impl Iterator<Item = String> + '_ {
    bytes.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned())
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if out.len() >= WALK_LIMIT {
            return;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if matches!(name.as_str(), ".git" | "node_modules" | "target" | ".threadline") {
            continue;
        }
        match entry.file_type() {
            Ok(t) if t.is_dir() => walk(root, &path, out),
            Ok(_) => {
                if let Ok(rel) = path.strip_prefix(root) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
            Err(_) => {}
        }
    }
}

fn list_files(root: &Path) -> Vec<String> {
    let mut list: Vec<String> = match git(root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]) {
        Some(out) => {
            let deleted: std::collections::HashSet<String> = git(root, &["ls-files", "-z", "--deleted"]).map(|d| split_z(&d).collect()).unwrap_or_default();
            split_z(&out).filter(|p| !deleted.contains(p)).collect()
        }
        None => {
            let mut out = Vec::new();
            walk(root, root, &mut out);
            out
        }
    };
    list.sort_unstable();
    list.dedup();
    list
}

fn changed_files(root: &Path, base: Option<&str>) -> Vec<ChangedPath> {
    let mut out: Vec<ChangedPath> = Vec::new();
    if let Some(diff) = git(root, &["diff", "--no-renames", "--name-status", "-z", base.unwrap_or("HEAD"), "--"]) {
        let parts: Vec<String> = split_z(&diff).collect();
        for pair in parts.chunks(2) {
            if let [status, path] = pair {
                let status = match status.chars().next() {
                    Some('A') => FileStatus::Added,
                    Some('D') => FileStatus::Deleted,
                    _ => FileStatus::Modified,
                };
                out.push(ChangedPath { path: path.clone(), status });
            }
        }
    }
    if let Some(untracked) = git(root, &["ls-files", "-z", "--others", "--exclude-standard"]) {
        out.extend(split_z(&untracked).map(|path| ChangedPath { path, status: FileStatus::Added }));
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out.dedup_by(|a, b| a.path == b.path);
    out
}

fn not_found(path: &str) -> PortError {
    PortError(t!("{path} wasn't found.", "{path} 파일을 찾지 못했어요."))
}

fn resolve(root: &Path, path: &str) -> PortResult<PathBuf> {
    let path = path.trim_start_matches("./");
    if !files::safe_path(path) {
        return Err(PortError(t!("That path is outside the folder.", "폴더 밖의 경로예요.")));
    }
    let file = root.join(path);
    let real = file.canonicalize().map_err(|_| not_found(path))?;
    let base = root.canonicalize().map_err(|e| PortError(e.to_string()))?;
    if !real.starts_with(&base) {
        return Err(PortError(t!("That path is outside the folder.", "폴더 밖의 경로예요.")));
    }
    Ok(file)
}

impl LocalFiles {
    fn rebuild(&self, root: &Path) -> Arc<Vec<String>> {
        let list = Arc::new(list_files(root));
        if let Ok(mut c) = self.cache.lock() {
            c.insert(root.to_path_buf(), (Instant::now(), list.clone()));
        }
        list
    }

    /// Serves the last index right away and rebuilds it in the background, so typing in quick open never waits on git.
    fn refresh_later(&self, root: &Path) {
        if !self.refreshing.lock().is_ok_and(|mut busy| busy.insert(root.to_path_buf())) {
            return;
        }
        let (root, cache, refreshing) = (root.to_path_buf(), self.cache.clone(), self.refreshing.clone());
        std::thread::spawn(move || {
            let list = Arc::new(list_files(&root));
            if let Ok(mut c) = cache.lock() {
                c.insert(root.clone(), (Instant::now(), list));
            }
            if let Ok(mut busy) = refreshing.lock() {
                busy.remove(&root);
            }
        });
    }

    fn forget(&self, root: &Path) {
        if let Ok(mut c) = self.cache.lock() {
            c.remove(root);
        }
        if let Ok(mut c) = self.changed.lock() {
            c.retain(|(r, _), _| r != root);
        }
    }
}

impl WorkFiles for LocalFiles {
    fn is_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn index(&self, root: &Path) -> PortResult<Arc<Vec<String>>> {
        if !root.is_dir() {
            return Err(PortError(t!("The folder {path} is missing.", "{path} 폴더가 없어요.", path = root.display())));
        }
        let cached = self.cache.lock().ok().and_then(|c| c.get(root).cloned());
        match cached {
            Some((at, list)) if at.elapsed() < FRESH => Ok(list),
            Some((_, list)) => {
                self.refresh_later(root);
                Ok(list)
            }
            None => Ok(self.rebuild(root)),
        }
    }

    fn changes(&self, root: &Path, base: Option<&str>) -> Vec<ChangedPath> {
        let key = (root.to_path_buf(), base.map(str::to_string));
        let cached = self.changed.lock().ok().and_then(|c| c.get(&key).cloned());
        match cached {
            Some((at, list)) if at.elapsed() < FRESH => list,
            Some((_, list)) => {
                if self.refreshing_changes.lock().is_ok_and(|mut busy| busy.insert(key.clone())) {
                    let (changed, busy) = (self.changed.clone(), self.refreshing_changes.clone());
                    std::thread::spawn(move || {
                        let list = changed_files(&key.0, key.1.as_deref());
                        if let Ok(mut c) = changed.lock() {
                            c.insert(key.clone(), (Instant::now(), list));
                        }
                        if let Ok(mut b) = busy.lock() {
                            b.remove(&key);
                        }
                    });
                }
                list
            }
            None => {
                let list = changed_files(root, base);
                if let Ok(mut c) = self.changed.lock() {
                    c.insert(key, (Instant::now(), list.clone()));
                }
                list
            }
        }
    }

    fn read(&self, root: &Path, path: &str) -> PortResult<FileContent> {
        let file = resolve(root, path)?;
        let meta = fs::metadata(&file).map_err(|_| not_found(path))?;
        if meta.is_dir() {
            return Err(PortError(t!("{path} is a folder.", "{path}는 폴더예요.")));
        }
        let size = meta.len();
        let mut head = vec![0u8; 8192.min(size as usize)];
        fs::File::open(&file).and_then(|mut f| f.read_exact(&mut head)).map_err(|e| PortError(e.to_string()))?;
        let kind = files::kind_of(path, &head);
        let base = FileContent { path: path.to_string(), kind, body: None, size, version: String::new(), read_only: true, truncated: false, pages: None };
        match kind {
            FileKind::Binary => Ok(base),
            FileKind::Image | FileKind::Pdf if size > files::PREVIEW_LIMIT => Ok(FileContent { truncated: true, ..base }),
            FileKind::Image | FileKind::Pdf => {
                let bytes = fs::read(&file).map_err(|e| PortError(e.to_string()))?;
                let mime = if kind == FileKind::Pdf { "application/pdf" } else { files::image_mime(path) };
                let pages = if kind == FileKind::Pdf { files::pdf_pages(&bytes) } else { None };
                let body = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes));
                Ok(FileContent { body: Some(body), version: files::version_of(&bytes), pages, ..base })
            }
            FileKind::Text => {
                let truncated = size > files::TEXT_LIMIT;
                let bytes = if truncated {
                    let mut buf = vec![0u8; files::TEXT_LIMIT as usize];
                    fs::File::open(&file).and_then(|mut f| f.read_exact(&mut buf)).map_err(|e| PortError(e.to_string()))?;
                    buf
                } else {
                    fs::read(&file).map_err(|e| PortError(e.to_string()))?
                };
                let version = files::version_of(&bytes);
                let body = String::from_utf8_lossy(&bytes).into_owned();
                Ok(FileContent { body: Some(body), version, read_only: size > files::EDIT_LIMIT, truncated, ..base })
            }
        }
    }

    fn write(&self, root: &Path, path: &str, text: &str, version: &str) -> PortResult<FileWrite> {
        let file = resolve(root, path)?;
        let current = fs::read(&file).map_err(|_| not_found(path))?;
        let now = files::version_of(&current);
        if now != version {
            return Ok(FileWrite::Conflict { version: now, body: String::from_utf8_lossy(&current).into_owned() });
        }
        fs::write(&file, text).map_err(|e| PortError(e.to_string()))?;
        self.forget(root);
        Ok(FileWrite::Saved { version: files::version_of(text.as_bytes()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tl-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("src")).expect("dirs");
        let run = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&d).output().expect("git").status.success());
        run(&["init", "-q"]);
        run(&["config", "user.email", "t@t"]);
        run(&["config", "user.name", "t"]);
        fs::write(d.join(".gitignore"), "dist/\n").expect("write");
        fs::write(d.join("src/a.ts"), "one\n").expect("write");
        fs::write(d.join("README.md"), "# hi\n").expect("write");
        run(&["add", "-A"]);
        run(&["commit", "-qm", "init"]);
        d
    }

    #[test]
    fn indexes_without_ignored_files_and_reports_changes() {
        let d = repo("index");
        fs::create_dir_all(d.join("dist")).expect("dir");
        fs::write(d.join("dist/out.js"), "x").expect("write");
        fs::write(d.join("src/new.ts"), "new").expect("write");
        fs::write(d.join("src/a.ts"), "two\n").expect("write");
        let files = LocalFiles::default();
        let index = files.index(&d).expect("index");
        assert_eq!(index.as_slice(), &[".gitignore", "README.md", "src/a.ts", "src/new.ts"]);
        let changes = files.changes(&d, None);
        assert_eq!(changes, vec![ChangedPath { path: "src/a.ts".into(), status: FileStatus::Modified }, ChangedPath { path: "src/new.ts".into(), status: FileStatus::Added }]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn saves_only_over_the_version_it_read() {
        let d = repo("write");
        let files = LocalFiles::default();
        let read = files.read(&d, "src/a.ts").expect("read");
        assert_eq!((read.kind, read.body.as_deref(), read.read_only), (FileKind::Text, Some("one\n"), false));
        let saved = files.write(&d, "src/a.ts", "mine\n", &read.version).expect("write");
        assert!(matches!(saved, FileWrite::Saved { .. }));
        fs::write(d.join("src/a.ts"), "agent\n").expect("agent edit");
        let FileWrite::Saved { version } = saved else { unreachable!() };
        let again = files.write(&d, "src/a.ts", "mine again\n", &version).expect("write");
        assert!(matches!(again, FileWrite::Conflict { ref body, .. } if body == "agent\n"));
        assert_eq!(fs::read_to_string(d.join("src/a.ts")).expect("read"), "agent\n");
        assert!(files.read(&d, "../etc/passwd").is_err());
        let _ = fs::remove_dir_all(&d);
    }
}
