use serde::{Deserialize, Serialize};

pub const CHANGELOG: &str = "CHANGELOG.md";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    Added,
    Changed,
    Fixed,
}

/// How the repository already writes its changelog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ChangelogStyle {
    /// `## [Unreleased]` with `### Added`, `### Changed`, `### Fixed`.
    KeepAChangelog,
    /// `### Features` and `### Bug Fixes`, as tools that read conventional commits write.
    Conventional,
    /// The repository's own: a heading per release and a flat list.
    Plain,
}

/// One line of the notes, and where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NoteItem {
    pub kind: NoteKind,
    pub text: String,
    /// A feature id, an issue key, a pull request number or a commit.
    pub from: String,
}

/// Release notes drafted for review; nothing is written until they are accepted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotesDraft {
    /// The tag the notes start after; none when the repository has no tag.
    pub since: Option<String>,
    pub style: ChangelogStyle,
    pub items: Vec<NoteItem>,
    /// The notes as they would go into the changelog.
    pub text: String,
    /// The changelog file, and whether it is there yet.
    pub path: String,
    pub exists: bool,
}

/// Something that happened since the last release, before it is sorted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub title: String,
    pub from: String,
    /// Other names the same work goes by in commit subjects: its branch, its pull request number.
    pub also: Vec<String>,
}

const HIDDEN: &[&str] = &["chore", "ci", "test", "tests", "build", "style", "docs", "doc", "merge", "wip", "release"];

/// A title sorted into Added, Changed or Fixed, with its conventional prefix taken off. None for housekeeping nobody reads about.
pub fn classify(title: &str) -> Option<(NoteKind, String)> {
    let title = title.trim();
    let (prefix, rest) = match title.split_once(':') {
        Some((p, r)) if !p.contains(' ') && p.len() <= 24 && !r.trim().is_empty() => (p.trim_end_matches('!').split('(').next().unwrap_or("").to_ascii_lowercase(), r.trim()),
        _ => (String::new(), title),
    };
    let mut text = rest.to_string();
    if let Some(first) = text.chars().next() {
        text = first.to_uppercase().collect::<String>() + &text[first.len_utf8()..];
    }
    let text = text.trim_end_matches('.').to_string();
    let kind = match prefix.as_str() {
        "feat" | "feature" | "add" => NoteKind::Added,
        "fix" | "bugfix" | "hotfix" | "bug" => NoteKind::Fixed,
        "perf" | "refactor" | "revert" | "change" | "update" => NoteKind::Changed,
        p if HIDDEN.contains(&p) => return None,
        _ => {
            let lower = rest.to_lowercase();
            let first = lower.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
            if matches!(first, "fix" | "fixes" | "fixed" | "bug" | "hotfix" | "repair" | "correct") {
                NoteKind::Fixed
            } else if matches!(first, "add" | "adds" | "added" | "new" | "introduce" | "support" | "allow" | "create" | "implement") {
                NoteKind::Added
            } else if lower.starts_with("merge ") || lower.starts_with("bump ") {
                return None;
            } else {
                NoteKind::Changed
            }
        }
    };
    Some((kind, text))
}

/// The notes' lines: shipped features and collected work first, then commits that belong to none of them. Each piece of work shows once.
pub fn collect(work: &[Change], commits: &[(String, String)]) -> Vec<NoteItem> {
    let mut out: Vec<NoteItem> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for w in work {
        let Some((kind, text)) = classify(&w.title) else { continue };
        if out.iter().any(|i| i.text.eq_ignore_ascii_case(&text)) {
            continue;
        }
        names.push(w.from.to_lowercase());
        names.push(w.title.to_lowercase());
        names.extend(w.also.iter().map(|a| a.to_lowercase()));
        out.push(NoteItem { kind, text, from: w.from.clone() });
    }
    names.retain(|n| n.len() >= 2);
    for (sha, subject) in commits {
        let lower = subject.to_lowercase();
        if names.iter().any(|n| lower.contains(n.as_str())) {
            continue;
        }
        let Some((kind, text)) = classify(subject) else { continue };
        if out.iter().any(|i| i.text.eq_ignore_ascii_case(&text)) {
            continue;
        }
        out.push(NoteItem { kind, text, from: sha.chars().take(7).collect() });
    }
    out.sort_by_key(|i| i.kind);
    out
}

fn headings(changelog: &str) -> Vec<(usize, &str)> {
    changelog.lines().filter_map(|l| {
        let level = l.chars().take_while(|c| *c == '#').count();
        ((1..=4).contains(&level) && l[level..].starts_with(' ')).then(|| (level, l[level..].trim()))
    }).collect()
}

fn is_unreleased(heading: &str) -> bool {
    heading.trim_matches(['[', ']']).eq_ignore_ascii_case("unreleased")
}

