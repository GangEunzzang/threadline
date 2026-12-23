use crate::t;
use crate::wiki::num;
use serde::{Deserialize, Serialize};

/// A field of a request, a schema, a settings class or a command: what it's called, its type and whether it must be given.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Where a parameter goes: `path`, `query`, `header`, `body`, or an option's flag.
    #[serde(default)]
    pub place: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiOp {
    pub method: String,
    pub path: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub params: Vec<Field>,
    /// The request body's schema, by name.
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub response: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub auth: Vec<String>,
    pub file: String,
    #[serde(default)]
    pub line: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schema {
    pub name: String,
    pub fields: Vec<Field>,
    pub file: String,
    #[serde(default)]
    pub line: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub nullable: bool,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub unique: bool,
    #[serde(default)]
    pub default: Option<String>,
    /// `table.column` a foreign key points at.
    #[serde(default)]
    pub references: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbTable {
    pub name: String,
    /// The class or model that maps it.
    #[serde(default)]
    pub entity: String,
    pub columns: Vec<Column>,
    pub file: String,
    #[serde(default)]
    pub line: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvVar {
    pub name: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub note: Option<String>,
    /// Files that declare it: `.env.example`, a settings class, a config loader.
    #[serde(default)]
    pub defined_in: Vec<String>,
    /// Files that read it.
    #[serde(default)]
    pub used_in: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliCommand {
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub options: Vec<Field>,
    pub file: String,
    #[serde(default)]
    pub line: u32,
}

/// What reading the code found for reference pages. Each list says where it came from, such as `openapi.yaml` or `FastAPI routes`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceScan {
    pub api: Vec<ApiOp>,
    pub schemas: Vec<Schema>,
    pub api_source: String,
    pub tables: Vec<DbTable>,
    pub db_source: String,
    pub env: Vec<EnvVar>,
    pub cli: Vec<CliCommand>,
    pub cli_source: String,
}

/// The folder generated reference pages live in, inside the repository's record.
pub const DIR: &str = "threadline/reference";
pub const START: &str = "<!-- threadline:generated:start · edits between these markers are replaced -->";
pub const END: &str = "<!-- threadline:generated:end -->";

pub fn is_generated_path(path: &str) -> bool {
    path.strip_prefix(DIR).is_some_and(|r| r.starts_with('/') && crate::docs::is_markdown(r)) || crate::wiki::is_wiki_path(path)
}

/// A page the code can generate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RefPage {
    Api,
    Database,
    Environment,
    Cli,
}

impl RefPage {
    pub const ALL: [RefPage; 4] = [RefPage::Api, RefPage::Database, RefPage::Environment, RefPage::Cli];

    pub fn path(self) -> String {
        format!("{DIR}/{}.md", match self {
            RefPage::Api => "api",
            RefPage::Database => "database",
            RefPage::Environment => "environment",
            RefPage::Cli => "cli",
        })
    }

    pub fn title(self) -> String {
        match self {
            RefPage::Api => t!("API reference", "API 레퍼런스"),
            RefPage::Database => t!("Database reference", "데이터베이스 레퍼런스"),
            RefPage::Environment => t!("Environment variables", "환경 변수"),
            RefPage::Cli => t!("Command line", "명령줄"),
        }
    }

    /// The folder a page's parts live in, when it is long enough to be split: `threadline/reference/api`.
    pub fn parts_dir(self) -> String {
        self.path().trim_end_matches(".md").to_string()
    }
}

/// Whether `path` is one part of a split reference page, such as `threadline/reference/api/orders.md`.
pub fn is_part_path(path: &str) -> bool {
    path.strip_prefix(DIR).and_then(|r| r.strip_prefix('/')).is_some_and(|r| r.contains('/') && crate::docs::is_markdown(r))
}

/// One part of a long page: a group of endpoints with a page of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub path: String,
    pub title: String,
    pub body: String,
}

/// A reference page and how it was last written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GeneratedPage {
    pub page: RefPage,
    pub path: String,
    /// Where it was read from, such as `openapi.yaml` or `FastAPI routes`.
    pub source: String,
    /// Endpoints, tables, variables or commands on it.
    pub items: u32,
    /// The file is there without markers: someone wrote it by hand, so it is left alone.
    pub by_hand: bool,
}

/// How many entries a page lists.
pub fn items(scan: &ReferenceScan, page: RefPage) -> u32 {
    (match page {
        RefPage::Api => scan.api.len(),
        RefPage::Database => scan.tables.len(),
        RefPage::Environment => scan.env.len(),
        RefPage::Cli => scan.cli.len(),
    }) as u32
}

/// A generated page as it lands in the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rendered {
    pub page: RefPage,
    pub source: String,
    pub body: String,
    /// Pages the body links to instead of holding everything itself. Empty for a page short enough to read whole.
    pub parts: Vec<Part>,
}

/// An API with more endpoints than this gets an index page and a page per group: one page of everything is too long to open or read.
pub const SPLIT_FROM: usize = 150;
const MAX_PARTS: usize = 60;

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ").trim().to_string()
}

fn code(s: &str) -> String {
    if s.is_empty() { String::new() } else { format!("`{}`", s.replace('`', "'")) }
}

/// Code in a table cell, where a `|` would end the cell.
fn cell_code(s: &str) -> String {
    code(s).replace('|', "\\|")
}

fn anchor_of(text: &str) -> String {
    crate::doc_health::slug(text)
}

