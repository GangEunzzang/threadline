//! Docs that live somewhere else and are read in: one folder per place they come from.

/// The folders pages read from other tools are cached in.
pub const DIRS: [&str; 2] = [crate::notion::DIR, crate::confluence::DIR];

/// The folder a path belongs to, when it is a page read from another tool.
pub fn dir_of(path: &str) -> Option<&'static str> {
    DIRS.into_iter().find(|d| path.strip_prefix(d).is_some_and(|r| r.starts_with('/') && r.ends_with(".md")))
}

pub fn is_external_path(path: &str) -> bool {
    dir_of(path).is_some()
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_pages_read_from_other_tools() {
        assert_eq!(super::dir_of("threadline/confluence/a-1.md"), Some("threadline/confluence"));
        assert!(super::is_external_path("threadline/notion/a.md"));
        assert!(!super::is_external_path("docs/confluence/a.md") && !super::is_external_path("threadline/confluence.md"));
    }
}
