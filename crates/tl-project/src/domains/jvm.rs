//! Spring MVC and JAX-RS controllers, JPA entities, scheduled methods, listeners and HTTP clients, in Java or Kotlin.

use super::text::*;
use super::{file_name, Found, Sources};
use std::collections::HashMap;
use tl_core::domains::{CallKind, Endpoint, ExternalCall, Job, JobKind, Relation, RelationKind, Table};

const JVM: &[&str] = &["java", "kt"];
const MAPPINGS: &[(&str, &str)] = &[("@GetMapping", "GET"), ("@PostMapping", "POST"), ("@PutMapping", "PUT"), ("@PatchMapping", "PATCH"), ("@DeleteMapping", "DELETE"), ("@RequestMapping", "")];
const JAXRS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
const MODIFIERS: &[&str] = &["public", "private", "protected", "static", "final", "abstract", "synchronized", "override", "open", "suspend", "fun", "internal", "default"];

/// Annotations in a stretch of code, as (name, arguments, offset).
fn annotations(text: &str) -> Vec<(&str, &str, usize)> {
    let mut out = Vec::new();
    let quoted = Quoted::of(text);
    for (at, _) in text.match_indices('@').filter(|(at, _)| !quoted.holds(*at)) {
        if text[..at].ends_with(|c: char| is_ident(c)) {
            continue;
        }
        let name = ident(&text[at + 1..]);
        if name.is_empty() {
            continue;
        }
        let open = at + 1 + name.len();
        let args = if text[open..].starts_with('(') { balanced(text, open).map(|(inner, _)| inner).unwrap_or_default() } else { "" };
        out.push((name, args, at));
    }
    out
}

/// String constants by `Class.NAME` and, for a name one class has, by `NAME`; `own` is the class of the file being read.
struct Consts<'a> {
    all: &'a HashMap<String, String>,
    own: &'a str,
}

impl Consts<'_> {
    fn get(&self, expr: &str) -> Option<&String> {
        let name = last_ident(expr);
        let owner = expr.trim().strip_suffix(name).and_then(|o| o.strip_suffix('.')).map(last_ident);
        owner.and_then(|o| self.all.get(&format!("{o}.{name}"))).or_else(|| self.all.get(&format!("{}.{name}", self.own))).or_else(|| self.all.get(name))
    }
}

/// A string as an annotation writes it: a literal, a constant, or pieces joined with `+`.
fn value(expr: &str, consts: &Consts) -> String {
    let parts = split_top(expr, b'+');
    if parts.len() > 1 {
        return parts.iter().map(|p| value(p, consts)).collect();
    }
    let expr = expr.trim();
    str_lit(expr).unwrap_or_else(|| {
        let name = last_ident(expr);
        consts.get(expr).cloned().unwrap_or_else(|| if name.is_empty() { String::new() } else { format!("{{{name}}}") })
    })
}

/// The paths of a mapping annotation: its `value` or `path`, one or several.
fn mapping_paths(args: &str, consts: &Consts) -> Vec<String> {
    let parts = split_top(args, b',');
    let named = kwarg(&parts, "value").or_else(|| kwarg(&parts, "path"));
    let first = parts.first().copied().filter(|p| {
        let name = ident(p);
        !p[name.len()..].trim_start().starts_with('=') || name.is_empty()
    });
    let Some(given) = named.or(first) else { return vec![String::new()] };
    let given = given.trim();
    let list = given.strip_prefix('{').map(|g| g.trim_end_matches('}')).or_else(|| given.strip_prefix('[').map(|g| g.trim_end_matches(']'))).or_else(|| given.strip_prefix("arrayOf(").map(|g| g.trim_end_matches(')')));
    let found: Vec<String> = match list {
        Some(items) => split_top(items, b',').iter().map(|i| value(i, consts)).collect(),
        None => vec![value(given, consts)],
    };
    if found.is_empty() { vec![String::new()] } else { found }
}

