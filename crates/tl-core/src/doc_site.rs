use crate::doc_health::Purpose;
use crate::doc_index::DocKind;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The docs-site tool an export is written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SiteTool {
    Starlight,
    Docusaurus,
    Mkdocs,
}

impl SiteTool {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "starlight" | "astro" => Some(SiteTool::Starlight),
            "docusaurus" => Some(SiteTool::Docusaurus),
            "mkdocs" | "material" => Some(SiteTool::Mkdocs),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SiteTool::Starlight => "Starlight",
            SiteTool::Docusaurus => "Docusaurus",
            SiteTool::Mkdocs => "MkDocs",
        }
    }

    /// The folder the pages go in, inside the exported folder.
    pub fn content_dir(self) -> &'static str {
        match self {
            SiteTool::Starlight => "src/content/docs",
            SiteTool::Docusaurus | SiteTool::Mkdocs => "docs",
        }
    }

    /// What to run in the exported folder to see the site and to build it.
    pub fn commands(self) -> Vec<String> {
        match self {
            SiteTool::Starlight | SiteTool::Docusaurus => vec!["npm install".into(), if self == SiteTool::Starlight { "npm run dev".into() } else { "npm start".into() }, "npm run build".into()],
            SiteTool::Mkdocs => vec!["pip install -r requirements.txt".into(), "mkdocs serve".into(), "mkdocs build".into()],
        }
    }
}

/// A doc as the export reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SiteDoc {
    pub path: String,
    pub title: String,
    pub summary: String,
    pub kind: Option<DocKind>,
    pub purpose: Option<Purpose>,
    pub generated: bool,
    pub text: String,
}

/// A group of the sidebar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SiteGroup {
    pub label: String,
    /// Page titles, in order.
    pub pages: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteFile {
    pub path: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Site {
    pub files: Vec<SiteFile>,
    pub groups: Vec<SiteGroup>,
    /// Images the docs show, as the repository path and where it goes in the export.
    pub assets: Vec<(String, String)>,
    pub pages: u32,
}

/// What an export would write, for review before anything is written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SitePlan {
    pub tool: SiteTool,
    pub pages: u32,
    pub groups: Vec<SiteGroup>,
    /// Every file of the export, relative to the folder.
    pub files: Vec<String>,
    /// The site as one page that needs nothing installed.
    pub preview: String,
    pub commands: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SiteExported {
    pub tool: SiteTool,
    pub dir: String,
    pub files: u32,
    pub pages: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub bytes: u64,
    pub commands: Vec<String>,
}

struct Page<'a> {
    doc: &'a SiteDoc,
    /// Where the page goes, without its extension: `index`, `guides/setup`.
    slug: String,
    group: usize,
}

const GROUPS: &[&str] = &["Wiki", "Tutorials", "How-to guides", "Reference", "Explanation", "More"];

fn slug_part(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_alphanumeric() || c == '_' || c == '.' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches(['-', '.']).to_string()
}

fn slug_of(path: &str) -> String {
    let no_ext = path.rsplit_once('.').map(|(p, _)| p).unwrap_or(path);
    let parts: Vec<String> = no_ext.split('/').map(slug_part).filter(|p| !p.is_empty()).collect();
    let mut parts: Vec<String> = if parts.first().is_some_and(|p| p == "docs") && parts.len() > 1 { parts[1..].to_vec() } else { parts };
    if parts.first().is_some_and(|p| p == "threadline") && parts.len() > 1 {
        parts.remove(0);
    }
    // A folder's README is its index page; `readme` alone is the home page.
    if parts.last().is_some_and(|p| p == "readme") {
        parts.pop();
        parts.push("index".into());
    }
    parts.join("/")
}

fn group_of(d: &SiteDoc) -> usize {
    if crate::wiki::is_wiki_path(&d.path) {
        return 0;
    }
    if d.generated {
        return 3;
    }
    match d.purpose {
        Some(Purpose::Tutorial) => 1,
        Some(Purpose::HowTo) => 2,
        Some(Purpose::Reference) => 3,
        Some(Purpose::Explanation) => 4,
        None => 5,
    }
}

