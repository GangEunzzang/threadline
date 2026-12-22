//! Turns Chrome's accessibility tree into a few lines an agent can read, with refs (`e12`) it can act on.

use serde_json::Value;
use std::collections::HashMap;

const INTERACTIVE: &[&str] = &[
    "button", "link", "textbox", "searchbox", "checkbox", "radio", "combobox", "listbox", "option", "menuitem", "menuitemcheckbox", "menuitemradio", "tab", "switch",
    "slider", "spinbutton", "treeitem",
];

/// Roles that only group things; their children are shown in their place.
const STRUCTURE: &[&str] = &["generic", "none", "presentation", "paragraph", "LineBreak", "InlineTextBox", "RootWebArea", "WebArea", "Section", "div", "LabelText", "strong", "emphasis", "time", "Abbr", "ListMarker"];

const MAX_LINES: usize = 400;
const MAX_NAME: usize = 100;

/// Element refs for one tab. A ref keeps pointing at the same element across snapshots for as long as it's on the page.
#[derive(Debug, Default)]
pub struct RefBook {
    by_node: HashMap<i64, u32>,
    by_ref: HashMap<u32, Entry>,
    next: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub node: i64,
    pub role: String,
    pub name: String,
}

impl Entry {
    /// `button "Sign in"`, for logs and replies.
    pub fn label(&self) -> String {
        if self.name.is_empty() { self.role.clone() } else { format!("{} \"{}\"", self.role, self.name) }
    }
}

impl RefBook {
    fn give(&mut self, node: i64, role: &str, name: &str) -> u32 {
        let n = match self.by_node.get(&node) {
            Some(n) => *n,
            None => {
                self.next += 1;
                self.by_node.insert(node, self.next);
                self.next
            }
        };
        self.by_ref.insert(n, Entry { node, role: role.to_string(), name: name.to_string() });
        n
    }

    /// Gives an element found some other way (by text, label or role) a ref.
    pub fn remember(&mut self, node: i64, role: &str, name: &str) -> u32 {
        self.give(node, role, name)
    }

    pub fn get(&self, n: u32) -> Option<&Entry> {
        self.by_ref.get(&n)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub text: String,
    pub refs: usize,
    /// Lines left out to keep it short.
    pub cut: usize,
}

fn str_at<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.get("value")).and_then(Value::as_str).unwrap_or("")
}

fn clean(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > MAX_NAME { format!("{}…", one.chars().take(MAX_NAME).collect::<String>()) } else { one }
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\\\""))
}

fn prop<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    node.get("properties")?.as_array()?.iter().find(|p| p.get("name").and_then(Value::as_str) == Some(name)).and_then(|p| p.get("value")).and_then(|v| v.get("value"))
}

struct Walk<'a> {
    nodes: HashMap<&'a str, &'a Value>,
    book: &'a mut RefBook,
    interactive_only: bool,
    lines: Vec<String>,
    refs: usize,
    cut: usize,
}

