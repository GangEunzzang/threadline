//! Reads the code for reference pages: API operations, database tables, environment variables and commands.
//! The endpoints are the ones `crate::domains` finds for the map, so the two never disagree; this adds what each takes.

mod node;
mod params;
mod python;
mod text;
mod yaml;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use text::*;
use tl_core::domains::Endpoint;
use tl_core::reference::{ApiOp, Column, DbTable, EnvVar, Field, ReferenceScan, Schema};
use tl_core::ScanScope;

const MAX_FILES: usize = 20_000;
const MAX_BYTES: u64 = 96 * 1024 * 1024;
const MAX_TEXT: u64 = 512 * 1024;
const SKIP: &[&str] = &["node_modules", ".venv", "venv", "env", "site-packages", "dist", "build", "target", "vendor", "coverage", "migrations", "alembic", "__pycache__", "threadline", "tests", "test", "__tests__", "e2e", "fixtures", "testdata", "examples", "docs"];
const EXT: &[&str] = &["py", "ts", "tsx", "js", "mjs", "cjs", "prisma", "sql", "json", "yaml", "yml", "toml", "go", "rs"];

#[derive(Default)]
pub(crate) struct Found {
    pub schemas: Vec<Schema>,
    pub tables: Vec<DbTable>,
    pub env: Vec<EnvVar>,
    pub cli: Vec<tl_core::reference::CliCommand>,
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
    let domains = crate::domains::scan(root, scope);
    let mut scan = read(&sources(root, scope), &domains.endpoints, &domains.frameworks, &|rel| fs::read_to_string(root.join(rel)).ok());
    scan.tables = map_tables(&domains.tables, std::mem::take(&mut scan.tables));
    scan
}

