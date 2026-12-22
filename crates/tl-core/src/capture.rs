use crate::term_agent::{hook_outcome, HookCall, HookOutcome, TermAgentState};
use crate::FeatureId;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const DEFAULT_PATTERN: &str = r"[A-Z][A-Z0-9]+-\d+";
pub const DEFAULT_DAYS: u32 = 30;
const MAX_DAYS: u32 = 365;
const MAX_PROMPTS: usize = 400;
const MAX_FILES: usize = 400;
const TITLE_CHARS: usize = 120;
/// A session whose hooks went quiet this long ago while working is taken to have stopped.
const WORKING_FRESH_MS: i64 = 30 * 60_000;
const WAITING_FRESH_MS: i64 = 12 * 3_600_000;
const AREAS_SHOWN: usize = 6;

/// What Threadline collects for one repository from work done outside it. Kept in the app data, per Mac.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CaptureSettings {
    /// The person agreed to collect sessions, commits and pull requests of this repository.
    pub on: bool,
    /// A regular expression for issue keys in branch names, commit subjects and pull request titles.
    pub issue_pattern: String,
    /// How far back git history, pull requests and saved sessions are read.
    pub backfill_days: u32,
    /// Saved sessions that ended before this aren't read: set when what was collected is deleted, so it doesn't come back.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub since_ms: i64,
    /// Project prefixes that count as issue keys (`ENG`, `PAY`). Empty means any prefix the pattern finds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, type = "Array<string>"))]
    pub issue_prefixes: Vec<String>,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self { on: false, issue_pattern: DEFAULT_PATTERN.into(), backfill_days: DEFAULT_DAYS, since_ms: 0, issue_prefixes: Vec::new() }
    }
}

impl CaptureSettings {
    /// An empty pattern goes back to the default; one that isn't a regular expression is refused.
    pub fn cleaned(mut self) -> Result<Self, String> {
        self.issue_pattern = self.issue_pattern.trim().to_string();
        if self.issue_pattern.is_empty() {
            self.issue_pattern = DEFAULT_PATTERN.into();
        }
        Regex::new(&self.issue_pattern).map_err(|e| e.to_string().lines().last().unwrap_or("not a pattern").trim().to_string())?;
        self.backfill_days = self.backfill_days.clamp(1, MAX_DAYS);
        let mut prefixes: Vec<String> = Vec::new();
        for p in self.issue_prefixes.iter().flat_map(|p| p.split([',', ' '])) {
            let p = p.trim().trim_end_matches('-').to_uppercase();
            if !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()) && !prefixes.contains(&p) {
                prefixes.push(p);
            }
        }
        self.issue_prefixes = prefixes;
        Ok(self)
    }

    pub fn keys(&self) -> IssueKeys {
        let pattern = if Regex::new(&self.issue_pattern).is_ok() { self.issue_pattern.as_str() } else { DEFAULT_PATTERN };
        IssueKeys {
            exact: Regex::new(pattern).ok(),
            loose: regex::RegexBuilder::new(pattern).case_insensitive(true).build().ok(),
            only: self.issue_prefixes.iter().map(|p| p.to_uppercase()).collect(),
            common: HashMap::new(),
        }
    }
}

/// Finds issue keys in text; Threadline's own feature ids never count.
pub struct IssueKeys {
    exact: Option<Regex>,
    loose: Option<Regex>,
    /// The prefixes the person named; when there are any, nothing else is a key.
    only: Vec<String>,
    /// How often each prefix shows in the titles of this repository.
    common: HashMap<String, usize>,
}

/// A key is a word of its own: `ABC-5G` is a name with a dash in it, not issue `ABC-5`.
fn stands_alone(text: &str, start: usize, end: usize) -> bool {
    let word = |c: char| c.is_alphanumeric();
    let (head, tail) = (text[start..end].chars().next().is_some_and(word), text[start..end].chars().next_back().is_some_and(word));
    !(head && text[..start].chars().next_back().is_some_and(word)) && !(tail && text[end..].chars().next().is_some_and(word))
}

fn bracketed(text: &str, start: usize, end: usize) -> bool {
    matches!((text[..start].chars().next_back(), text[end..].chars().next()), (Some('('), Some(')')) | (Some('['), Some(']')))
}

/// Words that look like a project prefix in a lower-case branch name but aren't one.
const NOT_PROJECTS: [&str; 30] = [
    "UTF", "SHA", "ISO", "HTTP", "HTTPS", "MD", "ES", "IPV", "OAUTH", "X86", "ARM", "BASE", "RFC", "TLS", "SSL", "WIN", "PY", "PYTHON", "NODE", "JAVA", "JDK", "PHP", "GO", "VUE", "K8S", "S3", "HTML", "CSS", "SQL", "V",
];

fn prefix_of(key: &str) -> &str {
    key.rsplit_once('-').map_or(key, |(prefix, _)| prefix)
}

impl IssueKeys {
    fn allows(&self, key: &str) -> bool {
        let prefix = prefix_of(key);
        if FeatureId::parse(key).is_some() {
            return false;
        }
        if prefix == key {
            return true;
        }
        if self.only.is_empty() { !NOT_PROJECTS.contains(&prefix) } else { self.only.iter().any(|p| p == prefix) }
    }

