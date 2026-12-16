use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HitKind {
    Feature,
    Screen,
    Doc,
    Heading,
    Design,
}

/// One result of searching everything in a repository. `key` is what opens it: a feature id, a screen id, a doc path, or a design's screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SearchHit {
    pub kind: HitKind,
    pub key: String,
    pub title: String,
    pub detail: String,
    /// The heading to scroll to, for a heading inside a doc.
    pub anchor: Option<String>,
    pub score: f64,
}

/// Something to search: the text people search for and the quieter text that also counts.
pub struct Item {
    pub kind: HitKind,
    pub key: String,
    pub title: String,
    pub detail: String,
    pub also: Vec<String>,
    pub anchor: Option<String>,
}

/// How well `query` fits `text`, 0 for no fit: whole text, its start, a word start, inside it, then its letters in order.
pub fn fit(text: &str, query: &str) -> f64 {
    let t = text.to_lowercase();
    let q = query.trim().to_lowercase();
    if q.is_empty() || t.is_empty() {
        return 0.0;
    }
    if t == q {
        return 100.0;
    }
    if t.starts_with(&q) {
        return 90.0 - (t.len() - q.len()).min(30) as f64 / 3.0;
    }
    if let Some(at) = t.match_indices(&q).map(|(i, _)| i).find(|&i| !t[..i].chars().last().is_some_and(char::is_alphanumeric)) {
        return 75.0 - (at.min(60) as f64) / 6.0;
    }
    if let Some(at) = t.find(&q) {
        return 55.0 - (at.min(60) as f64) / 6.0;
    }
    let mut chars = t.char_indices();
    let mut first = None;
    let mut last = 0;
    for qc in q.chars().filter(|c| !c.is_whitespace()) {
        let Some((i, _)) = chars.by_ref().find(|(_, c)| *c == qc) else { return 0.0 };
        first.get_or_insert(i);
        last = i;
    }
    let span = last - first.unwrap_or(0) + 1;
    let tight = q.chars().filter(|c| !c.is_whitespace()).count() as f64 / span as f64;
    if tight < 0.34 {
        return 0.0;
    }
    20.0 + 20.0 * tight
}

/// Every word of the query has to fit the item; the title counts most.
fn score(item: &Item, query: &str) -> f64 {
    let whole = fit(&item.title, query);
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut total = 0.0;
    for w in &words {
        let best = std::iter::once(fit(&item.title, w)).chain(std::iter::once(if item.kind == HitKind::Heading { 0.0 } else { fit(&item.detail, w) * 0.7 })).chain(item.also.iter().map(|a| fit(a, w) * 0.6)).fold(0.0, f64::max);
        if best == 0.0 {
            return 0.0;
        }
        total += best;
    }
    let base = (total / words.len().max(1) as f64).max(whole);
    let weight = match item.kind {
        HitKind::Feature => 1.0,
        HitKind::Screen => 0.98,
        HitKind::Doc => 0.96,
        HitKind::Design => 0.9,
        HitKind::Heading => 0.8,
    };
    base * weight
}

const PER_KIND: usize = 8;
const LIMIT: usize = 30;

/// The best fits for `query`, best first, at most a few of each kind.
pub fn search(items: &[Item], query: &str) -> Vec<SearchHit> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<SearchHit> = items
        .iter()
        .filter_map(|i| {
            let s = score(i, query);
            (s > 0.0).then(|| SearchHit { kind: i.kind, key: i.key.clone(), title: i.title.clone(), detail: i.detail.clone(), anchor: i.anchor.clone(), score: (s * 10.0).round() / 10.0 })
        })
        .collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.title.len().cmp(&b.title.len())));
    let mut per: std::collections::HashMap<HitKind, usize> = std::collections::HashMap::new();
    hits.retain(|h| {
        let n = per.entry(if h.kind == HitKind::Heading { HitKind::Doc } else { h.kind }).or_default();
        *n += 1;
        *n <= PER_KIND
    });
    hits.truncate(LIMIT);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: HitKind, title: &str, detail: &str) -> Item {
        Item { kind, key: title.to_lowercase(), title: title.into(), detail: detail.into(), also: Vec::new(), anchor: None }
    }

    #[test]
    fn fits_rank_whole_then_start_then_word_then_inside_then_letters() {
        assert!(fit("Settings", "settings") > fit("Settings page", "settings"));
        assert!(fit("Settings page", "settings") > fit("Profile settings", "settings"));
        assert!(fit("Profile settings", "settings") > fit("Resettings", "settings"));
        assert!(fit("Resettings", "settings") > fit("Sign in with tokens", "sint"));
        assert!(fit("Sign in with tokens", "sint") > 0.0);
        assert_eq!(fit("Budget", "xyz"), 0.0);
        assert_eq!(fit("a very long title with s and e far apart t", "set"), 0.0, "letters too spread out");
    }

    #[test]
    fn searches_every_kind_with_every_word() {
        let items = vec![
            item(HitKind::Feature, "FEAT-3 · Savings goal on Home", "Spec approved"),
            item(HitKind::Screen, "Settings", "/settings"),
            item(HitKind::Doc, "Self-hosting guide", "Runbook"),
            Item { kind: HitKind::Heading, key: "docs/a.md".into(), title: "Email settings".into(), detail: "Configuration".into(), also: Vec::new(), anchor: Some("email-settings".into()) },
            item(HitKind::Design, "Checkout", "3 versions"),
        ];
        let hits = search(&items, "settings");
        assert_eq!(hits.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), vec!["Settings", "Email settings"]);
        assert_eq!(hits[1].anchor.as_deref(), Some("email-settings"));
        assert_eq!(search(&items, "savings home")[0].kind, HitKind::Feature);
        assert!(search(&items, "savings nothing").is_empty());
        assert!(search(&items, "  ").is_empty());
    }
}
