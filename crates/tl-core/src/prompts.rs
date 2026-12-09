use serde::{Deserialize, Serialize};

/// A prompt saved in one repository, to insert into any of its chats.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SavedPrompt {
    pub id: String,
    pub name: String,
    pub text: String,
}

/// A short name from the prompt's first line.
pub fn name_of(text: &str) -> String {
    let first = text.trim().lines().next().unwrap_or("").trim();
    if first.chars().count() > 48 {
        format!("{}…", first.chars().take(48).collect::<String>().trim_end())
    } else {
        first.to_string()
    }
}

/// Adds `text` once: saving the same words again keeps the earlier prompt. None when there are no words.
pub fn add(list: &[SavedPrompt], text: &str, name: Option<&str>, id: String) -> Option<Vec<SavedPrompt>> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let mut out = list.to_vec();
    if !out.iter().any(|p| p.text == text) {
        let name = name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| name_of(text));
        out.push(SavedPrompt { id, name, text: text.to_string() });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_each_prompt_once_named_by_its_first_line() {
        let list = add(&[], "  Review the diff for missing tests\nand list them ", None, "p1".into()).expect("adds");
        assert_eq!(list[0].name, "Review the diff for missing tests");
        assert_eq!(list[0].text, "Review the diff for missing tests\nand list them");
        assert_eq!(add(&list, "Review the diff for missing tests\nand list them", None, "p2".into()).expect("same").len(), 1);
        assert!(add(&list, "  ", None, "p3".into()).is_none());
        assert_eq!(name_of(&"x".repeat(60)), format!("{}…", "x".repeat(48)));
        assert_eq!(add(&[], "Ship it", Some("Ship"), "p4".into()).expect("adds")[0].name, "Ship");
    }
}