fn json_example(fields: &[Field]) -> String {
    let body: Vec<String> = fields
        .iter()
        .filter(|f| f.place.as_deref().is_none_or(|p| p == "body"))
        .take(12)
        .map(|f| {
            let k = f.kind.to_ascii_lowercase();
            let v = match f.default.as_deref() {
                Some(d) if d != "None" && d != "null" && !d.is_empty() => {
                    if d.parse::<f64>().is_ok() || d == "true" || d == "false" { d.to_string() } else { format!("\"{}\"", d.trim_matches(['"', '\''])) }
                }
                _ if k.contains("int") || k.contains("float") || k.contains("decimal") || k.contains("number") => "0".to_string(),
                _ if k.contains("bool") => "false".to_string(),
                _ if k.contains("list") || k.contains("[]") || k.starts_with("array") => "[]".to_string(),
                _ if k.contains("dict") || k.contains("object") => "{}".to_string(),
                _ => format!("\"{}\"", f.name),
            };
            format!("  \"{}\": {}", f.name, v)
        })
        .collect();
    format!("{{\n{}\n}}", body.join(",\n"))
}

fn fields_table(fields: &[Field], with_place: bool) -> String {
    let mut out = String::new();
    if with_place {
        out.push_str(&t!("| Name | In | Type | Required | Default | Notes |\n|---|---|---|---|---|---|\n", "| 이름 | 위치 | 타입 | 필수 | 기본값 | 설명 |\n|---|---|---|---|---|---|\n"));
    } else {
        out.push_str(&t!("| Name | Type | Required | Default | Notes |\n|---|---|---|---|---|\n", "| 이름 | 타입 | 필수 | 기본값 | 설명 |\n|---|---|---|---|---|\n"));
    }
    let yes = t!("yes", "예");
    for f in fields {
        let req = if f.required { yes.as_str() } else { "" };
        let default = f.default.as_deref().map(cell_code).unwrap_or_default();
        let note = f.note.as_deref().map(cell).unwrap_or_default();
        if with_place {
            out.push_str(&format!("| {} | {} | {} | {req} | {default} | {note} |\n", cell_code(&f.name), f.place.as_deref().unwrap_or(""), cell_code(&f.kind)));
        } else {
            out.push_str(&format!("| {} | {} | {req} | {default} | {note} |\n", cell_code(&f.name), cell_code(&f.kind)));
        }
    }
    out
}

fn op_text(op: &ApiOp, scan: &ReferenceScan) -> String {
    let mut out = format!("\n### {} {}\n\n", op.method, op.path);
    if let Some(s) = op.summary.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("{}\n\n", s.trim()));
    }
    out.push_str(&t!("Handler: `{}:{}`", "핸들러: `{}:{}`", op.file, op.line));
    if !op.auth.is_empty() {
        out.push_str(&t!(" · Auth: {}", " · 인증: {}", op.auth.iter().map(|a| code(a)).collect::<Vec<_>>().join(", ")));
    }
    out.push_str("\n\n");
    if !op.params.is_empty() {
        out.push_str(&t!("**Parameters**\n\n", "**파라미터**\n\n"));
        out.push_str(&fields_table(&op.params, true));
        out.push('\n');
    }
    let body = op.body.as_ref().and_then(|b| scan.schemas.iter().find(|s| &s.name == b));
    if let Some(b) = &op.body {
        out.push_str(&t!("**Request body**: `{b}`\n\n", "**요청 본문**: `{b}`\n\n"));
    }
    if let Some(r) = &op.response {
        out.push_str(&t!("**Response**: `{r}`\n\n", "**응답**: `{r}`\n\n"));
    }
    if op.method == "WS" {
        return out;
    }
    let path = op.path.split('/').map(|s| if s.starts_with('{') || s.starts_with(':') || s.starts_with('<') { "1" } else { s }).collect::<Vec<_>>().join("/");
    let sent = |place: &'static str| op.params.iter().filter(move |p| p.place.as_deref() == Some(place) && p.required);
    let query: Vec<String> = sent("query").map(|p| format!("{}=…", p.name)).collect();
    let url = if query.is_empty() { format!("$BASE_URL{path}") } else { format!("$BASE_URL{path}?{}", query.join("&")) };
    let mut curl = format!("curl -X {} \"{url}\"", if op.method == "ANY" { "GET" } else { &op.method });
    for p in sent("header") {
        curl.push_str(&format!(" \\\n  -H '{}: …'", p.name));
    }
    for p in sent("cookie") {
        curl.push_str(&format!(" \\\n  -b '{}=…'", p.name));
    }
    for p in sent("form") {
        curl.push_str(&format!(" \\\n  -F '{}=…'", p.name));
    }
    if let Some(b) = body {
        curl.push_str(&format!(" \\\n  -H 'Content-Type: application/json' \\\n  -d '{}'", json_example(&b.fields).replace('\n', "\n  ")));
    }
    out.push_str(&format!("```sh\n{curl}\n```\n"));
    out
}

fn schemas_text(scan: &ReferenceScan, ops: &[&ApiOp]) -> String {
    let used: Vec<&Schema> = scan.schemas.iter().filter(|s| ops.iter().any(|o| o.body.as_deref() == Some(&s.name) || o.response.as_deref().is_some_and(|r| r.contains(&s.name)))).collect();
    let mut out = String::new();
    if !used.is_empty() {
        out.push_str(&t!("\n## Schemas\n", "\n## 스키마\n"));
        for s in used {
            out.push_str(&format!("\n### {}\n\n", s.name));
            out.push_str(&t!("Defined in `{}:{}`.\n\n", "`{}:{}`에 정의.\n\n", s.file, s.line));
            out.push_str(&fields_table(&s.fields, false));
        }
    }
    out
}