/// The style a changelog is written in; a repository without one gets Keep a Changelog.
pub fn detect_style(changelog: Option<&str>) -> ChangelogStyle {
    let Some(text) = changelog else { return ChangelogStyle::KeepAChangelog };
    let heads = headings(text);
    let has = |names: &[&str]| heads.iter().any(|(l, h)| *l == 3 && names.iter().any(|n| h.eq_ignore_ascii_case(n)));
    if has(&["Features", "Bug Fixes", "⚠ BREAKING CHANGES", "Minor Changes", "Patch Changes"]) {
        ChangelogStyle::Conventional
    } else if has(&["Added", "Changed", "Fixed", "Removed", "Deprecated", "Security"]) || heads.iter().any(|(l, h)| *l == 2 && is_unreleased(h) && h.starts_with('[')) || text.to_lowercase().contains("keepachangelog.com") {
        ChangelogStyle::KeepAChangelog
    } else if heads.iter().any(|(l, _)| *l == 2) {
        ChangelogStyle::Plain
    } else {
        ChangelogStyle::KeepAChangelog
    }
}

fn section(kind: NoteKind, style: ChangelogStyle) -> &'static str {
    match (style, kind) {
        (ChangelogStyle::Conventional, NoteKind::Added) => "Features",
        (ChangelogStyle::Conventional, NoteKind::Fixed) => "Bug Fixes",
        (ChangelogStyle::Conventional, NoteKind::Changed) => "Changes",
        (_, NoteKind::Added) => "Added",
        (_, NoteKind::Changed) => "Changed",
        (_, NoteKind::Fixed) => "Fixed",
    }
}

fn bullet(changelog: Option<&str>, style: ChangelogStyle) -> char {
    let found = changelog.and_then(|c| c.lines().find_map(|l| l.strip_prefix("- ").map(|_| '-').or_else(|| l.strip_prefix("* ").map(|_| '*'))));
    found.unwrap_or(if style == ChangelogStyle::Conventional { '*' } else { '-' })
}

/// The notes grouped by kind in the changelog's own style, without the release heading.
pub fn render(items: &[NoteItem], style: ChangelogStyle, changelog: Option<&str>) -> String {
    let mark = bullet(changelog, style);
    let mut out = String::new();
    if style == ChangelogStyle::Plain {
        // A flat list says what kind a line is in words, the way such changelogs do.
        let fix_word = changelog.is_some_and(|c| c.lines().any(|l| l.trim_start_matches(['-', '*', ' ']).starts_with("Fix:")));
        for i in items {
            let text = if i.kind == NoteKind::Fixed && fix_word && !i.text.to_lowercase().starts_with("fix") { format!("Fix: {}", lower_first(&i.text)) } else { i.text.clone() };
            out.push_str(&format!("{mark} {text}\n"));
        }
        return out;
    }
    for kind in [NoteKind::Added, NoteKind::Changed, NoteKind::Fixed] {
        let mine: Vec<&NoteItem> = items.iter().filter(|i| i.kind == kind).collect();
        if mine.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("### {}\n\n", section(kind, style)));
        for i in mine {
            out.push_str(&format!("{mark} {}\n", i.text));
        }
    }
    out
}

fn lower_first(s: &str) -> String {
    match s.chars().next() {
        Some(c) => c.to_lowercase().collect::<String>() + &s[c.len_utf8()..],
        None => String::new(),
    }
}

/// `notes` (as `render` wrote them, perhaps edited) parsed back into its sections; lines outside a section come first with no name.
fn sections(notes: &str) -> Vec<(Option<String>, Vec<String>)> {
    let mut out: Vec<(Option<String>, Vec<String>)> = Vec::new();
    for line in notes.lines() {
        if let Some(name) = line.strip_prefix("### ") {
            out.push((Some(name.trim().to_string()), Vec::new()));
        } else if !line.trim().is_empty() {
            if out.is_empty() {
                out.push((None, Vec::new()));
            }
            if let Some(last) = out.last_mut() {
                last.1.push(line.to_string());
            }
        }
    }
    out
}