fn published(d: &SiteDoc) -> bool {
    !matches!(d.kind, Some(DocKind::Agent | DocKind::Meta)) && d.text.chars().any(char::is_alphanumeric)
}

fn pages(docs: &[SiteDoc]) -> Vec<Page<'_>> {
    let mut taken: HashMap<String, u32> = HashMap::new();
    let home = docs.iter().find(|d| d.path.to_ascii_lowercase().starts_with("readme.") && published(d)).or_else(|| docs.iter().find(|d| d.path == crate::wiki::OVERVIEW)).map(|d| d.path.as_str());
    let mut out: Vec<Page> = Vec::new();
    for d in docs.iter().filter(|d| published(d)) {
        let mut slug = if Some(d.path.as_str()) == home { "index".to_string() } else { slug_of(&d.path) };
        if slug.is_empty() || (slug == "index" && Some(d.path.as_str()) != home) {
            slug = format!("{}-page", slug_part(&d.title).trim_matches('-'));
        }
        let n = taken.entry(slug.clone()).or_default();
        *n += 1;
        if *n > 1 {
            slug = format!("{slug}-{n}");
        }
        out.push(Page { doc: d, slug, group: group_of(d) });
    }
    out.sort_by(|a, b| {
        let key = |p: &Page| (p.slug != "index", p.group, p.doc.path != crate::wiki::OVERVIEW, p.doc.path != crate::wiki::TOUR, p.doc.title.to_lowercase());
        key(a).cmp(&key(b))
    });
    out
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

fn resolve(from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = if target.starts_with('/') { Vec::new() } else { dir_of(from).split('/').filter(|p| !p.is_empty()).collect() };
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

fn relative(from_slug: &str, to: &str) -> String {
    let from: Vec<&str> = dir_of(from_slug).split('/').filter(|p| !p.is_empty()).collect();
    let to: Vec<&str> = to.split('/').collect();
    let same = from.iter().zip(to.iter()).take_while(|(a, b)| a == b).count().min(to.len().saturating_sub(1));
    let mut out: Vec<String> = from[same..].iter().map(|_| "..".to_string()).collect();
    out.extend(to[same..].iter().map(|s| s.to_string()));
    out.join("/")
}

const IMAGES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// One Markdown link or image found in a line: where it starts and ends, its label and its target.
fn links(line: &str) -> Vec<(usize, usize, bool, String, String)> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'['
            && let Some(close) = line[i..].find("](").map(|c| c + i)
            && let Some(end) = line[close + 2..].find(')').map(|e| e + close + 2)
            && !line[i + 1..close].contains('\n')
        {
            let image = i > 0 && bytes[i - 1] == b'!';
            let target = line[close + 2..end].split_whitespace().next().unwrap_or("").to_string();
            out.push((if image { i - 1 } else { i }, end + 1, image, line[i + 1..close].to_string(), target));
            i = end + 1;
            continue;
        }
        i += 1;
    }
    out
}

/// A doc's body for the site: links between docs point at the exported pages, images at copied files,
/// and links to code that isn't part of the site keep their text only.
fn rewrite(page: &Page, by_path: &HashMap<&str, &str>, tool: SiteTool, assets: &mut Vec<(String, String)>) -> String {
    let (_, body) = crate::docs::frontmatter(&page.doc.text);
    let mut out = String::new();
    let mut fence = false;
    let mut title_dropped = false;
    for line in body.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if fence {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if tool == SiteTool::Starlight && !title_dropped && t.starts_with("# ") {
            // Starlight prints the title from the front matter.
            title_dropped = true;
            continue;
        }
        let mut rest = 0;
        let mut text = String::new();
        for (start, end, image, label, target) in links(line) {
            text.push_str(&line[rest..start]);
            rest = end;
            let (path, anchor) = target.split_once('#').map(|(p, a)| (p, Some(a))).unwrap_or((&target, None));
            if path.is_empty() || path.contains("://") || path.starts_with("mailto:") {
                text.push_str(&line[start..end]);
                continue;
            }
            let Some(full) = resolve(&page.doc.path, path) else {
                text.push_str(&label);
                continue;
            };
            if let Some(slug) = by_path.get(full.as_str()) {
                let to = match tool {
                    SiteTool::Starlight => match route(slug) {
                        "" => "/".to_string(),
                        r => format!("/{r}/"),
                    },
                    SiteTool::Docusaurus | SiteTool::Mkdocs => format!("{}.md", relative(&page.slug, slug)),
                };
                text.push_str(&format!("[{label}]({to}{})", anchor.map(|a| format!("#{a}")).unwrap_or_default()));
            } else if image && IMAGES.contains(&full.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str()) {
                let name = format!("assets/{}", full.split('/').map(slug_part).collect::<Vec<_>>().join("-"));
                if !assets.iter().any(|(from, _)| *from == full) {
                    assets.push((full.clone(), name.clone()));
                }
                let to = match tool {
                    SiteTool::Starlight => format!("/{name}"),
                    SiteTool::Docusaurus | SiteTool::Mkdocs => relative(&page.slug, &name),
                };
                text.push_str(&format!("![{label}]({to})"));
            } else {
                text.push_str(&label);
            }
        }
        text.push_str(&line[rest..]);
        out.push_str(&text);
        out.push('\n');
    }
    out.trim().to_string() + "\n"
}

