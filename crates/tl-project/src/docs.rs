use base64::Engine;
use std::fs;
use std::path::Path;
use tl_core::doc_index::{Commit, DocIndex};
use tl_core::docs::{is_doc, is_markdown, safe_path, title_with, DocEntry};
use std::sync::Arc;
use tl_core::ports::{DocFiles, PortError, PortResult, Records};
use tl_core::{t, ScanScope};

const MAX_DOCS: usize = 2_000;
const MAX_TEXT: u64 = 2 * 1024 * 1024;
const MAX_DATED: usize = 200;
const MAX_SEARCHED: usize = 20_000;
/// Rule files, after everything that isn't one is dropped: a big repository must not push them out.
const MAX_RULE_FILES: usize = 20_000;
const MAX_SOURCE: u64 = 512 * 1024;
const WORKERS: usize = 8;
const SOURCE_EXT: &[&str] = &["py", "ts", "tsx", "js", "jsx", "mjs", "cjs", "go", "rs", "java", "kt", "kts", "rb", "php", "cs", "swift", "scala", "vue", "svelte", "dart", "ex", "exs"];
const MAX_IMAGE: u64 = 10 * 1024 * 1024;

pub struct LocalDocs {
    records: Arc<dyn Records>,
}

/// Replaces a file in one step: the text goes to a file beside it, which then takes its name. Whoever reads meanwhile gets the
/// old text or the new, never an empty or half-written file, which a reader would take for "no index" or "an empty doc".
fn write_whole(file: &Path, text: &str) -> std::io::Result<()> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    // A link stays a link: its target is written, not the link swapped for a file.
    if fs::symlink_metadata(file).is_ok_and(|m| m.file_type().is_symlink()) {
        return fs::write(file, text);
    }
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = file.with_file_name(format!(".{name}.{}.{}.tmp", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let done = fs::write(&tmp, text).and_then(|()| {
        if let Ok(meta) = fs::metadata(file) {
            let _ = fs::set_permissions(&tmp, meta.permissions());
        }
        fs::rename(&tmp, file)
    });
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

impl LocalDocs {
    pub fn new(records: Arc<dyn Records>) -> Self {
        Self { records }
    }

    /// A doc's file, with `threadline/…` ones looked up where the record is kept.
    fn at(&self, root: &Path, path: &str) -> std::path::PathBuf {
        if tl_core::external::is_external_path(path) {
            let kept_here = self.records.private_root(root).join(path);
            if kept_here.is_file() {
                return kept_here;
            }
        }
        if tl_core::record::is_record_path(path) { self.records.path(root, path) } else { root.join(path) }
    }

    /// Notion pages read in as docs. They stay on this Mac unless the person keeps them in the repository.
    fn notion_docs(&self, root: &Path) -> Vec<DocEntry> {
        let mut out: Vec<DocEntry> = Vec::new();
        for (name, dir) in tl_core::external::DIRS.into_iter().flat_map(|d| [(d, self.records.private_root(root).join(d)), (d, self.records.path(root, d))]) {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let file = entry.path();
                let rel = format!("{name}/{}", entry.file_name().to_string_lossy());
                if !tl_core::external::is_external_path(&rel) || out.iter().any(|d| d.path == rel) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&file) else { continue };
                let changed_ms = fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                out.push(DocEntry { title: title_with(&rel, &text, None), path: rel, changed_ms, ..DocEntry::default() });
            }
        }
        out
    }

    /// The index entries of Notion pages kept on this Mac only, which never go into the repository's `docs.json`.
    fn notion_index(&self, root: &Path) -> std::path::PathBuf {
        self.records.private_root(root).join(tl_core::notion::DIR).join("index.json")
    }

    fn kept_here(&self, root: &Path, path: &str) -> bool {
        tl_core::external::is_external_path(path) && !root.join(path).is_file()
    }
}

impl Default for LocalDocs {
    fn default() -> Self {
        Self::new(tl_core::ports::in_repo())
    }
}

