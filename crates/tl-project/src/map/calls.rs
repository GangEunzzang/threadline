//! Reads a client app's code for the requests it makes to a backend: `fetch`, axios and ky instances, request
//! config objects (RTK Query, generated OpenAPI clients), SWR keys and XHR. Nothing is run; a call is found by its
//! shape and its URL resolved from literals, templates, constants and env files. Each call is then followed up the
//! import graph, name by name, to the screens whose code reaches it.

use super::journeys::Index;
use super::routes::{is_test, rel};
use crate::domains::text::{balanced, clip, is_ident, last_ident, line_at, line_starts, name_before, prop, split_top, str_lit, without_comments, words, Quoted};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;
use tl_core::api_links::{split_base, tidy_path, ClientCall, ClientScan, MAX_CALLS};
use tl_core::map::FeatureMap;
use tl_core::ScanScope;

const CODE: &[&str] = &["ts", "tsx", "js", "jsx", "mjs", "vue", "svelte"];
const MAX_FILES: usize = 15_000;
const MAX_FILE: u64 = 600_000;
const DEPTH: usize = 12;
const HOPS: usize = 8;
const ENV_FILES: &[&str] = &[".env", ".env.local", ".env.development", ".env.development.local", ".env.example", ".env.sample", ".env.staging", ".env.production"];
/// Things with `.get('/…')` that are not HTTP clients: servers, maps, headers, mock handlers.
const NOT_CLIENTS: &[&str] = &[
    "router", "app", "server", "route", "routes", "express", "fastify", "hono", "koa", "headers", "params", "searchparams", "query", "cookies", "formdata", "map", "cache", "storage", "localstorage", "sessionstorage", "store", "state", "form", "res", "req", "response", "ctx", "context",
    "event", "registry", "rest", "nock", "msw", "handlers", "worker", "router_", "r", "e", "urlsearchparams", "url", "set", "session", "i18n", "config", "env", "process", "reflect", "object", "navigation", "history",
];
const ASSETS: &[&str] = &[".png", ".jpg", ".jpeg", ".svg", ".gif", ".webp", ".css", ".js", ".html", ".txt", ".md", ".ico", ".woff", ".woff2", ".map", ".wasm", ".mp4", ".mp3"];

#[derive(Clone, Debug, PartialEq)]
struct Url {
    base: Option<String>,
    host: Option<String>,
    path: String,
    /// The URL started at the site root or named where it goes, so it can stand without a client's base URL.
    rooted: bool,
}

/// Values the code can name: env files and string constants.
#[derive(Default)]
struct Values {
    env: HashMap<String, String>,
    consts: HashMap<String, String>,
}

fn base_like(name: &str) -> bool {
    let n = name.to_lowercase();
    ["url", "base", "host", "api", "endpoint", "origin", "server", "backend", "prefix", "root"].iter().any(|w| n.contains(w))
}

impl Values {
    /// The string an expression stands for, when literals, constants and env files are enough to tell.
    fn resolve(&self, expr: &str, depth: u8) -> Option<String> {
        let expr = expr.trim().trim_end_matches(';').trim();
        let expr = expr.strip_suffix(" as string").unwrap_or(expr).trim_end_matches('!');
        if depth > 5 || expr.is_empty() {
            return None;
        }
        for op in ["??", "||"] {
            if let Some((left, right)) = expr.split_once(op) {
                return self.resolve(left, depth + 1).filter(|v| !v.is_empty()).or_else(|| self.resolve(right, depth + 1));
            }
        }
        if expr.starts_with(['\'', '"']) {
            return str_lit(expr);
        }
        if expr.starts_with('`') {
            let mut out = String::new();
            for part in template_parts(expr) {
                match part {
                    Part::Text(t) => out.push_str(&t),
                    Part::Expr(e) => out.push_str(&self.resolve(&e, depth + 1)?),
                }
            }
            return Some(out);
        }
        let terms = split_top(expr, b'+');
        if terms.len() > 1 {
            let mut out = String::new();
            for t in terms {
                out.push_str(&self.resolve(t, depth + 1)?);
            }
            return Some(out);
        }
        if !expr.chars().all(|c| is_ident(c) || ".?$[]'\"".contains(c)) {
            return None;
        }
        let name = last_ident(expr);
        self.env.get(name).cloned().or_else(|| self.consts.get(name).and_then(|raw| self.resolve(raw, depth + 1)))
    }
}

enum Part {
    Text(String),
    Expr(String),
}

fn template_parts(lit: &str) -> Vec<Part> {
    let body = lit.trim().trim_start_matches('`');
    let body = body.strip_suffix('`').unwrap_or(body);
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let (mut i, mut start) = (0, 0);
    while i < bytes.len() {
        if bytes[i] == b'$' && bytes.get(i + 1) == Some(&b'{') {
            if i > start {
                out.push(Part::Text(body[start..i].to_string()));
            }
            match balanced(body, i + 1) {
                Some((inner, end)) => {
                    out.push(Part::Expr(inner.to_string()));
                    i = end;
                }
                None => return out,
            }
            start = i;
        } else {
            i += 1;
        }
    }
    if start < bytes.len() {
        out.push(Part::Text(body[start..].to_string()));
    }
    out
}

fn parts_of(expr: &str) -> Vec<Part> {
    let mut out = Vec::new();
    for term in split_top(expr, b'+') {
        if term.starts_with('`') {
            out.extend(template_parts(term));
        } else if term.starts_with(['\'', '"']) {
            out.push(Part::Text(str_lit(term).unwrap_or_default()));
        } else {
            out.push(Part::Expr(term.to_string()));
        }
    }
    out
}

fn param(expr: &str) -> String {
    let name = last_ident(expr.trim().trim_end_matches(')').trim_end_matches('('));
    if name.is_empty() || expr.contains('(') && !expr.trim_end().ends_with(')') {
        "{}".to_string()
    } else {
        format!("{{{name}}}")
    }
}