impl Walk<'_> {
    fn push(&mut self, depth: usize, line: String) {
        if self.lines.len() >= MAX_LINES {
            self.cut += 1;
        } else {
            self.lines.push(format!("{}- {line}", "  ".repeat(depth)));
        }
    }

    fn options(&self, node: &Value, out: &mut Vec<String>) {
        for c in node.get("childIds").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            let Some(child) = self.nodes.get(c).copied() else { continue };
            if str_at(child, "role") == "option" {
                out.push(quote(&clean(str_at(child, "name"))));
            } else {
                self.options(child, out);
            }
        }
    }

    fn visit(&mut self, id: &str, depth: usize, parent_name: &str, siblings: &[String]) {
        let Some(node) = self.nodes.get(id).copied() else { return };
        let role = str_at(node, "role");
        let name = clean(str_at(node, "name"));
        let ignored = node.get("ignored").and_then(Value::as_bool).unwrap_or(false);
        let interactive = INTERACTIVE.contains(&role);
        let mut shown = false;
        if !ignored && role == "StaticText" {
            if !self.interactive_only && !name.is_empty() && !parent_name.contains(&name) && !siblings.contains(&name) {
                self.push(depth, format!("text {}", quote(&name)));
            }
            return;
        }
        let structural = STRUCTURE.contains(&role) || ((role == "group" || role == "list" || role == "image" || role == "img") && name.is_empty() && !interactive);
        if !ignored && !structural && (!self.interactive_only || interactive || role == "heading") {
            let mut line = role.to_string();
            if !name.is_empty() {
                line.push(' ');
                line.push_str(&quote(&name));
            }
            if role == "heading"
                && let Some(level) = prop(node, "level").and_then(Value::as_i64)
            {
                line.push_str(&format!(" [level={level}]"));
            }
            for flag in ["checked", "selected", "pressed"] {
                match prop(node, flag) {
                    Some(Value::Bool(true)) => line.push_str(&format!(" [{flag}]")),
                    Some(Value::String(s)) if s == "true" || s == "mixed" => line.push_str(&format!(" [{flag}{}]", if s == "mixed" { "=mixed" } else { "" })),
                    _ => {}
                }
            }
            if let Some(Value::Bool(e)) = prop(node, "expanded") {
                line.push_str(&format!(" [expanded={e}]"));
            }
            if prop(node, "disabled") == Some(&Value::Bool(true)) {
                line.push_str(" [disabled]");
            }
            if interactive && let Some(backend) = node.get("backendDOMNodeId").and_then(Value::as_i64) {
                let n = self.book.give(backend, role, &name);
                self.refs += 1;
                line.push_str(&format!(" [ref=e{n}]"));
            }
            let value = clean(str_at(node, "value"));
            if !value.is_empty() && matches!(role, "textbox" | "searchbox" | "combobox" | "spinbutton" | "slider") {
                line.push_str(&format!(": {}", quote(&value)));
            }
            if role == "combobox" {
                let mut options = Vec::new();
                self.options(node, &mut options);
                if !options.is_empty() {
                    let more = options.len().saturating_sub(12);
                    options.truncate(12);
                    line.push_str(&format!(" options: {}{}", options.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }));
                    self.push(depth, line);
                    return;
                }
            }
            self.push(depth, line);
            shown = true;
        }
        let children: Vec<&str> = node.get("childIds").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let next_depth = if shown && !self.interactive_only { depth + 1 } else { depth };
        let inherited = if shown { name.as_str() } else { parent_name };
        let inherited = inherited.to_string();
        let names: Vec<String> = children
            .iter()
            .filter_map(|c| self.nodes.get(c).copied())
            .filter(|c| INTERACTIVE.contains(&str_at(c, "role")))
            .map(|c| clean(str_at(c, "name")))
            .collect();
        for c in children {
            self.visit(c, next_depth, &inherited, &names);
        }
    }
}