/// The changelog with the notes under its Unreleased heading: lines join a section that is already there, new sections follow the
/// ones there, and a changelog with no Unreleased heading gets one above its newest release.
pub fn insert(changelog: Option<&str>, notes: &str, style: ChangelogStyle) -> String {
    let notes = notes.trim();
    let Some(old) = changelog.filter(|c| !c.trim().is_empty()) else {
        return format!("# Changelog\n\nAll notable changes to this project are listed here.\n\n## [Unreleased]\n\n{notes}\n");
    };
    let lines: Vec<&str> = old.lines().collect();
    let level2 = |l: &str| l.starts_with("## ");
    let Some(start) = lines.iter().position(|l| level2(l) && is_unreleased(l[3..].trim())) else {
        let at = lines.iter().position(|l| level2(l)).unwrap_or(lines.len());
        let head = if style == ChangelogStyle::KeepAChangelog && old.contains("## [") { "## [Unreleased]" } else { "## Unreleased" };
        let mut out: Vec<String> = lines[..at].iter().map(|l| l.to_string()).collect();
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
        }
        out.push(String::new());
        out.push(head.to_string());
        out.push(String::new());
        out.extend(notes.lines().map(String::from));
        if at < lines.len() {
            out.push(String::new());
            out.extend(lines[at..].iter().map(|l| l.to_string()));
        }
        return out.join("\n") + "\n";
    };
    let end = lines.iter().enumerate().skip(start + 1).find(|(_, l)| level2(l)).map(|(i, _)| i).unwrap_or(lines.len());
    let mut block: Vec<String> = lines[start + 1..end].iter().map(|l| l.to_string()).collect();
    while block.last().is_some_and(|l| l.trim().is_empty()) {
        block.pop();
    }
    for (name, items) in sections(notes) {
        let at = name.as_ref().and_then(|n| block.iter().position(|l| l.strip_prefix("### ").is_some_and(|h| h.trim().eq_ignore_ascii_case(n))));
        match (name, at) {
            (Some(_), Some(head)) => {
                // Newest first, as changelogs read: right under the section's heading.
                let first = (head + 1..block.len()).find(|i| !block[*i].trim().is_empty()).unwrap_or(block.len());
                let first = if first < block.len() && block[first].starts_with("### ") { head + 1 } else { first };
                if first == head + 1 {
                    block.insert(first, String::new());
                    for (n, item) in items.into_iter().enumerate() {
                        block.insert(first + 1 + n, item);
                    }
                } else {
                    for (n, item) in items.into_iter().enumerate() {
                        block.insert(first + n, item);
                    }
                }
            }
            (Some(name), None) => {
                if !block.is_empty() {
                    block.push(String::new());
                }
                block.push(format!("### {name}"));
                block.push(String::new());
                block.extend(items);
            }
            (None, _) => {
                let first = block.iter().position(|l| !l.trim().is_empty()).unwrap_or(block.len());
                for (n, item) in items.into_iter().enumerate() {
                    block.insert(first + n, item);
                }
            }
        }
    }
    let mut out: Vec<String> = lines[..=start].iter().map(|l| l.to_string()).collect();
    out.push(String::new());
    out.extend(block.into_iter().skip_while(|l| l.trim().is_empty()));
    if end < lines.len() {
        out.push(String::new());
        out.extend(lines[end..].iter().map(|l| l.to_string()));
    }
    out.join("\n") + "\n"
}