/// The URL an argument stands for. `bare` allows a path with no leading slash, as clients with a base URL take.
fn url_of(expr: &str, values: &Values, bare: bool) -> Option<Url> {
    let expr = expr.trim();
    let expr = expr.strip_prefix("await ").unwrap_or(expr).trim();
    if expr.is_empty() || expr.len() > 600 {
        return None;
    }
    let parts = parts_of(expr);
    if !parts.iter().any(|p| matches!(p, Part::Text(_))) {
        return None;
    }
    let mut text = String::new();
    let (mut base, mut unknown_base) = (None, false);
    for (i, part) in parts.iter().enumerate() {
        match part {
            Part::Text(t) => text.push_str(t),
            Part::Expr(e) if i == 0 => match values.resolve(e, 0) {
                Some(v) if v.starts_with("http") || v.starts_with('/') || v.is_empty() => base = Some(v),
                Some(v) => text.push_str(&v),
                None if base_like(last_ident(e)) => unknown_base = true,
                None => return None,
            },
            Part::Expr(e) => match values.resolve(e, 0).filter(|v| v.starts_with('/') && !text.ends_with('/')) {
                Some(v) => text.push_str(&v),
                None => text.push_str(&param(e)),
            },
        }
    }
    if text.contains(char::is_whitespace) || text.contains("://") && !text.starts_with("http") {
        return None;
    }
    let (mut path, mut host, mut base_path) = (text.clone(), None, None);
    let mut rooted = text.starts_with('/') || base.is_some() || unknown_base;
    if text.starts_with("http://") || text.starts_with("https://") {
        let (p, h) = split_base(&text);
        path = if p.is_empty() { "/".to_string() } else { p };
        host = h;
        rooted = true;
    } else if let Some(b) = &base {
        let (p, h) = split_base(b);
        host = h;
        base_path = Some(p);
    }
    if !rooted && !bare {
        return None;
    }
    let path = tidy_path(&path);
    let lower = path.to_lowercase();
    if ASSETS.iter().any(|a| lower.ends_with(a)) || path == "/" && base_path.as_deref().unwrap_or("").is_empty() {
        return None;
    }
    Some(Url { base: base_path, host, path, rooted })
}

fn verb(word: &str) -> Option<&'static str> {
    match word.to_ascii_lowercase().as_str() {
        "get" => Some("GET"),
        "post" => Some("POST"),
        "put" => Some("PUT"),
        "patch" => Some("PATCH"),
        "delete" | "del" => Some("DELETE"),
        "head" => Some("HEAD"),
        "options" => Some("OPTIONS"),
        _ => None,
    }
}

/// The method an options object names: a literal verb, `ANY` when it is decided at run time, `GET` when absent.
fn method_in(object: &str) -> &'static str {
    let inner = object.trim().strip_prefix('{').and_then(|o| o.strip_suffix('}')).unwrap_or(object);
    match prop(inner, "method") {
        Some(v) => str_lit(v).and_then(|m| verb(&m)).unwrap_or("ANY"),
        None if split_top(inner, b',').iter().any(|p| p.trim() == "method" || p.trim().starts_with("...")) => "ANY",
        None => "GET",
    }
}

struct Raw {
    method: &'static str,
    url: Url,
    at: usize,
    /// RTK Query hooks generated for the endpoint the call sits in.
    hooks: Vec<String>,
}

/// HTTP clients made with a base URL, by the name they are bound to.
type Instances = HashMap<String, Option<String>>;

fn instances_in(text: &str, values: &Values, out: &mut Instances) {
    for maker in [".create(", ".extend(", "createClient(", "createClient<", "wretch("] {
        for (i, _) in text.match_indices(maker) {
            let line_start = text[..i].rfind('\n').map_or(0, |n| n + 1);
            let head = &text[line_start..i];
            let lib = last_ident(head.trim_end_matches('.'));
            if maker.starts_with('.') && !["axios", "ky", "got", "Axios"].contains(&lib) && !head.to_lowercase().contains("axios") && !head.contains("ky") {
                continue;
            }
            let Some(eq) = head.rfind('=') else { continue };
            let name = last_ident(head[..eq].trim_end().trim_end_matches(|c: char| c == ':' || c.is_whitespace()));
            let name = if name.is_empty() { last_ident(head[..eq].split(':').next().unwrap_or_default()) } else { name };
            if name.is_empty() {
                continue;
            }
            let open = text[i..].find('(').map(|p| i + p);
            let args = open.and_then(|o| balanced(text, o)).map(|(a, _)| a).unwrap_or_default();
            let base = if maker == "wretch(" {
                values.resolve(split_top(args, b',').first().copied().unwrap_or_default(), 0)
            } else {
                let object = args.trim().strip_prefix('{').and_then(|o| o.strip_suffix('}')).unwrap_or(args);
                ["baseURL", "baseUrl", "prefixUrl", "prefix"].iter().find_map(|k| prop(object, k)).and_then(|v| values.resolve(v, 0))
            };
            out.insert(name.to_string(), base);
        }
    }
}

fn file_base(text: &str, values: &Values) -> Option<String> {
    for marker in ["fetchBaseQuery(", "axios.defaults.baseURL"] {
        let Some(i) = text.find(marker) else { continue };
        if marker.ends_with('(') {
            let (args, _) = balanced(text, i + marker.len() - 1)?;
            let object = args.trim().strip_prefix('{').and_then(|o| o.strip_suffix('}')).unwrap_or(args);
            return prop(object, "baseUrl").and_then(|v| values.resolve(v, 0));
        }
        let rest = text[i + marker.len()..].trim_start().strip_prefix('=')?;
        return values.resolve(rest.split([';', '\n']).next().unwrap_or_default(), 0);
    }
    None
}

fn skip_generics(text: &str, at: usize) -> usize {
    if text.as_bytes().get(at) != Some(&b'<') {
        return at;
    }
    let mut depth = 0i32;
    for (i, b) in text.bytes().enumerate().skip(at).take(300) {
        match b {
            b'<' => depth += 1,
            b'>' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            b'(' | b';' | b'\n' => return at,
            _ => {}
        }
    }
    at
}