fn consts(src: &Sources) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut clashing: Vec<String> = Vec::new();
    let mut joined: Vec<(&str, &str, &str)> = Vec::new();
    for (rel, text) in src.of(JVM).filter(|(rel, _)| !super::is_test(rel)) {
        let interface = text.contains("interface ");
        for line in text.lines().filter(|l| l.contains('"') && (l.contains("static final String") || l.contains("const val") || interface && l.trim_start().starts_with("String "))) {
            let Some((left, right)) = line.split_once('=') else { continue };
            let name = last_ident(left.trim().split(':').next().unwrap_or_default());
            let right = right.trim().trim_end_matches(';');
            if split_top(right, b'+').len() > 1 {
                joined.push((class_of(rel), name, right));
            } else if let Some(v) = str_lit(right).filter(|_| !name.is_empty()) {
                if out.get(name).is_some_and(|old| *old != v) {
                    clashing.push(name.to_string());
                }
                out.insert(format!("{}.{name}", class_of(rel)), v.clone());
                out.insert(name.to_string(), v);
            }
        }
    }
    out.retain(|k, _| !clashing.contains(k));
    for _ in 0..4 {
        for (class, name, expr) in &joined {
            let made = value(expr, &Consts { all: &out, own: class });
            if made.contains(|c| c == '{') && split_top(expr, b'+').iter().any(|p| str_lit(p).is_none() && value(p, &Consts { all: &out, own: class }).starts_with('{')) {
                continue;
            }
            out.insert(format!("{class}.{name}"), made.clone());
            out.entry(name.to_string()).or_insert(made);
        }
    }
    out
}

fn class_of(rel: &str) -> &str {
    file_name(rel).split('.').next().unwrap_or_default()
}

/// The folder a module's `src/main` sits in.
fn module_of(rel: &str) -> &str {
    rel.find("src/main/").map(|i| &rel[..i]).unwrap_or_default()
}

/// `server.servlet.context-path` from each module's properties or YAML, by the module's folder.
fn context_paths(src: &Sources) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for name in ["application.properties", "application.yml", "application.yaml"] {
        for (rel, text) in src.named(name) {
            for line in text.lines() {
                let t = line.trim();
                if let Some(v) = t.strip_prefix("server.servlet.context-path").or_else(|| t.strip_prefix("context-path")).or_else(|| t.strip_prefix("server.servlet.contextPath")) {
                    let v = v.trim_start_matches([' ', '=', ':']).trim().trim_matches(['"', '\'']);
                    if v.starts_with('/') && !out.iter().any(|(m, _)| m == module_of(rel)) {
                        out.push((module_of(rel).to_string(), v.to_string()));
                    }
                }
            }
        }
    }
    out
}

/// Who may call it, from security annotations.
fn guards(found: &[(&str, &str, usize)]) -> Vec<String> {
    found.iter().filter(|(name, _, _)| ["PreAuthorize", "Secured", "RolesAllowed", "PostAuthorize", "RequiresRoles", "RequiresPermissions", "Authenticated"].contains(name)).map(|(name, args, _)| if args.is_empty() { name.to_string() } else { format!("{name}({})", args.trim().trim_matches('"').chars().take(48).collect::<String>()) }).collect()
}

fn unwrap_type(t: &str) -> Option<String> {
    let mut t = t.trim();
    for wrap in ["ResponseEntity<", "Mono<", "Flux<", "CompletableFuture<", "Optional<", "Deferred<", "Response<"] {
        if let Some(inner) = t.strip_prefix(wrap) {
            t = inner.strip_suffix('>').unwrap_or(inner).trim();
        }
    }
    let core = last_ident(t.trim_end_matches(['>', '?']).rsplit(['<', ',']).next().unwrap_or(t));
    (camel(core) && !["Void", "Unit", "Object", "String", "Any", "Response", "ResponseEntity", "Map", "Nothing"].contains(&core)).then(|| t.chars().take(80).collect())
}

