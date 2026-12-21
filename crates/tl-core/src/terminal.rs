use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PaneKind {
    Shell,
    /// An interactive agent CLI. `started` turns true once it has run, so a restored pane picks the same session back up.
    Agent {
        agent: String,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        session: Option<String>,
        #[serde(default)]
        started: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TermPane {
    pub id: String,
    pub kind: PaneKind,
    /// A name the person gave the pane; without one it shows what runs in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub title: Option<String>,
}

impl TermPane {
    pub fn new(id: impl Into<String>, kind: PaneKind) -> Self {
        Self { id: id.into(), kind, title: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SplitDir {
    Right,
    Down,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PaneNode {
    Pane { pane: TermPane },
    /// `ratio` is the share of the first child, between 0 and 1.
    Split { dir: SplitDir, ratio: f32, a: Box<PaneNode>, b: Box<PaneNode> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TermTab {
    pub id: String,
    pub root: PaneNode,
    pub focus: String,
    /// The pane that fills the tab for now; the others keep running behind it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub zoom: Option<String>,
}

impl TermTab {
    pub fn single(pane: TermPane) -> Self {
        Self { id: format!("tab-{}", pane.id), focus: pane.id.clone(), root: PaneNode::Pane { pane }, zoom: None }
    }
}

/// The terminal tabs of one feature folder, kept on this Mac so they come back after a restart.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TermLayout {
    pub tabs: Vec<TermTab>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub active: Option<String>,
}

/// What a pane shows when it's opened: its output so far, and whether its program still runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TermAttached {
    /// Base64 of the output kept so far.
    pub data: String,
    /// Bytes written by the pane since it started; live output continues from here.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub end: u64,
    pub running: bool,
    pub exit_code: Option<i32>,
    /// Plain text the pane showed before the background service restarted, to show dimmed above the new output.
    #[cfg_attr(feature = "ts", ts(optional))]
    pub restored: Option<String>,
}

impl PaneNode {
    pub fn panes(&self) -> Vec<&TermPane> {
        match self {
            PaneNode::Pane { pane } => vec![pane],
            PaneNode::Split { a, b, .. } => {
                let mut all = a.panes();
                all.extend(b.panes());
                all
            }
        }
    }

    fn panes_mut(&mut self) -> Vec<&mut TermPane> {
        match self {
            PaneNode::Pane { pane } => vec![pane],
            PaneNode::Split { a, b, .. } => {
                let mut all = a.panes_mut();
                all.extend(b.panes_mut());
                all
            }
        }
    }

    fn split_at(self, target: &str, dir: SplitDir, new: &mut Option<TermPane>) -> PaneNode {
        match self {
            PaneNode::Pane { pane } if pane.id == target && new.is_some() => {
                let Some(added) = new.take() else { return PaneNode::Pane { pane } };
                PaneNode::Split { dir, ratio: 0.5, a: Box::new(PaneNode::Pane { pane }), b: Box::new(PaneNode::Pane { pane: added }) }
            }
            PaneNode::Split { dir: d, ratio, a, b } => {
                let a = Box::new(a.split_at(target, dir, new));
                let b = Box::new(b.split_at(target, dir, new));
                PaneNode::Split { dir: d, ratio, a, b }
            }
            leaf => leaf,
        }
    }

    fn without(self, target: &str) -> Option<PaneNode> {
        match self {
            PaneNode::Pane { pane } => (pane.id != target).then_some(PaneNode::Pane { pane }),
            PaneNode::Split { dir, ratio, a, b } => match (a.without(target), b.without(target)) {
                (Some(a), Some(b)) => Some(PaneNode::Split { dir, ratio, a: Box::new(a), b: Box::new(b) }),
                (one, other) => one.or(other),
            },
        }
    }
}

impl TermLayout {
    pub fn panes(&self) -> Vec<&TermPane> {
        self.tabs.iter().flat_map(|t| t.root.panes()).collect()
    }

    pub fn pane(&self, id: &str) -> Option<&TermPane> {
        self.panes().into_iter().find(|p| p.id == id)
    }

    pub fn mark_started(&mut self, id: &str) {
        for tab in &mut self.tabs {
            for pane in tab.root.panes_mut() {
                if pane.id == id
                    && let PaneKind::Agent { started, .. } = &mut pane.kind
                {
                    *started = true;
                }
            }
        }
    }

    /// The app only knows the layout it was shown; panes that have already run stay marked as started.
    pub fn carry_started(&mut self, saved: &TermLayout) {
        let started: Vec<String> = saved
            .panes()
            .into_iter()
            .filter(|p| matches!(p.kind, PaneKind::Agent { started: true, .. }))
            .map(|p| p.id.clone())
            .collect();
        for id in started {
            self.mark_started(&id);
        }
    }

    /// Puts `pane` next to `target` (to its right or below it) and focuses it. False when `target` isn't in any tab.
    pub fn split(&mut self, target: &str, dir: SplitDir, pane: TermPane) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.root.panes().iter().any(|p| p.id == target)) else { return false };
        let id = pane.id.clone();
        let mut new = Some(pane);
        let root = std::mem::replace(&mut tab.root, PaneNode::Pane { pane: TermPane::new("", PaneKind::Shell) });
        tab.root = root.split_at(target, dir, &mut new);
        tab.focus = id;
        tab.zoom = None;
        self.active = Some(tab.id.clone());
        true
    }

    /// Takes a pane out; its neighbour takes the room, and a tab left empty goes too. False when it isn't there.
    pub fn remove(&mut self, pane: &str) -> bool {
        let Some(at) = self.tabs.iter().position(|t| t.root.panes().iter().any(|p| p.id == pane)) else { return false };
        let tab = self.tabs.remove(at);
        let was_active = self.active.as_deref() == Some(tab.id.as_str()) || self.active.is_none();
        if let Some(root) = tab.root.without(pane) {
            let focus = if tab.focus == pane { root.panes().first().map(|p| p.id.clone()).unwrap_or_default() } else { tab.focus };
            let zoom = tab.zoom.filter(|z| z != pane);
            self.tabs.insert(at, TermTab { id: tab.id, root, focus, zoom });
        } else if was_active {
            self.active = self.tabs.get(at.min(self.tabs.len().saturating_sub(1))).map(|t| t.id.clone());
        }
        true
    }

    /// Names a pane, or with `None` or blank text goes back to showing what runs in it.
    pub fn rename(&mut self, pane: &str, title: Option<&str>) -> bool {
        let title = title.map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(60).collect::<String>());
        for tab in &mut self.tabs {
            for p in tab.root.panes_mut() {
                if p.id == pane {
                    p.title = title;
                    return true;
                }
            }
        }
        false
    }

    /// The pane typing goes to: the focused pane of the tab in front.
    pub fn focused(&self) -> Option<&TermPane> {
        let tab = self.tabs.iter().find(|t| Some(t.id.as_str()) == self.active.as_deref()).or(self.tabs.first())?;
        self.pane(&tab.focus).or_else(|| tab.root.panes().into_iter().next())
    }

    /// Panes in `self` that `next` no longer has.
    pub fn removed_in(&self, next: &TermLayout) -> Vec<String> {
        self.panes().into_iter().filter(|p| next.pane(&p.id).is_none()).map(|p| p.id.clone()).collect()
    }
}

impl PaneKind {
    /// The command an agent pane runs; a shell pane runs the login shell itself.
    pub fn command(&self) -> Option<String> {
        let PaneKind::Agent { agent, session, started } = self else { return None };
        let session = session.as_deref().filter(|s| is_session_id(s));
        Some(match (agent.as_str(), session, started) {
            ("codex", Some(s), true) => format!("codex resume {s}"),
            ("codex", None, true) => "codex resume --last".into(),
            ("codex", _, false) => "codex".into(),
            (_, Some(s), true) => format!("claude --resume {s}"),
            (_, Some(s), false) => format!("claude --session-id {s}"),
            (_, None, true) => "claude --continue".into(),
            (_, None, false) => "claude".into(),
        })
    }
}

/// Terminal output as plain lines: escape sequences and control characters go, a backspace takes back the character before it, and a line redrawn with `\r` keeps what was drawn last.
pub fn plain_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    for n in chars.by_ref() {
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') | Some('P') | Some('_') | Some('^') => {
                    while let Some(n) = chars.next() {
                        if n == '\u{7}' || (n == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                }
                Some('(') | Some(')') | Some('#') => {
                    chars.next();
                }
                _ => {}
            },
            '\n' | '\r' | '\t' => out.push(c),
            '\u{8}' => {
                if !out.ends_with(['\n', '\r']) {
                    out.pop();
                }
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    let lines: Vec<&str> = out
        .split('\n')
        .map(|line| {
            let line = line.trim_end_matches('\r');
            line.rsplit('\r').find(|part| !part.trim().is_empty()).unwrap_or("").trim_end()
        })
        .collect();
    let start = lines.iter().position(|l| !l.is_empty()).unwrap_or(lines.len());
    let end = lines.iter().rposition(|l| !l.is_empty()).map_or(start, |i| i + 1);
    lines[start..end].join("\n")
}

fn is_session_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, agent: &str, session: Option<&str>, started: bool) -> TermPane {
        TermPane::new(id, PaneKind::Agent { agent: agent.into(), session: session.map(Into::into), started })
    }

    fn shell(id: &str) -> TermPane {
        TermPane::new(id, PaneKind::Shell)
    }

    fn layout(panes: Vec<TermPane>) -> TermLayout {
        let mut nodes = panes.into_iter().map(|pane| PaneNode::Pane { pane });
        let first = nodes.next().expect("one pane");
        let root = nodes.fold(first, |a, b| PaneNode::Split { dir: SplitDir::Right, ratio: 0.5, a: Box::new(a), b: Box::new(b) });
        TermLayout { tabs: vec![TermTab { id: "t1".into(), root, focus: "a".into(), zoom: None }], active: Some("t1".into()) }
    }

    #[test]
    fn agents_start_fresh_then_resume_their_session() {
        assert_eq!(agent("a", "claude_code", Some("3f2a-11"), false).kind.command().as_deref(), Some("claude --session-id 3f2a-11"));
        assert_eq!(agent("a", "claude_code", Some("3f2a-11"), true).kind.command().as_deref(), Some("claude --resume 3f2a-11"));
        assert_eq!(agent("a", "codex", None, false).kind.command().as_deref(), Some("codex"));
        assert_eq!(agent("a", "codex", None, true).kind.command().as_deref(), Some("codex resume --last"));
        assert_eq!(agent("a", "codex", Some("019a"), true).kind.command().as_deref(), Some("codex resume 019a"));
        assert_eq!(shell("s").kind.command(), None);
    }

    #[test]
    fn a_session_id_never_carries_shell_syntax() {
        assert_eq!(agent("a", "claude_code", Some("x; rm -rf ~"), true).kind.command().as_deref(), Some("claude --continue"));
    }

    #[test]
    fn saving_keeps_started_marks_and_finds_closed_panes() {
        let mut saved = layout(vec![agent("a", "claude_code", Some("s1"), false), shell("b"), shell("c")]);
        saved.mark_started("a");
        let mut next = layout(vec![agent("a", "claude_code", Some("s1"), false), shell("b")]);
        next.carry_started(&saved);
        assert_eq!(next.pane("a").map(|p| p.kind.command()), Some(Some("claude --resume s1".into())));
        assert_eq!(saved.removed_in(&next), vec!["c".to_string()]);
        assert_eq!(next.panes().len(), 2);
    }

    #[test]
    fn restored_output_is_plain_text() {
        let raw = "\u{1b}]0;title\u{7}\u{1b}[1;32mok\u{1b}[0m done\r\n50%\r100%\r\n\u{1b}[?1049h\u{1b}(B한글\u{1b}[K\r\n\r\n";
        assert_eq!(plain_text(raw.as_bytes()), "ok done\n100%\n한글");
        assert_eq!(plain_text(b"\x1b]8;;https://a.b\x1b\\link\x1b]8;;\x1b\\"), "link");
        assert_eq!(plain_text(b"% f\x08for i in 1 2\r\n\x08one"), "% for i in 1 2\none");
        assert_eq!(plain_text(b""), "");
    }

    #[test]
    fn splitting_and_closing_keep_focus_zoom_and_tabs_right() {
        let mut l = layout(vec![shell("a"), shell("b")]);
        assert!(l.split("b", SplitDir::Down, shell("c")));
        assert!(!l.split("nope", SplitDir::Right, shell("x")));
        assert_eq!(l.panes().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(l.tabs[0].focus, "c");
        assert!(matches!(&l.tabs[0].root, PaneNode::Split { dir: SplitDir::Right, b, .. } if matches!(**b, PaneNode::Split { dir: SplitDir::Down, .. })));
        l.tabs[0].zoom = Some("c".into());
        assert!(l.remove("c"));
        assert_eq!((l.tabs[0].focus.as_str(), l.tabs[0].zoom.as_deref()), ("a", None));
        assert!(matches!(&l.tabs[0].root, PaneNode::Split { dir: SplitDir::Right, b, .. } if matches!(&**b, PaneNode::Pane { pane } if pane.id == "b")));
        assert!(!l.remove("c"));
        l.tabs.push(TermTab::single(shell("d")));
        l.active = Some("tab-d".into());
        assert_eq!(l.focused().map(|p| p.id.as_str()), Some("d"));
        assert!(l.remove("d"));
        assert_eq!(l.active.as_deref(), Some("t1"));
        assert!(l.remove("a") && l.remove("b"));
        assert!(l.tabs.is_empty() && l.active.is_none() && l.focused().is_none());
    }

    #[test]
    fn a_pane_keeps_the_name_it_was_given() {
        let mut l = layout(vec![shell("a")]);
        assert!(l.rename("a", Some("  dev server  ")));
        assert_eq!(l.pane("a").and_then(|p| p.title.as_deref()), Some("dev server"));
        let text = serde_json::to_string(&l).expect("serializes");
        assert_eq!(serde_json::from_str::<TermLayout>(&text).expect("parses"), l);
        assert!(l.rename("a", Some(" ")));
        assert_eq!(l.pane("a").and_then(|p| p.title.clone()), None);
        assert!(!serde_json::to_string(&l).expect("serializes").contains("title"));
        assert!(!l.rename("zz", Some("x")));
    }

    #[test]
    fn layouts_round_trip_through_json() {
        let l = layout(vec![shell("a"), agent("b", "codex", None, false)]);
        let text = serde_json::to_string(&l).expect("serializes");
        assert_eq!(serde_json::from_str::<TermLayout>(&text).expect("parses"), l);
        let bare: TermLayout = serde_json::from_str(r#"{"tabs":[]}"#).expect("parses");
        assert_eq!(bare, TermLayout::default());
    }
}
