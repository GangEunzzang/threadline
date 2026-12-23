//! Go: net/http, chi, gin, echo, gorilla/mux and fiber routes, with group prefixes followed through the functions a
//! router is handed to; GORM models, cron jobs, consumers and outside calls.

use super::python::guards;
use super::text::*;
use super::{dir_of, file_name, Found, Sources};
use std::collections::HashMap;
use tl_core::domains::{CallKind, Endpoint, ExternalCall, Job, JobKind, Relation, RelationKind, Table};

const NEW_ROUTER: &[&str] = &["chi.NewRouter(", "chi.NewMux(", "gin.Default(", "gin.New(", "echo.New(", "http.NewServeMux(", "mux.NewRouter(", "fiber.New(", "httprouter.New(", "NewRouter("];
const ROUTER_TYPES: &[&str] = &["gin.RouterGroup", "gin.Engine", "gin.IRouter", "gin.IRoutes", "chi.Router", "chi.Mux", "echo.Echo", "echo.Group", "mux.Router", "fiber.Router", "fiber.App", "http.ServeMux", "httprouter.Router"];
const VERBS: &[(&str, &str)] = &[
    ("GET", "GET"), ("POST", "POST"), ("PUT", "PUT"), ("PATCH", "PATCH"), ("DELETE", "DELETE"), ("HEAD", "HEAD"), ("OPTIONS", "OPTIONS"), ("Any", "ANY"), ("Get", "GET"), ("Post", "POST"), ("Put", "PUT"), ("Patch", "PATCH"), ("Delete", "DELETE"), ("Head", "HEAD"),
    ("Options", "OPTIONS"), ("All", "ANY"), ("Handle", ""), ("HandleFunc", ""), ("Method", ""), ("MethodFunc", ""),
];

#[derive(Clone, Debug)]
enum Var {
    /// Made in this function: `chi.NewRouter()`.
    Root,
    /// The function's parameter at this position.
    Param(usize),
    Group { base: String, prefix: String, auth: Vec<String> },
}

#[derive(Clone, Debug)]
struct Route {
    var: String,
    method: String,
    path: String,
    handler: String,
    auth: Vec<String>,
    line: u32,
}

#[derive(Clone, Debug)]
struct Call {
    qualifier: Option<String>,
    callee: String,
    /// Each argument as (router variable, prefix and guards added inline), when it is one.
    args: Vec<Option<(String, String, Vec<String>)>>,
}

#[derive(Default)]
struct Func {
    file: String,
    name: String,
    vars: HashMap<String, Var>,
    routes: Vec<Route>,
    calls: Vec<Call>,
    /// Routers of other functions mounted here: (variable, prefix, function).
    mounts: Vec<(String, String, String)>,
    guards: Vec<(String, String)>,
}

/// Braces opened minus braces closed on a line, outside strings.
fn depth_change(line: &str) -> i32 {
    let mut d = 0;
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    for c in line.chars() {
        match quote {
            Some(q) => {
                if c == q && prev != '\\' {
                    quote = None;
                }
            }
            None => match c {
                '"' | '`' | '\'' => quote = Some(c),
                '{' => d += 1,
                '}' => d -= 1,
                _ => {}
            },
        }
        prev = c;
    }
    d
}

/// A router expression as (variable, prefix): `v1`, `api.Group("/users")`, `r.PathPrefix("/x").Subrouter()`.
fn router_expr(expr: &str) -> Option<(String, String)> {
    guarded_router(expr).map(|(base, prefix, _)| (base, prefix))
}

/// The same with what guards the groups made on the way: `api.Group("/notes", RequireUser)`.
fn guarded_router(expr: &str) -> Option<(String, String, Vec<String>)> {
    let expr = expr.trim().trim_start_matches('&');
    let base = ident(expr);
    if base.is_empty() {
        return None;
    }
    let mut prefix = String::new();
    let mut auth = Vec::new();
    let mut rest = &expr[base.len()..];
    while let Some(call) = rest.strip_prefix('.') {
        let name = ident(call);
        let open = name.len();
        if !call[open..].starts_with('(') {
            return None;
        }
        let (inner, end) = balanced(call, open)?;
        match name {
            "Group" | "PathPrefix" | "Route" => {
                let args = split_top(inner, b',');
                prefix.push_str(&args.first().and_then(|a| str_lit(a)).unwrap_or_default());
                auth.extend(guard_names(args.get(1..).unwrap_or_default()));
            }
            "Subrouter" | "With" | "Use" => {}
            _ => return None,
        }
        rest = &call[end..];
    }
    rest.trim().is_empty().then(|| (base.to_string(), prefix, auth))
}

