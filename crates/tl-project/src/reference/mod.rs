//! Reads the code for reference pages: API operations, database tables, environment variables and commands.

mod node;
mod python;
mod text;
mod yaml;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use text::*;
use tl_core::reference::{ApiOp, Column, DbTable, EnvVar, Field, ReferenceScan, Schema};
use tl_core::ScanScope;

const MAX_FILES: usize = 20_000;
const MAX_BYTES: u64 = 96 * 1024 * 1024;
const MAX_TEXT: u64 = 512 * 1024;
const SKIP: &[&str] = &["node_modules", ".venv", "venv", "env", "site-packages", "dist", "build", "target", "vendor", "coverage", "migrations", "alembic", "__pycache__", "threadline", "tests", "test", "__tests__", "e2e", "fixtures", "testdata", "examples", "docs"];
const EXT: &[&str] = &["py", "ts", "tsx", "js", "mjs", "cjs", "prisma", "sql", "json", "yaml", "yml", "toml", "go", "rs"];

#[derive(Default)]
pub(crate) struct Found {
    pub api: Vec<ApiOp>,
    pub schemas: Vec<Schema>,
    pub tables: Vec<DbTable>,
    pub env: Vec<EnvVar>,
    pub cli: Vec<tl_core::reference::CliCommand>,
    pub api_from: BTreeSet<String>,
    pub db_from: BTreeSet<String>,
    pub cli_from: BTreeSet<String>,
}

impl Found {
    /// Adds what one place says about a variable, keeping the most specific type and default.
    pub fn add_env(&mut self, v: EnvVar) {
        match self.env.iter_mut().find(|e| e.name == v.name) {
            Some(e) => {
                if e.kind.is_none() {
                    e.kind = v.kind;
                }
                if e.default.is_none() {
                    e.default = v.default;
                }
                if e.note.is_none() {
                    e.note = v.note;
                }
                e.required = e.required || v.required && e.default.is_none();
                for f in v.defined_in {
                    if !e.defined_in.contains(&f) {
                        e.defined_in.push(f);
                    }
                }
                for f in v.used_in {
                    if !e.used_in.contains(&f) {
                        e.used_in.push(f);
                    }
                }
            }
            None => self.env.push(v),
        }
    }
}

fn list(from: &BTreeSet<String>) -> String {
    let items: Vec<&String> = from.iter().collect();
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        _ => format!("{} and {}", items[..items.len() - 1].iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "), items[items.len() - 1]),
    }
}

