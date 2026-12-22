//! Confluence as a place docs are read from and written to: what the app shows and what a repository remembers on this Mac.

use crate::notion::{NotionCrumb, NotionLink, NotionVia};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The folder pages read from Confluence are cached in, as a record path.
pub const DIR: &str = "threadline/confluence";
/// The key the repository's Confluence state is kept under on this Mac.
pub const STATE_KEY: &str = "confluence";
/// Pages read from one source at most.
pub const MAX_PAGES: usize = 500;

pub fn is_confluence_path(path: &str) -> bool {
    path.strip_prefix(DIR).is_some_and(|r| r.starts_with('/') && r.ends_with(".md"))
}

/// Where a page's document is cached as Confluence keeps it, beside its Markdown.
pub fn adf_path(path: &str) -> String {
    format!("{path}.adf")
}

/// Why Confluence couldn't be used, as the card that offers the fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConfluenceProblem {
    NotConnected,
    /// Confluence no longer accepts the token.
    Revoked,
    /// The page or space is gone, or this account can't see it.
    NotFound,
    RateLimited,
    /// Someone saved a newer version first.
    Conflict,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceIssue {
    pub kind: ConfluenceProblem,
    pub message: String,
    /// Seconds Confluence asked to wait.
    #[serde(default)]
    pub retry_after: Option<u32>,
    #[serde(default)]
    pub about: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceConnection {
    pub state: NotionLink,
    pub via: Option<NotionVia>,
    /// The site's address, like `https://acme.atlassian.net`.
    pub site: Option<String>,
    /// Who the token belongs to, by display name.
    pub user: Option<String>,
    pub email: Option<String>,
    /// Spaces this account can see, as last counted.
    pub spaces: u32,
    /// Browser sign-in can start: an OAuth app's client ID and secret are saved.
    pub browser_ready: bool,
    /// The callback address an OAuth app must list.
    pub redirect: String,
    pub issue: Option<ConfluenceIssue>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceSpace {
    pub id: String,
    pub key: String,
    pub name: String,
    pub url: String,
    /// `global`, `personal`…
    pub kind: String,
}

/// A page found by search.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceItem {
    pub id: String,
    pub title: String,
    /// The space it is in, by name.
    pub space: String,
    pub url: String,
    pub excerpt: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceFound {
    pub spaces: Vec<ConfluenceSpace>,
    pub pages: Vec<ConfluenceItem>,
    pub issue: Option<ConfluenceIssue>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConfluenceKind {
    /// Every page of a space.
    #[default]
    Space,
    /// One page and the pages below it.
    Page,
}

/// A space or page picked for a repository.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluencePlace {
    pub id: String,
    pub kind: ConfluenceKind,
    pub title: String,
    #[serde(default)]
    pub url: String,
}

/// A Confluence page kept here as a doc.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceDoc {
    pub path: String,
    pub page: String,
    pub title: String,
    pub url: String,
    /// The picked space or page it came in under.
    pub source: String,
    pub space: String,
    /// The page above it, when that page is read too.
    #[serde(default)]
    pub parent: Option<String>,
    /// Its place among its siblings, as Confluence orders them.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub position: i64,
    pub version: u32,
    /// When that version was saved.
    #[serde(default)]
    pub edited: String,
    /// Who saved it, by display name.
    #[serde(default)]
    pub editor: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub synced_ms: i64,
    /// The repository's HEAD when the text was taken, so later code changes can flag it.
    #[serde(default)]
    pub head: String,
}

/// A file attached to a page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceFile {
    /// The id the page's document names it by.
    pub id: String,
    pub title: String,
    pub media_type: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub size: i64,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceChild {
    pub page: String,
    pub title: String,
    pub path: String,
    pub parent: Option<String>,
}

/// A page as Confluence keeps it: its document in Atlassian's format, for a faithful reader.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluencePage {
    pub path: String,
    pub page: String,
    pub title: String,
    pub url: String,
    pub space: String,
    pub version: u32,
    pub edited: String,
    pub editor: String,
    pub labels: Vec<String>,
    /// The page's Atlassian Document Format tree.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub adf: serde_json::Value,
    pub crumbs: Vec<NotionCrumb>,
    /// Every page below this one that is read here, for the children macro.
    pub below: Vec<ConfluenceChild>,
    /// The doc each page read here is kept as, by page id, so links between pages open here.
    #[cfg_attr(feature = "ts", ts(type = "Record<string, string>"))]
    pub pages: BTreeMap<String, String>,
    pub files: Vec<ConfluenceFile>,
}

/// A page as Markdown, for agents.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceRead {
    pub title: String,
    pub url: String,
    pub version: u32,
    /// The doc it is kept as here, when it was read in.
    pub path: Option<String>,
    pub markdown: String,
}

/// A newer version someone saved while this one was being edited, with both texts to choose from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceConflict {
    pub title: String,
    pub url: String,
    /// The version Confluence is at now.
    pub version: u32,
    /// Who saved it, by display name.
    pub editor: String,
    pub edited: String,
    /// What was about to be saved, as Markdown.
    pub mine: String,
    /// What Confluence has, as Markdown.
    pub theirs: String,
}

/// What a save did: the page at its new version, or the conflict that stopped it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceSaved {
    pub doc: Option<ConfluenceDoc>,
    pub conflict: Option<ConfluenceConflict>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceReply {
    pub id: String,
    pub author: String,
    pub created: String,
    /// The reply as Markdown.
    pub text: String,
}

/// A comment on a page: below it, or on a piece of its text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceComment {
    pub id: String,
    /// It is on a piece of the page's text, which `quote` holds; such a comment can be resolved.
    pub inline: bool,
    pub author: String,
    pub created: String,
    /// The comment as Markdown.
    pub text: String,
    pub quote: Option<String>,
    pub resolved: bool,
    pub replies: Vec<ConfluenceReply>,
}

/// What publishing a doc to Confluence would do, or did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluencePublish {
    /// `create` or `update`.
    pub action: String,
    pub title: String,
    /// The page it goes under, or the page it replaces the text of, by title.
    pub place: String,
    /// Blocks the page will hold at its top level.
    pub blocks: u32,
    /// False for a plan: nothing was written.
    pub done: bool,
    pub url: Option<String>,
    pub version: Option<u32>,
}

/// What a repository shows about Confluence.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfluenceView {
    pub connection: ConfluenceConnection,
    pub sources: Vec<ConfluencePlace>,
    pub docs: Vec<ConfluenceDoc>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub synced_ms: Option<i64>,
    pub syncing: bool,
    pub issue: Option<ConfluenceIssue>,
}

/// What a repository remembers about Confluence on this Mac.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfluenceState {
    #[serde(default)]
    pub sources: Vec<ConfluencePlace>,
    /// Pages read in, by page id.
    #[serde(default)]
    pub docs: BTreeMap<String, ConfluenceDoc>,
    #[serde(default)]
    pub synced_ms: Option<i64>,
    #[serde(default)]
    pub issue: Option<ConfluenceIssue>,
    /// Display names by account id, so each editor is asked for once.
    #[serde(default)]
    pub people: BTreeMap<String, String>,
}