fn handler_name(arg: &str) -> String {
    let a = arg.trim();
    let a = a.strip_prefix("http.HandlerFunc(").map(|i| i.trim_end_matches(')')).unwrap_or(a);
    let head = a.split('(').next().unwrap_or(a).trim();
    if head == "func" || !head.chars().all(|c| is_ident(c) || c == '.') { String::new() } else { head.to_string() }
}

/// The handler inside what wraps it, and the guards among the wrappers: `requireAuth(http.HandlerFunc(upload))`.
fn unwrapped(arg: &str) -> (String, Vec<String>) {
    let (mut at, mut auth) = (arg.trim(), Vec::new());
    for _ in 0..6 {
        let Some(open) = at.find('(').filter(|_| at.ends_with(')') && !at.starts_with("func")) else { break };
        let Some((inner, _)) = balanced(at, open).filter(|(inner, end)| *end == at.len() && !inner.trim().is_empty()) else { break };
        let wrapper = at[..open].trim();
        if guards(last_ident(wrapper)) {
            auth.push(wrapper.to_string());
        } else if wrapper != "http.HandlerFunc" {
            break;
        }
        let Some(next) = split_top(inner, b',').into_iter().next_back() else { break };
        at = next;
    }
    (handler_name(at), auth)
}

/// `"GET"`, `http.MethodGet` and lists of them.
fn methods_in(args: &str) -> Vec<String> {
    split_top(args, b',').iter().filter_map(|a| str_lit(a).or_else(|| a.trim().strip_prefix("http.Method").map(str::to_uppercase))).filter(|m| !m.is_empty()).collect()
}

/// gorilla/mux with the path given in the chain, in any order: `r.Methods("GET").Path("/x").HandlerFunc(h)`.
fn chained_route(t: &str, line: u32) -> Option<Vec<Route>> {
    let var = ident(t);
    let mut rest = &t[var.len()..];
    let (mut path, mut methods, mut handler) = (None, Vec::new(), None);
    while let Some(call) = rest.strip_prefix('.') {
        let name = ident(call);
        let (inner, end) = balanced(call, name.len())?;
        match name {
            "Path" => path = split_top(inner, b',').first().and_then(|a| str_lit(a)),
            "Methods" => methods = methods_in(inner),
            "HandlerFunc" | "Handler" => handler = Some(unwrapped(inner)),
            _ => {}
        }
        rest = &call[end..];
    }
    let (handler, auth) = handler?;
    let path = path?;
    let methods = if methods.is_empty() { vec!["ANY".to_string()] } else { methods };
    Some(methods.into_iter().map(|method| Route { var: var.to_string(), method, path: path.clone(), handler: handler.clone(), auth: auth.clone(), line }).collect())
}

fn guard_names(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| handler_name(a)).filter(|n| !n.is_empty() && guards(last_ident(n))).collect()
}