/// The repository's source files worth reading, as relative path and text.
fn sources(root: &Path, scope: &ScanScope) -> Vec<(String, String)> {
    let mut files = Vec::new();
    crate::walk_files(root, 9, &mut files);
    let mut out = Vec::new();
    let mut total = 0u64;
    for f in files {
        let Ok(rel) = f.strip_prefix(root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let name = rel.rsplit('/').next().unwrap_or(&rel);
        let env_file = name.starts_with(".env.") && !name.ends_with(".local") && name != ".env.production" || name == "env.example" || name == "example.env";
        let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        if !(env_file || EXT.contains(&ext)) || rel.split('/').any(|d| SKIP.contains(&d)) && !env_file || scope.ignores(&rel) {
            continue;
        }
        if name.starts_with("test_") || name.ends_with("_test.py") || name.contains(".test.") || name.contains(".spec.") || name.ends_with(".d.ts") || name == "package-lock.json" {
            continue;
        }
        if ext == "json" && !(name.contains("openapi") || name.contains("swagger") || name == "package.json") || (ext == "yaml" || ext == "yml") && !(name.contains("openapi") || name.contains("swagger")) {
            continue;
        }
        let size = fs::metadata(&f).map(|m| m.len()).unwrap_or(u64::MAX);
        if size > MAX_TEXT {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&f) {
            total += size;
            out.push((rel, text));
        }
        if out.len() >= MAX_FILES || total >= MAX_BYTES {
            break;
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// What reference pages the code at `root` can fill.
pub fn scan(root: &Path, scope: &ScanScope) -> ReferenceScan {
    read(&sources(root, scope))
}

pub(crate) fn read(files: &[(String, String)]) -> ReferenceScan {
    let mut found = Found::default();
    let spec = openapi(files);
    python::scan(files, &mut found);
    node::scan(files, &mut found);
    for (path, text) in files {
        let name = path.rsplit('/').next().unwrap_or(path);
        if name.starts_with(".env.") || name == "env.example" || name == "example.env" {
            env_file(path, text, &mut found);
        } else if name.ends_with(".rs") || name.ends_with(".go") {
            for call in ["env::var(\"", "env::var_os(\"", "os.Getenv(\"", "os.LookupEnv(\""] {
                for at in find_all(text, call) {
                    let name: String = text[at + call.len()..].chars().take_while(|c| *c != '"').collect();
                    if !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
                        found.add_env(EnvVar { name, used_in: vec![path.clone()], ..EnvVar::default() });
                    }
                }
            }
        }
    }
    if found.tables.is_empty() {
        for (path, text) in files.iter().filter(|(p, _)| p.ends_with(".sql")) {
            sql_tables(path, text, &mut found);
        }
    }
    let (api, schemas, api_source) = match spec {
        Some((file, ops, schemas)) if !ops.is_empty() => (ops, schemas, format!("`{file}`")),
        _ => {
            let mut api = std::mem::take(&mut found.api);
            api.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| tl_core_method_rank(&a.method).cmp(&tl_core_method_rank(&b.method))));
            api.dedup_by(|a, b| a.method == b.method && a.path == b.path);
            (api, std::mem::take(&mut found.schemas), list(&found.api_from))
        }
    };
    found.env.sort_by(|a, b| a.name.cmp(&b.name));
    found.env.retain(|v| !v.name.is_empty() && !["NODE_ENV", "HOME", "PATH", "PWD", "USER", "SHELL", "TERM", "CI"].contains(&v.name.as_str()));
    let mut tables = found.tables;
    tables.sort_by(|a, b| a.name.cmp(&b.name));
    tables.dedup_by(|a, b| a.name == b.name);
    ReferenceScan { api, schemas, api_source, tables, db_source: list(&found.db_from), env: found.env, cli: found.cli, cli_source: list(&found.cli_from) }
}

fn tl_core_method_rank(m: &str) -> u8 {
    ["GET", "POST", "PUT", "PATCH", "DELETE"].iter().position(|x| *x == m).unwrap_or(9) as u8
}

fn env_file(path: &str, text: &str, found: &mut Found) {
    let mut note: Vec<String> = Vec::new();
    for l in text.lines() {
        let t = l.trim();
        if let Some(c) = t.strip_prefix('#') {
            let c = c.trim();
            if !c.is_empty() && !c.contains('=') {
                note.push(c.to_string());
            }
            continue;
        }
        let t = t.strip_prefix("export ").unwrap_or(t);
        let Some((name, value)) = t.split_once('=') else {
            note.clear();
            continue;
        };
        let name = name.trim();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            note.clear();
            continue;
        }
        let (value, inline) = match value.split_once(" #") {
            Some((v, c)) => (v.trim(), Some(c.trim().to_string())),
            None => (value.trim(), None),
        };
        let value = unquote(value);
        let secret = ["KEY", "SECRET", "TOKEN", "PASSWORD", "PASS"].iter().any(|w| name.to_ascii_uppercase().contains(w));
        found.add_env(EnvVar {
            name: name.to_string(),
            kind: None,
            default: (!value.is_empty() && !secret).then_some(value),
            required: false,
            note: inline.or_else(|| (!note.is_empty()).then(|| note.join(" "))),
            defined_in: vec![path.to_string()],
            used_in: Vec::new(),
        });
        note.clear();
    }
}

