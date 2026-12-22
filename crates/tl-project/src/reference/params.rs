//! What a caller sends to an endpoint, read from its handler's signature. Whatever the framework hands the handler by
//! itself (dependencies, the request and response objects, the signed-in user, background tasks) is left out.

use crate::domains::text::{balanced, ident, is_ident, kwarg, last_ident, split_top, str_lit};
use std::collections::{HashMap, HashSet};
use tl_core::domains::Endpoint;
use tl_core::reference::{Field, Schema};

/// Names the Python code gives to types and defaults, so `admin: CurrentAdmin` is read as what it stands for.
#[derive(Default)]
pub(crate) struct PyTypes {
    /// `Name = Annotated[...]`, `Name = Depends(...)` and the like, by name.
    pub aliases: HashMap<String, String>,
    pub models: HashSet<String>,
    pub enums: HashSet<String>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Sig {
    pub params: Vec<Field>,
    pub body: Option<String>,
    /// The handler was found and read, so `body` is what the code says even when it is none.
    pub read: bool,
}

const MARKERS: &[&str] = &["Depends", "Security", "Query", "Path", "Header", "Cookie", "Body", "Form", "File"];
const PY_INJECTED: &[&str] = &[
    "Request", "Response", "WebSocket", "BackgroundTasks", "HTTPConnection", "SecurityScopes", "Session", "AsyncSession", "Connection", "AsyncConnection", "HTTPAuthorizationCredentials", "HTTPBasicCredentials", "JSONResponse", "StreamingResponse", "HTMLResponse", "PlainTextResponse", "RedirectResponse", "FileResponse",
];
const PY_SCALARS: &[&str] = &["int", "str", "float", "bool", "bytes", "UUID", "UUID4", "datetime", "date", "time", "timedelta", "Decimal", "EmailStr", "HttpUrl", "AnyUrl", "AnyHttpUrl", "Literal", "PositiveInt", "NonNegativeInt", "PositiveFloat", "SecretStr", "constr", "conint", "confloat", "StrictStr", "StrictInt", "StrictBool", "Any"];
const PY_CONTAINERS: &[&str] = &["list", "List", "set", "Set", "tuple", "Tuple", "Sequence", "frozenset", "Iterable"];
const PY_MAPS: &[&str] = &["dict", "Dict", "Mapping", "MutableMapping", "TypedDict"];

/// The parameters a path template names: `{id}`, `{file:path}`, `:id`, `<int:id>`.
pub(crate) fn path_params(path: &str) -> Vec<Field> {
    let mut out: Vec<Field> = Vec::new();
    let mut add = |name: &str, kind: &str, required: bool| {
        let name = name.trim().trim_start_matches('*');
        if !name.is_empty() && name.chars().all(|c| is_ident(c) || c == '-') && !out.iter().any(|f| f.name == name) {
            out.push(Field { name: name.to_string(), kind: kind.to_string(), required, place: Some("path".into()), ..Field::default() });
        }
    };
    for seg in path.split('/') {
        let mut rest = seg;
        while let Some(open) = rest.find(['{', '<']) {
            let close = if rest.as_bytes()[open] == b'{' { '}' } else { '>' };
            let Some(end) = rest[open..].find(close).map(|i| open + i) else { break };
            let inner = &rest[open + 1..end];
            match (close, inner.split_once(':')) {
                ('}', Some((name, kind))) => add(name, kind, true),
                ('>', Some((kind, name))) => add(name, kind, true),
                _ => add(inner, "", true),
            }
            rest = &rest[end + 1..];
        }
        if let Some(name) = seg.strip_prefix(':') {
            let name = name.split('(').next().unwrap_or(name);
            add(name.trim_end_matches('?'), "", !name.ends_with('?'));
        }
    }
    out
}

fn offset_of_line(text: &str, line: u32) -> usize {
    if line <= 1 {
        return 0;
    }
    text.match_indices('\n').nth(line as usize - 2).map(|(i, _)| i + 1).unwrap_or(0)
}

/// The text inside the parentheses of the function named `name`, looking from `line` on and then anywhere.
fn signature<'a>(text: &'a str, line: u32, name: &str, before: &[&str]) -> Option<&'a str> {
    let from = offset_of_line(text, line);
    let find = |hay: &'a str, base: usize| -> Option<&'a str> {
        let mut at = 0;
        while let Some(i) = hay[at..].find(name).map(|i| at + i) {
            let end = i + name.len();
            let head = hay[..i].trim_end();
            let ok_before = !hay[..i].ends_with(|c: char| is_ident(c) || c == '.') && (before.is_empty() || before.iter().any(|b| head.ends_with(b)));
            if ok_before && hay[end..].starts_with('(') {
                return balanced(text, base + end).map(|(inner, _)| inner);
            }
            at = end;
        }
        None
    };
    find(&text[from..], from).or_else(|| find(text, 0))
}