/// A page's address without the `index` a folder's first page is filed as.
fn route(slug: &str) -> &str {
    if slug == "index" { "" } else { slug.strip_suffix("/index").unwrap_or(slug) }
}

fn yaml(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "))
}

fn js(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'").replace('\n', " "))
}

fn grouped<'a>(pages: &'a [Page<'a>]) -> Vec<(&'static str, Vec<&'a Page<'a>>)> {
    GROUPS.iter().enumerate().map(|(i, g)| (*g, pages.iter().filter(|p| p.group == i && p.slug != "index").collect::<Vec<_>>())).filter(|(_, list)| !list.is_empty()).collect()
}

fn front_matter(p: &Page, tool: SiteTool) -> String {
    let mut out = format!("---\ntitle: {}\n", yaml(&p.doc.title));
    if !p.doc.summary.trim().is_empty() {
        out.push_str(&format!("description: {}\n", yaml(p.doc.summary.trim())));
    }
    if tool == SiteTool::Docusaurus && p.slug == "index" {
        out.push_str("slug: /\n");
    }
    out.push_str("---\n\n");
    out
}

fn starlight(name: &str, pages: &[Page]) -> Vec<SiteFile> {
    let mut sidebar = String::new();
    for (label, list) in grouped(pages) {
        sidebar.push_str(&format!("        {{\n          label: {},\n          items: [\n", js(label)));
        for p in list {
            sidebar.push_str(&format!("            {{ label: {}, slug: {} }},\n", js(&p.doc.title), js(route(&p.slug))));
        }
        sidebar.push_str("          ],\n        },\n");
    }
    vec![
        SiteFile { path: "package.json".into(), text: format!("{{\n  \"name\": {},\n  \"type\": \"module\",\n  \"private\": true,\n  \"scripts\": {{\n    \"dev\": \"astro dev\",\n    \"build\": \"astro build\",\n    \"preview\": \"astro preview\"\n  }},\n  \"dependencies\": {{\n    \"@astrojs/starlight\": \"^0.43.0\",\n    \"astro\": \"^7.2.10\",\n    \"astro-mermaid\": \"^2.2.2\",\n    \"mermaid\": \"^11.0.0\"\n  }}\n}}\n", serde_json::Value::String(format!("{}-docs", slug_part(name)))) },
        SiteFile { path: "astro.config.mjs".into(), text: format!("import {{ defineConfig }} from 'astro/config';\nimport starlight from '@astrojs/starlight';\nimport mermaid from 'astro-mermaid';\n\nexport default defineConfig({{\n  integrations: [\n    mermaid(),\n    starlight({{\n      title: {},\n      sidebar: [\n{sidebar}      ],\n    }}),\n  ],\n}});\n", js(name)) },
        SiteFile { path: "src/content.config.ts".into(), text: "import { defineCollection } from 'astro:content';\nimport { docsLoader } from '@astrojs/starlight/loaders';\nimport { docsSchema } from '@astrojs/starlight/schema';\n\nexport const collections = {\n  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),\n};\n".into() },
    ]
}