    /// Every key in the text, with whether it sits alone in brackets, as `(ENG-12)` does at the end of a title.
    fn candidates<'t>(&self, text: &'t str) -> Vec<(&'t str, bool)> {
        let Some(exact) = self.exact.as_ref() else { return Vec::new() };
        exact.find_iter(text).filter(|m| stands_alone(text, m.start(), m.end()) && self.allows(m.as_str())).map(|m| (m.as_str(), bracketed(text, m.start(), m.end()))).collect()
    }

    /// Counts the prefixes these titles use, so a title with two candidates goes to the project the repository works in.
    pub fn learn<'t>(&mut self, texts: impl Iterator<Item = &'t str>) {
        for text in texts {
            for (key, _) in self.candidates(text) {
                *self.common.entry(prefix_of(key).to_string()).or_default() += 1;
            }
        }
    }

    pub fn prefixes(&self) -> HashSet<String> {
        self.common.keys().cloned().chain(self.only.iter().cloned()).collect()
    }

    /// The key of a title: the one in brackets, else the one whose prefix the repository uses most, else the first.
    pub fn first(&self, text: &str) -> Option<String> {
        let all = self.candidates(text);
        let mut best: Option<(&str, (bool, usize))> = None;
        for (key, bracketed) in all {
            let rank = (bracketed, self.common.get(prefix_of(key)).copied().unwrap_or(0));
            if best.is_none_or(|(_, r)| rank > r) {
                best = Some((key, rank));
            }
        }
        best.map(|(key, _)| key.to_string())
    }

    /// Branch names often carry the key in lower case (`mina/eng-12-export`). It counts when titles use the same prefix,
    /// or, with no titles to go by, when it starts a part of the name and isn't a word like `utf-8`.
    pub fn in_branch(&self, branch: &str, prefixes: &HashSet<String>) -> Option<String> {
        if let Some(key) = self.first(branch) {
            return Some(key);
        }
        let exact = self.exact.as_ref()?;
        self.loose.as_ref()?.find_iter(branch).filter(|m| stands_alone(branch, m.start(), m.end())).find_map(|m| {
            let key = m.as_str().to_uppercase();
            let starts_part = m.start() == 0 || branch.as_bytes().get(m.start() - 1) == Some(&b'/');
            let known = if prefixes.is_empty() { starts_part && !NOT_PROJECTS.contains(&prefix_of(&key)) } else { prefixes.contains(prefix_of(&key)) };
            (known && (self.only.is_empty() || self.allows(&key)) && FeatureId::parse(&key).is_none() && exact.find(&key).is_some_and(|x| x.as_str() == key)).then_some(key)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionPrompt {
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub at_ms: Option<i64>,
    /// The first line, shortened.
    pub title: String,
    pub text: String,
}

/// One agent session that ran outside Threadline, in a registered repository or one of its worktrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OutsideSession {
    pub id: String,
    pub agent: String,
    pub cwd: String,
    /// The checkout it ran in: the repository itself or one of its worktrees.
    pub worktree: String,
    pub branch: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ended_ms: Option<i64>,
    pub state: TermAgentState,
    /// What it's waiting on or why it stopped, in its own words.
    pub detail: Option<String>,
    pub prompts: Vec<SessionPrompt>,
    /// Files it changed, as repository paths where they are inside the checkout.
    pub files: Vec<String>,
    /// Read from the agent's saved session rather than reported by its hooks.
    #[serde(default)]
    pub backfilled: bool,
}

/// One hook call from an agent CLI running outside Threadline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaptureCall {
    pub agent: String,
    pub session: String,
    pub cwd: String,
    pub worktree: String,
    pub branch: Option<String>,
    pub hook: HookCall,
    /// The file a tool just wrote.
    pub file: Option<String>,
    pub at_ms: i64,
}

fn short(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TITLE_CHARS {
        return line;
    }
    format!("{}…", line.chars().take(TITLE_CHARS - 1).collect::<String>().trim_end())
}

pub fn prompt(text: &str, at_ms: Option<i64>) -> Option<SessionPrompt> {
    let text = text.trim();
    let title = short(text);
    (!title.is_empty()).then(|| SessionPrompt { at_ms, title, text: text.to_string() })
}

fn relative(file: &str, worktree: &str) -> String {
    file.strip_prefix(worktree).map(|r| r.trim_start_matches('/').to_string()).filter(|r| !r.is_empty()).unwrap_or_else(|| file.to_string())
}

impl OutsideSession {
    pub fn start(call: &CaptureCall) -> Self {
        Self {
            id: call.session.clone(),
            agent: call.agent.clone(),
            cwd: call.cwd.clone(),
            worktree: call.worktree.clone(),
            branch: call.branch.clone(),
            started_ms: call.at_ms,
            updated_ms: call.at_ms,
            ended_ms: None,
            state: TermAgentState::Working,
            detail: None,
            prompts: Vec::new(),
            files: Vec::new(),
            backfilled: false,
        }
    }

    /// Takes in one hook call. True when the state changed in a way worth telling the person: it finished, failed or started waiting.
    pub fn apply(&mut self, call: &CaptureCall) -> bool {
        let before = (self.state, self.detail.clone());
        self.updated_ms = self.updated_ms.max(call.at_ms);
        self.backfilled = false;
        if call.branch.is_some() {
            self.branch = call.branch.clone();
        }
        if let Some(file) = call.file.as_deref().map(|f| relative(f, &self.worktree))
            && !self.files.contains(&file)
            && self.files.len() < MAX_FILES
        {
            self.files.push(file);
        }
        match hook_outcome(&call.hook) {
            HookOutcome::Ignore => return false,
            HookOutcome::Clear => {
                self.ended_ms = Some(call.at_ms);
                if matches!(self.state, TermAgentState::Working | TermAgentState::Waiting) {
                    self.state = TermAgentState::Done;
                    self.detail = None;
                }
                return false;
            }
            HookOutcome::Set { state, detail, .. } => {
                self.ended_ms = None;
                self.state = state;
                self.detail = detail;
            }
        }
        if call.hook.event == "UserPromptSubmit"
            && let Some(p) = call.hook.prompt.as_deref().and_then(|p| prompt(p, Some(call.at_ms)))
            && self.prompts.len() < MAX_PROMPTS
            && self.prompts.last().is_none_or(|last| last.text != p.text || last.at_ms != p.at_ms)
        {
            self.prompts.push(p);
        }
        self.state.calls_you() && (before.0 != self.state || self.state == TermAgentState::Waiting && before.1 != self.detail)
    }

    pub fn title(&self) -> String {
        self.prompts.first().map(|p| p.title.clone()).unwrap_or_default()
    }

    /// What it is doing now, or None once it ended or its hooks went quiet.
    pub fn live(&self, now_ms: i64) -> Option<TermAgentState> {
        if self.backfilled || self.ended_ms.is_some() {
            return None;
        }
        let quiet = now_ms - self.updated_ms;
        match self.state {
            TermAgentState::Working if quiet <= WORKING_FRESH_MS => Some(TermAgentState::Working),
            TermAgentState::Waiting if quiet <= WAITING_FRESH_MS => Some(TermAgentState::Waiting),
            _ => None,
        }
    }

    fn end(&self) -> i64 {
        self.ended_ms.unwrap_or(self.updated_ms)
    }
}

/// One commit, with where it sits in the history.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CommitInfo {
    pub sha: String,
    pub parents: Vec<String>,
    pub subject: String,
    /// The first line of the message's body: for a merge commit of a pull request, its title.
    #[serde(default)]
    pub body: String,
    pub author: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub files: Vec<String>,
}

impl CommitInfo {
    /// A commit of Threadline's own record alone (the map, its changelog, the docs index): bookkeeping, not work to collect.
    pub fn is_own_record(&self) -> bool {
        self.parents.len() < 2 && !self.files.is_empty() && self.files.iter().all(|f| f.starts_with("threadline/"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    Open,
    Draft,
    Merged,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PrInfo {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub number: u64,
    pub title: String,
    /// Empty when the host isn't known.
    pub url: String,
    pub state: PrState,
    pub branch: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    /// The start of its description, when the host listed it.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub body: Option<String>,
}

/// A repository's recent history as git has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    /// Newest first.
    pub commits: Vec<CommitInfo>,
    /// The branch work lands on, e.g. `main`.
    pub default_branch: String,
    /// Tips of the default branch, local and remote.
    pub default_tips: Vec<String>,
    /// Other branches with their tips, local ones first.
    pub branches: Vec<(String, String)>,
}

/// What was read from git, the host and saved agent sessions the last time Threadline looked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backfill {
    pub at_ms: i64,
    pub days: u32,
    pub history: History,
    pub prs: Vec<PrInfo>,
    /// Why the host's pull requests couldn't be listed; they then come from merge commits only.
    pub pr_note: Option<String>,
    pub issue_link: Option<String>,
    pub pr_link: Option<String>,
    /// When saved agent sessions were last read, and how many were found.
    #[serde(default)]
    pub transcripts_at_ms: i64,
    #[serde(default)]
    pub transcripts: u32,
}

/// Where the collected record of one repository is on this Mac and how much it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Stored {
    pub dir: String,
    pub sessions: u32,
    pub prompts: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub bytes: u64,
}

/// Whether an agent's hooks reach Threadline from sessions outside its own terminals.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CaptureAgent {
    pub agent: String,
    pub name: String,
    /// The agent is on this Mac.
    pub found: bool,
    pub ready: bool,
    /// Its hook is in, but the agent won't run it until it is told to trust it.
    #[serde(default)]
    pub untrusted: bool,
}