/// The expression `s` starts with: up to a comma, a closing bracket or a statement end outside every bracket and string.
fn expr_before_end(s: &str) -> &str {
    let bytes = s.as_bytes();
    let (mut depth, mut i) = (0i32, 0usize);
    while i < bytes.len() {
        match bytes[i] {
            q @ (b'"' | b'\'' | b'`') => {
                i += 1;
                while i < bytes.len() && bytes[i] != q {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth == 0 => return &s[..i],
            b')' | b']' | b'}' => depth -= 1,
            b',' | b';' if depth == 0 => return &s[..i],
            _ => {}
        }
        i += 1;
    }
    s
}

/// The object literal around `at`, braces included.
fn object_around(text: &str, at: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut i = at;
    let floor = at.saturating_sub(4_000);
    while i > floor {
        i -= 1;
        match bytes[i] {
            b'}' | b')' | b']' => depth += 1,
            b'{' if depth == 0 => return balanced(text, i).map(|(_, end)| &text[i..end]),
            b'{' | b'(' | b'[' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn with_base(mut url: Url, base: Option<&String>) -> Url {
    if url.base.is_none()
        && let Some(b) = base
    {
        let (p, h) = split_base(b);
        url.base = Some(p);
        url.host = url.host.or(h);
    }
    url
}

fn hooks_before(text: &str, at: usize) -> Vec<String> {
    let head = &text[..at];
    let found = [".query(", ".query<", ".mutation(", ".mutation<", ".infiniteQuery("].iter().filter_map(|m| head.rfind(m).map(|i| (i, *m))).max_by_key(|(i, _)| *i);
    let Some((i, kind)) = found else { return Vec::new() };
    let before = head[..i].trim_end();
    let before = &before[..before.len() - last_ident(before).len()];
    let name = last_ident(before.trim_end().trim_end_matches(':').trim_end());
    if name.is_empty() || !head[..i].trim_end().ends_with(is_ident) {
        return Vec::new();
    }
    let cap: String = name.chars().take(1).flat_map(char::to_uppercase).chain(name.chars().skip(1)).collect();
    if kind.starts_with(".mutation") {
        vec![format!("use{cap}Mutation")]
    } else {
        vec![format!("use{cap}Query"), format!("useLazy{cap}Query"), format!("use{cap}InfiniteQuery"), format!("useSuspense{cap}Query")]
    }
}

fn calls_in(text: &str, values: &Values, instances: &Instances, default_base: Option<&String>) -> Vec<Raw> {
    let mut out: Vec<Raw> = Vec::new();
    let rtk = text.contains("fetchBaseQuery") || text.contains("createApi(");
    let own_base = file_base(text, values);
    let fallback = own_base.as_ref().or(default_base);
    let bytes = text.as_bytes();
    let quoted = Quoted::of(text);

    for (open, _) in text.match_indices('(').filter(|(at, _)| !quoted.holds(*at)) {
        let mut end = open;
        if end > 0 && bytes[end - 1] == b'>' {
            let Some(lt) = text[..end].rfind('<') else { continue };
            if skip_generics(text, lt) == end {
                end = lt;
            }
        }
        let callee = name_before(text, end);
        if callee.is_empty() {
            continue;
        }
        let (receiver, word) = callee.rsplit_once('.').map_or(("", callee), |(r, w)| (r, w));
        let lower = word.to_lowercase();
        let Some((args, _)) = balanced(text, open) else { continue };
        let list = split_top(args, b',');
        let Some(first) = list.first() else { continue };
        if !receiver.is_empty() {
            if let Some(method) = verb(word) {
                let who = last_ident(receiver);
                if NOT_CLIENTS.contains(&who.to_lowercase().as_str()) {
                    continue;
                }
                let known = instances.get(who);
                let bare = known.is_some() || who == "ky" || who == "axios" || rtk;
                if let Some(url) = url_of(first, values, bare) {
                    let base = known.and_then(Option::as_ref).or(if who == "axios" || known.is_none() { fallback } else { None });
                    out.push(Raw { method, url: with_base(url, base), at: open, hooks: Vec::new() });
                }
                continue;
            }
            if word == "open"
                && list.len() >= 2
                && let Some(method) = str_lit(first).and_then(|m| verb(&m))
                && let Some(url) = url_of(list[1], values, false)
            {
                out.push(Raw { method, url: with_base(url, fallback), at: open, hooks: Vec::new() });
            }
            if !(lower.ends_with("fetch") && ["window", "globalThis", "self", "this"].contains(&last_ident(receiver))) && !instances.contains_key(word) {
                continue;
            }
        }
        if lower.starts_with("useswr") {
            let key = first.trim().strip_prefix("()").map(|r| r.trim_start().trim_start_matches("=>")).unwrap_or(first);
            let lit = key.find(['\'', '"', '`']).map(|i| &key[i..]).unwrap_or(key);
            let lit = split_top(lit, b':').first().copied().unwrap_or(lit);
            if let Some(url) = url_of(lit, values, false).filter(|u| u.rooted) {
                out.push(Raw { method: if lower.contains("mutation") { "ANY" } else { "GET" }, url: with_base(url, fallback), at: open, hooks: Vec::new() });
            }
            continue;
        }
        let fetch_like = lower.ends_with("fetch") || lower.ends_with("fetcher") || ["request", "apirequest", "http", "api", "client", "apiclient", "fetchjson", "fetchapi", "callapi"].contains(&lower.as_str()) || instances.contains_key(word);
        if fetch_like {
            let known = instances.get(word);
            if let Some(url) = url_of(first, values, known.is_some()) {
                let method = list.get(1).map_or("GET", |o| if o.trim().starts_with('{') { method_in(o) } else { "ANY" });
                let base = known.and_then(Option::as_ref).or(if lower == "fetch" { None } else { fallback });
                out.push(Raw { method, url: with_base(url, base), at: open, hooks: Vec::new() });
            }
            continue;
        }
        if receiver.is_empty()
            && let Some(method) = verb(word)
            && let Some(url) = url_of(first, values, false).filter(|u| u.rooted)
        {
            out.push(Raw { method, url: with_base(url, fallback), at: open, hooks: Vec::new() });
        }
    }

    for key in ["url", "path"] {
        for at in words(text, key) {
            let after = text[at + key.len()..].trim_start();
            let Some(value) = after.strip_prefix(':') else { continue };
            if !text[..at].trim_end().ends_with(['{', ',']) {
                continue;
            }
            let Some(object) = object_around(text, at) else { continue };
            let inner = &object[1..object.len() - 1];
            let method = prop(inner, "method").and_then(str_lit).and_then(|m| verb(&m));
            if key == "path" && method.is_none() {
                continue;
            }
            let value = expr_before_end(value);
            let value = value.split(".replace(").next().unwrap_or(value);
            let Some(url) = url_of(value, values, rtk) else { continue };
            let hooks = if rtk { hooks_before(text, at) } else { Vec::new() };
            out.push(Raw { method: method.unwrap_or_else(|| method_in(object)), url: with_base(url, fallback), at, hooks });
        }
    }

    for (at, _) in text.match_indices("localVarPath = ") {
        let rest = &text[at + "localVarPath = ".len()..];
        let value = rest.split(".replace(").next().unwrap_or(rest).lines().next().unwrap_or_default();
        let window = clip(rest, 800);
        let method = window.find("method: ").and_then(|i| str_lit(&window[i + 8..])).and_then(|m| verb(&m)).unwrap_or("ANY");
        if let Some(url) = url_of(value.trim_end_matches(';'), values, false) {
            out.push(Raw { method, url: with_base(url, fallback), at, hooks: Vec::new() });
        }
    }

    if rtk {
        for at in words(text, "query") {
            let after = text[at + 5..].trim_start();
            let Some(rest) = after.strip_prefix(':') else { continue };
            let Some(arrow) = rest.find("=>").filter(|i| *i < 120) else { continue };
            let body = rest[arrow + 2..].trim_start();
            if !body.starts_with(['\'', '"', '`']) {
                continue;
            }
            let value = split_top(body, b',').first().copied().unwrap_or_default();
            let value = value.lines().next().unwrap_or(value).trim_end_matches(['}', ')', ' ']);
            if let Some(url) = url_of(value, values, true) {
                out.push(Raw { method: "GET", url: with_base(url, fallback), at, hooks: hooks_before(text, at) });
            }
        }
    }
    out
}

/// A top-level declaration: what it is called and the lines it spans.
struct Decl {
    name: String,
    default: bool,
    start: u32,
    end: u32,
    /// An object or class whose members each make their own calls.
    container: bool,
}

fn decls_in(text: &str) -> Vec<Decl> {
    let mut out: Vec<Decl> = Vec::new();
    let mut defaults: Vec<String> = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with(char::is_whitespace) || line.is_empty() {
            continue;
        }
        let mut rest = *line;
        let mut default = false;
        if let Some(r) = rest.strip_prefix("export ") {
            rest = r;
            if let Some(r) = rest.strip_prefix("default ") {
                rest = r;
                default = true;
            }
        }
        for lead in ["declare ", "abstract ", "async "] {
            rest = rest.strip_prefix(lead).unwrap_or(rest);
        }
        let named = ["function* ", "function ", "const ", "let ", "var ", "class "].iter().find_map(|k| rest.strip_prefix(k).map(|r| (*k, r)));
        let name = match named {
            Some((_, r)) => r.trim_start().chars().take_while(|c| is_ident(*c) || *c == '$').collect::<String>(),
            None if default => {
                let word: String = rest.chars().take_while(|c| is_ident(*c) || *c == '$').collect();
                if !word.is_empty() && rest[word.len()..].trim_start().starts_with(';') || rest.trim_end() == word {
                    defaults.push(word);
                    continue;
                }
                String::new()
            }
            None => continue,
        };
        if name.is_empty() && !default {
            continue;
        }
        let header: String = lines[i..lines.len().min(i + 3)].join("\n");
        let head = header.split('{').next().unwrap_or(&header);
        let container = matches!(named, Some(("class ", _))) || named.is_some_and(|(k, _)| k != "function " && k != "function* ") && header.contains('{') && !head.contains("=>") && !head.contains("function");
        out.push(Decl { name, default, start: i as u32 + 1, end: lines.len() as u32, container });
    }
    for i in 0..out.len().saturating_sub(1) {
        out[i].end = out[i + 1].start - 1;
    }
    for d in &mut out {
        d.default |= defaults.contains(&d.name);
    }
    out
}

/// The member of an object or class a line sits in: the nearest line above at the shallowest indentation that starts one.
fn member_at(text: &str, decl: &Decl, line: u32) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let body = &lines[decl.start as usize..(decl.end as usize).min(lines.len())];
    let indent = |l: &str| l.len() - l.trim_start().len();
    let shallow = body.iter().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with(['}', ')', ']'])).map(|l| indent(l)).filter(|n| *n > 0).min()?;
    let mut found = None;
    for (i, l) in body.iter().enumerate() {
        if decl.start + 1 + i as u32 > line {
            break;
        }
        if indent(l) != shallow {
            continue;
        }
        let mut t = l.trim_start();
        for lead in ["async ", "static ", "public ", "private ", "protected ", "readonly ", "get ", "override "] {
            t = t.strip_prefix(lead).unwrap_or(t);
        }
        let name: String = t.chars().take_while(|c| is_ident(*c) || *c == '$').collect();
        if !name.is_empty() && t[name.len()..].trim_start().starts_with([':', '(', '=', '<']) {
            found = Some(name);
        }
    }
    found
}

/// What one file takes from another by import.
#[derive(Default)]
struct Taken {
    default_as: Option<String>,
    /// Exported name → the local name it is bound to.
    named: HashMap<String, String>,
    namespace: bool,
    /// `export … from` passes these on under a new name.
    passed: HashMap<String, String>,
    passes_default: Option<String>,
    passes_all: bool,
    /// Offsets of `import('…')`.
    lazy: Vec<usize>,
}

struct Statement {
    start: usize,
    end: usize,
}

fn taken_from(index: &Index, file: &str, text: &str, from: &str) -> (Taken, Vec<Statement>) {
    let mut taken = Taken::default();
    let mut statements = Vec::new();
    for marker in ["from '", "from \""] {
        for (i, _) in text.match_indices(marker) {
            let spec_end = text[i + marker.len()..].find(['\'', '"']).map_or(text.len(), |e| i + marker.len() + e + 1);
            let head = &text[..i];
            let start = ["\nimport", "\nexport"].iter().filter_map(|k| head.rfind(k).map(|p| p + 1)).max().or_else(|| (head.starts_with("import") || head.starts_with("export")).then_some(0));
            let Some(start) = start else { continue };
            let clause = &text[start..i];
            if clause.contains(';') || clause.len() > 3_000 {
                continue;
            }
            statements.push(Statement { start, end: spec_end });
            if !index.imports(file, &text[i..spec_end]).contains(from) {
                continue;
            }
            let exporting = clause.starts_with("export");
            let clause = clause.trim_start_matches("import").trim_start_matches("export").trim();
            let clause = clause.strip_prefix("type ").unwrap_or(clause);
            if clause.starts_with('*') {
                if exporting && !clause.contains(" as ") {
                    taken.passes_all = true;
                } else {
                    taken.namespace = true;
                }
                continue;
            }
            let (lead, braces) = match clause.find('{') {
                Some(b) => (clause[..b].trim().trim_end_matches(',').trim(), clause[b + 1..].trim_end().trim_end_matches('}')),
                None => (clause, ""),
            };
            if !lead.is_empty() && !exporting {
                if let Some(ns) = lead.strip_prefix("* as ") {
                    let _ = ns;
                    taken.namespace = true;
                } else {
                    taken.default_as = Some(lead.split(',').next().unwrap_or(lead).trim().to_string());
                }
            }
            for item in braces.split(',') {
                let item = item.trim().trim_start_matches("type ").trim();
                if item.is_empty() {
                    continue;
                }
                let (orig, local) = item.split_once(" as ").map_or((item, item), |(o, l)| (o.trim(), l.trim()));
                match (exporting, orig) {
                    (true, "default") => taken.passes_default = Some(local.to_string()),
                    (true, _) => {
                        taken.passed.insert(orig.to_string(), local.to_string());
                    }
                    (false, "default") => taken.default_as = Some(local.to_string()),
                    (false, _) => {
                        taken.named.insert(orig.to_string(), local.to_string());
                    }
                }
            }
        }
    }
    for marker in ["import('", "import(\"", "require('", "require(\""] {
        for (i, _) in text.match_indices(marker) {
            let end = text[i + marker.len()..].find(['\'', '"']).map_or(text.len(), |e| i + marker.len() + e + 1);
            if index.imports(file, &text[i..end]).contains(from) {
                if marker.starts_with("require") {
                    taken.namespace = true;
                } else {
                    taken.lazy.push(i);
                }
            }
        }
    }
    (taken, statements)
}

/// What of a file a call is reached through: some of its exports, or anything in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Reach {
    file: usize,
    names: Option<BTreeSet<String>>,
    default: bool,
}

struct Graph<'a> {
    files: &'a [(String, String)],
    index: &'a Index,
    importers: Vec<Vec<usize>>,
    decls: Vec<Vec<Decl>>,
    starts: Vec<Vec<usize>>,
    screens: HashMap<usize, Vec<String>>,
}