fn docusaurus(name: &str, pages: &[Page]) -> Vec<SiteFile> {
    let mut sidebar = String::from("export default {\n  docs: [\n");
    if pages.iter().any(|p| p.slug == "index") {
        sidebar.push_str("    'index',\n");
    }
    for (label, list) in grouped(pages) {
        sidebar.push_str(&format!("    {{\n      type: 'category',\n      label: {},\n      collapsed: false,\n      items: [\n", js(label)));
        for p in list {
            sidebar.push_str(&format!("        {},\n", js(&p.slug)));
        }
        sidebar.push_str("      ],\n    },\n");
    }
    sidebar.push_str("  ],\n};\n");
    vec![
        SiteFile { path: "package.json".into(), text: format!("{{\n  \"name\": {},\n  \"private\": true,\n  \"scripts\": {{\n    \"start\": \"docusaurus start\",\n    \"build\": \"docusaurus build\",\n    \"serve\": \"docusaurus serve\"\n  }},\n  \"dependencies\": {{\n    \"@docusaurus/core\": \"^3.10.0\",\n    \"@docusaurus/preset-classic\": \"^3.10.0\",\n    \"@docusaurus/theme-mermaid\": \"^3.10.0\",\n    \"@mdx-js/react\": \"^3.0.0\",\n    \"clsx\": \"^2.0.0\",\n    \"prism-react-renderer\": \"^2.3.0\",\n    \"react\": \"^19.0.0\",\n    \"react-dom\": \"^19.0.0\"\n  }}\n}}\n", serde_json::Value::String(format!("{}-docs", slug_part(name)))) },
        SiteFile { path: "docusaurus.config.js".into(), text: format!("export default {{\n  title: {},\n  url: 'http://localhost',\n  baseUrl: '/',\n  onBrokenLinks: 'warn',\n  markdown: {{\n    format: 'detect',\n    mermaid: true,\n    hooks: {{ onBrokenMarkdownLinks: 'warn', onBrokenMarkdownImages: 'warn' }},\n  }},\n  themes: ['@docusaurus/theme-mermaid'],\n  presets: [['classic', {{ docs: {{ routeBasePath: '/', sidebarPath: './sidebars.js' }}, blog: false }}]],\n}};\n", js(name)) },
        SiteFile { path: "sidebars.js".into(), text: sidebar },
    ]
}

fn mkdocs(name: &str, pages: &[Page]) -> Vec<SiteFile> {
    let mut nav = String::from("nav:\n");
    if pages.iter().any(|p| p.slug == "index") {
        nav.push_str("  - Home: index.md\n");
    }
    for (label, list) in grouped(pages) {
        nav.push_str(&format!("  - {}:\n", yaml(label)));
        for p in list {
            nav.push_str(&format!("      - {}: {}.md\n", yaml(&p.doc.title), p.slug));
        }
    }
    vec![
        SiteFile { path: "mkdocs.yml".into(), text: format!("site_name: {}\ndocs_dir: docs\ntheme:\n  name: material\n{nav}markdown_extensions:\n  - tables\n  - pymdownx.superfences:\n      custom_fences:\n        - name: mermaid\n          class: mermaid\n          format: !!python/name:pymdownx.superfences.fence_code_format\n", yaml(name)) },
        SiteFile { path: "requirements.txt".into(), text: "mkdocs>=1.6,<2\nmkdocs-material>=9.5,<10\n".into() },
    ]
}

fn readme(name: &str, tool: SiteTool, pages: usize) -> String {
    let run: String = tool.commands().iter().map(|c| format!("    {c}\n")).collect();
    format!(
        "# {name} docs site\n\nExported by Threadline for {}: {pages} pages from the repository's docs, generated reference and wiki, with a sidebar grouped by what each page is for.\n\nNothing here is deployed anywhere. To see it and build it:\n\n{run}\n`preview.html` shows the same pages without installing anything.\n\nExport again after the docs change; files in this folder that the export doesn't write are left alone.\n",
        tool.label()
    )
}