fn image_type(path: &str) -> Option<&'static str> {
    match path.rsplit('.').next()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

const COMMITS_LOOKED_AT: &str = "400";
const INDEX: &str = "threadline/docs.json";
const MAP_CHANGELOG: &str = "threadline/map-changelog.md";
const MAX_CONFIG: u64 = 512 * 1024;

/// The name a README with no heading of its own goes by: its package's name, else its folder's.
fn fallback_name(root: &Path, rel: &str) -> Option<String> {
    let dir = match rel.rsplit_once('/') {
        Some((d, _)) => root.join(d),
        None => root.to_path_buf(),
    };
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned());
    if let Some(name) = fs::read_to_string(dir.join("package.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v.get("name").and_then(|n| n.as_str()).map(String::from)) {
        // Monorepo roots often call themselves `@scope/root` or `monorepo`; the folder says more.
        let bare = name.rsplit('/').next().unwrap_or(&name);
        if !["root", "monorepo", "workspace"].contains(&bare) {
            return Some(name);
        }
        return folder;
    }
    if let Some(name) = fs::read_to_string(dir.join("Cargo.toml")).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("name").map(|r| r.trim_start().trim_start_matches('=').trim().trim_matches('"').to_string()))) {
        return Some(name);
    }
    folder
}

type CommitTimes = (std::collections::HashMap<String, i64>, std::collections::HashSet<String>);

fn git_out(root: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git").args(["-c", "core.quotepath=off"]).args(args).current_dir(root).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

type LogCache = std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, (String, std::sync::Arc<String>)>>;

/// `git log` of the last few hundred commits with their files, kept per checkout until HEAD moves: Docs reads it on every refresh.
fn recent_log(root: &Path) -> Option<std::sync::Arc<String>> {
    static CACHE: std::sync::OnceLock<LogCache> = std::sync::OnceLock::new();
    let head = git_out(root, &["rev-parse", "HEAD"])?.trim().to_string();
    let cache = CACHE.get_or_init(Default::default);
    if let Some((h, log)) = cache.lock().ok()?.get(root)
        && *h == head
    {
        return Some(log.clone());
    }
    let log = std::sync::Arc::new(git_out(root, &["log", "-n", COMMITS_LOOKED_AT, "--relative", "--format=@%H%x09%ct%x09%s", "--numstat", "--no-renames"])?);
    if let Ok(mut c) = cache.lock() {
        c.insert(root.to_path_buf(), (head, log.clone()));
    }
    Some(log)
}

/// A `git log --numstat` line as lines changed and path; binary files count as a big change.
fn numstat(line: &str) -> Option<(u32, &str)> {
    let mut parts = line.splitn(3, '\t');
    let (added, removed, path) = (parts.next()?, parts.next()?, parts.next()?);
    let n = |s: &str| s.parse::<u32>().unwrap_or(100);
    (!path.is_empty()).then(|| (n(added) + n(removed), path))
}

fn dirty_paths(root: &Path) -> std::collections::HashSet<String> {
    git_out(root, &["ls-files", "-m", "-o", "--exclude-standard"]).unwrap_or_default().lines().map(String::from).collect()
}

/// Each path's newest commit time among the last few hundred commits, and the paths changed or new since, relative to `root`; None outside a git repository.
fn commit_times(root: &Path) -> Option<CommitTimes> {
    let log = recent_log(root)?;
    let dirty = dirty_paths(root);
    let mut times = std::collections::HashMap::new();
    let mut at = 0i64;
    for line in log.lines() {
        if let Some(head) = line.strip_prefix('@') {
            at = head.split('\t').nth(1).and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0) * 1000;
        } else if let Some((_, path)) = numstat(line) {
            times.entry(path.to_string()).or_insert(at);
        }
    }
    Some((times, dirty))
}

fn home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from).filter(|h| h.is_absolute())
}

fn checked(path: &str) -> PortResult<&str> {
    let path = path.trim_start_matches("./");
    if safe_path(path) {
        Ok(path)
    } else {
        Err(PortError(t!("That path is outside the repository.", "저장소 밖의 경로예요.")))
    }
}

