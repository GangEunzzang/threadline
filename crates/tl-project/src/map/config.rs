//! Client-side routers written in code: React Router and Vue Router route objects, and `<Route>` elements. Children's
//! paths are relative to their parent's, and a screen is the file of the component a route shows.

use super::journeys::Index;
use crate::domains::node::{js_imports, passed_on, path_value};
use crate::domains::text::{clip, ident, is_ident, string_end};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const LIBRARIES: &[&str] = &["react-router", "vue-router", "@tanstack/react-router", "wouter"];
const MARKERS: &[&str] = &["<Route", "createBrowserRouter", "createHashRouter", "createMemoryRouter", "createRoutesFromElements", "useRoutes(", "createRouter(", "createRoute(", "new VueRouter(", "new Router(", "RouteObject", "RouteRecordRaw"];

/// A file that sets a client-side router up, not one that only links to its routes.
pub(crate) fn router_file(text: &str) -> bool {
    LIBRARIES.iter().any(|l| text.contains(l)) && MARKERS.iter().any(|m| text.contains(m))
}

/// A route of a router: its full path and the file that draws it, when the code names one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub route: String,
    pub file: Option<String>,
}

/// The end of the string that opens at `at`, if one does. An apostrophe inside a word is text between tags: `Don't`.
fn string_from(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let quote = match bytes[at] {
        b'"' | b'`' => true,
        b'\'' => at == 0 || !bytes[at - 1].is_ascii_alphanumeric(),
        _ => false,
    };
    quote.then(|| string_end(text, at).max(at + 1))
}