fn sql_tables(path: &str, text: &str, found: &mut Found) {
    let lower = text.to_ascii_lowercase();
    for at in find_all(&lower, "create table") {
        let rest = &text[at + "create table".len()..];
        let rest = rest.trim_start();
        let rest = if rest.to_ascii_lowercase().starts_with("if not exists") { rest["if not exists".len()..].trim_start() } else { rest };
        let name: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '(').collect::<String>().trim_matches(['"', '`', '[', ']']).rsplit('.').next().unwrap_or("").trim_matches(['"', '`', '[', ']']).to_string();
        let Some(open) = rest.find('(') else { continue };
        let body = balanced(rest, open);
        let mut columns: Vec<Column> = Vec::new();
        for part in args(body) {
            let p = part.trim();
            let lp = p.to_ascii_lowercase();
            if lp.starts_with("primary key") {
                let cols = balanced(p, p.find('(').unwrap_or(0));
                for c in cols.split(',') {
                    let c = c.trim().trim_matches(['"', '`']);
                    if let Some(col) = columns.iter_mut().find(|x| x.name == c) {
                        col.primary = true;
                    }
                }
                continue;
            }
            if lp.starts_with("foreign key") {
                let from = balanced(p, p.find('(').unwrap_or(0)).trim().trim_matches(['"', '`']).to_string();
                if let Some(r) = lp.find("references") {
                    let target = p[r + "references".len()..].trim();
                    let t = target.split(['(', ' ']).next().unwrap_or("").trim_matches(['"', '`']);
                    let c = target.find('(').map(|o| balanced(target, o).trim().trim_matches(['"', '`']).to_string()).unwrap_or_else(|| "id".into());
                    if let Some(col) = columns.iter_mut().find(|x| x.name == from) {
                        col.references = Some(format!("{t}.{c}"));
                    }
                }
                continue;
            }
            if lp.starts_with("constraint") || lp.starts_with("unique") || lp.starts_with("index") || lp.starts_with("key ") || lp.starts_with("check") {
                continue;
            }
            let mut words = p.split_whitespace();
            let Some(cname) = words.next().map(|w| w.trim_matches(['"', '`', '[', ']']).to_string()) else { continue };
            let kind = words.next().unwrap_or("").to_string();
            let references = lp.find("references").map(|r| {
                let target = p[r + "references".len()..].trim();
                let t = target.split(['(', ' ']).next().unwrap_or("").trim_matches(['"', '`']);
                let c = target.find('(').map(|o| balanced(target, o).trim().trim_matches(['"', '`']).to_string()).unwrap_or_else(|| "id".into());
                format!("{t}.{c}")
            });
            let default = lp.find(" default ").map(|d| p[d + " default ".len()..].split_whitespace().next().unwrap_or("").to_string());
            columns.push(Column { name: cname, kind, nullable: !lp.contains("not null") && !lp.contains("primary key"), primary: lp.contains("primary key"), unique: lp.contains(" unique"), default, references });
        }
        if !name.is_empty() && !columns.is_empty() {
            found.tables.retain(|t| t.name != name);
            found.tables.push(DbTable { name: name.clone(), entity: String::new(), columns, file: path.to_string(), line: line_of(text, at) });
            found.db_from.insert("SQL files".into());
        }
    }
}

