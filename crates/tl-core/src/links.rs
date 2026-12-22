use crate::feature::FeatureView;
use crate::issues::IssueSource;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    PullRequest,
    Issue,
    /// Any other address.
    Link,
}

/// What a pasted address or issue key points at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Link {
    pub kind: LinkKind,
    /// The address without its query, fragment or trailing slash; none for a bare key.
    pub url: Option<String>,
    /// `#12` or `ABC-123`.
    pub key: Option<String>,
    /// The tracker, when the address says which.
    pub source: Option<IssueSource>,
    /// `owner/name` on the host, for pull request and GitHub issue addresses.
    pub repo: Option<String>,
}

/// An address attached to a feature.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Reference {
    pub url: String,
    pub title: Option<String>,
    pub kind: LinkKind,
    pub key: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

/// A pull request as its host describes it, for starting a feature from it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrDetails {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub url: String,
    /// The branch its commits are on.
    pub head: String,
    pub base: String,
    /// OPEN, MERGED or CLOSED.
    pub state: String,
    /// Its branch lives in someone's fork, so it isn't in this repository.
    pub fork: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedFeature {
    pub id: crate::FeatureId,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedThread {
    pub id: String,
    pub title: String,
}

/// What a pasted address or key leads to here: the work already tied to it, and whether a feature can start from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkFound {
    pub link: Link,
    pub features: Vec<LinkedFeature>,
    /// Collected threads (WS-21) for the same issue or pull request.
    pub threads: Vec<LinkedThread>,
    /// A feature can be started from it: a pull request address, or an issue of a tracker.
    pub can_start: bool,
}

/// The address the way two copies of it compare equal: no query, fragment or trailing slash, host in lower case.
pub fn normalize(url: &str) -> String {
    let url = url.trim();
    let cut = url.split(['?', '#']).next().unwrap_or(url).trim_end_matches('/');
    match cut.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
            let host = host.to_lowercase();
            let host = host.strip_prefix("www.").unwrap_or(&host);
            if path.is_empty() { format!("{}://{host}", scheme.to_lowercase()) } else { format!("{}://{host}/{path}", scheme.to_lowercase()) }
        }
        None => cut.to_string(),
    }
}

/// `ABC-123`: letters, then digits or letters, a dash and a number.
pub fn issue_key(text: &str) -> Option<String> {
    let (prefix, number) = text.trim().split_once('-')?;
    let ok = prefix.len() >= 2 && prefix.len() <= 10 && prefix.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && prefix.chars().all(|c| c.is_ascii_alphanumeric()) && !number.is_empty() && number.len() <= 7 && number.chars().all(|c| c.is_ascii_digit());
    ok.then(|| format!("{}-{number}", prefix.to_uppercase()))
}

/// The number after one of `names` in a path, and how many path parts lead up to and include it.
fn number_after(parts: &[&str], names: &[&str]) -> Option<(u64, usize)> {
    let i = parts.iter().position(|p| names.contains(p))?;
    Some((parts.get(i + 1)?.parse().ok()?, i + 2))
}

/// Reads a pasted pull request or issue address, an issue key or `#12`. None for ordinary text.
pub fn parse(text: &str) -> Option<Link> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    if let Some(n) = text.strip_prefix('#').filter(|n| !n.is_empty() && n.len() <= 7 && n.chars().all(|c| c.is_ascii_digit())) {
        return Some(Link { kind: LinkKind::Issue, url: None, key: Some(format!("#{n}")), source: None, repo: None });
    }
    if !text.contains("://") {
        return issue_key(text).filter(|k| !k.starts_with("FEAT-")).map(|key| Link { kind: LinkKind::Issue, url: None, key: Some(key), source: None, repo: None });
    }
    if !(text.starts_with("https://") || text.starts_with("http://")) {
        return None;
    }
    let url = normalize(text);
    let rest = url.split_once("://")?.1;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let repo = (parts.len() >= 2).then(|| format!("{}/{}", parts[0], parts[1]));
    let scheme = url.split_once("://")?.0;
    // The tabs and anchors under a pull request or issue (/files, /commits) are the same thing.
    let upto = |n: usize| format!("{scheme}://{host}/{}", parts[..n].join("/"));
    let link = |kind, url: String, key: Option<String>, source, repo| Some(Link { kind, url: Some(url), key, source, repo });
    if let Some((n, len)) = number_after(&parts, &["pull", "pulls", "merge_requests", "pull-requests", "pullrequest"]) {
        let repo = if host == "github.com" { repo } else { None };
        return link(LinkKind::PullRequest, upto(len), Some(format!("#{n}")), None, repo);
    }
    if host == "github.com"
        && let Some((n, len)) = number_after(&parts, &["issues"])
    {
        return link(LinkKind::Issue, upto(len), Some(format!("#{n}")), Some(IssueSource::Github), repo);
    }
    if host == "linear.app"
        && let Some(key) = parts.iter().position(|p| *p == "issue").and_then(|i| parts.get(i + 1)).and_then(|k| issue_key(k))
    {
        return link(LinkKind::Issue, url.clone(), Some(key), Some(IssueSource::Linear), None);
    }
    if let Some(key) = parts.iter().position(|p| *p == "browse").and_then(|i| parts.get(i + 1)).and_then(|k| issue_key(k)) {
        return link(LinkKind::Issue, url.clone(), Some(key), Some(IssueSource::Jira), None);
    }
    link(LinkKind::Link, url.clone(), None, None, None)
}

