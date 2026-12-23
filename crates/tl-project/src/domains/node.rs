//! Express, Fastify and Koa: routers, where they are mounted, and their routes. Also Node's data model (Prisma,
//! TypeORM, Drizzle), jobs and outside calls.

use super::python::guards;
use super::text::*;
use super::{dir_of, file_name, Found, Sources};
use std::collections::{BTreeMap, HashMap, HashSet};
use tl_core::domains::{CallKind, Endpoint, ExternalCall, Job, JobKind, Relation, RelationKind, Table};

pub(crate) const JS: &[&str] = &["js", "ts", "mjs", "cjs"];
const VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "del", "head", "options", "all"];
/// How code finds route files without naming them.
const FOUND_AT_RUN_TIME: &[&str] = &["readdirSync(", "readdir(", "glob(", "globSync(", "import.meta.glob", "autoload", "AutoLoad", "autoLoad", "import("];
/// Names a router usually has when a file only receives it: a Fastify plugin's instance, or `(app) => …`.
const GIVEN: &[&str] = &["app", "router", "fastify", "server", "instance", "api", "routes"];
const IMPLICIT: &str = "";
/// A router exported without a name: `export default Router().use(…)`.
const UNNAMED: &str = "default#";

#[derive(Clone, Debug)]
pub(crate) struct JsImport {
    pub module: String,
    /// `default`, `*` or the exported name.
    pub name: String,
}

#[derive(Clone, Debug, Default)]
struct Mount {
    parent: String,
    child: String,
    prefix: String,
    auth: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct Route {
    router: String,
    method: String,
    path: String,
    handler: String,
    auth: Vec<String>,
    line: u32,
}

#[derive(Default)]
struct JsFile {
    imports: HashMap<String, JsImport>,
    /// Router variables with the prefix they were made with (Koa's `new Router({ prefix })`).
    routers: Vec<(String, String)>,
    default_export: Option<String>,
    mounts: Vec<Mount>,
    routes: Vec<Route>,
    /// Guards given to a whole router: `router.use(requireAuth)`.
    guards: Vec<(String, String)>,
    /// A folder Fastify loads routes from, each sub-folder a prefix.
    autoload: Option<String>,
    /// `export { default as orders } from "./orders"`: what a barrel passes on, `*` for everything.
    passed_on: Vec<(String, JsImport)>,
}

fn method_of(verb: &str) -> String {
    match verb {
        "all" => "ANY".to_string(),
        "del" => "DELETE".to_string(),
        v => v.to_uppercase(),
    }
}

/// A module's statements that a formatter spread over several lines, each on one line.
fn import_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let t = line.trim();
        let open = |s: &str| s.contains('{') && !s.contains('}');
        if (t.starts_with("import ") || t.starts_with("export {") || t.starts_with("export type {") || (t.contains(" {") && ["const {", "let {", "var {"].iter().any(|d| t.starts_with(d)))) && open(t) {
            let mut whole = t.to_string();
            for more in lines.by_ref().take(200) {
                whole.push(' ');
                whole.push_str(more.trim());
                if more.contains('}') {
                    break;
                }
            }
            out.push(whole);
        } else {
            out.push(t.to_string());
        }
    }
    out
}

/// What a file exports from other modules, by the name it gives it.
pub(crate) fn passed_on(text: &str) -> Vec<(String, JsImport)> {
    let mut out = Vec::new();
    for line in import_lines(text) {
        let Some((what, module)) = line.strip_prefix("export ").and_then(|l| l.rsplit_once(" from ")).and_then(|(w, m)| Some((w.trim().to_string(), str_lit(m.trim_end_matches(';'))?))) else { continue };
        if what == "*" {
            out.push(("*".to_string(), JsImport { module, name: "*".to_string() }));
        } else if let Some(name) = what.strip_prefix("* as ") {
            out.push((name.trim().to_string(), JsImport { module, name: "*".to_string() }));
        } else {
            for part in what.trim_start_matches("type ").trim_matches(['{', '}', ' ']).split(',').map(str::trim).filter(|p| !p.is_empty()) {
                let (name, alias) = part.split_once(" as ").map(|(n, a)| (n.trim(), a.trim())).unwrap_or((part, part));
                out.push((alias.to_string(), JsImport { module: module.clone(), name: name.to_string() }));
            }
        }
    }
    out
}

/// `const PREFIX = "/v1"` across the files, without the names two files give different values.
pub(crate) fn path_consts<'a>(texts: impl Iterator<Item = &'a str>) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut clashing: Vec<String> = Vec::new();
    let mut joined: Vec<(&str, &str)> = Vec::new();
    for line in texts.flat_map(str::lines).filter(|l| l.contains("\"/") || l.contains("'/") || l.contains("`/") || l.contains("`${")) {
        let line = line.trim().trim_start_matches("export ").trim_start_matches("const ").trim_start_matches("let ").trim_start_matches("static ").trim_start_matches("readonly ");
        let name = ident(line);
        let Some(value) = line[name.len()..].split_once(['=', ':']).filter(|(between, _)| between.trim().is_empty() && !name.is_empty()).map(|(_, v)| v) else { continue };
        let value = value.trim().strip_prefix("string").map(|v| v.trim_start().trim_start_matches('=')).unwrap_or(value);
        let value = value.trim().trim_end_matches([';', ',']);
        if split_top(value, b'+').len() > 1 || value.starts_with('`') && value.contains("${") {
            joined.push((name, value));
            continue;
        }
        let Some(path) = str_lit(value).filter(|v| v.starts_with('/') && !v.contains([' ', '$'])) else { continue };
        match out.get(name) {
            Some(old) if *old != path => clashing.push(name.to_string()),
            _ => {
                out.insert(name.to_string(), path);
            }
        }
    }
    out.retain(|k, _| !clashing.contains(k));
    for _ in 0..4 {
        for (name, expr) in &joined {
            if !out.contains_key(*name) && !clashing.iter().any(|c| c == name)
                && let Some(path) = path_value(expr, &out).filter(|p| p.starts_with('/') && !p.contains('{'))
            {
                out.insert(name.to_string(), path);
            }
        }
    }
    out
}