/// The method declared at `from`: its name, parameters and return type.
fn method(body: &str, from: usize, kotlin: bool) -> Option<(String, &str, Option<String>)> {
    let open = body[from..].find('(').map(|i| from + i)?;
    let head = body[from..open].trim();
    if head.contains(['{', '}', ';', '=']) {
        return None;
    }
    let name = last_ident(head).to_string();
    let (params, close) = balanced(body, open)?;
    let returns = if kotlin {
        body[close..].split(['{', '=', '\n']).next().and_then(|r| r.trim().strip_prefix(':')).and_then(unwrap_type)
    } else {
        let words: Vec<&str> = split_top(&head[..head.len() - name.len()], b' ').into_iter().filter(|w| !MODIFIERS.contains(w) && !w.starts_with('@') && !w.is_empty()).collect();
        words.last().and_then(|t| unwrap_type(t))
    };
    (!name.is_empty()).then_some((name, params, returns))
}

fn body_param(params: &str, kotlin: bool, jaxrs: bool) -> Option<String> {
    // JAX-RS reads the body into the one parameter that carries no annotation.
    let param = split_top(params, b',').into_iter().find(|p| if jaxrs { !p.contains('@') } else { p.contains("@RequestBody") })?;
    let t = if kotlin {
        param.rsplit_once(':').map(|(_, t)| t.trim())?
    } else {
        let words: Vec<&str> = param.split_whitespace().filter(|w| !w.starts_with('@') && *w != "final").collect();
        words.len().checked_sub(2).map(|i| words[i])?
    };
    let core = last_ident(t.trim_end_matches(['>', '?']));
    camel(core).then(|| t.to_string())
}

struct Class<'a> {
    name: &'a str,
    /// Annotations and modifiers before the `class` keyword.
    head: &'a str,
    /// What it extends and implements, as written.
    above: &'a str,
    /// Constructor parameters and body.
    inner: &'a str,
    at: usize,
    inner_at: usize,
}

fn classes(text: &str) -> Vec<Class<'_>> {
    let mut out = Vec::new();
    for keyword in ["class ", "interface "] {
        for at in words(text, keyword.trim_end()) {
            let name_at = at + keyword.len();
            if !text[at..].starts_with(keyword) {
                continue;
            }
            let name = ident(&text[name_at..]);
            if name.is_empty() || !name.starts_with(|c: char| c.is_uppercase()) {
                continue;
            }
            let head_at = stack_start(text, at);
            let after = name_at + name.len();
            let Some(open) = text[after..].find(['{', '(']).map(|i| after + i) else { continue };
            let mut end = match balanced(text, open) {
                Some((_, e)) => e,
                None => continue,
            };
            let mut above = &text[after..open];
            if text[open..].starts_with('(')
                && let Some(brace) = text[end..].find('{').filter(|i| !text[end..end + i].contains('\n') || text[end..end + i].trim().starts_with([':', ')']) || text[end..end + i].trim().is_empty())
                && let Some((_, e)) = balanced(text, end + brace)
            {
                above = &text[end..end + brace];
                end = e;
            }
            out.push(Class { name, head: &text[head_at..at], above, inner: &text[open..end], at, inner_at: open });
        }
    }
    out
}

