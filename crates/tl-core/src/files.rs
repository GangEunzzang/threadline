use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Text files above this open read-only.
pub const EDIT_LIMIT: u64 = 1024 * 1024;
/// Text past this is not sent to the window.
pub const TEXT_LIMIT: u64 = 4 * 1024 * 1024;
/// Images and PDFs above this are not sent to the window.
pub const PREVIEW_LIMIT: u64 = 25 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FileNode {
    pub name: String,
    pub path: String,
    pub dir: bool,
    /// For a folder: set when something inside it changed.
    pub change: Option<FileStatus>,
}

/// Where a feature's files are browsed from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FileRoot {
    pub root: String,
    /// False when the feature has no folder yet and the repository is shown instead.
    pub editable: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub total: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FileDir {
    pub root: FileRoot,
    pub dir: String,
    pub entries: Vec<FileNode>,
    /// Every changed file, sent with the top folder only.
    pub changes: Vec<ChangedPath>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ChangedPath {
    pub path: String,
    pub status: FileStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Text,
    Image,
    Pdf,
    Binary,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FileContent {
    pub path: String,
    pub kind: FileKind,
    /// The text for a text file; a data URL for an image or PDF.
    pub body: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub size: u64,
    pub version: String,
    pub read_only: bool,
    /// Only the start of the file was sent.
    pub truncated: bool,
    pub pages: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum FileWrite {
    Saved { version: String },
    /// The file on disk is no longer the version the edit started from.
    Conflict { version: String, body: String },
}

/// A deleted file or folder, kept for a while so it can be put back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FileTrashed {
    pub token: String,
    pub path: String,
    pub dir: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

/// A name not yet used among `taken`: `name`, then `name 2`, `name 3`… before the extension.
pub fn free_name(name: &str, taken: &dyn Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..).map(|n| format!("{stem} {n}{ext}")).find(|c| !taken(c)).unwrap_or_else(|| name.to_string())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FileHit {
    pub path: String,
    /// Character positions in `path` that matched the query.
    pub positions: Vec<u32>,
    pub change: Option<FileStatus>,
}

/// FNV-1a over the bytes; stable across daemon restarts so a reopened tab isn't a false conflict.
pub fn version_of(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}-{}", bytes.len())
}

pub fn kind_of(path: &str, head: &[u8]) -> FileKind {
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif" => FileKind::Image,
        "pdf" => FileKind::Pdf,
        _ if head.contains(&0) => FileKind::Binary,
        _ if std::str::from_utf8(head).is_err() && std::str::from_utf8(&head[..head.len().saturating_sub(4)]).is_err() => FileKind::Binary,
        _ => FileKind::Text,
    }
}

pub fn image_mime(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("bmp") => "image/bmp",
        Some("ico") => "image/x-icon",
        Some("avif") => "image/avif",
        _ => "application/octet-stream",
    }
}

/// Counts page objects; good enough for a "12 pages" label.
pub fn pdf_pages(bytes: &[u8]) -> Option<u32> {
    let needle = b"/Type";
    let mut count = 0u32;
    let mut i = 0;
    while i + needle.len() < bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\n' || bytes[j] == b'\r') {
                j += 1;
            }
            if bytes[j..].starts_with(b"/Page") && !bytes[j..].starts_with(b"/Pages") {
                count += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    (count > 0).then_some(count)
}

/// A file or folder name typed by a person: one path segment, no hidden tricks.
pub fn valid_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\\') && !name.contains('\0')
}

/// A path a request may name: relative, inside the root, no `..`.
pub fn safe_path(rel: &str) -> bool {
    crate::docs::safe_path(rel)
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let n: String = std::iter::from_fn(|| x.next_if(|c| c.is_ascii_digit())).collect();
                let m: String = std::iter::from_fn(|| y.next_if(|c| c.is_ascii_digit())).collect();
                let (n, m) = (n.trim_start_matches('0'), m.trim_start_matches('0'));
                let o = n.len().cmp(&m.len()).then_with(|| n.cmp(m));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// The folders and files directly inside `dir`, folders first, in natural order. `empty` names folders with
/// nothing in them yet, which git doesn't list.
pub fn children(index: &[String], dir: &str, changes: &[ChangedPath], empty: &[String]) -> Vec<FileNode> {
    let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
    let mut seen: HashMap<&str, bool> = empty.iter().map(|n| (n.as_str(), true)).collect();
    for path in index {
        let Some(rest) = path.strip_prefix(prefix.as_str()) else { continue };
        match rest.split_once('/') {
            Some((name, _)) => {
                seen.insert(name, true);
            }
            None if !rest.is_empty() => {
                seen.entry(rest).or_insert(false);
            }
            None => {}
        }
    }
    let status: HashMap<&str, FileStatus> = changes.iter().map(|c| (c.path.as_str(), c.status)).collect();
    let mut out: Vec<FileNode> = seen
        .into_iter()
        .map(|(name, dir)| {
            let path = format!("{prefix}{name}");
            let change = if dir {
                let inner = format!("{path}/");
                changes.iter().any(|c| c.path.starts_with(&inner)).then_some(FileStatus::Modified)
            } else {
                status.get(path.as_str()).copied()
            };
            FileNode { name: name.to_string(), path, dir, change }
        })
        .collect();
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| natural_cmp(&a.name, &b.name)));
    out
}