/// A path as the code writes it: a literal, a template with constants in it, a constant, or pieces joined with `+`.
/// A constant nobody gives a value shows by its name.
pub(crate) fn path_value(expr: &str, consts: &HashMap<String, String>) -> Option<String> {
    let parts = split_top(expr, b'+');
    if parts.len() > 1 {
        return parts.iter().map(|p| path_value(p, consts)).collect();
    }
    let expr = expr.trim();
    let named = |e: &str| consts.get(last_ident(e)).cloned();
    let Some(lit) = str_lit(expr) else {
        return expr.chars().all(|c| is_ident(c) || c == '.').then(|| named(expr)).flatten();
    };
    if !expr.starts_with('`') || !lit.contains("${") {
        return Some(lit);
    }
    let mut out = String::new();
    let mut rest = lit.as_str();
    while let Some(open) = rest.find("${") {
        let (inner, end) = balanced(rest, open + 1)?;
        out.push_str(&rest[..open]);
        out.push_str(&named(inner).unwrap_or_else(|| format!("{{{}}}", last_ident(inner))));
        rest = &rest[end..];
    }
    out.push_str(rest);
    Some(out)
}

/// Calls of a method, with or without type arguments: `.get(` and `.get<{ Params: P }>(`, as (the dot, the bracket).
fn method_calls<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = (usize, usize)> + 'a {
    let dotted = format!(".{name}");
    text.match_indices('.').filter(move |(at, _)| text[*at..].starts_with(&dotted)).filter_map(move |(at, _)| {
        let after = at + 1 + name.len();
        match text.as_bytes().get(after)? {
            b'(' => Some((at, after)),
            b'<' => {
                let mut depth = 0;
                for (i, c) in clip(&text[after..], 2_000).char_indices() {
                    match c {
                        '<' => depth += 1,
                        '>' if text[..after + i].ends_with('=') => {}
                        '>' => depth -= 1,
                        ';' | '(' if depth == 0 => return None,
                        _ => {}
                    }
                    if depth == 0 {
                        return (text.as_bytes().get(after + i + 1) == Some(&b'(')).then_some((at, after + i + 1));
                    }
                }
                None
            }
            _ => None,
        }
    })
}

pub(crate) fn js_imports(text: &str) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    for line in import_lines(text) {
        let t = line.as_str();
        if let Some(rest) = t.strip_prefix("import ") {
            let Some((names, from)) = rest.rsplit_once(" from ") else { continue };
            let Some(module) = str_lit(from.trim_end_matches(';')) else { continue };
            let names = names.trim().trim_start_matches("type ");
            let (plain, braced) = match names.find('{') {
                Some(open) => (names[..open].trim().trim_end_matches(','), names[open + 1..].trim_end_matches('}')),
                None => (names, ""),
            };
            if let Some(star) = plain.strip_prefix("* as ") {
                out.insert(star.trim().to_string(), (module.clone(), "*".to_string()));
            } else if !plain.is_empty() {
                out.insert(plain.trim().to_string(), (module.clone(), "default".to_string()));
            }
            for part in braced.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                let part = part.trim_start_matches("type ");
                let (name, alias) = part.split_once(" as ").map(|(n, a)| (n.trim(), a.trim())).unwrap_or((part, part));
                out.insert(alias.to_string(), (module.clone(), name.to_string()));
            }
        } else if let Some(at) = t.find("require(") {
            let Some(module) = balanced(t, at + 7).and_then(|(inner, _)| str_lit(inner)) else { continue };
            let Some((left, _)) = t[..at].rsplit_once('=') else { continue };
            let left = left.trim().trim_start_matches("const ").trim_start_matches("let ").trim_start_matches("var ").trim();
            let member = t[at..].find(')').map(|close| t[at + close + 1..].trim_start()).and_then(|after| after.strip_prefix('.')).map(ident).filter(|m| !m.is_empty());
            if let Some(inner) = left.strip_prefix('{') {
                for part in inner.trim_end_matches('}').split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    let (name, alias) = part.split_once(':').map(|(n, a)| (n.trim(), a.trim())).unwrap_or((part, part));
                    out.insert(alias.to_string(), (module.clone(), name.to_string()));
                }
            } else if !left.is_empty() && left.chars().all(is_ident) {
                out.insert(left.to_string(), (module.clone(), member.map(String::from).unwrap_or_else(|| "default".to_string())));
            }
        }
    }
    out
}