pub(super) fn without_py_comments(sig: &str) -> String {
    sig.lines()
        .map(|l| {
            let mut quote: Option<char> = None;
            for (i, c) in l.char_indices() {
                match (quote, c) {
                    (None, '"' | '\'') => quote = Some(c),
                    (Some(q), c) if q == c => quote = None,
                    (None, '#') => return &l[..i],
                    _ => {}
                }
            }
            l
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where the `=` of a default sits, outside every bracket and string.
fn default_at(s: &str) -> Option<usize> {
    let (mut depth, mut quote) = (0i32, None::<char>);
    let bytes = s.as_bytes();
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            (Some(_), _) => {}
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth -= 1,
            (None, '=') if depth == 0 && bytes.get(i + 1) != Some(&b'=') && !matches!(i.checked_sub(1).and_then(|p| bytes.get(p)), Some(b'!' | b'<' | b'>' | b'=')) => return Some(i),
            _ => {}
        }
    }
    None
}

/// `X` and whether it may be left out, from `Optional[X]`, `X | None` or `Union[X, None]`.
fn optional(annotation: &str) -> (&str, bool) {
    let a = annotation.trim().trim_matches(['"', '\'']);
    for wrap in ["Optional[", "typing.Optional["] {
        if let Some(inner) = a.strip_prefix(wrap).and_then(|i| i.strip_suffix(']')) {
            return (inner.trim(), true);
        }
    }
    let parts = match a.strip_prefix("Union[").and_then(|i| i.strip_suffix(']')) {
        Some(inner) => split_top(inner, b','),
        None => split_top(a, b'|'),
    };
    if parts.len() > 1 && parts.iter().any(|p| p.trim() == "None") {
        let kept: Vec<&str> = parts.iter().filter(|p| p.trim() != "None").copied().collect();
        if kept.len() == 1 {
            return (kept[0].trim(), true);
        }
        return (a, true);
    }
    (a, false)
}

/// A call to one of FastAPI's parameter functions: its name and arguments.
fn marker(item: &str) -> Option<(&'static str, Vec<&str>)> {
    let item = item.trim();
    let head = item.split('(').next().unwrap_or(item).trim();
    if head.is_empty() || !head.chars().all(|c| is_ident(c) || c == '.') {
        return None;
    }
    let name = MARKERS.iter().find(|m| **m == last_ident(head))?;
    let args = item.find('(').and_then(|o| balanced(item, o)).map(|(inner, _)| split_top(inner, b',')).unwrap_or_default();
    Some((name, args))
}

fn positional<'a>(args: &[&'a str]) -> Option<&'a str> {
    args.first().copied().filter(|a| {
        let name = ident(a);
        let rest = a[name.len()..].trim_start();
        name.is_empty() || !rest.starts_with('=') || rest.starts_with("==")
    })
}

fn plain_name(s: &str) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty() && s.chars().all(|c| is_ident(c) || c == '.')).then(|| last_ident(s))
}

fn shown(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect()
}