impl Reference {
    pub fn new(url: &str, title: Option<String>, at_ms: i64) -> Option<Self> {
        let link = parse(url).filter(|l| l.url.is_some())?;
        Some(Self { url: link.url.unwrap_or_default(), title: title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()), kind: link.kind, key: link.key, at_ms })
    }
}

fn same(a: &Link, b: &Link) -> bool {
    let named = |l: &Link| l.key.as_ref().is_some_and(|k| !k.starts_with('#'));
    if let (Some(x), Some(y)) = (&a.url, &b.url)
        && !(named(a) && named(b))
    {
        return x == y;
    }
    let keys = match (&a.key, &b.key) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        _ => false,
    };
    // `#12` alone names an issue or a pull request of this repository; a key like ABC-123 names the same issue wherever it is written.
    keys && (a.kind == b.kind || a.url.is_none() && a.key.as_ref().is_some_and(|k| k.starts_with('#')) || b.url.is_none() && b.key.as_ref().is_some_and(|k| k.starts_with('#')))
}

/// Every address and key a feature is tied to: its issue, its pull request and what was attached to it.
pub fn links_of(feature: &FeatureView) -> Vec<Link> {
    let mut out = Vec::new();
    if let Some(issue) = &feature.issue {
        let parsed = parse(&issue.url);
        out.push(Link { kind: LinkKind::Issue, url: parsed.as_ref().and_then(|l| l.url.clone()), key: Some(issue.key.clone()), source: Some(issue.source), repo: parsed.and_then(|l| l.repo) });
    }
    out.extend(feature.shipped.as_ref().and_then(|s| s.url.as_deref()).and_then(parse));
    out.extend(feature.references.iter().filter_map(|r| parse(&r.url)));
    out
}

/// Whether the feature is the work for `link`.
pub fn refers(feature: &FeatureView, link: &Link) -> bool {
    links_of(feature).iter().any(|l| same(l, link))
}

/// What a feature can be found by besides its title: issue key, addresses and pull request number.
pub fn search_words(feature: &FeatureView) -> Vec<String> {
    links_of(feature).into_iter().flat_map(|l| [l.url, l.key].into_iter().flatten()).collect()
}

fn kind_word(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::PullRequest => "pull request",
        LinkKind::Issue => "issue",
        LinkKind::Link => "link",
    }
}