fn ops_table(ops: &[&ApiOp], ids: &[String]) -> String {
    let mut out = t!("| Method | Path | Summary |\n|---|---|---|\n", "| 메서드 | 경로 | 요약 |\n|---|---|---|\n");
    for (op, id) in ops.iter().zip(ids) {
        out.push_str(&format!("| {} | [{}](#{id}) | {} |\n", op.method, cell(&op.path), op.summary.as_deref().map(cell).unwrap_or_default()));
    }
    out
}

/// A file name for a group's page that stays put when the group's name is spelled a little differently.
fn part_slug(tag: &str, taken: &mut std::collections::HashSet<String>) -> String {
    let mut base: String = tag.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    while base.contains("--") {
        base = base.replace("--", "-");
    }
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { "group".to_string() } else { base };
    let mut slug = base.clone();
    let mut n = 1;
    while !taken.insert(slug.clone()) {
        n += 1;
        slug = format!("{base}-{n}");
    }
    slug
}

fn render_api(scan: &ReferenceScan) -> Option<(String, Vec<Part>)> {
    if scan.api.is_empty() {
        return None;
    }
    let mut out = t!("{} endpoints, read from {}.\n\n", "엔드포인트 {}개. {}에서 읽었어요.\n\n", num(scan.api.len()), scan.api_source);
    let mut groups: Vec<(String, Vec<&ApiOp>)> = Vec::new();
    for op in &scan.api {
        let tag = op.tags.first().cloned().unwrap_or_else(|| op.path.trim_start_matches('/').split('/').next().filter(|s| !s.is_empty() && !s.starts_with('{') && !s.starts_with(':')).unwrap_or("root").to_string());
        match groups.iter_mut().find(|(t, _)| *t == tag) {
            Some((_, list)) => list.push(op),
            None => groups.push((tag, vec![op])),
        }
    }
    // Tags that name every router make hundreds of tiny pages; the folder a handler lives in is the coarser unit people know.
    if scan.api.len() > SPLIT_FROM && groups.len() > MAX_PARTS {
        let mut by_folder: Vec<(String, Vec<&ApiOp>)> = Vec::new();
        for op in &scan.api {
            let dirs: Vec<&str> = op.file.rsplit_once('/').map(|(d, _)| d).unwrap_or("").split('/').filter(|s| !s.is_empty()).collect();
            let name = dirs.get(1).or(dirs.first()).copied().unwrap_or("root").to_string();
            match by_folder.iter_mut().find(|(t, _)| *t == name) {
                Some((_, list)) => list.push(op),
                None => by_folder.push((name, vec![op])),
            }
        }
        if by_folder.len() > 1 && by_folder.len() < groups.len() {
            groups = by_folder;
        }
    }
    if scan.api.len() > SPLIT_FROM && groups.len() > 1 {
        let mut taken = std::collections::HashSet::new();
        let mut parts = Vec::new();
        out.push_str(&t!("| Group | Endpoints | Paths |\n|---|---|---|\n", "| 묶음 | 엔드포인트 | 경로 |\n|---|---|---|\n"));
        for (tag, ops) in &groups {
            let slug = part_slug(tag, &mut taken);
            let mut ids = crate::doc_anchor::GitHubIds::default();
            let anchors: Vec<String> = ops.iter().map(|op| ids.next(&format!("{} {}", op.method, op.path))).collect();
            let mut body = t!("{} endpoints in {}. [All groups](../api.md)\n\n", "{1} 묶음의 엔드포인트 {0}개. [모든 묶음](../api.md)\n\n", num(ops.len()), cell(tag));
            body.push_str(&ops_table(ops, &anchors));
            for op in ops {
                body.push_str(&op_text(op, scan));
            }
            body.push_str(&schemas_text(scan, ops));
            let mut roots: Vec<String> = Vec::new();
            for op in ops {
                let root = format!("/{}", op.path.trim_start_matches('/').split('/').filter(|s| !s.starts_with('{') && !s.starts_with(':')).take(2).collect::<Vec<_>>().join("/"));
                if !roots.contains(&root) {
                    roots.push(root);
                }
            }
            let shown = roots.iter().take(3).map(|r| code(r)).collect::<Vec<_>>().join(", ");
            out.push_str(&format!("| [{}](api/{slug}.md) | {} | {shown}{} |\n", cell(tag), num(ops.len()), if roots.len() > 3 { format!(" +{}", roots.len() - 3) } else { String::new() }));
            parts.push(Part { path: format!("{}/{slug}.md", RefPage::Api.parts_dir()), title: format!("API · {tag}"), body });
        }
        return Some((out, parts));
    }
    let mut ids = crate::doc_anchor::GitHubIds::default();
    let anchors: Vec<Vec<String>> = groups
        .iter()
        .map(|(tag, ops)| {
            ids.next(tag);
            ops.iter().map(|op| ids.next(&format!("{} {}", op.method, op.path))).collect()
        })
        .collect();
    let all: Vec<&ApiOp> = groups.iter().flat_map(|(_, ops)| ops.iter().copied()).collect();
    out.push_str(&ops_table(&all, &anchors.concat()));
    for (tag, ops) in &groups {
        out.push_str(&format!("\n## {tag}\n"));
        for op in ops {
            out.push_str(&op_text(op, scan));
        }
    }
    out.push_str(&schemas_text(scan, &all));
    Some((out, Vec::new()))
}

fn mermaid_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

