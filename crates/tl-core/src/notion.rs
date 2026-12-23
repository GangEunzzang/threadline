//! Notion as a place docs come from and go to: what the app shows and what a repository remembers on this Mac.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The folder imported pages are cached in, as a record path.
pub const DIR: &str = "threadline/notion";
/// The key the repository's Notion state is kept under on this Mac.
pub const STATE_KEY: &str = "notion";
/// How deep child pages are followed below a picked page.
pub const DEPTH: u32 = 3;
/// Raised whenever the reader learns to find more below a page (inside columns, through links and mentions): pages walked by an older one are walked again.
pub const WALK: u32 = 2;
/// Pages read from one source at most.
pub const MAX_PAGES: usize = 300;

pub fn is_notion_path(path: &str) -> bool {
    path.strip_prefix(DIR).is_some_and(|r| r.starts_with('/') && r.ends_with(".md"))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NotionKind {
    #[default]
    Page,
    Database,
}

/// Why Notion couldn't be used, as the card that offers the fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NotionProblem {
    NotConnected,
    /// Notion no longer accepts the token.
    Revoked,
    /// The page or database isn't shared with the integration.
    NotShared,
    RateLimited,
    /// The integration reads but may not change content.
    ReadOnly,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionIssue {
    pub kind: NotionProblem,
    pub message: String,
    /// Seconds Notion asked to wait.
    #[serde(default)]
    pub retry_after: Option<u32>,
    /// The page or database it was about, by title.
    #[serde(default)]
    pub about: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NotionLink {
    Connected,
    /// A token is saved but Notion turned it down.
    Revoked,
    #[default]
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NotionVia {
    /// An internal integration's token, pasted once.
    #[default]
    Token,
    /// Signed in through the browser with a public integration.
    Browser,
}

/// A page or database the integration can see.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionItem {
    pub id: String,
    pub kind: NotionKind,
    pub title: String,
    pub url: String,
    /// The database a row belongs to or the page above, by title, when Notion says.
    #[serde(default)]
    pub within: Option<String>,
    #[serde(default)]
    pub edited: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionConnection {
    pub state: NotionLink,
    pub via: Option<NotionVia>,
    pub workspace: Option<String>,
    /// The workspace's emoji or the address of its picture, when Notion gave one.
    #[serde(default)]
    pub icon: Option<String>,
    /// The integration's own name in Notion.
    pub integration: Option<String>,
    /// Pages and databases shared with the integration, as last counted.
    pub pages: u32,
    pub databases: u32,
    /// More exist than were counted.
    pub more: bool,
    /// Browser sign-in can start: a client ID and secret are saved or shipped.
    pub browser_ready: bool,
    /// The redirect address a public integration must list.
    pub redirect: String,
    pub issue: Option<NotionIssue>,
}

/// Why a page a picked page leads to wasn't read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NotionSkip {
    /// Unticked when choosing what to read.
    LeftOut,
    /// Notion says it isn't shared with the integration, or it was deleted.
    NotShared,
    /// More levels below a picked page than a sync follows.
    TooDeep,
    /// The sync had read as many pages as it reads at most.
    Limit,
    Trashed,
    /// Notion won't hand it to an integration: a linked view of a database, or a page it answers an error for.
    Unreadable,
}

/// A page or database found below a picked page and not read, with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionSkipped {
    pub id: String,
    /// Its title when the page that leads to it says one.
    pub title: Option<String>,
    /// The title of the page that leads to it.
    pub from: String,
    pub reason: NotionSkip,
    /// What Notion answered, when it turned the page down.
    pub detail: Option<String>,
}

impl NotionSkipped {
    /// One line for the command line and the log.
    pub fn line(&self) -> String {
        let why = match self.reason {
            NotionSkip::LeftOut => "left out when choosing what to read".to_string(),
            NotionSkip::NotShared => format!("Notion says it isn't shared with the integration{}", self.detail.as_deref().map(|d| format!(" ({d})")).unwrap_or_default()),
            NotionSkip::TooDeep => format!("more than {DEPTH} levels below a picked page; pick it on its own"),
            NotionSkip::Limit => format!("a sync reads {MAX_PAGES} pages at most"),
            NotionSkip::Trashed => "in Notion's trash".to_string(),
            NotionSkip::Unreadable => format!("Notion won't hand it to an integration{}", self.detail.as_deref().map(|d| format!(": {d}")).unwrap_or_default()),
        };
        format!("{} (under {}) · {why}", self.title.as_deref().unwrap_or(&self.id), self.from)
    }
}

/// A page or database shared with the integration, placed under the shared page or database it sits in. A database's rows are counted, not listed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionSharedItem {
    pub id: String,
    pub kind: NotionKind,
    pub title: String,
    pub icon: Option<String>,
    pub url: String,
    pub parent: Option<String>,
    /// Rows of a database that are shared.
    pub rows: u32,
    /// Read into this repository now; before anything was picked, everything is offered ticked.
    pub picked: bool,
}