/// The file a module path means from another file.
pub(crate) fn resolve_module(src: &Sources, from: &str, module: &str) -> Option<String> {
    let base = if let Some(rest) = module.strip_prefix("@/").or_else(|| module.strip_prefix("~/")) {
        let mut dir = dir_of(from);
        loop {
            let candidate = if dir.is_empty() { format!("src/{rest}") } else { format!("{dir}/src/{rest}") };
            if let Some(found) = with_ext(src, &candidate) {
                return Some(found);
            }
            if dir.is_empty() {
                return None;
            }
            dir = dir_of(dir);
        }
    } else if module.starts_with('.') {
        let mut parts: Vec<&str> = dir_of(from).split('/').filter(|p| !p.is_empty()).collect();
        for seg in module.split('/') {
            match seg {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        parts.join("/")
    } else {
        return None;
    };
    with_ext(src, &base)
}

fn with_ext(src: &Sources, base: &str) -> Option<String> {
    let stripped = base.strip_suffix(".js").unwrap_or(base);
    [base.to_string()]
        .into_iter()
        .chain(JS.iter().map(|e| format!("{stripped}.{e}")))
        .chain(JS.iter().map(|e| format!("{base}/index.{e}")))
        .find(|c| src.get(c).is_some())
}

fn is_router_call(callee: &str) -> bool {
    let c = callee.trim().trim_start_matches("await ").trim_start_matches("new ").trim();
    ["express()", "Router(", "fastify(", "Fastify(", "Koa(", "Hono(", "KoaRouter("].iter().any(|k| c.starts_with(k))
        || c.contains(".Router(")
        || ["express", "fastify", "koa"].iter().any(|m| c.starts_with(&format!("require('{m}')(")) || c.starts_with(&format!("require(\"{m}\")(")))
}

/// Handlers and middleware of a route call, by name: the last is the handler, guard-like ones before it are auth.
fn handlers(args: &[&str]) -> (String, Vec<String>) {
    let name = |a: &str| {
        let a = a.trim();
        let head = a.split('(').next().unwrap_or(a).trim();
        (head.chars().all(|c| is_ident(c) || c == '.') && !head.is_empty() && !["async", "function"].contains(&head)).then(|| head.to_string())
    };
    let args: Vec<&str> = args.iter().flat_map(|a| match a.trim().strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
        Some(list) => split_top(list, b','),
        None => vec![*a],
    }).collect();
    let handler = args.last().and_then(|a| name(a)).unwrap_or_default();
    let mut auth: Vec<String> = Vec::new();
    for a in args.iter().take(args.len().saturating_sub(1)) {
        let given = match a.trim().strip_prefix('{') {
            Some(options) => hooks(options.trim_end_matches('}')),
            None => name(a).into_iter().collect(),
        };
        for n in given.into_iter().filter(|n| guards(last_ident(n)) || guards(n)) {
            if !auth.contains(&n) {
                auth.push(n);
            }
        }
    }
    (handler, auth)
}

/// What Fastify runs before a handler, from its options: `preHandler: [app.authenticate]`.
fn hooks(options: &str) -> Vec<String> {
    let listed = ["onRequest", "preValidation", "preHandler"].iter().filter_map(|k| prop(options, k));
    listed.flat_map(|v| split_top(v.trim_start_matches('[').trim_end_matches(']'), b',').into_iter().map(|p| p.split('(').next().unwrap_or(p).trim().to_string())).filter(|n| guards(last_ident(n))).collect()
}

/// The variable a chain of calls hangs on, however its lines are broken: `app` in `app\n  .get(…)\n  .get(`.
fn chained_on(text: &str, at: usize) -> Option<String> {
    let mut end = text[..at].trim_end().len();
    for _ in 0..400 {
        let head = &text[..end];
        if !head.ends_with(')') {
            let name = last_ident_before(head);
            return (!name.is_empty()).then(|| name.to_string());
        }
        // Back over one `.verb(…)`: the opening bracket whose match ends here.
        let mut open = None;
        for (i, _) in head.match_indices('(').rev().take(4_000) {
            if balanced(text, i).is_some_and(|(_, close)| close == end) {
                open = Some(i);
                break;
            }
        }
        let before = text[..open?].trim_end();
        let method = last_ident_before(before);
        end = before[..before.len() - method.len()].trim_end().strip_suffix('.')?.trim_end().len();
    }
    None
}

fn last_ident_before(head: &str) -> &str {
    let start = head.char_indices().rev().take_while(|(_, c)| is_ident(*c)).last().map(|(i, _)| i).unwrap_or(head.len());
    &head[start..]
}

fn parse(text: &str, consts: &HashMap<String, String>) -> JsFile {
    let mut file = JsFile { imports: js_imports(text).into_iter().map(|(k, (module, name))| (k, JsImport { module, name })).collect(), passed_on: passed_on(text), ..JsFile::default() };
    let own = path_consts(std::iter::once(text));
    let mut consts = consts.clone();
    consts.extend(own);
    let consts = &consts;
    let quoted = Quoted::of(text);
    let starts = line_starts(text);
    for line in text.lines() {
        let t = line.trim();
        let decl = t.trim_start_matches("export ").trim_start_matches("const ").trim_start_matches("let ").trim_start_matches("var ");
        if let Some((left, right)) = decl.split_once('=').filter(|(l, r)| !r.starts_with(['=', '>']) && l.trim().chars().all(|c| is_ident(c) || c == ':' || c == ' ' || c == '.'))
            && is_router_call(right)
        {
            let name = ident(left.trim()).to_string();
            let prefix = right.find("prefix").and_then(|i| right[i + 6..].split_once(':')).and_then(|(_, v)| path_value(split_top(v.split('}').next().unwrap_or(v), b',').first()?, consts)).unwrap_or_default();
            if !name.is_empty() && name != "module" {
                file.routers.push((name, prefix));
            }
        }
        if let Some(rest) = t.strip_prefix("module.exports").map(|r| r.trim_start()).and_then(|r| r.strip_prefix('=')).or_else(|| t.strip_prefix("export default ")) {
            let name = ident(rest.trim());
            if !name.is_empty() && rest.trim().trim_end_matches(';') == name {
                file.default_export = Some(name.to_string());
            } else if is_router_call(rest) {
                file.routers.push((UNNAMED.to_string(), String::new()));
                file.default_export = Some(UNNAMED.to_string());
            }
        }
    }
    let known = |name: &str, file: &JsFile| file.routers.iter().any(|(r, _)| r == name) || (GIVEN.contains(&name) && !file.imports.contains_key(name));
    for verb in VERBS {
        for (at, open) in method_calls(text, verb).filter(|(at, _)| !quoted.holds(*at)) {
            let target = name_before(text, at);
            let Some((inner, _)) = balanced(text, open) else { continue };
            let args = split_top(inner, b',');
            if text[..at].trim_end().ends_with(')')
                && let Some((router, path)) = chain_route(text, at, consts)
            {
                if known(&router, &file) {
                    let (handler, auth) = handlers(&args);
                    file.routes.push(Route { router, method: method_of(verb), path, handler, auth, line: line_at(&starts, at) });
                }
                continue;
            }
            let chained = if target.is_empty() { chained_on(text, at) } else { None };
            let router = chained.as_deref().unwrap_or(last_ident(target));
            if !known(router, &file) || target.contains("this.") && !file.routers.iter().any(|(r, _)| r == router) {
                continue;
            }
            // Koa lets a route have a name before its path.
            let named = args.len() > 2 && args.first().and_then(|a| str_lit(a)).is_some_and(|n| !n.starts_with('/')) && args.get(1).and_then(|a| str_lit(a)).is_some_and(|p| p.starts_with('/'));
            let args = if named { &args[1..] } else { &args[..] };
            let Some(path) = args.first().and_then(|a| path_value(a, consts)) else { continue };
            if args.len() < 2 || !(path.is_empty() || path.starts_with(['/', '*', '{'])) {
                continue;
            }
            let (handler, auth) = handlers(&args[1..]);
            file.routes.push(Route { router: router.to_string(), method: method_of(verb), path, handler, auth, line: line_at(&starts, at) });
        }
    }
    for (at, _) in text.match_indices(".route(") {
        let router = last_ident(name_before(text, at));
        let Some((inner, _)) = balanced(text, at + 6) else { continue };
        if !known(router, &file) {
            continue;
        }
        let args = split_top(inner, b',');
        if let Some(object) = inner.trim().strip_prefix('{').map(|o| o.trim_end_matches('}')) {
            let Some(path) = prop(object, "url").or_else(|| prop(object, "path")).and_then(|p| path_value(p, consts)) else { continue };
            let methods = prop(object, "method").map(strings).unwrap_or_default();
            let handler = prop(object, "handler").map(|h| h.split('(').next().unwrap_or(h).trim().to_string()).filter(|h| h.chars().all(|c| is_ident(c) || c == '.')).unwrap_or_default();
            let auth = hooks(object);
            for m in methods {
                file.routes.push(Route { router: router.to_string(), method: m.to_uppercase(), path: path.clone(), handler: handler.clone(), auth: auth.clone(), line: line_at(&starts, at) });
            }
        } else if args.len() == 2
            && let Some(prefix) = str_lit(args[0])
        {
            file.mounts.push(Mount { parent: router.to_string(), child: args[1].to_string(), prefix, auth: Vec::new() });
        }
    }
    for marker in [".use(", ".register("] {
        for (at, _) in text.match_indices(marker) {
            let chained = chain_base(text, at);
            let direct = last_ident(name_before(text, at));
            let parent = chained.as_deref().unwrap_or(if direct.is_empty() { last_ident(text[..at].trim_end()) } else { direct });
            let Some((inner, _)) = balanced(text, at + marker.len() - 1) else { continue };
            if !known(parent, &file) {
                continue;
            }
            let args = split_top(inner, b',');
            if marker == ".register(" {
                let Some(first) = args.first() else { continue };
                let options = args.get(1).copied().unwrap_or_default();
                if first.to_lowercase().contains("autoload") {
                    file.autoload = prop(options.trim_start_matches('{').trim_end_matches('}'), "dir").and_then(|d| strings(d).into_iter().last());
                    continue;
                }
                let prefix = prop(options.trim_start_matches('{').trim_end_matches('}'), "prefix").and_then(|p| path_value(p, consts)).unwrap_or_default();
                file.mounts.push(Mount { parent: parent.to_string(), child: first.to_string(), prefix, auth: Vec::new() });
                continue;
            }
            let (prefix, rest) = match args.first().and_then(|a| path_value(a, consts)) {
                Some(p) => (p, &args[1..]),
                None => (String::new(), &args[..]),
            };
            // Plain names may be a router or middleware; the last one is what gets mounted.
            let mut auth: Vec<String> = Vec::new();
            let mut named: Vec<String> = Vec::new();
            let mut mounted: Vec<(String, String)> = Vec::new();
            for a in rest {
                let a = a.trim();
                if let Some(inner) = a.strip_prefix("mount(").map(|m| m.trim_end_matches(')')) {
                    let parts = split_top(inner, b',');
                    if let (Some(p), Some(c)) = (parts.first().and_then(|p| str_lit(p)), parts.get(1)) {
                        mounted.push((c.to_string(), p));
                    }
                    continue;
                }
                let name = a.strip_suffix(".routes()").or_else(|| a.strip_suffix(".allowedMethods()").map(|_| "")).unwrap_or(a);
                let head = name.split('(').next().unwrap_or(name).trim();
                if name.is_empty() || !head.chars().all(|c| is_ident(c) || c == '.') {
                    continue;
                }
                // `makeReports(options)` may be a function that returns a router.
                let made = name != head && file.imports.get(head).is_some_and(|i| i.module.starts_with(['.', '@', '~'])) && !guards(last_ident(head));
                if name.starts_with("require(") || name == head {
                    named.push(name.to_string());
                } else if made {
                    named.push(head.to_string());
                } else if guards(last_ident(head)) && !auth.contains(&head.to_string()) {
                    auth.push(head.to_string());
                }
            }
            let child = named.pop();
            for n in named {
                if guards(last_ident(&n)) && !auth.contains(&n) {
                    auth.push(n);
                }
            }
            if prefix.is_empty() {
                for a in auth.iter().chain(child.iter().filter(|c| guards(last_ident(c)))) {
                    file.guards.push((parent.to_string(), a.clone()));
                }
            }
            for (child, extra) in child.into_iter().map(|c| (c, String::new())).chain(mounted) {
                file.mounts.push(Mount { parent: parent.to_string(), child, prefix: format!("{prefix}{extra}"), auth: auth.clone() });
            }
        }
    }
    file.routes.sort_by_key(|r| r.line);
    file
}

/// The router a chained `.use(` adds to: `const api = Router()\n  .use(a)\n  .use(b)`.
fn chain_base(text: &str, at: usize) -> Option<String> {
    if !text[..at].trim_end().ends_with(')') {
        return None;
    }
    let start = text[..at].rfind(';').map(|i| i + 1).max(text[..at].rfind("\n\n").map(|i| i + 2)).unwrap_or(0);
    let statement = text[start..at].trim_start();
    if statement.starts_with("export default ") || statement.starts_with("module.exports") {
        return Some(UNNAMED.to_string());
    }
    let decl = statement.trim_start_matches("export ").trim_start_matches("const ").trim_start_matches("let ").trim_start_matches("var ");
    let name = ident(decl);
    (!name.is_empty() && decl[name.len()..].trim_start().starts_with(['=', '.', '\n'])).then(|| name.to_string())
}

/// `router.route('/x').get(a).post(b)`: the router and path a chained verb belongs to.
fn chain_route(text: &str, at: usize, consts: &HashMap<String, String>) -> Option<(String, String)> {
    let head = &text[..at];
    let start = head.rfind(".route(")?;
    let (inner, mut end) = balanced(text, start + 6)?;
    // Every call between the `.route(…)` and here has to be chained on it.
    while let Some(call) = text[end..at].trim_start().strip_prefix('.') {
        let open = at - call.len() + ident(call).len();
        end = balanced(text, open)?.1;
    }
    if !text[end..at].trim().is_empty() {
        return None;
    }
    let path = path_value(split_top(inner, b',').first()?, consts)?;
    Some((chained_on(text, start)?, path))
}

type Node = (String, String);

struct Graph<'a> {
    src: &'a Sources,
    parsed: &'a BTreeMap<String, JsFile>,
    edges: HashMap<Node, Vec<(Node, &'a Mount)>>,
}

impl Graph<'_> {
    fn node(&self, file: &str, expr: &str, depth: u8) -> Option<Node> {
        if depth > 5 {
            return None;
        }
        let parsed = self.parsed.get(file)?;
        let expr = expr.trim();
        if let Some(module) = expr.strip_prefix("require(").and_then(|r| str_lit(r.trim_end_matches(')'))) {
            let target = resolve_module(self.src, file, &module)?;
            return self.exported(&target, "default", depth + 1);
        }
        if parsed.routers.iter().any(|(r, _)| r == expr) {
            return Some((file.to_string(), expr.to_string()));
        }
        let name = ident(expr);
        if parsed.routers.iter().any(|(r, _)| r == name) {
            return Some((file.to_string(), name.to_string()));
        }
        if let Some(import) = parsed.imports.get(name) {
            let target = resolve_module(self.src, file, &import.module)?;
            let wanted = expr.strip_prefix(name).and_then(|r| r.strip_prefix('.')).map(ident).filter(|m| !m.is_empty() && import.name == "*").unwrap_or(&import.name);
            return self.exported(&target, wanted, depth + 1);
        }
        (GIVEN.contains(&name)).then(|| (file.to_string(), IMPLICIT.to_string()))
    }

    /// What a file exports under a name: one of its routers, or the routes it hangs on a router it is given.
    fn exported(&self, file: &str, name: &str, depth: u8) -> Option<Node> {
        let parsed = self.parsed.get(file)?;
        let local = if name == "default" || name == "*" { parsed.default_export.clone() } else { Some(name.to_string()) };
        if let Some(l) = &local {
            if parsed.routers.iter().any(|(r, _)| r == l) {
                return Some((file.to_string(), l.clone()));
            }
            if parsed.imports.contains_key(l) {
                return self.node(file, l, depth + 1);
            }
        }
        for (given, from) in parsed.passed_on.iter().filter(|(given, _)| (given == name || given == "*") && name != "*" && depth < 5) {
            let Some(target) = resolve_module(self.src, file, &from.module) else { continue };
            let wanted = if given == "*" { name } else { &from.name };
            if given != "*" || self.parsed.get(&target).is_some_and(|t| t.routers.iter().any(|(r, _)| r == wanted) || t.passed_on.iter().any(|(g, _)| g == wanted || g == "*")) {
                return self.exported(&target, wanted, depth + 1);
            }
        }
        match parsed.routers.as_slice() {
            [(only, _)] if !parsed.routes.iter().any(|r| r.router != *only) => Some((file.to_string(), only.clone())),
            _ => Some((file.to_string(), IMPLICIT.to_string())),
        }
    }

    fn own_prefix(&self, node: &Node) -> String {
        self.parsed.get(&node.0).and_then(|f| f.routers.iter().find(|(r, _)| *r == node.1)).map(|(_, p)| p.clone()).unwrap_or_default()
    }

    fn chains(&self, node: &Node, seen: &mut Vec<Node>) -> Vec<(String, Vec<String>)> {
        let Some(edges) = self.edges.get(node).filter(|_| !seen.contains(node)) else { return vec![(String::new(), Vec::new())] };
        seen.push(node.clone());
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for (parent, mount) in edges {
            for (above, auth) in self.chains(parent, seen) {
                let chain = (format!("{above}{}{}", self.own_prefix(parent), mount.prefix), [auth, mount.auth.clone()].concat());
                if !out.contains(&chain) && out.len() < 6 {
                    out.push(chain);
                }
            }
        }
        seen.pop();
        out
    }
}