fn parse(rel: &str, text: &str, out: &mut Vec<Func>) {
    let lines: Vec<&str> = text.lines().collect();
    // Echo takes the handler first and its middleware after it; the others take the handler last.
    let handler_first = text.contains("labstack/echo");
    let mut n = 0;
    while n < lines.len() {
        let line = lines[n];
        let Some(sig) = line.strip_prefix("func ") else {
            n += 1;
            continue;
        };
        let sig = if sig.starts_with('(') { sig.find(')').map(|i| sig[i + 1..].trim_start()).unwrap_or(sig) } else { sig };
        let name = ident(sig).to_string();
        let params = sig[name.len()..].strip_prefix('(').and_then(|_| balanced(sig, name.len())).map(|(inner, _)| inner).unwrap_or_default();
        let mut f = Func { file: rel.to_string(), name, ..Func::default() };
        let mut typed: Vec<(usize, String)> = Vec::new();
        let parts = split_top(params, b',');
        for (i, p) in parts.iter().enumerate() {
            let mut words = p.split_whitespace();
            let (Some(var), kind) = (words.next(), words.next()) else { continue };
            let kind = kind.or_else(|| parts[i + 1..].iter().find_map(|later| later.split_whitespace().nth(1))).unwrap_or_default();
            if ROUTER_TYPES.iter().any(|t| kind.trim_start_matches('*') == *t) {
                typed.push((i, var.to_string()));
            }
        }
        for (i, var) in typed {
            f.vars.insert(var, Var::Param(i));
        }
        let mut depth = depth_change(line);
        let mut scopes: Vec<(i32, String, String)> = Vec::new();
        let mut counter = 0;
        n += 1;
        while n < lines.len() && depth > 0 {
            let raw = lines[n];
            let t = raw.trim();
            let at = n as u32 + 1;
            let before = depth;
            depth += depth_change(raw);
            n += 1;
            if t.starts_with("//") || t.is_empty() {
                scopes.retain(|(d, _, _)| *d <= depth);
                continue;
            }
            let resolve = |name: &str, scopes: &[(i32, String, String)]| scopes.iter().rev().find(|(_, var, _)| var == name).map(|(_, _, synthetic)| synthetic.clone()).unwrap_or_else(|| name.to_string());
            if let Some((left, right)) = t.split_once(":=").or_else(|| t.split_once(" = ").filter(|(l, _)| l.starts_with("var ") || l.chars().all(|c| is_ident(c) || c == ' ')))
                && !right.contains(".Route(")
            {
                let var = last_ident(left.split(',').next().unwrap_or(left)).to_string();
                if NEW_ROUTER.iter().any(|k| right.contains(k)) && !right.contains(".Group(") {
                    match right.find(".PathPrefix(").and_then(|i| balanced(right, i + 11)).and_then(|(inner, _)| str_lit(inner)) {
                        Some(prefix) => {
                            f.vars.insert(format!("{var}#root"), Var::Root);
                            f.vars.insert(var.clone(), Var::Group { base: format!("{var}#root"), prefix, auth: Vec::new() });
                        }
                        None => {
                            f.vars.insert(var, Var::Root);
                        }
                    }
                    continue;
                }
                if let Some((base, prefix)) = router_expr(right.trim_end_matches('{').trim()) {
                    let base = resolve(&base, &scopes);
                    if f.vars.contains_key(&base) && (right.contains(".Group(") || right.contains(".PathPrefix(") || right.contains(".With(")) {
                        let auth = right.find(".Group(").and_then(|i| balanced(right, i + 6)).map(|(inner, _)| guard_names(&split_top(inner, b',').into_iter().skip(1).collect::<Vec<_>>())).unwrap_or_default();
                        f.vars.insert(var, Var::Group { base, prefix, auth });
                        continue;
                    }
                }
            }
            if let Some(routes) = chained_route(t, at) {
                let var = resolve(ident(t), &scopes);
                if f.vars.contains_key(&var) {
                    f.routes.extend(routes.into_iter().map(|r| Route { var: var.clone(), ..r }));
                    continue;
                }
            }
            for (i, _) in t.match_indices('(') {
                let head = &t[..i];
                let Some((target, method)) = head.rsplit_once('.') else {
                    let callee = last_ident(head);
                    if !callee.is_empty() && callee == head.trim_start_matches("go ").trim_start_matches("defer ").trim() {
                        record_call(t, i, None, callee, &mut f, &scopes);
                    }
                    continue;
                };
                // `note.New().Register(api)`: a method of what the call before it made.
                if target.ends_with(')') && method.chars().all(is_ident) && !f.vars.contains_key(&resolve(ident(target), &scopes)) {
                    record_call(t, i, Some(ident(target)), method, &mut f, &scopes);
                    continue;
                }
                let base = last_ident(target);
                if base.is_empty() || !method.chars().all(is_ident) {
                    continue;
                }
                let inner = balanced(t, i).map(|(inner, _)| inner).unwrap_or(&t[i + 1..]);
                let args = split_top(inner.trim_end_matches('{').trim_end_matches(['(', ' ']), b',');
                let statement = target.trim_start_matches("go ").trim_start_matches("defer ").trim_start_matches("return ");
                let chain = router_expr(statement).or_else(|| router_expr(target.rsplit([' ', '\t', '(', ',']).next().unwrap_or(target)));
                let (var, inline) = match &chain {
                    Some((b, p)) => (resolve(b, &scopes), p.clone()),
                    None => (resolve(base, &scopes), String::new()),
                };
                let known = f.vars.contains_key(&var) || (var == "http" && ["HandleFunc", "Handle"].contains(&method));
                if !known {
                    if target.chars().all(|c| is_ident(c) || c == '.') {
                        record_call(t, i, Some(base), method, &mut f, &scopes);
                    }
                    continue;
                }
                let scoped = t.contains("func(") && t.trim_end().ends_with('{');
                match method {
                    "Route" | "Group" if scoped => {
                        let prefix = if method == "Route" { args.first().and_then(|a| str_lit(a)).unwrap_or_default() } else { String::new() };
                        let inner_var = t[i..].find("func(").map(|p| ident(&t[i + p + 5..]).to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| base.to_string());
                        counter += 1;
                        let synthetic = format!("{inner_var}#{counter}");
                        f.vars.insert(synthetic.clone(), Var::Group { base: var.clone(), prefix: format!("{inline}{prefix}"), auth: Vec::new() });
                        scopes.push((before + 1, inner_var, synthetic));
                    }
                    "Mount" => {
                        if let (Some(prefix), Some(what)) = (args.first().and_then(|a| str_lit(a)), args.get(1)) {
                            let callee = last_ident(what.split('(').next().unwrap_or(what));
                            match router_expr(what).filter(|(b, _)| f.vars.contains_key(&resolve(b, &scopes))) {
                                Some((b, extra)) => {
                                    let child = resolve(&b, &scopes);
                                    f.vars.insert(format!("{child}@mount"), Var::Group { base: var.clone(), prefix: format!("{inline}{prefix}{extra}"), auth: Vec::new() });
                                    f.mounts.push((var.clone(), format!("{inline}{prefix}"), format!("={child}")));
                                }
                                None => f.mounts.push((var.clone(), format!("{inline}{prefix}"), callee.to_string())),
                            }
                        }
                    }
                    "Use" => {
                        for g in guard_names(&args) {
                            f.guards.push((var.clone(), g));
                        }
                    }
                    _ => {
                        let Some((_, verb)) = VERBS.iter().find(|(m, _)| *m == method) else { continue };
                        let (verb, path_at) = if method == "Method" || method == "MethodFunc" { (args.first().and_then(|a| str_lit(a)).unwrap_or_default(), 1) } else { (verb.to_string(), 0) };
                        let Some(mut path) = args.get(path_at).and_then(|a| str_lit(a)) else { continue };
                        let mut verb = verb;
                        if let Some((m, p)) = path.split_once(' ').filter(|(m, _)| m.chars().all(|c| c.is_ascii_uppercase())) {
                            verb = m.to_string();
                            path = p.trim().to_string();
                        }
                        if verb.is_empty() {
                            let after = &t[i..];
                            verb = after.find(".Methods(").and_then(|m| balanced(after, m + 8)).map(|(inner, _)| methods_in(inner).join(",")).filter(|m| !m.is_empty()).unwrap_or_else(|| "ANY".to_string());
                        }
                        let rest = &args[(path_at + 1).min(args.len())..];
                        let (last, others) = if handler_first { (rest.first(), rest.get(1..).unwrap_or_default()) } else { (rest.last(), &rest[..rest.len().saturating_sub(1)]) };
                        let (handler, wrapped) = last.map(|a| unwrapped(a)).unwrap_or_default();
                        let auth = [guard_names(others), wrapped].concat();
                        for v in verb.split(',') {
                            f.routes.push(Route { var: var.clone(), method: v.to_string(), path: format!("{inline}{path}"), handler: handler.clone(), auth: auth.clone(), line: at });
                        }
                        break;
                    }
                }
            }
            scopes.retain(|(d, _, _)| *d <= depth);
        }
        out.push(f);
    }
}