/// Capture for one repository as Settings shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CaptureView {
    pub settings: CaptureSettings,
    pub stored: Stored,
    pub agents: Vec<CaptureAgent>,
    /// History, pull requests or saved sessions are being read right now.
    pub collecting: bool,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub collected_ms: Option<i64>,
    pub commits: u32,
    pub prs: u32,
    /// Why the host's pull requests couldn't be listed.
    pub pr_note: Option<String>,
    /// Saved agent sessions read from disk.
    pub transcripts: u32,
}

/// Where a commit sits: on the default branch, brought in by a merge, or on a branch that hasn't landed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Place {
    branch: Option<String>,
    pr: Option<u64>,
    merged: bool,
}

fn merged_pr(subject: &str) -> Option<(u64, String)> {
    let rest = subject.strip_prefix("Merge pull request #")?;
    let (number, rest) = rest.split_once(' ')?;
    let branch = rest.strip_prefix("from ")?.trim();
    let branch = branch.split_once('/').map_or(branch, |(_, b)| b);
    Some((number.parse().ok()?, branch.to_string()))
}

fn merged_branch(subject: &str) -> Option<String> {
    let rest = subject.strip_prefix("Merge branch '").or_else(|| subject.strip_prefix("Merge remote-tracking branch '"))?;
    let name = rest.split('\'').next()?;
    Some(name.strip_prefix("origin/").unwrap_or(name).to_string())
}

fn squashed_pr(subject: &str) -> Option<(u64, String)> {
    let subject = subject.trim_end();
    let open = subject.rfind(" (#")?;
    let number = subject[open + 3..].strip_suffix(')')?.parse().ok()?;
    Some((number, subject[..open].to_string()))
}

/// Says for every commit which branch and pull request it belongs to, and synthesises the pull requests the merges name.
fn place(history: &History) -> (HashMap<String, Place>, Vec<PrInfo>) {
    let by: HashMap<&str, &CommitInfo> = history.commits.iter().map(|c| (c.sha.as_str(), c)).collect();
    let mut places: HashMap<String, Place> = HashMap::new();
    let mut prs: Vec<PrInfo> = Vec::new();
    let mut mainline: Vec<&CommitInfo> = Vec::new();
    let mut on_main: HashSet<&str> = HashSet::new();
    for tip in &history.default_tips {
        let mut at = by.get(tip.as_str()).copied();
        while let Some(c) = at {
            if !on_main.insert(c.sha.as_str()) {
                break;
            }
            mainline.push(c);
            at = c.parents.first().and_then(|p| by.get(p.as_str()).copied());
        }
    }
    mainline.sort_by_key(|c| c.at_ms);
    let default = Some(history.default_branch.clone()).filter(|b| !b.is_empty());
    for m in &mainline {
        let mut here = Place { branch: default.clone(), pr: None, merged: true };
        if m.parents.len() > 1 {
            let named = merged_pr(&m.subject);
            let side = Place { branch: named.as_ref().map(|(_, b)| b.clone()).or_else(|| merged_branch(&m.subject)), pr: named.as_ref().map(|(n, _)| *n), merged: true };
            if let Some((number, branch)) = named {
                let title = if m.body.trim().is_empty() { branch.clone() } else { m.body.trim().to_string() };
                prs.push(PrInfo { number, title, url: String::new(), state: PrState::Merged, branch, at_ms: m.at_ms, body: None });
            }
            if side.branch.is_some() {
                here = side.clone();
            }
            let mut stack: Vec<&str> = m.parents[1..].iter().map(String::as_str).collect();
            while let Some(sha) = stack.pop() {
                let Some(c) = by.get(sha) else { continue };
                if on_main.contains(sha) || places.contains_key(sha) {
                    continue;
                }
                places.insert(sha.to_string(), side.clone());
                stack.extend(c.parents.iter().map(String::as_str));
            }
        } else if let Some((number, title)) = squashed_pr(&m.subject) {
            here.pr = Some(number);
            prs.push(PrInfo { number, title, url: String::new(), state: PrState::Merged, branch: String::new(), at_ms: m.at_ms, body: None });
        }
        places.insert(m.sha.clone(), here);
    }
    let mut tips: Vec<(&String, &CommitInfo)> = history.branches.iter().filter_map(|(name, sha)| by.get(sha.as_str()).map(|c| (name, *c))).collect();
    tips.sort_by_key(|(_, c)| c.at_ms);
    for (name, tip) in tips {
        let mut stack = vec![tip.sha.as_str()];
        while let Some(sha) = stack.pop() {
            let Some(c) = by.get(sha) else { continue };
            if places.contains_key(sha) {
                continue;
            }
            places.insert(sha.to_string(), Place { branch: Some(name.clone()), pr: None, merged: false });
            stack.extend(c.parents.iter().map(String::as_str));
        }
    }
    (places, prs)
}

