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

/// How the repository writes its commit subjects, read from its recent history.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SubjectStyle {
    /// Most subjects start with a type: `fix: …`, `feat(cart): …`.
    pub conventional: bool,
    /// What follows the type starts in lower case.
    pub lowercase: bool,
}

const TYPES: [&str; 11] = ["feat", "fix", "refactor", "docs", "test", "chore", "perf", "style", "build", "ci", "revert"];

/// What follows `type:` or `type(scope)!:` in a conventional subject.
fn typed(subject: &str) -> Option<&str> {
    let (head, rest) = subject.split_once(": ")?;
    let head = head.strip_suffix('!').unwrap_or(head);
    let kind = match head.split_once('(') {
        Some((kind, scope)) if scope.ends_with(')') => kind,
        Some(_) => return None,
        None => head,
    };
    TYPES.contains(&kind).then_some(rest.trim())
}

pub fn subject_style(subjects: &[String]) -> SubjectStyle {
    let own: Vec<&str> = subjects.iter().map(|s| s.trim()).filter(|s| !s.is_empty() && !s.starts_with("Merge ") && !s.starts_with("Revert \"")).take(30).collect();
    let rests: Vec<&str> = own.iter().filter_map(|s| typed(s)).collect();
    let lower = rests.iter().filter(|r| r.chars().next().is_some_and(char::is_lowercase)).count();
    SubjectStyle { conventional: own.len() >= 3 && rests.len() * 2 > own.len(), lowercase: lower * 2 > rests.len() }
}

fn is_doc(path: &str) -> bool {
    let p = path.to_lowercase();
    p.ends_with(".md") || p.ends_with(".mdx") || p.ends_with(".rst") || p.ends_with(".adoc") || p.starts_with("docs/")
}

fn is_test(path: &str) -> bool {
    let p = path.to_lowercase();
    let name = p.rsplit('/').next().unwrap_or(&p);
    p.starts_with("tests/") || p.starts_with("test/") || p.contains("/tests/") || p.contains("/test/") || p.contains("/__tests__/") || name.starts_with("test_") || name.contains(".test.") || name.contains(".spec.") || name.contains("_test.")
}

const REFACTORS: [&str; 19] = ["refactor", "split", "move", "extract", "rename", "reorganize", "reorganise", "restructure", "clean up", "cleanup", "simplify", "tidy", "리팩터", "리팩토", "분리", "이동", "정리", "옮기", "추출"];
const FIXES: [&str; 10] = ["fix", "bug", "broken", "crash", "repair", "고치", "고침", "버그", "오류", "수정"];

/// The conventional type for a change, from the files it touches and what its title asks for.
pub fn change_type(title: &str, files: &[String]) -> &'static str {
    if !files.is_empty() && files.iter().all(|f| is_doc(f)) {
        return "docs";
    }
    if !files.is_empty() && files.iter().all(|f| is_test(f)) {
        return "test";
    }
    let t = title.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| t.match_indices(w).any(|(at, _)| !w.is_ascii() || at == 0 || !t.as_bytes()[at - 1].is_ascii_alphabetic()));
    if says(&REFACTORS) {
        "refactor"
    } else if says(&FIXES) {
        "fix"
    } else {
        "feat"
    }
}

/// The subject line for a feature's commit, in the repository's style.
pub fn draft_subject(title: &str, files: &[String], style: SubjectStyle) -> String {
    let title = title.trim().trim_end_matches(['.', '。']).trim();
    if !style.conventional || typed(title).is_some() {
        return title.to_string();
    }
    let mut chars = title.chars();
    let first = chars.next();
    let second = chars.clone().next();
    let text = match first {
        Some(f) if style.lowercase && f.is_uppercase() && second.is_none_or(|c| !c.is_uppercase()) => f.to_lowercase().collect::<String>() + chars.as_str(),
        _ => title.to_string(),
    };
    format!("{}: {text}", change_type(title, files))
}

const LEADS: [&str; 12] = ["problem", "why", "goal", "goals", "summary", "what", "background", "문제", "배경", "목표", "요약", "왜"];

/// What the spec says the feature is for: its Problem section, else what was asked before the first heading.
pub fn spec_lead(spec: &str, title: &str) -> String {
    let mut lead: Vec<&str> = Vec::new();
    let mut named: Vec<&str> = Vec::new();
    let mut section: Option<bool> = None;
    for line in spec.lines() {
        let l = line.trim();
        if l.starts_with('#') {
            let name = l.trim_start_matches('#').trim();
            if section.is_none() && l.starts_with("# ") && name == title.trim() {
                continue;
            }
            section = Some(named.is_empty() && LEADS.contains(&name.to_lowercase().as_str()));
            continue;
        }
        match section {
            None if l != title.trim() => lead.push(line),
            Some(true) => named.push(line),
            _ => {}
        }
    }
    let said = crate::report::plain(&named.join("\n"));
    if said.is_empty() { crate::report::plain(&lead.join("\n")) } else { said }
}