/// The tree from `Accessibility.getFullAXTree`. With `interactive_only`, just the controls and the headings.
pub fn render(nodes: &[Value], book: &mut RefBook, interactive_only: bool) -> Snapshot {
    let map: HashMap<&str, &Value> = nodes.iter().filter_map(|n| Some((n.get("nodeId")?.as_str()?, n))).collect();
    let root = nodes.iter().find(|n| n.get("parentId").is_none()).and_then(|n| n.get("nodeId")).and_then(Value::as_str).map(str::to_string);
    let mut walk = Walk { nodes: map, book, interactive_only, lines: Vec::new(), refs: 0, cut: 0 };
    if let Some(root) = root {
        walk.visit(&root, 0, "", &[]);
    }
    let mut text = walk.lines.join("\n");
    if walk.cut > 0 {
        text.push_str(&format!("\n… {} more lines left out. Use --interactive for just the controls.", walk.cut));
    }
    Snapshot { text, refs: walk.refs, cut: walk.cut }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: &str, parent: Option<&str>, role: &str, name: &str, backend: i64, children: &[&str]) -> Value {
        let mut n = json!({ "nodeId": id, "ignored": false, "role": { "type": "role", "value": role }, "name": { "type": "computedString", "value": name }, "backendDOMNodeId": backend, "childIds": children });
        if let Some(p) = parent {
            n["parentId"] = json!(p);
        }
        n
    }

    fn page() -> Vec<Value> {
        let mut heading = node("3", Some("2"), "heading", "Sign in", 30, &["4"]);
        heading["properties"] = json!([{ "name": "level", "value": { "type": "integer", "value": 1 } }]);
        let mut email = node("5", Some("2"), "textbox", "Email", 50, &[]);
        email["value"] = json!({ "type": "string", "value": "ada@example.com" });
        let mut remember = node("6", Some("2"), "checkbox", "Remember me", 60, &[]);
        remember["properties"] = json!([{ "name": "checked", "value": { "type": "tristate", "value": "true" } }]);
        let mut hidden = node("9", Some("2"), "button", "Hidden", 90, &[]);
        hidden["ignored"] = json!(true);
        vec![
            node("1", None, "RootWebArea", "Pocket", 1, &["2"]),
            node("2", Some("1"), "generic", "", 2, &["3", "5", "6", "7", "8", "9"]),
            heading,
            node("4", Some("3"), "StaticText", "Sign in", 40, &[]),
            email,
            remember,
            node("7", Some("2"), "button", "Continue", 70, &["10"]),
            node("8", Some("2"), "StaticText", "No account yet?", 80, &[]),
            hidden,
            node("10", Some("7"), "StaticText", "Continue", 100, &[]),
        ]
    }

    #[test]
    fn shows_roles_names_and_refs_compactly() {
        let mut book = RefBook::default();
        let s = render(&page(), &mut book, false);
        assert_eq!(
            s.text,
            "- heading \"Sign in\" [level=1]\n- textbox \"Email\" [ref=e1]: \"ada@example.com\"\n- checkbox \"Remember me\" [checked] [ref=e2]\n- button \"Continue\" [ref=e3]\n- text \"No account yet?\""
        );
        assert_eq!(s.refs, 3);
        assert_eq!(book.get(3).map(Entry::label), Some("button \"Continue\"".into()));
        assert_eq!(book.get(1).map(|e| e.node), Some(50));
    }

    #[test]
    fn refs_stay_the_same_across_snapshots() {
        let mut book = RefBook::default();
        render(&page(), &mut book, false);
        let mut nodes = page();
        nodes.insert(2, node("11", Some("2"), "link", "Help", 110, &[]));
        if let Some(children) = nodes[1]["childIds"].as_array_mut() {
            children.insert(0, json!("11"));
        }
        let s = render(&nodes, &mut book, false);
        assert!(s.text.contains("link \"Help\" [ref=e4]"), "{}", s.text);
        assert!(s.text.contains("button \"Continue\" [ref=e3]"), "{}", s.text);
    }

    #[test]
    fn interactive_only_keeps_controls_and_headings() {
        let mut book = RefBook::default();
        let s = render(&page(), &mut book, true);
        assert_eq!(s.text.lines().count(), 4);
        assert!(!s.text.contains("No account"));
    }

    #[test]
    fn long_pages_are_cut() {
        let ids: Vec<String> = (0..500).map(|i| format!("n{i}")).collect();
        let mut nodes = vec![node("root", None, "RootWebArea", "", 1, &ids.iter().map(String::as_str).collect::<Vec<_>>())];
        for (i, id) in ids.iter().enumerate() {
            nodes.push(node(id, Some("root"), "link", &format!("Item {i}"), 1000 + i as i64, &[]));
        }
        let s = render(&nodes, &mut RefBook::default(), false);
        assert_eq!(s.cut, 100);
        assert!(s.text.ends_with("Use --interactive for just the controls."));
    }
}
