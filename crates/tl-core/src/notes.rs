//! Notes the agent leaves on lines of its own changes, shown inline in the diff.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LineNote {
    pub path: String,
    /// The line in the changed file, counted from 1.
    pub line: u32,
    pub text: String,
}

pub const NOTES_CONTRACT: &str = "If a changed line deserves my attention when I review the diff (a trade-off, a guess, something to check), you may end your reply with at most 5 line notes:\n```notes\n[{\"path\": \"src/cart.ts\", \"line\": 42, \"text\": \"<one short line>\"}]\n```\npath is relative to this folder and line is the line number in the file as it is now.";

/// The ```notes block of a reply, cleaned: relative paths inside the folder, real line numbers, short text, at most 5.
pub fn notes_block(text: &str) -> Option<Vec<LineNote>> {
    let mut list: Vec<LineNote> = serde_json::from_str(crate::spec::fenced(text, "notes")?).ok()?;
    list.retain_mut(|n| {
        n.text = n.text.trim().chars().take(300).collect();
        match crate::setup::clean_relative(n.path.trim_start_matches("./")) {
            Some(path) if n.line > 0 && !n.text.is_empty() => {
                n.path = path;
                true
            }
            _ => false,
        }
    });
    list.truncate(5);
    Some(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_notes_and_drops_bad_ones() {
        let reply = "Done.\n```notes\n[{\"path\":\"./src/a.ts\",\"line\":3,\"text\":\" Rounds once \"},{\"path\":\"../x\",\"line\":1,\"text\":\"no\"},{\"path\":\"b.ts\",\"line\":0,\"text\":\"no\"}]\n```";
        assert_eq!(notes_block(reply), Some(vec![LineNote { path: "src/a.ts".into(), line: 3, text: "Rounds once".into() }]));
        assert_eq!(notes_block("no block"), None);
        assert!(!crate::spec::without_blocks(reply).contains("notes"));
    }
}