impl Graph<'_> {
    fn decl_at(&self, file: usize, line: u32) -> Option<&Decl> {
        self.decls[file].iter().find(|d| d.start <= line && line <= d.end)
    }

    /// The screens whose code reaches a call at `line` of `file`.
    fn screens_reaching(&self, file: usize, line: u32, hooks: &[String]) -> Vec<String> {
        let mut found: BTreeSet<String> = BTreeSet::new();
        if let Some(ids) = self.screens.get(&file) {
            found.extend(ids.iter().cloned());
            return found.into_iter().collect();
        }
        let decl = self.decl_at(file, line);
        let member = decl.filter(|d| d.container).and_then(|d| member_at(&self.files[file].1, d, line));
        let first = match decl {
            _ if !hooks.is_empty() => Reach { file, names: Some(hooks.iter().cloned().collect()), default: false },
            Some(d) if !d.name.is_empty() || d.default => Reach { file, names: Some(BTreeSet::from([d.name.clone()])), default: d.default },
            _ => Reach { file, names: None, default: true },
        };
        let mut seen: HashSet<Reach> = HashSet::from([first.clone()]);
        let mut queue: VecDeque<(Reach, usize, Option<String>)> = VecDeque::from([(first, 0, member.filter(|_| hooks.is_empty()))]);
        while let Some((reach, hops, member)) = queue.pop_front() {
            if hops >= HOPS || seen.len() > 4_000 {
                continue;
            }
            for &g in &self.importers[reach.file] {
                let (path, text) = &self.files[g];
                let (taken, statements) = taken_from(self.index, path, text, &self.files[reach.file].0);
                let in_statement = |at: usize| statements.iter().any(|s| s.start <= at && at < s.end);
                let mut next: Vec<(Reach, Option<String>)> = Vec::new();
                let mut used_at: Vec<usize> = taken.lazy.clone();
                match &reach.names {
                    None => {
                        if taken.passes_all || !taken.passed.is_empty() || taken.passes_default.is_some() {
                            next.push((Reach { file: g, names: None, default: true }, member.clone()));
                        }
                        for local in taken.named.values().chain(taken.default_as.iter()) {
                            used_at.extend(words(text, local).filter(|at| !in_statement(*at)));
                        }
                        if taken.namespace && used_at.is_empty() {
                            next.push((Reach { file: g, names: None, default: true }, member.clone()));
                        }
                    }
                    Some(names) => {
                        let mut passed: BTreeSet<String> = BTreeSet::new();
                        for name in names {
                            if let Some(local) = taken.named.get(name) {
                                used_at.extend(words(text, local).filter(|at| !in_statement(*at)));
                            } else if taken.namespace {
                                used_at.extend(words(text, name).filter(|at| !in_statement(*at)));
                            }
                            if let Some(as_name) = taken.passed.get(name) {
                                passed.insert(as_name.clone());
                            } else if taken.passes_all {
                                passed.insert(name.clone());
                            }
                        }
                        let mut passes_default = false;
                        if reach.default {
                            if let Some(local) = &taken.default_as {
                                used_at.extend(words(text, local).filter(|at| !in_statement(*at)));
                            }
                            match taken.passes_default.as_deref() {
                                Some("default") => passes_default = true,
                                Some(name) => {
                                    passed.insert(name.to_string());
                                }
                                None => {}
                            }
                        }
                        if !passed.is_empty() || passes_default {
                            next.push((Reach { file: g, names: Some(passed), default: passes_default }, member.clone()));
                        }
                    }
                }
                if let Some(m) = &member {
                    used_at.retain(|at| {
                        let around = text.get(*at..).map_or("", |rest| clip(rest, 200));
                        words(around, m).next().is_some()
                    });
                }
                if !used_at.is_empty() {
                    if let Some(ids) = self.screens.get(&g) {
                        found.extend(ids.iter().cloned());
                    } else {
                        let mut names: BTreeSet<String> = BTreeSet::new();
                        let (mut default, mut whole) = (false, false);
                        for at in &used_at {
                            match self.decl_at(g, line_at(&self.starts[g], *at)) {
                                Some(d) => {
                                    default |= d.default;
                                    if !d.name.is_empty() {
                                        names.insert(d.name.clone());
                                    }
                                }
                                None => whole = true,
                            }
                        }
                        next.push((if whole || names.is_empty() && !default { Reach { file: g, names: None, default: true } } else { Reach { file: g, names: Some(names), default } }, None));
                    }
                }
                for (r, member) in next {
                    if seen.insert(r.clone()) {
                        queue.push_back((r, hops + 1, member));
                    }
                }
            }
        }
        found.into_iter().collect()
    }
}