/// The export for one tool: its config with a sidebar grouped by purpose, and every page with front matter, links between pages kept and Mermaid fences untouched.
pub fn export(name: &str, docs: &[SiteDoc], tool: SiteTool) -> Site {
    let list = pages(docs);
    let by_path: HashMap<&str, &str> = list.iter().map(|p| (p.doc.path.as_str(), p.slug.as_str())).collect();
    let mut assets: Vec<(String, String)> = Vec::new();
    let mut files = match tool {
        SiteTool::Starlight => starlight(name, &list),
        SiteTool::Docusaurus => docusaurus(name, &list),
        SiteTool::Mkdocs => mkdocs(name, &list),
    };
    for p in &list {
        let body = rewrite(p, &by_path, tool, &mut assets);
        files.push(SiteFile { path: format!("{}/{}.md", tool.content_dir(), p.slug), text: format!("{}{body}", front_matter(p, tool)) });
    }
    let asset_root = match tool {
        SiteTool::Starlight => "public",
        SiteTool::Docusaurus | SiteTool::Mkdocs => "docs",
    };
    let assets = assets.into_iter().map(|(from, to)| (from, format!("{asset_root}/{to}"))).collect();
    files.push(SiteFile { path: "README.md".into(), text: readme(name, tool, list.len()) });
    files.push(SiteFile { path: "preview.html".into(), text: preview(name, docs) });
    let mut groups: Vec<SiteGroup> = Vec::new();
    if let Some(home) = list.iter().find(|p| p.slug == "index") {
        groups.push(SiteGroup { label: "Home".into(), pages: vec![home.doc.title.clone()] });
    }
    groups.extend(grouped(&list).into_iter().map(|(label, l)| SiteGroup { label: label.to_string(), pages: l.iter().map(|p| p.doc.title.clone()).collect() }));
    Site { pages: list.len() as u32, files, groups, assets }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn inline(text: &str, link: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = 0;
    for (start, end, image, label, target) in links(text) {
        out.push_str(&spans(&text[rest..start]));
        rest = end;
        if image {
            out.push_str(&format!("<em>{}</em>", esc(&label)));
        } else if let Some(href) = link(&target) {
            out.push_str(&format!("<a href=\"{}\">{}</a>", esc(&href), spans(&label)));
        } else {
            out.push_str(&spans(&label));
        }
    }
    out.push_str(&spans(&text[rest..]));
    out
}

/// Inline code and bold, escaped.
fn spans(text: &str) -> String {
    let mut out = String::new();
    for (i, part) in text.split('`').enumerate() {
        if i % 2 == 1 {
            out.push_str(&format!("<code>{}</code>", esc(part)));
            continue;
        }
        for (j, b) in esc(part).split("**").enumerate() {
            out.push_str(&if j % 2 == 1 { format!("<strong>{b}</strong>") } else { b.to_string() });
        }
    }
    out
}

/// Markdown as plain HTML for the preview: headings, paragraphs, lists, tables, quotes and code. Diagrams show as their source.
pub fn to_html(markdown: &str, link: &dyn Fn(&str) -> Option<String>) -> String {
    let (_, body) = crate::docs::frontmatter(markdown);
    let mut out = String::new();
    let mut para: Vec<&str> = Vec::new();
    let mut list: Option<&str> = None;
    let mut table = false;
    let mut code: Option<Vec<&str>> = None;
    let close = |out: &mut String, para: &mut Vec<&str>, list: &mut Option<&str>, table: &mut bool| {
        if !para.is_empty() {
            out.push_str(&format!("<p>{}</p>\n", inline(&para.join(" "), link)));
            para.clear();
        }
        if let Some(tag) = list.take() {
            out.push_str(&format!("</{tag}>\n"));
        }
        if std::mem::take(table) {
            out.push_str("</table>\n");
        }
    };
    for line in body.lines() {
        let t = line.trim();
        if let Some(lines) = code.as_mut() {
            if t.starts_with("```") || t.starts_with("~~~") {
                out.push_str(&format!("<pre><code>{}</code></pre>\n", esc(&lines.join("\n"))));
                code = None;
            } else {
                lines.push(line);
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            close(&mut out, &mut para, &mut list, &mut table);
            if t.trim_start_matches(['`', '~']).trim() == "mermaid" {
                out.push_str("<p class=\"note\">Diagram (drawn in the built site)</p>\n");
            }
            code = Some(Vec::new());
            continue;
        }
        if t.is_empty() || t.starts_with("<!--") {
            close(&mut out, &mut para, &mut list, &mut table);
            continue;
        }
        let level = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&level) && t[level..].starts_with(' ') {
            close(&mut out, &mut para, &mut list, &mut table);
            out.push_str(&format!("<h{level}>{}</h{level}>\n", inline(t[level..].trim(), link)));
            continue;
        }
        if t.starts_with('|') {
            if !table {
                close(&mut out, &mut para, &mut list, &mut table);
                out.push_str("<table>\n");
                table = true;
            }
            let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            if cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' '))) {
                continue;
            }
            out.push_str(&format!("<tr>{}</tr>\n", cells.iter().map(|c| format!("<td>{}</td>", inline(c, link))).collect::<String>()));
            continue;
        }
        let ordered = t.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map(|(_, rest)| rest);
        let bullet = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ "));
        if let Some((tag, item)) = bullet.map(|i| ("ul", i)).or(ordered.map(|i| ("ol", i))) {
            if list != Some(tag) {
                close(&mut out, &mut para, &mut list, &mut table);
                out.push_str(&format!("<{tag}>\n"));
                list = Some(tag);
            }
            out.push_str(&format!("<li>{}</li>\n", inline(item, link)));
            continue;
        }
        if let Some(q) = t.strip_prefix("> ") {
            close(&mut out, &mut para, &mut list, &mut table);
            out.push_str(&format!("<blockquote>{}</blockquote>\n", inline(q, link)));
            continue;
        }
        if list.is_some() && line.starts_with(' ') {
            out.push_str(&format!("<li class=\"more\">{}</li>\n", inline(t, link)));
            continue;
        }
        if list.is_some() || table {
            close(&mut out, &mut para, &mut list, &mut table);
        }
        para.push(t);
    }
    if let Some(lines) = code {
        out.push_str(&format!("<pre><code>{}</code></pre>\n", esc(&lines.join("\n"))));
    }
    close(&mut out, &mut para, &mut list, &mut table);
    out
}