fn routes(src: &Sources, out: &mut Found) {
    let mut parsed: BTreeMap<String, JsFile> = BTreeMap::new();
    let consts = path_consts(src.of(JS).filter(|(rel, _)| !super::is_test(rel)).map(|(_, text)| text));
    for (rel, text) in src.of(JS) {
        let routed = VERBS.iter().any(|v| text.contains(&format!(".{v}(")) || text.contains(&format!(".{v}<"))) || [".use(", ".register(", ".route(", "Router("].iter().any(|m| text.contains(m));
        let barrel = text.contains("export ") && text.contains(" from ");
        if super::is_test(rel) || !(routed || barrel) {
            continue;
        }
        parsed.insert(rel.to_string(), parse(text, &consts));
    }
    let mut graph = Graph { src, parsed: &parsed, edges: HashMap::new() };
    let mut edges: HashMap<Node, Vec<(Node, &Mount)>> = HashMap::new();
    for (rel, file) in &parsed {
        for mount in &file.mounts {
            let (Some(child), Some(parent)) = (graph.node(rel, &mount.child, 0), graph.node(rel, &mount.parent, 0)) else { continue };
            if child != parent {
                edges.entry(child).or_default().push((parent, mount));
            }
        }
    }
    graph.edges = edges;
    let autoload: Vec<String> = parsed.iter().filter_map(|(rel, f)| f.autoload.as_ref().map(|dir| if dir_of(rel).is_empty() { dir.trim_matches('/').to_string() } else { format!("{}/{}", dir_of(rel), dir.trim_matches('/')) })).collect();
    // A file that makes its own router and that nothing imports serves nothing, unless files are found at run time.
    let by_name = !src.of(JS).any(|(rel, text)| !super::is_test(rel) && FOUND_AT_RUN_TIME.iter().any(|m| text.contains(m)));
    let mut imported: HashSet<String> = HashSet::new();
    for (rel, text) in src.of(JS).filter(|(rel, _)| by_name && !super::is_test(rel)) {
        for marker in ["from ", "require(", "import "] {
            imported.extend(text.match_indices(marker).filter_map(|(at, _)| str_lit(clip(&text[at + marker.len()..], 300))).filter_map(|m| resolve_module(src, rel, &m)));
        }
    }
    let listens = parsed.values().any(|f| f.routers.iter().any(|(r, _)| r == "app" || r == "server"));
    for (rel, file) in &parsed {
        if file.routes.is_empty() {
            continue;
        }
        let router_only = src.get(rel).is_some_and(|t| t.contains("Router(") && !t.contains(".listen(") && !["express()", "fastify(", "Fastify(", "new Koa(", "new Hono("].iter().any(|m| t.contains(m)));
        if by_name && listens && router_only && !imported.contains(rel) && !graph.edges.keys().any(|(f, _)| f == rel) {
            continue;
        }
        let text = src.get(rel).unwrap_or_default();
        out.frameworks.insert(if text.contains("fastify") || text.contains("Fastify") { "Fastify" } else if text.contains("koa") || text.contains("Koa") { "Koa" } else if text.contains("hono") { "Hono" } else { "Express" });
        for route in &file.routes {
            let declared = file.routers.iter().any(|(r, _)| *r == route.router);
            let node: Node = (rel.clone(), if declared { route.router.clone() } else { IMPLICIT.to_string() });
            let mut chains = graph.chains(&node, &mut Vec::new());
            if !declared && !graph.edges.contains_key(&node)
                && let Some(root) = autoload.iter().find(|root| rel.starts_with(&format!("{root}/")))
            {
                chains = vec![(format!("/{}", dir_of(&rel[root.len() + 1..])).trim_end_matches('/').to_string(), Vec::new())];
            }
            let own = graph.own_prefix(&node);
            for (prefix, above) in chains {
                let mut auth = above;
                for a in file.guards.iter().filter(|(r, a)| *r == route.router && graph.node(rel, a, 0).is_none()).map(|(_, a)| a).chain(&route.auth) {
                    if !auth.contains(a) {
                        auth.push(a.clone());
                    }
                }
                out.endpoints.push(Endpoint { method: route.method.clone(), path: join(&format!("{prefix}{own}"), &route.path), file: rel.clone(), line: route.line, handler: route.handler.clone(), auth, ..Endpoint::default() });
            }
        }
    }
}