/// The draft as plain text for a terminal or an agent.
pub fn compact(draft: &NotesDraft) -> String {
    if draft.items.is_empty() {
        return match &draft.since {
            Some(tag) => crate::t!("Nothing to note since {tag}.", "{tag} 뒤로 적을 변경이 없어요."),
            None => crate::t!("Nothing to note yet.", "아직 적을 변경이 없어요."),
        } + "\n";
    }
    let head = match &draft.since {
        Some(tag) => crate::t!("Since {tag}", "{tag} 뒤"),
        None => crate::t!("Everything so far (no tag yet)", "지금까지 전부 (태그 없음)"),
    };
    format!("{head} · {}\n\n{}", draft.path, draft.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: NoteKind, text: &str) -> NoteItem {
        NoteItem { kind, text: text.into(), from: "FEAT-1".into() }
    }

    #[test]
    fn titles_sort_into_added_changed_and_fixed() {
        assert_eq!(classify("feat(cart): saved cards at checkout."), Some((NoteKind::Added, "Saved cards at checkout".into())));
        assert_eq!(classify("fix!: the bag count lagged"), Some((NoteKind::Fixed, "The bag count lagged".into())));
        assert_eq!(classify("Fix the total when a coupon applies"), Some((NoteKind::Fixed, "Fix the total when a coupon applies".into())));
        assert_eq!(classify("Add bulk export of orders"), Some((NoteKind::Added, "Add bulk export of orders".into())));
        assert_eq!(classify("Faster product images"), Some((NoteKind::Changed, "Faster product images".into())));
        assert_eq!(classify("Note: read this"), Some((NoteKind::Changed, "Read this".into())));
        for hidden in ["chore: bump deps", "ci: cache", "docs: typo", "Merge pull request #4 from acme/x", "test(cart): more"] {
            assert_eq!(classify(hidden), None, "{hidden}");
        }
    }

    #[test]
    fn work_comes_first_and_its_own_commits_are_not_listed_again() {
        let work = vec![Change { title: "Bulk export of orders".into(), from: "FEAT-3".into(), also: vec!["feat-3-bulk-export".into(), "#12".into()] }, Change { title: "fix: coupon rounding".into(), from: "ABC-123".into(), also: vec![] }, Change { title: "chore: tidy".into(), from: "FEAT-4".into(), also: vec![] }];
        let commits = vec![
            ("1111111aaaa".to_string(), "FEAT-3: bulk export of orders".to_string()),
            ("2222222bbbb".to_string(), "Merge pull request #12 from acme/feat-3-bulk-export".to_string()),
            ("3333333cccc".to_string(), "fix: coupon rounding (ABC-123)".to_string()),
            ("4444444dddd".to_string(), "feat: dark mode for receipts".to_string()),
            ("5555555eeee".to_string(), "chore: bump deps".to_string()),
        ];
        let items = collect(&work, &commits);
        assert_eq!(items.iter().map(|i| (i.kind, i.text.as_str(), i.from.as_str())).collect::<Vec<_>>(), [(NoteKind::Added, "Dark mode for receipts", "4444444"), (NoteKind::Changed, "Bulk export of orders", "FEAT-3"), (NoteKind::Fixed, "Coupon rounding", "ABC-123")]);
    }

    #[test]
    fn reads_the_style_a_changelog_is_written_in() {
        assert_eq!(detect_style(None), ChangelogStyle::KeepAChangelog);
        assert_eq!(detect_style(Some("# Changelog\n\n## [Unreleased]\n\n## [1.2.0] - 2026-01-31\n\n### Added\n- x\n")), ChangelogStyle::KeepAChangelog);
        assert_eq!(detect_style(Some("# Changelog\n\n## Unreleased\n\n### Added\n\n- x\n")), ChangelogStyle::KeepAChangelog);
        assert_eq!(detect_style(Some("# Changelog\n\n## [1.3.0](https://example.com/compare/v1.2.0...v1.3.0) (2026-02-01)\n\n### Features\n\n* x\n\n### Bug Fixes\n\n* y\n")), ChangelogStyle::Conventional);
        assert_eq!(detect_style(Some("# Changelog\n\n## 2.14.0\n- Saved cards\n- Fix: the bag count\n")), ChangelogStyle::Plain);
    }

    #[test]
    fn renders_in_each_style() {
        let items = vec![item(NoteKind::Added, "Bulk export of orders"), item(NoteKind::Fixed, "Coupon rounding")];
        assert_eq!(render(&items, ChangelogStyle::KeepAChangelog, None), "### Added\n\n- Bulk export of orders\n\n### Fixed\n\n- Coupon rounding\n");
        assert_eq!(render(&items, ChangelogStyle::Conventional, Some("### Features\n\n* x\n")), "### Features\n\n* Bulk export of orders\n\n### Bug Fixes\n\n* Coupon rounding\n");
        assert_eq!(render(&items, ChangelogStyle::Plain, Some("## 2.14.0\n- Saved cards\n- Fix: the bag count\n")), "- Bulk export of orders\n- Fix: coupon rounding\n");
    }

    #[test]
    fn notes_join_the_unreleased_section_newest_first() {
        let old = "# Changelog\n\nIntro.\n\n## Unreleased\n\n### Added\n\n- Old thing\n\n## 1.0.0\n\n### Added\n\n- First\n";
        let notes = "### Added\n\n- New thing\n\n### Fixed\n\n- A bug\n";
        assert_eq!(insert(Some(old), notes, ChangelogStyle::KeepAChangelog), "# Changelog\n\nIntro.\n\n## Unreleased\n\n### Added\n\n- New thing\n- Old thing\n\n### Fixed\n\n- A bug\n\n## 1.0.0\n\n### Added\n\n- First\n");
        let released = "# Changelog\n\n## [1.0.0] - 2026-01-31\n\n### Added\n- First\n";
        assert_eq!(insert(Some(released), notes, ChangelogStyle::KeepAChangelog), "# Changelog\n\n## [Unreleased]\n\n### Added\n\n- New thing\n\n### Fixed\n\n- A bug\n\n## [1.0.0] - 2026-01-31\n\n### Added\n- First\n");
        let plain = "# Changelog\n\n## 2.14.0\n- Saved cards\n";
        assert_eq!(insert(Some(plain), "- Bulk export\n", ChangelogStyle::Plain), "# Changelog\n\n## Unreleased\n\n- Bulk export\n\n## 2.14.0\n- Saved cards\n");
        assert_eq!(insert(Some("# Changelog\n\n## Unreleased\n\n- Older\n\n## 2.14.0\n- Saved cards\n"), "- Bulk export\n", ChangelogStyle::Plain), "# Changelog\n\n## Unreleased\n\n- Bulk export\n- Older\n\n## 2.14.0\n- Saved cards\n");
        assert!(insert(None, notes, ChangelogStyle::KeepAChangelog).starts_with("# Changelog\n\nAll notable changes to this project are listed here.\n\n## [Unreleased]\n\n### Added\n\n- New thing\n"));
    }
}
