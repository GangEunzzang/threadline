//! Python: pydantic models and the names signatures use for them, SQLAlchemy / SQLModel / Django tables, settings classes,
//! environment reads, and click, typer and argparse commands.

use super::text::*;
use super::Found;
use super::params::PyTypes;
use std::collections::{HashMap, HashSet};
use tl_core::reference::{CliCommand, Column, DbTable, EnvVar, Field, Schema};

struct Class<'a> {
    name: String,
    bases: Vec<String>,
    kwargs: Vec<String>,
    line: u32,
    body: Vec<&'a str>,
}

fn classes(text: &str) -> Vec<Class<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        let Some(rest) = t.strip_prefix("class ") else { continue };
        let name = ident(rest).to_string();
        if name.is_empty() {
            continue;
        }
        let after = &rest[name.len()..];
        let (bases, kwargs) = match after.find('(') {
            Some(o) => {
                let parts = args(balanced(after, o));
                (parts.iter().filter(|p| !p.contains('=')).cloned().collect(), parts.iter().filter(|p| p.contains('=')).cloned().collect())
            }
            None => (Vec::new(), Vec::new()),
        };
        let own = indent(l);
        let mut body = Vec::new();
        for b in &lines[i + 1..] {
            if b.trim().is_empty() {
                continue;
            }
            if indent(b) <= own {
                break;
            }
            body.push(*b);
        }
        let depth = body.first().map(|b| indent(b)).unwrap_or(own + 4);
        body.retain(|b| indent(b) == depth);
        out.push(Class { name, bases, kwargs, line: i as u32 + 1, body });
    }
    out
}

/// `name: type = default` in a class body.
fn annotated(line: &str) -> Option<(String, String, Option<String>)> {
    let t = line.trim();
    if t.starts_with(['#', '@', '"', '\'']) || t.starts_with("def ") || t.starts_with("async def ") || t.starts_with("class ") || t.starts_with("model_config") || t.starts_with("__") {
        return None;
    }
    let name = ident(t);
    if name.is_empty() {
        return None;
    }
    let rest = t[name.len()..].trim_start().strip_prefix(':')?;
    let (kind, default) = match split_default(rest) {
        Some((k, d)) => (k.trim().to_string(), Some(d.trim().to_string())),
        None => (rest.trim().to_string(), None),
    };
    Some((name.to_string(), kind.split('#').next().unwrap_or("").trim().to_string(), default))
}

/// Splits `type = default` on the first `=` outside brackets.
fn split_default(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    for (i, c) in s.char_indices() {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth -= 1,
            '=' if depth == 0 && !s[i + 1..].starts_with('=') && !s[..i].ends_with(['!', '<', '>', '=']) => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
    }
    None
}

fn optional(kind: &str) -> bool {
    kind.contains("Optional[") || kind.replace(' ', "").contains("|None") || kind.replace(' ', "").starts_with("None|")
}

fn call_args(expr: &str, call: &str) -> Option<Vec<String>> {
    let at = expr.find(&format!("{call}("))?;
    Some(args(balanced(expr, at + call.len())))
}

/// A `Field(...)` default: its value and description.
fn field_default(d: &str) -> (Option<String>, Option<String>, bool) {
    for call in ["Field", "Query", "Path", "Body", "Header", "Option", "typer.Option", "Argument", "typer.Argument"] {
        if let Some(parts) = call_args(d, call).filter(|_| d.trim_start().starts_with(call)) {
            let note = kwarg(&parts, "description").or_else(|| kwarg(&parts, "help")).map(|s| unquote(&s));
            let first = parts.first().filter(|p| !p.contains('=') || p.starts_with('"') || p.starts_with('\'')).cloned();
            let default = kwarg(&parts, "default").or(first);
            let required = default.as_deref().is_none_or(|d| d == "...");
            return (default.filter(|d| d != "..."), note, required);
        }
    }
    (Some(d.trim().to_string()), None, false)
}