/// How many pull requests are known: the ones the host listed and the ones merge and squash commits name.
pub fn pull_requests(history: &History, listed: &[PrInfo]) -> usize {
    let mut numbers: HashSet<u64> = listed.iter().map(|p| p.number).collect();
    numbers.extend(place(history).1.iter().map(|p| p.number));
    numbers.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ThreadKind {
    /// Everything that names one issue key.
    Issue,
    Branch,
    PullRequest,
}

/// Where a thread stands, most pressing first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ThreadState {
    /// An agent session outside Threadline is waiting for the person.
    Waiting,
    /// An agent session outside Threadline is working.
    Working,
    /// A pull request is open.
    InReview,
    /// Commits on a branch that hasn't landed and has no pull request.
    Local,
    /// Everything it has landed on the default branch.
    Merged,
    /// Sessions only, or pull requests closed without merging.
    Quiet,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AreaCount {
    pub dir: String,
    pub files: u32,
}

/// A session as a thread lists it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ThreadSession {
    pub id: String,
    pub agent: String,
    pub title: String,
    pub branch: Option<String>,
    pub worktree: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub ended_ms: i64,
    /// Its last state; `live` says whether it still holds.
    pub state: TermAgentState,
    pub live: bool,
    pub detail: Option<String>,
    pub prompts: u32,
    pub files: u32,
    /// Commits made on its branch while it ran.
    pub commits: Vec<String>,
    pub backfilled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TimelineKind {
    Session,
    Prompt,
    Commit,
    PrOpened,
    PrMerged,
    PrClosed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TimelineItem {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub kind: TimelineKind,
    pub title: String,
    /// A short sha, `#12`, or the agent.
    pub mark: String,
}

/// Sessions, commits and pull requests of one piece of work, grouped by issue key, else branch, else pull request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WorkThread {
    /// `issue:ENG-482`, `branch:feat/x` or `pr:12`.
    pub id: String,
    pub kind: ThreadKind,
    pub title: String,
    pub issue_key: Option<String>,
    /// The issue in its tracker, when one is connected.
    pub issue_url: Option<String>,
    pub branches: Vec<String>,
    pub state: ThreadState,
    pub sessions: Vec<ThreadSession>,
    pub prs: Vec<PrInfo>,
    pub commits: u32,
    /// Top folders by files changed.
    pub areas: Vec<AreaCount>,
    pub files: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_ms: i64,
    /// The Threadline feature it was adopted into.
    pub adopted: Option<FeatureId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ThreadDetail {
    pub thread: WorkThread,
    /// Newest first.
    pub commits: Vec<CommitInfo>,
    /// Every prompt of every session, with its full text.
    pub prompts: Vec<SessionPrompts>,
    /// Oldest first.
    pub timeline: Vec<TimelineItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionPrompts {
    pub session: String,
    pub prompts: Vec<SessionPrompt>,
}

/// An outside session that is working or waiting right now, for the sidebar and the Brief.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LiveSession {
    pub repo: String,
    pub session: String,
    pub agent: String,
    pub state: TermAgentState,
    pub title: String,
    pub detail: Option<String>,
    pub branch: Option<String>,
    pub thread: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

/// Work Threadline already tracks as its own features: left out of collected threads.
#[derive(Clone, Debug, Default)]
pub struct Native {
    pub branches: HashSet<String>,
    pub prs: HashSet<u64>,
    pub sessions: HashSet<String>,
}

pub struct Inputs<'a> {
    pub settings: &'a CaptureSettings,
    pub history: &'a History,
    /// Pull requests as the host lists them; ones only known from merge commits are added.
    pub prs: &'a [PrInfo],
    pub sessions: &'a [OutsideSession],
    pub native: &'a Native,
    pub adopted: &'a BTreeMap<String, FeatureId>,
    /// `{key}` is replaced by the issue key, `{number}` by its digits.
    pub issue_link: Option<&'a str>,
    /// `{number}` is replaced by the pull request's number, for ones the host didn't list.
    pub pr_link: Option<&'a str>,
    pub now_ms: i64,
}

#[derive(Default)]
struct Group<'a> {
    key: Option<String>,
    branches: Vec<String>,
    sessions: Vec<&'a OutsideSession>,
    commits: Vec<(&'a CommitInfo, Place)>,
    prs: Vec<PrInfo>,
}

fn thread_id(key: Option<&str>, branch: Option<&str>, pr: Option<u64>) -> Option<String> {
    match (key, branch.filter(|b| !b.is_empty()), pr) {
        (Some(k), _, _) => Some(format!("issue:{k}")),
        (None, Some(b), _) => Some(format!("branch:{b}")),
        (None, None, Some(n)) => Some(format!("pr:{n}")),
        _ => None,
    }
}

fn is_native_branch(branch: &str, native: &Native) -> bool {
    branch.starts_with("thread/") || native.branches.contains(branch)
}

fn area_of(file: &str) -> String {
    let parts: Vec<&str> = file.split('/').collect();
    match parts.len() {
        0 | 1 => ".".into(),
        2 => parts[0].to_string(),
        _ => format!("{}/{}", parts[0], parts[1]),
    }
}

fn strip_key(title: &str, key: Option<&str>) -> String {
    let Some(key) = key else { return title.trim().to_string() };
    let rest = title.replacen(key, "", 1);
    let rest = rest.trim().trim_start_matches(['[', ']', '(', ')', ':', '-', '·', ' ']).trim_end_matches(['[', '(', ' ']).trim();
    let rest = rest.replace("[]", "").replace("()", "");
    let rest = rest.trim();
    if rest.is_empty() { title.trim().to_string() } else { rest.to_string() }
}

fn groups<'a>(input: &'a Inputs<'a>) -> (BTreeMap<String, Group<'a>>, HashMap<String, Place>) {
    let mut keys = input.settings.keys();
    let (places, synthesised) = place(input.history);
    let mut prs: Vec<PrInfo> = input.prs.to_vec();
    for mut p in synthesised {
        match prs.iter_mut().find(|x| x.number == p.number) {
            Some(known) => {
                if known.branch.is_empty() {
                    known.branch = p.branch;
                }
            }
            None => {
                if let Some(link) = input.pr_link {
                    p.url = link.replace("{number}", &p.number.to_string());
                }
                prs.push(p);
            }
        }
    }
    prs.retain(|p| !input.native.prs.contains(&p.number) && !is_native_branch(&p.branch, input.native));
    keys.learn(input.history.commits.iter().map(|c| c.subject.as_str()).chain(prs.iter().map(|p| p.title.as_str())));
    let prefixes = keys.prefixes();
    let mut out: BTreeMap<String, Group<'a>> = BTreeMap::new();
    let mut pr_thread: HashMap<u64, String> = HashMap::new();
    let default = input.history.default_branch.as_str();
    for p in prs {
        let key = keys.first(&p.title).or_else(|| keys.in_branch(&p.branch, &prefixes));
        let Some(id) = thread_id(key.as_deref(), Some(p.branch.as_str()).filter(|b| *b != default), Some(p.number)) else { continue };
        pr_thread.insert(p.number, id.clone());
        let g = out.entry(id).or_default();
        g.key = key;
        if !p.branch.is_empty() && !g.branches.contains(&p.branch) {
            g.branches.push(p.branch.clone());
        }
        g.prs.push(p);
    }
    for c in input.history.commits.iter().filter(|c| !c.is_own_record()) {
        let at = places.get(&c.sha).cloned().unwrap_or_default();
        if at.branch.as_deref().is_some_and(|b| is_native_branch(b, input.native)) || at.pr.is_some_and(|n| input.native.prs.contains(&n)) {
            continue;
        }
        let id = match at.pr.and_then(|n| pr_thread.get(&n)) {
            Some(id) => id.clone(),
            None => {
                let key = keys.first(&c.subject).or_else(|| at.branch.as_deref().and_then(|b| keys.in_branch(b, &prefixes)));
                match thread_id(key.as_deref(), at.branch.as_deref(), at.pr) {
                    Some(id) => id,
                    None => continue,
                }
            }
        };
        let g = out.entry(id.clone()).or_default();
        if g.key.is_none() {
            g.key = id.strip_prefix("issue:").map(str::to_string);
        }
        if let Some(b) = at.branch.as_ref().filter(|b| !g.branches.contains(b) && (b.as_str() != default || id.starts_with("branch:"))) {
            g.branches.push(b.clone());
        }
        g.commits.push((c, at));
    }
    for s in input.sessions {
        if input.native.sessions.contains(&s.id) || s.branch.as_deref().is_some_and(|b| is_native_branch(b, input.native)) || s.prompts.is_empty() {
            continue;
        }
        let branch = s.branch.as_deref().filter(|b| !b.is_empty() && *b != "HEAD");
        let key = branch.and_then(|b| keys.in_branch(b, &prefixes)).or_else(|| if branch.is_none_or(|b| b == default) { s.prompts.iter().find_map(|p| keys.first(&p.title)) } else { None });
        let Some(id) = thread_id(key.as_deref(), branch.or(Some(default)), None) else { continue };
        let g = out.entry(id.clone()).or_default();
        if g.key.is_none() {
            g.key = id.strip_prefix("issue:").map(str::to_string);
        }
        if let Some(b) = branch.filter(|b| !g.branches.iter().any(|x| x == b) && (*b != default || id.starts_with("branch:"))) {
            g.branches.push(b.to_string());
        }
        g.sessions.push(s);
    }
    (out, places)
}

fn session_view(s: &OutsideSession, commits: &[(&CommitInfo, Place)], now_ms: i64) -> ThreadSession {
    let live = s.live(now_ms);
    let mut during: Vec<&CommitInfo> = commits
        .iter()
        .filter(|(c, at)| c.parents.len() < 2 && c.at_ms >= s.started_ms && c.at_ms <= s.end() + 60_000 && (s.branch.is_none() || at.branch == s.branch || at.branch.is_none()))
        .map(|(c, _)| *c)
        .collect();
    during.sort_by_key(|c| c.at_ms);
    let during: Vec<String> = during.iter().map(|c| c.sha.chars().take(8).collect()).collect();
    ThreadSession {
        id: s.id.clone(),
        agent: s.agent.clone(),
        title: s.title(),
        branch: s.branch.clone(),
        worktree: s.worktree.clone(),
        started_ms: s.started_ms,
        ended_ms: s.end(),
        state: live.unwrap_or(match s.state {
            TermAgentState::Error => TermAgentState::Error,
            _ => TermAgentState::Done,
        }),
        live: live.is_some(),
        detail: s.detail.clone().filter(|_| live.is_some() || s.state == TermAgentState::Error),
        prompts: s.prompts.len() as u32,
        files: s.files.len() as u32,
        commits: during,
        backfilled: s.backfilled,
    }
}

fn build(id: &str, g: &Group<'_>, input: &Inputs<'_>) -> WorkThread {
    let mut sessions: Vec<ThreadSession> = g.sessions.iter().map(|s| session_view(s, &g.commits, input.now_ms)).collect();
    sessions.sort_by_key(|s| std::cmp::Reverse(s.ended_ms));
    let mut prs = g.prs.clone();
    prs.sort_by_key(|p| p.number);
    let mut files: HashSet<&str> = g.commits.iter().flat_map(|(c, _)| c.files.iter().map(String::as_str)).collect();
    files.extend(g.sessions.iter().flat_map(|s| s.files.iter().map(String::as_str)).filter(|f| !f.starts_with('/')));
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for f in &files {
        *counts.entry(area_of(f)).or_default() += 1;
    }
    let mut areas: Vec<AreaCount> = counts.into_iter().map(|(dir, files)| AreaCount { dir, files }).collect();
    areas.sort_by(|a, b| b.files.cmp(&a.files).then(a.dir.cmp(&b.dir)));
    areas.truncate(AREAS_SHOWN);
    let work: Vec<&CommitInfo> = g.commits.iter().map(|(c, _)| *c).filter(|c| c.parents.len() < 2).collect();
    let times = || g.commits.iter().map(|(c, _)| c.at_ms).chain(g.prs.iter().map(|p| p.at_ms));
    let started_ms = times().chain(g.sessions.iter().map(|s| s.started_ms)).min().unwrap_or(0);
    let updated_ms = times().chain(g.sessions.iter().map(|s| s.end())).max().unwrap_or(0);
    let key = g.key.as_deref();
    let first_seen = |b: &String| {
        let commits = g.commits.iter().filter(|(_, at)| at.branch.as_ref() == Some(b)).map(|(c, _)| c.at_ms);
        let prs = g.prs.iter().filter(|p| p.branch == *b).map(|p| p.at_ms);
        let sessions = g.sessions.iter().filter(|s| s.branch.as_ref() == Some(b)).map(|s| s.started_ms);
        commits.chain(prs).chain(sessions).min().unwrap_or(i64::MAX)
    };
    let mut branches = g.branches.clone();
    branches.sort_by_key(|b| (first_seen(b), b.clone()));
    let on_default = id.strip_prefix("branch:").is_some_and(|b| b == input.history.default_branch);
    let title = on_default
        .then(|| crate::t!("Straight on {}", "{}에 바로 올린 작업", input.history.default_branch))
        .or_else(|| prs.first().map(|p| strip_key(&p.title, key)))
        .or_else(|| work.iter().min_by_key(|c| c.at_ms).map(|c| strip_key(&c.subject, key)))
        .or_else(|| g.sessions.iter().min_by_key(|s| s.started_ms).map(|s| strip_key(&s.title(), key)))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| branches.first().cloned().unwrap_or_else(|| id.to_string()));
    let live: Vec<TermAgentState> = sessions.iter().filter(|s| s.live).map(|s| s.state).collect();
    let state = if live.contains(&TermAgentState::Waiting) {
        ThreadState::Waiting
    } else if !live.is_empty() {
        ThreadState::Working
    } else if prs.iter().any(|p| matches!(p.state, PrState::Open | PrState::Draft)) {
        ThreadState::InReview
    } else if g.commits.iter().any(|(_, at)| !at.merged) {
        ThreadState::Local
    } else if !g.commits.is_empty() || prs.iter().any(|p| p.state == PrState::Merged) {
        ThreadState::Merged
    } else {
        ThreadState::Quiet
    };
    WorkThread {
        id: id.to_string(),
        kind: if key.is_some() {
            ThreadKind::Issue
        } else if id.starts_with("pr:") {
            ThreadKind::PullRequest
        } else {
            ThreadKind::Branch
        },
        title,
        issue_key: g.key.clone(),
        issue_url: key.zip(input.issue_link).map(|(k, link)| link.replace("{key}", k).replace("{number}", k.trim_start_matches('#'))),
        branches,
        state,
        sessions,
        prs,
        commits: work.len() as u32,
        areas,
        files: files.len() as u32,
        started_ms,
        updated_ms,
        adopted: input.adopted.get(id).cloned(),
    }
}