fn prisma(src: &Sources, out: &mut Found) {
    for (rel, text) in src.of(&["prisma"]) {
        let lines: Vec<&str> = text.lines().collect();
        let models: Vec<&str> = lines.iter().filter_map(|l| l.trim().strip_prefix("model ")).map(ident).collect();
        let mut i = 0;
        while i < lines.len() {
            let Some(name) = lines[i].trim().strip_prefix("model ").map(ident).filter(|n| !n.is_empty()) else {
                i += 1;
                continue;
            };
            let start = i;
            let mut table = Table { name: name.to_string(), entity: name.to_string(), file: rel.to_string(), line: start as u32 + 1, ..Table::default() };
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with('}') {
                let t = lines[i].trim();
                i += 1;
                if let Some(mapped) = t.strip_prefix("@@map(").and_then(str_lit) {
                    table.name = mapped;
                }
                let mut words = t.split_whitespace();
                let (Some(_), Some(kind)) = (words.next(), words.next()) else { continue };
                if t.starts_with("//") || t.starts_with("@@") {
                    continue;
                }
                let base = kind.trim_end_matches(['?', ']', '[']);
                if models.contains(&base) {
                    let relation = if kind.ends_with("[]") { RelationKind::HasMany } else if t.contains("fields:") { RelationKind::BelongsTo } else { RelationKind::HasOne };
                    if !table.relations.iter().any(|r| r.to == base) {
                        table.relations.push(Relation { to: base.to_string(), kind: relation });
                    }
                } else {
                    table.columns += 1;
                }
            }
            out.frameworks.insert("Prisma");
            out.tables.push(table);
        }
    }
}