fn module_of(path: &str) -> String {
    path.trim_end_matches(".py").trim_end_matches("/__init__").replace('/', ".")
}

pub fn scan(files: &[(String, String)], found: &mut Found) {
    let py: Vec<(&str, &str)> = files.iter().filter(|(p, _)| p.ends_with(".py")).map(|(p, t)| (p.as_str(), t.as_str())).collect();
    if py.is_empty() {
        return;
    }
    let mut schema_names: HashSet<String> = HashSet::new();
    let mut all: Vec<(&str, Class)> = Vec::new();
    for (path, text) in &py {
        for c in classes(text) {
            all.push((path, c));
        }
    }
    let mut grew = true;
    while grew {
        grew = false;
        for (_, c) in &all {
            if schema_names.contains(&c.name) {
                continue;
            }
            let model = c.bases.iter().any(|b| b == "BaseModel" || b.ends_with(".BaseModel") || schema_names.contains(b.as_str())) || c.bases.iter().any(|b| b == "SQLModel") && !c.kwargs.iter().any(|k| k.replace(' ', "") == "table=True");
            if model && !c.bases.iter().any(|b| b.contains("BaseSettings")) {
                schema_names.insert(c.name.clone());
                grew = true;
            }
        }
    }
    for (path, c) in &all {
        if schema_names.contains(&c.name) {
            let fields = c.body.iter().filter_map(|l| annotated(l)).map(|(name, kind, default)| {
                let (default, note, required) = match default {
                    Some(d) => field_default(&d),
                    None => (None, None, !optional(&kind)),
                };
                Field { name, kind, required, default, note, place: None }
            });
            found.schemas.push(Schema { name: c.name.clone(), fields: fields.collect(), file: path.to_string(), line: c.line });
        }
        tables(path, c, found);
        settings(path, c, found);
    }

    for (path, text) in &py {
        env_reads(path, text, found);
        cli(path, text, found, files);
    }
}

/// Module-level names a signature may use in place of what they stand for: `CurrentUser = Annotated[User, Depends(...)]`,
/// `Paging = Depends(paging)`, and which classes are request models or enums.
pub(super) fn types(files: &[(String, String)], schemas: &[Schema]) -> PyTypes {
    let mut out = PyTypes { models: schemas.iter().map(|s| s.name.clone()).collect(), ..PyTypes::default() };
    for (_, text) in files.iter().filter(|(p, _)| p.ends_with(".py")) {
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let start = at;
            at += line.len();
            let head = line.strip_prefix("type ").unwrap_or(line);
            let name = ident(head);
            if name.is_empty() || line.starts_with([' ', '\t']) {
                continue;
            }
            let rest = head[name.len()..].trim_start();
            let rest = rest.strip_prefix(':').map(|r| r.trim_start().trim_start_matches("typing.").trim_start_matches("TypeAlias").trim_start()).unwrap_or(rest);
            let Some(value) = rest.strip_prefix('=').filter(|v| !v.starts_with('=')).map(str::trim_start) else { continue };
            let callee = value.split(['[', '(']).next().unwrap_or("").trim();
            let known = ["Annotated", "Depends", "Security", "Query", "Path", "Header", "Cookie", "Body", "Form", "File"].contains(&callee.rsplit('.').next().unwrap_or(callee));
            let Some(open) = value.find(['[', '(']).filter(|_| known) else { continue };
            let from = start + (line.len() - value.len()) + open;
            if let Some((inner, _)) = crate::domains::text::balanced(text, from) {
                let (o, c) = if value.as_bytes()[open] == b'[' { ('[', ']') } else { ('(', ')') };
                let whole = format!("{}{o}{}{c}", callee.rsplit('.').next().unwrap_or(callee), super::params::without_py_comments(inner).split_whitespace().collect::<Vec<_>>().join(" "));
                out.aliases.entry(name.to_string()).or_insert(whole);
            }
        }
        for c in classes(text) {
            if c.bases.iter().any(|b| b.ends_with("Enum")) {
                out.enums.insert(c.name);
            }
        }
    }
    out
}