/// A table's name as people say it: SQL Server marks a temporary table with a leading `#`, which is not part of what it is called.
fn table_name(name: &str) -> &str {
    let shown = name.trim_start_matches('#');
    if shown.is_empty() { name } else { shown }
}

fn is_temporary(name: &str) -> bool {
    name.starts_with('#') && table_name(name) != name
}

/// The folder a model lives in: the unit a long database reference is split by, like the API's groups.
fn table_group(t: &DbTable) -> String {
    let dirs: Vec<&str> = t.file.rsplit_once('/').map(|(d, _)| d).unwrap_or("").split('/').filter(|s| !s.is_empty()).collect();
    dirs.get(1).or(dirs.first()).copied().unwrap_or("root").to_string()
}

/// Where a table's section is, for a link written on the page `from` (None: everything is on one page).
struct TablePlaces<'a> {
    /// Display name → the part it is on (its slug), for tables that have a section.
    at: std::collections::HashMap<&'a str, Option<&'a str>>,
}

impl TablePlaces<'_> {
    /// A link to a table's section, or its name as code when it has none.
    fn link(&self, reference: &str, from: Option<&str>, index: bool) -> String {
        let table = table_name(reference.split('.').next().unwrap_or(reference));
        let anchor = anchor_of(table);
        match self.at.get(table) {
            Some(None) => format!("[{reference}](#{anchor})"),
            Some(Some(part)) if Some(*part) == from => format!("[{reference}](#{anchor})"),
            Some(Some(part)) if index => format!("[{reference}]({}/{part}.md#{anchor})", "database"),
            Some(Some(part)) => format!("[{reference}]({part}.md#{anchor})"),
            None => cell_code(reference),
        }
    }
}

fn er_diagram(tables: &[&DbTable]) -> String {
    let shown: Vec<&&DbTable> = tables.iter().filter(|t| !t.columns.is_empty()).take(24).collect();
    if shown.is_empty() {
        return String::new();
    }
    let mut out = String::from("```mermaid\nerDiagram\n");
    for t in &shown {
        out.push_str(&format!("  {} {{\n", mermaid_name(table_name(&t.name))));
        for c in t.columns.iter().take(12) {
            let key = if c.primary { " PK" } else if c.references.is_some() { " FK" } else { "" };
            let kind = mermaid_name(c.kind.split(['(', '[', '<']).next().unwrap_or("")).to_ascii_lowercase();
            let kind = if kind.trim_matches('_').is_empty() { "x".to_string() } else { kind };
            out.push_str(&format!("    {kind} {}{key}\n", mermaid_name(&c.name)));
        }
        out.push_str("  }\n");
    }
    for t in &shown {
        for c in &t.columns {
            if let Some(r) = &c.references {
                let to = table_name(r.split('.').next().unwrap_or(r));
                if shown.iter().any(|x| table_name(&x.name) == to) {
                    out.push_str(&format!("  {} }}o--|| {} : \"{}\"\n", mermaid_name(table_name(&t.name)), mermaid_name(to), c.name));
                }
            }
        }
    }
    out.push_str("```\n");
    out
}

/// What is known about a column beyond its type, as short tags; nothing for a plain column.
fn column_facts(c: &Column, places: &TablePlaces, from: Option<&str>) -> String {
    let mut facts: Vec<String> = Vec::new();
    if c.primary {
        facts.push("`PK`".into());
    }
    if c.unique {
        facts.push(t!("`unique`", "`유일`"));
    }
    if let Some(r) = &c.references {
        facts.push(format!("`FK` → {}", places.link(r, from, false)));
    }
    if c.nullable {
        facts.push(t!("`nullable`", "`널 허용`"));
    }
    if let Some(d) = c.default.as_deref().filter(|d| !d.trim().is_empty()) {
        facts.push(t!("default {}", "기본값 {}", cell_code(d)));
    }
    facts.join(" · ")
}

/// The sections of these tables, then the ones whose columns could not be read as one folded list.
fn tables_text(tables: &[&DbTable], places: &TablePlaces, from: Option<&str>) -> String {
    let mut out = String::new();
    let where_of = |t: &DbTable| {
        let mut line = if !t.entity.is_empty() && t.entity != t.name { t!("`{}` model · `{}:{}`", "`{}` 모델 · `{}:{}`", t.entity, t.file, t.line) } else { format!("`{}:{}`", t.file, t.line) };
        if is_temporary(&t.name) {
            line.push_str(&t!(" · `temporary`", " · `임시 테이블`"));
        }
        line
    };
    for t in tables.iter().filter(|t| !t.columns.is_empty()) {
        out.push_str(&format!("\n## {}\n\n{}\n\n", table_name(&t.name), where_of(t)));
        out.push_str(&t!("| Column | Type | Attributes |\n|---|---|---|\n", "| 컬럼 | 타입 | 속성 |\n|---|---|---|\n"));
        for c in &t.columns {
            out.push_str(&format!("| {} | {} | {} |\n", cell_code(&c.name), cell_code(&c.kind), column_facts(c, places, from)));
        }
    }
    let bare: Vec<&&DbTable> = tables.iter().filter(|t| t.columns.is_empty()).collect();
    if !bare.is_empty() {
        out.push_str(&t!(
            "\n<details>\n<summary>{} without readable columns</summary>\n\nTheir columns aren't declared where this could read them.\n\n",
            "\n<details>\n<summary>컬럼을 읽지 못한 {}</summary>\n\n컬럼이 읽을 수 있는 곳에 선언되어 있지 않아요.\n\n",
            if crate::i18n::korean() { format!("테이블 {}개", num(bare.len())) } else if bare.len() == 1 { "1 table".to_string() } else { format!("{} tables", num(bare.len())) }
        ));
        for t in bare {
            out.push_str(&format!("- {} · {}\n", code(table_name(&t.name)), where_of(t)));
        }
        out.push_str("\n</details>\n");
    }
    out
}