fn typeorm(rel: &str, text: &str, out: &mut Found) {
    let starts = line_starts(text);
    for at in words(text, "@Entity(") {
        let Some((inner, end)) = balanced(text, at + 7) else { continue };
        let Some(class_at) = text[end..].find("class ").map(|i| end + i + 6) else { continue };
        let entity = ident(&text[class_at..]);
        let Some(open) = text[class_at..].find('{').map(|i| class_at + i) else { continue };
        let Some((body, _)) = balanced(text, open) else { continue };
        let named = str_lit(inner).or_else(|| inner.trim().strip_prefix('{').and_then(|o| prop(o.trim_end_matches('}'), "name")).and_then(str_lit));
        let mut relations = Vec::new();
        for (marker, kind) in [("@ManyToOne(", RelationKind::BelongsTo), ("@OneToMany(", RelationKind::HasMany), ("@OneToOne(", RelationKind::HasOne), ("@ManyToMany(", RelationKind::ManyToMany)] {
            for (i, _) in body.match_indices(marker) {
                let Some((args, _)) = balanced(body, i + marker.len() - 1) else { continue };
                let first = split_top(args, b',').into_iter().next().unwrap_or_default();
                let written = str_lit(first);
                let target = written.as_deref().unwrap_or_else(|| first.split("=>").nth(1).map(|t| ident(t.trim())).unwrap_or_default());
                if camel(target) && !relations.iter().any(|r: &Relation| r.to == target) {
                    relations.push(Relation { to: target.to_string(), kind });
                }
            }
        }
        let columns = ["@Column(", "@PrimaryGeneratedColumn(", "@PrimaryColumn(", "@CreateDateColumn(", "@UpdateDateColumn(", "@DeleteDateColumn("].iter().map(|m| body.matches(m).count()).sum::<usize>();
        out.frameworks.insert("TypeORM");
        out.tables.push(Table { name: named.unwrap_or_else(|| snake(entity)), entity: entity.to_string(), file: rel.to_string(), line: line_at(&starts, class_at), columns: columns as u32, relations });
    }
}

