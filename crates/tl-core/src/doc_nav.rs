use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// The sidebar a project's docs site shows, read from its Starlight, Docusaurus, Mintlify or Fumadocs config.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SiteNav {
    pub tool: String,
    /// The config file it was read from.
    pub config: String,
    pub items: Vec<NavItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NavItem {
    pub label: String,
    /// The doc this entry opens; None for a heading.
    pub path: Option<String>,
    pub items: Vec<NavItem>,
}

/// File names worth reading to find a docs site's sidebar.
pub fn is_site_config(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(name, "docs.json" | "mint.json" | "meta.json" | "astro.config.mjs" | "astro.config.ts" | "astro.config.js" | "sidebars.js" | "sidebars.ts" | "sidebars.json") && !path.starts_with("threadline/")
}

/// A JavaScript or JSON value, as much of it as a sidebar needs.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
    Other,
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Value::Str(s)) => Some(s),
            _ => None,
        }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str, at: usize) -> Self {
        Parser { s: text.as_bytes(), at, depth: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.at).copied()
    }

    fn ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() {
                self.at += 1;
            } else if self.s[self.at..].starts_with(b"//") {
                while self.peek().is_some_and(|c| c != b'\n') {
                    self.at += 1;
                }
            } else if self.s[self.at..].starts_with(b"/*") {
                self.at += 2;
                while self.at < self.s.len() && !self.s[self.at..].starts_with(b"*/") {
                    self.at += 1;
                }
                self.at += 2;
            } else {
                break;
            }
        }
    }

    fn string(&mut self) -> String {
        let quote = self.s[self.at];
        self.at += 1;
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            self.at += 1;
            if c == b'\\' {
                if let Some(n) = self.peek() {
                    out.push(n);
                    self.at += 1;
                }
            } else if c == quote {
                break;
            } else {
                out.push(c);
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn ident(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$') {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.s[start..self.at]).into_owned()
    }

    /// Skips an expression this parser doesn't read, up to the `,` or closing bracket that ends it.
    fn skip(&mut self) {
        let mut depth = 0i32;
        while let Some(c) = self.peek() {
            match c {
                b'\'' | b'"' | b'`' => {
                    self.string();
                    continue;
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                }
                b',' if depth == 0 => return,
                _ => {}
            }
            self.at += 1;
        }
    }

    fn value(&mut self) -> Value {
        self.ws();
        self.depth += 1;
        let v = if self.depth > 40 {
            self.skip();
            Value::Other
        } else {
            match self.peek() {
                Some(b'{') => self.object(),
                Some(b'[') => self.array(),
                Some(b'\'' | b'"' | b'`') => Value::Str(self.string()),
                _ => {
                    self.skip();
                    Value::Other
                }
            }
        };
        self.depth -= 1;
        self.ws();
        if !matches!(self.peek(), Some(b',' | b'}' | b']' | b')') | None) {
            self.skip();
        }
        v
    }

    fn object(&mut self) -> Value {
        self.at += 1;
        let mut fields = Vec::new();
        loop {
            self.ws();
            match self.peek() {
                None => break,
                Some(b'}') => {
                    self.at += 1;
                    break;
                }
                Some(b',') => {
                    self.at += 1;
                    continue;
                }
                _ => {}
            }
            let key = match self.peek() {
                Some(b'\'' | b'"' | b'`') => self.string(),
                Some(b'.') => {
                    self.skip();
                    continue;
                }
                _ => self.ident(),
            };
            self.ws();
            if key.is_empty() || self.peek() != Some(b':') {
                self.skip();
                continue;
            }
            self.at += 1;
            let v = self.value();
            fields.push((key, v));
        }
        Value::Obj(fields)
    }

    fn array(&mut self) -> Value {
        self.at += 1;
        let mut items = Vec::new();
        loop {
            self.ws();
            match self.peek() {
                None => break,
                Some(b']') => {
                    self.at += 1;
                    break;
                }
                Some(b',') => {
                    self.at += 1;
                    continue;
                }
                Some(b'.') => {
                    self.skip();
                    continue;
                }
                _ => items.push(self.value()),
            }
        }
        Value::Arr(items)
    }
}

fn from_json(v: serde_json::Value) -> Value {
    match v {
        serde_json::Value::String(s) => Value::Str(s),
        serde_json::Value::Array(a) => Value::Arr(a.into_iter().map(from_json).collect()),
        serde_json::Value::Object(o) => Value::Obj(o.into_iter().map(|(k, v)| (k, from_json(v))).collect()),
        _ => Value::Other,
    }
}

/// Where a key's value starts, skipping mentions inside comments.
fn key_at(text: &str, key: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = text[from..].find(key).map(|i| i + from) {
        let line_start = text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0);
        let before = text[line_start..i].trim_start();
        let after = text[i + key.len()..].trim_start();
        let boundary = i == 0 || !text.as_bytes()[i - 1].is_ascii_alphanumeric();
        if boundary && !before.starts_with("//") && !before.starts_with('*') && after.starts_with(':') {
            return Some(i + key.len() + (text[i + key.len()..].len() - after.len()) + 1);
        }
        from = i + key.len();
    }
    None
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

fn under(dir: &str, rest: &str) -> String {
    let rest = rest.trim_matches('/');
    match (dir.is_empty(), rest.is_empty()) {
        (true, _) => rest.to_string(),
        (false, true) => dir.to_string(),
        (false, false) => format!("{dir}/{rest}"),
    }
}

struct Docs<'a> {
    by_slug: HashMap<String, &'a str>,
    titles: HashMap<&'a str, &'a str>,
    all: Vec<&'a str>,
}

