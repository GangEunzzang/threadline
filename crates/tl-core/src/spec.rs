use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Question {
    pub id: String,
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CriterionState {
    Done,
    Partial,
    Todo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CriterionStatus {
    /// The item's id from the spec, when the agent echoed it.
    #[serde(default)]
    pub id: String,
    pub criterion: String,
    pub status: CriterionState,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SuggestionKind {
    Decision,
    Criterion,
}

/// A change to the spec an agent proposed while answering a question about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SpecSuggestion {
    pub kind: SuggestionKind,
    pub text: String,
}

/// The starting spec for a new feature: what was asked for, then the sections a spec needs.
pub fn template(description: &str) -> String {
    let description = description.trim();
    if description.lines().any(|l| l.trim_start().starts_with("## ")) {
        return description.to_string();
    }
    format!("{description}\n\n## Done when\n- \n\n## Out of scope\n- \n")
}

/// One top-level bullet under "Done when". Bullets nested under it are its details, not items of their own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DoneWhenItem {
    /// Stable while the item's wording stays the same.
    pub id: String,
    pub text: String,
    pub details: Vec<String>,
}

/// A "Done when" item with the agent's latest word on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DoneWhenRow {
    pub id: String,
    pub text: String,
    pub details: Vec<String>,
    /// None when the agent hasn't reported on this item.
    pub status: Option<CriterionState>,
    pub note: String,
}

/// The one count of "Done when" every screen shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DoneWhen {
    pub items: Vec<DoneWhenRow>,
    pub met: u32,
    pub total: u32,
    /// An agent has reported at least once.
    pub reported: bool,
}

impl DoneWhen {
    pub fn all_met(&self) -> bool {
        self.reported && self.total > 0 && self.met == self.total
    }

    /// The rows as a report, one per item, for an event or a prompt.
    pub fn as_report(&self) -> Vec<CriterionStatus> {
        self.items
            .iter()
            .map(|r| CriterionStatus { id: r.id.clone(), criterion: r.text.clone(), status: r.status.unwrap_or(CriterionState::Todo), note: r.note.clone() })
            .collect()
    }
}

fn bullet(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|m| t.strip_prefix(m)) {
        return Some(rest);
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 3 {
        return None;
    }
    t[digits..].strip_prefix(". ").or_else(|| t[digits..].strip_prefix(") "))
}