const STATE_ORDER: [ThreadState; 6] = [ThreadState::Waiting, ThreadState::Working, ThreadState::InReview, ThreadState::Local, ThreadState::Merged, ThreadState::Quiet];

/// Every collected thread, the ones with a live session first, then newest activity first.
pub fn threads(input: &Inputs<'_>) -> Vec<WorkThread> {
    let (groups, _) = groups(input);
    let mut out: Vec<WorkThread> = groups.iter().map(|(id, g)| build(id, g, input)).collect();
    let rank = |t: &WorkThread| STATE_ORDER.iter().position(|s| *s == t.state).filter(|i| *i < 2).unwrap_or(2);
    out.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.updated_ms.cmp(&a.updated_ms)));
    out
}

pub fn thread(input: &Inputs<'_>, id: &str) -> Option<ThreadDetail> {
    let (groups, _) = groups(input);
    Some(detail(id, groups.get(id)?, input))
}

/// Every collected thread with its commits, prompts and timeline, for a report over all of them.
pub fn details(input: &Inputs<'_>) -> Vec<ThreadDetail> {
    let (groups, _) = groups(input);
    groups.iter().map(|(id, g)| detail(id, g, input)).collect()
}

fn detail(id: &str, g: &Group<'_>, input: &Inputs<'_>) -> ThreadDetail {
    let thread = build(id, g, input);
    let mut commits: Vec<CommitInfo> = g.commits.iter().map(|(c, _)| (*c).clone()).filter(|c| c.parents.len() < 2).collect();
    commits.sort_by_key(|c| std::cmp::Reverse(c.at_ms));
    let mut timeline: Vec<TimelineItem> = Vec::new();
    for s in &g.sessions {
        timeline.push(TimelineItem { at_ms: s.started_ms, kind: TimelineKind::Session, title: s.title(), mark: s.agent.clone() });
        timeline.extend(s.prompts.iter().skip(1).filter_map(|p| Some(TimelineItem { at_ms: p.at_ms?, kind: TimelineKind::Prompt, title: p.title.clone(), mark: s.agent.clone() })));
    }
    timeline.extend(commits.iter().map(|c| TimelineItem { at_ms: c.at_ms, kind: TimelineKind::Commit, title: c.subject.clone(), mark: c.sha.chars().take(8).collect() }));
    for p in &thread.prs {
        let kind = match p.state {
            PrState::Merged => TimelineKind::PrMerged,
            PrState::Closed => TimelineKind::PrClosed,
            PrState::Open | PrState::Draft => TimelineKind::PrOpened,
        };
        timeline.push(TimelineItem { at_ms: p.at_ms, kind, title: p.title.clone(), mark: format!("#{}", p.number) });
    }
    timeline.sort_by_key(|t| t.at_ms);
    let prompts = g.sessions.iter().map(|s| SessionPrompts { session: s.id.clone(), prompts: s.prompts.clone() }).collect();
    ThreadDetail { thread, commits, prompts, timeline }
}