fn drizzle(rel: &str, text: &str, out: &mut Found) {
    let starts = line_starts(text);
    let mut markers: Vec<String> = ["pgTable(", "mysqlTable(", "sqliteTable("].map(String::from).to_vec();
    for (made, call) in [("pgSchema(", ".table("), ("mysqlSchema(", ".table("), ("pgTableCreator(", "("), ("mysqlTableCreator(", "("), ("sqliteTableCreator(", "(")] {
        for at in words(text, made) {
            let name = text[..at].trim_end().strip_suffix('=').map(|l| last_ident_before(l.trim_end())).unwrap_or_default();
            if !name.is_empty() {
                markers.push(format!("{name}{call}"));
            }
        }
    }
    for marker in &markers {
        for at in words(text, marker) {
            let Some((inner, _)) = balanced(text, at + marker.len() - 1) else { continue };
            let args = split_top(inner, b',');
            let line_start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
            let var = ident(text[line_start..at].trim_start().trim_start_matches("export ").trim_start_matches("const "));
            let (Some(name), false) = (args.first().and_then(|a| str_lit(a)), var.is_empty()) else { continue };
            let columns = args.get(1).map(|o| split_top(o.trim().trim_start_matches('{').trim_end_matches('}'), b',').len()).unwrap_or(0);
            let mut relations = Vec::new();
            for (i, _) in inner.match_indices(".references(") {
                let target = inner[i..].split("=>").nth(1).map(|t| ident(t.trim())).unwrap_or_default();
                if !target.is_empty() && !relations.iter().any(|r: &Relation| r.to == target) {
                    relations.push(Relation { to: target.to_string(), kind: RelationKind::BelongsTo });
                }
            }
            out.frameworks.insert("Drizzle");
            out.tables.push(Table { name, entity: var.to_string(), file: rel.to_string(), line: line_at(&starts, at), columns: columns as u32, relations });
        }
    }
}

const JOB_MARKS: &[(&str, JobKind)] = &[
    ("@Cron(", JobKind::Cron),
    ("@Interval(", JobKind::Cron),
    ("cron.schedule(", JobKind::Cron),
    ("new CronJob(", JobKind::Cron),
    ("@Processor(", JobKind::Consumer),
    ("@MessagePattern(", JobKind::Consumer),
    ("@EventPattern(", JobKind::Consumer),
    ("@OnEvent(", JobKind::Consumer),
    ("@SqsMessageHandler(", JobKind::Consumer),
    ("new Worker(", JobKind::Consumer),
    (".consume(", JobKind::Consumer),
    ("agenda.define(", JobKind::Task),
];

