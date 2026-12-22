//! Python: FastAPI routers and their prefixes, pydantic models, SQLAlchemy / SQLModel / Django tables, settings classes,
//! environment reads, and click, typer and argparse commands.

use super::text::*;
use super::Found;
use std::collections::{HashMap, HashSet};
use tl_core::reference::{ApiOp, CliCommand, Column, DbTable, EnvVar, Field, Schema};

const METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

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

struct Py<'a> {
    files: Vec<(&'a str, &'a str)>,
    modules: HashMap<String, &'a str>,
}

impl<'a> Py<'a> {
    /// The file a dotted module name means, allowing for a source folder above the package.
    fn file(&self, module: &str) -> Option<&'a str> {
        if let Some(f) = self.modules.get(module) {
            return Some(f);
        }
        let tail = format!(".{module}");
        self.modules.iter().filter(|(m, _)| m.ends_with(&tail)).map(|(_, f)| *f).min_by_key(|f| f.len())
    }
}

/// `alias -> (module, name)`; a plain `import a.b as c` has an empty name.
fn imports(text: &str) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    let mut lines = text.lines().peekable();
    while let Some(l) = lines.next() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("from ") {
            let Some((module, names)) = rest.split_once(" import ") else { continue };
            let mut names = names.trim().to_string();
            if names.starts_with('(') {
                while !names.contains(')') {
                    let Some(n) = lines.next() else { break };
                    names.push_str(n.trim());
                }
            }
            for n in names.trim_matches(['(', ')']).split(',') {
                let n = n.trim();
                if n.is_empty() {
                    continue;
                }
                let (name, alias) = n.split_once(" as ").map(|(a, b)| (a.trim(), b.trim())).unwrap_or((n, n));
                out.insert(alias.to_string(), (module.trim().to_string(), name.to_string()));
            }
        } else if let Some(rest) = t.strip_prefix("import ") {
            for n in rest.split(',') {
                let n = n.trim();
                let (module, alias) = n.split_once(" as ").map(|(a, b)| (a.trim(), b.trim())).unwrap_or((n, n.split('.').next().unwrap_or(n)));
                out.insert(alias.to_string(), (module.to_string(), String::new()));
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
struct Router {
    prefix: String,
    tags: Vec<String>,
    /// The router this one is included in, with the prefix the include adds.
    parent: Option<((String, String), String, Vec<String>)>,
}

/// A router included in another: the child, the parent as `file\0var`, the prefix and the tags the include adds.
type Include = ((String, String), String, String, Vec<String>);

fn list_strings(v: Option<String>) -> Vec<String> {
    v.map(|s| strings(&s)).unwrap_or_default()
}

pub fn scan(files: &[(String, String)], found: &mut Found) {
    let py: Vec<(&str, &str)> = files.iter().filter(|(p, _)| p.ends_with(".py")).map(|(p, t)| (p.as_str(), t.as_str())).collect();
    if py.is_empty() {
        return;
    }
    let ctx = Py { modules: py.iter().map(|(p, _)| (module_of(p), *p)).collect(), files: py.clone() };

    let mut schema_names: HashSet<String> = HashSet::new();
    let mut all: Vec<(&str, Class)> = Vec::new();
    for (path, text) in &ctx.files {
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

    let mut routers: HashMap<(String, String), Router> = HashMap::new();
    let mut pending: Vec<Include> = Vec::new();
    for (path, text) in &ctx.files {
        let imp = imports(text);
        for l in text.lines() {
            let t = l.trim();
            let var = ident(t);
            let after = t[var.len()..].trim_start();
            if !var.is_empty() && after.starts_with('=') && !after.starts_with("==") {
                let rhs = after[1..].trim_start();
                for ctor in ["APIRouter(", "FastAPI(", "fastapi.APIRouter(", "fastapi.FastAPI("] {
                    if rhs.starts_with(ctor) {
                        let parts = args(balanced(rhs, ctor.len() - 1));
                        routers.insert((path.to_string(), var.to_string()), Router { prefix: kwarg(&parts, "prefix").map(|p| unquote(&p)).unwrap_or_default(), tags: list_strings(kwarg(&parts, "tags")), parent: None });
                    }
                }
            }
        }
        for at in find_all(text, ".include_router(") {
            let owner = ident(text[..at].rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or(""));
            let parts = args(balanced(text, at + ".include_router".len()));
            let Some(target) = parts.first() else { continue };
            let prefix = kwarg(&parts, "prefix").map(|p| unquote(&p)).unwrap_or_default();
            if let Some(key) = resolve(&ctx, path, &imp, target) {
                pending.push((key, format!("{path}\u{0}{owner}"), prefix, list_strings(kwarg(&parts, "tags"))));
            }
        }
    }
    for (child, parent, prefix, tags) in pending {
        let (pf, pv) = parent.split_once('\u{0}').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
        let r = routers.entry(child).or_default();
        if r.parent.is_none() {
            r.parent = Some(((pf, pv), prefix, tags));
        }
    }
    let full = |key: &(String, String)| -> (String, Vec<String>) {
        let mut parts: Vec<String> = Vec::new();
        let mut tags: Vec<String> = Vec::new();
        let mut at = Some(key.clone());
        let mut hops = 0;
        while let Some(k) = at.take() {
            let Some(r) = routers.get(&k) else { break };
            parts.push(r.prefix.clone());
            tags.extend(r.tags.iter().cloned());
            if let Some((p, pre, more)) = &r.parent {
                parts.push(pre.clone());
                tags.extend(more.iter().cloned());
                at = Some(p.clone());
            }
            hops += 1;
            if hops > 8 {
                break;
            }
        }
        (parts.into_iter().rev().collect::<String>(), tags)
    };

    for (path, text) in &ctx.files {
        for (at, _) in text.match_indices('@') {
            let line_start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
            if !text[line_start..at].trim().is_empty() {
                continue;
            }
            let rest = &text[at + 1..];
            let var = ident(rest);
            let Some(m) = rest[var.len()..].strip_prefix('.') else { continue };
            let method = ident(m);
            if !METHODS.contains(&method) && method != "api_route" {
                continue;
            }
            let open = at + 1 + var.len() + 1 + method.len();
            if text.as_bytes().get(open) != Some(&b'(') {
                continue;
            }
            let key = (path.to_string(), var.to_string());
            if !routers.contains_key(&key) {
                continue;
            }
            let parts = args(balanced(text, open));
            let route = parts.first().filter(|p| !p.contains('=') || p.starts_with(['"', '\''])).map(|p| unquote(p)).or_else(|| kwarg(&parts, "path").map(|p| unquote(&p))).unwrap_or_default();
            let methods: Vec<String> = if method == "api_route" { list_strings(kwarg(&parts, "methods")).into_iter().map(|m| m.to_ascii_uppercase()).collect() } else { vec![method.to_ascii_uppercase()] };
            let (prefix, mut tags) = full(&key);
            tags.extend(list_strings(kwarg(&parts, "tags")));
            let Some(def_at) = text[open..].find("def ").map(|i| open + i) else { continue };
            let name = ident(&text[def_at + 4..]);
            let Some(sig_open) = text[def_at..].find('(').map(|i| def_at + i) else { continue };
            let sig = balanced(text, sig_open);
            let after_sig = &text[sig_open + sig.len() + 2..];
            let returns = after_sig.trim_start().strip_prefix("->").map(|r| r.split(':').next().unwrap_or("").trim().to_string()).filter(|r| !r.is_empty() && r != "None");
            let body_line = after_sig.split_once('\n').map(|(_, b)| b).unwrap_or("").trim_start();
            let doc = [("\"\"\"", "\"\"\""), ("'''", "'''")].iter().find_map(|(o, c)| body_line.strip_prefix(o).map(|b| b.split(c).next().unwrap_or("").lines().next().unwrap_or("").trim().to_string())).filter(|d| !d.is_empty());
            let full_path = format!("{prefix}{route}");
            let full_path = if full_path.is_empty() { "/".to_string() } else { full_path };
            let mut params = Vec::new();
            let mut body = None;
            let mut auth = Vec::new();
            for p in args(sig) {
                let p = p.trim();
                if p.is_empty() || p == "self" || p.starts_with('*') || p == "/" {
                    continue;
                }
                let pname = ident(p).to_string();
                let rest = p[pname.len()..].trim_start();
                let (kind, default) = match rest.strip_prefix(':') {
                    Some(r) => match split_default(r) {
                        Some((k, d)) => (k.trim().to_string(), Some(d.trim().to_string())),
                        None => (r.trim().to_string(), None),
                    },
                    None => (String::new(), rest.strip_prefix('=').map(|d| d.trim().to_string())),
                };
                let dep = default.as_deref().filter(|d| d.starts_with("Depends(") || d.starts_with("Security(")).map(String::from).or_else(|| kind.contains("Depends(").then(|| kind.clone()));
                if let Some(d) = dep {
                    let target = d.split_once("Depends(").or_else(|| d.split_once("Security(")).map(|(_, r)| ident(r.trim()).to_string()).unwrap_or_default();
                    let lower = format!("{target} {pname}").to_ascii_lowercase();
                    if ["user", "auth", "token", "current", "admin", "permission", "scope", "role"].iter().any(|w| lower.contains(w)) && !target.is_empty() {
                        auth.push(target);
                    }
                    continue;
                }
                if ["Request", "Response", "BackgroundTasks", "WebSocket", "Session", "AsyncSession"].iter().any(|k| kind.trim() == *k || kind.ends_with(&format!(".{k}"))) {
                    continue;
                }
                let kind = kind.strip_prefix("Annotated[").map(|k| k.split(',').next().unwrap_or(k).trim().to_string()).unwrap_or(kind);
                let base = kind.trim().trim_end_matches(" | None").trim_start_matches("Optional[").trim_end_matches(']').to_string();
                if schema_names.contains(&base) || default.as_deref().is_some_and(|d| d.starts_with("Body(")) {
                    if body.is_none() {
                        body = Some(base.clone());
                    }
                    continue;
                }
                let place = if full_path.contains(&format!("{{{pname}}}")) || default.as_deref().is_some_and(|d| d.starts_with("Path(")) {
                    "path"
                } else if default.as_deref().is_some_and(|d| d.starts_with("Header(")) {
                    "header"
                } else {
                    "query"
                };
                let (dflt, note, required) = match default.as_deref() {
                    Some(d) => field_default(d),
                    None => (None, None, !optional(&kind)),
                };
                params.push(Field { name: pname, kind: kind.trim().to_string(), required: required || place == "path", default: dflt.filter(|d| d != "None"), note, place: Some(place.into()) });
            }
            let summary = kwarg(&parts, "summary").map(|s| unquote(&s)).or(doc).or_else(|| Some(name.replace('_', " ")).filter(|s| !s.is_empty()).map(|s| {
                let mut c = s.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }));
            let response = kwarg(&parts, "response_model").or(returns).filter(|r| r != "None");
            for m in methods {
                found.api.push(ApiOp { method: m, path: full_path.clone(), summary: summary.clone(), params: params.clone(), body: body.clone(), response: response.clone(), tags: dedup(tags.clone()), auth: auth.clone(), file: path.to_string(), line: line_of(text, at) });
            }
            found.api_from.insert("FastAPI routers".into());
        }
        env_reads(path, text, found);
        cli(path, text, found, files);
    }
}

fn dedup(v: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in v {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// The router a reference in `path` means: a local variable, or a module's `router` through the imports.
fn resolve(ctx: &Py, path: &str, imp: &HashMap<String, (String, String)>, expr: &str) -> Option<(String, String)> {
    let expr = expr.trim();
    let (head, tail) = match expr.rsplit_once('.') {
        Some((h, t)) => (h, Some(t)),
        None => (expr, None),
    };
    match tail {
        None => {
            if let Some((module, name)) = imp.get(head) {
                let sub = if name.is_empty() { module.clone() } else { format!("{module}.{name}") };
                if let Some(f) = ctx.file(&sub).filter(|_| !name.is_empty()) {
                    return Some((f.to_string(), "router".into()));
                }
                return ctx.file(module).map(|f| (f.to_string(), if name.is_empty() { "router".into() } else { name.clone() }));
            }
            Some((path.to_string(), head.to_string()))
        }
        Some(var) => {
            let first = head.split('.').next().unwrap_or(head);
            let module = match imp.get(first) {
                Some((m, n)) if n.is_empty() => format!("{m}{}", &head[first.len()..]),
                Some((m, n)) => format!("{m}.{n}{}", &head[first.len()..]),
                None => head.to_string(),
            };
            ctx.file(&module).map(|f| (f.to_string(), var.to_string()))
        }
    }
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
    fn reads_a_fastapi_service() {
        let f = files(&[
            ("app/main.py", "from fastapi import FastAPI\nfrom app.orders.router import router as orders\nfrom app.api import customers\n\napp = FastAPI()\napp.include_router(orders, prefix=\"/orders\", tags=[\"orders\"])\napp.include_router(customers.router, prefix=\"/customers\")\n\n@app.get(\"/health\")\ndef health() -> dict:\n    return {}\n"),
            ("app/orders/router.py", "from fastapi import APIRouter, Depends, Query\nfrom app.orders.schemas import OrderIn, Order\nfrom app.auth import current_user\n\nrouter = APIRouter()\n\n@router.get(\"/{order_id}\", response_model=Order)\ndef read_order(order_id: int, user=Depends(current_user)):\n    \"\"\"Read one order.\"\"\"\n    return {}\n\n@router.post(\"\", status_code=201)\nasync def create_order(\n    payload: OrderIn,\n    notify: bool = Query(False, description=\"Email the customer\"),\n) -> Order:\n    return payload\n"),
            ("app/orders/schemas.py", "from pydantic import BaseModel, Field\n\nclass OrderIn(BaseModel):\n    customer_id: int\n    total: Decimal = Field(..., description=\"With two places\")\n    note: str | None = None\n\nclass Order(OrderIn):\n    id: int\n"),
            ("app/api/customers.py", "from fastapi import APIRouter\nrouter = APIRouter(prefix=\"/v1\")\n\n@router.get(\"/{customer_id}\")\ndef read_customer(customer_id: int):\n    pass\n"),
        ]);
        let mut found = Found::default();
        scan(&f, &mut found);
        let mut ops: Vec<(String, String)> = found.api.iter().map(|o| (o.method.clone(), o.path.clone())).collect();
        ops.sort();
        assert_eq!(ops, vec![("GET".into(), "/customers/v1/{customer_id}".into()), ("GET".into(), "/health".into()), ("GET".into(), "/orders/{order_id}".into()), ("POST".into(), "/orders".into())]);
        let read = found.api.iter().find(|o| o.path == "/orders/{order_id}").expect("read");
        assert_eq!((read.summary.as_deref(), read.response.as_deref(), read.auth.clone(), read.tags.clone()), (Some("Read one order."), Some("Order"), vec!["current_user".to_string()], vec!["orders".to_string()]));
        assert_eq!(read.params[0], Field { name: "order_id".into(), kind: "int".into(), required: true, place: Some("path".into()), ..Field::default() });
        let create = found.api.iter().find(|o| o.method == "POST").expect("create");
        assert_eq!((create.body.as_deref(), create.response.as_deref()), (Some("OrderIn"), Some("Order")));
        assert_eq!(create.params[0].name, "notify");
        assert_eq!((create.params[0].place.as_deref(), create.params[0].default.as_deref(), create.params[0].note.as_deref()), (Some("query"), Some("False"), Some("Email the customer")));
        let order_in = found.schemas.iter().find(|s| s.name == "OrderIn").expect("schema");
        assert_eq!(order_in.fields.iter().map(|f| (f.name.as_str(), f.required)).collect::<Vec<_>>(), vec![("customer_id", true), ("total", true), ("note", false)]);
        assert!(found.schemas.iter().any(|s| s.name == "Order"), "a subclass of a model is a model");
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
