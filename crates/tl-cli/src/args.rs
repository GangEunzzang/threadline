use std::collections::HashMap;

const VALUED: &[&str] = &[
    "options",
    "hook", "duration", "seconds", "hold", "budget", "idle", "repo", "from", "parent", "agent", "prompt", "title", "until", "timeout", "command", "lines", "text", "after", "input-from", "map", "agents", "keep", "to", "note",
    "note-file", "feature", "tool", "since", "selector", "gone", "url", "method", "find", "offset", "name", "width", "height", "dpr", "ua", "color-scheme", "reduced-motion", "x", "y", "dx", "dy", "only", "with",
    "state", "priority", "assignee", "labels", "team", "description",
];

#[derive(Debug, Default)]
pub struct Args {
    pub words: Vec<String>,
    values: HashMap<String, String>,
    flags: Vec<String>,
}

impl Args {
    pub fn parse(raw: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut out = Self::default();
        let mut it = raw.into_iter();
        let mut rest = false;
        while let Some(arg) = it.next() {
            if rest {
                out.words.push(arg);
                continue;
            }
            if arg == "--" {
                rest = true;
                continue;
            }
            if arg == "-h" {
                out.flags.push("help".into());
                continue;
            }
            let Some(name) = arg.strip_prefix("--") else {
                out.words.push(arg);
                continue;
            };
            let (name, inline) = match name.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (name.to_string(), None),
            };
            if VALUED.contains(&name.as_str()) || SEARCH_VALUED.contains(&name.as_str()) {
                let value = match inline {
                    Some(v) => v,
                    None => it.next().ok_or_else(|| format!("--{name} needs a value"))?,
                };
                out.values.insert(name, value);
            } else if inline.is_some() {
                return Err(format!("--{name} doesn't take a value"));
            } else {
                out.flags.push(name);
            }
        }
        Ok(out)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|f| f == name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    pub fn unknown_flags(&self, known: &[&str]) -> Option<String> {
        self.flags.iter().find(|f| !known.contains(&f.as_str()) && !GLOBAL.contains(&f.as_str())).map(|f| format!("--{f}"))
    }
}

const GLOBAL: [&str; 2] = ["json", "help"];

/// Options of `threadline search` that take a value.
const SEARCH_VALUED: [&str; 4] = ["role", "since", "cursor", "limit"];

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Args {
        Args::parse(line.split_whitespace().map(String::from)).expect("parses")
    }

    #[test]
    fn splits_words_values_and_flags() {
        let a = parse("feature new API --parent FEAT-3 --agent=codex --json --prompt go");
        assert_eq!(a.words, ["feature", "new", "API"]);
        assert_eq!(a.value("parent"), Some("FEAT-3"));
        assert_eq!(a.value("agent"), Some("codex"));
        assert_eq!(a.value("prompt"), Some("go"));
        assert!(a.flag("json"));
        assert!(Args::parse(["--parent".to_string()]).is_err());
        assert_eq!(parse("send -- --not-a-flag").words, ["send", "--not-a-flag"]);
        assert_eq!(parse("wait --anything").unknown_flags(&["any"]), Some("--anything".into()));
    }
}