const PREVIEW_CSS: &str = "*{box-sizing:border-box}body{margin:0;font:14px/1.6 -apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;color:#1d1d1f;background:#fff;display:flex;min-height:100vh}nav{flex:none;width:260px;padding:20px 12px;border-right:1px solid #e6e6e8;background:#fafafa;position:sticky;top:0;height:100vh;overflow:auto}nav b{display:block;padding:0 8px 10px;font-size:15px}nav h2{margin:14px 8px 4px;padding:0;border:0;font-size:11px;font-weight:600;color:#86868b}nav a{display:block;padding:4px 8px;border-radius:6px;color:#3a3a3c;text-decoration:none;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}nav a:hover{background:#ececee}main{flex:1;min-width:0;padding:32px 48px;max-width:860px}section{display:none}section:target{display:block}body:not(:has(section:target)) section:first-of-type{display:block}h1{font-size:26px;margin:0 0 16px}h2{font-size:19px;margin:28px 0 8px;padding-bottom:6px;border-bottom:1px solid #e6e6e8}h3{font-size:16px;margin:22px 0 6px}a{color:#4f46e5}code{font:12.5px ui-monospace,SFMono-Regular,Menlo,monospace;background:#f2f2f4;padding:1px 5px;border-radius:4px}pre{background:#f6f6f8;padding:12px 14px;border-radius:8px;overflow:auto}pre code{background:none;padding:0}table{border-collapse:collapse;margin:10px 0}td{border:1px solid #e6e6e8;padding:6px 10px;vertical-align:top}tr:first-child td{font-weight:600;background:#fafafa}blockquote{margin:10px 0;padding:2px 14px;border-left:3px solid #d2d2d7;color:#515154}.note{color:#86868b;font-size:12px;margin:10px 0 2px}li.more{list-style:none}@media(prefers-color-scheme:dark){body{background:#151517;color:#ececee}nav{background:#1b1b1e;border-color:#2c2c30}nav a{color:#c7c7cc}nav a:hover{background:#26262a}h2,td{border-color:#2c2c30}code,pre,tr:first-child td{background:#202024}a{color:#a5b4fc}blockquote{border-color:#3a3a3e;color:#a1a1a6}}";