/// Everything shared with the integration as a tree, for choosing what a repository reads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionShared {
    pub items: Vec<NotionSharedItem>,
    /// Notion has more than were looked through.
    pub more: bool,
    pub issue: Option<NotionIssue>,
}

/// One page of what the integration can see.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionFound {
    pub items: Vec<NotionItem>,
    pub next: Option<String>,
    pub issue: Option<NotionIssue>,
}

/// A page as Markdown, for agents.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionRead {
    pub title: String,
    pub url: String,
    /// The doc it is kept as here, when it was read in.
    pub path: Option<String>,
    pub markdown: String,
}

/// What signing in through the browser is doing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum NotionSignIn {
    Waiting,
    Done,
    Failed { message: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionSignInStarted {
    pub id: String,
    pub url: String,
}

/// A page or database picked as a source or a destination.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionPlace {
    pub id: String,
    pub kind: NotionKind,
    pub title: String,
    #[serde(default)]
    pub url: String,
}

/// Where a copy stands against the other side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NotionSync {
    #[default]
    Current,
    /// The doc changed here since it was imported or published.
    ChangedHere,
    /// Someone edited the page in Notion while the copy here changed too, or after it was published.
    ChangedInNotion,
    /// The page is gone from Notion or no longer shared.
    Gone,
}

/// A Notion page kept here as a doc.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionDoc {
    pub path: String,
    pub page: String,
    pub title: String,
    pub url: String,
    /// The picked page or database it came in under.
    pub source: String,
    /// Notion's `last_edited_time` when it was read.
    pub edited: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub synced_ms: i64,
    /// A hash of the text written here at that time.
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub state: NotionSync,
    /// Pages right below it, read as docs of their own.
    #[serde(default)]
    pub children: Vec<String>,
    /// The repository's HEAD when the text was taken, so later code changes can flag it.
    #[serde(default)]
    pub head: String,
    /// The page's emoji, or the address of its icon picture.
    #[serde(default)]
    pub icon: Option<String>,
    /// What it sits under in Notion: a page id, or `db:` and a data source id.
    #[serde(default)]
    pub parent: Option<String>,
    /// When edits made here started waiting to reach Notion; none once they are there.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub pending_ms: Option<i64>,
    /// When an edit made here last reached Notion.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub pushed_ms: Option<i64>,
    /// Why the edits are still waiting, when Notion couldn't be reached or asked to slow down.
    #[serde(default)]
    pub push_note: Option<String>,
    /// The person chose their own version over Notion's, so the next send goes ahead.
    #[serde(default)]
    pub force: bool,
    /// Which of `children` the page only links to or mentions; they are read after everything that sits in a page.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub links: Vec<String>,
    /// The version of the reader that last walked this page. An older one found fewer pages below it, so the page is walked again once.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub walk: u32,
}

/// Where a page's edits made here wait until Notion has them.
pub fn mine_path(path: &str) -> String {
    blocks_path(&format!("{path}.mine"))
}

/// Where the ids Notion gave to blocks made here are remembered.
pub fn names_path(path: &str) -> String {
    blocks_path(&format!("{path}.ids"))
}

/// A page made in Notion from here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionCreated {
    /// The doc it is kept as here.
    pub path: String,
    pub url: String,
    pub view: NotionView,
}

/// Where a page's block tree is cached, beside its Markdown.
pub fn blocks_path(path: &str) -> String {
    format!("{path}.blocks")
}

/// Where a database's columns and rows are cached.
pub fn database_path(data_source: &str) -> String {
    blocks_path(&format!("db:{data_source}"))
}

/// A database read from Notion: picked as a source, or found inside a page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionDbRef {
    /// Its data source id, which is what its rows are read from.
    pub id: String,
    /// The database's own id, which is also the id of its block inside a page.
    #[serde(default)]
    pub database: String,
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub source: String,
    /// The page it sits in, when it isn't a picked source itself.
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub rows: u32,
}

/// One step of the way down to a page: the workspace's pages above it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionCrumb {
    pub title: String,
    pub icon: Option<String>,
    /// The doc to open, for a page.
    pub path: Option<String>,
    /// The data source to open, for a database.
    pub database: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionTag {
    pub name: String,
    /// Notion's colour name: `default`, `gray`, `blue`…
    pub color: String,
}