fn env_values(repo: &Path, dirs: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for dir in dirs {
        for name in ENV_FILES {
            let path = if dir.is_empty() { repo.join(name) } else { repo.join(dir).join(name) };
            let Ok(text) = fs::read_to_string(path) else { continue };
            for line in text.lines() {
                let line = line.trim().trim_start_matches("export ");
                if let Some((k, v)) = line.split_once('=').filter(|(k, _)| !k.starts_with('#') && k.chars().all(is_ident)) {
                    let v = v.split(" #").next().unwrap_or(v).trim().trim_matches(['"', '\'']);
                    if !v.is_empty() {
                        out.entry(k.trim().to_string()).or_insert_with(|| v.to_string());
                    }
                }
            }
        }
    }
    out
}

fn consts_in(text: &str, out: &mut HashMap<String, String>) {
    for line in text.lines() {
        let t = line.strip_prefix("export ").unwrap_or(line);
        let Some(rest) = t.strip_prefix("const ") else {
            // A settings object's `apiUrl: 'https://…'` names a base URL as well as a constant does.
            if let Some((key, value)) = line.trim().split_once(':')
                && base_like(key)
                && key.chars().all(is_ident)
                && value.trim().starts_with(['\'', '"', '`'])
                && let Some(v) = str_lit(value.trim().trim_end_matches(','))
                && (v.starts_with("http") || v.starts_with('/'))
            {
                out.entry(key.to_string()).or_insert_with(|| format!("'{v}'"));
            }
            continue;
        };
        let Some((name, value)) = rest.split_once('=') else { continue };
        let name = name.split(':').next().unwrap_or(name).trim();
        let value = value.trim().trim_end_matches(';').trim();
        if name.is_empty() || !name.chars().all(is_ident) || value.len() > 300 || value.starts_with('=') || value.starts_with('>') {
            continue;
        }
        if value.starts_with(['\'', '"', '`']) || value.contains("env.") || value.contains("??") || value.contains("||") {
            out.entry(name.to_string()).or_insert_with(|| value.to_string());
        }
    }
}