/// Outside sessions that are working or waiting right now, the waiting ones first.
pub fn live(input: &Inputs<'_>, repo: &str) -> Vec<LiveSession> {
    let (groups, _) = groups(input);
    let mut out: Vec<LiveSession> = groups
        .iter()
        .flat_map(|(id, g)| g.sessions.iter().map(move |s| (id, *s)))
        .filter_map(|(id, s)| {
            let state = s.live(input.now_ms)?;
            Some(LiveSession { repo: repo.to_string(), session: s.id.clone(), agent: s.agent.clone(), state, title: s.prompts.last().map(|p| p.title.clone()).unwrap_or_default(), detail: s.detail.clone(), branch: s.branch.clone(), thread: id.clone(), at_ms: s.updated_ms })
        })
        .collect();
    out.sort_by_key(|s| (s.state != TermAgentState::Waiting, std::cmp::Reverse(s.at_ms)));
    out
}

/// What a search for an issue key, a pull request or its address, or a branch is looking for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    Key(String),
    Pr(u64),
    Text(String),
}

pub fn wanted(query: &str, keys: &IssueKeys) -> Wanted {
    let q = query.trim();
    let number = |s: &str| s.trim_start_matches('#').parse::<u64>().ok();
    if q.contains("://") {
        let path = q.split(['?', '#']).next().unwrap_or(q);
        let parts: Vec<&str> = path.split('/').collect();
        if let Some(i) = parts.iter().position(|p| matches!(*p, "pull" | "pulls" | "merge_requests" | "pull-requests" | "pullrequest"))
            && let Some(n) = parts.get(i + 1).and_then(|n| number(n))
        {
            return Wanted::Pr(n);
        }
        if let Some(key) = keys.first(path) {
            return Wanted::Key(key);
        }
    }
    if let Some(key) = keys.first(&q.to_uppercase()).filter(|k| k.eq_ignore_ascii_case(q)) {
        return Wanted::Key(key);
    }
    if let Some(n) = number(q).filter(|_| q.starts_with('#') || q.chars().all(|c| c.is_ascii_digit())) {
        return Wanted::Pr(n);
    }
    Wanted::Text(q.to_lowercase())
}

pub fn find(threads: Vec<WorkThread>, want: &Wanted) -> Vec<WorkThread> {
    threads
        .into_iter()
        .filter(|t| match want {
            Wanted::Key(k) => t.issue_key.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(k)),
            Wanted::Pr(n) => t.prs.iter().any(|p| p.number == *n),
            Wanted::Text(q) => !q.is_empty() && (t.title.to_lowercase().contains(q) || t.branches.iter().any(|b| b.to_lowercase().contains(q)) || t.id.to_lowercase().contains(q)),
        })
        .collect()
}