fn record_call(t: &str, open: usize, qualifier: Option<&str>, callee: &str, f: &mut Func, scopes: &[(i32, String, String)]) {
    let Some((inner, _)) = balanced(t, open) else { return };
    let resolve = |name: &str| scopes.iter().rev().find(|(_, var, _)| var == name).map(|(_, _, s)| s.clone()).unwrap_or_else(|| name.to_string());
    let args: Vec<Option<(String, String, Vec<String>)>> = split_top(inner, b',').iter().map(|a| guarded_router(a).map(|(b, p, g)| (resolve(&b), p, g)).filter(|(b, _, _)| f.vars.contains_key(b))).collect();
    if args.iter().any(Option::is_some) {
        f.calls.push(Call { qualifier: qualifier.map(String::from), callee: callee.to_string(), args });
    }
}

struct Program {
    funcs: Vec<Func>,
}

impl Program {
    fn package(&self, f: usize) -> &str {
        file_name(dir_of(&self.funcs[f].file))
    }

    /// The functions a call means: by package when it names one, else the ones beside the caller, else all of that name.
    fn callees(&self, caller: usize, call: &Call) -> Vec<usize> {
        let named: Vec<usize> = (0..self.funcs.len()).filter(|i| self.funcs[*i].name == call.callee).collect();
        if let Some(q) = &call.qualifier {
            let q = q.to_lowercase();
            let by_package: Vec<usize> = named.iter().copied().filter(|i| !self.package(*i).is_empty() && q.contains(&self.package(*i).to_lowercase())).collect();
            if !by_package.is_empty() {
                return by_package;
            }
        }
        let beside: Vec<usize> = named.iter().copied().filter(|i| dir_of(&self.funcs[*i].file) == dir_of(&self.funcs[caller].file)).collect();
        if beside.is_empty() { named } else { beside }
    }

