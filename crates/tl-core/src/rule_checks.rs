//! Rules turned into checks that block a commit, a push, a ship or a CI run.

use crate::rules::covers;
use serde::{Deserialize, Serialize};

/// Where a repository keeps its checks, committed so CI enforces the same ones.
pub const CONFIG: &str = "threadline/checks.json";
/// Blocks and overrides, one JSON line each, under the git folder so they are never committed.
pub const LOG: &str = "threadline/checks.log";
/// Set to check ids (comma-separated) to let one run through. Honoured for people, never for agents.
pub const OVERRIDE_ENV: &str = "THREADLINE_OVERRIDE";
/// Variables agent CLIs set in the commands they run.
pub const AGENT_ENV: &[&str] = &["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CODEX_SANDBOX", "CODEX_SANDBOX_NETWORK_DISABLED", "CODEX_THREAD_ID", "GEMINI_CLI", "CURSOR_AGENT", "THREADLINE_FEATURE"];
/// Fewer added lines than this never trip a comment-density check.
pub const DENSITY_MIN: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CheckKind {
    /// A regular expression no added line may match, in files matching `paths` (every file when empty).
    DiffPattern { pattern: String, paths: Vec<String> },
    /// A regular expression no commit message may match.
    MessagePattern { pattern: String },
    /// No commits on these branches.
    ProtectBranch { branches: Vec<String> },
    /// A change to a file matching `when` needs a change to one matching `require` too.
    TouchTogether { when: Vec<String>, require: Vec<String>, new_only: bool },
    /// At most this share of added code lines may be comments.
    CommentDensity { max_percent: u32, paths: Vec<String> },
    /// A shell command that must succeed, run at the repository's root.
    Command { run: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleCheck {
    pub id: String,
    /// The rule as written in its file.
    pub rule: String,
    /// The rule file, as the Rules screen lists it.
    pub file: String,
    pub check: CheckKind,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChecksFile {
    #[serde(default)]
    pub checks: Vec<RuleCheck>,
}

impl ChecksFile {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_text(&self) -> String {
        format!("{}\n", serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    PreCommit,
    CommitMsg,
    PrePush,
    /// Threadline's own ship.
    Ship,
    /// `threadline check-rules` in CI.
    Ci,
}

impl Stage {
    pub fn hook(name: &str) -> Option<Self> {
        match name {
            "pre-commit" => Some(Self::PreCommit),
            "commit-msg" => Some(Self::CommitMsg),
            "pre-push" => Some(Self::PrePush),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::PreCommit => "pre-commit",
            Self::CommitMsg => "commit-msg",
            Self::PrePush => "pre-push",
            Self::Ship => "ship",
            Self::Ci => "ci",
        }
    }
}

/// The git hooks Threadline installs.
pub const HOOKS: [&str; 3] = ["pre-commit", "commit-msg", "pre-push"];

/// Whether a kind of check looks at this stage.
pub fn runs_at(check: &CheckKind, stage: Stage) -> bool {
    use Stage::*;
    match check {
        CheckKind::MessagePattern { .. } => matches!(stage, CommitMsg | PrePush | Ship | Ci),
        CheckKind::ProtectBranch { .. } => matches!(stage, PreCommit | PrePush | Ship),
        _ => matches!(stage, PreCommit | PrePush | Ship | Ci),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    pub line: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub path: String,
    pub added: Vec<Added>,
    pub new: bool,
    pub deleted: bool,
}

#[derive(Default)]
pub struct Inputs<'a> {
    pub branch: Option<&'a str>,
    pub changes: &'a [Changed],
    pub messages: &'a [String],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Violation {
    pub check: String,
    pub rule: String,
    pub file: String,
    pub reason: String,
    pub overridden: bool,
}

impl Violation {
    /// One line that names the rule and its file.
    pub fn line(&self) -> String {
        let lead = if self.overridden { "Allowed once" } else { "Blocked by rule" };
        format!("{lead} \"{}\" ({}): {}", self.rule, self.file, self.reason)
    }
}

/// Runs a check's shell command; `Err` carries the last lines it printed.
pub type Runner<'a> = &'a mut dyn FnMut(&str) -> Result<(), String>;

fn regex(pattern: &str) -> Result<regex::Regex, String> {
    regex::RegexBuilder::new(pattern).size_limit(1 << 20).build().map_err(|e| e.to_string())
}

fn in_paths(globs: &[String], path: &str) -> bool {
    globs.is_empty() || globs.iter().any(|g| covers(g, path))
}

fn short(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    format!("{}…", flat.chars().take(max).collect::<String>().trim_end())
}

fn ext(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    if name == "dockerfile" || name == "makefile" {
        return name;
    }
    name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default()
}

/// The comment markers of a file's language; None for files that aren't code.
fn markers(path: &str) -> Option<&'static [&'static str]> {
    const C: &[&str] = &["//", "/*", "*", "*/"];
    const HASH: &[&str] = &["#"];
    const DASH: &[&str] = &["--"];
    const HTML: &[&str] = &["<!--", "//", "/*", "*"];
    match ext(path).as_str() {
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" | "java" | "kt" | "kts" | "go" | "swift" | "c" | "h" | "cc" | "cpp" | "hpp" | "cs" | "scala" | "dart" | "php" | "css" | "scss" | "less" => Some(C),
        "py" | "rb" | "sh" | "bash" | "zsh" | "r" | "pl" | "ex" | "exs" | "nix" | "tf" | "dockerfile" | "makefile" | "yml" | "yaml" | "toml" => Some(HASH),
        "sql" | "lua" | "hs" => Some(DASH),
        "html" | "vue" | "svelte" | "xml" => Some(HTML),
        _ => None,
    }
}

/// Whether an added line of `path` is a comment.
pub fn is_comment(path: &str, text: &str) -> bool {
    let t = text.trim_start();
    if t.starts_with("#!") {
        return false;
    }
    markers(path).is_some_and(|m| m.iter().any(|p| t.starts_with(p)))
}

fn check_one(c: &RuleCheck, input: &Inputs, run: &mut Runner) -> Option<String> {
    match &c.check {
        CheckKind::DiffPattern { pattern, paths } => {
            let re = regex(pattern).ok()?;
            input.changes.iter().filter(|ch| !ch.deleted && in_paths(paths, &ch.path)).find_map(|ch| {
                ch.added.iter().find(|a| re.is_match(&a.text)).map(|a| format!("{}:{} adds `{}`", ch.path, a.line, short(a.text.trim(), 60)))
            })
        }
        CheckKind::MessagePattern { pattern } => {
            let re = regex(pattern).ok()?;
            input.messages.iter().find_map(|m| {
                let hit = re.find(m)?;
                let line = m.lines().find(|l| re.is_match(l)).unwrap_or(hit.as_str());
                Some(format!("the commit message has `{}`", short(line.trim(), 60)))
            })
        }
        CheckKind::ProtectBranch { branches } => {
            let b = input.branch?;
            branches.iter().any(|x| x == b).then(|| format!("commits on {b} aren't allowed; use a branch"))
        }
        CheckKind::TouchTogether { when, require, new_only } => {
            let live: Vec<&Changed> = input.changes.iter().filter(|c| !c.deleted).collect();
            let trigger = live.iter().find(|c| (!new_only || c.new) && when.iter().any(|g| covers(g, &c.path)) && !require.iter().any(|g| covers(g, &c.path)))?;
            let met = input.changes.iter().any(|c| require.iter().any(|g| covers(g, &c.path)));
            (!met).then(|| format!("{} changed without {}", trigger.path, require.join(" or ")))
        }
        CheckKind::CommentDensity { max_percent, paths } => {
            let (mut lines, mut comments) = (0usize, 0usize);
            for ch in input.changes.iter().filter(|c| !c.deleted && markers(&c.path).is_some() && in_paths(paths, &c.path)) {
                for a in ch.added.iter().filter(|a| !a.text.trim().is_empty()) {
                    lines += 1;
                    comments += usize::from(is_comment(&ch.path, &a.text));
                }
            }
            if lines < DENSITY_MIN {
                return None;
            }
            let pct = (comments * 100 / lines) as u32;
            (pct > *max_percent).then(|| format!("{pct}% of {lines} added lines are comments (at most {max_percent}%)"))
        }
        CheckKind::Command { run: command } => run(command).err().map(|out| {
            let last = out.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
            if last.is_empty() { format!("`{}` failed", short(command, 60)) } else { format!("`{}` failed: {}", short(command, 40), short(&last, 80)) }
        }),
    }
}

/// Every check that applies at `stage`, run against what is about to go in. Checks in `allowed` still report, marked overridden.
pub fn evaluate(checks: &[RuleCheck], stage: Stage, input: &Inputs, allowed: &[String], run: Runner) -> Vec<Violation> {
    let mut run = run;
    checks
        .iter()
        .filter(|c| runs_at(&c.check, stage))
        .filter_map(|c| {
            let reason = check_one(c, input, &mut run)?;
            Some(Violation { check: c.id.clone(), rule: c.rule.clone(), file: c.file.clone(), reason, overridden: allowed.iter().any(|a| a == &c.id || a == "all") })
        })
        .collect()
}

/// What is wrong with a check before it is saved.
pub fn validate(c: &RuleCheck) -> Result<(), String> {
    if c.rule.trim().is_empty() {
        return Err(crate::t!("Name the rule this check enforces.", "이 검사가 지킬 규칙을 적어 주세요."));
    }
    let need = |v: &[String], what: &str| if v.iter().all(|s| s.trim().is_empty()) { Err(what.to_string()) } else { Ok(()) };
    match &c.check {
        CheckKind::DiffPattern { pattern, .. } | CheckKind::MessagePattern { pattern } => {
            if pattern.trim().is_empty() {
                return Err(crate::t!("Write the pattern to look for.", "찾을 패턴을 적어 주세요."));
            }
            regex(pattern).map(|_| ()).map_err(|e| crate::t!("That pattern isn't a valid regular expression: {e}", "올바른 정규식이 아니에요: {e}"))
        }
        CheckKind::ProtectBranch { branches } => need(branches, &crate::t!("Name at least one branch.", "브랜치를 하나 이상 적어 주세요.")),
        CheckKind::TouchTogether { when, require, .. } => {
            need(when, &crate::t!("Say which files start the check.", "검사를 시작할 파일을 적어 주세요."))?;
            need(require, &crate::t!("Say which files must change with them.", "같이 바뀌어야 할 파일을 적어 주세요."))
        }
        CheckKind::CommentDensity { max_percent, .. } => {
            if (1..=100).contains(max_percent) { Ok(()) } else { Err(crate::t!("Pick a share between 1 and 100%.", "1에서 100% 사이로 정해 주세요.")) }
        }
        CheckKind::Command { run } => {
            if run.trim().is_empty() { Err(crate::t!("Write the command to run.", "실행할 명령을 적어 주세요.")) } else { Ok(()) }
        }
    }
}

const ID_WORDS: usize = 5;
const ID_LEN: usize = 48;

fn kind_id(check: &CheckKind) -> &'static str {
    match check {
        CheckKind::DiffPattern { .. } => "added-lines",
        CheckKind::MessagePattern { .. } => "commit-message",
        CheckKind::ProtectBranch { .. } => "protected-branch",
        CheckKind::TouchTogether { .. } => "changed-together",
        CheckKind::CommentDensity { .. } => "comment-share",
        CheckKind::Command { .. } => "command",
    }
}

/// Text as a check id: lowercase ASCII words joined by hyphens, Korean romanized. Empty when nothing of it can be written that way.
pub fn id_from(text: &str) -> String {
    let roman = crate::commit::romanize(&text.to_lowercase());
    let mut id = String::new();
    for w in roman.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.len() > 1).take(ID_WORDS) {
        if !id.is_empty() && id.len() + 1 + w.len() > ID_LEN {
            break;
        }
        if !id.is_empty() {
            id.push('-');
        }
        id.push_str(&w[..w.floor_char_boundary(ID_LEN)]);
    }
    id
}

/// An id for a new check: words of its rule, else what kind of check it is; then a number when that is taken.
pub fn new_id(rule: &str, check: &CheckKind, taken: &[String]) -> String {
    let words = id_from(rule);
    let base = if words.is_empty() { kind_id(check).to_string() } else { words };
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// The first word of a sentence that reads as a file name or glob: `__init__.py`, `*.sql`, `app/**/models.py`.
fn file_name_in(rule: &str) -> Option<&str> {
    rule.split_whitespace().map(|w| w.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '*')))).find(|w| {
        let Some((stem, ext)) = w.rsplit_once('.') else { return false };
        !stem.is_empty() && (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '*'))
    })
}