fn render_db(scan: &ReferenceScan) -> Option<(String, Vec<Part>)> {
    if scan.tables.is_empty() {
        return None;
    }
    let mut out = t!("{} tables, read from {}.\n\n", "테이블 {}개. {}에서 읽었어요.\n\n", num(scan.tables.len()), scan.db_source);
    let mut groups: Vec<(String, Vec<&DbTable>)> = Vec::new();
    for t in &scan.tables {
        let name = table_group(t);
        match groups.iter_mut().find(|(g, _)| *g == name) {
            Some((_, list)) => list.push(t),
            None => groups.push((name, vec![t])),
        }
    }
    for (_, list) in &mut groups {
        list.sort_by_key(|t| table_name(&t.name).to_lowercase());
    }
    if scan.tables.len() > SPLIT_FROM && groups.len() > 1 {
        groups.sort_by_key(|(g, _)| g.to_lowercase());
        let mut taken = std::collections::HashSet::new();
        let slugs: Vec<String> = groups.iter().map(|(g, _)| part_slug(g, &mut taken)).collect();
        let places = TablePlaces { at: groups.iter().zip(&slugs).flat_map(|((_, list), slug)| list.iter().filter(|t| !t.columns.is_empty()).map(move |t| (table_name(&t.name), Some(slug.as_str())))).collect() };
        let mut parts = Vec::new();
        out.push_str(&t!("| Group | Tables |\n|---|---|\n", "| 묶음 | 테이블 |\n|---|---|\n"));
        for ((group, list), slug) in groups.iter().zip(&slugs) {
            let mut body = t!("{} tables in {}. [All groups](../database.md)\n\n", "{1} 묶음의 테이블 {0}개. [모든 묶음](../database.md)\n\n", num(list.len()), cell(group));
            body.push_str(&er_diagram(list));
            body.push_str(&tables_text(list, &places, Some(slug)));
            out.push_str(&format!("| [{}](database/{slug}.md) | {} |\n", cell(group), num(list.len())));
            parts.push(Part { path: format!("{}/{slug}.md", RefPage::Database.parts_dir()), title: t!("Database · {group}", "데이터베이스 · {group}"), body });
        }
        let mut all: Vec<(&str, &str, bool)> = groups.iter().zip(&slugs).flat_map(|((_, list), slug)| list.iter().map(move |t| (table_name(&t.name), slug.as_str(), !t.columns.is_empty()))).collect();
        all.sort_by_key(|(name, _, _)| name.to_lowercase());
        out.push_str(&t!("\n<details>\n<summary>All {} tables by name</summary>\n\n", "\n<details>\n<summary>이름순으로 본 테이블 {}개</summary>\n\n", num(all.len())));
        for (name, slug, has) in all {
            out.push_str(&if has { format!("- [{name}](database/{slug}.md#{})\n", anchor_of(name)) } else { format!("- [{name}](database/{slug}.md)\n") });
        }
        out.push_str("\n</details>\n");
        return Some((out, parts));
    }
    let places = TablePlaces { at: scan.tables.iter().filter(|t| !t.columns.is_empty()).map(|t| (table_name(&t.name), None)).collect() };
    let mut all: Vec<&DbTable> = scan.tables.iter().collect();
    all.sort_by_key(|t| table_name(&t.name).to_lowercase());
    out.push_str(&er_diagram(&all));
    out.push_str(&tables_text(&all, &places, None));
    Some((out, Vec::new()))
}

fn render_env(scan: &ReferenceScan) -> Option<String> {
    if scan.env.is_empty() {
        return None;
    }
    let mut out = t!(
        "{} variables the code reads.\n\n| Name | Type | Default | Required | Defined in | Used in | Notes |\n|---|---|---|---|---|---|---|\n",
        "코드가 읽는 변수 {}개.\n\n| 이름 | 타입 | 기본값 | 필수 | 정의된 곳 | 쓰는 곳 | 설명 |\n|---|---|---|---|---|---|---|\n",
        num(scan.env.len())
    );
    let yes = t!("yes", "예");
    for v in &scan.env {
        let list = |l: &[String]| {
            let mut s = l.iter().take(3).map(|f| code(f)).collect::<Vec<_>>().join(", ");
            if l.len() > 3 {
                s.push_str(&format!(" +{}", l.len() - 3));
            }
            s
        };
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            code(&v.name),
            v.kind.as_deref().map(code).unwrap_or_default(),
            v.default.as_deref().map(code).unwrap_or_default(),
            if v.required { yes.as_str() } else { "" },
            list(&v.defined_in),
            list(&v.used_in),
            v.note.as_deref().map(cell).unwrap_or_default()
        ));
    }
    out.push_str("\n```sh\n");
    for v in scan.env.iter().take(40) {
        out.push_str(&format!("{}={}\n", v.name, v.default.as_deref().unwrap_or("").trim_matches(['"', '\''])));
    }
    out.push_str("```\n");
    Some(out)
}