fn unchecked(item: &str) -> &str {
    let t = item.trim();
    ["[ ]", "[x]", "[X]"].iter().find_map(|m| t.strip_prefix(m)).unwrap_or(t).trim()
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// Letters and digits only, lower case: two spellings of one item compare equal.
fn key(text: &str) -> String {
    unchecked(text).chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn item_id(key: &str, taken: &[DoneWhenItem]) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for b in key.bytes() {
        hash = (hash ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    let base = format!("dw-{:06x}", hash & 0x00ff_ffff);
    let mut id = base.clone();
    let mut n = 2;
    while taken.iter().any(|i| i.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// The "Done when" section, read once for every screen and prompt: top-level bullets are the items,
/// and anything indented under one belongs to it.
pub fn done_when_items(spec: &str) -> Vec<DoneWhenItem> {
    let mut inside = false;
    let mut base: Option<usize> = None;
    let mut out: Vec<DoneWhenItem> = Vec::new();
    for line in spec.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            inside = t.trim_start_matches('#').trim().eq_ignore_ascii_case("done when");
            base = None;
            continue;
        }
        if !inside || t.is_empty() {
            continue;
        }
        let depth = indent(line);
        let nested = base.is_some_and(|b| depth > b);
        match bullet(line).map(unchecked) {
            Some(text) if !nested => {
                base = Some(base.map_or(depth, |b| b.min(depth)));
                if !text.is_empty() {
                    let id = item_id(&key(text), &out);
                    out.push(DoneWhenItem { id, text: text.to_string(), details: Vec::new() });
                }
            }
            found => {
                let detail = found.unwrap_or(t);
                if let Some(last) = out.last_mut().filter(|_| nested && !detail.is_empty()) {
                    last.details.push(detail.to_string());
                }
            }
        }
    }
    out
}

/// The text of each "Done when" item.
pub fn criteria(spec: &str) -> Vec<String> {
    done_when_items(spec).into_iter().map(|i| i.text).collect()
}

/// Puts a report on the spec's items: by id, then by wording, and by position only when the report has exactly one line per item.
pub fn done_when(spec: &str, report: Option<&[CriterionStatus]>) -> DoneWhen {
    let items = done_when_items(spec);
    let reports = report.unwrap_or_default();
    let keys: Vec<String> = reports.iter().map(|r| key(&r.criterion)).collect();
    let mut used = vec![false; reports.len()];
    let mut hits: Vec<Option<usize>> = vec![None; items.len()];
    let claim = |hits: &mut Vec<Option<usize>>, used: &mut Vec<bool>, fits: &dyn Fn(&DoneWhenItem, usize) -> bool| {
        for (i, item) in items.iter().enumerate() {
            if hits[i].is_none()
                && let Some(r) = (0..reports.len()).find(|&r| !used[r] && fits(item, r))
            {
                hits[i] = Some(r);
                used[r] = true;
            }
        }
    };
    claim(&mut hits, &mut used, &|item, r| !reports[r].id.trim().is_empty() && reports[r].id.trim() == item.id);
    claim(&mut hits, &mut used, &|item, r| !keys[r].is_empty() && keys[r] == key(&item.text));
    claim(&mut hits, &mut used, &|item, r| {
        let k = key(&item.text);
        keys[r].chars().count().min(k.chars().count()) >= 12 && (keys[r].starts_with(&k) || k.starts_with(&keys[r]))
    });
    let names_a_detail = |r: usize| items.iter().flat_map(|i| &i.details).any(|d| !keys[r].is_empty() && key(d) == keys[r]);
    if reports.len() == items.len() {
        for i in 0..items.len() {
            if hits[i].is_none() && !used[i] && !names_a_detail(i) {
                hits[i] = Some(i);
                used[i] = true;
            }
        }
    }
    let rows: Vec<DoneWhenRow> = items
        .into_iter()
        .zip(hits)
        .map(|(item, hit)| {
            let (status, note) = match hit {
                Some(r) => (Some(reports[r].status), reports[r].note.trim().to_string()),
                None => (from_details(&item, reports, &keys, &used), String::new()),
            };
            DoneWhenRow { id: item.id, text: item.text, details: item.details, status, note }
        })
        .collect();
    let met = rows.iter().filter(|r| r.status == Some(CriterionState::Done)).count() as u32;
    DoneWhen { total: rows.len() as u32, met, reported: report.is_some(), items: rows }
}

/// An agent that reported on an item's sub-bullets one by one still reported on the item.
fn from_details(item: &DoneWhenItem, reports: &[CriterionStatus], keys: &[String], used: &[bool]) -> Option<CriterionState> {
    let found: Vec<CriterionState> = item
        .details
        .iter()
        .filter_map(|d| {
            let k = key(d);
            (0..reports.len()).find(|&r| !used[r] && !k.is_empty() && keys[r] == k).map(|r| reports[r].status)
        })
        .collect();
    if found.is_empty() || found.len() < item.details.len() {
        return (!found.is_empty()).then_some(CriterionState::Partial);
    }
    Some(if found.iter().all(|s| *s == CriterionState::Done) {
        CriterionState::Done
    } else if found.iter().all(|s| *s == CriterionState::Todo) {
        CriterionState::Todo
    } else {
        CriterionState::Partial
    })
}

/// Screens named under a "Screens" heading. A line that only says there are none ("None", "N/A", "없음") names nothing.
pub fn screens(spec: &str) -> Vec<String> {
    const NONE: &[&str] = &["none", "n/a", "na", "no screens", "no screen", "nothing", "없음", "해당 없음", "-"];
    let mut inside = false;
    let mut out = Vec::new();
    for line in spec.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            inside = t.trim_start_matches('#').trim().eq_ignore_ascii_case("screens");
            continue;
        }
        if !inside {
            continue;
        }
        let item = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).unwrap_or(t).trim();
        let bare = item.split(['(', ':', '.', ',', ';']).next().unwrap_or(item).trim().to_lowercase();
        let new_none = item.to_lowercase().strip_prefix("new:").is_some_and(|rest| NONE.contains(&rest.trim().trim_end_matches('.')));
        if !item.is_empty() && !NONE.contains(&bare.as_str()) && !new_none {
            out.push(item.to_string());
        }
    }
    out
}

pub(crate) fn fenced<'a>(text: &'a str, lang: &str) -> Option<&'a str> {
    let open = format!("```{lang}");
    let start = text.rfind(&open)? + open.len();
    let end = text[start..].find("```")? + start;
    Some(text[start..end].trim())
}