    /// Every prefix a router variable of a function ends up under, with the guards along the way.
    fn prefixes(&self, f: usize, var: &str, depth: u8) -> Vec<(String, Vec<String>)> {
        let root = vec![(String::new(), Vec::new())];
        if depth > 6 {
            return root;
        }
        let func = &self.funcs[f];
        let own: Vec<String> = func.guards.iter().filter(|(v, _)| v == var).map(|(_, g)| g.clone()).collect();
        let with_own = |list: Vec<(String, Vec<String>)>| -> Vec<(String, Vec<String>)> { list.into_iter().map(|(p, a)| (p, [a, own.clone()].concat())).collect() };
        match func.vars.get(var) {
            Some(Var::Group { base, prefix, auth }) => with_own(self.prefixes(f, base, depth + 1).into_iter().map(|(p, a)| (format!("{p}{prefix}"), [a, auth.clone()].concat())).collect()),
            Some(Var::Param(i)) => {
                let mut out: Vec<(String, Vec<String>)> = Vec::new();
                for (g, caller) in self.funcs.iter().enumerate() {
                    for call in &caller.calls {
                        let Some(Some((arg, extra, guarded))) = call.args.get(*i) else { continue };
                        if !self.callees(g, call).contains(&f) {
                            continue;
                        }
                        for (p, a) in self.prefixes(g, arg, depth + 1) {
                            let found = (format!("{p}{extra}"), [a, guarded.clone()].concat());
                            if !out.contains(&found) && out.len() < 6 {
                                out.push(found);
                            }
                        }
                    }
                }
                with_own(if out.is_empty() { root } else { out })
            }
            Some(Var::Root) => {
                if let Some(Var::Group { .. }) = func.vars.get(&format!("{var}@mount")) {
                    return with_own(self.prefixes(f, &format!("{var}@mount"), depth + 1));
                }
                let mut out: Vec<(String, Vec<String>)> = Vec::new();
                for (g, caller) in self.funcs.iter().enumerate() {
                    for (on, prefix, _) in caller.mounts.iter().filter(|(_, _, c)| *c == func.name) {
                        for (p, a) in self.prefixes(g, on, depth + 1) {
                            let found = (format!("{p}{prefix}"), a);
                            if !out.contains(&found) && out.len() < 6 {
                                out.push(found);
                            }
                        }
                    }
                }
                with_own(if out.is_empty() { root } else { out })
            }
            None => root,
        }
    }
}

fn models(rel: &str, text: &str, names: &[String], out: &mut Found) {
    let lines: Vec<&str> = text.lines().collect();
    for (n, line) in lines.iter().enumerate() {
        let Some(name) = line.strip_prefix("type ").filter(|l| l.trim_end().ends_with("struct {")).map(ident) else { continue };
        if !names.iter().any(|m| m == name) {
            continue;
        }
        let body: Vec<&str> = lines[n + 1..].iter().take_while(|l| !l.starts_with('}')).copied().collect();
        let table = text.find(&format!("{name}) TableName()")).and_then(|at| strings(clip(&text[at..], 200)).into_iter().next()).unwrap_or_else(|| plural(&snake(name)));
        let mut relations: Vec<Relation> = Vec::new();
        let mut columns = 0;
        for field in body.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with("//")) {
            let mut words = field.split_whitespace();
            let (Some(first), kind) = (words.next(), words.next()) else { continue };
            let Some(kind) = kind.filter(|k| !k.starts_with('`')) else {
                continue;
            };
            let target = kind.trim_start_matches("[]").trim_start_matches('*');
            let target = target.rsplit('.').next().unwrap_or(target);
            if names.iter().any(|m| m == target) {
                let relation = if field.contains("many2many") { RelationKind::ManyToMany } else if kind.starts_with("[]") { RelationKind::HasMany } else if body.iter().any(|l| l.trim().starts_with(&format!("{first}ID "))) { RelationKind::BelongsTo } else { RelationKind::HasOne };
                if !relations.iter().any(|r| r.to == target) {
                    relations.push(Relation { to: target.to_string(), kind: relation });
                }
            } else {
                columns += 1;
            }
        }
        out.frameworks.insert("GORM");
        out.tables.push(Table { name: table, entity: name.to_string(), file: rel.to_string(), line: n as u32 + 1, columns, relations });
    }
}