/// One property value of a database row, ready to show, sort and filter.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionCell {
    pub text: String,
    /// Select, status and multi-select values, people and relations.
    pub tags: Vec<NotionTag>,
    pub checked: Option<bool>,
    pub number: Option<f64>,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionColumn {
    pub name: String,
    /// Notion's property type: `title`, `select`, `number`…
    pub kind: String,
    /// The choices of a select, status or multi-select, in Notion's order.
    pub options: Vec<NotionTag>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionRow {
    pub page: String,
    /// The doc this row is kept as here.
    pub path: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub url: String,
    pub cells: BTreeMap<String, NotionCell>,
}

/// A database as a table: its properties as columns and its pages as rows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionDatabase {
    pub id: String,
    pub title: String,
    pub icon: Option<String>,
    pub url: String,
    pub columns: Vec<NotionColumn>,
    pub rows: Vec<NotionRow>,
    pub crumbs: Vec<NotionCrumb>,
}

/// A row's property with its name, shown under the page title.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionProp {
    pub name: String,
    pub kind: String,
    pub cell: NotionCell,
}

/// A page as Notion keeps it: blocks with their types and properties, for a faithful reader.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionPage {
    pub path: String,
    pub page: String,
    pub title: String,
    pub icon: Option<String>,
    pub cover: Option<String>,
    pub url: String,
    pub edited: String,
    /// Notion's block objects, each with its children under its type.
    #[cfg_attr(feature = "ts", ts(type = "unknown[]"))]
    pub blocks: serde_json::Value,
    pub crumbs: Vec<NotionCrumb>,
    pub props: Vec<NotionProp>,
    /// The doc each sub-page is kept as here, by page id.
    #[cfg_attr(feature = "ts", ts(type = "Record<string, string>"))]
    pub pages: BTreeMap<String, String>,
    /// The data source of each database inside the page, by the database's block id.
    #[cfg_attr(feature = "ts", ts(type = "Record<string, string>"))]
    pub databases: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PublishKind {
    Docs,
    Reference,
    Decisions,
    Reports,
    Wiki,
}

impl PublishKind {
    pub const ALL: [PublishKind; 5] = [PublishKind::Docs, PublishKind::Reference, PublishKind::Decisions, PublishKind::Reports, PublishKind::Wiki];

    pub fn key(self) -> &'static str {
        match self {
            PublishKind::Docs => "docs",
            PublishKind::Reference => "reference",
            PublishKind::Decisions => "decisions",
            PublishKind::Reports => "reports",
            PublishKind::Wiki => "wiki",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == s)
    }
}

/// Whether one kind of doc goes to Notion, and where.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionKindView {
    pub kind: PublishKind,
    pub on: bool,
    pub place: Option<NotionPlace>,
    /// Docs of this kind here.
    pub docs: u32,
    /// Of those, already in Notion.
    pub published: u32,
}

/// A doc Threadline put in Notion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionPublished {
    pub path: String,
    pub page: String,
    pub url: String,
    pub title: String,
    /// A hash of the doc's text as it was published.
    pub hash: String,
    /// Notion's `last_edited_time` right after publishing.
    pub edited: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub published_ms: i64,
    /// The person linked an existing page instead of letting Threadline create one.
    #[serde(default)]
    pub linked: bool,
    /// A hash of the page's blocks as Notion gave them back after publishing, to tell a teammate's edit from our own.
    #[serde(default)]
    pub sent: String,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub checked_ms: i64,
    #[serde(default)]
    pub state: NotionSync,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PlanAction {
    Create,
    Update,
    Unchanged,
    /// Can't go out; `note` says why.
    Skip,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PlanItem {
    pub path: String,
    pub title: String,
    pub kind: PublishKind,
    pub action: PlanAction,
    /// Blocks the page will hold, nested ones included.
    pub blocks: u32,
    /// Requests to Notion this takes, for the size limits.
    pub requests: u32,
    /// The destination by title.
    pub place: String,
    pub url: Option<String>,
    pub note: Option<String>,
}

/// What publishing would do, shown before anything is written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PublishPlan {
    pub items: Vec<PlanItem>,
    pub creates: u32,
    pub updates: u32,
    pub unchanged: u32,
    pub skipped: u32,
    pub issue: Option<NotionIssue>,
}

/// What the last publish did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PublishResult {
    pub created: u32,
    pub updated: u32,
    pub failed: Vec<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

/// Both sides of a page that changed in Notion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionDiff {
    pub path: String,
    pub title: String,
    pub url: String,
    pub mine: String,
    pub theirs: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NotionResolve {
    /// The copy here becomes what Notion has.
    Theirs,
    /// The copy here stays; the next publish replaces what Notion has.
    Mine,
}

