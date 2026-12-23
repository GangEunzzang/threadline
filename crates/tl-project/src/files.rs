use base64::Engine;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::files::{self, ChangedPath, FileContent, FileKind, FileStatus, FileTrashed, FileWrite};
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

/// A path that doesn't exist yet, inside `root`, under a folder that does.
fn resolve_new(root: &Path, path: &str) -> PortResult<PathBuf> {
    let path = path.trim_start_matches("./").trim_end_matches('/');
    let outside = || PortError(t!("That path is outside the folder.", "폴더 밖의 경로예요."));
    if !files::safe_path(path) || !path.rsplit('/').next().is_some_and(files::valid_name) {
        return Err(outside());
    }
    let file = root.join(path);
    let parent = file.parent().ok_or_else(outside)?;
    let real = parent.canonicalize().map_err(|_| not_found(path))?;
    if !real.starts_with(root.canonicalize().map_err(|e| PortError(e.to_string()))?) {
        return Err(outside());
    }
    if file.symlink_metadata().is_ok() {
        return Err(PortError(t!("{path} already exists.", "{path}이(가) 이미 있어요.")));
    }
    Ok(file)
}

/// A viewer-ready copy of bytes that aren't on disk, such as an older version of the file.
fn from_bytes(path: &str, bytes: &[u8]) -> FileContent {
    let kind = files::kind_of(path, &bytes[..bytes.len().min(8192)]);
    let size = bytes.len() as u64;
    let version = files::version_of(bytes);
    let base = FileContent { path: path.to_string(), kind, body: None, size, version, read_only: true, truncated: false, pages: None };
    match kind {
        FileKind::Binary => base,
        FileKind::Image | FileKind::Pdf if size > files::PREVIEW_LIMIT => FileContent { truncated: true, ..base },
        FileKind::Image | FileKind::Pdf => {
            let mime = if kind == FileKind::Pdf { "application/pdf" } else { files::image_mime(path) };
            let pages = if kind == FileKind::Pdf { files::pdf_pages(bytes) } else { None };
            FileContent { body: Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))), pages, ..base }
        }
        FileKind::Text => {
            let truncated = size > files::TEXT_LIMIT;
            let end = if truncated { files::TEXT_LIMIT as usize } else { bytes.len() };
            FileContent { body: Some(String::from_utf8_lossy(&bytes[..end]).into_owned()), truncated, ..base }
        }
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Copies a file or a folder tree; links inside are skipped rather than followed.
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.is_dir() {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)?.flatten() {
            if e.file_type().is_ok_and(|t| !t.is_symlink()) {
                copy_all(&e.path(), &to.join(e.file_name()))?;
            }
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

const TRASH_KEEP: Duration = Duration::from_secs(60 * 60);

fn purge_old(bin: &Path) {
    let Ok(entries) = fs::read_dir(bin) else { return };
    for e in entries.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > TRASH_KEEP);
        if old {
            let _ = fs::remove_dir_all(e.path());
        }
    }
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
            return Err(PortError(t!("{path} is a folder.", "{path}은(는) 폴더예요.")));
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

    fn empty_dirs(&self, root: &Path, dir: &str) -> Vec<String> {
        let Ok(folder) = (if dir.is_empty() { Ok(root.to_path_buf()) } else { resolve(root, dir) }) else { return Vec::new() };
        let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
        entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| fs::read_dir(e.path()).is_ok_and(|mut d| d.next().is_none()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n != ".git" && n != ".threadline")
            .collect()
    }

    fn create(&self, root: &Path, path: &str, dir: bool) -> PortResult<()> {
        let file = resolve_new(root, path)?;
        let made = if dir { fs::create_dir(&file) } else { fs::OpenOptions::new().write(true).create_new(true).open(&file).map(|_| ()) };
        made.map_err(|e| PortError(e.to_string()))?;
        self.forget(root);
        Ok(())
    }

    fn rename(&self, root: &Path, from: &str, to: &str) -> PortResult<()> {
        let source = resolve(root, from)?;
        let target = resolve_new(root, to)?;
        fs::rename(&source, &target).map_err(|e| PortError(e.to_string()))?;
        self.forget(root);
        Ok(())
    }

    fn trash(&self, root: &Path, path: &str, bin: &Path) -> PortResult<FileTrashed> {
        let source = resolve(root, path)?;
        if source.canonicalize().ok() == root.canonicalize().ok() {
            return Err(PortError(t!("The feature folder itself can't be deleted here.", "기능 폴더 자체는 여기서 지울 수 없어요.")));
        }
        purge_old(bin);
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let at_ms = now_ms();
        let token = format!("{at_ms}-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let dir = source.is_dir();
        let slot = bin.join(&token);
        let err = |e: std::io::Error| PortError(e.to_string());
        fs::create_dir_all(&slot).map_err(err)?;
        fs::write(slot.join("path"), format!("{}\n{}", root.display(), path)).map_err(err)?;
        fs::rename(&source, slot.join("item")).map_err(err)?;
        self.forget(root);
        Ok(FileTrashed { token, path: path.to_string(), dir, at_ms })
    }

    fn trashed(&self, root: &Path, bin: &Path) -> Vec<FileTrashed> {
        purge_old(bin);
        let Ok(entries) = fs::read_dir(bin) else { return Vec::new() };
        let mut out: Vec<FileTrashed> = entries
            .flatten()
            .filter_map(|e| {
                let token = e.file_name().to_string_lossy().into_owned();
                let meta = fs::read_to_string(e.path().join("path")).ok()?;
                let (from_root, path) = meta.split_once('\n')?;
                let item = fs::symlink_metadata(e.path().join("item")).ok()?;
                let at_ms = token.split('-').next().and_then(|t| t.parse().ok()).unwrap_or(0);
                (Path::new(from_root) == root).then(|| FileTrashed { token, path: path.to_string(), dir: item.is_dir(), at_ms })
            })
            .collect();
        out.sort_by_key(|t| std::cmp::Reverse((t.at_ms, t.token.rsplit('-').next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0))));
        out
    }

    fn import(&self, root: &Path, sources: &[PathBuf], dir: &str) -> PortResult<Vec<String>> {
        let folder = if dir.is_empty() { root.to_path_buf() } else { resolve(root, dir)? };
        if !folder.is_dir() {
            return Err(PortError(t!("{dir} isn't a folder.", "{dir}은(는) 폴더가 아니에요.")));
        }
        let mut added = Vec::new();
        for source in sources {
            let Some(name) = source.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if !source.exists() || source.starts_with(&folder) && source.parent() == Some(folder.as_path()) {
                continue;
            }
            let name = files::free_name(&name, &|n| folder.join(n).symlink_metadata().is_ok());
            copy_all(source, &folder.join(&name)).map_err(|e| PortError(e.to_string()))?;
            added.push(if dir.is_empty() { name } else { format!("{dir}/{name}") });
        }
        self.forget(root);
        Ok(added)
    }

    fn restore(&self, root: &Path, bin: &Path, token: &str) -> PortResult<String> {
        let gone = || PortError(t!("That delete can't be undone anymore.", "이제 되돌릴 수 없어요."));
        if !files::valid_name(token) {
            return Err(gone());
        }
        let slot = bin.join(token);
        let meta = fs::read_to_string(slot.join("path")).map_err(|_| gone())?;
        let (from_root, path) = meta.split_once('\n').ok_or_else(gone)?;
        if Path::new(from_root) != root {
            return Err(gone());
        }
        let target = resolve_new(root, path)?;
        fs::rename(slot.join("item"), &target).map_err(|e| PortError(e.to_string()))?;
        let _ = fs::remove_dir_all(&slot);
        self.forget(root);
        Ok(path.to_string())
    }

    fn read_base(&self, root: &Path, base: Option<&str>, path: &str) -> PortResult<Option<FileContent>> {
        if !files::safe_path(path) {
            return Err(not_found(path));
        }
        Ok(git(root, &["show", &format!("{}:{path}", base.unwrap_or("HEAD"))]).map(|bytes| from_bytes(path, &bytes)))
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

    #[test]
    fn creates_renames_trashes_and_restores() {
        let d = repo("ops");
        let bin = d.join(".threadline/trash");
        let files = LocalFiles::default();
        files.create(&d, "src/new", true).expect("folder");
        assert_eq!(files.empty_dirs(&d, "src"), vec!["new".to_string()]);
        files.create(&d, "src/new/b.ts", false).expect("file");
        assert!(files.create(&d, "src/new/b.ts", false).is_err(), "never replaces a file");
        assert!(files.create(&d, "../escape.ts", false).is_err());
        files.rename(&d, "src/new/b.ts", "src/new/c.ts").expect("rename");
        assert!(d.join("src/new/c.ts").is_file() && !d.join("src/new/b.ts").exists());
        assert!(files.rename(&d, "src/a.ts", "README.md").is_err(), "never renames over a file");

        let token = files.trash(&d, "src/new", &bin).expect("trash").token;
        let first = files.trash(&d, "README.md", &bin).expect("trash");
        let listed: Vec<(String, bool)> = files.trashed(&d, &bin).into_iter().map(|t| (t.path, t.dir)).collect();
        assert_eq!(listed, vec![("README.md".into(), false), ("src/new".into(), true)], "newest first");
        assert!(files.trashed(&d.join("src"), &bin).is_empty(), "only what came from this folder");
        files.restore(&d, &bin, &first.token).expect("restores an earlier delete too");
        assert!(!d.join("src/new").exists());
        assert!(!files.index(&d).expect("index").iter().any(|p| p.starts_with("src/new")));
        assert_eq!(files.restore(&d, &bin, &token).expect("restore"), "src/new");
        assert!(d.join("src/new/c.ts").is_file());
        assert!(files.restore(&d, &bin, &token).is_err(), "only once");
        assert!(files.restore(&d, &bin, "../x").is_err());

        let outside = std::env::temp_dir().join(format!("tl-files-drop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&outside);
        fs::create_dir_all(outside.join("pics")).expect("dirs");
        fs::write(outside.join("pics/a.png"), "png").expect("write");
        fs::write(outside.join("notes.md"), "n").expect("write");
        let added = files.import(&d, &[outside.join("pics"), outside.join("notes.md")], "src").expect("import");
        assert_eq!(added, vec!["src/pics".to_string(), "src/notes.md".into()]);
        assert_eq!(files.import(&d, &[outside.join("notes.md")], "src").expect("again"), vec!["src/notes 2.md".to_string()]);
        assert!(d.join("src/pics/a.png").is_file() && outside.join("notes.md").is_file(), "copies, never moves");
        let _ = fs::remove_dir_all(&outside);

        fs::write(d.join("src/a.ts"), "two\n").expect("edit");
        let before = files.read_base(&d, None, "src/a.ts").expect("base").expect("exists at HEAD");
        assert_eq!(before.body.as_deref(), Some("one\n"));
        assert!(files.read_base(&d, None, "src/new/c.ts").expect("base").is_none());
        let _ = fs::remove_dir_all(&d);
    }
}