/// The parts of an object or list, at the commas outside every bracket and string.
fn parts(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let (mut out, mut depth, mut start, mut i) = (Vec::new(), 0i32, 0, 0);
    while i < bytes.len() {
        if let Some(end) = string_from(text, i) {
            i = end;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(text[start..].trim());
    out.retain(|p| !p.is_empty());
    out
}

/// Each bracket's match, outside strings.
fn pairs(text: &str) -> HashMap<usize, usize> {
    let bytes = text.as_bytes();
    let mut out = HashMap::new();
    let mut open: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(end) = string_from(text, i) {
            i = end;
            continue;
        }
        let b = bytes[i];
        match b {
            b'(' | b'[' | b'{' => open.push(i),
            b')' | b']' | b'}' => {
                let want = match b {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                if let Some(at) = open.iter().rposition(|o| bytes[*o] == want) {
                    out.insert(open[at], i);
                    open.truncate(at);
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

fn full_path(base: &str, path: &str) -> String {
    let joined = if path.starts_with('/') { path.to_string() } else { format!("{base}/{path}") };
    let parts: Vec<String> = joined.split('/').filter(|p| !p.is_empty()).map(|p| p.split('(').next().unwrap_or(p).to_string()).collect();
    format!("/{}", parts.join("/"))
}

fn catches_all(path: &str) -> bool {
    path.ends_with('*') || path.contains("(.*)")
}

/// A file being read, with its brackets matched.
struct Code<'a> {
    file: &'a str,
    text: &'a str,
    pairs: HashMap<usize, usize>,
}

pub(crate) struct Routers<'a> {
    pub index: &'a Index,
    pub texts: &'a HashMap<String, String>,
    pub consts: &'a HashMap<String, String>,
    /// Files whose route lists another file's router took in, so they aren't read a second time on their own.
    pub taken: RefCell<HashSet<String>>,
}

impl Routers<'_> {
    pub fn read(&self, file: &str) -> Vec<Shown> {
        let Some(text) = self.texts.get(file) else { return Vec::new() };
        let mut out = Vec::new();
        self.objects(&Code { file, text, pairs: pairs(text) }, 0..text.len(), "", 0, &mut out);
        self.elements(file, text, &mut out);
        out
    }

    /// Route objects in a stretch of code, at any depth.
    fn objects(&self, code: &Code, within: std::ops::Range<usize>, base: &str, depth: u8, out: &mut Vec<Shown>) {
        let text = code.text;
        let bytes = text.as_bytes();
        let mut i = within.start;
        while i < within.end {
            if let Some(end) = string_from(text, i) {
                i = end;
                continue;
            }
            match bytes[i] {
                b'.' if depth > 0 && text[i..].starts_with("...") => {
                    self.list(code.file, &text[i + 3..within.end], base, depth, out);
                    i += 3;
                    continue;
                }
                b'{' => {
                    if let Some(close) = code.pairs.get(&i).copied().filter(|c| *c < within.end)
                        && self.object(code, i..close, base, depth, out)
                    {
                        i = close + 1;
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// One object, when it is a route.
    fn object(&self, code: &Code, at: std::ops::Range<usize>, base: &str, depth: u8, out: &mut Vec<Shown>) -> bool {
        let (text, close) = (code.text, at.end);
        let inner = &text[at.start + 1..close];
        let props = parts(inner);
        let prop = |name: &str| props.iter().find_map(|p| p.strip_prefix(name).and_then(|r| r.trim_start().strip_prefix(':')).map(str::trim));
        let path = prop("path").and_then(|p| path_value(p, self.consts));
        let index = prop("index") == Some("true");
        let children = prop("children");
        let shows = ["element", "component", "Component", "components", "lazy", "loadComponent"].iter().find_map(|k| prop(k));
        if path.is_none() && !index && (children.is_none() || shows.is_none() && depth == 0) || path.is_none() && prop("path").is_some() {
            return false;
        }
        let here = full_path(base, path.as_deref().unwrap_or_default());
        let redirects = props.iter().any(|p| p.starts_with("redirect")) || shows.is_some_and(|s| s.starts_with("<Navigate") || s.starts_with("<Redirect")) || shows.is_none() && prop("loader").is_some_and(|l| l.contains("redirect("));
        let mut below = Vec::new();
        if let Some(list) = children {
            let at = list.as_ptr() as usize - text.as_ptr() as usize;
            if list.starts_with('[') {
                self.objects(code, at..code.pairs.get(&at).copied().unwrap_or(close), &here, depth + 1, &mut below);
            } else {
                self.list(code.file, list, &here, depth + 1, &mut below);
            }
        }
        // A layout is drawn around its index child; without one it is what the path shows.
        let own = (path.is_some() || index) && !redirects && !catches_all(path.as_deref().unwrap_or_default()) && (shows.is_some() || children.is_none());
        if own && !below.iter().any(|s: &Shown| s.route == here) {
            out.push(Shown { route: here, file: shows.and_then(|s| self.component(code.file, s)) });
        }
        out.append(&mut below);
        true
    }

    /// The routes of a list named elsewhere: `children: orderRoutes`, `...adminRoutes`.
    fn list(&self, file: &str, expr: &str, base: &str, depth: u8, out: &mut Vec<Shown>) {
        let name = ident(expr);
        if name.is_empty() || depth > 6 {
            return;
        }
        let (from, name) = match self.defined(file, name, 0) {
            Some(found) => found,
            None => return,
        };
        let Some(text) = self.texts.get(&from) else { return };
        let at = match name.as_str() {
            "default" => text.find("export default").map(|i| i + 14),
            n => ["const ", "let ", "var "].iter().find_map(|k| text.match_indices(&format!("{k}{n}")).find(|(i, m)| !text[i + m.len()..].starts_with(is_ident)).map(|(i, m)| i + m.len())),
        };
        let Some(open) = at.and_then(|at| text[at..].find(['[', ';']).map(|i| at + i)).map(|o| if text[o..].starts_with("[]") { text[o + 2..].find('[').map_or(o, |i| o + 2 + i) } else { o }).filter(|o| text[*o..].starts_with('[')) else { return };
        let pairs = pairs(text);
        let Some(close) = pairs.get(&open).copied() else { return };
        if from != file {
            self.taken.borrow_mut().insert(from.clone());
        }
        self.objects(&Code { file: &from, text, pairs }, open..close, base, depth.max(1) + 1, out);
    }

    /// The file and name a name of `file` stands for, through imports and barrels. `default` for a default export.
    fn defined(&self, file: &str, name: &str, depth: u8) -> Option<(String, String)> {
        // Barrels may pass each other on in a circle.
        if depth > 5 {
            return None;
        }
        let text = self.texts.get(file)?;
        let given = if name == "default" { None } else { js_imports(text).remove(name) };
        let Some((module, export)) = given else {
            if depth > 0 && !declares(text, name) {
                for (as_name, from) in passed_on(text).into_iter().filter(|(n, _)| n == name || n == "*") {
                    let Some(target) = self.index.resolve(file, &from.module) else { continue };
                    let wanted = if as_name == "*" { name } else { &from.name };
                    if let Some(found) = self.defined(&target, wanted, depth + 1).filter(|(f, n)| self.texts.get(f).is_some_and(|t| declares(t, n))) {
                        return Some(found);
                    }
                }
            }
            return Some((file.to_string(), name.to_string()));
        };
        let target = self.index.resolve(file, &module)?;
        self.defined(&target, &export, depth + 1).or(Some((target, export)))
    }

    /// The file of the component a route shows: `<Card />`, `Card`, `() => import("./Card")`, or one inside wrappers.
    fn component(&self, file: &str, shows: &str) -> Option<String> {
        if let Some(found) = self.lazily(file, clip(shows, 400)) {
            return Some(found);
        }
        let shows = shows.trim().trim_start_matches('(').trim_start();
        let name = if shows.starts_with('<') { innermost(shows)? } else { ident(shows).to_string() };
        if name.is_empty() {
            return None;
        }
        let text = self.texts.get(file)?;
        // `const Orders = lazy(() => import("./pages/Orders"))`
        if let Some(at) = ["const ", "let ", "var "].iter().find_map(|k| text.find(&format!("{k}{name} ")).or_else(|| text.find(&format!("{k}{name}=")))) {
            let statement = clip(&text[at..], 400).split([';']).next().unwrap_or_default();
            if let Some(found) = self.lazily(file, statement.split("\nconst ").next().unwrap_or(statement)) {
                return Some(found);
            }
        }
        self.defined(file, &name, 0).map(|(f, _)| f)
    }

    fn lazily(&self, file: &str, code: &str) -> Option<String> {
        let at = code.find("import(")?;
        let module = crate::domains::text::strings(&code[at..]).into_iter().next()?;
        self.index.resolve(file, &module)
    }

    /// `<Route path="…" element={…}>` elements, nested as they are written.
    fn elements(&self, file: &str, text: &str, out: &mut Vec<Shown>) {
        struct Open {
            base: String,
            own: Option<Shown>,
            from: usize,
        }
        let mut stack: Vec<Open> = Vec::new();
        let close = |stack: &mut Vec<Open>, out: &mut Vec<Shown>| {
            if let Some(Open { own: Some(own), from, .. }) = stack.pop()
                && !out[from..].iter().any(|s| s.route == own.route)
            {
                out.insert(from, own);
            }
        };
        let mut i = 0;
        while let Some(at) = text[i..].find('<').map(|n| i + n) {
            let rest = &text[at..];
            if rest.starts_with("</Route>") {
                close(&mut stack, out);
                i = at + 8;
                continue;
            }
            let Some(after) = rest.strip_prefix("<Route").filter(|r| r.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')) else {
                i = at + 1;
                continue;
            };
            let Some(tag) = tag(rest) else { break };
            let attr = |name: &str| attribute(&after[..tag.end - 6], name);
            let base = stack.last().map(|o| o.base.clone()).unwrap_or_default();
            let given = attr("path").map(|v| paths(v, self.consts)).unwrap_or_default();
            let index = attr("index").is_some();
            let nested = !tag.closed && rest[tag.end..].find("</Route>").is_some();
            // Version 5 writes what a route shows between its tags.
            let child = (nested && !text[at + tag.end..].trim_start().starts_with("<Route")).then(|| text[at + tag.end..].trim_start()).filter(|c| c.starts_with('<') && !c.starts_with("</"));
            let shows = ["element", "component", "Component", "render", "lazy"].iter().find_map(|k| attr(k)).or(child);
            let redirects = shows.is_some_and(|s| s.contains("<Navigate") || s.contains("<Redirect"));
            let mut made: Vec<Shown> = Vec::new();
            for path in given.iter().map(String::as_str).chain((given.is_empty() && index).then_some("")) {
                if !redirects && !catches_all(path) && (shows.is_some() || !nested) {
                    made.push(Shown { route: full_path(&base, path), file: shows.and_then(|s| self.component(file, s)) });
                }
            }
            let below = given.first().map_or(base.clone(), |p| full_path(&base, p));
            if nested {
                let own = if made.is_empty() { None } else { Some(made.remove(0)) };
                stack.push(Open { base: below, own, from: out.len() });
            }
            out.append(&mut made);
            i = at + tag.end;
        }
        while !stack.is_empty() {
            close(&mut stack, out);
        }
    }
}

fn declares(text: &str, name: &str) -> bool {
    if name == "default" {
        return text.contains("export default") || text.contains(" as default") || text.contains("module.exports") || text.contains("<template");
    }
    ["const ", "let ", "var ", "function ", "class "].iter().any(|k| text.match_indices(&format!("{k}{name}")).any(|(i, m)| !text[i + m.len()..].starts_with(is_ident)))
}

struct Tag {
    /// Past the tag's `>`.
    end: usize,
    /// `<Card />`
    closed: bool,
}

/// The opening tag `s` starts with, whatever its attributes hold.
fn tag(s: &str) -> Option<Tag> {
    let bytes = s.as_bytes();
    let (mut i, mut depth) = (1, 0i32);
    while i < bytes.len() {
        if let Some(end) = string_from(s, i) {
            i = end;
            continue;
        }
        match bytes[i] {
            b'{' | b'(' | b'[' => depth += 1,
            b'}' | b')' | b']' => depth -= 1,
            b'>' if depth == 0 => return Some(Tag { end: i + 1, closed: bytes[i - 1] == b'/' }),
            _ => {}
        }
        i += 1;
    }
    None
}

/// The component inside its wrappers: `<Guard><Suspense><Orders /></Suspense></Guard>` → `Orders`.
fn innermost(shows: &str) -> Option<String> {
    let mut at = shows;
    let mut name = None;
    loop {
        let own = &at[1..];
        let written = own.split(|c: char| !is_ident(c) && c != '.').next().unwrap_or_default();
        if written.starts_with(|c: char| c.is_uppercase()) {
            name = Some(written.split('.').next().unwrap_or(written).to_string());
        }
        let Some(t) = tag(at).filter(|t| !t.closed) else { return name };
        let rest = at[t.end..].trim_start();
        if !rest.starts_with('<') || rest.starts_with("</") {
            return name;
        }
        at = rest;
    }
}

/// The value of an attribute of a tag, `""` for one with no value.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let (mut i, mut depth) = (0, 0i32);
    while i < bytes.len() {
        if let Some(end) = string_from(tag, i) {
            i = end;
            continue;
        }
        match bytes[i] {
            b'{' | b'(' | b'[' => depth += 1,
            b'}' | b')' | b']' => depth -= 1,
            _ if depth == 0 && tag[i..].starts_with(name) && (i == 0 || bytes[i - 1].is_ascii_whitespace()) => {
                let rest = &tag[i + name.len()..];
                if rest.starts_with(|c: char| is_ident(c) || c == '-') {
                    i += name.len();
                    continue;
                }
                let Some(value) = rest.trim_start().strip_prefix('=').map(str::trim_start) else { return Some("") };
                return Some(match value.chars().next() {
                    Some('{') => crate::domains::text::balanced(value, 0).map_or(value, |(inner, _)| inner.trim()),
                    Some('"' | '\'') => value.split_at(string_end(value, 0)).0,
                    _ => ident(value),
                });
            }
            _ => {}
        }
        i += tag[i..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn paths(value: &str, consts: &HashMap<String, String>) -> Vec<String> {
    match value.strip_prefix('[') {
        Some(list) => parts(list.trim_end_matches(']')).iter().filter_map(|p| path_value(p, consts)).collect(),
        None => path_value(value, consts).into_iter().collect(),
    }
}