fn boundary(prev: Option<char>, cur: char) -> bool {
    match prev {
        None => true,
        Some(p) => matches!(p, '/' | '_' | '-' | '.' | ' ') || (p.is_lowercase() && cur.is_uppercase()),
    }
}

/// One query word against `hay` from `start`; tightened from the right like fzf so gaps stay small.
fn match_word(word: &[char], hay: &[char], lower: &[char], start: usize) -> Option<(i32, Vec<usize>)> {
    let mut at = start;
    let mut end = 0;
    for (i, c) in word.iter().enumerate() {
        let found = (at..lower.len()).find(|&j| lower[j] == *c)?;
        at = found + 1;
        if i == word.len() - 1 {
            end = found;
        }
    }
    let mut positions = vec![0usize; word.len()];
    let mut j = end + 1;
    for (i, c) in word.iter().enumerate().rev() {
        j = (start..j).rev().find(|&k| lower[k] == *c)?;
        positions[i] = j;
    }
    let mut score = 0i32;
    let mut last: Option<usize> = None;
    for &p in &positions {
        score += 16;
        if boundary(p.checked_sub(1).map(|q| hay[q]), hay[p]) {
            score += 24;
        }
        match last {
            Some(l) if p == l + 1 => score += 20,
            Some(l) => score -= ((p - l - 1) as i32).min(12),
            None => {}
        }
        last = Some(p);
    }
    Some((score, positions))
}

/// Scores `path` for a fuzzy `query` (words separated by spaces, matched in any segment). None when it doesn't match.
pub fn score(query: &str, path: &str) -> Option<(i32, Vec<u32>)> {
    let hay: Vec<char> = path.chars().collect();
    let lower: Vec<char> = hay.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let base = hay.iter().rposition(|c| *c == '/').map(|i| i + 1).unwrap_or(0);
    let mut total = 0;
    let mut positions: Vec<usize> = Vec::new();
    for word in query.split_whitespace() {
        let word: Vec<char> = word.to_lowercase().chars().collect();
        let found = match_word(&word, &hay, &lower, base).map(|(s, p)| (s + 40, p)).or_else(|| match_word(&word, &hay, &lower, 0))?;
        total += found.0;
        positions.extend(found.1);
    }
    let name: String = lower[base..].iter().collect();
    let q = query.trim().to_lowercase();
    if name == q || name.rsplit_once('.').is_some_and(|(stem, _)| stem == q) {
        total += 120;
    } else if name.starts_with(&q) {
        total += 50;
    }
    total -= (hay.len() / 6) as i32;
    positions.sort_unstable();
    positions.dedup();
    Some((total, positions.into_iter().map(|p| p as u32).collect()))
}

/// Cheap check that every character of `word` appears in order, before the full scoring.
fn subsequence(word: &[char], path: &str) -> bool {
    let mut want = word.iter().peekable();
    for c in path.chars() {
        match want.peek() {
            None => return true,
            Some(w) if c.to_lowercase().next() == Some(**w) => {
                want.next();
            }
            _ => {}
        }
    }
    want.peek().is_none()
}

