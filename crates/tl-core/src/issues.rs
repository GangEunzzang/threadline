use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IssueSource {
    Github,
    Linear,
    Jira,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Issue {
    pub source: IssueSource,
    /// `#12`, `ENG-12` or `PROJ-3`.
    pub key: String,
    pub title: String,
    pub body: String,
    pub url: String,
    pub labels: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TrackerStatus {
    pub source: IssueSource,
    pub connected: bool,
    pub detail: String,
}

impl Issue {
    /// The spec a feature starts from: the issue's title and text, with a link back.
    pub fn spec(&self) -> String {
        let body = self.body.trim();
        let mut out = self.title.trim().to_string();
        if !body.is_empty() {
            out.push_str("\n\n");
            out.push_str(body);
        }
        out.push_str(&format!("\n\nFrom {} {}: {}", self.source.label(), self.key, self.url));
        out
    }

    /// The line that links a pull request back to the issue.
    pub fn closing_line(&self) -> String {
        match self.source {
            IssueSource::Github => format!("Closes {}", self.key),
            IssueSource::Linear => format!("Fixes {}", self.key),
            IssueSource::Jira => format!("Jira: {}", self.key),
        }
    }
}

impl IssueSource {
    pub fn label(self) -> &'static str {
        match self {
            IssueSource::Github => "GitHub",
            IssueSource::Linear => "Linear",
            IssueSource::Jira => "Jira",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_and_closing_line() {
        let i = Issue { source: IssueSource::Github, key: "#12".into(), title: "Cancel reasons".into(), body: "Ask why.".into(), url: "https://github.com/o/r/issues/12".into(), labels: vec![] };
        assert_eq!(i.spec(), "Cancel reasons\n\nAsk why.\n\nFrom GitHub #12: https://github.com/o/r/issues/12");
        assert_eq!(i.closing_line(), "Closes #12");
    }
}
