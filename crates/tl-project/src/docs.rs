use base64::Engine;
use std::fs;
use std::path::Path;
use tl_core::docs::{is_doc, is_markdown, safe_path, title_of, DocEntry};
use tl_core::ports::{DocFiles, PortError, PortResult};
use tl_core::{t, ScanScope};

const MAX_DOCS: usize = 2_000;
const MAX_TEXT: u64 = 2 * 1024 * 1024;
const MAX_IMAGE: u64 = 10 * 1024 * 1024;

pub struct LocalDocs;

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

type CommitTimes = (std::collections::HashMap<String, i64>, std::collections::HashSet<String>);

fn git_out(root: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git").args(["-c", "core.quotepath=off"]).args(args).current_dir(root).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Each path's newest commit time among the last few hundred commits, and the paths changed or new since, relative to `root`; None outside a git repository.
fn commit_times(root: &Path) -> Option<CommitTimes> {
    let log = git_out(root, &["log", "-n", COMMITS_LOOKED_AT, "--relative", "--format=@%ct", "--name-only", "--no-renames"])?;
    let dirty = git_out(root, &["ls-files", "-m", "-o", "--exclude-standard"]).unwrap_or_default().lines().map(String::from).collect();
    let mut times = std::collections::HashMap::new();
    let mut at = 0i64;
    for line in log.lines() {
        if let Some(secs) = line.strip_prefix('@') {
            at = secs.trim().parse::<i64>().unwrap_or(0) * 1000;
        } else if !line.is_empty() {
            times.entry(line.to_string()).or_insert(at);
        }
    }
    Some((times, dirty))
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
    fn list(&self, root: &Path, scope: &ScanScope) -> Vec<DocEntry> {
        let mut files = Vec::new();
        crate::walk_files(root, 8, &mut files);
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
                DocEntry { title: title_of(&rel, &text), path: rel, changed_ms }
            })
            .collect();
        docs.sort_by(|a, b| a.path.cmp(&b.path));
        docs
    }

    fn read(&self, root: &Path, path: &str) -> PortResult<Option<String>> {
        let path = checked(path)?;
        if !is_markdown(path) {
            return Err(PortError(t!("Only Markdown docs can be opened here.", "여기서는 마크다운 문서만 열 수 있어요.")));
        }
        let file = root.join(path);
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
        let file = root.join(path);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError(e.to_string()))?;
        }
        fs::write(file, text).map_err(|e| PortError(e.to_string()))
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let docs = LocalDocs;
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
        let list = LocalDocs.list(&d, &ScanScope::default());
        let at = |p: &str| list.iter().find(|e| e.path == p).and_then(|e| e.changed_ms);
        assert_eq!(at("README.md"), Some(1_700_000_000_000));
        assert_eq!(at("docs/guide.md"), Some(1_700_086_400_000));
        assert!(at("docs/draft.md").is_some_and(|t| t > 1_700_086_400_000), "not committed yet, so the file's own time");
        let _ = fs::remove_dir_all(&d);
    }
}