fn jobs_and_calls(rel: &str, text: &str, out: &mut Found) {
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("//") {
            continue;
        }
        let at = n as u32 + 1;
        if let Some(i) = t.find(".AddFunc(")
            && let Some((inner, _)) = balanced(t, i + 8)
        {
            let args = split_top(inner, b',');
            if let Some(spec) = args.first().and_then(|a| str_lit(a)) {
                out.jobs.push(Job { name: args.get(1).map(|a| handler_name(a)).filter(|h| !h.is_empty()).unwrap_or_else(|| file_name(rel).trim_end_matches(".go").to_string()), kind: JobKind::Cron, schedule: Some(spec), file: rel.to_string(), line: at });
            }
        }
        for marker in ["Topic:", ".Subscribe(", ".Consume(", ".QueueSubscribe("] {
            if let Some(i) = t.find(marker)
                && let Some(name) = strings(&t[i..]).into_iter().next().filter(|s| !s.is_empty())
                && (marker != "Topic:" || text.contains("NewReader(") || text.contains("ConsumerGroup"))
            {
                out.jobs.push(Job { name: name.clone(), kind: JobKind::Consumer, schedule: Some(name), file: rel.to_string(), line: at });
            }
        }
        for (marker, via, kind) in [("http.Get(", "net/http", CallKind::Http), ("http.Post(", "net/http", CallKind::Http), ("http.NewRequest(", "net/http", CallKind::Http), ("http.NewRequestWithContext(", "net/http", CallKind::Http), ("resty.New(", "resty", CallKind::Http), ("kafka.NewWriter(", "kafka", CallKind::Queue), ("sarama.NewSyncProducer(", "kafka", CallKind::Queue), ("sqs.NewFromConfig(", "aws sqs", CallKind::Queue)] {
            if t.contains(marker) {
                out.call(ExternalCall { kind, via: via.to_string(), target: host_in(t), file: rel.to_string(), line: at });
            }
        }
    }
}

/// `Prefix = "/api"` in a `const` or `var`, without the names two packages give different values.
fn path_consts(files: &[(&str, &str)]) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut clashing: Vec<String> = Vec::new();
    for _ in 0..3 {
        for line in files.iter().flat_map(|(_, text)| text.lines()).filter(|l| l.contains("\"/") && l.contains('=') && !l.contains(":=")) {
            let line = line.trim().trim_start_matches("const ").trim_start_matches("var ");
            let name = ident(line);
            let Some((kind, value)) = line[name.len()..].split_once('=') else { continue };
            if name.is_empty() || !["", "string"].contains(&kind.trim()) || value.starts_with('=') {
                continue;
            }
            let value = joined(&with_values(value, &out));
            let Some(path) = str_lit(&value).filter(|v| v.starts_with('/') && value.trim().ends_with('"')) else { continue };
            match out.get(name) {
                Some(old) if *old != path => clashing.push(name.to_string()),
                _ => {
                    out.insert(name.to_string(), path);
                }
            }
        }
    }
    out.retain(|k, _| !clashing.contains(k));
    out
}

