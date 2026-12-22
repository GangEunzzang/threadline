//! Committing a feature's work by hand: what is staged, what isn't, and the message recipe.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LineCount {
    pub added: u32,
    pub removed: u32,
}

/// One file with uncommitted changes. A file can be partly staged: then both sides are set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkFile {
    pub path: String,
    pub kind: ChangeKind,
    pub staged: Option<LineCount>,
    pub unstaged: Option<LineCount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HeadCommit {
    pub sha: String,
    pub subject: String,
    /// The commit is already on the remote, so amending it rewrites shared history.
    pub pushed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CommitStatus {
    pub branch: String,
    pub files: Vec<WorkFile>,
    /// The feature's own last commit; none while the branch has no commits of its own, so there is nothing to amend.
    pub head: Option<HeadCommit>,
}

/// The folder as it was when every file was last marked viewed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewPoint {
    pub commit: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

pub const DEFAULT_RECIPE: &str = "{title}\n\n{summary}";

pub struct RecipeVars<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub summary: &'a str,
    pub files: &'a [String],
    pub issue: &'a str,
}

/// Fills `{id}`, `{title}`, `{summary}`, `{files}` and `{issue}`; blank runs of lines left by empty values collapse.
pub fn render_recipe(recipe: &str, vars: &RecipeVars) -> String {
    let files = vars.files.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
    let text = recipe
        .replace("{id}", vars.id)
        .replace("{title}", vars.title.trim())
        .replace("{summary}", vars.summary.trim())
        .replace("{files}", &files)
        .replace("{issue}", vars.issue.trim());
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        if line.is_empty() && out.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        out.push(line);
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.join("\n")
}

/// The longest a branch name's words from the title get.
const BRANCH_WORDS_MAX: usize = 32;

/// The branch name a feature gets: `thread/feat-3-coupons-in-cart`, or `thread/feat-3` when titles are left out
/// or the title has no words a branch can carry as they are. A romanized title is long and nobody reads it back.
pub fn branch_name(id: &str, title: &str, with_title: bool) -> String {
    let id = id.to_lowercase();
    match branch_words(title).filter(|_| with_title) {
        Some(words) => format!("thread/{id}-{words}"),
        None => format!("thread/{id}"),
    }
}

/// Up to five of the title's own ASCII words, cut at a word so the whole stays short. None when it has fewer than three such letters.
fn branch_words(title: &str) -> Option<String> {
    let lower = title.to_lowercase();
    let mut out = String::new();
    for word in lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && w.is_ascii()).take(5) {
        if !out.is_empty() && out.len() + 1 + word.len() > BRANCH_WORDS_MAX {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.extend(word.chars().take(BRANCH_WORDS_MAX));
    }
    (out.len() >= 3).then_some(out)
}

/// Up to five lowercase ASCII words from the title; Korean is romanized.
pub fn slug(title: &str) -> String {
    let s: String = romanize(&title.to_lowercase()).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let joined = s.split('-').filter(|p| !p.is_empty()).take(5).collect::<Vec<_>>().join("-");
    if joined.is_empty() { "feature".into() } else { joined }
}

const INITIALS: [&str; 19] = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
const VOWELS: [&str; 21] = ["a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu", "eu", "ui", "i"];
const FINALS: [&str; 28] = ["", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "p", "l", "l", "p", "l", "m", "p", "p", "t", "t", "ng", "t", "t", "k", "t", "p", "t"];

/// Hangul syllables in Revised Romanization, letter by letter; other text is left as it is.
pub fn romanize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let code = c as u32;
        if (0xAC00..=0xD7A3).contains(&code) {
            let i = code - 0xAC00;
            out.push_str(INITIALS[(i / 588) as usize]);
            out.push_str(VOWELS[((i % 588) / 28) as usize]);
            out.push_str(FINALS[(i % 28) as usize]);
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_fill_and_drop_empty_parts() {
        let files = vec!["a.rs".to_string(), "b.rs".to_string()];
        let vars = RecipeVars { id: "FEAT-3", title: "Coupons in cart", summary: "", files: &files, issue: "" };
        assert_eq!(render_recipe(DEFAULT_RECIPE, &vars), "Coupons in cart");
        assert_eq!(render_recipe("{id}: {title}\n\n{files}\n\n{issue}", &vars), "FEAT-3: Coupons in cart\n\n- a.rs\n- b.rs");
        let vars = RecipeVars { summary: "Percent codes multiply.", issue: "Closes #4", ..vars };
        assert_eq!(render_recipe("feat: {title}\n\n{summary}\n\n{issue}", &vars), "feat: Coupons in cart\n\nPercent codes multiply.\n\nCloses #4");
    }

    #[test]
    fn branch_names_follow_the_title() {
        assert_eq!(branch_name("FEAT-3", "Add coupons to the cart page now please", true), "thread/feat-3-add-coupons-to-the-cart");
        assert_eq!(branch_name("FEAT-3", "쿠폰 적용", true), "thread/feat-3");
        assert_eq!(branch_name("FEAT-1", "지점 의존성 조립 모듈을 하위 도메인으로 나누기", true), "thread/feat-1");
        assert_eq!(branch_name("FEAT-3", "쿠폰 API 적용 v2", true), "thread/feat-3-api-v2", "the words it can carry");
        assert_eq!(branch_name("FEAT-3", "G 결과", true), "thread/feat-3");
        assert_eq!(branch_name("FEAT-3", "Internationalization infrastructure reorganization everywhere", true), "thread/feat-3-internationalization");
        assert_eq!(branch_name("FEAT-3", &"x".repeat(80), true), format!("thread/feat-3-{}", "x".repeat(32)));
        assert_eq!(branch_name("FEAT-3", "쿠폰 적용", false), "thread/feat-3");
        assert_eq!(slug("!!!"), "feature");
        assert_eq!(romanize("한글 UI"), "hangeul UI");
    }
}