/// `served_by` is the mapping of the controller that implements an interface with the routes, when the interface has none.
fn controller(rel: &str, class: &Class, base: &str, served_by: Option<&[String]>, consts: &Consts, starts: &[usize], out: &mut Found) {
    let kotlin = rel.ends_with(".kt");
    let head = annotations(class.head);
    let jaxrs = head.iter().any(|(n, _, _)| *n == "Path") && !head.iter().any(|(n, _, _)| *n == "RestController" || *n == "Controller");
    let class_paths: Vec<String> = head.iter().find(|(n, _, _)| *n == if jaxrs { "Path" } else { "RequestMapping" }).map(|(_, args, _)| mapping_paths(args, consts)).or_else(|| served_by.map(<[String]>::to_vec)).unwrap_or_else(|| vec![String::new()]);
    let class_auth = guards(&head);
    let body = class.inner;
    let found = annotations(body);
    for (i, (name, args, at)) in found.iter().enumerate() {
        let methods: Vec<String> = if jaxrs {
            if !JAXRS.contains(name) {
                continue;
            }
            vec![name.to_string()]
        } else {
            let Some((_, verb)) = MAPPINGS.iter().find(|(m, _)| &m[1..] == *name) else { continue };
            if verb.is_empty() {
                let listed: Vec<String> = args.match_indices("RequestMethod.").map(|(i, _)| ident(&args[i + 14..]).to_string()).collect();
                if listed.is_empty() { vec!["ANY".to_string()] } else { listed }
            } else {
                vec![verb.to_string()]
            }
        };
        let start = stack_start(body, *at);
        let mut around: Vec<(&str, &str, usize)> = found.iter().filter(|(_, _, a)| *a >= start && a < at).copied().collect();
        let mut cursor = at + 1 + name.len() + if args.is_empty() && !body[at + 1 + name.len()..].starts_with('(') { 0 } else { args.len() + 2 };
        for next in found.iter().skip(i + 1) {
            if !body[cursor..next.2].trim().is_empty() {
                break;
            }
            around.push(*next);
            cursor = next.2 + 1 + next.0.len() + if next.1.is_empty() && !body[next.2 + 1 + next.0.len()..].starts_with('(') { 0 } else { next.1.len() + 2 };
        }
        let Some((handler, params, returns)) = method(body, cursor, kotlin) else { continue };
        let method_paths = if jaxrs { around.iter().find(|(n, _, _)| *n == "Path").map(|(_, a, _)| mapping_paths(a, consts)).unwrap_or_else(|| vec![String::new()]) } else { mapping_paths(args, consts) };
        let mut auth = class_auth.clone();
        for g in guards(&around) {
            if !auth.contains(&g) {
                auth.push(g);
            }
        }
        for class_path in &class_paths {
            for method_path in &method_paths {
                let mut path = join("", base);
                for part in [class_path.as_str(), method_path.as_str()] {
                    if !part.trim_matches('/').is_empty() {
                        path = join(&path, part);
                    }
                }
                for m in &methods {
                    out.endpoints.push(Endpoint { method: m.clone(), path: path.clone(), file: rel.to_string(), line: line_at(starts, class.inner_at + at), handler: format!("{}.{handler}", class.name), auth: auth.clone(), request: body_param(params, kotlin, jaxrs), response: returns.clone(), ..Endpoint::default() });
                }
            }
        }
        out.frameworks.insert(if jaxrs { "JAX-RS" } else { "Spring" });
    }
}

/// The field declared under the annotation at `at`, past any other annotations on it.
fn declaration(body: &str, at: usize) -> &str {
    let mut cursor = at;
    loop {
        let rest = &body[cursor..];
        let skipped = rest.len() - rest.trim_start().len();
        if !rest[skipped..].starts_with('@') {
            cursor += skipped;
            break;
        }
        let open = cursor + skipped + 1 + ident(&rest[skipped + 1..]).len();
        cursor = if body[open..].starts_with('(') { balanced(body, open).map(|(_, end)| end).unwrap_or(open) } else { open };
    }
    let rest = &body[cursor..];
    &rest[..rest.find([';', '=', ',', '\n', ')']).unwrap_or(rest.len())]
}

fn entity(rel: &str, class: &Class, starts: &[usize], out: &mut Found) {
    let kotlin = rel.ends_with(".kt");
    let head = annotations(class.head);
    let named = head.iter().find(|(n, _, _)| *n == "Table").and_then(|(_, args, _)| kwarg(&split_top(args, b','), "name")).and_then(str_lit);
    let body = class.inner;
    let found = annotations(body);
    let mut relations: Vec<Relation> = Vec::new();
    for (name, args, at) in &found {
        let kind = match *name {
            "ManyToOne" => RelationKind::BelongsTo,
            "OneToMany" => RelationKind::HasMany,
            "OneToOne" => RelationKind::HasOne,
            "ManyToMany" => RelationKind::ManyToMany,
            _ => continue,
        };
        let explicit = kwarg(&split_top(args, b','), "targetEntity").map(|t| last_ident(t.trim_end_matches(".class").trim_end_matches("::class")).to_string());
        let decl = declaration(body, *at);
        let target = explicit.or_else(|| {
            let t = if kotlin { decl.split(':').nth(1)?.trim() } else { decl.split_whitespace().find(|w| !MODIFIERS.contains(w) && camel(last_ident(w.trim_end_matches('>'))))? };
            Some(last_ident(t.trim_end_matches(['>', '?', ' '])).to_string())
        });
        if let Some(t) = target.filter(|t| camel(t) && !relations.iter().any(|r| r.to == *t)) {
            relations.push(Relation { to: t, kind });
        }
    }
    let columns = if kotlin { body.matches("val ").count() + body.matches("var ").count() } else { body.lines().map(str::trim).filter(|l| (l.starts_with("private ") || l.starts_with("protected ")) && l.ends_with(';') && !l.contains('(')).count() };
    out.frameworks.insert("JPA");
    out.tables.push(Table { name: named.unwrap_or_else(|| snake(class.name)), entity: class.name.to_string(), file: rel.to_string(), line: line_at(starts, class.at), columns: columns as u32, relations });
}

