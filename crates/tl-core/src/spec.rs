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

pub fn criteria_block(text: &str) -> Option<Vec<CriterionStatus>> {
    serde_json::from_str(fenced(text, "criteria")?).ok()
}

/// Text to show people: the JSON blocks are for Threadline, not for reading.
pub fn without_blocks(text: &str) -> String {
    let mut out = text.to_string();
    for lang in ["questions", "criteria", "pins"] {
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
    }
}