/// The whole site as one self-contained page: a sidebar and every page, switched without scripts.
pub fn preview(name: &str, docs: &[SiteDoc]) -> String {
    let list = pages(docs);
    let id = |slug: &str| format!("p-{}", slug.replace(['/', '.'], "-"));
    let by_path: HashMap<&str, String> = list.iter().map(|p| (p.doc.path.as_str(), id(&p.slug))).collect();
    let mut nav = format!("<b>{}</b>\n", esc(name));
    if let Some(home) = list.iter().find(|p| p.slug == "index") {
        nav.push_str(&format!("<a href=\"#{}\">{}</a>\n", id(&home.slug), esc(&home.doc.title)));
    }
    for (label, group) in grouped(&list) {
        nav.push_str(&format!("<h2>{}</h2>\n", esc(label)));
        for p in group {
            nav.push_str(&format!("<a href=\"#{}\">{}</a>\n", id(&p.slug), esc(&p.doc.title)));
        }
    }
    let mut main = String::new();
    for p in &list {
        let link = |target: &str| -> Option<String> {
            let path = target.split('#').next().unwrap_or("");
            if path.contains("://") {
                return Some(target.to_string());
            }
            resolve(&p.doc.path, path).and_then(|full| by_path.get(full.as_str()).map(|i| format!("#{i}")))
        };
        let body = to_html(&p.doc.text, &link);
        let titled = if body.trim_start().starts_with("<h1>") { body } else { format!("<h1>{}</h1>\n{body}", esc(&p.doc.title)) };
        main.push_str(&format!("<section id=\"{}\">\n{titled}</section>\n", id(&p.slug)));
    }
    format!("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{} docs</title>\n<style>{PREVIEW_CSS}</style>\n</head>\n<body>\n<nav>\n{nav}</nav>\n<main>\n{main}</main>\n</body>\n</html>\n", esc(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(path: &str, title: &str, purpose: Option<Purpose>, text: &str) -> SiteDoc {
        SiteDoc { path: path.into(), title: title.into(), summary: String::new(), kind: Some(DocKind::Guide), purpose, generated: crate::reference::is_generated_path(path), text: text.into() }
    }

    fn docs() -> Vec<SiteDoc> {
        vec![
            doc("README.md", "Acme", None, "# Acme\n\nSee the [setup guide](docs/guides/Set-Up.md#install) and ![logo](docs/img/logo.png).\n"),
            doc("docs/guides/Set-Up.md", "Set up", Some(Purpose::HowTo), "---\ntitle: old\n---\n# Set up\n\nBack to [home](../../README.md). Code: [`app/main.py:3`](../../app/main.py#L3).\n\n```mermaid\nflowchart LR\n  a[\"[x](y.md)\"] --> b\n```\n"),
            doc("docs/api.md", "API's \"v2\"", Some(Purpose::Reference), "# API\n\n| A | B |\n|---|---|\n| 1 | `2` |\n"),
            doc("threadline/wiki/index.md", "Acme architecture", Some(Purpose::Explanation), "# Acme architecture\n\n[Orders](orders.md)\n"),
            doc("threadline/wiki/orders.md", "Orders", Some(Purpose::Explanation), "# Orders\n\nText.\n"),
            doc("threadline/reference/api.md", "API reference", Some(Purpose::Reference), "# API reference\n\nx\n"),
            SiteDoc { kind: Some(DocKind::Agent), ..doc("AGENTS.md", "Agent notes", None, "# Agent notes\n") },
        ]
    }

    fn file<'a>(site: &'a Site, path: &str) -> &'a str {
        site.files.iter().find(|f| f.path == path).map(|f| f.text.as_str()).unwrap_or_else(|| panic!("no {path} in {:?}", site.files.iter().map(|f| &f.path).collect::<Vec<_>>()))
    }

    #[test]
    fn the_sidebar_groups_pages_by_purpose_and_leaves_agent_files_out() {
        let site = export("acme", &docs(), SiteTool::Mkdocs);
        assert_eq!(site.pages, 6);
        assert_eq!(
            site.groups.iter().map(|g| (g.label.as_str(), g.pages.iter().map(String::as_str).collect::<Vec<_>>())).collect::<Vec<_>>(),
            [("Home", vec!["Acme"]), ("Wiki", vec!["Acme architecture", "Orders"]), ("How-to guides", vec!["Set up"]), ("Reference", vec!["API reference", "API's \"v2\""])]
        );
        let yml = file(&site, "mkdocs.yml");
        assert!(yml.contains("site_name: \"acme\"\n") && yml.contains("  - Home: index.md\n  - \"Wiki\":\n      - \"Acme architecture\": wiki/index.md\n"), "{yml}");
        assert!(yml.contains("      - \"API's \\\"v2\\\"\": api.md\n") && yml.contains("- name: mermaid") && yml.contains("      - \"Set up\": guides/set-up.md\n"), "{yml}");
        assert!(!site.files.iter().any(|f| f.path.to_lowercase().contains("agents")));
    }

    #[test]
    fn links_between_docs_follow_the_pages_and_code_links_keep_their_text() {
        let site = export("acme", &docs(), SiteTool::Mkdocs);
        let home = file(&site, "docs/index.md");
        assert!(home.starts_with("---\ntitle: \"Acme\"\n---\n\n# Acme\n"), "{home}");
        assert!(home.contains("[setup guide](guides/set-up.md#install)") && home.contains("![logo](assets/docs-img-logo.png)"), "{home}");
        assert_eq!(site.assets, [("docs/img/logo.png".to_string(), "docs/assets/docs-img-logo.png".to_string())]);
        let guide = file(&site, "docs/guides/set-up.md");
        assert!(guide.contains("Back to [home](../index.md). Code: `app/main.py:3`.") && !guide.contains("title: old"), "{guide}");
        assert!(guide.contains("```mermaid\nflowchart LR\n  a[\"[x](y.md)\"] --> b\n```"), "a diagram is left as it is: {guide}");
    }

    #[test]
    fn each_tool_gets_its_own_config_and_layout() {
        let star = export("acme", &docs(), SiteTool::Starlight);
        let config = file(&star, "astro.config.mjs");
        assert!(config.contains("mermaid(),\n    starlight({") && config.contains("label: 'How-to guides',\n          items: [\n            { label: 'Set up', slug: 'guides/set-up' },") && config.contains("{ label: 'API\\'s \"v2\"', slug: 'api' }"), "{config}");
        let guide = file(&star, "src/content/docs/guides/set-up.md");
        assert!(!guide.contains("# Set up") && guide.contains("[home](/)") && file(&star, "src/content/docs/index.md").contains("[setup guide](/guides/set-up/#install)") && file(&star, "src/content/docs/index.md").contains("![logo](/assets/docs-img-logo.png)"), "{guide}");
        assert!(file(&star, "package.json").contains("\"@astrojs/starlight\"") && star.assets[0].1 == "public/assets/docs-img-logo.png");

        let docu = export("acme", &docs(), SiteTool::Docusaurus);
        let sidebars = file(&docu, "sidebars.js");
        assert!(sidebars.contains("    'index',\n") && sidebars.contains("label: 'Reference',\n      collapsed: false,\n      items: [\n        'reference/api',\n        'api',"), "{sidebars}");
        assert!(file(&docu, "docusaurus.config.js").contains("format: 'detect',\n    mermaid: true") && file(&docu, "docs/index.md").contains("slug: /\n"));
        assert_eq!(SiteTool::Mkdocs.commands(), ["pip install -r requirements.txt", "mkdocs serve", "mkdocs build"]);
    }

    #[test]
    fn the_preview_is_one_page_with_every_doc() {
        let html = preview("acme", &docs());
        assert!(html.contains("<h2>Wiki</h2>\n<a href=\"#p-wiki-index\">Acme architecture</a>"), "{html}");
        assert!(html.contains("<section id=\"p-index\">\n<h1>Acme</h1>\n<p>See the <a href=\"#p-guides-set-up\">setup guide</a> and <em>logo</em>.</p>"), "{html}");
        assert!(html.contains("<table>\n<tr><td>A</td><td>B</td></tr>\n<tr><td>1</td><td><code>2</code></td></tr>\n</table>") && html.contains("Diagram (drawn in the built site)") && !html.contains("<script"), "{html}");
    }
}