/// What a repository shows about Notion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NotionView {
    pub connection: NotionConnection,
    pub sources: Vec<NotionPlace>,
    pub docs: Vec<NotionDoc>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub synced_ms: Option<i64>,
    pub syncing: bool,
    /// What the last sync or publish ran into.
    pub issue: Option<NotionIssue>,
    /// Imported pages are kept in the repository's `threadline/notion/` instead of on this Mac only.
    pub in_repo: bool,
    pub kinds: Vec<NotionKindView>,
    pub published: Vec<NotionPublished>,
    /// Published pages whose doc changed wait here for one click instead of being written silently.
    pub keep_in_sync: bool,
    pub waiting: Vec<String>,
    pub publishing: bool,
    pub last_publish: Option<PublishResult>,
    pub databases: Vec<NotionDbRef>,
    /// Edits made here are being sent to Notion right now.
    pub pushing: bool,
    /// What the last sync found below a picked page and didn't read, with why.
    #[serde(default)]
    pub skipped: Vec<NotionSkipped>,
}

/// What a repository remembers about Notion on this Mac.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotionState {
    #[serde(default)]
    pub sources: Vec<NotionPlace>,
    /// Imported pages by page id.
    #[serde(default)]
    pub docs: BTreeMap<String, NotionDoc>,
    #[serde(default)]
    pub synced_ms: Option<i64>,
    #[serde(default)]
    pub in_repo: bool,
    #[serde(default)]
    pub issue: Option<NotionIssue>,
    #[serde(default)]
    pub kinds: BTreeMap<PublishKind, KindSetting>,
    /// Published docs by doc path.
    #[serde(default)]
    pub published: BTreeMap<String, NotionPublished>,
    #[serde(default)]
    pub keep_in_sync: bool,
    #[serde(default)]
    pub last_publish: Option<PublishResult>,
    /// Databases read in, by data source id.
    #[serde(default)]
    pub databases: BTreeMap<String, NotionDbRef>,
    /// Pages and databases below a picked one that the person left out; a sync never reads them.
    #[serde(default)]
    pub excluded: Vec<String>,
    /// What the last sync found below a picked page and didn't read.
    #[serde(default)]
    pub skipped: Vec<NotionSkipped>,
    /// What a sync was reading when it stopped, for the message that says so.
    #[serde(skip)]
    pub at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindSetting {
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub place: Option<NotionPlace>,
}

/// A stable hash of a doc's text, to tell when it changed since it was imported or published.
pub fn text_hash(text: &str) -> String {
    let h = text.trim_end().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
    format!("{h:016x}")
}

/// A file name for a page: its title in lowercase words, then the start of its id so two pages with one title stay apart.
pub fn file_name(title: &str, id: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(60).collect();
    let short: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    if slug.is_empty() { format!("{short}.md") } else { format!("{}-{short}.md", slug.trim_end_matches('-')) }
}

/// Which kind a doc is published as: the wiki and generated reference by where they live, decisions and reports by their folder, the rest as docs.
pub fn publish_kind(path: &str, decisions_dir: &str) -> Option<PublishKind> {
    if is_notion_path(path) {
        return None;
    }
    if crate::wiki::is_wiki_path(path) {
        return Some(PublishKind::Wiki);
    }
    if crate::reference::is_generated_path(path) {
        return Some(PublishKind::Reference);
    }
    let under = |dir: &str| !dir.is_empty() && path.strip_prefix(dir).is_some_and(|r| r.starts_with('/'));
    if under(decisions_dir) || under(crate::decisions::DEFAULT_DIR) || under(crate::decisions::PRIVATE_DIR) {
        return Some(PublishKind::Decisions);
    }
    if under("threadline/reports") || under("docs/reports") {
        return Some(PublishKind::Reports);
    }
    Some(PublishKind::Docs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_files_hashes_text_and_sorts_docs_into_kinds() {
        assert_eq!(file_name("Order flow: v2!", "1f2e3d4c-aaaa"), "order-flow-v2-1f2e3d4c.md");
        assert_eq!(file_name("", "abc-def"), "abcdef.md");
        assert_eq!(file_name("주문 흐름", "12345678-9"), "주문-흐름-12345678.md");
        assert_eq!(text_hash("a\n"), text_hash("a"));
        assert_ne!(text_hash("a"), text_hash("b"));
        assert!(is_notion_path("threadline/notion/a.md") && !is_notion_path("threadline/notion.md"));
        assert_eq!(publish_kind("docs/guide.md", ""), Some(PublishKind::Docs));
        assert_eq!(publish_kind("docs/decisions/0001-x.md", ""), Some(PublishKind::Decisions));
        assert_eq!(publish_kind("adr/0001-x.md", "adr"), Some(PublishKind::Decisions));
        assert_eq!(publish_kind("threadline/wiki/index.md", ""), Some(PublishKind::Wiki));
        assert_eq!(publish_kind("threadline/reference/api.md", ""), Some(PublishKind::Reference));
        assert_eq!(publish_kind("threadline/reports/2026-w51.md", ""), Some(PublishKind::Reports));
        assert_eq!(publish_kind("threadline/notion/a.md", ""), None);
    }
}