fn render_cli(scan: &ReferenceScan) -> Option<String> {
    if scan.cli.is_empty() {
        return None;
    }
    let mut out = t!("{} commands, read from {}.\n\n| Command | Summary |\n|---|---|\n", "명령 {}개. {}에서 읽었어요.\n\n| 명령 | 요약 |\n|---|---|\n", num(scan.cli.len()), scan.cli_source);
    for c in &scan.cli {
        out.push_str(&format!("| [{}](#{}) | {} |\n", cell(&c.name), anchor_of(&c.name), c.summary.as_deref().map(cell).unwrap_or_default()));
    }
    for c in &scan.cli {
        out.push_str(&format!("\n## {}\n\n", c.name));
        if let Some(s) = c.summary.as_deref().filter(|s| !s.trim().is_empty()) {
            out.push_str(&format!("{}\n\n", s.trim()));
        }
        out.push_str(&t!("Defined in `{}:{}`.\n\n", "`{}:{}`에 정의.\n\n", c.file, c.line));
        if !c.options.is_empty() {
            out.push_str(&fields_table(&c.options, true));
            out.push('\n');
        }
        let args: Vec<String> = c.options.iter().filter(|o| o.required).map(|o| if o.place.as_deref().is_some_and(|p| p.starts_with('-')) { format!("{} <{}>", o.place.as_deref().unwrap_or(""), o.name) } else { format!("<{}>", o.name) }).collect();
        out.push_str(&format!("```sh\n{}{}\n```\n", c.name, if args.is_empty() { String::new() } else { format!(" {}", args.join(" ")) }));
    }
    Some(out)
}

/// Each page the scan has something for, as the text that goes between the markers.
pub fn render(scan: &ReferenceScan) -> Vec<Rendered> {
    let mut out = Vec::new();
    for page in RefPage::ALL {
        let (body, source) = match page {
            RefPage::Api => (render_api(scan), scan.api_source.clone()),
            RefPage::Database => (render_db(scan), scan.db_source.clone()),
            RefPage::Environment => (render_env(scan).map(|b| (b, Vec::new())), t!("settings and config", "설정과 구성")),
            RefPage::Cli => (render_cli(scan).map(|b| (b, Vec::new())), scan.cli_source.clone()),
        };
        if let Some((body, parts)) = body {
            out.push(Rendered { page, source, body, parts });
        }
    }
    out
}

/// The page with `r` between its markers, keeping what people wrote around them. None when the file was written by hand (it has no markers), or nothing changed.
pub fn merge(existing: Option<&str>, r: &Rendered) -> Option<String> {
    merge_text(existing, &r.page.title(), &r.source, &r.body)
}

/// One part of a split page, written the same way as a whole page.
pub fn merge_part(existing: Option<&str>, part: &Part, source: &str) -> Option<String> {
    merge_text(existing, &part.title, source, &part.body)
}

/// The text above the markers with its heading renamed, when that heading is still the title the page was generated with (its language or its name changed since).
pub(crate) fn retitled(old: &str, before: &str, title: &str) -> String {
    let (front, _) = crate::docs::frontmatter(old);
    match crate::docs::field(&front, "title").map(|was| format!("# {was}\n")) {
        Some(heading) if before.starts_with(&heading) => format!("# {title}\n{}", &before[heading.len()..]),
        _ => before.to_string(),
    }
}

fn merge_text(existing: Option<&str>, title: &str, source: &str, body: &str) -> Option<String> {
    let head = format!("---\ntitle: {title}\ngenerated: threadline\nsource: {source}\ndiataxis: reference\n---\n\n");
    let block = format!("{START}\n\n{}\n{END}\n", body.trim_end());
    let text = match existing {
        None => format!("{head}# {title}\n\n{block}"),
        Some(old) => {
            let (Some(s), Some(e)) = (old.find(START), old.find(END)) else { return None };
            if e < s {
                return None;
            }
            let body_start = old.strip_prefix("---\n").and_then(|rest| rest.find("\n---\n")).map(|i| i + 9).unwrap_or(0);
            let before = retitled(old, old[body_start..s].trim_start_matches('\n'), title);
            let after = &old[e + END.len()..];
            format!("{head}{before}{block}{}", after.trim_start_matches('\n'))
        }
    };
    (existing != Some(text.as_str())).then_some(text)
}