fn jobs_and_calls(rel: &str, text: &str, out: &mut Found) {
    let stem = file_name(rel).split('.').next().unwrap_or_default().to_string();
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("//") || t.starts_with("import ") || t.starts_with('*') {
            continue;
        }
        let at = n as u32 + 1;
        for (marker, kind) in JOB_MARKS {
            let Some(i) = t.find(marker) else { continue };
            let first = strings(&t[i..]).into_iter().next();
            let below = text.lines().skip(n + 1).take(4).find_map(|l| {
                let l = l.trim().trim_start_matches("async ").trim_start_matches("public ").trim_start_matches("private ");
                let name = ident(l);
                (!name.is_empty() && l[name.len()..].trim_start().starts_with('(') && !l.starts_with('@')).then(|| name.to_string())
            });
            let (name, schedule) = match kind {
                JobKind::Cron => (below.unwrap_or_else(|| stem.clone()), first),
                _ => (first.clone().unwrap_or_else(|| below.unwrap_or_else(|| stem.clone())), first),
            };
            if *marker == ".consume(" && schedule.is_none() {
                continue;
            }
            out.jobs.push(Job { name, kind: *kind, schedule, file: rel.to_string(), line: at });
        }
        for (marker, via, kind) in [("axios.", "axios", CallKind::Http), ("axios(", "axios", CallKind::Http), ("got(", "got", CallKind::Http), ("got.", "got", CallKind::Http), ("superagent.", "superagent", CallKind::Http), ("httpService.", "HttpService", CallKind::Http), ("new SQSClient(", "aws sqs", CallKind::Queue), ("new SNSClient(", "aws sns", CallKind::Queue), (".producer(", "kafka", CallKind::Queue), ("amqp.connect(", "rabbitmq", CallKind::Queue)] {
            if let Some(i) = t.find(marker)
                && !t[..i].ends_with(|c: char| is_ident(c))
            {
                out.call(ExternalCall { kind, via: via.to_string(), target: host_in(t), file: rel.to_string(), line: at });
            }
        }
        if let Some(i) = t.find("fetch(")
            && !t[..i].ends_with(|c: char| is_ident(c) || c == '.')
            && let Some(host) = host_in(&t[i..])
        {
            out.call(ExternalCall { kind: CallKind::Http, via: "fetch".to_string(), target: Some(host), file: rel.to_string(), line: at });
        }
    }
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    routes(src, out);
    prisma(src, out);
    for (rel, text) in src.of(JS) {
        if super::is_test(rel) {
            continue;
        }
        if text.contains("@Entity(") {
            typeorm(rel, text, out);
        }
        if text.contains("Table(") {
            drizzle(rel, text, out);
        }
        jobs_and_calls(rel, text, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;
    use tl_core::domains::{JobKind, Relation, RelationKind};

    const PKG: (&str, &str) = ("package.json", r#"{"dependencies":{"express":"4","fastify":"5","koa":"2","@prisma/client":"5","typeorm":"0.3"}}"#);

    fn rows(files: &[(&str, &str)]) -> Vec<String> {
        let mut rows: Vec<String> = scan(files).endpoints.into_iter().map(|e| format!("{} {} {}:{} {} [{}]", e.method, e.path, e.file, e.line, e.handler, e.auth.join(","))).collect();
        rows.sort();
        rows
    }

    #[test]
    fn express_routers_mounted_under_prefixes() {
        let files = [
            PKG,
            ("src/app.js", "const express = require('express');\nconst usersRouter = require('./routes/users');\nconst { ordersRouter } = require('./routes/orders');\nconst app = express();\napp.use('/api/users', requireAuth, usersRouter);\napp.use('/api', ordersRouter);\napp.get('/health', (req, res) => res.send('ok'));\nmodule.exports = app;\n"),
            ("src/routes/users.js", "const router = require('express').Router();\nconst ctrl = require('../controllers/users');\n\nrouter.get('/', ctrl.list);\nrouter.post('/', validate(schema), ctrl.create);\nrouter.route('/:id')\n  .get(ctrl.show)\n  .delete(isAdmin, ctrl.remove);\n\nmodule.exports = router;\n"),
            ("src/routes/orders.js", "const { Router } = require('express');\nconst ordersRouter = Router();\nconst items = Router({ mergeParams: true });\nordersRouter.use('/orders/:orderId/items', items);\nitems.get('/', listItems);\nordersRouter.get('/orders', listOrders);\nmodule.exports = { ordersRouter };\n"),
            ("src/client.js", "const axios = require('axios');\nexports.load = () => axios.get('https://api.partner.example/v2/things');\nconst cache = new Map(); cache.get('/not-a-route', 1);\n"),
        ];
        assert_eq!(
            rows(&files),
            vec![
                "DELETE /api/users/:id src/routes/users.js:8 ctrl.remove [requireAuth,isAdmin]",
                "GET /api/orders src/routes/orders.js:6 listOrders []",
                "GET /api/orders/:orderId/items/ src/routes/orders.js:5 listItems []",
                "GET /api/users/ src/routes/users.js:4 ctrl.list [requireAuth]",
                "GET /api/users/:id src/routes/users.js:7 ctrl.show [requireAuth]",
                "GET /health src/app.js:7  []",
                "POST /api/users/ src/routes/users.js:5 ctrl.create [requireAuth]",
            ]
        );
        let found = scan(&files);
        assert_eq!(found.calls.iter().map(|c| (c.via.as_str(), c.target.as_deref())).collect::<Vec<_>>(), vec![("axios", Some("api.partner.example"))]);
        assert_eq!(found.frameworks, vec!["Express"]);
    }

    #[test]
    fn fastify_plugins_and_koa_routers() {
        let fastify = [
            PKG,
            ("server.ts", "import Fastify from 'fastify';\nimport users from './routes/users';\nconst app = Fastify();\napp.register(users, { prefix: '/v1/users' });\napp.register(autoload, { dir: path.join(__dirname, 'auto') });\n"),
            ("routes/users.ts", "export default async function users(fastify) {\n  fastify.get('/', { preHandler: [fastify.authenticate] }, listUsers);\n  fastify.route({ method: ['PUT', 'PATCH'], url: '/:id', handler: updateUser, preHandler: verifyToken });\n}\n"),
            ("auto/billing/invoices.ts", "export default async (fastify) => {\n  fastify.post('/invoices', createInvoice);\n};\n"),
        ];
        assert_eq!(
            rows(&fastify),
            vec![
                "GET /v1/users/ routes/users.ts:2 listUsers [fastify.authenticate]",
                "PATCH /v1/users/:id routes/users.ts:3 updateUser [verifyToken]",
                "POST /billing/invoices auto/billing/invoices.ts:2 createInvoice []",
                "PUT /v1/users/:id routes/users.ts:3 updateUser [verifyToken]",
            ]
        );
        let koa = [
            PKG,
            ("app.js", "const Koa = require('koa');\nconst Router = require('@koa/router');\nconst orders = require('./orders');\nconst app = new Koa();\nconst api = new Router({ prefix: '/api' });\napi.use('/orders', orders.routes(), orders.allowedMethods());\napp.use(api.routes());\n"),
            ("orders.js", "const Router = require('@koa/router');\nconst router = new Router();\nrouter.get('/:id', auth, show);\nmodule.exports = router;\n"),
        ];
        assert_eq!(rows(&koa), vec!["GET /api/orders/:id orders.js:3 show [auth]"]);
    }

    #[test]
    fn prisma_typeorm_and_drizzle_tables_and_node_jobs() {
        let found = scan(&[
            PKG,
            ("prisma/schema.prisma", "model User {\n  id    Int    @id\n  email String @unique\n  posts Post[]\n  profile Profile?\n\n  @@map(\"users\")\n}\n\nmodel Post {\n  id       Int  @id\n  author   User @relation(fields: [authorId], references: [id])\n  authorId Int\n}\n\nmodel Profile {\n  id Int @id\n}\n"),
            ("src/orders/order.entity.ts", "import { Entity } from 'typeorm';\n\n@Entity('orders')\nexport class Order {\n  @PrimaryGeneratedColumn() id: number;\n  @Column() total: number;\n  @ManyToOne(() => Customer, (c) => c.orders) customer: Customer;\n  @OneToMany(() => OrderLine, (l) => l.order) lines: OrderLine[];\n}\n"),
            ("src/db/schema.ts", "export const invoices = pgTable('invoices', {\n  id: serial('id').primaryKey(),\n  orderId: integer('order_id').references(() => orders.id),\n});\n"),
            ("src/jobs/digest.ts", "cron.schedule('0 3 * * *', sendDigest);\nconst worker = new Worker('emails', processor);\n"),
        ]);
        let t = |entity: &str| found.tables.iter().find(|t| t.entity == entity).unwrap_or_else(|| panic!("{entity} in {:?}", found.tables)).clone();
        let rel = |to: &str, kind| Relation { to: to.to_string(), kind };
        assert_eq!((t("User").name, t("User").columns, t("User").relations), ("users".to_string(), 2, vec![rel("Post", RelationKind::HasMany), rel("Profile", RelationKind::HasOne)]));
        assert_eq!((t("Post").columns, t("Post").relations), (2, vec![rel("User", RelationKind::BelongsTo)]));
        assert_eq!((t("Order").name, t("Order").line, t("Order").columns), ("orders".to_string(), 4, 2));
        assert_eq!(t("Order").relations, vec![rel("Customer", RelationKind::BelongsTo), rel("OrderLine", RelationKind::HasMany)]);
        assert_eq!((t("invoices").name, t("invoices").columns, t("invoices").relations), ("invoices".to_string(), 2, vec![rel("orders", RelationKind::BelongsTo)]));
        let jobs: Vec<(String, JobKind, Option<String>)> = found.jobs.iter().map(|j| (j.name.clone(), j.kind, j.schedule.clone())).collect();
        assert_eq!(jobs, vec![("digest".to_string(), JobKind::Cron, Some("0 3 * * *".to_string())), ("emails".to_string(), JobKind::Consumer, Some("emails".to_string()))]);
    }
}