/// The staged change in a sentence: how many files, of which kind, where, and how many lines.
pub fn change_facts(files: &[WorkFile]) -> String {
    if files.is_empty() {
        return String::new();
    }
    let count = |kind: ChangeKind| files.iter().filter(|f| f.kind == kind).count();
    let lines = files.iter().fold(LineCount::default(), |sum, f| {
        let n = f.staged.or(f.unstaged).unwrap_or_default();
        LineCount { added: sum.added + n.added, removed: sum.removed + n.removed }
    });
    let korean = crate::i18n::korean();
    let kinds: Vec<String> = [(ChangeKind::Added, "added", "추가"), (ChangeKind::Modified, "modified", "수정"), (ChangeKind::Deleted, "deleted", "삭제")]
        .into_iter()
        .filter_map(|(kind, en, ko)| {
            let n = count(kind);
            (n > 0).then(|| if korean { format!("{ko} {n}") } else { format!("{n} {en}") })
        })
        .collect();
    let areas = crate::report::areas_of(files.iter().map(|f| f.path.as_str()));
    let (n, kinds, added, removed) = (files.len(), kinds.join(", "), lines.added, lines.removed);
    if korean {
        let place = if areas.is_empty() { String::new() } else { format!(" · {}", areas.join(", ")) };
        return format!("파일 {n}개 변경({kinds}){place}, +{added} -{removed}");
    }
    let place = match areas.as_slice() {
        [] => String::new(),
        [a] => format!(" in {a}"),
        [a, b, ..] => format!(" in {a} and {b}"),
    };
    let noun = if n == 1 { "file" } else { "files" };
    format!("{n} {noun} changed ({kinds}){place}, +{added} -{removed}.")
}

/// A commit body from the spec and the diff: what the feature is for, then what the staged files change.
pub fn draft_body(spec: &str, title: &str, files: &[WorkFile]) -> String {
    [spec_lead(spec, title), change_facts(files)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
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

    fn file(path: &str, kind: ChangeKind, added: u32, removed: u32) -> WorkFile {
        WorkFile { path: path.into(), kind, staged: Some(LineCount { added, removed }), unstaged: None }
    }

    #[test]
    fn subjects_follow_the_repository_style() {
        let log: Vec<String> = ["feat: export orders as CSV", "Merge pull request #4 from acme/tax", "fix(cart): round totals", "refactor!: move the tax table", "Bump the linter"].map(String::from).to_vec();
        let style = subject_style(&log);
        assert_eq!(style, SubjectStyle { conventional: true, lowercase: true });
        let src = vec!["app/orders/totals.py".to_string()];
        assert_eq!(draft_subject("Split the order helpers into modules.", &src, style), "refactor: split the order helpers into modules");
        assert_eq!(draft_subject("Totals are wrong for refunds", &src, style), "feat: totals are wrong for refunds");
        assert_eq!(draft_subject("Fix the prefix bug", &src, style), "fix: fix the prefix bug");
        assert_eq!(draft_subject("CSV export of orders", &src, style), "feat: CSV export of orders");
        assert_eq!(draft_subject("Describe the export", &["docs/export.md".to_string()], style), "docs: describe the export");
        assert_eq!(draft_subject("Cover refunds", &["tests/test_refunds.py".to_string()], style), "test: cover refunds");
        assert_eq!(draft_subject("fix: keep the type that is there", &src, style), "fix: keep the type that is there");
        assert_eq!(draft_subject("의존성 조립 모듈을 하위로 분리", &src, style), "refactor: 의존성 조립 모듈을 하위로 분리");
        let plain = subject_style(&["Add coupons".to_string(), "Round totals".to_string(), "fix: one typed commit".to_string()]);
        assert!(!plain.conventional);
        assert_eq!(draft_subject("Split the order helpers into modules", &src, plain), "Split the order helpers into modules");
        assert!(!subject_style(&["feat: only one commit".to_string()]).conventional, "too little history to call it a convention");
        assert_eq!(change_type("Show a prefix in the header", &src), "feat", "\"fix\" inside a word is not a fix");
    }

    #[test]
    fn bodies_come_from_the_spec_and_the_diff() {
        let spec = "Split the order helpers into modules\nThe order helpers sit in one long file.\n\n## Done when\n- Totals and tax each have a module\n";
        let files = [file("app/orders/totals.py", ChangeKind::Added, 40, 0), file("app/orders/tax.py", ChangeKind::Added, 22, 0), file("app/orders/__init__.py", ChangeKind::Modified, 2, 61)];
        assert_eq!(draft_body(spec, "Split the order helpers into modules", &files), "The order helpers sit in one long file.\n\n3 files changed (2 added, 1 modified) in app/orders, +64 -61.");
        let drafted = "# Split the order helpers into modules\n\n## Problem\nNobody can find a helper in the 700-line file.\n\n| a | b |\n|---|---|\n\n## Done when\n- It is split\n";
        assert_eq!(spec_lead(drafted, "Split the order helpers into modules"), "Nobody can find a helper in the 700-line file.");
        assert_eq!(draft_body("Only a title", "Only a title", &[file("README.md", ChangeKind::Deleted, 0, 3)]), "1 file changed (1 deleted), +0 -3.");
        assert_eq!(draft_body("Only a title", "Only a title", &[]), "");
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