/// A model field's type without its `Annotated[...]` wrapper, and the alias and description a marker in it gives.
fn unwrapped(kind: &str) -> (String, Option<String>, Option<String>) {
    let Some(inner) = kind.trim().strip_prefix("Annotated[") else { return (kind.to_string(), None, None) };
    let Some(inner) = inner.strip_suffix(']') else { return (String::new(), None, None) };
    let parts = split_top(inner, b',');
    let args = parts.iter().skip(1).find_map(|m| marker(m)).map(|(_, a)| a).unwrap_or_default();
    (shown(parts.first().copied().unwrap_or("")), kwarg(&args, "alias").and_then(str_lit), kwarg(&args, "description").and_then(str_lit))
}

/// FastAPI's reading of a handler's parameters.
pub(crate) fn fastapi(sig: &str, method: &str, path: &str, types: &PyTypes, schemas: &[Schema]) -> Sig {
    let sig = without_py_comments(sig);
    let in_path = path_params(path);
    let mut out = Sig { read: true, ..Sig::default() };
    let takes_body = matches!(method, "POST" | "PUT" | "PATCH");
    for p in split_top(&sig, b',') {
        let p = p.trim();
        let name = ident(p);
        if name.is_empty() || name == "self" || name == "cls" || p.starts_with(['*', '/']) {
            continue;
        }
        let rest = p[name.len()..].trim_start();
        let (annotation, default) = match rest.strip_prefix(':') {
            Some(r) => match default_at(r) {
                Some(eq) => (r[..eq].trim(), Some(r[eq + 1..].trim())),
                None => (r.trim(), None),
            },
            None => ("", rest.strip_prefix('=').map(str::trim)),
        };
        let mut annotation = annotation.trim_matches(['"', '\'']).to_string();
        let mut maybe = false;
        for _ in 0..4 {
            let (core, opt) = optional(&annotation);
            maybe |= opt;
            match plain_name(core).and_then(|n| types.aliases.get(n)) {
                Some(alias) => annotation = alias.clone(),
                None => {
                    annotation = core.to_string();
                    break;
                }
            }
        }
        let default = default.map(|d| plain_name(d).and_then(|n| types.aliases.get(n)).map(String::as_str).unwrap_or(d));
        let (base, meta): (String, Vec<&str>) = match annotation.strip_prefix("Annotated[").or_else(|| annotation.strip_prefix("typing.Annotated[")).and_then(|i| i.strip_suffix(']')) {
            Some(inner) => {
                let parts = split_top(inner, b',');
                (parts.first().copied().unwrap_or("").to_string(), parts.into_iter().skip(1).collect())
            }
            None => (annotation.clone(), Vec::new()),
        };
        let (base, opt) = optional(&base);
        maybe |= opt;
        let found = meta.iter().find_map(|m| marker(m)).map(|m| (m, false)).or_else(|| default.and_then(marker).map(|m| (m, true)));
        let core = last_ident(base.split('[').next().unwrap_or(base));
        let inner = base.find('[').and_then(|o| balanced(base, o)).map(|(i, _)| last_ident(split_top(i, b',').first().copied().unwrap_or(i))).unwrap_or("");
        let model = if types.models.contains(core) { Some(core) } else if PY_CONTAINERS.contains(&core) && types.models.contains(inner) { Some(inner) } else { None };
        let expand = |out: &mut Sig, place: &str| -> bool {
            let Some(s) = model.and_then(|m| schemas.iter().find(|s| s.name == m)) else { return false };
            for f in &s.fields {
                let (kind, alias, note) = unwrapped(&f.kind);
                let name = alias.unwrap_or_else(|| f.name.clone());
                if !out.params.iter().any(|x| x.name == name) {
                    out.params.push(Field { name, kind, note: f.note.clone().or(note), place: Some(place.into()), ..f.clone() });
                }
            }
            true
        };
        let mut place = None;
        let mut args: Vec<&str> = Vec::new();
        let mut value = default.filter(|_| found.as_ref().is_none_or(|(_, in_default)| !in_default)).map(str::to_string);
        if let Some(((kind, a), in_default)) = found {
            match kind {
                "Depends" | "Security" => {
                    if core == "OAuth2PasswordRequestForm" || core == "OAuth2PasswordRequestFormStrict" {
                        for n in ["username", "password"] {
                            out.params.push(Field { name: n.into(), kind: "str".into(), required: true, place: Some("form".into()), ..Field::default() });
                        }
                    } else if positional(&a).is_none() {
                        expand(&mut out, "query");
                    }
                    continue;
                }
                "Query" if positional(&a).is_none_or(|v| v == "..." || v == "None") && kwarg(&a, "alias").is_none() && expand(&mut out, "query") => continue,
                "Query" => place = Some("query"),
                "Path" => place = Some("path"),
                "Header" => place = Some("header"),
                "Cookie" => place = Some("cookie"),
                "Body" => place = Some("body"),
                _ => place = Some("form"),
            }
            if in_default {
                value = kwarg(&a, "default").or_else(|| positional(&a)).map(str::to_string);
            }
            args = a;
        }
        if place.is_none() && (PY_INJECTED.contains(&core) || annotation.is_empty() && default.is_none() && name == "request") {
            continue;
        }
        let place = match place {
            Some(p) => p,
            None if in_path.iter().any(|f| f.name == name) => "path",
            None if core == "UploadFile" || inner == "UploadFile" => "form",
            None if model.is_some() || PY_MAPS.contains(&core) || PY_CONTAINERS.contains(&core) => "body",
            None if core.is_empty() || PY_SCALARS.contains(&core) || types.enums.contains(core) || core.chars().next().is_some_and(char::is_lowercase) => "query",
            None if takes_body => "body",
            None => "query",
        };
        if place == "body" && model.is_some() && kwarg(&args, "embed").is_none_or(|e| e != "True") {
            if out.body.is_none() {
                out.body = Some(shown(base));
                continue;
            }
        }
        let required = match value.as_deref() {
            Some("...") => true,
            Some(_) => false,
            None => !maybe,
        };
        let shown_name = kwarg(&args, "alias").and_then(str_lit).unwrap_or_else(|| if place == "header" && kwarg(&args, "convert_underscores").is_none_or(|c| c != "False") { name.replace('_', "-") } else { name.to_string() });
        out.params.push(Field {
            name: shown_name,
            kind: shown(base),
            required: required || place == "path",
            default: value.filter(|v| v != "..." && v != "None").map(|v| shown(&v)),
            note: kwarg(&args, "description").and_then(str_lit),
            place: Some(place.into()),
        });
    }
    for f in in_path {
        if !out.params.iter().any(|x| x.place.as_deref() == Some("path") && x.name == f.name) {
            out.params.insert(0, f);
        }
    }
    out
}