/// A check that would enforce a rule, guessed from its words.
pub fn suggest(rule: &str) -> Option<CheckKind> {
    let lower = rule.to_lowercase();
    let negative = ["never", "don't", "do not", "no ", "avoid", "금지", "하지 마", "하지 말", "않"].iter().any(|w| lower.contains(w));
    if lower.contains("co-authored") || lower.contains("서명") || ((lower.contains(" ai ") || lower.starts_with("no ai") || lower.contains("ai signature")) && (lower.contains("signature") || lower.contains("trailer") || lower.contains("commit"))) {
        return Some(CheckKind::MessagePattern { pattern: "(?im)^co-authored-by:.*(claude|codex|copilot|gpt|gemini|cursor|anthropic|openai)".into() });
    }
    if (lower.contains("main") || lower.contains("master")) && ["commit", "커밋", "push", "푸시"].iter().any(|w| lower.contains(w)) {
        return Some(CheckKind::ProtectBranch { branches: vec!["main".into(), "master".into()] });
    }
    if lower.contains("style={{") {
        return Some(CheckKind::DiffPattern { pattern: r"style=\{\{".into(), paths: vec!["**/*.tsx".into(), "**/*.jsx".into()] });
    }
    let empty = ["empty", "blank", "빈 파일", "비워", "비어"].iter().any(|w| lower.contains(w));
    if empty
        && let Some(name) = rule.split('`').nth(1).map(str::trim).filter(|s| !s.is_empty() && !s.contains(char::is_whitespace) && s.contains('.')).or_else(|| file_name_in(rule))
    {
        let glob = if name.contains('/') || name.contains('*') { name.to_string() } else { format!("**/{name}") };
        return Some(CheckKind::DiffPattern { pattern: r"\S".into(), paths: vec![glob] });
    }
    if lower.contains("comment") || lower.contains("주석") {
        return Some(CheckKind::CommentDensity { max_percent: 20, paths: Vec::new() });
    }
    if negative {
        let span = rule.split('`').nth(1).filter(|s| !s.trim().is_empty() && !s.contains('/'))?;
        return Some(CheckKind::DiffPattern { pattern: regex::escape(span), paths: Vec::new() });
    }
    None
}