/// The map's tables with the columns read here, so both list the same ones; the tables read here when the map has none.
fn map_tables(map: &[tl_core::domains::Table], read: Vec<DbTable>) -> Vec<DbTable> {
    if map.is_empty() {
        return read;
    }
    let mut out: Vec<DbTable> = map
        .iter()
        .map(|t| {
            let columns = read.iter().find(|r| r.name == t.name).or_else(|| read.iter().find(|r| !t.entity.is_empty() && r.entity == t.entity && r.file == t.file)).map(|r| r.columns.clone()).unwrap_or_default();
            DbTable { name: t.name.clone(), entity: t.entity.clone(), columns, file: t.file.clone(), line: t.line }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Frameworks that serve routes, as opposed to the data layers the domain reader also names.
const DATA_LAYERS: &[&str] = &["SQLAlchemy", "SQLModel", "Django ORM", "Celery", "Prisma", "TypeORM", "Drizzle", "JPA", "GORM", "ActiveRecord", "OpenAPI"];

fn humanized(handler: &str) -> Option<String> {
    let name = handler.rsplit(['.', '#']).next().unwrap_or(handler);
    let words = tl_core::domains::slug(name).replace('-', " ");
    let mut c = words.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// Each endpoint with what a caller sends it: from the OpenAPI file when it lists the operation, else from the handler.
fn operations(files: &[(String, String)], endpoints: &[Endpoint], spec: &[ApiOp], types: &params::PyTypes, schemas: &[Schema], load: &dyn Fn(&str) -> Option<String>) -> Vec<ApiOp> {
    let mut loaded: std::collections::HashMap<&str, Option<String>> = std::collections::HashMap::new();
    let mut api: Vec<ApiOp> = endpoints
        .iter()
        .map(|e| {
            let listed = spec.iter().find(|o| o.method == e.method && tl_core::domains::path_key(&o.path) == tl_core::domains::path_key(&e.path));
            let text = match files.iter().find(|(p, _)| *p == e.file) {
                Some((_, t)) => Some(t.as_str()),
                None => loaded.entry(e.file.as_str()).or_insert_with(|| load(&e.file)).as_deref(),
            };
            let sig = params::read(e, text, types, schemas);
            let (params, body) = match listed {
                Some(o) => (o.params.clone(), o.body.clone().or(sig.body)),
                None if sig.read => (sig.params, sig.body),
                None => (sig.params, e.request.clone()),
            };
            ApiOp {
                method: e.method.clone(),
                path: e.path.clone(),
                summary: e.summary.clone().or_else(|| listed.and_then(|o| o.summary.clone())).or_else(|| humanized(&e.handler)),
                params,
                body,
                response: e.response.clone().or_else(|| listed.and_then(|o| o.response.clone())),
                tags: if e.tags.is_empty() { listed.map(|o| o.tags.clone()).unwrap_or_default() } else { e.tags.clone() },
                auth: if e.auth.is_empty() { listed.map(|o| o.auth.clone()).unwrap_or_default() } else { e.auth.clone() },
                file: e.file.clone(),
                line: e.line,
            }
        })
        .collect();
    api.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| tl_core_method_rank(&a.method).cmp(&tl_core_method_rank(&b.method))));
    api
}

pub(crate) fn read(files: &[(String, String)], endpoints: &[Endpoint], frameworks: &[String], load: &dyn Fn(&str) -> Option<String>) -> ReferenceScan {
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
    let (spec_file, spec_ops, spec_schemas) = spec.unwrap_or_default();
    let mut schemas = spec_schemas;
    for s in std::mem::take(&mut found.schemas) {
        if !schemas.iter().any(|x| x.name == s.name) {
            schemas.push(s);
        }
    }
    let types = python::types(files, &schemas);
    let api = operations(files, endpoints, &spec_ops, &types, &schemas, load);
    let routers: BTreeSet<String> = frameworks.iter().filter(|f| !DATA_LAYERS.contains(&f.as_str())).map(|f| format!("{f} routes")).collect();
    let from_spec = api.iter().any(|a| spec_ops.iter().any(|o| o.method == a.method && tl_core::domains::path_key(&o.path) == tl_core::domains::path_key(&a.path)));
    let api_source = match (!from_spec, routers.is_empty()) {
        (true, _) => list(&routers),
        (false, true) => format!("`{spec_file}`"),
        (false, false) => format!("`{spec_file}` and the {}", list(&routers)),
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

    fn read_files(list: &[(String, String)]) -> ReferenceScan {
        read(list, &[], &[], &|_| None)
    }

    /// The reference as the app makes it: the files on disk, read by the map's reader and then for what each takes.
    fn scan_tree(list: &[(&str, &str)]) -> (ReferenceScan, tl_core::domains::DomainScan) {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("tl-reference-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&d);
        for (f, text) in list {
            let p = d.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, text).expect("write");
        }
        let out = (scan(&d, &ScanScope::default()), crate::domains::scan(&d, &ScanScope::default()));
        let _ = fs::remove_dir_all(&d);
        out
    }

    const DEPS: &str = "from typing import Annotated\nfrom fastapi import Depends\n\nCurrentAdmin = Annotated[\n    Admin,\n    Depends(get_current_admin),\n]\nDbSession = Annotated[AsyncSession, Depends(get_db)]\n";
    const ADMIN_ROUTER: &str = "from fastapi import APIRouter, BackgroundTasks, Query, Request\nfrom app.deps import CurrentAdmin, DbSession\nfrom app.orders.schemas import OrderIn, Order\n\nrouter = APIRouter(\n    prefix=\"/orders\",\n    tags=[\"orders\"],\n)\n\n@router.get(\"/{order_id}\", response_model=Order)\nasync def read_order(order_id: int, admin: CurrentAdmin, db: DbSession, request: Request):\n    \"\"\"Read one order.\"\"\"\n    return {}\n\n@router.post(\"\", status_code=201)\nasync def create_order(\n    payload: OrderIn,\n    admin: CurrentAdmin,\n    tasks: BackgroundTasks,\n    notify: bool = Query(False, description=\"Email the customer\"),\n) -> Order:\n    return payload\n";

    #[test]
    fn the_reference_lists_the_maps_endpoints_with_what_a_caller_sends() {
        let (scan, map) = scan_tree(&[
            ("requirements.txt", "fastapi\n"),
            ("app/main.py", "from fastapi import FastAPI\nfrom app.api import api_router\n\napp = FastAPI()\napp.include_router(api_router, prefix=\"/api/v1\")\n\n@app.get(\"/health\")\ndef health() -> dict:\n    return {}\n"),
            ("app/api.py", "from fastapi import APIRouter\nfrom app.orders import admin\n\napi_router = APIRouter()\nadmin_router = APIRouter(\n    prefix=\"/admin\",\n)\nadmin_router.include_router(admin.router)\napi_router.include_router(admin_router)\n"),
            ("app/deps.py", DEPS),
            ("app/orders/admin.py", ADMIN_ROUTER),
            ("app/orders/models.py", "from sqlalchemy import Column, Integer, String, Table\n\nclass Order(Base):\n    __tablename__ = \"orders\"\n    id = Column(Integer, primary_key=True)\n    note = Column(String(200))\n\norder_notes = Table(\"order_notes\", metadata, Column(\"id\", Integer))\n"),
            ("app/orders/schemas.py", "from pydantic import BaseModel\n\nclass OrderIn(BaseModel):\n    customer_id: int\n    note: str | None = None\n\nclass Order(OrderIn):\n    id: int\n"),
        ]);
        let keys = |list: Vec<(String, String)>| {
            let mut l = list;
            l.sort();
            l
        };
        assert_eq!(scan.tables.iter().map(|t| (t.name.as_str(), t.columns.len())).collect::<Vec<_>>(), vec![("order_notes", 0), ("orders", 2)], "the map's tables, with columns where they were read");
        assert_eq!(scan.tables.len(), map.tables.len());
        let listed = keys(scan.api.iter().map(|o| (o.method.clone(), o.path.clone())).collect());
        assert_eq!(listed, keys(map.endpoints.iter().map(|e| (e.method.clone(), e.path.clone())).collect()), "the reference and the map list the same endpoints");
        assert_eq!(listed, vec![("GET".into(), "/api/v1/admin/orders/{order_id}".into()), ("GET".into(), "/health".into()), ("POST".into(), "/api/v1/admin/orders".into())]);
        assert_eq!(scan.api_source, "FastAPI routes");
        let read = scan.api.iter().find(|o| o.method == "GET" && o.path.ends_with("{order_id}")).expect("read");
        assert_eq!((read.summary.as_deref(), read.response.as_deref(), read.auth.clone(), read.tags.clone()), (Some("Read one order."), Some("Order"), vec!["CurrentAdmin".to_string()], vec!["orders".to_string()]));
        assert_eq!(read.params, vec![Field { name: "order_id".into(), kind: "int".into(), required: true, place: Some("path".into()), ..Field::default() }]);
        let create = scan.api.iter().find(|o| o.method == "POST").expect("create");
        assert_eq!((create.body.as_deref(), create.response.as_deref(), create.summary.as_deref()), (Some("OrderIn"), Some("Order"), Some("Create order")));
        assert_eq!(create.params.iter().map(|p| (p.name.as_str(), p.place.as_deref(), p.default.as_deref(), p.note.as_deref())).collect::<Vec<_>>(), vec![("notify", Some("query"), Some("False"), Some("Email the customer"))]);
        let page = tl_core::reference::render(&scan).into_iter().find(|r| r.page == tl_core::reference::RefPage::Api).expect("page").body;
        assert!(page.contains("curl -X GET \"$BASE_URL/api/v1/admin/orders/1\"") && page.contains("### POST /api/v1/admin/orders"), "{page}");
        for wrong in ["admin=", "db=", "request=", "tasks=", "`admin`", "`db`", "## root"] {
            assert!(!page.contains(wrong), "{wrong} in {page}");
        }
    }

    #[test]
    fn an_openapi_file_says_what_listed_operations_take() {
        let spec = "openapi: 3.0.0\npaths:\n  /x:\n    get:\n      summary: Read x\n      parameters:\n        - name: verbose\n          in: query\n          schema:\n            type: boolean\n  /orders:\n    post:\n      summary: Create an order\n      requestBody:\n        content:\n          application/json:\n            schema:\n              $ref: '#/components/schemas/OrderIn'\n      responses:\n        '201':\n          content:\n            application/json:\n              schema:\n                $ref: '#/components/schemas/Order'\ncomponents:\n  schemas:\n    OrderIn:\n      required: [total]\n      properties:\n        total:\n          type: number\n";
        let (scan, map) = scan_tree(&[("requirements.txt", "fastapi\n"), ("api/openapi.yaml", spec), ("app/main.py", "from fastapi import FastAPI\napp = FastAPI()\n@app.get(\"/x\")\ndef x():\n    pass\n")]);
        assert_eq!(scan.api_source, "`api/openapi.yaml` and the FastAPI routes");
        assert_eq!(scan.api.len(), map.endpoints.len());
        let post = scan.api.iter().find(|o| o.method == "POST").expect("post");
        assert_eq!((post.path.as_str(), post.body.as_deref(), post.response.as_deref(), post.summary.as_deref()), ("/orders", Some("OrderIn"), Some("Order"), Some("Create an order")));
        let x = scan.api.iter().find(|o| o.path == "/x").expect("x");
        assert_eq!((x.file.as_str(), x.params.iter().map(|p| (p.name.as_str(), p.place.as_deref())).collect::<Vec<_>>()), ("app/main.py", vec![("verbose", Some("query"))]));
        assert_eq!(scan.schemas[0].fields[0], Field { name: "total".into(), kind: "number".into(), required: true, ..Field::default() });
    }

    #[test]
    fn reads_env_files_and_sql() {
        let scan = read_files(&files(&[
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