/// One parameter's leading `@Name(args)` annotations and what is left after them.
fn annotations(param: &str) -> (Vec<(&str, Vec<&str>)>, &str) {
    let mut out = Vec::new();
    let mut rest = param.trim();
    while let Some(after) = rest.strip_prefix('@') {
        let name = ident(after);
        let mut tail = &after[name.len()..];
        while let Some(more) = tail.strip_prefix('.') {
            tail = &more[ident(more).len()..];
        }
        let name = last_ident(&after[..after.len() - tail.len()]);
        let (args, next) = match tail.starts_with('(').then(|| balanced(tail, 0)).flatten() {
            Some((inner, end)) => (split_top(inner, b','), &tail[end..]),
            None => (Vec::new(), tail),
        };
        out.push((name, args));
        rest = next.trim_start();
    }
    (out, rest)
}

fn quoted(arg: &str) -> Option<String> {
    str_lit(arg.trim())
}

/// NestJS: `@Param`, `@Query`, `@Body` and `@Headers` are what the caller sends; any other decorator injects.
pub(crate) fn nest(sig: &str, path: &str) -> Sig {
    let mut out = Sig { params: path_params(path), read: true, ..Sig::default() };
    for p in split_top(sig, b',') {
        let (notes, rest) = annotations(p);
        let rest = rest.trim_start_matches("readonly ").trim_start_matches("private ").trim_start_matches("public ");
        let name = ident(rest);
        let after = rest[name.len()..].trim_start();
        let optional = after.starts_with('?') || after.contains('=');
        let kind = after.trim_start_matches('?').trim_start().strip_prefix(':').map(|k| k.split('=').next().unwrap_or(k).trim()).unwrap_or("");
        let Some((what, args)) = notes.iter().find(|(n, _)| ["Param", "Query", "Body", "Headers", "UploadedFile", "UploadedFiles"].contains(n)) else { continue };
        let key = args.first().and_then(|a| quoted(a));
        match (*what, key) {
            ("Param", Some(k)) => {
                if let Some(f) = out.params.iter_mut().find(|f| f.name == k) {
                    f.kind = kind.to_string();
                }
            }
            ("Param", None) => {}
            ("Query", key) => out.params.push(Field { name: key.clone().unwrap_or_else(|| name.to_string()), kind: kind.to_string(), required: key.is_some() && !optional, place: Some("query".into()), ..Field::default() }),
            ("Body", None) => out.body = Some(kind.to_string()).filter(|k| !k.is_empty()),
            ("Body", Some(k)) => out.params.push(Field { name: k, kind: kind.to_string(), required: !optional, place: Some("body".into()), ..Field::default() }),
            ("Headers", Some(k)) => out.params.push(Field { name: k, kind: kind.to_string(), required: !optional, place: Some("header".into()), ..Field::default() }),
            ("UploadedFile" | "UploadedFiles", _) => out.params.push(Field { name: name.to_string(), kind: "file".into(), required: !optional, place: Some("form".into()), ..Field::default() }),
            _ => {}
        }
    }
    out
}