/// An OpenAPI or Swagger file's operations and schemas, when the repository has one.
fn openapi(files: &[(String, String)]) -> Option<(String, Vec<ApiOp>, Vec<Schema>)> {
    let (path, text) = files.iter().find(|(p, _)| {
        let n = p.rsplit('/').next().unwrap_or(p).to_ascii_lowercase();
        (n.contains("openapi") || n.contains("swagger")) && (n.ends_with(".json") || n.ends_with(".yaml") || n.ends_with(".yml"))
    })?;
    let doc: serde_json::Value = if path.ends_with(".json") { serde_json::from_str(text).ok()? } else { yaml::parse(text) };
    let paths = doc.get("paths")?.as_object()?;
    let ref_name = |v: &serde_json::Value| -> Option<String> {
        let r = v.get("$ref").or_else(|| v.get("items").and_then(|i| i.get("$ref")))?.as_str()?;
        Some(r.rsplit('/').next().unwrap_or(r).to_string())
    };
    let kind_of = |v: &serde_json::Value| -> String {
        ref_name(v).or_else(|| {
            let t = v.get("type")?.as_str()?.to_string();
            Some(match v.get("format").and_then(|f| f.as_str()) {
                Some(f) => format!("{t} ({f})"),
                None => t,
            })
        }).unwrap_or_default()
    };
    let mut ops = Vec::new();
    for (route, item) in paths {
        let Some(item) = item.as_object() else { continue };
        for (method, op) in item {
            if !["get", "post", "put", "patch", "delete", "head", "options"].contains(&method.as_str()) {
                continue;
            }
            let params = op
                .get("parameters")
                .and_then(|p| p.as_array())
                .map(|list| {
                    list.iter()
                        .map(|p| Field {
                            name: p.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string(),
                            kind: p.get("schema").map(kind_of).unwrap_or_default(),
                            required: p.get("required").and_then(|r| r.as_bool()).unwrap_or(false),
                            default: p.get("schema").and_then(|s| s.get("default")).map(|d| d.to_string()),
                            note: p.get("description").and_then(|d| d.as_str()).map(String::from),
                            place: p.get("in").and_then(|i| i.as_str()).map(String::from),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let body = op.get("requestBody").and_then(|b| b.get("content")).and_then(|c| c.as_object()).and_then(|c| c.values().next()).and_then(|m| m.get("schema")).and_then(ref_name);
            let response = op.get("responses").and_then(|r| r.as_object()).and_then(|r| r.iter().find(|(code, _)| code.starts_with('2'))).and_then(|(_, r)| r.get("content")).and_then(|c| c.as_object()).and_then(|c| c.values().next()).and_then(|m| m.get("schema")).and_then(ref_name);
            ops.push(ApiOp {
                method: method.to_ascii_uppercase(),
                path: route.clone(),
                summary: op.get("summary").or_else(|| op.get("description")).and_then(|s| s.as_str()).map(String::from),
                params,
                body,
                response,
                tags: op.get("tags").and_then(|t| t.as_array()).map(|t| t.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
                auth: op.get("security").and_then(|s| s.as_array()).map(|s| s.iter().filter_map(|x| x.as_object()).flat_map(|o| o.keys().cloned()).collect()).unwrap_or_default(),
                file: path.clone(),
                line: text.find(route.as_str()).map(|i| line_of(text, i)).unwrap_or(0),
            });
        }
    }
    let schemas = doc
        .pointer("/components/schemas")
        .or_else(|| doc.get("definitions"))
        .and_then(|s| s.as_object())
        .map(|all| {
            all.iter()
                .map(|(name, s)| {
                    let required: Vec<&str> = s.get("required").and_then(|r| r.as_array()).map(|r| r.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                    let fields = s
                        .get("properties")
                        .and_then(|p| p.as_object())
                        .map(|p| p.iter().map(|(f, v)| Field { name: f.clone(), kind: kind_of(v), required: required.contains(&f.as_str()), default: v.get("default").map(|d| d.to_string()), note: v.get("description").and_then(|d| d.as_str()).map(String::from), place: None }).collect())
                        .unwrap_or_default();
                    Schema { name: name.clone(), fields, file: path.clone(), line: 0 }
                })
                .collect()
        })
        .unwrap_or_default();
    Some((path.clone(), ops, schemas))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect()
    }

    #[test]
    fn an_openapi_file_wins_over_the_routers() {
        let spec = "openapi: 3.0.0\npaths:\n  /orders:\n    post:\n      summary: Create an order\n      requestBody:\n        content:\n          application/json:\n            schema:\n              $ref: '#/components/schemas/OrderIn'\n      responses:\n        '201':\n          content:\n            application/json:\n              schema:\n                $ref: '#/components/schemas/Order'\ncomponents:\n  schemas:\n    OrderIn:\n      required: [total]\n      properties:\n        total:\n          type: number\n";
        let scan = read(&files(&[("api/openapi.yaml", spec), ("app/main.py", "from fastapi import FastAPI\napp = FastAPI()\n@app.get(\"/x\")\ndef x():\n    pass\n")]));
        assert_eq!(scan.api_source, "`api/openapi.yaml`");
        assert_eq!((scan.api[0].method.as_str(), scan.api[0].body.as_deref(), scan.api[0].response.as_deref()), ("POST", Some("OrderIn"), Some("Order")));
        assert_eq!(scan.schemas[0].fields[0], Field { name: "total".into(), kind: "number".into(), required: true, ..Field::default() });
    }

    #[test]
    fn reads_env_files_and_sql() {
        let scan = read(&files(&[
            (".env.example", "# Where the database is\nDATABASE_URL=postgres://localhost/shop\nSTRIPE_SECRET_KEY=sk_test_123\nPORT=8000 # HTTP port\n"),
            ("db/schema.sql", "CREATE TABLE IF NOT EXISTS customers (\n  id SERIAL PRIMARY KEY,\n  email TEXT NOT NULL UNIQUE\n);\nCREATE TABLE orders (\n  id SERIAL PRIMARY KEY,\n  customer_id INT NOT NULL REFERENCES customers(id),\n  total NUMERIC(10,2) DEFAULT 0\n);\n"),
            ("src/server.rs", "let port = std::env::var(\"PORT\");"),
        ]));
        let get = |n: &str| scan.env.iter().find(|v| v.name == n).expect(n).clone();
        assert_eq!((get("DATABASE_URL").note.as_deref(), get("DATABASE_URL").default.as_deref()), (Some("Where the database is"), Some("postgres://localhost/shop")));
        assert_eq!(get("STRIPE_SECRET_KEY").default, None, "secrets keep no example value");
        assert_eq!((get("PORT").note.as_deref(), get("PORT").used_in.clone()), (Some("HTTP port"), vec!["src/server.rs".to_string()]));
        let orders = scan.tables.iter().find(|t| t.name == "orders").expect("orders");
        assert_eq!(orders.columns.iter().map(|c| (c.name.as_str(), c.kind.as_str(), c.nullable, c.references.as_deref())).collect::<Vec<_>>(), vec![("id", "SERIAL", false, None), ("customer_id", "INT", false, Some("customers.id")), ("total", "NUMERIC(10,2)", true, None)]);
        assert_eq!(scan.db_source, "SQL files");
    }
}