/// Best matches for `query`; with an empty query, changed files come first.
pub fn search(index: &[String], query: &str, limit: usize, changes: &[ChangedPath]) -> Vec<FileHit> {
    let status: HashMap<&str, FileStatus> = changes.iter().map(|c| (c.path.as_str(), c.status)).collect();
    let hit = |path: &str, positions: Vec<u32>| FileHit { path: path.to_string(), positions, change: status.get(path).copied() };
    if query.trim().is_empty() {
        let changed = changes.iter().filter(|c| c.status != FileStatus::Deleted).map(|c| c.path.as_str());
        let rest = index.iter().map(String::as_str).filter(|p| !status.contains_key(p));
        return changed.chain(rest).take(limit).map(|p| hit(p, Vec::new())).collect();
    }
    let words: Vec<Vec<char>> = query.split_whitespace().map(|w| w.to_lowercase().chars().collect()).collect();
    let mut scored: Vec<(i32, &str, Vec<u32>)> = index
        .iter()
        .filter(|p| words.iter().all(|w| subsequence(w, p)))
        .filter_map(|p| score(query, p).map(|(s, pos)| (s + if status.contains_key(p.as_str()) { 8 } else { 0 }, p.as_str(), pos)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, p, pos)| hit(p, pos)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn lists_one_level_folders_first_in_natural_order() {
        let index = idx(&["web/cart/CartSummary.tsx", "web/cart/item10.ts", "web/cart/item9.ts", "README.md", "api/x.py", "package.json"]);
        let changes = vec![ChangedPath { path: "web/cart/CartSummary.tsx".into(), status: FileStatus::Modified }];
        let root: Vec<(String, bool, Option<FileStatus>)> = children(&index, "", &changes, &[]).into_iter().map(|n| (n.path, n.dir, n.change)).collect();
        assert_eq!(
            root,
            vec![
                ("api".into(), true, None),
                ("web".into(), true, Some(FileStatus::Modified)),
                ("package.json".into(), false, None),
                ("README.md".into(), false, None),
            ]
        );
        let with_empty: Vec<(String, bool)> = children(&index, "", &[], &["zz".into(), "api".into()]).into_iter().map(|n| (n.name, n.dir)).collect();
        assert_eq!(with_empty[..3], [("api".into(), true), ("web".into(), true), ("zz".into(), true)]);
        let cart: Vec<String> = children(&index, "web/cart", &changes, &[]).into_iter().map(|n| n.name).collect();
        assert_eq!(cart, vec!["CartSummary.tsx", "item9.ts", "item10.ts"]);
    }

    #[test]
    fn fuzzy_prefers_file_names_and_word_starts() {
        let index = idx(&["web/cart/__tests__/CartSummary.test.tsx", "api/orders/cart_summary.py", "web/cart/CartSummary.tsx", "docs/care-summit.md", "lib/c/a/r/t/sum.rs"]);
        let hits: Vec<String> = search(&index, "cart sum", 10, &[]).into_iter().map(|h| h.path).collect();
        assert_eq!(hits[0], "web/cart/CartSummary.tsx");
        assert!(hits.iter().position(|h| h == "api/orders/cart_summary.py") < hits.iter().position(|h| h == "lib/c/a/r/t/sum.rs"));
        assert!(search(&index, "zzz", 10, &[]).is_empty());
    }

    #[test]
    fn exact_name_wins_and_positions_point_at_the_match() {
        let index = idx(&["src/components/Button.tsx", "src/button/index.ts", "button.ts"]);
        let hits = search(&index, "button", 10, &[]);
        assert_eq!(hits[0].path, "button.ts");
        assert_eq!(hits[0].positions, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn empty_query_lists_changed_files_first() {
        let index = idx(&["a.ts", "b.ts", "c.ts"]);
        let changes = vec![ChangedPath { path: "c.ts".into(), status: FileStatus::Added }];
        let hits: Vec<(String, Option<FileStatus>)> = search(&index, "", 2, &changes).into_iter().map(|h| (h.path, h.change)).collect();
        assert_eq!(hits, vec![("c.ts".into(), Some(FileStatus::Added)), ("a.ts".into(), None)]);
    }

    #[test]
    fn searches_fifty_thousand_paths_quickly() {
        let index: Vec<String> = (0..50_000).map(|i| format!("packages/pkg{}/src/module{}/file_{i}.ts", i % 97, i % 13)).collect();
        // The fastest of a few tries, so a busy machine pausing this thread once doesn't fail it.
        let fastest = (0..5)
            .map(|_| {
                let started = std::time::Instant::now();
                let hits = search(&index, "pkg5 mod3 file", 50, &[]);
                assert_eq!(hits.len(), 50);
                started.elapsed().as_millis()
            })
            .min()
            .unwrap_or(u128::MAX);
        assert!(fastest < if cfg!(debug_assertions) { 2000 } else { 100 }, "fastest search took {fastest} ms");
    }

    #[test]
    fn detects_kinds_versions_and_pages() {
        assert_eq!(kind_of("a.png", b""), FileKind::Image);
        assert_eq!(kind_of("a.pdf", b"%PDF"), FileKind::Pdf);
        assert_eq!(kind_of("a.bin", b"ab\0cd"), FileKind::Binary);
        assert_eq!(kind_of("a.rs", "fn 한글()".as_bytes()), FileKind::Text);
        assert_ne!(version_of(b"a"), version_of(b"b"));
        assert_eq!(version_of(b"same"), version_of(b"same"));
        assert_eq!(pdf_pages(b"<< /Type /Pages >> << /Type /Page >> << /Type/Page >>"), Some(2));
        assert!(!safe_path("../x") && safe_path("a/b.ts"));
        let taken = |n: &str| n == "a.png" || n == "a 2.png" || n == "dir";
        assert_eq!((free_name("a.png", &taken), free_name("dir", &taken), free_name("b.ts", &taken)), ("a 3.png".into(), "dir 2".into(), "b.ts".into()));
        assert!(valid_name("New file.ts") && !valid_name("a/b") && !valid_name("..") && !valid_name("  "));
    }
}