impl<'a> Docs<'a> {
    fn new(docs: &'a [(String, String)]) -> Self {
        let mut by_slug = HashMap::new();
        for (p, _) in docs {
            let lower = p.to_ascii_lowercase();
            let bare = lower.rsplit_once('.').map(|(b, _)| b.to_string()).unwrap_or(lower.clone());
            for suffix in ["/index", "/readme"] {
                if let Some(d) = bare.strip_suffix(suffix) {
                    by_slug.entry(d.to_string()).or_insert(p.as_str());
                }
            }
            by_slug.insert(bare, p.as_str());
        }
        Docs { by_slug, titles: docs.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect(), all: docs.iter().map(|(p, _)| p.as_str()).collect() }
    }

    fn find(&self, base: &str, slug: &str) -> Option<&'a str> {
        let slug = slug.split(['#', '?']).next().unwrap_or("").trim_matches('/');
        self.by_slug.get(&under(base, slug).to_ascii_lowercase()).copied()
    }

    fn page(&self, base: &str, slug: &str, label: Option<&str>) -> Option<NavItem> {
        let path = self.find(base, slug)?;
        let label = label.filter(|l| !l.trim().is_empty()).map(str::to_string).unwrap_or_else(|| self.titles.get(path).map(|t| t.to_string()).unwrap_or_default());
        Some(NavItem { label, path: Some(path.to_string()), items: Vec::new() })
    }

    /// Every doc under `dir`, as a folder tree: index first, then pages by title, then subfolders.
    fn folder(&self, dir: &str) -> Vec<NavItem> {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let mut pages = Vec::new();
        let mut subs: Vec<String> = Vec::new();
        for p in self.all.iter().filter(|p| p.starts_with(&prefix)) {
            let rest = &p[prefix.len()..];
            match rest.split_once('/') {
                Some((sub, _)) => {
                    if !subs.iter().any(|s| s == sub) {
                        subs.push(sub.to_string());
                    }
                }
                None => pages.push(*p),
            }
        }
        let is_index = |p: &str| {
            let n = p.rsplit('/').next().unwrap_or(p).to_ascii_lowercase();
            n.starts_with("index.") || n.starts_with("readme.")
        };
        pages.sort_by_key(|p| (!is_index(p), self.titles.get(p).map(|t| t.to_lowercase()).unwrap_or_default()));
        subs.sort();
        let mut out: Vec<NavItem> = pages.into_iter().map(|p| NavItem { label: self.titles.get(p).map(|t| t.to_string()).unwrap_or_default(), path: Some(p.to_string()), items: Vec::new() }).collect();
        for s in subs {
            let items = self.folder(&format!("{prefix}{s}"));
            if !items.is_empty() {
                out.push(NavItem { label: title_case(&s), path: None, items });
            }
        }
        out
    }
}