const JVM_INJECTED: &[&str] = &[
    "HttpServletRequest", "HttpServletResponse", "ServletRequest", "ServletResponse", "Principal", "Authentication", "Model", "ModelMap", "ModelAndView", "BindingResult", "Errors", "HttpSession", "Locale", "TimeZone", "WebRequest", "NativeWebRequest", "UriComponentsBuilder", "ServerWebExchange", "ServerHttpRequest", "ServerHttpResponse", "HttpHeaders", "HttpEntity", "RequestEntity", "RedirectAttributes", "SessionStatus", "UserDetails", "Jwt", "JwtAuthenticationToken", "OAuth2User", "OidcUser", "Continuation", "UriInfo", "SecurityContext", "InputStream", "OutputStream", "Reader", "Writer",
];
const JVM_SIMPLE: &[&str] = &["String", "int", "Integer", "Int", "long", "Long", "boolean", "Boolean", "double", "Double", "float", "Float", "short", "Short", "BigDecimal", "BigInteger", "UUID", "LocalDate", "LocalDateTime", "Instant", "OffsetDateTime", "ZonedDateTime", "char", "Character"];

/// Spring and JAX-RS: the annotation says where a parameter comes from; request, session, principal and paging objects are injected.
pub(crate) fn jvm(sig: &str, path: &str, kotlin: bool, jaxrs: bool) -> Sig {
    let mut out = Sig { params: path_params(path), read: true, ..Sig::default() };
    for p in split_top(sig, b',') {
        let (notes, rest) = annotations(p);
        let rest = rest.trim().trim_start_matches("final ").trim_start_matches("vararg ");
        let (name, kind, has_default) = if kotlin {
            let name = ident(rest);
            let after = rest[name.len()..].trim_start().strip_prefix(':').unwrap_or("");
            (name, after.split('=').next().unwrap_or(after).trim(), after.contains('='))
        } else {
            let name = last_ident(rest);
            (name, rest[..rest.len() - name.len()].trim(), false)
        };
        if name.is_empty() {
            continue;
        }
        let core = last_ident(kind.split(['<', '?']).next().unwrap_or(kind));
        let nullable = kind.ends_with('?') || kind.starts_with("Optional<") || has_default;
        let known = notes.iter().find(|(n, _)| ["PathVariable", "RequestParam", "RequestHeader", "CookieValue", "RequestBody", "RequestPart", "ModelAttribute", "PathParam", "QueryParam", "HeaderParam", "CookieParam", "FormParam", "MatrixVariable"].contains(n));
        let Some((what, args)) = known else {
            if !notes.is_empty() && !notes.iter().all(|(n, _)| ["Valid", "Validated", "NotNull", "Nullable", "Parameter"].contains(n)) || JVM_INJECTED.contains(&core) {
                continue;
            }
            if core == "Pageable" || core == "PageRequest" {
                for n in ["page", "size", "sort"].into_iter().filter(|n| !out.params.iter().any(|f| f.name == *n)).collect::<Vec<_>>() {
                    out.params.push(Field { name: n.into(), kind: if n == "sort" { "String".into() } else { "int".into() }, place: Some("query".into()), ..Field::default() });
                }
            } else if core == "MultipartFile" {
                out.params.push(Field { name: name.into(), kind: "file".into(), required: true, place: Some("form".into()), ..Field::default() });
            } else if jaxrs && out.body.is_none() {
                out.body = Some(kind.to_string());
            } else if JVM_SIMPLE.contains(&core) {
                out.params.push(Field { name: name.into(), kind: kind.into(), place: Some("query".into()), ..Field::default() });
            }
            continue;
        };
        let given = args.first().and_then(|a| quoted(a)).or_else(|| kwarg(args, "value").or_else(|| kwarg(args, "name")).and_then(quoted)).unwrap_or_else(|| name.to_string());
        let default = kwarg(args, "defaultValue").and_then(quoted);
        let required = kwarg(args, "required").is_none_or(|r| r != "false") && default.is_none() && !nullable;
        let place = match *what {
            "PathVariable" | "PathParam" => "path",
            "RequestParam" | "QueryParam" | "MatrixVariable" => "query",
            "RequestHeader" | "HeaderParam" => "header",
            "CookieValue" | "CookieParam" => "cookie",
            "RequestBody" => {
                if out.body.is_none() {
                    out.body = Some(kind.to_string());
                }
                continue;
            }
            _ => "form",
        };
        if place == "path" {
            match out.params.iter_mut().find(|f| f.name == given) {
                Some(f) => f.kind = kind.to_string(),
                None => out.params.push(Field { name: given, kind: kind.into(), required: true, place: Some("path".into()), ..Field::default() }),
            }
            continue;
        }
        out.params.push(Field { name: given, kind: if core == "MultipartFile" { "file".into() } else { kind.into() }, required, default, note: None, place: Some(place.into()) });
    }
    out
}