impl DocFiles for LocalDocs {
    fn export_site(&self, root: &Path, dir: &Path, files: &[tl_core::doc_site::SiteFile], assets: &[(String, String)]) -> PortResult<u64> {
        let err = |e: std::io::Error| tl_core::ports::PortError::new(format!("{}: {e}", dir.display()));
        let mut bytes = 0u64;
        for f in files.iter().filter(|f| tl_core::docs::safe_path(&f.path)) {
            let to = dir.join(&f.path);
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent).map_err(err)?;
            }
            fs::write(&to, &f.text).map_err(err)?;
            bytes += f.text.len() as u64;
        }
        for (from, to) in assets.iter().filter(|(from, to)| tl_core::docs::safe_path(from) && tl_core::docs::safe_path(to)) {
            let (source, target) = (self.at(root, from), dir.join(to));
            if !source.is_file() {
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(err)?;
            }
            bytes += fs::copy(&source, &target).map_err(err)?;
        }
        Ok(bytes)
    }

    fn list(&self, root: &Path, scope: &ScanScope) -> Vec<DocEntry> {
        let mut files = Vec::new();
        crate::walk_files(root, 10, &mut files);
        for dir in tl_core::rules::RULE_DIRS {
            crate::walk_files(&root.join(dir), 4, &mut files);
        }
        let committed = commit_times(root);
        let mut docs: Vec<DocEntry> = files
            .iter()
            .filter_map(|f| f.strip_prefix(root).ok().map(|r| (f, r.to_string_lossy().replace('\\', "/"))))
            .filter(|(_, rel)| is_doc(rel, scope))
            .take(MAX_DOCS)
            .map(|(f, rel)| {
                let text = fs::metadata(f).ok().filter(|m| m.len() <= MAX_TEXT).and_then(|_| fs::read_to_string(f).ok()).unwrap_or_default();
                let modified = || fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                let changed_ms = match &committed {
                    Some((_, dirty)) if dirty.contains(&rel) => modified(),
                    Some((times, _)) => times.get(&rel).copied(),
                    None => modified(),
                };
                let readme = rel.rsplit('/').next().is_some_and(|n| n.to_ascii_lowercase().starts_with("readme."));
                let fallback = if readme { fallback_name(root, &rel) } else { None };
                DocEntry { title: title_with(&rel, &text, fallback.as_deref()), path: rel, changed_ms, ..DocEntry::default() }
            })
            .collect();
        if self.records.mode(root) == tl_core::RecordMode::Private {
            docs.retain(|d| !tl_core::record::is_record_path(&d.path));
            let mut kept: Vec<String> = vec![MAP_CHANGELOG.into()];
            kept.extend(tl_core::reference::RefPage::ALL.iter().map(|p| p.path()));
            for page in tl_core::reference::RefPage::ALL {
                let dir = page.parts_dir();
                if let Ok(entries) = fs::read_dir(self.records.path(root, &dir)) {
                    let mut parts: Vec<String> = entries.flatten().map(|e| format!("{dir}/{}", e.file_name().to_string_lossy())).filter(|p| is_markdown(p)).collect();
                    parts.sort();
                    kept.extend(parts);
                }
            }
            for rel in kept {
                let file = self.records.path(root, &rel);
                if let Ok(text) = fs::read_to_string(&file) {
                    let changed_ms = fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                    docs.push(DocEntry { title: title_with(&rel, &text, None), path: rel, changed_ms, ..DocEntry::default() });
                }
            }
        }
        for d in self.notion_docs(root) {
            if !docs.iter().any(|x| x.path == d.path) {
                docs.push(d);
            }
        }
        docs.sort_by(|a, b| a.path.cmp(&b.path));
        docs
    }

    fn read(&self, root: &Path, path: &str) -> PortResult<Option<String>> {
        let path = checked(path)?;
        if !is_markdown(path) {
            return Err(PortError(t!("Only Markdown docs can be opened here.", "여기서는 마크다운 문서만 열 수 있어요.")));
        }
        let file = self.at(root, path);
        if !file.is_file() {
            return Ok(None);
        }
        if fs::metadata(&file).map(|m| m.len()).unwrap_or(0) > MAX_TEXT {
            return Err(PortError(t!("{path} is too large to show.", "{path} 파일이 너무 커서 보여 줄 수 없어요.")));
        }
        fs::read_to_string(&file).map(Some).map_err(|e| PortError(e.to_string()))
    }

    fn write(&self, root: &Path, path: &str, text: &str) -> PortResult<()> {
        let path = checked(path)?;
        if !is_markdown(path) {
            return Err(PortError(t!("Only Markdown docs can be changed here.", "여기서는 마크다운 문서만 바꿀 수 있어요.")));
        }
        write_whole(&self.at(root, path), text).map_err(|e| PortError(e.to_string()))
    }

    fn keep_generated(&self, root: &Path, dir: &str, keep: &[String]) {
        let Ok(dir) = checked(dir) else { return };
        let Ok(entries) = fs::read_dir(self.at(root, dir)) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let rel = format!("{dir}/{name}");
            if !is_markdown(&name) || keep.contains(&rel) {
                continue;
            }
            if fs::read_to_string(entry.path()).is_ok_and(|t| tl_core::reference::is_generated(&t) && t.contains(tl_core::reference::START)) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn image(&self, root: &Path, path: &str) -> PortResult<String> {
        let path = checked(path)?;
        let kind = image_type(path).ok_or_else(|| PortError(t!("{path} isn't an image.", "{path} 파일은 이미지가 아니에요.")))?;
        let file = root.join(path);
        let size = fs::metadata(&file).map_err(|_| PortError(t!("{path} wasn't found.", "{path} 파일을 찾지 못했어요.")))?.len();
        if size > MAX_IMAGE {
            return Err(PortError(t!("{path} is too large to show.", "{path} 파일이 너무 커서 보여 줄 수 없어요.")));
        }
        let bytes = fs::read(&file).map_err(|e| PortError(e.to_string()))?;
        Ok(format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    }

    fn history(&self, root: &Path) -> (Vec<Commit>, std::collections::HashSet<String>) {
        let Some(log) = recent_log(root) else { return Default::default() };
        let mut commits: Vec<Commit> = Vec::new();
        for line in log.lines() {
            if let Some(head) = line.strip_prefix('@') {
                let mut parts = head.splitn(3, '\t');
                let sha = parts.next().unwrap_or_default();
                let subject = parts.nth(1).unwrap_or_default();
                commits.push(Commit { sha: sha.to_string(), subject: subject.to_string(), files: Vec::new(), lines: Vec::new() });
            } else if let Some((lines, path)) = numstat(line)
                && let Some(c) = commits.last_mut()
            {
                c.files.push(path.to_string());
                c.lines.push(lines);
            }
        }
        (commits, dirty_paths(root))
    }

    fn site_configs(&self, root: &Path) -> Vec<(String, String)> {
        let mut files = Vec::new();
        crate::walk_files(root, 8, &mut files);
        files
            .iter()
            .filter_map(|f| f.strip_prefix(root).ok().map(|r| (f, r.to_string_lossy().replace('\\', "/"))))
            .filter(|(_, rel)| tl_core::doc_nav::is_site_config(rel))
            .filter(|(f, _)| fs::metadata(f).is_ok_and(|m| m.len() <= MAX_CONFIG))
            .take(400)
            .filter_map(|(f, rel)| fs::read_to_string(f).ok().map(|t| (rel, t)))
            .collect()
    }

    fn stamp(&self, root: &Path, paths: &[String]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in paths.iter().map(String::as_str).chain(["threadline/map.json", "threadline/domains.json", "threadline/config.json", INDEX]) {
            let m = fs::metadata(self.at(root, p)).ok();
            (p, m.as_ref().map(|m| m.len()), m.and_then(|m| m.modified().ok())).hash(&mut h);
        }
        h.finish()
    }

    fn rule_candidates(&self, root: &Path) -> Vec<String> {
        let slashed = |p: &Path| p.to_string_lossy().replace('\\', "/");
        let is_rule = |file: &Path, base: &Path, home: bool| file.strip_prefix(base).is_ok_and(|rel| tl_core::rules::classify(&slashed(rel), home).is_some());
        let mut files = Vec::new();
        for dir in tl_core::rules::RULE_DIRS {
            crate::walk_files(&root.join(dir), 4, &mut files);
        }
        crate::walk_files(root, 6, &mut files);
        files.retain(|f| is_rule(f, root, false));
        if let Some(home) = home() {
            let mut own = Vec::new();
            for dir in [".claude", ".codex", ".gemini", ".cursor", ".agents"] {
                let base = home.join(dir);
                if let Ok(entries) = fs::read_dir(&base) {
                    own.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_file()));
                }
                for sub in ["rules", "skills", "agents", "commands", "prompts"] {
                    crate::walk_files(&base.join(sub), 3, &mut own);
                }
            }
            own.retain(|f| is_rule(f, &home, true));
            files.extend(own);
        }
        files.iter().map(|f| slashed(f)).take(MAX_RULE_FILES).collect()
    }

    fn rule_home(&self) -> Option<String> {
        home().map(|h| h.to_string_lossy().trim_end_matches('/').to_string())
    }

    fn rule_stat(&self, path: &str) -> tl_core::rules::Stat {
        match fs::metadata(path) {
            Ok(m) if m.is_dir() => tl_core::rules::Stat::Dir,
            Ok(_) => tl_core::rules::Stat::File,
            Err(_) => tl_core::rules::Stat::Missing,
        }
    }

    fn rule_read(&self, path: &str) -> Option<tl_core::rules::FileText> {
        let meta = fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= MAX_TEXT)?;
        let changed_ms = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
        fs::read_to_string(path).ok().map(|text| tl_core::rules::FileText { text, changed_ms })
    }

    fn committed_ms(&self, root: &Path, paths: &[String]) -> std::collections::HashMap<String, i64> {
        let dirty = dirty_paths(root);
        let clean: Vec<&String> = paths.iter().filter(|p| !dirty.contains(*p)).take(MAX_DATED).collect();
        let found = std::sync::Mutex::new(std::collections::HashMap::new());
        std::thread::scope(|scope| {
            for part in clean.chunks(clean.len().div_ceil(WORKERS).max(1)) {
                let found = &found;
                scope.spawn(move || {
                    for p in part {
                        let at = git_out(root, &["log", "-1", "--format=%ct", "--", p.as_str()]).and_then(|o| o.trim().parse::<i64>().ok());
                        if let (Some(at), Ok(mut f)) = (at, found.lock()) {
                            f.insert((*p).clone(), at * 1000);
                        }
                    }
                });
            }
        });
        found.into_inner().unwrap_or_default()
    }

    fn files_naming(&self, root: &Path, files: &[String], needles: &[String]) -> Vec<String> {
        if needles.is_empty() {
            return Vec::new();
        }
        let code: Vec<&String> = files.iter().filter(|f| f.rsplit_once('.').is_some_and(|(_, e)| SOURCE_EXT.contains(&e.to_ascii_lowercase().as_str()))).take(MAX_SEARCHED).collect();
        let found = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for part in code.chunks(code.len().div_ceil(WORKERS).max(1)) {
                let found = &found;
                scope.spawn(move || {
                    for f in part {
                        let file = root.join(f.as_str());
                        let small = fs::metadata(&file).is_ok_and(|m| m.len() <= MAX_SOURCE);
                        if small
                            && let Ok(text) = fs::read_to_string(&file)
                            && needles.iter().any(|n| text.contains(n.as_str()))
                            && let Ok(mut out) = found.lock()
                        {
                            out.push((*f).clone());
                        }
                    }
                });
            }
        });
        let mut out = found.into_inner().unwrap_or_default();
        out.sort();
        out
    }

    fn rule_children(&self, path: &str) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(path).map(|d| d.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }

    fn reference(&self, root: &Path, scope: &ScanScope) -> tl_core::reference::ReferenceScan {
        crate::reference::scan(root, scope)
    }

    fn load_index(&self, root: &Path) -> Option<DocIndex> {
        let mut index: DocIndex = serde_json::from_str(&fs::read_to_string(self.records.path(root, INDEX)).ok()?).ok()?;
        if let Some(here) = fs::read_to_string(self.notion_index(root)).ok().and_then(|t| serde_json::from_str::<DocIndex>(&t).ok()) {
            index.docs.extend(here.docs.into_iter().filter(|e| self.kept_here(root, &e.path)));
            index.docs.sort_by(|a, b| a.path.cmp(&b.path));
        }
        Some(index)
    }

    fn save_index(&self, root: &Path, index: &DocIndex) -> PortResult<()> {
        let (here, shared): (Vec<_>, Vec<_>) = index.docs.iter().cloned().partition(|e| self.kept_here(root, &e.path));
        let write = |file: std::path::PathBuf, index: &DocIndex| {
            let text = serde_json::to_string_pretty(index).map_err(|e| PortError(e.to_string()))?;
            write_whole(&file, &(text + "\n")).map_err(|e| PortError(e.to_string()))
        };
        if !here.is_empty() || self.notion_index(root).is_file() {
            write(self.notion_index(root), &DocIndex { docs: here })?;
        }
        write(self.records.path(root, INDEX), &DocIndex { docs: shared })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_never_sees_a_half_written_index_or_doc() {
        let d = std::env::temp_dir().join(format!("tl-docs-whole-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        let docs = Arc::new(LocalDocs::default());
        fn index(n: usize) -> DocIndex {
            DocIndex { docs: (0..n).map(|i| serde_json::from_value(serde_json::json!({ "path": format!("docs/{i}.md"), "title": "x".repeat(200), "kind": "guide" })).expect("entry")).collect() }
        }
        docs.save_index(&d, &index(40)).expect("save");
        docs.write(&d, "docs/a.md", &"line\n".repeat(2000)).expect("write");
        let writer = {
            let (docs, d) = (docs.clone(), d.clone());
            std::thread::spawn(move || {
                for i in 0..300 {
                    docs.save_index(&d, &index(40 + i % 3)).expect("save");
                    docs.write(&d, "docs/a.md", &"line\n".repeat(2000 + i % 3)).expect("write");
                }
            })
        };
        for _ in 0..3000 {
            let seen = docs.load_index(&d).map(|i| i.docs.len());
            assert!(seen.is_some_and(|n| n >= 40), "the index read while it was being saved: {seen:?}");
            let text = docs.read(&d, "docs/a.md").expect("read").expect("doc");
            assert!(text.len() >= 10_000 && text.ends_with("line\n"), "a doc read while it was being written: {} bytes", text.len());
        }
        writer.join().expect("writer");
        let left: Vec<String> = fs::read_dir(d.join("docs")).expect("dir").chain(fs::read_dir(d.join("threadline")).expect("dir")).filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".tmp")).collect();
        assert!(left.is_empty(), "{left:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn rule_files_are_found_however_many_other_files_the_repository_holds() {
        let d = std::env::temp_dir().join(format!("tl-docs-rules-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join(".claude/skills/review")).expect("dirs");
        fs::create_dir_all(d.join("app/cache")).expect("dirs");
        for i in 0..(MAX_RULE_FILES + 50) {
            fs::write(d.join(format!("app/cache/{i}.pyc")), "").expect("w");
        }
        fs::write(d.join("AGENTS.md"), "# Rules\n").expect("w");
        fs::write(d.join(".claude/CLAUDE.md"), "# Guide\n").expect("w");
        fs::write(d.join(".claude/skills/review/SKILL.md"), "# Review\n").expect("w");
        let found = LocalDocs::default().rule_candidates(&d);
        let has = |rel: &str| found.iter().any(|f| f.ends_with(rel) && f.starts_with(&d.to_string_lossy().replace('\\', "/")));
        assert!(has("/AGENTS.md") && has("/.claude/CLAUDE.md") && has("/.claude/skills/review/SKILL.md"), "{} found", found.len());
        assert!(!found.iter().any(|f| f.ends_with(".pyc")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn lists_reads_writes_and_serves_images() {
        let d = std::env::temp_dir().join(format!("tl-docs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("docs/img")).expect("dirs");
        fs::create_dir_all(d.join("node_modules/x")).expect("dirs");
        fs::write(d.join("README.md"), "# Shop\n").expect("w");
        fs::write(d.join("docs/guide.md"), "Intro\n").expect("w");
        fs::write(d.join("docs/img/a.png"), [1u8, 2, 3]).expect("w");
        fs::write(d.join("node_modules/x/README.md"), "# no").expect("w");
        let docs = LocalDocs::default();
        let list = docs.list(&d, &ScanScope::default());
        assert_eq!(list.iter().map(|e| (e.path.as_str(), e.title.as_str())).collect::<Vec<_>>(), vec![("README.md", "Shop"), ("docs/guide.md", "guide")]);
        assert_eq!(docs.read(&d, "docs/guide.md").expect("reads").as_deref(), Some("Intro\n"));
        assert_eq!(docs.read(&d, "docs/new.md").expect("reads"), None);
        assert!(docs.read(&d, "../secret.md").is_err());
        assert!(docs.read(&d, "docs/img/a.png").is_err());
        docs.write(&d, "docs/new/b.md", "# B").expect("writes");
        assert_eq!(fs::read_to_string(d.join("docs/new/b.md")).expect("read"), "# B");
        assert!(docs.write(&d, "src/main.rs", "x").is_err());
        assert_eq!(docs.image(&d, "docs/img/a.png").expect("image"), "data:image/png;base64,AQID");
        assert!(docs.image(&d, "README.md").is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_doc_changed_when_its_newest_commit_landed() {
        let d = std::env::temp_dir().join(format!("tl-docs-dates-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("docs")).expect("dirs");
        let git = |args: &[&str], date: &str| {
            let ok = std::process::Command::new("git").args(args).current_dir(&d).env("GIT_AUTHOR_DATE", date).env("GIT_COMMITTER_DATE", date).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().expect("git").status.success();
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"], "");
        fs::write(d.join("README.md"), "# Shop\n").expect("w");
        fs::write(d.join("docs/guide.md"), "Intro\n").expect("w");
        git(&["add", "-A"], "");
        git(&["commit", "-q", "-m", "one"], "1700000000 +0000");
        fs::write(d.join("docs/guide.md"), "Intro, again\n").expect("w");
        git(&["commit", "-q", "-am", "two"], "1700086400 +0000");
        fs::write(d.join("docs/draft.md"), "# Draft\n").expect("w");
        let list = LocalDocs::default().list(&d, &ScanScope::default());
        let at = |p: &str| list.iter().find(|e| e.path == p).and_then(|e| e.changed_ms);
        assert_eq!(at("README.md"), Some(1_700_000_000_000));
        assert_eq!(at("docs/guide.md"), Some(1_700_086_400_000));
        assert!(at("docs/draft.md").is_some_and(|t| t > 1_700_086_400_000), "not committed yet, so the file's own time");

        fs::create_dir_all(d.join("app/orders")).expect("dirs");
        fs::create_dir_all(d.join("api")).expect("dirs");
        fs::write(d.join(".rules.md"), "- Keep handlers thin\n").expect("w");
        fs::write(d.join("app/orders/service.py"), "def total():\n    return 0\n").expect("w");
        fs::write(d.join("api/routes.py"), "from app.orders.service import total\n").expect("w");
        fs::write(d.join("api/health.py"), "def ok():\n    return True\n").expect("w");
        fs::write(d.join("api/notes.md"), "See app/orders for totals.\n").expect("w");
        git(&["add", "-A"], "");
        git(&["commit", "-q", "-m", "three"], "1700172800 +0000");
        for n in 0..3 {
            git(&["commit", "-q", "--allow-empty", "-m", &format!("later {n}")], "1700259200 +0000");
        }
        fs::write(d.join("docs/guide.md"), "Intro, once more\n").expect("w");
        fs::write(d.join("docs/fresh.md"), "# Fresh\n").expect("w");
        let paths: Vec<String> = [".rules.md", "README.md", "docs/guide.md", "docs/fresh.md", "nowhere.md"].iter().map(|s| s.to_string()).collect();
        let committed = LocalDocs::default().committed_ms(&d, &paths);
        assert_eq!(committed.get(".rules.md"), Some(&1_700_172_800_000), "the commit, however old the file on disk is");
        assert_eq!(committed.get("README.md"), Some(&1_700_000_000_000));
        assert_eq!(committed.len(), 2, "changed, untracked and missing files have no commit time: {committed:?}");

        let files: Vec<String> = ["app/orders/service.py", "api/routes.py", "api/health.py", "api/notes.md"].iter().map(|s| s.to_string()).collect();
        let needles = tl_core::context::import_needles(&["app/orders".to_string()]);
        assert_eq!(LocalDocs::default().files_naming(&d, &files, &needles), vec!["api/routes.py"], "source files only");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn reads_history_site_configs_the_index_and_readme_names() {
        let d = std::env::temp_dir().join(format!("tl-docs-index-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("packages/ui")).expect("dirs");
        fs::create_dir_all(d.join("docs/src/content/docs")).expect("dirs");
        let git = |args: &[&str]| assert!(std::process::Command::new("git").args(args).current_dir(&d).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().expect("git").status.success());
        git(&["init", "-q"]);
        fs::write(d.join("package.json"), "{\"name\": \"@acme/root\"}").expect("w");
        fs::write(d.join("README.md"), "<img src=\"logo.png\">\n").expect("w");
        fs::write(d.join("packages/ui/package.json"), "{\"name\": \"@acme/ui\"}").expect("w");
        fs::write(d.join("packages/ui/README.md"), "Buttons.\n").expect("w");
        fs::write(d.join("docs/astro.config.mjs"), "starlight({ sidebar: [] })").expect("w");
        fs::write(d.join("docs/src/content/docs/faq.mdx"), "---\ntitle: FAQ\n---\n").expect("w");
        git(&["add", "-A"]);
        git(&["commit", "-qm", "one"]);
        let list = LocalDocs::default().list(&d, &ScanScope::default());
        let title = |p: &str| list.iter().find(|e| e.path == p).map(|e| e.title.clone());
        assert_eq!(title("packages/ui/README.md").as_deref(), Some("@acme/ui"));
        assert_eq!(title("README.md"), d.file_name().map(|n| n.to_string_lossy().into_owned()), "a monorepo root goes by its folder");
        assert_eq!(title("docs/src/content/docs/faq.mdx").as_deref(), Some("FAQ"));
        let (history, dirty) = LocalDocs::default().history(&d);
        assert_eq!((history.len(), history[0].subject.as_str()), (1, "one"));
        assert!(history[0].files.contains(&"README.md".to_string()) && dirty.is_empty());
        assert_eq!(LocalDocs::default().site_configs(&d).iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), vec!["docs/astro.config.mjs"]);
        assert!(LocalDocs::default().load_index(&d).is_none());
        let index = DocIndex { docs: vec![tl_core::doc_index::IndexEntry { path: "README.md".into(), reviewed_commit: Some(history[0].sha.clone()), ..Default::default() }] };
        LocalDocs::default().save_index(&d, &index).expect("saves");
        assert_eq!(LocalDocs::default().load_index(&d), Some(index));
        let _ = fs::remove_dir_all(&d);
    }
}
