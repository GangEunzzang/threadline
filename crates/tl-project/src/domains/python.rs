//! FastAPI, Starlette and Flask: routers, the prefixes they are included under, and their routes.

use super::text::*;
use super::{Found, Sources};
use std::collections::{HashMap, HashSet};
use tl_core::domains::Endpoint;

#[derive(Clone, Debug, Default)]
pub(crate) struct Import {
    /// Dotted, with leading dots when relative.
    pub module: String,
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct RouterDef {
    name: String,
    prefix: String,
    tags: Vec<String>,
    deps: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct Include {
    parent: String,
    child: String,
    prefix: Option<String>,
    tags: Vec<String>,
    deps: Vec<String>,
    /// Flask: a prefix given when registering replaces the blueprint's own.
    replaces: bool,
}

#[derive(Clone, Debug, Default)]
struct Route {
    router: String,
    methods: Vec<String>,
    path: String,
    handler: String,
    line: u32,
    auth: Vec<String>,
    request: Option<String>,
    response: Option<String>,
    tags: Vec<String>,
    summary: Option<String>,
}

#[derive(Default)]
struct PyFile {
    imports: HashMap<String, Import>,
    routers: Vec<RouterDef>,
    includes: Vec<Include>,
    routes: Vec<Route>,
}

const ROUTERS: &[&str] = &["APIRouter", "FastAPI", "Blueprint", "Flask", "Starlette", "APIBlueprint", "OpenAPI", "Quart", "Sanic"];
const VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options", "trace"];
const VERB_CALLS: &[&str] = &[".route(", ".get(", ".post(", ".put(", ".patch(", ".delete(", ".api_route(", ".websocket("];
const PLAIN_TYPES: &[&str] = &["Request", "Response", "WebSocket", "BackgroundTasks", "UploadFile", "Session", "AsyncSession", "HTTPConnection", "SecurityScopes", "Any", "Optional", "Decimal", "Path", "JSONResponse", "StreamingResponse", "FileResponse", "RedirectResponse", "HTMLResponse", "PlainTextResponse", "Annotated", "Literal", "Union", "Dict", "List", "Sequence", "Iterable", "Depends", "None", "True", "False"];
const PARAM_SOURCES: &[&str] = &["Depends(", "Query(", "Path(", "Header(", "Cookie(", "Security(", "File(", "Form("];

/// Every `from x import y` and `import x` of a file, by the name the file uses.
pub(crate) fn imports(text: &str) -> HashMap<String, Import> {
    let mut out = HashMap::new();
    let mut lines = text.lines();
    while let Some(raw) = lines.next() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("from ")
            && let Some((module, names)) = rest.split_once(" import ")
        {
            let mut names = names.to_string();
            if names.contains('(') && !names.contains(')') {
                for more in lines.by_ref() {
                    names.push(' ');
                    names.push_str(more.split('#').next().unwrap_or_default());
                    if more.contains(')') {
                        break;
                    }
                }
            }
            for part in names.replace(['(', ')'], " ").split(',') {
                let part = part.split('#').next().unwrap_or_default().trim();
                let (name, alias) = part.split_once(" as ").map(|(n, a)| (n.trim(), a.trim())).unwrap_or((part, part));
                if !name.is_empty() && name != "*" {
                    out.insert(alias.to_string(), Import { module: module.trim().to_string(), name: Some(name.to_string()) });
                }
            }
        } else if let Some(rest) = line.strip_prefix("import ") {
            for part in rest.split(',') {
                let part = part.split('#').next().unwrap_or_default().trim();
                if let Some((module, alias)) = part.split_once(" as ") {
                    out.insert(alias.trim().to_string(), Import { module: module.trim().to_string(), name: None });
                }
            }
        }
    }
    out
}

/// Python files by every dotted suffix of their path, so `app.api.users` finds `backend/app/api/users.py`.
pub(crate) struct Modules {
    by_name: HashMap<String, Vec<usize>>,
}

impl Modules {
    pub(crate) fn new(files: &[&str]) -> Self {
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, rel) in files.iter().enumerate() {
            let Some(stem) = rel.strip_suffix(".py") else { continue };
            let stem = stem.strip_suffix("/__init__").unwrap_or(stem);
            let parts: Vec<&str> = stem.split('/').collect();
            for start in 0..parts.len() {
                by_name.entry(parts[start..].join(".")).or_default().push(i);
            }
        }
        Self { by_name }
    }

