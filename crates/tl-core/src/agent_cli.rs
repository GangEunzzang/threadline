use serde::{Deserialize, Serialize};

/// How the prompt reaches an agent the generic driver runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PromptIn {
    /// In place of `{prompt}` in the arguments.
    #[default]
    Argument,
    /// Written to stdin, which then closes.
    Stdin,
    /// Typed into the running program as a line; later messages are typed the same way.
    Typed,
    /// Sent on stdin as a JSON user message (Claude Code's stream-json input); later messages go the same way while it runs.
    Json,
}

impl PromptIn {
    /// Messages sent during a run reach the agent right away.
    pub fn live(self) -> bool {
        matches!(self, Self::Typed | Self::Json)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    /// One JSON event per line: session, replies, tool calls, the end.
    #[default]
    JsonLines,
    Text,
}

/// Where to look up the newest release and how the CLI was installed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InstallSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub npm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub brew: Option<String>,
    /// `owner/repo` whose GitHub releases carry the version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub github: Option<String>,
    /// Text before the version in a release tag, e.g. `v`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tag_prefix: Option<String>,
    /// A shell command that installs it when no package manager has it, e.g. a `curl … | bash` script.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub script: Option<String>,
    /// Arguments of the CLI's own updater, e.g. `["upgrade"]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub self_update: Vec<String>,
}

/// One agent CLI run by the generic driver. Presets ship with the app; people add their own the same way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentSpec {
    pub id: String,
    pub label: String,
    pub command: String,
    /// `{prompt}` is replaced by the prompt when it goes in as an argument.
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub prompt: PromptIn,
    #[serde(default)]
    pub output: OutputFormat,
    /// Added when the run may edit files and run commands without asking.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_approve: Vec<String>,
    /// Added for read-only runs such as a spec review.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_only: Vec<String>,
    /// Added to go on with a session; `{session}` is its id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resume: Vec<String>,
    /// Added when a model is picked; `{model}` is its id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model: Vec<String>,
    /// Text on a line of its own that says the agent finished and waits for input. Empty: it finishes when it exits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub done_marker: Option<String>,
    #[serde(default = "default_version_args")]
    pub version_args: Vec<String>,
    /// Models to offer in the picker when the CLI can't list its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
    /// Arguments that make the CLI print its models, one per line, e.g. `["models"]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list_models: Vec<String>,
    #[serde(default)]
    pub install: InstallSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub docs: Option<String>,
    /// What the person needs before it can run, e.g. signing in once in a terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub setup_note: Option<String>,
    /// False when it can't read image files named in a prompt; left out, it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub images: Option<bool>,
}

fn default_version_args() -> Vec<String> {
    vec!["--version".into()]
}

impl AgentSpec {
    /// Problems that would stop it from running, in the order the form shows its fields.
    pub fn problems(&self, taken: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        let id_ok = !self.id.is_empty() && self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if !id_ok {
            out.push(crate::t!("The id takes lowercase letters, digits, - and _.", "id는 영문 소문자, 숫자, -, _만 돼요."));
        } else if taken.contains(&self.id.as_str()) {
            out.push(crate::t!("{} is already an agent.", "{}은(는) 이미 있는 에이전트예요.", self.id));
        }
        if self.label.trim().is_empty() {
            out.push(crate::t!("Give it a name.", "이름을 넣어 주세요."));
        }
        if self.command.trim().is_empty() || self.command.contains(char::is_whitespace) {
            out.push(crate::t!("The command is one program name or path, without arguments.", "명령에는 프로그램 이름이나 경로 하나만 넣어요."));
        }
        if self.prompt == PromptIn::Argument && !self.args.iter().any(|a| a.contains("{prompt}")) {
            out.push(crate::t!("Put {{prompt}} in the arguments, or send the prompt by stdin.", "인자에 {{prompt}}를 넣거나 프롬프트를 stdin으로 보내요."));
        }
        if self.prompt == PromptIn::Typed && self.done_marker.as_deref().is_none_or(|m| m.trim().is_empty()) {
            out.push(crate::t!("A typed prompt needs the text that shows when the agent is done.", "입력형 프롬프트에는 끝났을 때 보이는 글자가 필요해요."));
        }
        out
    }