fn jobs_and_calls(rel: &str, text: &str, out: &mut Found) {
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        let at = n as u32 + 1;
        for (marker, kind) in [("@Scheduled(", JobKind::Cron), ("@KafkaListener(", JobKind::Consumer), ("@RabbitListener(", JobKind::Consumer), ("@SqsListener(", JobKind::Consumer), ("@JmsListener(", JobKind::Consumer)] {
            let Some(i) = t.find(marker) else { continue };
            let args = balanced(t, i + marker.len() - 1).map(|(inner, _)| inner).unwrap_or(&t[i + marker.len()..]);
            let below = text.lines().skip(n + 1).take(4).find_map(|l| l.find('(').filter(|_| !l.trim().starts_with('@')).map(|p| last_ident(&l[..p]).to_string())).filter(|name| !name.is_empty());
            let first = strings(args).into_iter().next();
            let name = if kind == JobKind::Cron { below.unwrap_or_else(|| file_name(rel).to_string()) } else { first.clone().or(below).unwrap_or_else(|| file_name(rel).to_string()) };
            out.jobs.push(Job { name, kind, schedule: if kind == JobKind::Cron { Some(args.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect()) } else { first }, file: rel.to_string(), line: at });
        }
        for (marker, via, kind) in [("restTemplate.", "RestTemplate", CallKind::Http), ("WebClient.", "WebClient", CallKind::Http), ("webClient.", "WebClient", CallKind::Http), ("@FeignClient(", "FeignClient", CallKind::Http), ("HttpClient.new", "HttpClient", CallKind::Http), ("OkHttpClient(", "OkHttp", CallKind::Http), ("kafkaTemplate.send(", "kafka", CallKind::Queue), ("rabbitTemplate.convertAndSend(", "rabbitmq", CallKind::Queue), ("sqsTemplate.send(", "aws sqs", CallKind::Queue)] {
            if t.contains(marker) && !t.starts_with("import ") && !t.starts_with("//") {
                out.call(ExternalCall { kind, via: via.to_string(), target: host_in(t).or_else(|| (marker == "@FeignClient(").then(|| strings(t).into_iter().next()).flatten()), file: rel.to_string(), line: at });
            }
        }
    }
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    if src.of(JVM).next().is_none() {
        return;
    }
    let consts = consts(src);
    let contexts = context_paths(src);
    // Interfaces that carry the mappings of the controllers implementing them.
    let mut implemented: HashMap<String, Vec<String>> = HashMap::new();
    for (rel, text) in src.of(JVM).filter(|(rel, text)| !super::is_test(rel) && text.contains("Controller")) {
        for class in classes(text) {
            let head = annotations(class.head);
            if !head.iter().any(|(n, _, _)| *n == "RestController" || *n == "Controller") {
                continue;
            }
            let own = head.iter().find(|(n, _, _)| *n == "RequestMapping").map(|(_, args, _)| mapping_paths(args, &Consts { all: &consts, own: class_of(rel) })).unwrap_or_else(|| vec![String::new()]);
            for parent in class.above.split(|c: char| !is_ident(c)).filter(|p| camel(p)) {
                implemented.entry(parent.to_string()).or_insert_with(|| own.clone());
            }
        }
    }
    let app_path = src.of(JVM).find_map(|(_, text)| text.find("@ApplicationPath(").and_then(|at| balanced(text, at + 16)).and_then(|(inner, _)| str_lit(inner)));
    for (rel, text) in src.of(JVM) {
        if super::is_test(rel) {
            continue;
        }
        let context = contexts.iter().filter(|(m, _)| rel.starts_with(m.as_str())).max_by_key(|(m, _)| m.len()).map(|(_, c)| c.clone()).unwrap_or_default();
        let consts = Consts { all: &consts, own: class_of(rel) };
        let interesting = ["Controller", "@Path(", "@Entity", "Mapping"].iter().any(|m| text.contains(m));
        if interesting {
            let starts = line_starts(text);
            for class in classes(text) {
                let head = annotations(class.head);
                let has = |name: &str| head.iter().any(|(n, _, _)| *n == name);
                if has("RestController") || has("Controller") {
                    controller(rel, &class, &context, None, &consts, &starts, out);
                } else if !has("FeignClient") && let Some(by) = implemented.get(class.name) {
                    controller(rel, &class, &context, Some(by), &consts, &starts, out);
                } else if has("Path") {
                    controller(rel, &class, &join(&context, app_path.as_deref().unwrap_or_default()), None, &consts, &starts, out);
                }
                if has("Entity") {
                    entity(rel, &class, &starts, out);
                }
            }
        }
        jobs_and_calls(rel, text, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;
    use tl_core::domains::{JobKind, Relation, RelationKind};

    #[test]
    fn spring_controllers_in_java_and_kotlin() {
        let found = scan(&[
            ("pom.xml", "<artifactId>spring-boot-starter-web</artifactId>"),
            ("src/main/resources/application.properties", "server.port=8080\nserver.servlet.context-path=/shop\n"),
            ("src/main/java/com/acme/shop/Paths.java", "package com.acme.shop;\npublic final class Paths {\n    public static final String ORDERS = \"/api/orders\";\n}\n"),
            (
                "src/main/java/com/acme/shop/order/OrderController.java",
                "package com.acme.shop.order;\n\nimport org.springframework.web.bind.annotation.*;\n\n@RestController\n@RequestMapping(Paths.ORDERS)\n@PreAuthorize(\"hasRole('USER')\")\npublic class OrderController {\n\n    private final OrderService orders;\n\n    @GetMapping(\"/{id}\")\n    public ResponseEntity<OrderDto> get(@PathVariable Long id) {\n        return ResponseEntity.ok(orders.get(id));\n    }\n\n    @PostMapping\n    @PreAuthorize(\"hasRole('ADMIN')\")\n    public OrderDto create(@Valid @RequestBody CreateOrderRequest request) {\n        return orders.create(request);\n    }\n\n    @RequestMapping(value = {\"/search\", \"/find\"}, method = RequestMethod.GET)\n    public List<OrderDto> search(@RequestParam String q) {\n        return orders.search(q);\n    }\n}\n",
            ),
            ("src/main/kotlin/com/acme/shop/cart/CartController.kt", "@RestController\n@RequestMapping(\"/api/carts\")\nclass CartController(private val carts: CartService) {\n\n    @DeleteMapping(\"/{id}/items/{itemId}\")\n    fun removeItem(@PathVariable id: Long, @PathVariable itemId: Long): CartDto = carts.remove(id, itemId)\n\n    @PutMapping(\"/{id}\")\n    suspend fun replace(@PathVariable id: Long, @RequestBody body: CartRequest): ResponseEntity<CartDto> {\n        return ResponseEntity.ok(carts.replace(id, body))\n    }\n}\n"),
            ("src/main/java/com/acme/shop/web/HealthResource.java", "@Path(\"/health\")\npublic class HealthResource {\n    @GET\n    @Path(\"/live\")\n    public Response live() {\n        return Response.ok().build();\n    }\n}\n"),
            ("src/test/java/com/acme/shop/order/OrderControllerTest.java", "@RestController\nclass T { @GetMapping(\"/nope\") void x() {} }\n"),
        ]);
        let mut rows: Vec<String> = found.endpoints.iter().map(|e| format!("{} {} :{} {} [{}] {:?} {:?}", e.method, e.path, e.line, e.handler, e.auth.join(","), e.request, e.response)).collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                "DELETE /shop/api/carts/{id}/items/{itemId} :5 CartController.removeItem [] None Some(\"CartDto\")",
                "GET /shop/api/orders/find :23 OrderController.search [PreAuthorize(hasRole('USER'))] None Some(\"List<OrderDto>\")",
                "GET /shop/api/orders/search :23 OrderController.search [PreAuthorize(hasRole('USER'))] None Some(\"List<OrderDto>\")",
                "GET /shop/api/orders/{id} :12 OrderController.get [PreAuthorize(hasRole('USER'))] None Some(\"OrderDto\")",
                "GET /shop/health/live :3 HealthResource.live [] None None",
                "POST /shop/api/orders :17 OrderController.create [PreAuthorize(hasRole('USER')),PreAuthorize(hasRole('ADMIN'))] Some(\"CreateOrderRequest\") Some(\"OrderDto\")",
                "PUT /shop/api/carts/{id} :8 CartController.replace [] Some(\"CartRequest\") Some(\"CartDto\")",
            ]
        );
        assert_eq!(found.frameworks, vec!["JAX-RS", "Spring"]);
    }

    #[test]
    fn jpa_entities_scheduled_methods_and_listeners() {
        let found = scan(&[
            ("build.gradle.kts", "implementation(\"org.springframework.boot:spring-boot-starter-data-jpa\")"),
            (
                "src/main/java/com/acme/shop/order/Order.java",
                "@Entity\n@Table(name = \"orders\")\npublic class Order {\n    @Id\n    private Long id;\n    private BigDecimal total;\n\n    @ManyToOne(fetch = FetchType.LAZY)\n    @JoinColumn(name = \"customer_id\")\n    private Customer customer;\n\n    @OneToMany(mappedBy = \"order\")\n    private List<OrderLine> lines = new ArrayList<>();\n}\n",
            ),
            ("src/main/kotlin/com/acme/shop/cart/Cart.kt", "@Entity\nclass Cart(\n    @Id val id: Long,\n    @OneToOne val owner: Customer,\n)\n"),
            ("src/main/java/com/acme/shop/jobs/Nightly.java", "public class Nightly {\n    @Scheduled(cron = \"0 0 3 * * *\")\n    public void purge() {}\n\n    @KafkaListener(topics = \"orders.created\")\n    public void onOrder(String payload) {\n        restTemplate.postForEntity(\"https://hooks.partner.example/orders\", payload, Void.class);\n    }\n}\n"),
        ]);
        let t = |entity: &str| found.tables.iter().find(|t| t.entity == entity).unwrap_or_else(|| panic!("{entity} in {:?}", found.tables)).clone();
        let rel = |to: &str, kind| Relation { to: to.to_string(), kind };
        assert_eq!((t("Order").name, t("Order").line, t("Order").columns), ("orders".to_string(), 3, 3));
        assert_eq!(t("Order").relations, vec![rel("Customer", RelationKind::BelongsTo), rel("OrderLine", RelationKind::HasMany)]);
        assert_eq!((t("Cart").name, t("Cart").columns, t("Cart").relations), ("cart".to_string(), 2, vec![rel("Customer", RelationKind::HasOne)]));
        let jobs: Vec<(String, JobKind, Option<String>)> = found.jobs.iter().map(|j| (j.name.clone(), j.kind, j.schedule.clone())).collect();
        assert_eq!(jobs, vec![("purge".to_string(), JobKind::Cron, Some("cron = \"0 0 3 * * *\"".to_string())), ("orders.created".to_string(), JobKind::Consumer, Some("orders.created".to_string()))]);
        assert_eq!(found.calls.iter().map(|c| (c.via.as_str(), c.target.as_deref())).collect::<Vec<_>>(), vec![("RestTemplate", Some("hooks.partner.example"))]);
    }
}