/// The description an adopted thread's feature starts from: what was done, so the spec can pick it up.
pub fn adoption_brief(d: &ThreadDetail) -> String {
    let t = &d.thread;
    let mut out = match &t.issue_key {
        Some(k) => format!("{k} {}", t.title),
        None => t.title.clone(),
    };
    out.push_str("\n\nCollected from work done outside Threadline.");
    if let Some(url) = &t.issue_url {
        out.push_str(&format!("\nIssue: {url}"));
    }
    if !t.branches.is_empty() {
        out.push_str(&format!("\nBranches: {}", t.branches.join(", ")));
    }
    for p in &t.prs {
        let state = match p.state {
            PrState::Merged => "merged",
            PrState::Open => "open",
            PrState::Draft => "draft",
            PrState::Closed => "closed",
        };
        out.push_str(&format!("\n- #{} {} ({state})", p.number, p.title));
    }
    if !t.areas.is_empty() {
        let areas: Vec<String> = t.areas.iter().map(|a| format!("{} ({})", a.dir, a.files)).collect();
        out.push_str(&format!("\nChanged: {}", areas.join(", ")));
    }
    let asked: Vec<&str> = d.prompts.iter().flat_map(|s| s.prompts.iter().map(|p| p.title.as_str())).take(8).collect();
    if !asked.is_empty() {
        out.push_str("\n\nWhat was asked:");
        for a in asked {
            out.push_str(&format!("\n- {a}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_of_threadlines_own_record_is_not_collected_work() {
        assert!(commit("m1", &["a"], "Draft the domain map", 1, &["threadline/domains.json", "threadline/map-changelog.md"]).is_own_record());
        assert!(!commit("m2", &["a"], "Add the map and a screen", 1, &["threadline/map.json", "app/orders/models.py"]).is_own_record());
        assert!(!commit("m3", &["a", "b"], "Merge", 1, &["threadline/map.json"]).is_own_record());
        assert!(!commit("m4", &["a"], "Empty", 1, &[]).is_own_record());
    }

    fn commit(sha: &str, parents: &[&str], subject: &str, at: i64, files: &[&str]) -> CommitInfo {
        CommitInfo { sha: sha.into(), parents: parents.iter().map(|p| p.to_string()).collect(), subject: subject.into(), body: String::new(), author: "Mina".into(), at_ms: at, files: files.iter().map(|f| f.to_string()).collect() }
    }

    fn call(session: &str, event: &str, at: i64) -> CaptureCall {
        CaptureCall { agent: "claude_code".into(), session: session.into(), cwd: "/r".into(), worktree: "/r".into(), branch: Some("feature/ENG-482-export".into()), hook: HookCall { event: event.into(), ..Default::default() }, file: None, at_ms: at }
    }

    /// main: a ← M1 (PR 31, two commits) ← M2 (PR 32, one commit) ← s (squash PR 33) ← d (direct); plus an unmerged branch and a native one.
    fn history() -> History {
        let mut m1 = commit("m1", &["a", "b2"], "Merge pull request #31 from acme/feature/ENG-482-export", 300, &[]);
        m1.body = "ENG-482 Export orders as CSV".into();
        let mut m2 = commit("m2", &["m1", "c1"], "Merge pull request #32 from acme/feature/ENG-482-channels", 500, &[]);
        m2.body = "Filter the export by status (ENG-482)".into();
        History {
            commits: vec![
                commit("t1", &["d"], "FEAT-3: Add a coupon field", 900, &["app/cart/coupon.py"]),
                commit("u2", &["u1"], "wip retry", 800, &["app/orders/retry.py", "tests/orders/test_retry.py"]),
                commit("u1", &["d"], "retry failed exports", 750, &["app/orders/retry.py"]),
                commit("d", &["s"], "Bump the linter", 700, &["pyproject.toml"]),
                commit("s", &["m2"], "ENG-507 Fix order total rounding (#33)", 600, &["app/billing/service.py", "tests/billing/test_service.py"]),
                m2,
                commit("c1", &["m1"], "csv and json", 450, &["app/orders/csv.py", "app/orders/json.py", "worker/tasks/export.py"]),
                m1,
                commit("b2", &["b1"], "schedule", 250, &["app/orders/schedule.py", "tests/orders/test_schedule.py"]),
                commit("b1", &["a"], "review", 200, &["app/orders/review.py", "app/acl/rules.py"]),
                commit("a", &[], "Start", 100, &["README.md"]),
            ],
            default_branch: "main".into(),
            default_tips: vec!["d".into()],
            branches: vec![("feature/ENG-482-retry".into(), "u2".into()), ("thread/feat-3-coupon".into(), "t1".into())],
        }
    }

    fn inputs<'a>(settings: &'a CaptureSettings, history: &'a History, prs: &'a [PrInfo], sessions: &'a [OutsideSession], native: &'a Native, adopted: &'a BTreeMap<String, FeatureId>) -> Inputs<'a> {
        Inputs { settings, history, prs, sessions, native, adopted, issue_link: Some("https://linear.app/acme/issue/{key}"), pr_link: Some("https://github.com/acme/api/pull/{number}"), now_ms: 1_000 }
    }

    #[test]
    fn hook_calls_build_a_session() {
        let mut first = call("s1", "UserPromptSubmit", 10);
        first.hook.prompt = Some("Add an order export\n\nwith a preview step".into());
        let mut s = OutsideSession::start(&first);
        assert!(!s.apply(&first));
        assert_eq!((s.state, s.title().as_str(), s.prompts[0].text.as_str()), (TermAgentState::Working, "Add an order export", "Add an order export\n\nwith a preview step"));
        let mut edit = call("s1", "PostToolUse", 20);
        edit.file = Some("/r/app/orders/export.py".into());
        s.apply(&edit);
        s.apply(&edit);
        assert_eq!(s.files, ["app/orders/export.py"]);
        let mut ask = call("s1", "Notification", 30);
        ask.hook.message = Some("Claude needs your permission to use Bash".into());
        ask.hook.kind = Some("permission_prompt".into());
        assert!(s.apply(&ask), "waiting calls the person");
        assert_eq!(s.live(40), Some(TermAgentState::Waiting));
        assert!(s.apply(&call("s1", "Stop", 50)));
        assert_eq!(s.live(60), None, "a finished turn isn't live");
        let mut again = call("s1", "UserPromptSubmit", 70);
        again.hook.prompt = Some("now the tests".into());
        s.apply(&again);
        assert_eq!(s.live(80), Some(TermAgentState::Working));
        assert_eq!(s.live(80 + WORKING_FRESH_MS + 1), None, "hooks that went quiet stop counting");
        s.apply(&call("s1", "SessionEnd", 90));
        assert_eq!((s.ended_ms, s.state, s.prompts.len()), (Some(90), TermAgentState::Done, 2));
    }

    #[test]
    fn commits_prs_and_sessions_group_by_issue_then_branch_then_pr() {
        let settings = CaptureSettings::default();
        let history = history();
        let mut first = call("s1", "UserPromptSubmit", 190);
        first.hook.prompt = Some("Build the preview step".into());
        let mut s1 = OutsideSession::start(&first);
        s1.apply(&first);
        s1.apply(&call("s1", "Stop", 260));
        s1.apply(&call("s1", "SessionEnd", 261));
        let mut on_main = call("s2", "UserPromptSubmit", 990);
        on_main.branch = Some("main".into());
        on_main.hook.prompt = Some("why is the linter slow".into());
        let mut s2 = OutsideSession::start(&on_main);
        s2.apply(&on_main);
        let sessions = [s1, s2];
        let prs = [PrInfo { number: 34, title: "Retry failed exports".into(), url: "https://github.com/acme/api/pull/34".into(), state: PrState::Open, branch: "feature/ENG-482-retry".into(), at_ms: 810 , body: None }];
        let (native, adopted) = (Native::default(), BTreeMap::new());
        let input = inputs(&settings, &history, &prs, &sessions, &native, &adopted);
        let all = threads(&input);
        let ids: Vec<&str> = all.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["branch:main", "issue:ENG-482", "issue:ENG-507"], "the live one first, then newest; Threadline's own branch is left out");

        let export = &all[1];
        assert_eq!((export.kind, export.state, export.title.as_str()), (ThreadKind::Issue, ThreadState::InReview, "Export orders as CSV"));
        assert_eq!(export.prs.iter().map(|p| (p.number, p.state)).collect::<Vec<_>>(), [(31, PrState::Merged), (32, PrState::Merged), (34, PrState::Open)]);
        assert_eq!(export.prs[0].url, "https://github.com/acme/api/pull/31", "pull requests only git knows get an address from the remote");
        assert_eq!(export.commits, 5, "merge commits aren't counted as work");
        assert_eq!(export.issue_url.as_deref(), Some("https://linear.app/acme/issue/ENG-482"));
        assert_eq!(export.branches, ["feature/ENG-482-export", "feature/ENG-482-channels", "feature/ENG-482-retry"]);
        assert_eq!(export.areas[0], AreaCount { dir: "app/orders".into(), files: 5 });
        assert_eq!(export.files, 9);
        assert_eq!(export.sessions.len(), 1);
        assert_eq!(export.sessions[0].commits, ["b1", "b2"], "commits on its branch while it ran");

        let rounding = &all[2];
        assert_eq!((rounding.title.as_str(), rounding.state, rounding.prs[0].number), ("Fix order total rounding", ThreadState::Merged, 33));
        let main = &all[0];
        assert_eq!((main.kind, main.state, main.commits, main.sessions.len(), main.title.as_str()), (ThreadKind::Branch, ThreadState::Working, 2, 1, "Straight on main"));

        let detail = thread(&input, "issue:ENG-482").expect("the thread");
        let kinds: Vec<TimelineKind> = detail.timeline.iter().map(|t| t.kind).collect();
        assert_eq!(kinds[..3], [TimelineKind::Session, TimelineKind::Commit, TimelineKind::Commit]);
        assert!(kinds.contains(&TimelineKind::PrMerged) && kinds.contains(&TimelineKind::PrOpened));
        assert_eq!(detail.prompts[0].prompts[0].text, "Build the preview step");
        assert!(adoption_brief(&detail).starts_with("ENG-482 Export orders as CSV\n\nCollected from work done outside Threadline."));

        let now = live(&input, "/r");
        assert_eq!(now.iter().map(|l| (l.session.as_str(), l.thread.as_str(), l.state)).collect::<Vec<_>>(), [("s2", "branch:main", TermAgentState::Working)]);
    }

    #[test]
    fn a_custom_pattern_and_native_work_change_the_grouping() {
        let settings = CaptureSettings { issue_pattern: r"#\d+".into(), ..Default::default() }.cleaned().expect("a pattern");
        let history = History {
            commits: vec![commit("y", &["x"], "Fix the cart total #88", 20, &["src/cart.ts"]), commit("x", &[], "Start", 10, &["README.md"])],
            default_branch: "main".into(),
            default_tips: vec!["y".into()],
            branches: Vec::new(),
        };
        let native = Native::default();
        let mut adopted = BTreeMap::new();
        adopted.insert("issue:#88".to_string(), FeatureId::from_number(4));
        let input = inputs(&settings, &history, &[], &[], &native, &adopted);
        let all = threads(&input);
        assert_eq!(all[0].issue_key.as_deref(), Some("#88"));
        assert_eq!(all[0].adopted, Some(FeatureId::from_number(4)));
        assert!(CaptureSettings { issue_pattern: "([A-Z".into(), ..Default::default() }.cleaned().is_err());
        assert_eq!(CaptureSettings { issue_pattern: "  ".into(), backfill_days: 9_999, on: true, since_ms: 7, issue_prefixes: vec![" eng, pay-".into(), "ENG".into(), "no good".into()] }.cleaned().expect("defaults"),
            CaptureSettings { on: true, issue_pattern: DEFAULT_PATTERN.into(), backfill_days: 365, since_ms: 7, issue_prefixes: vec!["ENG".into(), "PAY".into(), "NO".into(), "GOOD".into()] }
        );
    }

    #[test]
    fn lower_case_keys_in_branch_names_join_their_issue() {
        let keys = CaptureSettings::default().keys();
        let known: HashSet<String> = ["ENG".to_string()].into();
        assert_eq!(keys.in_branch("mina/eng-88-be-export", &known).as_deref(), Some("ENG-88"));
        assert_eq!(keys.in_branch("fix/utf-8-names", &known), None, "not a prefix the titles use");
        assert_eq!(keys.in_branch("feature/ENG-7-export", &HashSet::new()).as_deref(), Some("ENG-7"));
        assert_eq!(keys.in_branch("mina/pay-12-refund", &HashSet::new()).as_deref(), Some("PAY-12"), "with no titles to go by, a key that starts a part counts");
        assert_eq!(keys.in_branch("fix/utf-8-names", &HashSet::new()), None);
        assert_eq!(keys.in_branch("thread/feat-3-coupon", &HashSet::new()), None);

        let settings = CaptureSettings::default();
        let mut merge = commit("m", &["a", "b"], "Merge pull request #9 from acme/mina/eng-12-export-rows", 30, &[]);
        merge.body = "Export rows".into();
        let history = History {
            commits: vec![commit("s", &["m"], "fix: header order (ENG-12) (#10)", 40, &["app/export/csv.py"]), merge, commit("b", &["a"], "export rows", 20, &["app/export/rows.py"]), commit("a", &[], "Start", 10, &[])],
            default_branch: "main".into(),
            default_tips: vec!["s".into()],
            branches: Vec::new(),
        };
        let mut hook = call("s9", "UserPromptSubmit", 15);
        hook.branch = Some("mina/eng-12-export-rows".into());
        hook.hook.prompt = Some("export the rows".into());
        let mut session = OutsideSession::start(&hook);
        session.apply(&hook);
        let sessions = [session];
        let (native, adopted) = (Native::default(), BTreeMap::new());
        let input = inputs(&settings, &history, &[], &sessions, &native, &adopted);
        let all = threads(&input);
        let issue = all.iter().find(|t| t.id == "issue:ENG-12").expect("one thread for the issue");
        assert_eq!((issue.prs.len(), issue.commits, issue.sessions.len(), issue.title.as_str()), (2, 2, 1, "Export rows"));
    }

    #[test]
    fn a_name_with_a_dash_is_not_an_issue_key() {
        let mut keys = CaptureSettings::default().keys();
        assert_eq!(keys.first("feat: ABC-5G results lookup"), None, "letters after the number");
        assert_eq!(keys.first("feat: xABC-5 results"), None, "letters before the prefix");
        assert_eq!(keys.first("feat: ABC-5G results lookup (XYZ-123)").as_deref(), Some("XYZ-123"));
        assert_eq!(keys.first("ABC-5: fix. Also ABC-5, ABC-5-hotfix and ABC-5_x").as_deref(), Some("ABC-5"));
        assert_eq!(keys.first("fix: UTF-8 names in SHA-256 sums"), None, "words that only look like a project");
        assert_eq!(keys.first("OPS-7 follow-up [XYZ-9]").as_deref(), Some("XYZ-9"), "the bracketed key wins");
        assert_eq!(keys.first("OPS-7 and XYZ-9").as_deref(), Some("OPS-7"), "else the first");
        keys.learn(["fix: a (XYZ-1)", "fix: b (XYZ-2)", "chore: OPS-3"].into_iter());
        assert_eq!(keys.first("OPS-7 and XYZ-9").as_deref(), Some("XYZ-9"), "the prefix the repository uses most");
        assert_eq!(keys.in_branch("mina/abc-5g-results", &keys.prefixes()), None);
        assert_eq!(keys.in_branch("mina/xyz-5-results", &keys.prefixes()).as_deref(), Some("XYZ-5"));

        let only = CaptureSettings { issue_prefixes: vec!["XYZ".into(), "SHA".into()], ..Default::default() }.keys();
        assert_eq!(only.first("OPS-7 then XYZ-9").as_deref(), Some("XYZ-9"), "only the prefixes that were named");
        assert_eq!(only.first("OPS-7 alone"), None);
        assert_eq!(only.first("SHA-256").as_deref(), Some("SHA-256"), "a named prefix counts whatever it looks like");
        assert_eq!(only.in_branch("mina/ops-7-x", &only.prefixes()), None);

        let numbers = CaptureSettings { issue_pattern: r"#\d+".into(), ..Default::default() }.keys();
        assert_eq!(numbers.first("Fix PR#88 again").as_deref(), Some("#88"));
    }

    #[test]
    fn a_product_name_in_a_title_does_not_split_the_thread() {
        let settings = CaptureSettings::default();
        let history = History {
            commits: vec![commit("b", &["a"], "feat: ABC-5G results lookup (XYZ-123) (#4)", 20, &["app/results.py"]), commit("a", &[], "feat: ABC-5G export (XYZ-123) (#3)", 10, &["app/export.py"])],
            default_branch: "main".into(),
            default_tips: vec!["b".into()],
            branches: Vec::new(),
        };
        let (native, adopted) = (Native::default(), BTreeMap::new());
        let all = threads(&inputs(&settings, &history, &[], &[], &native, &adopted));
        assert_eq!(all.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["issue:XYZ-123"]);
        assert_eq!(all[0].title, "feat: ABC-5G export", "the name stays whole in the title");
    }

    #[test]
    fn finds_threads_by_key_number_or_address() {
        let keys = CaptureSettings::default().keys();
        assert_eq!(wanted("eng-482", &keys), Wanted::Key("ENG-482".into()));
        assert_eq!(wanted("https://linear.app/acme/issue/ENG-482/exports", &keys), Wanted::Key("ENG-482".into()));
        assert_eq!(wanted("https://acme.atlassian.net/browse/PAY-7", &keys), Wanted::Key("PAY-7".into()));
        assert_eq!(wanted("https://github.com/acme/api/pull/32/files", &keys), Wanted::Pr(32));
        assert_eq!(wanted("#34", &keys), Wanted::Pr(34));
        assert_eq!(wanted("retry", &keys), Wanted::Text("retry".into()));
        assert_eq!(keys.first("FEAT-12: Add a coupon field"), None, "Threadline's own ids aren't issue keys");
        let settings = CaptureSettings::default();
        let history = history();
        let (native, adopted) = (Native::default(), BTreeMap::new());
        let input = inputs(&settings, &history, &[], &[], &native, &adopted);
        assert_eq!(find(threads(&input), &Wanted::Pr(32)).iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["issue:ENG-482"]);
        assert_eq!(pull_requests(&history, &[]), 3, "known from merge and squash commits alone");
        assert_eq!(find(threads(&input), &Wanted::Key("eng-507".into())).len(), 1);
        assert_eq!(find(threads(&input), &Wanted::Text("retry".into())).len(), 1);
    }
}