    /// The arguments for one run.
    pub fn run_args(&self, prompt: &str, session: Option<&str>, read_only: bool, allow_commands: bool, model: Option<&str>) -> Vec<String> {
        let fill = |list: &[String]| -> Vec<String> {
            list.iter()
                .map(|a| {
                    let a = a.replace("{session}", session.unwrap_or_default()).replace("{model}", model.unwrap_or_default());
                    if self.prompt == PromptIn::Argument { a.replace("{prompt}", prompt) } else { a.replace("{prompt}", "") }
                })
                .filter(|a| !a.is_empty())
                .collect()
        };
        let mut extra = Vec::new();
        if read_only {
            extra.extend(fill(&self.read_only));
        } else if allow_commands {
            extra.extend(fill(&self.auto_approve));
        }
        if session.is_some() {
            extra.extend(fill(&self.resume));
        }
        if model.is_some() {
            extra.extend(fill(&self.model));
        }
        // Flags go before the prompt, so a CLI that ends its options at the prompt still sees them.
        let base = fill(&self.args);
        match self.args.iter().position(|a| a.contains("{prompt}")) {
            Some(at) if self.prompt == PromptIn::Argument => {
                let mut out = base[..at.min(base.len())].to_vec();
                let flag_before = at > 0 && self.args[at - 1].starts_with('-') && !self.args[at - 1].contains('{');
                if flag_before {
                    let flag = out.pop();
                    out.extend(extra);
                    out.extend(flag);
                } else {
                    out.extend(extra);
                }
                out.extend(base[at.min(base.len())..].iter().cloned());
                out
            }
            _ => [base, extra].concat(),
        }
    }
}

/// Where an agent in the list comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AgentOrigin {
    /// A driver of its own (Claude Code, Codex).
    Native,
    /// A generic-driver entry that ships with the app.
    Preset,
    /// One the person added.
    Custom,
}

/// One agent CLI as Settings shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentCliView {
    pub agent: String,
    pub label: String,
    pub origin: AgentOrigin,
    pub command: String,
    pub installed: bool,
    pub version: Option<String>,
    /// Where the command was found.
    pub path: Option<String>,
    /// A command that installs it, for one not on this Mac.
    pub install: Option<String>,
    pub docs: Option<String>,
    pub setup_note: Option<String>,
    /// The YAML entry for a preset or custom agent, to edit or copy.
    pub spec: Option<AgentSpec>,
    /// A changed preset: removing it brings the shipped entry back.
    pub changes_preset: bool,
}

/// Installed against newest version of one agent CLI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AgentUpdate {
    pub agent: String,
    pub installed: Option<String>,
    pub latest: Option<String>,
    /// The command Update runs, chosen from where the CLI was installed.
    pub command: Option<String>,
    /// Why no newest version could be read.
    pub error: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub checked_ms: i64,
    /// A newer version than the installed one is out.
    pub outdated: bool,
}

impl AgentUpdate {
    pub fn new(agent: String, installed: Option<String>, latest: Option<String>, command: Option<String>, error: Option<String>, checked_ms: i64) -> Self {
        let outdated = matches!((&installed, &latest), (Some(i), Some(l)) if newer(l, i));
        Self { agent, installed, latest, command, error, checked_ms, outdated }
    }
}

/// The name of an agent Threadline knows, for screens that only have its id.
pub fn known_label(id: &str) -> Option<&'static str> {
    Some(match id {
        "claude_code" => "Claude Code",
        "codex" => "Codex",
        "gemini" => "Gemini CLI",
        "opencode" => "OpenCode",
        "aider" => "Aider",
        "cursor" => "Cursor Agent",
        "amp" => "Amp",
        "qwen" => "Qwen Code",
        "goose" => "Goose",
        "copilot" => "Copilot CLI",
        "crush" => "Crush",
        _ => return None,
    })
}

