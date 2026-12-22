//! Express, Fastify and Koa: routers, where they are mounted, and their routes. Also Node's data model (Prisma,
//! TypeORM, Drizzle), jobs and outside calls.

use super::python::guards;
use super::text::*;
use super::{dir_of, file_name, Found, Sources};
use std::collections::HashMap;
use tl_core::domains::{CallKind, Endpoint, ExternalCall, Job, JobKind, Relation, RelationKind, Table};

pub(crate) const JS: &[&str] = &["js", "ts", "mjs", "cjs"];
const VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options", "all"];
/// Names a router usually has when a file only receives it: a Fastify plugin's instance, or `(app) => …`.
const GIVEN: &[&str] = &["app", "router", "fastify", "server", "instance", "api", "routes"];
const IMPLICIT: &str = "";
/// A router exported without a name: `export default Router().use(…)`.
const UNNAMED: &str = "default#";

#[derive(Clone, Debug)]
struct JsImport {
    module: String,
    /// `default`, `*` or the exported name.
    name: String,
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
}

pub(crate) fn js_imports(text: &str) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let t = line.trim();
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
    let handler = args.last().and_then(|a| name(a)).unwrap_or_default();
    let mut auth: Vec<String> = Vec::new();
    for a in args.iter().take(args.len().saturating_sub(1)) {
        let inner = a.trim().trim_start_matches('[').trim_end_matches(']');
        for part in split_top(inner, b',') {
            if let Some(n) = name(part).filter(|n| guards(last_ident(n)) || guards(n))
                && !auth.contains(&n)
            {
                auth.push(n);
            }
        }
    }
    (handler, auth)
}

fn parse(text: &str) -> JsFile {
    let mut file = JsFile { imports: js_imports(text).into_iter().map(|(k, (module, name))| (k, JsImport { module, name })).collect(), ..JsFile::default() };
    let starts = line_starts(text);
    for line in text.lines() {
        let t = line.trim();
        let decl = t.trim_start_matches("export ").trim_start_matches("const ").trim_start_matches("let ").trim_start_matches("var ");
        if let Some((left, right)) = decl.split_once('=').filter(|(l, r)| !r.starts_with(['=', '>']) && l.trim().chars().all(|c| is_ident(c) || c == ':' || c == ' ' || c == '.'))
            && is_router_call(right)
        {
            let name = ident(left.trim()).to_string();
            let prefix = right.find("prefix").and_then(|i| strings(&right[i..]).into_iter().next()).unwrap_or_default();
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
        let marker = format!(".{verb}(");
        for (at, _) in text.match_indices(&marker) {
            let target = name_before(text, at);
            let Some((inner, _)) = balanced(text, at + marker.len() - 1) else { continue };
            let args = split_top(inner, b',');
            let chained = text[..at].trim_end().ends_with(')');
            if chained {
                let Some((router, path)) = chain_route(text, at) else { continue };
                if known(last_ident(router), &file) {
                    let (handler, auth) = handlers(&args);
                    file.routes.push(Route { router: last_ident(router).to_string(), method: verb.to_uppercase(), path, handler, auth, line: line_at(&starts, at) });
                }
                continue;
            }
            let router = last_ident(target);
            let Some(path) = args.first().and_then(|a| str_lit(a)) else { continue };
            if !known(router, &file) || args.len() < 2 || target.contains("this.") && !file.routers.iter().any(|(r, _)| r == router) || !(path.is_empty() || path.starts_with('/') || path.starts_with('*')) {
                continue;
            }
            let (handler, auth) = handlers(&args[1..]);
            file.routes.push(Route { router: router.to_string(), method: if *verb == "all" { "ANY".into() } else { verb.to_uppercase() }, path, handler, auth, line: line_at(&starts, at) });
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
            let Some(path) = prop(object, "url").or_else(|| prop(object, "path")).and_then(str_lit) else { continue };
            let methods = prop(object, "method").map(strings).unwrap_or_default();
            let handler = prop(object, "handler").map(|h| h.split('(').next().unwrap_or(h).trim().to_string()).filter(|h| h.chars().all(|c| is_ident(c) || c == '.')).unwrap_or_default();
            let auth: Vec<String> = ["preHandler", "onRequest", "preValidation"].iter().filter_map(|k| prop(object, k)).flat_map(|v| split_top(v.trim_start_matches('[').trim_end_matches(']'), b',').into_iter().map(|p| p.split('(').next().unwrap_or(p).trim().to_string())).filter(|n| guards(last_ident(n))).collect();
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
                let prefix = prop(options.trim_start_matches('{').trim_end_matches('}'), "prefix").and_then(str_lit).unwrap_or_default();
                file.mounts.push(Mount { parent: parent.to_string(), child: first.to_string(), prefix, auth: Vec::new() });
                continue;
            }
            let (prefix, rest) = match args.first().and_then(|a| str_lit(a)) {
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
                if name.starts_with("require(") || name == head {
                    named.push(name.to_string());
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
fn chain_route(text: &str, at: usize) -> Option<(&str, String)> {
    let head = &text[..at];
    let start = head.rfind(".route(")?;
    if head[start..].contains(';') || head[start..].matches('\n').count() > 12 {
        return None;
    }
    let (inner, _) = balanced(text, start + 6)?;
    let path = str_lit(split_top(inner, b',').first()?)?;
    Some((name_before(text, start), path))
}

type Node = (String, String);

struct Graph<'a> {
    src: &'a Sources,
    parsed: &'a HashMap<String, JsFile>,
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
    let mut parsed: HashMap<String, JsFile> = HashMap::new();
    for (rel, text) in src.of(JS) {
        if super::is_test(rel) || !(VERBS.iter().any(|v| text.contains(&format!(".{v}("))) || text.contains(".use(") || text.contains(".register(") || text.contains("Router(")) {
            continue;
        }
        parsed.insert(rel.to_string(), parse(text));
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
    let mut order: Vec<&String> = parsed.keys().collect();
    order.sort();
    for rel in order {
        let file = &parsed[rel];
        if file.routes.is_empty() {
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
                let target = body[i + marker.len()..].split("=>").nth(1).map(|t| ident(t.trim())).unwrap_or_default();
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
    for marker in ["pgTable(", "mysqlTable(", "sqliteTable("] {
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
                "GET /v1/users/ routes/users.ts:2 listUsers []",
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