fn tables(path: &str, c: &Class, found: &mut Found) {
    let tablename = c.body.iter().find_map(|l| l.trim().strip_prefix("__tablename__").and_then(|r| r.trim_start().strip_prefix('=')).map(|r| unquote(r.trim())));
    let sqlmodel = c.bases.iter().any(|b| b == "SQLModel") && c.kwargs.iter().any(|k| k.replace(' ', "") == "table=True");
    let django = c.bases.iter().any(|b| b == "models.Model");
    let orm = tablename.is_some() || sqlmodel || django || c.body.iter().any(|l| l.contains("Column(") || l.contains("mapped_column("));
    if !orm || c.bases.iter().any(|b| b.contains("BaseModel") || b.contains("BaseSettings")) {
        return;
    }
    let mut columns: Vec<Column> = Vec::new();
    if django {
        columns.push(Column { name: "id".into(), kind: "AutoField".into(), primary: true, ..Column::default() });
    }
    for l in &c.body {
        let t = l.trim();
        let name = ident(t);
        if name.is_empty() || name.starts_with("__") {
            continue;
        }
        let rest = t[name.len()..].trim_start();
        let (annot, value) = match rest.strip_prefix(':') {
            Some(r) => match split_default(r) {
                Some((a, v)) => (a.trim().to_string(), v.trim().to_string()),
                None => (r.trim().to_string(), String::new()),
            },
            None => match rest.strip_prefix('=') {
                Some(v) => (String::new(), v.trim().to_string()),
                None => continue,
            },
        };
        if value.contains("relationship(") || annot.starts_with("ClassVar") || annot.contains("relationship") {
            continue;
        }
        let call = ["mapped_column", "sa.Column", "db.Column", "Column", "Field"].iter().find(|c| value.starts_with(&format!("{c}("))).copied();
        let dj = value.strip_prefix("models.").map(|v| ident(v).to_string()).filter(|k| k.ends_with("Field") || k == "ForeignKey" || k == "OneToOneField");
        let parts = match (call, &dj) {
            (Some(c), _) => args(balanced(&value, c.len())),
            (None, Some(k)) => args(balanced(&value, "models.".len() + k.len())),
            (None, None) if sqlmodel && !annot.is_empty() => Vec::new(),
            _ => continue,
        };
        let flag = |k: &str| kwarg(&parts, k).is_some_and(|v| v == "True");
        let mapped = annot.strip_prefix("Mapped[").map(|a| a.trim_end_matches(']').to_string());
        let mut col = Column { name: name.to_string(), ..Column::default() };
        if let Some(k) = &dj {
            col.kind = k.clone();
            col.nullable = flag("null");
            col.unique = flag("unique");
            col.primary = flag("primary_key");
            col.default = kwarg(&parts, "default");
            if k == "ForeignKey" || k == "OneToOneField" {
                let to = parts.first().map(|p| unquote(p)).unwrap_or_default();
                col.name = format!("{name}_id");
                col.kind = "ForeignKey".into();
                col.references = Some(format!("{}.id", snake(to.rsplit('.').next().unwrap_or(&to))));
            }
        } else {
            let positional: Vec<&String> = parts.iter().filter(|p| !p.contains('=') || p.starts_with(['"', '\''])).collect();
            let fk = parts.iter().find_map(|p| p.strip_prefix("ForeignKey(").map(|r| unquote(r.trim_end_matches(')').split(',').next().unwrap_or("")))).or_else(|| kwarg(&parts, "foreign_key").map(|v| unquote(&v)));
            let typed = positional.iter().map(|p| p.trim()).find(|p| !p.starts_with("ForeignKey(") && !p.starts_with(['"', '\'']) && p.chars().next().is_some_and(|c| c.is_ascii_uppercase() || p.starts_with("sa.") || p.starts_with("db.")));
            let annot_kind = mapped.clone().unwrap_or_else(|| annot.clone());
            col.kind = typed.map(|t| t.trim_start_matches("sa.").trim_start_matches("db.").to_string()).unwrap_or_else(|| annot_kind.replace("Optional[", "").replace(" | None", "").trim_end_matches(']').to_string());
            if col.kind.is_empty() && fk.is_some() {
                col.kind = "ForeignKey".into();
            }
            col.primary = flag("primary_key");
            col.unique = flag("unique");
            col.default = kwarg(&parts, "default").or_else(|| kwarg(&parts, "server_default")).filter(|d| d != "None");
            let said = kwarg(&parts, "nullable");
            col.nullable = match said.as_deref() {
                Some("True") => true,
                Some("False") => false,
                _ if mapped.is_some() || sqlmodel => optional(&annot) && !col.primary,
                _ => !col.primary,
            };
            col.references = fk;
        }
        columns.push(col);
    }
    if columns.is_empty() {
        return;
    }
    let name = tablename.unwrap_or_else(|| if sqlmodel { c.name.to_lowercase() } else { snake(&c.name) });
    found.tables.push(DbTable { name, entity: c.name.clone(), columns, file: path.to_string(), line: c.line });
    found.db_from.insert(if django { "Django models" } else if sqlmodel { "SQLModel models" } else { "SQLAlchemy models" }.into());
}