/// `files` are `(path, text)` with comments already blanked; `screens` are `(id, files)` of the map.
pub(crate) fn scan_texts(files: &[(String, String)], packages: &[String], env: HashMap<String, String>, screens: &[(String, Vec<String>)]) -> ClientScan {
    let rels: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
    let index = Index::new(&rels, packages);
    let at: HashMap<&str, usize> = rels.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
    let mut values = Values { env, consts: HashMap::new() };
    for (_, text) in files {
        consts_in(text, &mut values.consts);
    }
    let mut shared: Instances = HashMap::new();
    let mut default_base = None;
    for (_, text) in files {
        instances_in(text, &values, &mut shared);
        if default_base.is_none()
            && let Some(i) = text.find("axios.defaults.baseURL")
        {
            default_base = file_base(&text[i..], &values);
        }
    }
    let mut importers: Vec<Vec<usize>> = vec![Vec::new(); files.len()];
    for (i, (path, text)) in files.iter().enumerate() {
        for dep in index.imports(path, text) {
            if let Some(&d) = at.get(dep.as_str())
                && d != i
            {
                importers[d].push(i);
            }
        }
    }
    let mut screen_files: HashMap<usize, Vec<String>> = HashMap::new();
    for (id, list) in screens {
        for f in list {
            if let Some(&i) = at.get(f.as_str()) {
                screen_files.entry(i).or_default().push(id.clone());
            }
        }
    }
    let graph = Graph { files, index: &index, importers, decls: files.iter().map(|(_, t)| decls_in(t)).collect(), starts: files.iter().map(|(_, t)| line_starts(t)).collect(), screens: screen_files };
    let mut calls: Vec<ClientCall> = Vec::new();
    let mut bases: BTreeMap<String, ()> = BTreeMap::new();
    let mut truncated = false;
    for (i, (path, text)) in files.iter().enumerate() {
        if !["fetch", "axios", "ky", "url", "request", "useSWR", ".get", ".post", "http", "api", "Api", "client", "query"].iter().any(|k| text.contains(k)) {
            continue;
        }
        let mut local = shared.clone();
        instances_in(text, &values, &mut local);
        let mut seen: HashSet<(u32, &str, String)> = HashSet::new();
        for raw in calls_in(text, &values, &local, default_base.as_ref()) {
            let line = line_at(&graph.starts[i], raw.at);
            if !seen.insert((line, raw.method, raw.url.path.clone())) {
                continue;
            }
            if calls.len() >= MAX_CALLS {
                truncated = true;
                break;
            }
            calls.push(ClientCall { method: raw.method.to_string(), path: raw.url.path, base: raw.url.base, host: raw.url.host, file: path.clone(), line, screens: graph.screens_reaching(i, line, &raw.hooks) });
        }
    }
    for value in shared.values().flatten().chain(default_base.iter()) {
        bases.insert(value.clone(), ());
    }
    for (name, value) in &values.env {
        if base_like(name) && (value.starts_with("http") || value.starts_with('/')) && calls.iter().any(|c| c.base.as_deref() == Some(split_base(value).0.as_str())) {
            bases.insert(value.clone(), ());
        }
    }
    calls.sort_by(|a, b| (&a.file, a.line, &a.path, &a.method).cmp(&(&b.file, b.line, &b.path, &b.method)));
    ClientScan { head: None, calls, bases: bases.into_keys().take(8).collect(), truncated, scanned_ms: 0, took_ms: 0 }
}