/// Whether a doc's front matter says Threadline generated it.
pub fn is_generated(text: &str) -> bool {
    crate::docs::field(&crate::docs::frontmatter(text).0, "generated") == Some("threadline")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan() -> ReferenceScan {
        ReferenceScan {
            api: vec![
                ApiOp { method: "GET".into(), path: "/orders/{order_id}".into(), summary: Some("Read one order".into()), params: vec![Field { name: "order_id".into(), kind: "int".into(), required: true, place: Some("path".into()), ..Field::default() }], response: Some("Order".into()), tags: vec!["orders".into()], file: "app/orders/router.py".into(), line: 12, ..ApiOp::default() },
                ApiOp { method: "POST".into(), path: "/orders".into(), body: Some("OrderIn".into()), tags: vec!["orders".into()], file: "app/orders/router.py".into(), line: 20, ..ApiOp::default() },
            ],
            schemas: vec![Schema { name: "OrderIn".into(), fields: vec![Field { name: "total".into(), kind: "Decimal".into(), required: true, ..Field::default() }, Field { name: "status".into(), kind: "str".into(), default: Some("\"open\"".into()), ..Field::default() }], file: "app/orders/schemas.py".into(), line: 4 }],
            api_source: "FastAPI routes".into(),
            tables: vec![
                DbTable { name: "orders".into(), entity: "Order".into(), columns: vec![Column { name: "id".into(), kind: "Integer".into(), primary: true, ..Column::default() }, Column { name: "customer_id".into(), kind: "Integer".into(), references: Some("customers.id".into()), ..Column::default() }], file: "app/orders/models.py".into(), line: 8 },
                DbTable { name: "customers".into(), entity: "Customer".into(), columns: vec![Column { name: "id".into(), kind: "Integer".into(), primary: true, ..Column::default() }], file: "app/customers/models.py".into(), line: 5 },
            ],
            db_source: "SQLAlchemy models".into(),
            env: vec![EnvVar { name: "DATABASE_URL".into(), kind: Some("str".into()), required: true, defined_in: vec![".env.example".into()], used_in: vec!["app/db.py".into()], ..EnvVar::default() }],
            ..ReferenceScan::default()
        }
    }

    #[test]
    fn examples_send_each_parameter_where_it_goes_and_links_land_on_their_heading() {
        let field = |name: &str, kind: &str, place: &str, required: bool| Field { name: name.into(), kind: kind.into(), required, place: Some(place.into()), ..Field::default() };
        let op = |method: &str, path: &str, params: Vec<Field>| ApiOp { method: method.into(), path: path.into(), params, tags: vec!["files".into()], file: "api/files.py".into(), line: 3, ..ApiOp::default() };
        let scan = ReferenceScan {
            api: vec![
                op("POST", "/files/{file_id}", vec![field("file_id", "int", "path", true), field("state", "State | None", "query", false), field("reason", "str", "query", true), field("x-tenant", "str", "header", true), field("session_id", "str", "cookie", true), field("file", "UploadFile", "form", true)]),
                op("POST", "/files/file_id", Vec::new()),
                op("WS", "/files/live", Vec::new()),
            ],
            api_source: "FastAPI routes".into(),
            tables: vec![DbTable { name: "audit_log".into(), entity: String::new(), columns: Vec::new(), file: "app/legacy.py".into(), line: 1 }],
            db_source: "SQLAlchemy models".into(),
            ..ReferenceScan::default()
        };
        let pages = render(&scan);
        let api = &pages[0].body;
        assert!(api.contains("curl -X POST \"$BASE_URL/files/1?reason=…\" \\\n  -H 'x-tenant: …' \\\n  -b 'session_id=…' \\\n  -F 'file=…'"), "{api}");
        assert!(api.contains("| `state` | query | `State \\| None` |"), "{api}");
        assert!(api.contains("[/files/{file_id}](#post-filesfile_id)") && api.contains("[/files/file_id](#post-filesfile_id-1)"), "{api}");
        assert_eq!(crate::doc_anchor::github_ids(api).iter().filter(|id| id.starts_with("post-filesfile_id")).count(), 2);
        assert_eq!(api.matches("```sh").count(), 2, "a socket has no curl example: {api}");
        assert!(pages[1].body.contains("<summary>1 table without readable columns</summary>") && pages[1].body.contains("- `audit_log` · `app/legacy.py:1`") && !pages[1].body.contains("## audit_log"), "{}", pages[1].body);
    }

    #[test]
    fn renders_api_db_and_env_pages() {
        let pages = render(&scan());
        assert_eq!(pages.iter().map(|p| p.page).collect::<Vec<_>>(), vec![RefPage::Api, RefPage::Database, RefPage::Environment]);
        let api = &pages[0].body;
        assert!(api.contains("### GET /orders/{order_id}"), "{api}");
        assert!(api.contains("| [/orders/{order_id}](#get-ordersorder_id) |"), "{api}");
        assert!(api.contains("| `order_id` | path | `int` | yes |"));
        assert!(api.contains("curl -X POST \"$BASE_URL/orders\""));
        assert!(api.contains("\"status\": \"open\""));
        assert!(api.contains("### OrderIn"));
        let db = &pages[1].body;
        assert!(db.contains("erDiagram") && db.contains("orders }o--|| customers : \"customer_id\""), "{db}");
        assert!(db.contains("| `customer_id` | `Integer` | `FK` → [customers.id](#customers) |") && db.contains("| `id` | `Integer` | `PK` |"), "{db}");
        assert!(pages[2].body.contains("| `DATABASE_URL` | `str` |  | yes | `.env.example` | `app/db.py` |"));
    }

    #[test]
    fn a_long_api_is_an_index_with_a_page_per_group() {
        let mut scan = scan();
        scan.api = (0..SPLIT_FROM + 30).map(|i| ApiOp { method: "GET".into(), path: format!("/group-{}/items/{i}", i % 6), tags: vec![format!("Group {}", i % 6)], file: "app/router.py".into(), line: i as u32 + 1, ..ApiOp::default() }).collect();
        let api = render(&scan).into_iter().find(|r| r.page == RefPage::Api).expect("api");
        assert_eq!(api.parts.len(), 6);
        assert!(api.body.contains("| [Group 0](api/group-0.md) | 30 | `/group-0/items` |"), "{}", api.body);
        assert!(!api.body.contains("###"), "the index holds no endpoint: {}", api.body);
        let part = &api.parts[0];
        assert_eq!(part.path, "threadline/reference/api/group-0.md");
        assert!(is_part_path(&part.path) && is_generated_path(&part.path) && !is_part_path("threadline/reference/api.md"));
        assert!(part.body.contains("[All groups](../api.md)") && part.body.contains("| GET | [/group-0/items/0](#get-group-0items0) |") && part.body.contains("### GET /group-0/items/0"), "{}", part.body);
        assert_eq!(part.body.matches("\n### GET ").count(), 30);
        let text = merge_part(None, part, &api.source).expect("new part");
        assert!(text.starts_with("---\ntitle: API · Group 0\ngenerated: threadline\n") && is_generated(&text));
        assert!(api.body.len() < 2_000, "the index stays short: {}", api.body.len());
    }

    #[test]
    fn a_long_database_is_an_index_with_a_page_per_folder() {
        let mut scan = scan();
        let column = |name: &str, kind: &str| Column { name: name.into(), kind: kind.into(), ..Column::default() };
        scan.tables = (0..SPLIT_FROM + 60)
            .map(|i| DbTable {
                name: format!("table_{i}"),
                entity: format!("Table{i}"),
                columns: vec![Column { primary: true, ..column("id", "Integer") }, Column { nullable: true, default: Some("'open'".into()), ..column("state", "String(20)") }, Column { references: Some(format!("table_{}.id", (i + 1) % 6)), unique: true, ..column("next_id", "Integer") }],
                file: format!("app/area_{}/models/table_{i}.py", i % 6),
                line: 3,
            })
            .collect();
        scan.tables.push(DbTable { name: "#staging_rows".into(), entity: "StagingRows".into(), columns: Vec::new(), file: "app/area_0/repository/staging.py".into(), line: 9 });
        scan.tables.push(DbTable { name: "#scratch".into(), entity: String::new(), columns: vec![column("id", "int")], file: "app/area_1/repository/scratch.py".into(), line: 2 });
        let db = render(&scan).into_iter().find(|r| r.page == RefPage::Database).expect("database");
        assert_eq!(db.parts.len(), 6);
        assert!(db.body.contains("| [area_0](database/area-0.md) | 36 |\n"), "{}", db.body);
        assert!(!db.body.contains("\n## ") && !db.body.contains("erDiagram"), "the index holds no table: {}", db.body);
        assert!(db.body.contains("- [table_7](database/area-1.md#table_7)") && db.body.contains("- [staging_rows](database/area-0.md)\n") && db.body.contains("<summary>All 212 tables by name</summary>"), "every table is one link away: {}", db.body);
        let part = &db.parts[0];
        assert_eq!(part.path, "threadline/reference/database/area-0.md");
        assert!(is_part_path(&part.path) && part.body.contains("[All groups](../database.md)") && part.body.contains("erDiagram"), "{}", part.body);
        assert!(part.body.contains("\n## table_0\n\n`Table0` model · `app/area_0/models/table_0.py:3`\n\n| Column | Type | Attributes |\n|---|---|---|\n| `id` | `Integer` | `PK` |\n| `state` | `String(20)` | `nullable` · default `'open'` |\n| `next_id` | `Integer` | `unique` · `FK` → [table_1.id](area-1.md#table_1) |\n"), "{}", part.body);
        assert!(part.body.ends_with("<details>\n<summary>1 table without readable columns</summary>\n\nTheir columns aren't declared where this could read them.\n\n- `staging_rows` · `StagingRows` model · `app/area_0/repository/staging.py:9` · `temporary`\n\n</details>\n"), "{}", part.body);
        let other = &db.parts[1].body;
        assert!(other.contains("\n## scratch\n\n`app/area_1/repository/scratch.py:2` · `temporary`\n") && !other.contains("#scratch"), "{other}");
        assert!(db.parts[5].body.contains("`FK` → [table_0.id](area-0.md#table_0)") && db.parts[0].body.contains("| `next_id` | `Integer` | `unique` · `FK` → [table_1.id](area-1.md#table_1) |"));
        let text = merge_part(None, part, &db.source).expect("new part");
        assert!(text.starts_with("---\ntitle: Database · area_0\ngenerated: threadline\n"));
        let korean = crate::i18n::in_language(true, || render(&scan)).into_iter().find(|r| r.page == RefPage::Database).expect("database");
        assert!(korean.parts[0].body.contains("| 컬럼 | 타입 | 속성 |") && korean.parts[0].body.contains("`널 허용` · 기본값 `'open'`") && korean.parts[0].body.contains("<summary>컬럼을 읽지 못한 테이블 1개</summary>") && korean.parts[0].body.contains("`임시 테이블`"), "{}", korean.parts[0].body);
    }

    #[test]
    fn keeps_hand_written_text_around_the_markers() {
        let r = &render(&scan())[0];
        let first = merge(None, r).expect("new page");
        assert!(first.starts_with("---\ntitle: API reference\ngenerated: threadline\n") && first.contains(START) && is_generated(&first));
        assert_eq!(merge(Some(&first), r), None, "unchanged");
        let edited = first.replace("# API reference\n\n", "# API reference\n\nAsk the platform team before adding an endpoint.\n\n") + "\n## Notes\n\nRate limits apply.\n";
        let mut next = r.clone();
        next.body = next.body.replace("Read one order", "Read an order");
        let merged = merge(Some(&edited), &next).expect("changed");
        assert!(merged.contains("Ask the platform team") && merged.contains("Rate limits apply.") && merged.contains("Read an order") && !merged.contains("Read one order"));
        assert_eq!(merged.matches(START).count(), 1);
        assert_eq!(merge(Some("# API\n\nWritten by hand."), r), None, "a page without markers is never overwritten");
        let mut renamed = r.clone();
        renamed.parts = vec![Part { path: "threadline/reference/api/orders.md".into(), title: "API · orders".into(), body: "x".into() }];
        let korean = crate::i18n::in_language(true, || merge(Some(&edited), &renamed)).expect("renamed");
        assert!(korean.contains("title: API 레퍼런스\n") && korean.contains("# API 레퍼런스\n\nAsk the platform team"), "{korean}");
        assert!(is_generated_path("threadline/reference/api.md") && !is_generated_path("docs/api.md"));
    }
}