fn settings(path: &str, c: &Class, found: &mut Found) {
    if !c.bases.iter().any(|b| b.contains("BaseSettings")) {
        return;
    }
    let prefix = c.body.iter().chain(c.body.iter()).find_map(|l| l.find("env_prefix").map(|i| &l[i + "env_prefix".len()..])).and_then(|r| strings(r).into_iter().next()).unwrap_or_default();
    for l in &c.body {
        let Some((name, kind, default)) = annotated(l) else { continue };
        let (dflt, note, required, alias) = match default.as_deref() {
            Some(d) => {
                let parts = call_args(d, "Field").filter(|_| d.starts_with("Field")).unwrap_or_default();
                let alias = kwarg(&parts, "validation_alias").or_else(|| kwarg(&parts, "alias")).or_else(|| kwarg(&parts, "env")).map(|a| unquote(&a));
                let (df, note, req) = field_default(d);
                (df, note, req, alias)
            }
            None => (None, None, !optional(&kind), None),
        };
        let env = alias.unwrap_or_else(|| format!("{prefix}{name}").to_ascii_uppercase());
        found.add_env(EnvVar { name: env, kind: Some(kind), default: dflt.filter(|d| d != "None"), required, note, defined_in: vec![path.to_string()], used_in: Vec::new() });
    }
}

fn env_reads(path: &str, text: &str, found: &mut Found) {
    for call in ["os.getenv(", "os.environ.get(", "environ.get(", "getenv(", "os.environ["] {
        for at in find_all(text, call) {
            if call == "getenv(" && text[..at].ends_with('.') || call == "environ.get(" && text[..at].ends_with("os.") {
                continue;
            }
            let open = at + call.len() - 1;
            let inner = if call.ends_with('[') { text[open + 1..].split(']').next().unwrap_or("") } else { balanced(text, open) };
            let parts = args(inner);
            let Some(name) = parts.first().map(|p| unquote(p)).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')) else { continue };
            let default = parts.get(1).map(|d| d.trim().to_string()).filter(|d| d != "None");
            found.add_env(EnvVar { name, default, required: call.ends_with('['), used_in: vec![path.to_string()], ..EnvVar::default() });
        }
    }
}

fn script_names(files: &[(String, String)]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (p, t) in files.iter().filter(|(p, _)| p.ends_with("pyproject.toml")) {
        let mut on = false;
        for l in t.lines() {
            let l = l.trim();
            if l.starts_with('[') {
                on = l == "[project.scripts]" || l == "[tool.poetry.scripts]";
                continue;
            }
            if on && let Some((name, target)) = l.split_once('=') {
                let module = unquote(target.trim()).split(':').next().unwrap_or("").to_string();
                let _ = p;
                out.insert(module, unquote(name.trim()));
            }
        }
    }
    out
}