    /// The file of a module as `from` names it; among several, the one nearest to `from`.
    pub(crate) fn find(&self, module: &str, from: &str, files: &[&str]) -> Option<usize> {
        let dots = module.chars().take_while(|c| *c == '.').count();
        if dots > 0 {
            let mut dir: Vec<&str> = from.split('/').collect();
            dir.pop();
            for _ in 1..dots {
                dir.pop();
            }
            let rest = module[dots..].replace('.', "/");
            let base = if rest.is_empty() { dir.join("/") } else if dir.is_empty() { rest } else { format!("{}/{rest}", dir.join("/")) };
            return files.iter().position(|f| *f == format!("{base}.py") || *f == format!("{base}/__init__.py"));
        }
        let found = self.by_name.get(module)?;
        let shared = |i: &usize| files[*i].split('/').zip(from.split('/')).take_while(|(a, b)| a == b).count();
        found.iter().max_by_key(|i| (shared(i), std::cmp::Reverse(files[**i].len()))).copied()
    }
}

/// A call argument given by position, not as `name=value`.
pub(crate) fn positional(arg: &str) -> bool {
    let name = ident(arg);
    let rest = arg[name.len()..].trim_start();
    name.is_empty() || !rest.starts_with('=') || rest.starts_with("==")
}

/// Dependency functions named inside `Depends(...)` and `Security(...)`.
fn depends(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for marker in ["Depends(", "Security("] {
        for (i, _) in s.match_indices(marker) {
            let inner = s[i + marker.len()..].trim_start();
            let name = last_ident(inner.split([',', ')', '(']).next().unwrap_or_default());
            if !name.is_empty() && !out.iter().any(|o| o == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

pub(crate) fn guards(name: &str) -> bool {
    let n = name.to_lowercase();
    let helper = ["service", "repository", "repo", "client", "component", "usecase", "use_case", "factory", "dao", "store", "db", "settings", "config"].iter().any(|s| n.ends_with(s));
    !helper && ["auth", "user", "token", "permission", "perm", "role", "admin", "login", "scope", "api_key", "apikey", "current", "verify", "require", "guard", "jwt", "principal", "credential", "oauth", "acl", "signed"].iter().any(|w| n.contains(w))
}

fn guard_type(name: &str) -> bool {
    name.starts_with("Current") || name.contains("Auth") || ["Principal", "Claims", "Identity"].iter().any(|s| name.ends_with(s)) || name == "Token"
}

/// The model inside `Optional[X]`, `list[X]` or `X | None`.
fn core_type(annotation: &str) -> &str {
    let mut a = annotation.trim().trim_matches(['"', '\'']);
    loop {
        let before = a;
        a = a.split(" | ").find(|p| p.trim() != "None").unwrap_or(a).trim();
        for wrap in ["Optional[", "list[", "List[", "Sequence[", "set[", "Annotated["] {
            if let Some(inner) = a.strip_prefix(wrap) {
                a = split_top(inner.strip_suffix(']').unwrap_or(inner), b',').first().copied().unwrap_or(inner).trim().trim_matches(['"', '\'']);
            }
        }
        if a == before {
            return a;
        }
    }
}

fn model(annotation: &str) -> Option<String> {
    let core = core_type(annotation);
    let name = last_ident(core.split('[').next().unwrap_or(core));
    (camel(name) && !PLAIN_TYPES.contains(&name)).then(|| annotation.trim().trim_matches(['"', '\'']).chars().take(80).collect())
}

/// What a handler's parameters say: who may call it and the body it takes.
fn signature(params: &str) -> (Vec<String>, Option<String>) {
    let mut auth = Vec::new();
    let mut request = None;
    for p in split_top(params, b',') {
        let (head, default) = match split_top(p, b'=').as_slice() {
            [h, d, ..] => (*h, *d),
            _ => (p, ""),
        };
        for d in depends(p) {
            if guards(&d) && !auth.contains(&d) {
                auth.push(d);
            }
        }
        let Some((_, annotation)) = head.split_once(':') else { continue };
        let annotation = annotation.trim();
        let alias = last_ident(core_type(annotation).split('[').next().unwrap_or(annotation));
        if guard_type(alias) && !p.contains("Depends(") {
            if !auth.iter().any(|a| a == alias) {
                auth.push(alias.to_string());
            }
            continue;
        }
        let sourced = PARAM_SOURCES.iter().any(|s| annotation.contains(s) || default.contains(s)) || default.trim_start().starts_with("Depends");
        if request.is_none() && !sourced {
            request = model(annotation).map(|_| core_type(annotation).to_string());
        }
    }
    (auth, request)
}

/// A prefix or path as written: a literal, an f-string, a constant, or pieces joined with `+`.
pub(crate) fn path_value(expr: &str, consts: &HashMap<String, String>) -> String {
    let parts = split_top(expr, b'+');
    if parts.len() > 1 {
        return parts.iter().map(|p| path_value(p, consts)).collect();
    }
    let expr = expr.trim();
    if let Some(lit) = str_lit(expr) {
        let formatted = expr.starts_with(['f', 'F']);
        if !formatted || !lit.contains('{') {
            return lit;
        }
        let mut out = String::new();
        let mut rest = lit.as_str();
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let Some(close) = rest[open..].find('}') else { break };
            let name = last_ident(&rest[open + 1..open + close]);
            match consts.get(name) {
                Some(v) => out.push_str(v),
                None => out.push_str(&format!("{{{name}}}")),
            }
            rest = &rest[open + close + 1..];
        }
        out.push_str(rest);
        return out;
    }
    let name = last_ident(expr);
    consts.get(name).cloned().unwrap_or_else(|| if name.is_empty() { String::new() } else { format!("{{{name}}}") })
}

/// `NAME = "/path"` anywhere in the code: prefixes kept in settings and constants.
pub(crate) fn path_consts(texts: &[&str]) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut clashing: HashSet<String> = HashSet::new();
    for text in texts {
        for line in text.lines().filter(|l| l.contains("\"/") || l.contains("'/")) {
            let line = line.trim();
            let Some((left, right)) = line.split_once('=') else { continue };
            let name = ident(left.trim());
            let left_rest = left.trim()[name.len()..].trim();
            if name.is_empty() || !(left_rest.is_empty() || left_rest.starts_with(':')) || right.starts_with('=') {
                continue;
            }
            let Some(value) = str_lit(right.trim()).filter(|v| v.starts_with('/') && !v.contains(' ')) else { continue };
            match out.get(name) {
                Some(old) if *old != value => {
                    clashing.insert(name.to_string());
                }
                _ => {
                    out.insert(name.to_string(), value);
                }
            }
        }
    }
    out.retain(|k, _| !clashing.contains(k));
    out
}

fn doc_line(after_def: &str) -> Option<String> {
    let body = after_def.trim_start();
    let quoted = body.starts_with("\"\"\"") || body.starts_with("'''") || body.starts_with("r\"\"\"");
    let text = quoted.then(|| str_lit(body)).flatten()?;
    let first = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(first.chars().take(140).collect())
}

fn parse(text: &str, consts: &HashMap<String, String>) -> PyFile {
    let mut file = PyFile { imports: imports(text), ..PyFile::default() };
    let starts = line_starts(text);
    for (n, start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(text.len());
        let raw = &text[*start..end];
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let offset = start + (raw.len() - raw.trim_start().len());
        if let Some(decorator) = line.strip_prefix('@') {
            decorated(text, offset + 1, decorator, n as u32 + 1, consts, &mut file);
            continue;
        }
        if let Some(eq) = line.find('=').filter(|i| !line[*i..].starts_with("==") && line[..*i].chars().all(|c| is_ident(c) || " :.[],".contains(c)))
            && let Some(open) = line[eq..].find('(').map(|i| i + eq)
        {
            let callee = line[eq + 1..open].trim();
            let name = ident(line);
            if ROUTERS.contains(&last_ident(callee)) && !name.is_empty() && callee.chars().all(|c| is_ident(c) || c == '.')
                && let Some((inner, _)) = balanced(text, offset + open)
            {
                let args = split_top(inner, b',');
                let prefix = kwarg(&args, "prefix").or_else(|| kwarg(&args, "url_prefix")).map(|p| path_value(p, consts)).unwrap_or_default();
                file.routers.push(RouterDef { name: name.to_string(), prefix, tags: kwarg(&args, "tags").map(strings).unwrap_or_default(), deps: kwarg(&args, "dependencies").map(depends).unwrap_or_default() });
                continue;
            }
        }
        for (marker, flask) in [(".include_router(", false), (".register_blueprint(", true), (".mount(", false)] {
            let Some(at) = line.find(marker) else { continue };
            let Some((inner, _)) = balanced(text, offset + at + marker.len() - 1) else { continue };
            let args = split_top(inner, b',');
            let parent = name_before(line, at).to_string();
            let given: Vec<&str> = args.iter().filter(|a| positional(a)).copied().collect();
            let (child, mounted) = if marker == ".mount(" { (given.get(1).copied(), given.first().map(|p| path_value(p, consts))) } else { (given.first().copied(), None) };
            let Some(child) = child.filter(|c| c.chars().all(|ch| is_ident(ch) || ch == '.')) else { continue };
            let prefix = mounted.or_else(|| kwarg(&args, "prefix").or_else(|| kwarg(&args, "url_prefix")).map(|p| path_value(p, consts)));
            file.includes.push(Include { parent, child: child.to_string(), replaces: flask && prefix.is_some(), prefix, tags: kwarg(&args, "tags").map(strings).unwrap_or_default(), deps: kwarg(&args, "dependencies").map(depends).unwrap_or_default() });
        }
        for marker in [".add_api_route(", ".add_url_rule(", ".add_route(", ".add_websocket_route("] {
            let Some(at) = line.find(marker) else { continue };
            let Some((inner, _)) = balanced(text, offset + at + marker.len() - 1) else { continue };
            let args = split_top(inner, b',');
            let Some(path) = args.first().filter(|a| positional(a)).map(|p| path_value(p, consts)) else { continue };
            let handler = kwarg(&args, "view_func").or_else(|| kwarg(&args, "endpoint")).or_else(|| args.get(1).copied().filter(|a| positional(a))).map(|h| last_ident(h).to_string()).unwrap_or_default();
            let methods = if marker == ".add_websocket_route(" { vec!["WS".to_string()] } else { kwarg(&args, "methods").map(|m| strings(m).iter().map(|s| s.to_uppercase()).collect()).unwrap_or_else(|| vec!["GET".to_string()]) };
            file.routes.push(Route { router: name_before(line, at).to_string(), methods, path, handler, line: n as u32 + 1, response: kwarg(&args, "response_model").map(|r| r.to_string()), ..Route::default() });
        }
    }
    starlette(text, &starts, &mut file);
    file
}

/// One `@router.get("/x")` and the handler under it.
fn decorated(text: &str, at: usize, decorator: &str, line: u32, consts: &HashMap<String, String>, file: &mut PyFile) {
    let Some(open) = decorator.find('(') else { return };
    let target = &decorator[..open];
    let Some((router, verb)) = target.rsplit_once('.') else { return };
    let ws = verb == "websocket" || verb == "websocket_route";
    if !(VERBS.contains(&verb) || verb == "route" || verb == "api_route" || ws) || !router.chars().all(|c| is_ident(c) || c == '.') {
        return;
    }
    let Some((inner, mut end)) = balanced(text, at + open) else { return };
    let args = split_top(inner, b',');
    let first = args.first().filter(|a| positional(a)).copied().or_else(|| kwarg(&args, "path")).or_else(|| kwarg(&args, "rule"));
    let path = first.map(|p| path_value(p, consts)).unwrap_or_default();
    let methods: Vec<String> = if ws {
        vec!["WS".into()]
    } else if VERBS.contains(&verb) {
        vec![verb.to_uppercase()]
    } else {
        kwarg(&args, "methods").map(|m| strings(m).iter().map(|s| s.to_uppercase()).collect::<Vec<_>>()).filter(|m| !m.is_empty()).unwrap_or_else(|| vec!["GET".into()])
    };
    let mut auth: Vec<String> = kwarg(&args, "dependencies").map(depends).unwrap_or_default();
    let mut handler = String::new();
    let mut request = None;
    let mut returns = None;
    let mut summary = kwarg(&args, "summary").and_then(str_lit);
    for _ in 0..12 {
        let rest = &text[end..];
        let skip = rest.len() - rest.trim_start().len();
        let stmt = &rest[skip..];
        if stmt.starts_with('#') {
            end += skip + stmt.find('\n').unwrap_or(stmt.len());
            continue;
        }
        if let Some(more) = stmt.strip_prefix('@') {
            let name = more.split(['(', '\n']).next().unwrap_or_default().trim();
            let own_route = name.rsplit_once('.').is_some_and(|(_, v)| VERBS.contains(&v) || v == "route" || v == "api_route");
            if !own_route && guards(last_ident(name)) && !auth.iter().any(|a| a == name) {
                auth.push(name.to_string());
            }
            let line_end = stmt.find('\n').unwrap_or(stmt.len());
            end += skip + match stmt.find('(').filter(|p| *p < line_end).and_then(|p| balanced(text, end + skip + p)) {
                Some((_, close)) => close - (end + skip),
                None => line_end,
            };
            continue;
        }
        let def = stmt.strip_prefix("async def ").or_else(|| stmt.strip_prefix("def "));
        if let Some(def) = def {
            handler = ident(def).to_string();
            let open = end + skip + (stmt.len() - def.len()) + handler.len();
            if let Some((params, close)) = balanced(text, open) {
                let (who, body) = signature(params);
                for w in who {
                    if !auth.contains(&w) {
                        auth.push(w);
                    }
                }
                request = body;
                let tail = &text[close..];
                let colon = tail.find(":\n").or_else(|| tail.find(':')).unwrap_or(0);
                returns = tail[..colon].trim().strip_prefix("->").and_then(|r| model(r.trim())).map(|_| tail[..colon].trim().trim_start_matches("->").trim().to_string());
                summary = summary.or_else(|| doc_line(&tail[tail.ceil_char_boundary(colon + 1)..]));
            }
        }
        break;
    }
    let response = kwarg(&args, "response_model").filter(|r| *r != "None").map(|r| r.chars().take(80).collect()).or(returns);
    file.routes.push(Route { router: router.to_string(), methods, path, handler, line, auth, request, response, tags: kwarg(&args, "tags").map(strings).unwrap_or_default(), summary });
}

/// Starlette's `Route("/x", endpoint)` lists, with the `Mount("/p", routes=[…])` around them.
fn starlette(text: &str, starts: &[usize], file: &mut PyFile) {
    if !text.contains("Route(") {
        return;
    }
    let mounts: Vec<(usize, usize, String)> = words(text, "Mount(")
        .filter_map(|at| {
            let (inner, end) = balanced(text, at + 5)?;
            let path = split_top(inner, b',').first().and_then(|p| str_lit(p))?;
            Some((at, end, path))
        })
        .collect();
    for marker in ["Route(", "WebSocketRoute("] {
        for at in words(text, marker) {
            let Some((inner, _)) = balanced(text, at + marker.len() - 1) else { continue };
            let args = split_top(inner, b',');
            let Some(path) = args.first().and_then(|p| str_lit(p)) else { continue };
            let prefix: String = mounts.iter().filter(|(a, b, _)| *a < at && at < *b).map(|(_, _, p)| p.as_str()).collect();
            let handler = kwarg(&args, "endpoint").or_else(|| args.get(1).copied().filter(|a| positional(a))).map(|h| last_ident(h).to_string()).unwrap_or_default();
            let methods = if marker == "WebSocketRoute(" { vec!["WS".to_string()] } else { kwarg(&args, "methods").map(|m| strings(m).iter().map(|s| s.to_uppercase()).collect()).unwrap_or_else(|| vec!["GET".to_string()]) };
            file.routes.push(Route { router: String::new(), methods, path: join(&prefix, &path), handler, line: line_at(starts, at), ..Route::default() });
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Chain {
    prefix: String,
    tags: Vec<String>,
    deps: Vec<String>,
}

type Node = (usize, String);

struct Graph<'a> {
    files: &'a [&'a str],
    parsed: &'a HashMap<usize, PyFile>,
    modules: &'a Modules,
    edges: HashMap<Node, Vec<(Option<Node>, &'a Include)>>,
}

impl Graph<'_> {
    /// The router a name means in a file: defined there, or imported from the module that defines it.
    fn resolve(&self, file: usize, expr: &str, depth: u8) -> Option<Node> {
        if depth > 6 {
            return None;
        }
        let parsed = self.parsed.get(&file)?;
        let Some((head, tail)) = expr.rsplit_once('.') else {
            if parsed.routers.iter().any(|r| r.name == expr) {
                return Some((file, expr.to_string()));
            }
            let import = parsed.imports.get(expr)?;
            let name = import.name.as_ref()?;
            let from = self.modules.find(&import.module, self.files[file], self.files)?;
            return self.resolve(from, name, depth + 1);
        };
        let module = self.module_of(file, head)?;
        self.resolve(module, tail, depth + 1)
    }

    fn module_of(&self, file: usize, expr: &str) -> Option<usize> {
        let parsed = self.parsed.get(&file)?;
        let (first, rest) = expr.split_once('.').map(|(a, b)| (a, Some(b))).unwrap_or((expr, None));
        let base = match parsed.imports.get(first) {
            Some(Import { module, name: Some(name) }) => {
                let sep = if module.ends_with('.') { "" } else { "." };
                format!("{module}{sep}{name}")
            }
            Some(Import { module, name: None }) => module.clone(),
            None => first.to_string(),
        };
        let full = match rest {
            Some(r) => format!("{base}.{r}"),
            None => base,
        };
        self.modules.find(&full, self.files[file], self.files)
    }

    /// Every prefix a router ends up under, from the app down, without the router's own.
    fn chains(&self, node: &Node, seen: &mut Vec<Node>) -> Vec<Chain> {
        let Some(edges) = self.edges.get(node) else { return vec![Chain::default()] };
        if seen.contains(node) {
            return vec![Chain::default()];
        }
        seen.push(node.clone());
        let mut out: Vec<Chain> = Vec::new();
        for (parent, inc) in edges {
            let above = match parent {
                Some(p) => {
                    let own = self.def(p).cloned().unwrap_or_default();
                    self.chains(p, seen).into_iter().map(|c| Chain { prefix: format!("{}{}", c.prefix, own.prefix), tags: [c.tags, own.tags.clone()].concat(), deps: [c.deps, own.deps.clone()].concat() }).collect()
                }
                None => vec![Chain::default()],
            };
            for c in above {
                let chain = Chain { prefix: format!("{}{}", c.prefix, inc.prefix.clone().unwrap_or_default()), tags: [c.tags, inc.tags.clone()].concat(), deps: [c.deps, inc.deps.clone()].concat() };
                if !out.contains(&chain) && out.len() < 6 {
                    out.push(chain);
                }
            }
        }
        seen.pop();
        out
    }

    fn def(&self, node: &Node) -> Option<&RouterDef> {
        self.parsed.get(&node.0)?.routers.iter().find(|r| r.name == node.1)
    }

    /// Whether some include of the router replaced its own prefix (Flask).
    fn replaced(&self, node: &Node) -> bool {
        self.edges.get(node).is_some_and(|e| e.iter().any(|(_, i)| i.replaces))
    }
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    let files: Vec<&str> = src.of(&["py"]).map(|(rel, _)| rel).collect();
    let texts: Vec<&str> = src.of(&["py"]).map(|(_, text)| text).collect();
    if files.is_empty() {
        return;
    }
    let consts = path_consts(&texts);
    let modules = Modules::new(&files);
    let mut parsed: HashMap<usize, PyFile> = HashMap::new();
    for (i, text) in texts.iter().enumerate() {
        let routed = ROUTERS.iter().any(|r| text.contains(r)) || text.contains("include_router") || text.contains("register_blueprint") || text.contains("Route(") || text.contains('@') && VERB_CALLS.iter().any(|v| text.contains(v));
        if routed && !super::test_code(files[i], text) {
            parsed.insert(i, parse(text, &consts));
        } else if files[i].ends_with("__init__.py") {
            parsed.insert(i, PyFile { imports: imports(text), ..PyFile::default() });
        }
    }
    let mut graph = Graph { files: &files, parsed: &parsed, modules: &modules, edges: HashMap::new() };
    let mut edges: HashMap<Node, Vec<(Option<Node>, &Include)>> = HashMap::new();
    for (i, file) in &parsed {
        for inc in &file.includes {
            let Some(child) = graph.resolve(*i, &inc.child, 0) else { continue };
            let parent = graph.resolve(*i, &inc.parent, 0).filter(|p| *p != child);
            edges.entry(child).or_default().push((parent, inc));
        }
    }
    graph.edges = edges;
    for (i, file) in &parsed {
        let text = texts[*i];
        let flask = text.contains("flask") || text.contains("Blueprint");
        if !file.routes.is_empty() {
            out.frameworks.insert(if text.contains("fastapi") || text.contains("APIRouter") { "FastAPI" } else if flask { "Flask" } else if text.contains("starlette") { "Starlette" } else { "FastAPI" });
        }
        for route in &file.routes {
            let node = graph.resolve(*i, &route.router, 0);
            let own = node.as_ref().and_then(|n| graph.def(n)).cloned().unwrap_or_default();
            let chains = node.as_ref().map(|n| graph.chains(n, &mut Vec::new())).unwrap_or_else(|| vec![Chain::default()]);
            let replaced = node.as_ref().is_some_and(|n| graph.replaced(n));
            for chain in &chains {
                let prefix = if replaced && !chain.prefix.is_empty() { chain.prefix.clone() } else { format!("{}{}", chain.prefix, own.prefix) };
                let mut path = join(&prefix, &route.path);
                if flask {
                    path = angle_params(&path);
                }
                let mut auth: Vec<String> = Vec::new();
                for a in chain.deps.iter().chain(&own.deps).chain(&route.auth) {
                    if !auth.contains(a) {
                        auth.push(a.clone());
                    }
                }
                let mut tags: Vec<String> = Vec::new();
                for t in chain.tags.iter().chain(&own.tags).chain(&route.tags) {
                    if !tags.contains(t) {
                        tags.push(t.clone());
                    }
                }
                for method in &route.methods {
                    out.endpoints.push(Endpoint { method: method.clone(), path: path.clone(), file: files[*i].to_string(), line: route.line, handler: route.handler.clone(), auth: auth.clone(), request: route.request.clone(), response: route.response.clone(), tags: tags.clone(), summary: route.summary.clone(), ..Endpoint::default() });
                }
            }
        }
    }
}

/// Flask's and Django's `<int:id>` as `{id}`.
pub(crate) fn angle_params(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else { break };
        let inner = &rest[open + 1..open + close];
        out.push_str(&format!("{{{}}}", inner.rsplit(':').next().unwrap_or(inner)));
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;

    fn rows(files: &[(&str, &str)]) -> Vec<(String, String, String, u32)> {
        let mut rows: Vec<_> = scan(files).endpoints.into_iter().map(|e| (e.method, e.path, e.file, e.line)).collect();
        rows.sort();
        rows
    }

    #[test]
    fn fastapi_paths_carry_every_prefix_above_them() {
        let files = [
            ("requirements.txt", "fastapi\n"),
            ("main.py", "from fastapi import FastAPI\nfrom api.router import setup\nfrom core.config import settings\napp = FastAPI()\nsetup(app)\n@app.get(\"/health\")\ndef health():\n    return {}\n"),
            ("core/config.py", "class Settings:\n    API_V1: str = \"/api/v1\"\nsettings = Settings()\n"),
            (
                "api/router.py",
                "from fastapi import FastAPI\nfrom api.orders.admin import router as orders_admin_router\nfrom api.users import router as users_router\nfrom core.config import settings\n\ndef setup(app: FastAPI) -> None:\n    app.include_router(orders_admin_router, prefix=settings.API_V1)\n    app.include_router(users_router, prefix=f\"{settings.API_V1}/people\", tags=[\"people\"])\n",
            ),
            (
                "api/orders/admin.py",
                "from fastapi import APIRouter, Depends\nfrom api.orders.bulk import router as bulk_router\nfrom app.auth import CurrentAdmin, verify_token\n\nrouter = APIRouter(\n    prefix=\"/admin/orders\",\n    tags=[\"orders-admin\"],\n    dependencies=[Depends(verify_token)],\n)\nrouter.include_router(bulk_router)\n\n\n@router.get(\"/{order_id}\", response_model=OrderOut)\nasync def get_order(\n    order_id: int,\n    admin: CurrentAdmin,\n    service: Annotated[OrderService, Depends(get_order_service)],\n) -> OrderOut:\n    \"\"\"One order with its lines.\"\"\"\n    return await service.get(order_id)\n\n\n@router.api_route(\"/sync\", methods=[\"POST\", \"PUT\"])\nasync def sync(body: SyncRequest, user=Depends(get_current_user)):\n    ...\n",
            ),
            ("api/orders/bulk.py", "from fastapi import APIRouter\nrouter = APIRouter(prefix=\"/bulk\")\n\n@router.post(\"\")\nasync def create_bulk(body: list[BulkLine]) -> BulkResult:\n    ...\n\n@router.websocket(\"/live\")\nasync def live(ws: WebSocket):\n    ...\n"),
            ("api/users/__init__.py", "from .routes import router\n"),
            ("api/users/routes.py", "from fastapi import APIRouter\nrouter = APIRouter()\n\n@router.delete(\"/{user_id}\", status_code=204)\ndef remove(user_id: int, db: Session = Depends(get_db)) -> None:\n    ...\n"),
            ("tests/test_orders.py", "from fastapi import FastAPI\napp = FastAPI()\n@app.get(\"/only-in-tests\")\ndef t(): ...\n"),
        ];
        assert_eq!(
            rows(&files),
            vec![
                ("DELETE".into(), "/api/v1/people/{user_id}".into(), "api/users/routes.py".into(), 4),
                ("GET".into(), "/api/v1/admin/orders/{order_id}".into(), "api/orders/admin.py".into(), 13),
                ("GET".into(), "/health".into(), "main.py".into(), 6),
                ("POST".into(), "/api/v1/admin/orders/bulk".into(), "api/orders/bulk.py".into(), 4),
                ("POST".into(), "/api/v1/admin/orders/sync".into(), "api/orders/admin.py".into(), 23),
                ("PUT".into(), "/api/v1/admin/orders/sync".into(), "api/orders/admin.py".into(), 23),
                ("WS".into(), "/api/v1/admin/orders/bulk/live".into(), "api/orders/bulk.py".into(), 8),
            ]
        );
        let found = scan(&files);
        let get = found.endpoints.iter().find(|e| e.handler == "get_order").expect("get_order");
        assert_eq!((get.auth.clone(), get.request.clone(), get.response.as_deref(), get.summary.as_deref()), (vec!["verify_token".to_string(), "CurrentAdmin".to_string()], None, Some("OrderOut"), Some("One order with its lines.")));
        assert_eq!(get.tags, vec!["orders-admin"]);
        let sync = found.endpoints.iter().find(|e| e.handler == "sync").expect("sync");
        assert_eq!((sync.auth.clone(), sync.request.as_deref()), (vec!["verify_token".to_string(), "get_current_user".to_string()], Some("SyncRequest")));
        let bulk = found.endpoints.iter().find(|e| e.handler == "create_bulk").expect("bulk");
        assert_eq!((bulk.request.as_deref(), bulk.response.as_deref(), bulk.auth.clone()), (Some("BulkLine"), Some("BulkResult"), vec!["verify_token".to_string()]));
        let remove = found.endpoints.iter().find(|e| e.handler == "remove").expect("remove");
        assert_eq!((remove.tags.clone(), remove.auth.is_empty()), (vec!["people".to_string()], true));
        assert_eq!(found.frameworks, vec!["FastAPI"]);
    }

    #[test]
    fn flask_blueprints_and_starlette_mounts() {
        let flask = [
            ("requirements.txt", "flask\n"),
            ("app/__init__.py", "from flask import Flask\nfrom app.orders.views import bp as orders_bp\nfrom app.admin import admin_bp\n\ndef create_app():\n    app = Flask(__name__)\n    app.register_blueprint(orders_bp)\n    app.register_blueprint(admin_bp, url_prefix=\"/backoffice\")\n    return app\n"),
            ("app/orders/views.py", "from flask import Blueprint\nbp = Blueprint(\"orders\", __name__, url_prefix=\"/orders\")\n\n@bp.route(\"/<int:order_id>\", methods=[\"GET\", \"PATCH\"])\n@login_required\ndef order(order_id):\n    ...\n\n@bp.post(\"/\")\ndef create():\n    ...\n"),
            ("app/admin.py", "from flask import Blueprint\nadmin_bp = Blueprint(\"admin\", __name__, url_prefix=\"/admin\")\n\n@admin_bp.route(\"/stats\")\ndef stats():\n    ...\n"),
        ];
        assert_eq!(
            rows(&flask),
            vec![
                ("GET".into(), "/backoffice/stats".into(), "app/admin.py".into(), 4),
                ("GET".into(), "/orders/{order_id}".into(), "app/orders/views.py".into(), 4),
                ("PATCH".into(), "/orders/{order_id}".into(), "app/orders/views.py".into(), 4),
                ("POST".into(), "/orders/".into(), "app/orders/views.py".into(), 9),
            ]
        );
        assert_eq!(scan(&flask).endpoints.iter().find(|e| e.method == "PATCH").map(|e| e.auth.clone()), Some(vec!["login_required".to_string()]));
        let starlette = [
            ("requirements.txt", "starlette\n"),
            ("app.py", "from starlette.applications import Starlette\nfrom starlette.routing import Mount, Route\n\nroutes = [\n    Route(\"/\", homepage),\n    Mount(\"/users\", routes=[\n        Route(\"/\", list_users, methods=[\"GET\", \"POST\"]),\n        Route(\"/{user_id}\", endpoint=get_user),\n    ]),\n]\napp = Starlette(routes=routes)\n"),
        ];
        assert_eq!(
            rows(&starlette).into_iter().map(|r| format!("{} {}", r.0, r.1)).collect::<Vec<_>>(),
            vec!["GET /", "GET /users/", "GET /users/{user_id}", "POST /users/"]
        );
    }
}