/// A line with its path constants, `paths.Orders` or `prefix`, as the text they stand for.
fn with_values(line: &str, consts: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(|c: char| c == '"' || c == '`' || c.is_alphabetic() || c == '_') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with(['"', '`']) {
            let end = string_end(rest, 0).max(1);
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let end = rest.find(|c: char| !is_ident(c) && c != '.').unwrap_or(rest.len());
        let word = &rest[..end];
        let whole = !out.ends_with('.') && !rest[end..].starts_with(['(', ':']) && word.matches('.').count() < 2;
        match consts.get(last_ident(word)).filter(|_| whole) {
            Some(v) => out.push_str(&format!("\"{v}\"")),
            None => out.push_str(word),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// `"/api" + "/v1"` as one string.
fn joined(line: &str) -> String {
    let mut out = line.to_string();
    while let Some(at) = out.find("\" + \"") {
        out.replace_range(at..at + 5, "");
    }
    out
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    let files: Vec<(&str, &str)> = src.of(&["go"]).filter(|(rel, _)| !super::is_test(rel)).collect();
    if files.is_empty() {
        return;
    }
    let consts = path_consts(&files);
    let mut funcs = Vec::new();
    for (rel, text) in &files {
        if ROUTER_TYPES.iter().any(|t| text.contains(t)) || NEW_ROUTER.iter().any(|k| text.contains(k)) || text.contains("http.HandleFunc(") || text.contains("http.Handle(") {
            let text = if consts.is_empty() { text.to_string() } else { text.lines().map(|l| joined(&with_values(l, &consts))).collect::<Vec<_>>().join("\n") };
            parse(rel, &text, &mut funcs);
        }
    }
    let program = Program { funcs };
    for (i, f) in program.funcs.iter().enumerate() {
        for route in &f.routes {
            for (prefix, above) in program.prefixes(i, &route.var, 0) {
                let mut auth = above;
                for a in &route.auth {
                    if !auth.contains(a) {
                        auth.push(a.clone());
                    }
                }
                out.endpoints.push(Endpoint { method: route.method.clone(), path: join(&prefix, &route.path), file: f.file.clone(), line: route.line, handler: route.handler.clone(), auth, ..Endpoint::default() });
            }
        }
        if !f.routes.is_empty() {
            let text = src.get(&f.file).unwrap_or_default();
            let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
            out.frameworks.insert(if has(&["gin-gonic", "gin.Context", "gin.RouterGroup", "gin.Default", "gin.New", "gin.Engine"]) {
                "Gin"
            } else if has(&["go-chi", "chi.Router", "chi.NewRouter"]) {
                "chi"
            } else if has(&["labstack/echo", "echo.Context", "echo.New", "echo.Group"]) {
                "Echo"
            } else if has(&["gorilla/mux", "mux.NewRouter"]) {
                "gorilla/mux"
            } else if has(&["gofiber", "fiber.Ctx", "fiber.New", "fiber.Router"]) {
                "Fiber"
            } else {
                "net/http"
            });
        }
    }
    let mut names: Vec<String> = Vec::new();
    for (_, text) in &files {
        for (n, line) in text.lines().enumerate() {
            let Some(name) = line.strip_prefix("type ").filter(|l| l.trim_end().ends_with("struct {")).map(ident) else { continue };
            let body: String = text.lines().skip(n + 1).take_while(|l| !l.starts_with('}')).collect::<Vec<_>>().join("\n");
            if body.contains("gorm.Model") || body.contains("gorm:\"") || text.contains(&format!("{name}) TableName()")) {
                names.push(name.to_string());
            }
        }
    }
    for (rel, text) in &files {
        if !names.is_empty() && text.contains("struct {") {
            models(rel, text, &names, out);
        }
        jobs_and_calls(rel, text, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;
    use tl_core::domains::{JobKind, Relation, RelationKind};

    fn rows(files: &[(&str, &str)]) -> Vec<String> {
        let mut rows: Vec<String> = scan(files).endpoints.into_iter().map(|e| format!("{} {} {}:{} {} [{}]", e.method, e.path, e.file, e.line, e.handler, e.auth.join(","))).collect();
        rows.sort();
        rows
    }

    #[test]
    fn gin_groups_followed_into_the_functions_they_are_passed_to() {
        let files = [
            ("go.mod", "module example.com/shop\nrequire github.com/gin-gonic/gin v1.10.0\n"),
            ("cmd/api/main.go", "package main\n\nimport \"github.com/gin-gonic/gin\"\n\nfunc main() {\n\tr := gin.Default()\n\tr.GET(\"/health\", health)\n\tv1 := r.Group(\"/api/v1\")\n\tv1.Use(AuthRequired())\n\t{\n\t\tuser.RegisterRoutes(v1.Group(\"/users\"))\n\t\torder.RegisterRoutes(v1)\n\t}\n\tr.Run()\n}\n"),
            ("internal/user/handler.go", "package user\n\nimport \"github.com/gin-gonic/gin\"\n\nfunc RegisterRoutes(rg *gin.RouterGroup) {\n\trg.GET(\"\", list)\n\trg.GET(\"/:id\", get)\n\tadmin := rg.Group(\"/admin\", RequireAdmin())\n\tadmin.DELETE(\"/:id\", remove)\n}\n"),
            ("internal/order/handler.go", "package order\n\nfunc RegisterRoutes(rg *gin.RouterGroup) {\n\torders := rg.Group(\"/orders\")\n\torders.POST(\"\", h.Create)\n}\n"),
            ("internal/user/handler_test.go", "package user\nfunc TestX(t *testing.T) { r := gin.New(); r.GET(\"/nope\", x) }\n"),
        ];
        assert_eq!(
            rows(&files),
            vec![
                "DELETE /api/v1/users/admin/:id internal/user/handler.go:9 remove [AuthRequired,RequireAdmin]",
                "GET /api/v1/users internal/user/handler.go:6 list [AuthRequired]",
                "GET /api/v1/users/:id internal/user/handler.go:7 get [AuthRequired]",
                "GET /health cmd/api/main.go:7 health []",
                "POST /api/v1/orders internal/order/handler.go:5 h.Create [AuthRequired]",
            ]
        );
        assert_eq!(scan(&files).frameworks, vec!["Gin"]);
    }

    #[test]
    fn chi_nested_routes_mounts_and_plain_net_http() {
        let chi = [
            ("go.mod", "module example.com/api\nrequire github.com/go-chi/chi/v5 v5.0.0\n"),
            ("server/routes.go", "package server\n\nimport \"github.com/go-chi/chi/v5\"\n\nfunc Routes() http.Handler {\n\tr := chi.NewRouter()\n\tr.Get(\"/\", index)\n\tr.Route(\"/articles\", func(r chi.Router) {\n\t\tr.With(paginate).Get(\"/\", listArticles)\n\t\tr.Route(\"/{articleID}\", func(r chi.Router) {\n\t\t\tr.Use(ArticleCtx)\n\t\t\tr.Get(\"/\", getArticle)\n\t\t\tr.Put(\"/\", updateArticle)\n\t\t})\n\t})\n\tr.Mount(\"/admin\", adminRouter())\n\treturn r\n}\n\nfunc adminRouter() http.Handler {\n\tr := chi.NewRouter()\n\tr.Use(AdminOnly)\n\tr.Method(\"POST\", \"/purge\", purgeHandler)\n\treturn r\n}\n"),
        ];
        assert_eq!(
            rows(&chi),
            vec![
                "GET / server/routes.go:7 index []",
                "GET /articles/ server/routes.go:9 listArticles []",
                "GET /articles/{articleID}/ server/routes.go:12 getArticle []",
                "POST /admin/purge server/routes.go:23 purgeHandler [AdminOnly]",
                "PUT /articles/{articleID}/ server/routes.go:13 updateArticle []",
            ]
        );
        let plain = [
            ("go.mod", "module example.com/plain\n"),
            ("main.go", "package main\n\nfunc main() {\n\tmux := http.NewServeMux()\n\tmux.HandleFunc(\"GET /items/{id}\", getItem)\n\tmux.HandleFunc(\"/legacy\", legacy)\n\thttp.HandleFunc(\"/ping\", ping)\n\tapi := mux2.NewRouter().PathPrefix(\"/api\").Subrouter()\n\tapi.HandleFunc(\"/things\", things).Methods(\"GET\", \"POST\")\n}\n"),
        ];
        assert_eq!(
            rows(&plain),
            vec![
                "ANY /legacy main.go:6 legacy []",
                "ANY /ping main.go:7 ping []",
                "GET /api/things main.go:9 things []",
                "GET /items/{id} main.go:5 getItem []",
                "POST /api/things main.go:9 things []",
            ]
        );
    }

    #[test]
    fn gorm_models_cron_jobs_and_outside_calls() {
        let found = scan(&[
            ("go.mod", "module example.com/shop\n"),
            ("internal/model/order.go", "package model\n\ntype Order struct {\n\tgorm.Model\n\tTotal      int64\n\tCustomerID uint\n\tCustomer   Customer\n\tLines      []OrderLine\n\tTags       []Tag `gorm:\"many2many:order_tags;\"`\n}\n\ntype OrderLine struct {\n\tID      uint `gorm:\"primaryKey\"`\n\tOrderID uint\n}\n\ntype Customer struct {\n\tgorm.Model\n\tName string\n}\n\nfunc (Customer) TableName() string { return \"clients\" }\n\ntype Tag struct {\n\tgorm.Model\n}\n\ntype Plain struct {\n\tX int\n}\n"),
            ("internal/jobs/cron.go", "package jobs\n\nfunc Start(c *cron.Cron) {\n\tc.AddFunc(\"0 3 * * *\", purge)\n\tresp, _ := http.Get(\"https://api.partner.example/ping\")\n}\n"),
        ]);
        let t = |entity: &str| found.tables.iter().find(|t| t.entity == entity).unwrap_or_else(|| panic!("{entity} in {:?}", found.tables)).clone();
        let rel = |to: &str, kind| Relation { to: to.to_string(), kind };
        assert_eq!((t("Order").name, t("Order").line, t("Order").columns), ("orders".to_string(), 3, 2));
        assert_eq!(t("Order").relations, vec![rel("Customer", RelationKind::BelongsTo), rel("OrderLine", RelationKind::HasMany), rel("Tag", RelationKind::ManyToMany)]);
        assert_eq!((t("OrderLine").name, t("Customer").name), ("order_lines".to_string(), "clients".to_string()));
        assert!(found.tables.iter().all(|t| t.entity != "Plain"));
        assert_eq!(found.jobs.iter().map(|j| (j.name.as_str(), j.kind, j.schedule.as_deref())).collect::<Vec<_>>(), vec![("purge", JobKind::Cron, Some("0 3 * * *"))]);
        assert_eq!(found.calls.iter().map(|c| (c.via.as_str(), c.target.as_deref())).collect::<Vec<_>>(), vec![("net/http", Some("api.partner.example"))]);
    }
}