fn cli(path: &str, text: &str, found: &mut Found, files: &[(String, String)]) {
    let typer = text.contains("typer.Typer(") || text.contains("import typer");
    let clicky = text.contains("import click") || text.contains("from click");
    let argparse = text.contains("add_subparsers(") || text.contains("add_parser(");
    if !typer && !clicky && !argparse {
        return;
    }
    let module = module_of(path);
    let prog = script_names(files).into_iter().find(|(m, _)| module.ends_with(m.as_str()) || m.ends_with(&module)).map(|(_, n)| n).unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).trim_end_matches(".py").replace('_', "-"));
    let lines: Vec<&str> = text.lines().collect();
    if typer || clicky {
        let mut i = 0;
        while i < lines.len() {
            let t = lines[i].trim();
            let is_cmd = t.starts_with('@') && (t.contains(".command(") || t.starts_with("@click.command(")) && !t.contains("add_command");
            if !is_cmd {
                i += 1;
                continue;
            }
            let given = t.find(".command(").map(|o| strings(balanced(t, o + ".command".len())).into_iter().next()).unwrap_or(None).filter(|n| !n.is_empty());
            let help = t.find(".command(").map(|o| args(balanced(t, o + ".command".len()))).and_then(|p| kwarg(&p, "help")).map(|h| unquote(&h));
            let mut options = Vec::new();
            let mut j = i + 1;
            while j < lines.len() && lines[j].trim().starts_with('@') {
                let d = lines[j].trim();
                for (call, place) in [("click.option(", None), ("click.argument(", Some("argument"))] {
                    if let Some(o) = d.find(call) {
                        let parts = args(balanced(d, o + call.len() - 1));
                        let flags: Vec<String> = parts.iter().filter(|p| p.starts_with(['"', '\''])).map(|p| unquote(p)).collect();
                        let name = flags.iter().find(|f| f.starts_with("--")).map(|f| f.trim_start_matches("--").to_string()).or_else(|| flags.first().cloned()).unwrap_or_default();
                        options.push(Field { name, kind: kwarg(&parts, "type").unwrap_or_else(|| "text".into()), required: place.is_some() || kwarg(&parts, "required").is_some_and(|v| v == "True"), default: kwarg(&parts, "default"), note: kwarg(&parts, "help").map(|h| unquote(&h)), place: Some(place.map(String::from).unwrap_or_else(|| flags.join(", "))) });
                    }
                }
                j += 1;
            }
            let Some(def) = lines.get(j).map(|l| l.trim()).filter(|l| l.starts_with("def ") || l.starts_with("async def ")) else {
                i = j;
                continue;
            };
            let fname = ident(def.trim_start_matches("async ").trim_start_matches("def "));
            let joined = lines[j..].join("\n");
            let sig = joined.find('(').map(|o| balanced(&joined, o)).unwrap_or("");
            if typer {
                for p in args(sig) {
                    let pname = ident(p.trim()).to_string();
                    if pname.is_empty() || pname == "self" || pname == "ctx" {
                        continue;
                    }
                    let rest = p.trim()[pname.len()..].trim_start();
                    let (kind, default) = match rest.strip_prefix(':') {
                        Some(r) => match split_default(r) {
                            Some((k, d)) => (k.trim().to_string(), Some(d.trim().to_string())),
                            None => (r.trim().to_string(), None),
                        },
                        None => (String::new(), None),
                    };
                    let is_option = default.as_deref().is_some_and(|d| d.contains("Option(")) || default.is_some() && !default.as_deref().is_some_and(|d| d.contains("Argument("));
                    let (dflt, note, required) = match default.as_deref() {
                        Some(d) => field_default(d),
                        None => (None, None, true),
                    };
                    options.push(Field { name: pname.replace('_', "-"), kind, required, default: dflt, note, place: Some(if is_option { format!("--{}", pname.replace('_', "-")) } else { "argument".into() }) });
                }
            }
            let doc = lines.iter().skip(j + 1).find(|l| !l.trim().is_empty()).map(|l| l.trim()).and_then(|l| l.strip_prefix("\"\"\"").or_else(|| l.strip_prefix("'''"))).map(|d| d.trim_end_matches("\"\"\"").trim_end_matches("'''").trim().to_string()).filter(|d| !d.is_empty());
            let name = given.unwrap_or_else(|| fname.replace('_', "-"));
            found.cli.push(CliCommand { name: format!("{prog} {name}"), summary: help.or(doc), options, file: path.to_string(), line: i as u32 + 1 });
            found.cli_from.insert(if typer { "Typer commands" } else { "click commands" }.into());
            i = j + 1;
        }
    }
    if argparse {
        let mut vars: HashMap<String, usize> = HashMap::new();
        for (i, l) in lines.iter().enumerate() {
            let t = l.trim();
            if let Some(o) = t.find(".add_parser(") {
                let parts = args(balanced(t, o + ".add_parser".len()));
                let Some(name) = parts.first().map(|p| unquote(p)) else { continue };
                let var = ident(t).to_string();
                let help = kwarg(&parts, "help").or_else(|| kwarg(&parts, "description")).map(|h| unquote(&h));
                found.cli.push(CliCommand { name: format!("{prog} {name}"), summary: help, options: Vec::new(), file: path.to_string(), line: i as u32 + 1 });
                found.cli_from.insert("argparse".into());
                if !var.is_empty() && t[var.len()..].trim_start().starts_with('=') {
                    vars.insert(var, found.cli.len() - 1);
                }
            } else if let Some(o) = t.find(".add_argument(") {
                let var = ident(t);
                let Some(&idx) = vars.get(var) else { continue };
                let parts = args(balanced(t, o + ".add_argument".len()));
                let flags: Vec<String> = parts.iter().filter(|p| p.starts_with(['"', '\''])).map(|p| unquote(p)).collect();
                let Some(first) = flags.first() else { continue };
                let positional = !first.starts_with('-');
                let name = flags.iter().find(|f| f.starts_with("--")).unwrap_or(first).trim_start_matches('-').to_string();
                found.cli[idx].options.push(Field { name, kind: kwarg(&parts, "type").unwrap_or_else(|| "str".into()), required: positional || kwarg(&parts, "required").is_some_and(|v| v == "True"), default: kwarg(&parts, "default"), note: kwarg(&parts, "help").map(|h| unquote(&h)), place: Some(if positional { "argument".into() } else { flags.join(", ") }) });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect()
    }

    #[test]
    fn reads_models_and_the_names_signatures_use() {
        let f = files(&[
            ("app/orders/schemas.py", "from pydantic import BaseModel, Field\n\nclass OrderIn(BaseModel):\n    customer_id: int\n    total: Decimal = Field(..., description=\"With two places\")\n    note: str | None = None\n\nclass Order(OrderIn):\n    id: int\n\nclass OrderState(str, Enum):\n    open = \"open\"\n"),
            ("app/deps.py", "from typing import Annotated\n\nCurrentAdmin = Annotated[\n    Admin,\n    Depends(get_current_admin),  # signed in\n]\nDbSession: TypeAlias = Annotated[AsyncSession, Depends(get_db)]\ntype PageSize = Annotated[int, Query(ge=1)]\nAdminDep = Depends(get_current_admin)\nLIMIT = 20\nrouter = APIRouter(prefix=\"/x\")\n"),
        ]);
        let mut found = Found::default();
        scan(&f, &mut found);
        let order_in = found.schemas.iter().find(|s| s.name == "OrderIn").expect("schema");
        assert_eq!(order_in.fields.iter().map(|f| (f.name.as_str(), f.required)).collect::<Vec<_>>(), vec![("customer_id", true), ("total", true), ("note", false)]);
        assert!(found.schemas.iter().any(|s| s.name == "Order"), "a subclass of a model is a model");
        let t = types(&f, &found.schemas);
        let mut names: Vec<(&str, &str)> = t.aliases.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        names.sort();
        assert_eq!(names, vec![("AdminDep", "Depends(get_current_admin)"), ("CurrentAdmin", "Annotated[Admin, Depends(get_current_admin),]"), ("DbSession", "Annotated[AsyncSession, Depends(get_db)]"), ("PageSize", "Annotated[int, Query(ge=1)]")]);
        assert!(t.models.contains("Order") && t.enums.contains("OrderState") && !t.models.contains("OrderState"));
    }

    #[test]
    fn reads_tables_settings_env_and_commands() {
        let f = files(&[
            ("app/models.py", "from sqlalchemy import Column, Integer, String, ForeignKey, Numeric\nfrom sqlalchemy.orm import Mapped, mapped_column, relationship\n\nclass Customer(Base):\n    __tablename__ = \"customers\"\n    id = Column(Integer, primary_key=True)\n    email = Column(String(120), unique=True, nullable=False)\n\nclass Order(Base):\n    __tablename__ = \"orders\"\n    id: Mapped[int] = mapped_column(primary_key=True)\n    customer_id: Mapped[int] = mapped_column(ForeignKey(\"customers.id\"))\n    note: Mapped[str | None] = mapped_column(String(200))\n    customer = relationship(\"Customer\")\n"),
            ("app/config.py", "from pydantic_settings import BaseSettings, SettingsConfigDict\n\nclass Settings(BaseSettings):\n    model_config = SettingsConfigDict(env_prefix=\"SHOP_\")\n    database_url: str\n    debug: bool = False\n    region: str = Field(\"eu\", description=\"Where data lives\")\n"),
            ("app/mail.py", "import os\nHOST = os.getenv(\"SMTP_HOST\", \"localhost\")\nKEY = os.environ[\"SMTP_KEY\"]\n"),
            ("app/cli.py", "import typer\napp = typer.Typer()\n\n@app.command()\ndef seed_orders(count: int = typer.Option(10, help=\"How many\"), region: str = typer.Argument(...)):\n    \"\"\"Fill the database with sample orders.\"\"\"\n"),
            ("pyproject.toml", "[project.scripts]\nshop = \"app.cli:app\"\n"),
        ]);
        let mut found = Found::default();
        scan(&f, &mut found);
        let orders = found.tables.iter().find(|t| t.name == "orders").expect("orders");
        assert_eq!(orders.columns.iter().map(|c| (c.name.as_str(), c.primary, c.nullable, c.references.as_deref())).collect::<Vec<_>>(), vec![("id", true, false, None), ("customer_id", false, false, Some("customers.id")), ("note", false, true, None)]);
        let customers = found.tables.iter().find(|t| t.name == "customers").expect("customers");
        assert_eq!((customers.columns[1].kind.as_str(), customers.columns[1].unique, customers.columns[1].nullable), ("String(120)", true, false));
        let env: Vec<(&str, bool, Option<&str>)> = found.env.iter().map(|v| (v.name.as_str(), v.required, v.default.as_deref())).collect();
        assert!(env.contains(&("SHOP_DATABASE_URL", true, None)) && env.contains(&("SHOP_DEBUG", false, Some("False"))) && env.contains(&("SHOP_REGION", false, Some("\"eu\""))), "{env:?}");
        assert!(env.contains(&("SMTP_HOST", false, Some("\"localhost\""))) && env.contains(&("SMTP_KEY", true, None)), "{env:?}");
        let cmd = &found.cli[0];
        assert_eq!((cmd.name.as_str(), cmd.summary.as_deref()), ("shop seed-orders", Some("Fill the database with sample orders.")));
        assert_eq!(cmd.options.iter().map(|o| (o.name.as_str(), o.place.as_deref(), o.required)).collect::<Vec<_>>(), vec![("count", Some("--count"), false), ("region", Some("argument"), true)]);
    }
}
