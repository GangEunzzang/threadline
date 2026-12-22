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

    pub fn title(self) -> &'static str {
        match self {
            RefPage::Api => "API reference",
            RefPage::Database => "Database reference",
            RefPage::Environment => "Environment variables",
            RefPage::Cli => "Command line",
        }
    }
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
}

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
        out.push_str("| Name | In | Type | Required | Default | Notes |\n|---|---|---|---|---|---|\n");
    } else {
        out.push_str("| Name | Type | Required | Default | Notes |\n|---|---|---|---|---|\n");
    }
    for f in fields {
        let req = if f.required { "yes" } else { "" };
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

fn render_api(scan: &ReferenceScan) -> Option<String> {
    if scan.api.is_empty() {
        return None;
    }
    let mut out = String::new();
    out.push_str(&format!("{} endpoints, read from {}.\n\n", scan.api.len(), scan.api_source));
    let mut groups: Vec<(String, Vec<&ApiOp>)> = Vec::new();
    for op in &scan.api {
        let tag = op.tags.first().cloned().unwrap_or_else(|| op.path.trim_start_matches('/').split('/').next().filter(|s| !s.is_empty() && !s.starts_with('{') && !s.starts_with(':')).unwrap_or("root").to_string());
        match groups.iter_mut().find(|(t, _)| *t == tag) {
            Some((_, list)) => list.push(op),
            None => groups.push((tag, vec![op])),
        }
    }
    let mut ids = crate::doc_anchor::GitHubIds::default();
    let anchors: Vec<Vec<String>> = groups
        .iter()
        .map(|(tag, ops)| {
            ids.next(tag);
            ops.iter().map(|op| ids.next(&format!("{} {}", op.method, op.path))).collect()
        })
        .collect();
    out.push_str("| Method | Path | Summary |\n|---|---|---|\n");
    for ((_, ops), ids) in groups.iter().zip(&anchors) {
        for (op, id) in ops.iter().zip(ids) {
            out.push_str(&format!("| {} | [{}](#{id}) | {} |\n", op.method, cell(&op.path), op.summary.as_deref().map(cell).unwrap_or_default()));
        }
    }
    for (tag, ops) in groups {
        out.push_str(&format!("\n## {tag}\n"));
        for op in ops {
            out.push_str(&format!("\n### {} {}\n\n", op.method, op.path));
            if let Some(s) = op.summary.as_deref().filter(|s| !s.trim().is_empty()) {
                out.push_str(&format!("{}\n\n", s.trim()));
            }
            out.push_str(&format!("Handler: `{}:{}`", op.file, op.line));
            if !op.auth.is_empty() {
                out.push_str(&format!(" · Auth: {}", op.auth.iter().map(|a| code(a)).collect::<Vec<_>>().join(", ")));
            }
            out.push_str("\n\n");
            if !op.params.is_empty() {
                out.push_str("**Parameters**\n\n");
                out.push_str(&fields_table(&op.params, true));
                out.push('\n');
            }
            let body = op.body.as_ref().and_then(|b| scan.schemas.iter().find(|s| &s.name == b));
            if let Some(b) = &op.body {
                out.push_str(&format!("**Request body**: `{b}`\n\n"));
            }
            if let Some(r) = &op.response {
                out.push_str(&format!("**Response**: `{r}`\n\n"));
            }
            if op.method == "WS" {
                continue;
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
        }
    }
    let used: Vec<&Schema> = scan.schemas.iter().filter(|s| scan.api.iter().any(|o| o.body.as_deref() == Some(&s.name) || o.response.as_deref().is_some_and(|r| r.contains(&s.name)))).collect();
    if !used.is_empty() {
        out.push_str("\n## Schemas\n");
        for s in used {
            out.push_str(&format!("\n### {}\n\nDefined in `{}:{}`.\n\n", s.name, s.file, s.line));
            out.push_str(&fields_table(&s.fields, false));
        }
    }
    Some(out)
}

fn mermaid_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

fn render_db(scan: &ReferenceScan) -> Option<String> {
    if scan.tables.is_empty() {
        return None;
    }
    let mut out = format!("{} tables, read from {}.\n\n", scan.tables.len(), scan.db_source);
    let shown: Vec<&DbTable> = scan.tables.iter().take(24).collect();
    out.push_str("```mermaid\nerDiagram\n");
    for t in &shown {
        out.push_str(&format!("  {} {{\n", mermaid_name(&t.name)));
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
                let to = r.split('.').next().unwrap_or(r);
                if shown.iter().any(|x| x.name == to) {
                    out.push_str(&format!("  {} }}o--|| {} : \"{}\"\n", mermaid_name(&t.name), mermaid_name(to), c.name));
                }
            }
        }
    }
    out.push_str("```\n");
    for t in &scan.tables {
        out.push_str(&format!("\n## {}\n\n", t.name));
        if !t.entity.is_empty() && t.entity != t.name {
            out.push_str(&format!("Mapped by `{}` in `{}:{}`.\n\n", t.entity, t.file, t.line));
        } else {
            out.push_str(&format!("Defined in `{}:{}`.\n\n", t.file, t.line));
        }
        if t.columns.is_empty() {
            out.push_str("Its columns aren't declared where this could read them.\n");
            continue;
        }
        out.push_str("| Column | Type | Null | Key | Default | References |\n|---|---|---|---|---|---|\n");
        for c in &t.columns {
            let key = [c.primary.then_some("PK"), c.unique.then_some("unique"), c.references.as_ref().map(|_| "FK")].into_iter().flatten().collect::<Vec<_>>().join(", ");
            out.push_str(&format!(
                "| {} | {} | {} | {key} | {} | {} |\n",
                cell_code(&c.name),
                cell_code(&c.kind),
                if c.nullable { "yes" } else { "" },
                c.default.as_deref().map(cell_code).unwrap_or_default(),
                c.references.as_deref().map(|r| format!("[{r}](#{})", anchor_of(r.split('.').next().unwrap_or(r)))).unwrap_or_default()
            ));
        }
    }
    Some(out)
}