pub(crate) fn scan(repo: &Path, scope: &ScanScope, map: &FeatureMap) -> ClientScan {
    let started = std::time::Instant::now();
    let found = crate::scan_files(repo, scope, DEPTH);
    let mut packages: Vec<String> = Vec::new();
    let mut files: Vec<(String, String)> = Vec::new();
    let mut truncated = false;
    for f in &found {
        let path = rel(repo, f);
        let name = path.rsplit('/').next().unwrap_or(&path);
        if name == "package.json" {
            packages.push(path.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default());
            continue;
        }
        let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or_default();
        if !CODE.contains(&ext) || name.ends_with(".d.ts") || is_test(&path) || format!("/{path}").contains("/mocks/") {
            continue;
        }
        if files.len() >= MAX_FILES {
            truncated = true;
            break;
        }
        if fs::metadata(f).is_ok_and(|m| m.len() <= MAX_FILE)
            && let Ok(text) = fs::read_to_string(f)
        {
            files.push((path, without_comments(&text)));
        }
    }
    if files.is_empty() {
        return ClientScan { took_ms: started.elapsed().as_millis() as u32, ..ClientScan::default() };
    }
    let mut env_dirs = vec![String::new()];
    env_dirs.extend(packages.iter().filter(|p| !p.is_empty()).cloned());
    let screens: Vec<(String, Vec<String>)> = map.areas.iter().flat_map(|a| a.screens.iter().map(|s| (s.id.clone(), s.files.clone()))).collect();
    let mut scan = scan_texts(&files, &packages, env_values(repo, &env_dirs), &screens);
    scan.truncated |= truncated;
    scan.took_ms = started.elapsed().as_millis() as u32;
    scan
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_of(files: &[(&str, &str)], env: &[(&str, &str)], screens: &[(&str, &str)]) -> ClientScan {
        let files: Vec<(String, String)> = files.iter().map(|(p, t)| (p.to_string(), without_comments(t))).collect();
        let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let screens: Vec<(String, Vec<String>)> = screens.iter().map(|(id, f)| (id.to_string(), vec![f.to_string()])).collect();
        scan_texts(&files, &[String::new()], env, &screens)
    }

    fn rows(scan: &ClientScan) -> Vec<(String, String)> {
        scan.calls.iter().map(|c| (c.method.clone(), format!("{}{}", c.base.clone().unwrap_or_default(), c.path))).collect()
    }

    fn row(m: &str, p: &str) -> (String, String) {
        (m.to_string(), p.to_string())
    }

    #[test]
    fn fetch_calls_give_method_and_a_path_template() {
        let scan = scan_of(
            &[(
                "src/api.ts",
                "export async function load(id: string) {\n  const a = await fetch('/api/users');\n  const b = await fetch(`/api/users/${id}`, { method: 'DELETE' });\n  const c = await fetch('/api/users/' + id + '/posts?draft=1', { method: \"post\", body });\n  const d = await fetch(`/api/items/${item.id}`, options);\n  return fetch('/logo.png');\n}\n",
            )],
            &[],
            &[],
        );
        assert_eq!(rows(&scan), vec![row("GET", "/api/users"), row("DELETE", "/api/users/{id}"), row("POST", "/api/users/{id}/posts"), row("ANY", "/api/items/{id}")]);
        assert_eq!(scan.calls.iter().map(|c| c.line).collect::<Vec<_>>(), vec![2, 3, 4, 5]);
    }

    #[test]
    fn a_base_url_comes_from_env_files_and_constants() {
        let scan = scan_of(
            &[
                ("src/config.ts", "export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? 'http://localhost:9000';\nexport const CDN = 'https://cdn.acme.dev';\n"),
                ("src/users.ts", "import { API_URL, CDN } from './config';\nexport const list = () => fetch(`${API_URL}/users`);\nexport const one = (id) => fetch(API_URL + '/users/' + id);\nexport const pic = (id) => fetch(`${CDN}/avatars/${id}`);\nexport const out = () => fetch('https://hooks.example.com/t/1', { method: 'POST' });\n"),
            ],
            &[("NEXT_PUBLIC_API_URL", "http://localhost:8000/api/v1")],
            &[],
        );
        assert_eq!(rows(&scan), vec![row("GET", "/api/v1/users"), row("GET", "/api/v1/users/{id}"), row("GET", "/avatars/{id}"), row("POST", "/t/1")]);
        assert_eq!(scan.calls.iter().map(|c| c.host.as_deref()).collect::<Vec<_>>(), vec![None, None, Some("cdn.acme.dev"), Some("hooks.example.com")]);
    }

    #[test]
    fn axios_and_ky_instances_carry_their_base_url() {
        let scan = scan_of(
            &[
                ("src/http.ts", "import axios from 'axios';\nimport ky from 'ky';\nexport const api = axios.create({ baseURL: import.meta.env.VITE_API, timeout: 1000 });\nexport const k = ky.create({ prefixUrl: '/v2' });\n"),
                (
                    "src/invoices.ts",
                    "import { api, k } from './http';\nimport axios from 'axios';\nexport const list = () => api.get<Invoice[]>('/invoices');\nexport const send = (id: number) => api.post(`/invoices/${id}/send`, {});\nexport const tags = () => k.get('tags').json();\nexport const raw = () => axios.delete('/raw/' + id);\nexport const cfg = () => axios({ method: 'put', url: `/cfg/${id}` });\nconst p = headers.get('/not-a-call');\nrouter.get('/server-route', handler);\n",
                ),
            ],
            &[("VITE_API", "http://127.0.0.1:8000/api")],
            &[],
        );
        assert_eq!(rows(&scan), vec![row("GET", "/api/invoices"), row("POST", "/api/invoices/{id}/send"), row("GET", "/v2/tags"), row("DELETE", "/raw/{id}"), row("PUT", "/cfg/{id}")]);
        assert_eq!(scan.bases, vec!["/v2", "http://127.0.0.1:8000/api"]);
    }

    #[test]
    fn axios_defaults_take_a_base_url_from_a_settings_object_and_paths_with_no_slash() {
        let scan = scan_of(
            &[
                ("src/config/settings.ts", "export const settings = {\n  baseApiUrl: 'https://api.acme.dev/api/',\n};\n"),
                ("src/services/conduit.ts", "axios.defaults.baseURL = settings.baseApiUrl;\nexport async function getTags() {\n  return (await axios.get('tags')).data;\n}\nexport const fav = (slug) => axios.post(`articles/${slug}/favorite`);\n"),
            ],
            &[],
            &[],
        );
        assert_eq!(rows(&scan), vec![row("GET", "/api/tags"), row("POST", "/api/articles/{slug}/favorite")]);
        assert_eq!(scan.calls[0].host.as_deref(), Some("api.acme.dev"));
    }

    #[test]
    fn rtk_query_swr_and_generated_clients_are_read() {
        let scan = scan_of(
            &[
                (
                    "src/services/api.ts",
                    "export const api = createApi({\n  baseQuery: fetchBaseQuery({ baseUrl: '/api' }),\n  endpoints: (builder) => ({\n    getPosts: builder.query<Post[], void>({ query: () => 'posts' }),\n    addPost: builder.mutation<Post, Partial<Post>>({\n      query: (body) => ({ url: `posts`, method: 'POST', body }),\n    }),\n  }),\n});\nexport const { useGetPostsQuery, useAddPostMutation } = api;\n",
                ),
                ("src/hooks.ts", "export function useMe() {\n  return useSWR('/api/me', fetcher);\n}\nexport function useTeam(id) {\n  return useSWR(id ? `/api/teams/${id}` : null);\n}\n"),
                (
                    "src/gen/DefaultApi.ts",
                    "export class DefaultApi {\n  async getPet(requestParameters: GetPetRequest) {\n    const response = await this.request({\n      path: `/pets/{petId}`.replace(`{${\"petId\"}}`, encodeURIComponent(String(requestParameters.petId))),\n      method: 'GET',\n      headers: headerParameters,\n    });\n  }\n}\nexport const svc = { find: () => __request(OpenAPI, { method: 'GET', url: '/stores/{id}', path: { id } }) };\n",
                ),
                ("src/typed.ts", "const { data } = await client.GET('/blog/{slug}', { params });\nconst x = new XMLHttpRequest();\nx.open('POST', '/upload');\n"),
            ],
            &[],
            &[],
        );
        let mut got = rows(&scan);
        got.sort();
        let mut want = vec![row("GET", "/api/posts"), row("POST", "/api/posts"), row("GET", "/api/me"), row("GET", "/api/teams/{id}"), row("GET", "/pets/{petId}"), row("GET", "/stores/{id}"), row("GET", "/blog/{slug}"), row("POST", "/upload")];
        want.sort();
        assert_eq!(got, want);
    }

    const API: &str = "import { http } from './http';\nexport const listInvoices = () => http.get('/invoices');\nexport const sendInvoice = (id) => http.post(`/invoices/${id}/send`);\nexport function listCustomers() {\n  return http.get('/customers');\n}\nexport const reports = {\n  revenue: () => http.get('/reports/revenue'),\n  overdue() {\n    return http.get('/reports/overdue');\n  },\n};\n";

    fn screens_of<'a>(scan: &'a ClientScan, path: &str) -> Vec<&'a str> {
        scan.calls.iter().find(|c| c.path == path).map(|c| c.screens.iter().map(String::as_str).collect()).unwrap_or_default()
    }

    #[test]
    fn a_call_reaches_only_the_screens_that_use_the_function_it_sits_in() {
        let scan = scan_of(
            &[
                ("src/api/http.ts", "import axios from 'axios';\nexport const http = axios.create({ baseURL: '/api' });\n"),
                ("src/api/invoices.ts", API),
                ("src/api/index.ts", "export * from './invoices';\n"),
                ("src/hooks/useInvoices.ts", "import { listInvoices as load } from '../api';\nexport function useInvoices() {\n  return useQuery({ queryKey: ['invoices'], queryFn: load });\n}\nexport const unrelated = 1;\n"),
                ("src/components/SendButton.tsx", "import { sendInvoice } from '@/api/invoices';\nexport default function SendButton({ id }) {\n  return <button onClick={() => sendInvoice(id)}>Send</button>;\n}\n"),
                ("src/pages/Invoices.tsx", "import { useInvoices } from '../hooks/useInvoices';\nexport default function Invoices() {\n  const q = useInvoices();\n  return <ul />;\n}\n"),
                ("src/pages/Invoice.tsx", "import Send from '../components/SendButton';\nimport { reports } from '../api';\nexport default function Invoice() {\n  reports.overdue();\n  return <Send id={1} />;\n}\n"),
                ("src/pages/Customers.tsx", "import * as api from '../api/invoices';\nexport default function Customers() {\n  api.listCustomers();\n  return null;\n}\n"),
                ("src/pages/About.tsx", "import { unrelated } from '../hooks/useInvoices';\nexport default function About() {\n  return unrelated;\n}\n"),
            ],
            &[],
            &[("invoices", "src/pages/Invoices.tsx"), ("invoice", "src/pages/Invoice.tsx"), ("customers", "src/pages/Customers.tsx"), ("about", "src/pages/About.tsx")],
        );
        assert_eq!(screens_of(&scan, "/invoices"), vec!["invoices"], "through a barrel, a renamed import and a hook");
        assert_eq!(screens_of(&scan, "/invoices/{id}/send"), vec!["invoice"], "through a default-exported component");
        assert_eq!(screens_of(&scan, "/customers"), vec!["customers"], "through a namespace import");
        assert_eq!(screens_of(&scan, "/reports/overdue"), vec!["invoice"], "by the member of the object that is called");
        assert!(screens_of(&scan, "/reports/revenue").is_empty(), "another member of the same object");
    }

    #[test]
    fn text_in_any_script_after_a_use_never_splits_a_character() {
        // The use of a member is read with the 200 bytes after it; every alignment of 2, 3 and 4 byte characters crosses that edge.
        for pad in 150..215 {
            let label = format!("{}{}", "x".repeat(pad), "환불 요청을 보내요 😀 cafe\u{301} ñ ".repeat(6));
            let page = format!("import {{ reports }} from '../api';\nexport default function Invoice() {{\n  reports.overdue();\n  return <p title=\"{label}\">{label}</p>;\n}}\n");
            let scan = scan_of(&[("src/api/http.ts", "import axios from 'axios';\nexport const http = axios.create({ baseURL: '/api' });\n"), ("src/api/invoices.ts", API), ("src/api/index.ts", "export * from './invoices';\n"), ("src/pages/Invoice.tsx", &page)], &[], &[("invoice", "src/pages/Invoice.tsx")]);
            assert_eq!(screens_of(&scan, "/reports/overdue"), vec!["invoice"], "padded by {pad}");
        }
        // A generated client's `localVarPath` is read with the 800 bytes after it.
        for pad in 760..800 {
            let client = format!("const localVarPath = '/orders';\nconst apiNote = \"{}{}\";\n", "x".repeat(pad), "주문을 환불해요 😀 e\u{301} ".repeat(4));
            let scan = scan_of(&[("src/gen/api.ts", &client)], &[], &[]);
            assert_eq!(rows(&scan), vec![row("ANY", "/orders")], "padded by {pad}");
        }
    }

    #[test]
    fn a_call_written_in_a_screen_file_belongs_to_that_screen() {
        let scan = scan_of(&[("app/settings/page.tsx", "export default function Page() {\n  useEffect(() => { fetch('/api/settings') }, []);\n  return null;\n}\n")], &[], &[("settings", "app/settings/page.tsx")]);
        assert_eq!(screens_of(&scan, "/api/settings"), vec!["settings"]);
    }

    #[test]
    fn rtk_hooks_lead_to_the_screens_that_call_them() {
        let scan = scan_of(
            &[
                ("src/services/api.ts", "export const api = createApi({\n  baseQuery: fetchBaseQuery({ baseUrl: '/api' }),\n  endpoints: (builder) => ({\n    getPosts: builder.query({ query: () => 'posts' }),\n    getTags: builder.query({ query: () => 'tags' }),\n  }),\n});\nexport const { useGetPostsQuery, useGetTagsQuery } = api;\n"),
                ("src/pages/Feed.tsx", "import { useGetPostsQuery } from '../services/api';\nexport function Feed() {\n  const { data } = useGetPostsQuery();\n  return null;\n}\n"),
            ],
            &[],
            &[("feed", "src/pages/Feed.tsx")],
        );
        assert_eq!(screens_of(&scan, "/posts"), vec!["feed"]);
        assert!(screens_of(&scan, "/tags").is_empty());
    }
}