/// `git diff -U0` output as the lines each file adds.
pub fn parse_diff(diff: &str) -> Vec<Changed> {
    let mut out: Vec<Changed> = Vec::new();
    let mut next_line = 0u32;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            out.push(Changed::default());
            continue;
        }
        let Some(cur) = out.last_mut() else { continue };
        if line.starts_with("new file mode") {
            cur.new = true;
        } else if line.starts_with("deleted file mode") {
            cur.deleted = true;
        } else if let Some(p) = line.strip_prefix("+++ ") {
            if p != "/dev/null" {
                cur.path = p.strip_prefix("b/").unwrap_or(p).to_string();
            }
        } else if let Some(p) = line.strip_prefix("--- ") {
            if cur.path.is_empty() && p != "/dev/null" {
                cur.path = p.strip_prefix("a/").unwrap_or(p).to_string();
            }
        } else if let Some(h) = line.strip_prefix("@@ ") {
            let plus = h.split_whitespace().find(|p| p.starts_with('+')).unwrap_or("+0");
            next_line = plus[1..].split(',').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        } else if let Some(text) = line.strip_prefix('+') {
            cur.added.push(Added { line: next_line, text: text.to_string() });
            next_line += 1;
        }
    }
    out.retain(|c| !c.path.is_empty());
    out
}