fn title_case(slug: &str) -> String {
    slug.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .enumerate()
        .map(|(i, w)| {
            let mut c = w.chars();
            match c.next() {
                Some(f) if i == 0 => f.to_uppercase().chain(c).collect(),
                Some(f) => f.to_string() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn group(label: &str, items: Vec<NavItem>) -> Option<NavItem> {
    (!items.is_empty()).then(|| NavItem { label: label.to_string(), path: None, items })
}

fn mintlify(v: &Value, base: &str, docs: &Docs) -> Vec<NavItem> {
    match v {
        Value::Str(slug) => docs.page(base, slug, None).into_iter().collect(),
        Value::Arr(items) => items.iter().flat_map(|i| mintlify(i, base, docs)).collect(),
        Value::Obj(_) => {
            let label = ["group", "tab", "anchor", "dropdown", "version", "language", "item"].iter().find_map(|k| v.str(k));
            let mut items = Vec::new();
            for key in ["navigation", "tabs", "anchors", "dropdowns", "versions", "languages", "groups", "pages", "items"] {
                if let Some(child) = v.get(key) {
                    items.extend(mintlify(child, base, docs));
                }
            }
            match label {
                Some(l) => group(l, items).into_iter().collect(),
                None => items,
            }
        }
        Value::Other => Vec::new(),
    }
}

fn starlight(v: &Value, base: &str, docs: &Docs) -> Vec<NavItem> {
    match v {
        Value::Str(slug) => docs.page(base, slug, None).into_iter().collect(),
        Value::Arr(items) => items.iter().flat_map(|i| starlight(i, base, docs)).collect(),
        Value::Obj(_) => {
            let label = v.str("label");
            if let Some(items) = v.get("items") {
                return group(label.unwrap_or(""), starlight(items, base, docs)).into_iter().collect();
            }
            if let Some(dir) = v.get("autogenerate").and_then(|a| a.str("directory")) {
                return group(label.unwrap_or(dir), docs.folder(&under(base, dir))).into_iter().collect();
            }
            let slug = v.str("slug").or_else(|| v.str("link").filter(|l| !l.contains("://")));
            slug.and_then(|s| docs.page(base, s, label)).into_iter().collect()
        }
        Value::Other => Vec::new(),
    }
}

fn docusaurus(v: &Value, base: &str, docs: &Docs) -> Vec<NavItem> {
    match v {
        Value::Str(id) => docs.page(base, id, None).into_iter().collect(),
        Value::Arr(items) => items.iter().flat_map(|i| docusaurus(i, base, docs)).collect(),
        Value::Obj(fields) => match v.str("type") {
            Some("doc") | Some("ref") => v.str("id").and_then(|id| docs.page(base, id, v.str("label"))).into_iter().collect(),
            Some("category") => {
                let mut items = docusaurus(v.get("items").unwrap_or(&Value::Other), base, docs);
                let link = v.get("link").filter(|l| l.str("type") == Some("doc")).and_then(|l| l.str("id")).and_then(|id| docs.find(base, id));
                if items.is_empty() && link.is_none() {
                    return Vec::new();
                }
                if let Some(p) = link {
                    items.retain(|i| i.path.as_deref() != Some(p));
                }
                vec![NavItem { label: v.str("label").unwrap_or("").to_string(), path: link.map(String::from), items }]
            }
            Some("autogenerated") => v.str("dirName").map(|d| docs.folder(&under(base, d))).unwrap_or_default(),
            Some(_) => Vec::new(),
            None => fields.iter().filter_map(|(k, items)| group(k, docusaurus(items, base, docs))).collect(),
        },
        Value::Other => Vec::new(),
    }
}

fn fumadocs(dir: &str, metas: &HashMap<String, Value>, docs: &Docs) -> Vec<NavItem> {
    let Some(Value::Arr(pages)) = metas.get(dir).and_then(|m| m.get("pages")) else { return docs.folder(dir).into_iter().map(|i| fumadocs_folder(i, dir, metas, docs)).collect() };
    let mut listed: HashSet<String> = HashSet::new();
    let mut out: Vec<NavItem> = Vec::new();
    let mut section: Option<NavItem> = None;
    let rest_mark = || NavItem { label: "\u{0}rest".into(), path: None, items: Vec::new() };
    let entry = |name: &str| -> Option<NavItem> {
        let sub = under(dir, name);
        if docs.all.iter().any(|p| p.starts_with(&format!("{sub}/"))) {
            let label = metas.get(&sub).and_then(|m| m.str("title")).map(String::from).unwrap_or_else(|| title_case(name));
            let index = docs.find(&sub, "");
            let mut items = fumadocs(&sub, metas, docs);
            if let Some(p) = index {
                items.retain(|i| i.path.as_deref() != Some(p));
            }
            return Some(NavItem { label, path: index.map(String::from), items });
        }
        docs.page(dir, name, None)
    };
    for p in pages {
        let Value::Str(name) = p else { continue };
        let item = if let Some(label) = name.strip_prefix("---").and_then(|n| n.strip_suffix("---")) {
            out.extend(section.take());
            section = Some(NavItem { label: label.trim().to_string(), path: None, items: Vec::new() });
            continue;
        } else if name.starts_with("...") || name == "z...a" {
            Some(rest_mark())
        } else if name.starts_with('!') || name.starts_with('[') {
            listed.insert(name.trim_start_matches('!').to_string());
            None
        } else {
            listed.insert(name.clone());
            entry(name)
        };
        if let Some(item) = item {
            match section.as_mut() {
                Some(s) => s.items.push(item),
                None => out.push(item),
            }
        }
    }
    out.extend(section.take());
    let rest: Vec<NavItem> = docs.folder(dir).into_iter().filter(|i| !listed.contains(&nav_name(i, dir))).map(|i| fumadocs_folder(i, dir, metas, docs)).collect();
    let fill = |items: Vec<NavItem>| -> Vec<NavItem> { items.into_iter().flat_map(|i| if i.label == "\u{0}rest" { rest.clone() } else { vec![i] }).collect() };
    fill(out)
        .into_iter()
        .map(|mut i| {
            if i.path.is_none() {
                i.items = fill(std::mem::take(&mut i.items));
            }
            i
        })
        .filter(|i| i.path.is_some() || !i.items.is_empty())
        .collect()
}

fn nav_name(item: &NavItem, dir: &str) -> String {
    match &item.path {
        Some(p) => {
            let rest = p.strip_prefix(&format!("{dir}/")).unwrap_or(p);
            rest.rsplit_once('.').map(|(n, _)| n.to_string()).unwrap_or(rest.to_string())
        }
        None => item.label.to_lowercase().replace(' ', "-"),
    }
}

fn fumadocs_folder(item: NavItem, dir: &str, metas: &HashMap<String, Value>, docs: &Docs) -> NavItem {
    if item.path.is_some() {
        return item;
    }
    let sub = under(dir, &item.label.to_lowercase().replace(' ', "-"));
    if metas.contains_key(&sub) {
        let label = metas.get(&sub).and_then(|m| m.str("title")).map(String::from).unwrap_or(item.label);
        return NavItem { label, path: None, items: fumadocs(&sub, metas, docs) };
    }
    item
}

fn count(items: &[NavItem]) -> usize {
    items.iter().map(|i| usize::from(i.path.is_some()) + count(&i.items)).sum()
}

/// The first docs-site sidebar found among `configs` (path and text), with entries matched to `docs` (path and title).
pub fn site_nav(configs: &[(String, String)], docs: &[(String, String)]) -> Option<SiteNav> {
    let lookup = Docs::new(docs);
    let mut found: Vec<SiteNav> = Vec::new();
    let metas: HashMap<String, Value> = configs
        .iter()
        .filter(|(p, _)| p.ends_with("meta.json"))
        .filter_map(|(p, t)| serde_json::from_str::<serde_json::Value>(t).ok().map(|v| (dir_of(p).to_string(), from_json(v))))
        .filter(|(_, v)| v.get("pages").is_some() || v.get("title").is_some())
        .collect();
    for (path, text) in configs {
        let name = path.rsplit('/').next().unwrap_or(path);
        let dir = dir_of(path);
        let nav = match name {
            "docs.json" | "mint.json" => {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { continue };
                let v = from_json(v);
                let Some(n) = v.get("navigation") else { continue };
                SiteNav { tool: "Mintlify".into(), config: path.clone(), items: mintlify(n, dir, &lookup) }
            }
            n if n.starts_with("astro.config") && text.contains("starlight") => {
                let Some(at) = key_at(text, "sidebar") else { continue };
                let v = Parser::new(text, at).value();
                SiteNav { tool: "Starlight".into(), config: path.clone(), items: starlight(&v, &under(dir, "src/content/docs"), &lookup) }
            }
            "sidebars.js" | "sidebars.ts" | "sidebars.json" => {
                let v = if name.ends_with(".json") {
                    serde_json::from_str::<serde_json::Value>(text).ok().map(from_json)
                } else {
                    ["module.exports", "export default", "const sidebars"].iter().filter_map(|k| text.find(k)).min().and_then(|i| text[i..].find('{').map(|j| i + j)).map(|i| Parser::new(text, i).value())
                };
                let Some(v) = v else { continue };
                let mut items = docusaurus(&v, &under(dir, "docs"), &lookup);
                if let [only] = items.as_slice()
                    && only.path.is_none()
                {
                    items = only.items.clone();
                }
                SiteNav { tool: "Docusaurus".into(), config: path.clone(), items }
            }
            _ => continue,
        };
        found.push(nav);
    }
    let roots: Vec<&String> = metas.keys().filter(|d| !metas.contains_key(dir_of(d)) || dir_of(d) == d.as_str()).collect();
    for root in roots {
        let items = fumadocs(root, &metas, &lookup);
        found.push(SiteNav { tool: "Fumadocs".into(), config: format!("{root}/meta.json"), items });
    }
    found.into_iter().filter(|n| count(&n.items) >= 2).max_by_key(|n| count(&n.items))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs(paths: &[&str]) -> Vec<(String, String)> {
        paths.iter().map(|p| (p.to_string(), title_case(p.rsplit('/').next().unwrap_or(p).split('.').next().unwrap_or(p)))).collect()
    }

    fn labels(items: &[NavItem]) -> Vec<String> {
        items.iter().map(|i| if i.items.is_empty() { i.label.clone() } else { format!("{} [{}]", i.label, labels(&i.items).join(", ")) }).collect()
    }

    #[test]
    fn reads_a_starlight_sidebar_with_comments_links_and_autogenerate() {
        let config = r#"
import starlight from '@astrojs/starlight';
// sidebar: [ 'not this' ]
export default defineConfig({
  integrations: [
    starlight({
      title: 'Starter',
      sidebar: [
        { label: 'Overview', link: '/overview' },
        {
          label: 'Start Here',
          items: [
            // Each item here is one entry
            { label: 'Create New App', link: '/getting-started/create-new-app/' },
            { label: 'GitHub', link: 'https://github.com/x' },
          ],
        },
        { label: 'Guides', autogenerate: { directory: 'guides' } },
        'faq',
      ],
      customCss: [process.env.X ? './a.css' : './b.css'],
    }),
  ],
});"#;
        let d = docs(&["docs/src/content/docs/overview.md", "docs/src/content/docs/getting-started/create-new-app.mdx", "docs/src/content/docs/guides/navigation.md", "docs/src/content/docs/guides/auth.mdx", "docs/src/content/docs/faq.md"]);
        let nav = site_nav(&[("docs/astro.config.mjs".into(), config.into())], &d).expect("nav");
        assert_eq!(nav.tool, "Starlight");
        assert_eq!(labels(&nav.items), vec!["Overview", "Start Here [Create New App]", "Guides [Auth, Navigation]", "Faq"]);
        assert_eq!(nav.items[1].items[0].path.as_deref(), Some("docs/src/content/docs/getting-started/create-new-app.mdx"));
    }

    #[test]
    fn reads_mintlify_navigation() {
        let config = r#"{"name": "x", "navigation": {"anchors": [{"anchor": "Documentation", "groups": [{"group": "Get Started", "pages": ["introduction", "essentials/getting-started", {"group": "Nested", "pages": ["essentials/ai-chat"]}]}]}]}}"#;
        let d = docs(&["docs/introduction.mdx", "docs/essentials/getting-started.mdx", "docs/essentials/ai-chat.mdx"]);
        let nav = site_nav(&[("docs/docs.json".into(), config.into())], &d).expect("nav");
        assert_eq!(nav.tool, "Mintlify");
        assert_eq!(labels(&nav.items), vec!["Documentation [Get Started [Introduction, Getting started, Nested [Ai chat]]]"]);
    }

    #[test]
    fn reads_fumadocs_meta_files_with_separators_and_rest() {
        let configs = vec![
            ("apps/docs/content/docs/meta.json".to_string(), r#"{"title": "Documentation", "pages": ["---Guides---", "users", "---Resources---", "..."]}"#.to_string()),
            ("apps/docs/content/docs/users/meta.json".to_string(), r#"{"title": "Users", "pages": ["getting-started", "documents"]}"#.to_string()),
        ];
        let d = docs(&["apps/docs/content/docs/index.mdx", "apps/docs/content/docs/users/getting-started.mdx", "apps/docs/content/docs/users/documents/index.mdx", "apps/docs/content/docs/users/documents/sending.mdx", "apps/docs/content/docs/policies/terms.mdx"]);
        let nav = site_nav(&configs, &d).expect("nav");
        assert_eq!(nav.tool, "Fumadocs");
        assert_eq!(labels(&nav.items), vec!["Guides [Users [Getting started, Documents [Sending]]]", "Resources [Index, Policies [Terms]]"]);
        assert_eq!(nav.items[0].items[0].items[1].path.as_deref(), Some("apps/docs/content/docs/users/documents/index.mdx"));
    }

    #[test]
    fn reads_docusaurus_sidebars() {
        let config = "/** @type */\nconst sidebars = {\n  tutorialSidebar: [\n    'intro',\n    { type: 'category', label: 'Basics', items: ['basics/setup', { type: 'doc', id: 'basics/deploy', label: 'Ship it' }] },\n    { type: 'link', label: 'Blog', href: 'https://x' },\n  ],\n};\nexport default sidebars;";
        let d = docs(&["website/docs/intro.md", "website/docs/basics/setup.md", "website/docs/basics/deploy.md"]);
        let nav = site_nav(&[("website/sidebars.js".into(), config.into())], &d).expect("nav");
        assert_eq!(labels(&nav.items), vec!["Intro", "Basics [Setup, Ship it]"]);
    }

    #[test]
    fn nothing_without_a_config_that_names_docs() {
        assert!(site_nav(&[("docs.json".into(), "{\"docs\": []}".into())], &docs(&["README.md"])).is_none());
        assert!(is_site_config("apps/docs/content/docs/meta.json") && !is_site_config("threadline/docs.json") && !is_site_config("package.json"));
    }
}