/// True when `a` is a later version than `b`. Pre-release tails such as `-beta.2` sort before the release.
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> (Vec<u64>, Option<String>) {
        let v = v.trim().trim_start_matches('v');
        let (core, pre) = match v.split_once(['-', '+']) {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (v, None),
        };
        (core.split('.').map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).collect(), pre)
    };
    let (mut x, xp) = parse(a);
    let (mut y, yp) = parse(b);
    let len = x.len().max(y.len());
    x.resize(len, 0);
    y.resize(len, 0);
    match x.cmp(&y) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => matches!((xp, yp), (None, Some(_))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> AgentSpec {
        AgentSpec {
            id: "opencode".into(),
            label: "OpenCode".into(),
            command: "opencode".into(),
            args: vec!["run".into(), "--format".into(), "json".into(), "{prompt}".into()],
            prompt: PromptIn::Argument,
            output: OutputFormat::JsonLines,
            auto_approve: vec!["--auto".into()],
            read_only: vec!["--agent".into(), "plan".into()],
            resume: vec!["-s".into(), "{session}".into()],
            model: vec!["-m".into(), "{model}".into()],
            done_marker: None,
            version_args: default_version_args(),
            models: Vec::new(),
            list_models: Vec::new(),
            install: InstallSource::default(),
            docs: None,
            setup_note: None,
            images: None,
        }
    }

    #[test]
    fn flags_go_before_the_prompt() {
        let s = spec();
        assert_eq!(s.run_args("fix it", None, false, true, None), ["run", "--format", "json", "--auto", "fix it"]);
        assert_eq!(s.run_args("why", Some("ses_1"), true, true, Some("opencode/big-pickle")), ["run", "--format", "json", "--agent", "plan", "-s", "ses_1", "-m", "opencode/big-pickle", "why"]);
        assert_eq!(s.run_args("x", None, false, false, None), ["run", "--format", "json", "x"], "commands not allowed: no auto-approve");
    }

    #[test]
    fn a_prompt_after_its_flag_keeps_the_flag_next_to_it() {
        let s = AgentSpec { args: vec!["-p".into(), "{prompt}".into(), "--output-format".into(), "stream-json".into()], auto_approve: vec!["--yolo".into()], ..spec() };
        assert_eq!(s.run_args("go", None, false, true, None), ["--yolo", "-p", "go", "--output-format", "stream-json"]);
    }

    #[test]
    fn stdin_prompts_leave_the_placeholder_out() {
        let s = AgentSpec { prompt: PromptIn::Stdin, args: vec!["--json".into()], ..spec() };
        assert_eq!(s.run_args("go", None, false, true, None), ["--json", "--auto"]);
    }

    #[test]
    fn the_form_catches_what_would_not_run() {
        assert!(spec().problems(&[]).is_empty());
        assert_eq!(spec().problems(&["opencode"]).len(), 1);
        let bad = AgentSpec { id: "My Agent".into(), label: " ".into(), command: "my agent --x".into(), args: vec![], ..spec() };
        assert_eq!(bad.problems(&[]).len(), 4);
        let typed = AgentSpec { prompt: PromptIn::Typed, ..spec() };
        assert_eq!(typed.problems(&[]).len(), 1);
        let json = AgentSpec { prompt: PromptIn::Json, args: vec!["--stream-json-input".into()], ..spec() };
        assert!(json.problems(&[]).is_empty(), "a JSON prompt needs no placeholder");
        assert_eq!(json.run_args("go", None, false, true, None), ["--stream-json-input", "--auto"]);
        assert!(PromptIn::Json.live() && PromptIn::Typed.live() && !PromptIn::Stdin.live());
    }

    #[test]
    fn versions_compare_by_number_not_text() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("v2.5.0", "2.4.1"));
        assert!(!newer("2.4.1", "2.4.1"));
        assert!(newer("1.2.0", "1.2.0-beta.1"));
        assert!(!newer("1.2.0-beta.1", "1.2.0"));
        assert!(newer("1.2.1", "1.2"));
    }
}