/// A commit message as git will keep it: comment lines and everything below the scissors line dropped.
pub fn clean_message(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.starts_with("# ") && line.contains(">8") {
            break;
        }
        if !line.starts_with('#') {
            out.push(line);
        }
    }
    out.join("\n").trim().to_string()
}

/// One block or override, as the log keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CheckEvent {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub stage: Stage,
    pub check: String,
    pub rule: String,
    pub file: String,
    pub reason: String,
    pub overridden: bool,
    /// An agent's command was blocked.
    #[serde(default)]
    pub agent: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HooksState {
    #[default]
    Off,
    On,
    /// Some hooks lost their lines, usually because another tool rewrote them.
    Partial,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HookManager {
    #[default]
    Git,
    Husky,
    Lefthook,
    /// `core.hooksPath` points somewhere else.
    Custom,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HookFile {
    pub name: String,
    /// Relative to the repository when inside it.
    pub path: String,
    pub exists: bool,
    pub ours: bool,
    /// Threadline's lines run first, then the hook that was there before.
    pub chained: bool,
    /// Committed with the repository, so the change shows up in a diff.
    pub tracked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HooksView {
    pub state: HooksState,
    pub manager: HookManager,
    pub dir: String,
    pub files: Vec<HookFile>,
}

/// A check with what it has blocked lately.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CheckRow {
    pub check: RuleCheck,
    /// Blocks in the last 30 days.
    pub blocked: u32,
    pub overridden: u32,
    /// The newest few, newest first.
    pub last: Vec<CheckEvent>,
    /// Corrections people gave agents about this rule, per week, oldest first.
    pub corrections: Vec<u32>,
}

/// Rules turned into checks, the hooks that run them, and corrections that could become rules.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EnforceView {
    pub checks: Vec<CheckRow>,
    pub hooks: HooksView,
    pub corrections: Vec<crate::corrections::CorrectionCluster>,
    /// Where the checks are kept, as shown.
    pub config: String,
    /// Kept on this Mac, so CI can't read them.
    pub private: bool,
    /// The checks file couldn't be read.
    pub error: Option<String>,
    /// Groups an agent is naming.
    pub naming: Vec<String>,
    /// This copy of Threadline has a command-line tool for the hooks to call.
    pub ready: bool,
    /// A change that adds fewer lines of code than this is never measured by a comment-share check.
    #[serde(default)]
    pub density_min: u32,
}

const DAY_MS: i64 = 86_400_000;

/// Each check with its blocks from the log.
pub fn rows(checks: &[RuleCheck], log: &[CheckEvent], now_ms: i64) -> Vec<CheckRow> {
    checks
        .iter()
        .map(|c| {
            let mine: Vec<&CheckEvent> = log.iter().filter(|e| e.check == c.id).collect();
            let recent = |e: &&&CheckEvent| now_ms - e.at_ms <= 30 * DAY_MS;
            CheckRow {
                check: c.clone(),
                blocked: mine.iter().filter(recent).filter(|e| !e.overridden).count() as u32,
                overridden: mine.iter().filter(recent).filter(|e| e.overridden).count() as u32,
                last: mine.iter().rev().take(3).map(|e| (*e).clone()).collect(),
                corrections: Vec::new(),
            }
        })
        .collect()
}

/// Whether the environment belongs to a command an agent runs.
pub fn by_agent(var: impl Fn(&str) -> Option<String>) -> bool {
    AGENT_ENV.iter().any(|k| var(k).is_some_and(|v| !v.is_empty()))
}

/// The check ids a person let through for this run; agents never get any.
pub fn overrides(var: impl Fn(&str) -> Option<String>) -> Vec<String> {
    if by_agent(&var) {
        return Vec::new();
    }
    var(OVERRIDE_ENV).map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(id: &str, kind: CheckKind) -> RuleCheck {
        RuleCheck { id: id.into(), rule: format!("rule {id}"), file: "AGENTS.md".into(), check: kind }
    }

    fn change(path: &str, lines: &[&str]) -> Changed {
        Changed { path: path.into(), added: lines.iter().enumerate().map(|(i, t)| Added { line: i as u32 + 1, text: t.to_string() }).collect(), new: false, deleted: false }
    }

    fn no_run(_: &str) -> Result<(), String> {
        Ok(())
    }

    #[test]
    fn a_pattern_in_added_lines_blocks_only_in_its_paths() {
        let c = [check("no-inline", CheckKind::DiffPattern { pattern: r"style=\{\{".into(), paths: vec!["**/*.tsx".into()] })];
        let changes = [change("src/App.tsx", &["const a = 1;", "<div style={{ color: 'red' }} />"]), change("docs/x.md", &["style={{"])];
        let v = evaluate(&c, Stage::PreCommit, &Inputs { changes: &changes, ..Inputs::default() }, &[], &mut no_run);
        assert_eq!(v.len(), 1);
        assert!(v[0].reason.starts_with("src/App.tsx:2 adds"), "{}", v[0].reason);
        assert_eq!(v[0].line(), format!("Blocked by rule \"rule no-inline\" (AGENTS.md): {}", v[0].reason));
        let docs_only = [change("docs/x.md", &["style={{"])];
        assert!(evaluate(&c, Stage::PreCommit, &Inputs { changes: &docs_only, ..Inputs::default() }, &[], &mut no_run).is_empty());
    }

    #[test]
    fn an_ai_trailer_in_the_message_blocks_at_commit_msg_not_pre_commit() {
        let c = [check("trailer", suggest("No AI signature in commit messages (Co-Authored-By)").expect("suggests"))];
        let messages = ["feat: add export\n\nCo-Authored-By: Claude <noreply@anthropic.com>".to_string()];
        let input = Inputs { messages: &messages, ..Inputs::default() };
        assert_eq!(evaluate(&c, Stage::CommitMsg, &input, &[], &mut no_run).len(), 1);
        assert!(evaluate(&c, Stage::PreCommit, &input, &[], &mut no_run).is_empty());
        let fine = ["feat: add export\n\nCo-Authored-By: Mina <mina@example.com>".to_string()];
        assert!(evaluate(&c, Stage::CommitMsg, &Inputs { messages: &fine, ..Inputs::default() }, &[], &mut no_run).is_empty());
    }

    #[test]
    fn protected_branches_block_commits_but_not_ci() {
        let c = [check("main", CheckKind::ProtectBranch { branches: vec!["main".into(), "master".into()] })];
        let on_main = Inputs { branch: Some("main"), ..Inputs::default() };
        assert_eq!(evaluate(&c, Stage::PreCommit, &on_main, &[], &mut no_run)[0].reason, "commits on main aren't allowed; use a branch");
        assert!(evaluate(&c, Stage::Ci, &on_main, &[], &mut no_run).is_empty());
        assert!(evaluate(&c, Stage::PreCommit, &Inputs { branch: Some("feat/x"), ..Inputs::default() }, &[], &mut no_run).is_empty());
    }

    #[test]
    fn a_new_doc_needs_the_allowlist_test_touched_too() {
        let c = [check("docs-list", CheckKind::TouchTogether { when: vec!["docs/**/*.md".into()], require: vec!["tests/test_docs_list.py".into()], new_only: true })];
        let mut new_doc = change("docs/guide.md", &["# Guide"]);
        new_doc.new = true;
        let alone = [new_doc.clone()];
        assert_eq!(evaluate(&c, Stage::PreCommit, &Inputs { changes: &alone, ..Inputs::default() }, &[], &mut no_run)[0].reason, "docs/guide.md changed without tests/test_docs_list.py");
        let together = [new_doc, change("tests/test_docs_list.py", &["'guide.md',"])];
        assert!(evaluate(&c, Stage::PreCommit, &Inputs { changes: &together, ..Inputs::default() }, &[], &mut no_run).is_empty());
        let edit = [change("docs/old.md", &["more"])];
        assert!(evaluate(&c, Stage::PreCommit, &Inputs { changes: &edit, ..Inputs::default() }, &[], &mut no_run).is_empty(), "editing a doc isn't adding one");
    }

    #[test]
    fn comment_density_counts_code_lines_only() {
        let c = [check("comments", CheckKind::CommentDensity { max_percent: 20, paths: Vec::new() })];
        let chatty = [change("app/x.py", &["# load the rows", "rows = load()", "# loop over them", "for r in rows:", "    # print each", "    print(r)", "# done", "return rows", ""]), change("README.md", &["# Title"; 20])];
        let v = evaluate(&c, Stage::PreCommit, &Inputs { changes: &chatty, ..Inputs::default() }, &[], &mut no_run);
        assert_eq!(v[0].reason, "50% of 8 added lines are comments (at most 20%)");
        let quiet = [change("src/a.ts", &["const a = 1;", "const b = 2;", "// why: the API rounds", "const c = a + b;", "export { a };", "export { b };", "export { c };", "let d = c;", "let e = d;", "let f = e;"])];
        assert!(evaluate(&c, Stage::PreCommit, &Inputs { changes: &quiet, ..Inputs::default() }, &[], &mut no_run).is_empty());
        assert!(!is_comment("run.sh", "#!/bin/sh"));
    }

    #[test]
    fn a_custom_command_blocks_with_its_last_line() {
        let c = [check("lint", CheckKind::Command { run: "make lint".into() })];
        let mut fails = |_: &str| -> Result<(), String> { Err("checking…\nsrc/a.py:3: E501 line too long\n".into()) };
        let v = evaluate(&c, Stage::Ci, &Inputs::default(), &[], &mut fails);
        assert_eq!(v[0].reason, "`make lint` failed: src/a.py:3: E501 line too long");
    }

    #[test]
    fn an_override_reports_but_marks_the_check_allowed() {
        let c = [check("main", CheckKind::ProtectBranch { branches: vec!["main".into()] })];
        let v = evaluate(&c, Stage::PreCommit, &Inputs { branch: Some("main"), ..Inputs::default() }, &["main".into()], &mut no_run);
        assert!(v[0].overridden && v[0].line().starts_with("Allowed once"));
    }

    #[test]
    fn agents_never_get_an_override() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert_eq!(overrides(env(&[("THREADLINE_OVERRIDE", "main, trailer")])), ["main", "trailer"]);
        assert!(overrides(env(&[("THREADLINE_OVERRIDE", "main"), ("CLAUDECODE", "1")])).is_empty());
        assert!(overrides(env(&[("THREADLINE_OVERRIDE", "main"), ("THREADLINE_FEATURE", "FEAT-2")])).is_empty());
    }

    #[test]
    fn reads_added_lines_from_a_zero_context_diff() {
        let diff = "diff --git a/app/x.py b/app/x.py\nindex 1..2 100644\n--- a/app/x.py\n+++ b/app/x.py\n@@ -3,0 +4,2 @@ def f():\n+    a = 1\n+    b = 2\ndiff --git a/new.md b/new.md\nnew file mode 100644\n--- /dev/null\n+++ b/new.md\n@@ -0,0 +1 @@\n+# New\ndiff --git a/gone.py b/gone.py\ndeleted file mode 100644\n--- a/gone.py\n+++ /dev/null\n@@ -1 +0,0 @@\n-x = 1\n";
        let c = parse_diff(diff);
        assert_eq!(c.len(), 3);
        assert_eq!((c[0].path.as_str(), c[0].added[1].line, c[0].added[1].text.as_str()), ("app/x.py", 5, "    b = 2"));
        assert!(c[1].new && c[1].path == "new.md");
        assert!(c[2].deleted && c[2].path == "gone.py");
    }

    #[test]
    fn suggests_checks_from_rule_words() {
        assert!(matches!(suggest("Never commit directly to main or master"), Some(CheckKind::ProtectBranch { .. })));
        assert!(matches!(suggest("ESLint can't see `style={{` — never use it"), Some(CheckKind::DiffPattern { .. })));
        assert!(matches!(suggest("Keep code comments minimal"), Some(CheckKind::CommentDensity { .. })));
        assert!(matches!(suggest("커밋 메시지에 AI 서명 금지"), Some(CheckKind::MessagePattern { .. })));
        assert_eq!(suggest("Never call `print(` in handlers"), Some(CheckKind::DiffPattern { pattern: r"print\(".into(), paths: Vec::new() }));
        assert_eq!(suggest("Run the tests before a pull request"), None);
    }

    #[test]
    fn messages_lose_comments_and_the_scissors() {
        assert_eq!(clean_message("feat: x\n\nbody\n# Please enter the message\n# ------------------------ >8 ------------------------\ndiff --git"), "feat: x\n\nbody");
    }

    #[test]
    fn ids_come_from_the_rule() {
        let density = CheckKind::CommentDensity { max_percent: 10, paths: Vec::new() };
        assert_eq!(new_id("No AI signature in commit messages", &density, &[]), "no-ai-signature-in-commit");
        assert_eq!(new_id("No AI signature in commit messages", &density, &["no-ai-signature-in-commit".into()]), "no-ai-signature-in-commit-2");
        assert_eq!(new_id("주석 최소화", &density, &[]), "juseok-choesohwa", "a Korean rule gets a readable id, not `check`");
        assert_eq!(new_id("コメントは最小限", &density, &[]), "comment-share", "what can't be romanized is named by its kind");
        assert_eq!(new_id("コメントは最小限", &density, &["comment-share".into()]), "comment-share-2");
        assert_eq!(id_from("  My Check_Name!! "), "my-check-name");
        assert_eq!(suggest("`__init__.py` stays an empty file"), Some(CheckKind::DiffPattern { pattern: r"\S".into(), paths: vec!["**/__init__.py".into()] }));
        assert_eq!(suggest("__init__.py stays an empty file"), Some(CheckKind::DiffPattern { pattern: r"\S".into(), paths: vec!["**/__init__.py".into()] }));
        assert_eq!(suggest("Keep the list empty."), None);
        assert_eq!(suggest("`__init__.py`는 빈 파일로 유지"), Some(CheckKind::DiffPattern { pattern: r"\S".into(), paths: vec!["**/__init__.py".into()] }));
    }

    #[test]
    fn validates_before_saving() {
        assert!(validate(&check("x", CheckKind::DiffPattern { pattern: "(".into(), paths: Vec::new() })).is_err());
        assert!(validate(&check("x", CheckKind::ProtectBranch { branches: vec![" ".into()] })).is_err());
        assert!(validate(&check("x", CheckKind::CommentDensity { max_percent: 0, paths: Vec::new() })).is_err());
        assert!(validate(&check("x", CheckKind::Command { run: "make lint".into() })).is_ok());
    }
}