/// The agent ends some replies with a ```questions or ```criteria block of JSON.
pub fn questions_block(text: &str) -> Option<Vec<Question>> {
    let mut list: Vec<Question> = serde_json::from_str(fenced(text, "questions")?).ok()?;
    list.retain(|q| !q.question.trim().is_empty());
    list.truncate(5);
    for (i, q) in list.iter_mut().enumerate() {
        if q.id.trim().is_empty() {
            q.id = format!("q{}", i + 1);
        }
        q.options.truncate(4);
    }
    Some(list)
}

/// The whole spec the agent drafted, written in a ```spec block of Markdown.
pub fn spec_block(text: &str) -> Option<String> {
    let body = fenced(text, "spec")?.trim();
    (!body.is_empty() && body.lines().any(|l| l.starts_with("## "))).then(|| format!("{body}\n"))
}

/// Only the request is written: every section is still empty, so a draft can replace it.
pub fn is_thin(spec: &str) -> bool {
    spec.lines().skip_while(|l| !l.trim_start().starts_with("## ")).all(|l| {
        let t = l.trim();
        t.is_empty() || t.starts_with("## ") || t == "-" || t == "*"
    })
}

pub fn criteria_block(text: &str) -> Option<Vec<CriterionStatus>> {
    serde_json::from_str(fenced(text, "criteria")?).ok()
}

pub fn suggestions_block(text: &str) -> Option<Vec<SpecSuggestion>> {
    let mut list: Vec<SpecSuggestion> = serde_json::from_str(fenced(text, "suggestions")?).ok()?;
    for s in list.iter_mut() {
        s.text = s.text.trim().trim_start_matches("- ").trim().to_string();
    }
    list.retain(|s| !s.text.is_empty());
    list.truncate(5);
    Some(list)
}

/// Adds a line under a section heading, making the section when the spec has none.
pub fn with_item(spec: &str, heading: &str, line: &str) -> String {
    let line = format!("- {}", line.trim());
    let marker = format!("## {heading}");
    match spec.find(&marker) {
        Some(at) => {
            let end = spec[at..].find("\n## ").map(|rel| at + rel).unwrap_or(spec.len());
            let section = &spec[at..end];
            let kept: Vec<&str> = section.trim_end().lines().filter(|l| l.trim() != "-").collect();
            let tail = &spec[end..];
            let sep = if tail.is_empty() { "\n" } else { "\n\n" };
            format!("{}{}\n{line}{sep}{}", &spec[..at], kept.join("\n"), tail.trim_start_matches('\n'))
        }
        None => format!("{}\n\n{marker}\n{line}\n", spec.trim_end()),
    }
}

/// `mine` was typed over `base` while the spec became `theirs`: the lines added to the spec in the meantime are put back
/// under their headings, so an older text never drops them. With nothing added since, it is `mine` as typed.
pub fn rebase(base: &str, mine: &str, theirs: &str) -> String {
    if theirs == base || theirs == mine {
        return mine.to_string();
    }
    if mine == base {
        return theirs.to_string();
    }
    let mut known: Vec<&str> = base.lines().collect();
    let mut heading: Option<&str> = None;
    let mut out = mine.to_string();
    for line in theirs.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            heading = Some(h.trim());
        }
        if let Some(at) = known.iter().position(|k| *k == line) {
            known.swap_remove(at);
            continue;
        }
        if line.trim().is_empty() || line.trim() == "-" || line.starts_with("## ") || out.lines().any(|l| l == line) {
            continue;
        }
        out = match (heading, line.strip_prefix("- ")) {
            (Some(h), Some(item)) => with_item(&out, h, item),
            _ => format!("{}\n{line}\n", out.trim_end()),
        };
    }
    out
}

