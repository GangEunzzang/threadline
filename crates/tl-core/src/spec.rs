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

/// Items under a "Done when" heading, as written.
pub fn criteria(spec: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in spec.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            inside = t.trim_start_matches('#').trim().eq_ignore_ascii_case("done when");
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            let item = item.trim_start_matches("[ ]").trim_start_matches("[x]").trim();
            if !item.is_empty() {
                out.push(item.to_string());
            }
        }
    }
    out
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
        let made = with_item("Just a line", "Decisions", "Keep it short");
        assert_eq!(made, "Just a line\n\n## Decisions\n- Keep it short\n");
    }
}