fn render_env(scan: &ReferenceScan) -> Option<String> {
    if scan.env.is_empty() {
        return None;
    }
    let mut out = format!("{} variables the code reads.\n\n| Name | Type | Default | Required | Defined in | Used in | Notes |\n|---|---|---|---|---|---|---|\n", scan.env.len());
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
            if v.required { "yes" } else { "" },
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
    let mut out = format!("{} commands, read from {}.\n\n| Command | Summary |\n|---|---|\n", scan.cli.len(), scan.cli_source);
    for c in &scan.cli {
        out.push_str(&format!("| [{}](#{}) | {} |\n", cell(&c.name), anchor_of(&c.name), c.summary.as_deref().map(cell).unwrap_or_default()));
    }
    for c in &scan.cli {
        out.push_str(&format!("\n## {}\n\n", c.name));
        if let Some(s) = c.summary.as_deref().filter(|s| !s.trim().is_empty()) {
            out.push_str(&format!("{}\n\n", s.trim()));
        }
        out.push_str(&format!("Defined in `{}:{}`.\n\n", c.file, c.line));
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
            RefPage::Environment => (render_env(scan), "settings and config".to_string()),
            RefPage::Cli => (render_cli(scan), scan.cli_source.clone()),
        };
        if let Some(body) = body {
            out.push(Rendered { page, source, body });
        }
    }
    out
}

/// The page with `r` between its markers, keeping what people wrote around them. None when the file was written by hand (it has no markers), or nothing changed.
pub fn merge(existing: Option<&str>, r: &Rendered) -> Option<String> {
    let head = format!("---\ntitle: {}\ngenerated: threadline\nsource: {}\ndiataxis: reference\n---\n\n", r.page.title(), r.source);
    let block = format!("{START}\n\n{}\n{END}\n", r.body.trim_end());
    let text = match existing {
        None => format!("{head}# {}\n\n{block}", r.page.title()),
        Some(old) => {
            let (Some(s), Some(e)) = (old.find(START), old.find(END)) else { return None };
            if e < s {
                return None;
            }
            let body_start = old.strip_prefix("---\n").and_then(|rest| rest.find("\n---\n")).map(|i| i + 9).unwrap_or(0);
            let before = old[body_start..s].trim_start_matches('\n');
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
        assert!(pages[1].body.contains("## audit_log") && pages[1].body.contains("columns aren't declared"), "{}", pages[1].body);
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
        assert!(db.contains("| `customer_id` | `Integer` |  | FK |  | [customers.id](#customers) |"), "{db}");
        assert!(pages[2].body.contains("| `DATABASE_URL` | `str` |  | yes | `.env.example` | `app/db.py` |"));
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
        assert!(is_generated_path("threadline/reference/api.md") && !is_generated_path("docs/api.md"));
    }
}