/// Text to show people: the JSON blocks are for Threadline, not for reading.
pub fn without_blocks(text: &str) -> String {
    let mut out = text.to_string();
    for lang in ["questions", "criteria", "suggestions", "pins", "notes", "spec"] {
        let open = format!("```{lang}");
        while let Some(start) = out.find(&open) {
            let Some(rel) = out[start + open.len()..].find("```") else { break };
            let end = start + open.len() + rel + 3;
            out.replace_range(start..end, "");
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_that_says_it_has_no_screens_names_none() {
        assert_eq!(screens("Split the module\n\n## Screens\n- Checkout\n- New: Delivery slots\n\n## Risks\n- Slow feed\n"), vec!["Checkout", "New: Delivery slots"]);
        for none in ["- None", "None (backend only)", "- N/A", "- 없음", "- ", "- none: no UI changes", "- New: none"] {
            assert!(screens(&format!("Split the module\n\n## Screens\n{none}\n\n## Done when\n- Tests pass\n")).is_empty(), "{none}");
        }
        assert!(screens("Split the module\n\n## Done when\n- Tests pass\n").is_empty());
    }

    #[test]
    fn reads_done_when_items() {
        let spec = "Cancel reasons\n\n## Done when\n- People pick a reason\n- [ ] Ops see a weekly count\n- \n\n## Out of scope\n- Refunds\n";
        assert_eq!(criteria(spec), vec!["People pick a reason", "Ops see a weekly count"]);
        assert!(criteria(&template("Just a line")).is_empty());
    }

    const NESTED: &str = "Export orders\n\n## Done when\n- Orders export as CSV\n  - One row per order\n  - Dates are ISO 8601\n- [ ] The export respects the **active** filters\n    * Status filter\n- A large export streams\n  It never loads every row.\n\n## Out of scope\n- Excel\n";

    fn said(criterion: &str, status: CriterionState, note: &str) -> CriterionStatus {
        CriterionStatus { id: String::new(), criterion: criterion.into(), status, note: note.into() }
    }

    #[test]
    fn nested_bullets_belong_to_their_item() {
        let items = done_when_items(NESTED);
        assert_eq!(criteria(NESTED), vec!["Orders export as CSV", "The export respects the **active** filters", "A large export streams"]);
        assert_eq!(items[0].details, vec!["One row per order", "Dates are ISO 8601"]);
        assert_eq!(items[1].details, vec!["Status filter"]);
        assert_eq!(items[2].details, vec!["It never loads every row."]);
        assert_eq!(done_when(NESTED, None).total, 3);
        assert!(!done_when(NESTED, None).reported);
    }

    #[test]
    fn numbered_and_indented_lists_are_items_too() {
        let spec = "## Done when\n  1. First\n     - a detail\n  2. Second\n";
        let items = done_when_items(spec);
        assert_eq!(items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), vec!["First", "Second"]);
        assert_eq!(items[0].details, vec!["a detail"]);
    }

    #[test]
    fn item_ids_follow_the_wording_not_the_position() {
        let before = done_when_items(NESTED);
        let after = done_when_items(&NESTED.replace("- Orders export as CSV\n", "- Something new first\n- Orders export as CSV\n"));
        assert_eq!(before[0].id, after[1].id);
        assert_eq!(before[2].id, after[3].id);
        let twice = done_when_items("## Done when\n- Same\n- Same\n");
        assert_ne!(twice[0].id, twice[1].id);
    }

    #[test]
    fn evidence_lands_on_the_item_it_names() {
        let ids: Vec<String> = done_when_items(NESTED).into_iter().map(|i| i.id).collect();
        let report = vec![
            CriterionStatus { id: ids[2].clone(), criterion: "streams".into(), status: CriterionState::Todo, note: "loads every row".into() },
            said("the export respects the active filters.", CriterionState::Done, "status reaches the query"),
            said("Orders export as CSV", CriterionState::Done, "text/csv"),
        ];
        let view = done_when(NESTED, Some(&report));
        assert_eq!((view.met, view.total, view.reported), (2, 3, true));
        assert_eq!(view.items[0].note, "text/csv");
        assert_eq!(view.items[1].note, "status reaches the query");
        assert_eq!((view.items[2].status, view.items[2].note.as_str()), (Some(CriterionState::Todo), "loads every row"));
        assert!(!view.all_met());
    }

    #[test]
    fn a_report_of_another_length_is_never_matched_by_position() {
        let report = vec![said("Rewrote the exporter", CriterionState::Done, "a"), said("Tidied imports", CriterionState::Done, "b")];
        let view = done_when(NESTED, Some(&report));
        assert_eq!(view.met, 0);
        assert!(view.items.iter().all(|r| r.status.is_none() && r.note.is_empty()));
        let reworded = vec![said("CSV export works", CriterionState::Done, "a"), said("Filters apply", CriterionState::Done, "b"), said("Streaming", CriterionState::Partial, "c")];
        let view = done_when(NESTED, Some(&reworded));
        assert_eq!((view.met, view.items[2].note.as_str()), (2, "c"));
    }

    #[test]
    fn a_report_on_the_sub_bullets_counts_for_the_item() {
        let report = vec![said("One row per order", CriterionState::Done, ""), said("Dates are ISO 8601", CriterionState::Done, ""), said("Status filter", CriterionState::Todo, "")];
        let view = done_when(NESTED, Some(&report));
        assert_eq!(view.items.iter().map(|r| r.status).collect::<Vec<_>>(), vec![Some(CriterionState::Done), Some(CriterionState::Todo), None]);
        assert_eq!((view.met, view.total), (1, 3));
    }

    #[test]
    fn reads_and_hides_agent_blocks() {
        let reply = "Two gaps.\n\n```questions\n[{\"id\":\"\",\"question\":\"Required?\",\"options\":[\"Yes\",\"No\"]},{\"id\":\"q2\",\"question\":\" \"}]\n```";
        let qs = questions_block(reply).expect("parses");
        assert_eq!(qs.len(), 1);
        assert_eq!(qs[0].id, "q1");
        assert_eq!(without_blocks(reply), "Two gaps.");
        let done = "Built it.\n```criteria\n[{\"criterion\":\"People pick a reason\",\"status\":\"done\"}]\n```";
        assert_eq!(criteria_block(done).expect("parses")[0].status, CriterionState::Done);
        assert!(questions_block("no block").is_none());
        let asked = "Yes, it is.\n```suggestions\n[{\"kind\":\"criterion\",\"text\":\"- Empty reasons are rejected\"},{\"kind\":\"decision\",\"text\":\" \"}]\n```";
        assert_eq!(suggestions_block(asked).expect("parses"), vec![SpecSuggestion { kind: SuggestionKind::Criterion, text: "Empty reasons are rejected".into() }]);
        assert_eq!(without_blocks(asked), "Yes, it is.");
    }

    #[test]
    fn a_drafted_spec_replaces_only_a_bare_request() {
        assert!(is_thin(&template("Low-stock alerts")));
        assert!(is_thin("Low-stock alerts"));
        assert!(!is_thin("Low-stock alerts\n\n## Done when\n- Says how many are left\n"));
        let reply = "Drafted.\n```spec\nLow-stock alerts\n\n## Problem\nPeople find out late.\n```\n```questions\n[]\n```";
        assert_eq!(spec_block(reply).as_deref(), Some("Low-stock alerts\n\n## Problem\nPeople find out late.\n"));
        assert!(spec_block("```spec\njust a line\n```").is_none());
        assert_eq!(without_blocks(reply), "Drafted.");
    }

    #[test]
    fn items_land_in_their_section() {
        let spec = "Cancel reasons\n\n## Done when\n- \n\n## Out of scope\n- Refunds\n";
        let added = with_item(spec, "Done when", "People pick a reason");
        assert_eq!(added, "Cancel reasons\n\n## Done when\n- People pick a reason\n\n## Out of scope\n- Refunds\n");
        let again = with_item(&added, "Done when", "Ops see a count");
        assert_eq!(criteria(&again), vec!["People pick a reason", "Ops see a count"]);
        let last = with_item(&again, "Out of scope", "Exports");
        assert!(last.ends_with("## Out of scope\n- Refunds\n- Exports\n"));
        let base = "Remove an item\n\n## Done when\n- \n";
        let answered = "Remove an item\n\n## Done when\n- \n\n## Decisions\n- Ask first? → No\n";
        let typed = "Remove an item\n\n## Done when\n- The line is gone\n";
        assert_eq!(rebase(base, typed, answered), "Remove an item\n\n## Done when\n- The line is gone\n\n## Decisions\n- Ask first? → No\n", "an older text keeps the answer");
        assert_eq!(rebase(base, typed, base), typed, "nothing was added since");
        assert_eq!(rebase(base, base, answered), answered);
        let both = with_item(answered, "Done when", "Works offline");
        let merged = rebase(base, typed, &both);
        assert!(merged.contains("## Done when\n- The line is gone\n- Works offline\n") && merged.contains("## Decisions\n- Ask first? → No"), "{merged}");
        assert_eq!(rebase(base, &merged, &both), merged, "what is already there is not added twice");
        let made = with_item("Just a line", "Decisions", "Keep it short");
        assert_eq!(made, "Just a line\n\n## Decisions\n- Keep it short\n");
    }
}