/// The parameters and body of an endpoint the code declares, with `text` the file its handler is in.
pub(crate) fn read(e: &Endpoint, text: Option<&str>, types: &PyTypes, schemas: &[Schema]) -> Sig {
    let fallback = || Sig { params: path_params(&e.path), ..Sig::default() };
    let Some(text) = text else { return fallback() };
    let handler = e.handler.rsplit(['.', '#']).next().unwrap_or(&e.handler);
    if handler.is_empty() || e.method == "WS" {
        return fallback();
    }
    let ext = e.file.rsplit_once('.').map(|(_, x)| x).unwrap_or("");
    match ext {
        "py" if text.contains("fastapi") || text.contains("APIRouter") => match signature(text, e.line, handler, &["def"]) {
            Some(sig) => fastapi(sig, &e.method, &e.path, types, schemas),
            None => fallback(),
        },
        "ts" | "js" | "mjs" | "cjs" if text.contains("@nestjs/") => match signature(text, e.line, handler, &[]) {
            Some(sig) => nest(sig, &e.path),
            None => fallback(),
        },
        "java" | "kt" => match signature(text, e.line, handler, &[]) {
            Some(sig) => jvm(sig, &e.path, ext == "kt", text.contains(".ws.rs.")),
            None => fallback(),
        },
        _ => fallback(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types() -> (PyTypes, Vec<Schema>) {
        let mut t = PyTypes::default();
        t.aliases.insert("CurrentAdmin".into(), "Annotated[Admin, Depends(get_current_admin)]".into());
        t.aliases.insert("DbSession".into(), "Annotated[AsyncSession, Depends(get_db)]".into());
        t.aliases.insert("PageSize".into(), "Annotated[int, Query(ge=1, le=100, description=\"Rows per page\")]".into());
        t.aliases.insert("AdminDep".into(), "Depends(get_current_admin)".into());
        t.models.extend(["OrderIn".to_string(), "OrderFilter".to_string(), "Note".to_string()]);
        t.enums.insert("OrderState".into());
        let filter = Schema { name: "OrderFilter".into(), fields: vec![Field { name: "state".into(), kind: "str | None".into(), ..Field::default() }, Field { name: "limit".into(), kind: "Annotated[int, Query(ge=1, alias=\"limit\", description=\"Rows\")]".into(), default: Some("20".into()), ..Field::default() }], file: "app/orders/schemas.py".into(), line: 1 };
        (t, vec![filter])
    }

    fn got(sig: &Sig) -> Vec<(String, String, bool)> {
        sig.params.iter().map(|f| (f.name.clone(), f.place.clone().unwrap_or_default(), f.required)).collect()
    }

    fn row(name: &str, place: &str, required: bool) -> (String, String, bool) {
        (name.to_string(), place.to_string(), required)
    }

    #[test]
    fn what_fastapi_injects_is_not_a_parameter() {
        let (t, schemas) = types();
        let sig = "
            order_id: int,
            payload: OrderIn,
            admin: CurrentAdmin,  # who is asking
            db: DbSession,
            session: Annotated[AsyncSession, Depends(get_db)],
            user: User = Depends(get_current_user),
            other: Admin = AdminDep,
            token: Annotated[str, Depends(oauth2_scheme)],
            creds: HTTPAuthorizationCredentials = Security(bearer),
            request: Request,
            response: Response,
            tasks: BackgroundTasks,
            page_size: PageSize = 20,
            q: str | None = None,
            state: OrderState = OrderState.open,
            tags: Annotated[list[str], Query()] = [],
            x_request_id: Annotated[str | None, Header()] = None,
            api_key: str = Header(..., alias=\"X-API-Key\"),
            session_id: Annotated[str, Cookie()],
            dry_run: bool = Query(False, description=\"Only validate\"),
            *,
            note: Annotated[Note, Body(embed=True)],
        ";
        let found = fastapi(sig, "PUT", "/admin/orders/{order_id}", &t, &schemas);
        assert_eq!(found.body.as_deref(), Some("OrderIn"));
        assert_eq!(
            got(&found),
            vec![
                row("order_id", "path", true),
                row("page_size", "query", false),
                row("q", "query", false),
                row("state", "query", false),
                row("tags", "query", false),
                row("x-request-id", "header", false),
                row("X-API-Key", "header", true),
                row("session_id", "cookie", true),
                row("dry_run", "query", false),
                row("note", "body", true),
            ]
        );
        let size = &found.params[1];
        assert_eq!((size.kind.as_str(), size.default.as_deref(), size.note.as_deref()), ("int", Some("20"), Some("Rows per page")));
        assert_eq!(found.params[8].note.as_deref(), Some("Only validate"));
    }

    #[test]
    fn models_spread_into_the_query_and_forms_stay_forms() {
        let (t, schemas) = types();
        let list = fastapi("filters: Annotated[OrderFilter, Depends()], admin: CurrentAdmin", "GET", "/orders", &t, &schemas);
        assert_eq!((got(&list), list.body.clone()), (vec![row("state", "query", false), row("limit", "query", false)], None));
        assert_eq!((list.params[1].kind.as_str(), list.params[1].note.as_deref()), ("int", Some("Rows")));
        let query_model = fastapi("filters: Annotated[OrderFilter, Query()]", "GET", "/orders", &t, &schemas);
        assert_eq!(got(&query_model), got(&list));
        let login = fastapi("form: OAuth2PasswordRequestForm = Depends()", "POST", "/token", &t, &schemas);
        assert_eq!(got(&login), vec![row("username", "form", true), row("password", "form", true)]);
        let upload = fastapi("file: UploadFile, title: str = Form(...), rows: list[OrderIn] = None, extra: dict[str, Any] | None = None", "POST", "/import", &t, &schemas);
        assert_eq!((got(&upload), upload.body.as_deref()), (vec![row("file", "form", true), row("title", "form", true), row("extra", "body", false)], Some("list[OrderIn]")));
        let bare = fastapi("", "GET", "/files/{file_path:path}", &t, &schemas);
        assert_eq!(got(&bare), vec![row("file_path", "path", true)]);
    }

    #[test]
    fn reads_templates_of_every_router() {
        let names = |p: &str| path_params(p).into_iter().map(|f| (f.name, f.kind)).collect::<Vec<_>>();
        assert_eq!(names("/orders/{order_id}/items/{item_id:int}"), vec![("order_id".to_string(), String::new()), ("item_id".to_string(), "int".to_string())]);
        assert_eq!(names("/users/:id/posts/:slug?"), vec![("id".to_string(), String::new()), ("slug".to_string(), String::new())]);
        assert_eq!(names("/pages/<int:page>/<name>"), vec![("page".to_string(), "int".to_string()), ("name".to_string(), String::new())]);
        assert!(names("/health").is_empty());
    }

    #[test]
    fn nest_and_spring_leave_out_what_they_inject() {
        let n = nest("@Param('id') id: string, @Query('page') page?: number, @Query() filter: ListDto, @Body() dto: UpdateOrderDto, @Headers('x-tenant') tenant: string, @Req() req: Request, @CurrentUser() user: User, @Res() res: Response", "/orders/:id");
        assert_eq!((got(&n), n.body.as_deref()), (vec![row("id", "path", true), row("page", "query", false), row("filter", "query", false), row("x-tenant", "header", true)], Some("UpdateOrderDto")));
        let j = jvm("@PathVariable Long id, @RequestParam(value = \"page\", defaultValue = \"0\") int page, @RequestParam String q, @RequestHeader(\"X-Tenant\") String tenant, @Valid @RequestBody OrderRequest body, @AuthenticationPrincipal UserDetails user, HttpServletRequest request, Pageable pageable, Principal principal", "/orders/{id}", false, false);
        assert_eq!((got(&j), j.body.as_deref()), (vec![row("id", "path", true), row("page", "query", false), row("q", "query", true), row("X-Tenant", "header", true), row("size", "query", false), row("sort", "query", false)], Some("OrderRequest")));
        let k = jvm("@PathVariable id: Long, @RequestParam q: String?, @RequestBody body: OrderRequest, @AuthenticationPrincipal user: Jwt", "/orders/{id}", true, false);
        assert_eq!((got(&k), k.body.as_deref()), (vec![row("id", "path", true), row("q", "query", false)], Some("OrderRequest")));
    }

    #[test]
    fn finds_the_handler_under_its_route() {
        let text = "from fastapi import APIRouter\nrouter = APIRouter()\n\ndef helper(x):\n    pass\n\n@router.get(\n    \"/{order_id}\",\n)\nasync def read_order(\n    order_id: int,\n    admin: CurrentAdmin,\n):\n    return helper(order_id)\n";
        let (t, schemas) = types();
        let e = Endpoint { method: "GET".into(), path: "/orders/{order_id}".into(), file: "app/orders/router.py".into(), line: 7, handler: "read_order".into(), ..Endpoint::default() };
        let found = read(&e, Some(text), &t, &schemas);
        assert_eq!((got(&found), found.read), (vec![row("order_id", "path", true)], true));
        assert_eq!(read(&e, None, &t, &schemas).params.len(), 1);
    }
}