/// A feature's links, one per line, for a terminal or an agent.
pub fn reference_lines(references: &[Reference]) -> String {
    if references.is_empty() {
        return "No links attached.".into();
    }
    references
        .iter()
        .map(|r| {
            let what = [Some(kind_word(r.kind).to_string()), r.key.clone(), r.title.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            format!("{} — {what}", r.url)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What an address or key leads to, in a few lines.
pub fn found_lines(found: &LinkFound) -> String {
    let name = found.link.key.clone().or(found.link.url.clone()).unwrap_or_default();
    let mut out: Vec<String> = found.features.iter().map(|f| format!("{} · {}", f.id, f.title)).collect();
    out.extend(found.threads.iter().map(|t| format!("{} · {} (collected thread)", t.id, t.title)));
    if out.is_empty() {
        out.push(format!("Nothing here is tied to {} {name} yet.", kind_word(found.link.kind)));
        if found.can_start {
            out.push(format!("Start a feature from it: threadline feature from {}", found.link.url.clone().unwrap_or(name)));
        }
    }
    out.join("\n")
}

/// The spec a feature starts from when it is made from a pull request: what the pull request says, what reviewers asked and which checks fail.
pub fn pr_spec(pr: &PrDetails, comments: &[(String, String)], failing: &[String]) -> String {
    let mut out = pr.title.trim().to_string();
    let body = pr.body.trim();
    if !body.is_empty() {
        out.push_str("\n\n");
        out.push_str(body);
    }
    out.push_str(&format!("\n\nFrom pull request #{}: {}", pr.number, pr.url));
    if !failing.is_empty() {
        out.push_str(&format!("\n\n## Failing checks\n{}", failing.iter().map(|c| format!("- {c}")).collect::<Vec<_>>().join("\n")));
    }
    if !comments.is_empty() {
        out.push_str("\n\n## Review comments\n");
        for (who, text) in comments.iter().take(20) {
            let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = text.chars().take(400).collect();
            out.push_str(&format!("- {who}: {short}{}\n", if short.len() < text.len() { "…" } else { "" }));
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Link {
        parse(text).unwrap_or_else(|| panic!("{text} should be a link"))
    }

    #[test]
    fn reads_pull_request_addresses_of_several_hosts() {
        let pr = link("https://GitHub.com/acme/shop/pull/12/files?diff=split#r1");
        assert_eq!((pr.kind, pr.url.as_deref(), pr.key.as_deref(), pr.repo.as_deref()), (LinkKind::PullRequest, Some("https://github.com/acme/shop/pull/12"), Some("#12"), Some("acme/shop")));
        assert_eq!(link("https://gitlab.com/acme/shop/-/merge_requests/7").kind, LinkKind::PullRequest);
        assert_eq!(link("https://bitbucket.org/acme/shop/pull-requests/3").key.as_deref(), Some("#3"));
        assert_eq!(link("https://dev.azure.com/acme/shop/_git/shop/pullrequest/44").key.as_deref(), Some("#44"));
    }

    #[test]
    fn reads_issue_addresses_and_keys() {
        let gh = link("https://github.com/acme/shop/issues/9/");
        assert_eq!((gh.kind, gh.source, gh.key.as_deref(), gh.url.as_deref()), (LinkKind::Issue, Some(IssueSource::Github), Some("#9"), Some("https://github.com/acme/shop/issues/9")));
        let linear = link("https://linear.app/acme/issue/abc-123/bulk-export-of-orders");
        assert_eq!((linear.source, linear.key.as_deref()), (Some(IssueSource::Linear), Some("ABC-123")));
        let jira = link("https://acme.atlassian.net/browse/SHOP-4?focusedCommentId=1");
        assert_eq!((jira.source, jira.key.as_deref(), jira.url.as_deref()), (Some(IssueSource::Jira), Some("SHOP-4"), Some("https://acme.atlassian.net/browse/SHOP-4")));
        assert_eq!(link("abc-123"), Link { kind: LinkKind::Issue, url: None, key: Some("ABC-123".into()), source: None, repo: None });
        assert_eq!(link("#12").key.as_deref(), Some("#12"));
        assert_eq!(link("https://example.com/notes/1").kind, LinkKind::Link);
    }

    #[test]
    fn ordinary_text_is_not_a_link() {
        for text in ["", "Show the cart count", "cart-count", "FEAT-3", "x-1", "#abc", "ABC-", "ftp://example.com/a", "see https://github.com/acme/shop/pull/1"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_same_address_compares_equal_however_it_was_pasted() {
        assert_eq!(normalize("https://WWW.Example.com/a/b/?x=1#y"), "https://example.com/a/b");
        assert_eq!(normalize("https://example.com/"), "https://example.com");
        assert!(same(&link("https://github.com/acme/shop/pull/12"), &link("https://github.com/acme/shop/pull/12/")));
        assert!(!same(&link("https://github.com/acme/shop/pull/12"), &link("https://github.com/acme/api/pull/12")));
        assert!(same(&link("https://linear.app/acme/issue/ABC-123/title"), &link("abc-123")));
        assert!(same(&link("https://github.com/acme/shop/pull/12"), &link("#12")));
        assert!(!same(&link("https://github.com/acme/shop/pull/12"), &link("#13")));
    }

    #[test]
    fn a_reference_keeps_the_clean_address_and_what_it_is() {
        let r = Reference::new("https://github.com/acme/shop/pull/12?w=1", Some("  Coupons  ".into()), 5).expect("reference");
        assert_eq!(r, Reference { url: "https://github.com/acme/shop/pull/12".into(), title: Some("Coupons".into()), kind: LinkKind::PullRequest, key: Some("#12".into()), at_ms: 5 });
        assert_eq!(Reference::new("ABC-123", None, 5), None);
        assert_eq!(Reference::new("not a link", None, 5), None);
    }

    #[test]
    fn a_pull_request_becomes_a_spec_with_what_reviewers_asked() {
        let pr = PrDetails { number: 12, title: "Stack coupons".into(), body: "Lets a code stack.".into(), url: "https://github.com/acme/shop/pull/12".into(), head: "coupons".into(), base: "main".into(), state: "OPEN".into(), fork: false };
        let spec = pr_spec(&pr, &[("ada".into(), "Please\n cover the   empty cart.".into())], &["test".into()]);
        assert_eq!(spec, "Stack coupons\n\nLets a code stack.\n\nFrom pull request #12: https://github.com/acme/shop/pull/12\n\n## Failing checks\n- test\n\n## Review comments\n- ada: Please cover the empty cart.");
        assert_eq!(pr_spec(&PrDetails { number: 1, title: "T".into(), url: "u".into(), ..PrDetails::default() }, &[], &[]), "T\n\nFrom pull request #1: u");
    }
}
