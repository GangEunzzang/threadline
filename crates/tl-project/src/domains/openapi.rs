//! OpenAPI and Swagger files: their operations are matched with the routes found in the code. A matched route keeps
//! its handler and takes the file's tags, summary and models; operations with no handler are listed from the file.

use super::text::*;
use super::{ext, Found, Sources};
use tl_core::domains::{path_key, Endpoint, SpecState};

const METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Map(Vec<(String, Node, u32)>),
    Seq(Vec<Node>),
    Text(String),
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(items) => items.iter().find(|(k, _, _)| k == key).map(|(_, v, _)| v),
            _ => None,
        }
    }

    fn at(&self, path: &[&str]) -> Option<&Node> {
        path.iter().try_fold(self, |n, k| n.get(k))
    }

    fn text(&self) -> Option<&str> {
        match self {
            Node::Text(t) => Some(t),
            _ => None,
        }
    }

    fn items(&self) -> &[(String, Node, u32)] {
        match self {
            Node::Map(items) => items,
            _ => &[],
        }
    }

    fn list(&self) -> Vec<&Node> {
        match self {
            Node::Seq(items) => items.iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The first `$ref` anywhere under this node, as the model's name.
    fn model(&self) -> Option<String> {
        match self {
            Node::Map(items) => items.iter().find_map(|(k, v, _)| if k == "$ref" { v.text().map(|t| t.rsplit('/').next().unwrap_or(t).to_string()) } else { v.model() }),
            Node::Seq(items) => items.iter().find_map(Node::model),
            Node::Text(_) => None,
        }
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    str_lit(s).unwrap_or_else(|| s.split(" #").next().unwrap_or(s).trim().to_string())
}

/// `key: value` split at the first colon outside quotes that ends the key.
fn key_value(content: &str) -> Option<(String, &str)> {
    let bytes = content.as_bytes();
    let mut quote: Option<u8> = None;
    for (i, b) in bytes.iter().enumerate() {
        match quote {
            Some(q) if *b == q => quote = None,
            Some(_) => {}
            None if *b == b'"' || *b == b'\'' => quote = Some(*b),
            None if *b == b':' && (i + 1 == bytes.len() || bytes[i + 1] == b' ') => return Some((unquote(&content[..i]), content[i + 1..].trim())),
            None => {}
        }
    }
    None
}

struct Line<'a> {
    indent: usize,
    content: &'a str,
    number: u32,
}

/// Enough YAML for an API description: nested maps, lists, quoted keys and flow lists. Block scalars are skipped.
fn yaml(lines: &[Line], pos: &mut usize, indent: usize) -> Node {
    let Some(first) = lines.get(*pos) else { return Node::Text(String::new()) };
    if first.content.starts_with("- ") || first.content == "-" {
        let mut items = Vec::new();
        while let Some(l) = lines.get(*pos).filter(|l| l.indent == indent && (l.content.starts_with("- ") || l.content == "-")) {
            let rest = l.content[1..].trim_start();
            let inner_indent = indent + (l.content.len() - rest.len());
            if rest.is_empty() {
                *pos += 1;
                items.push(match lines.get(*pos).filter(|n| n.indent > indent) {
                    Some(n) => yaml(lines, pos, n.indent),
                    None => Node::Text(String::new()),
                });
            } else if key_value(rest).is_some() {
                let mut virtual_lines: Vec<Line> = vec![Line { indent: inner_indent, content: rest, number: l.number }];
                let mut end = *pos + 1;
                while let Some(n) = lines.get(end).filter(|n| n.indent > indent) {
                    virtual_lines.push(Line { indent: n.indent, content: n.content, number: n.number });
                    end += 1;
                }
                let mut inner = 0;
                items.push(yaml(&virtual_lines, &mut inner, inner_indent));
                *pos = end;
            } else {
                items.push(Node::Text(unquote(rest)));
                *pos += 1;
            }
        }
        return Node::Seq(items);
    }
    let mut items = Vec::new();
    while let Some(l) = lines.get(*pos).filter(|l| l.indent == indent) {
        let Some((key, value)) = key_value(l.content) else {
            *pos += 1;
            continue;
        };
        *pos += 1;
        let node = if value.is_empty() {
            match lines.get(*pos) {
                Some(n) if n.indent > indent => yaml(lines, pos, n.indent),
                Some(n) if n.indent == indent && n.content.starts_with("- ") => yaml(lines, pos, indent),
                _ => Node::Text(String::new()),
            }
        } else if value.starts_with('|') || value.starts_with('>') {
            while lines.get(*pos).is_some_and(|n| n.indent > indent) {
                *pos += 1;
            }
            Node::Text(String::new())
        } else if let Some(inner) = value.strip_prefix('[') {
            Node::Seq(split_top(inner.trim_end_matches(']'), b',').iter().map(|s| Node::Text(unquote(s))).collect())
        } else {
            Node::Text(unquote(value))
        };
        items.push((key, node, l.number));
    }
    Node::Map(items)
}

fn parse_yaml(text: &str) -> Node {
    let lines: Vec<Line> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#') && l.trim() != "---")
        .map(|(n, l)| Line { indent: l.len() - l.trim_start().len(), content: l.trim(), number: n as u32 + 1 })
        .collect();
    let indent = lines.first().map_or(0, |l| l.indent);
    yaml(&lines, &mut 0, indent)
}

fn from_json(value: &serde_json::Value, text: &str) -> Node {
    match value {
        serde_json::Value::Object(map) => Node::Map(
            map.iter()
                .map(|(k, v)| {
                    let line = if k.starts_with('/') { text.find(&format!("\"{k}\"")).map(|at| text[..at].matches('\n').count() as u32 + 1).unwrap_or(1) } else { 0 };
                    (k.clone(), from_json(v, text), line)
                })
                .collect(),
        ),
        serde_json::Value::Array(items) => Node::Seq(items.iter().map(|v| from_json(v, text)).collect()),
        serde_json::Value::String(s) => Node::Text(s.clone()),
        other => Node::Text(other.to_string()),
    }
}

/// The path part of a server URL: `https://api.example.com/v1` → `/v1`.
fn server_path(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r.split_once('/').map(|(_, p)| p).unwrap_or("")).unwrap_or(url);
    let path = rest.trim_matches('/');
    if path.is_empty() || path.contains('{') { String::new() } else { format!("/{path}") }
}

struct Operation {
    method: String,
    path: String,
    line: u32,
    tags: Vec<String>,
    summary: Option<String>,
    id: String,
    secured: Vec<String>,
    request: Option<String>,
    response: Option<String>,
}

fn operations(root: &Node) -> Vec<Operation> {
    let base = root.get("basePath").and_then(Node::text).map(|b| b.trim_end_matches('/').to_string()).or_else(|| root.get("servers").and_then(|s| s.list().first().and_then(|first| first.get("url")).and_then(Node::text).map(server_path))).unwrap_or_default();
    let default_security: Vec<String> = root.get("security").map(|s| s.list().iter().flat_map(|n| n.items().iter().map(|(k, _, _)| k.clone())).collect()).unwrap_or_default();
    let mut out = Vec::new();
    for (path, item, line) in root.get("paths").map(Node::items).unwrap_or_default() {
        if !path.starts_with('/') {
            continue;
        }
        for (method, op, _) in item.items().iter().filter(|(m, _, _)| METHODS.contains(&m.as_str())) {
            let secured = match op.get("security") {
                Some(s) => s.list().iter().flat_map(|n| n.items().iter().map(|(k, _, _)| k.clone())).collect(),
                None => default_security.clone(),
            };
            let request = op.get("requestBody").and_then(Node::model).or_else(|| op.get("parameters").and_then(|p| p.list().into_iter().find(|n| n.get("in").and_then(Node::text) == Some("body")).and_then(Node::model)));
            let response = ["200", "201", "default"].iter().find_map(|code| op.at(&["responses", code]).and_then(Node::model));
            out.push(Operation {
                method: method.to_uppercase(),
                path: join(&base, path),
                line: *line,
                tags: op.get("tags").map(|t| t.list().iter().filter_map(|n| n.text().map(String::from)).collect()).unwrap_or_default(),
                summary: op.get("summary").and_then(Node::text).filter(|s| !s.is_empty()).map(|s| s.chars().take(140).collect()),
                id: op.get("operationId").and_then(Node::text).unwrap_or_default().to_string(),
                secured,
                request,
                response,
            });
        }
    }
    out
}

fn fill(e: &mut Endpoint, op: &Operation) {
    e.spec = SpecState::Listed;
    if e.tags.is_empty() {
        e.tags = op.tags.clone();
    }
    e.summary = e.summary.take().or_else(|| op.summary.clone());
    e.request = e.request.take().or_else(|| op.request.clone());
    e.response = e.response.take().or_else(|| op.response.clone());
    if e.auth.is_empty() {
        e.auth = op.secured.clone();
    }
}

pub(crate) fn reconcile(src: &Sources, out: &mut Found) {
    let specs: Vec<(&str, &str)> = src.of(&["json", "yaml", "yml"]).filter(|(rel, text)| !super::is_test(rel) && (text.contains("openapi") || text.contains("swagger")) && text.contains("paths")).collect();
    let had_code = !out.endpoints.is_empty();
    for (rel, text) in specs {
        let root = if ext(rel) == "json" {
            match serde_json::from_str::<serde_json::Value>(text) {
                Ok(v) => from_json(&v, text),
                Err(_) => continue,
            }
        } else {
            parse_yaml(text)
        };
        if root.get("openapi").is_none() && root.get("swagger").is_none() {
            continue;
        }
        let ops = operations(&root);
        if ops.is_empty() {
            continue;
        }
        let keys: Vec<String> = out.endpoints.iter().map(|e| path_key(&e.path)).collect();
        let mut matched: Vec<(usize, usize)> = Vec::new();
        for (o, op) in ops.iter().enumerate() {
            let want = path_key(&op.path);
            let same_method = |i: usize| out.endpoints[i].method == op.method || out.endpoints[i].method == "ANY";
            let exact: Vec<usize> = (0..keys.len()).filter(|i| keys[*i] == want && same_method(*i)).collect();
            let found = if !exact.is_empty() {
                exact
            } else {
                let tail: Vec<usize> = (0..keys.len()).filter(|i| keys[*i].len() > 1 && same_method(*i) && want.ends_with(keys[*i].as_str())).collect();
                if tail.len() == 1 { tail } else { Vec::new() }
            };
            matched.extend(found.into_iter().map(|i| (i, o)));
        }
        if matched.is_empty() && had_code {
            continue;
        }
        out.specs.push(rel.to_string());
        for (i, o) in &matched {
            let op = &ops[*o];
            let e = &mut out.endpoints[*i];
            if path_key(&e.path) != path_key(&op.path) {
                e.path = op.path.clone();
            }
            fill(e, op);
        }
        for (_, op) in ops.iter().enumerate().filter(|(o, _)| !matched.iter().any(|(_, m)| m == o)) {
            let mut e = Endpoint { method: op.method.clone(), path: op.path.clone(), file: rel.to_string(), line: op.line.max(1), handler: op.id.clone(), ..Endpoint::default() };
            fill(&mut e, op);
            e.spec = SpecState::SpecOnly;
            out.endpoints.push(e);
        }
    }
    if !out.specs.is_empty() {
        out.frameworks.insert("OpenAPI");
        // A file that lists a small part of the API is partial on purpose: the rest isn't called missing.
        let listed = out.endpoints.iter().filter(|e| e.spec != SpecState::None).count();
        if listed * 2 >= out.endpoints.len() {
            for e in out.endpoints.iter_mut().filter(|e| e.spec == SpecState::None) {
                e.spec = SpecState::Unlisted;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;
    use super::*;

    const YAML: &str = "openapi: 3.0.3\ninfo:\n  title: Shop\nservers:\n  - url: https://api.example.com/v1\nsecurity:\n  - bearerAuth: []\npaths:\n  /orders:\n    get:\n      tags: [Orders]\n      summary: List orders\n      operationId: listOrders\n      responses:\n        '200':\n          content:\n            application/json:\n              schema:\n                type: array\n                items:\n                  $ref: '#/components/schemas/Order'\n    post:\n      tags:\n        - Orders\n      security: []\n      requestBody:\n        content:\n          application/json:\n            schema:\n              $ref: '#/components/schemas/NewOrder'\n      responses:\n        '201':\n          description: |\n            Created.\n            Really.\n  /orders/{orderId}/refunds:\n    post:\n      tags: [Refunds]\n      operationId: refundOrder\n      responses: {}\n";

    #[test]
    fn reads_the_yaml_an_api_description_uses() {
        let root = parse_yaml(YAML);
        let ops = operations(&root);
        type Row = (String, String, u32, Vec<String>, Option<String>, Option<String>, Vec<String>);
        let rows: Vec<Row> = ops.iter().map(|o| (o.method.clone(), o.path.clone(), o.line, o.tags.clone(), o.request.clone(), o.response.clone(), o.secured.clone())).collect();
        assert_eq!(
            rows,
            vec![
                ("GET".into(), "/v1/orders".into(), 9, vec!["Orders".into()], None, Some("Order".into()), vec!["bearerAuth".into()]),
                ("POST".into(), "/v1/orders".into(), 9, vec!["Orders".into()], Some("NewOrder".into()), None, vec![]),
                ("POST".into(), "/v1/orders/{orderId}/refunds".into(), 36, vec!["Refunds".into()], None, None, vec!["bearerAuth".into()]),
            ]
        );
        assert_eq!(server_path("https://api.example.com"), "");
        assert_eq!(server_path("/api/"), "/api");
    }

    #[test]
    fn the_spec_fills_in_routes_found_in_code_and_lists_the_rest() {
        let found = scan(&[
            ("requirements.txt", "fastapi\n"),
            ("openapi.yaml", YAML),
            ("app/orders/api.py", "from fastapi import APIRouter\nrouter = APIRouter()\n\n@router.get(\"/orders\")\ndef list_orders():\n    ...\n\n@router.post(\"/v1/orders\")\ndef create(body: NewOrderIn):\n    ...\n\n@router.get(\"/internal/metrics\")\ndef metrics():\n    ...\n"),
        ]);
        let mut rows: Vec<String> = found.endpoints.iter().map(|e| format!("{} {} {}:{} {:?} {:?} {:?} [{}]", e.method, e.path, e.file, e.line, e.spec, e.request, e.response, e.tags.join(","))).collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                "GET /internal/metrics app/orders/api.py:12 Unlisted None None []",
                "GET /v1/orders app/orders/api.py:4 Listed None Some(\"Order\") [Orders]",
                "POST /v1/orders app/orders/api.py:8 Listed Some(\"NewOrderIn\") None [Orders]",
                "POST /v1/orders/{orderId}/refunds openapi.yaml:36 SpecOnly None None [Refunds]",
            ]
        );
        assert_eq!(found.specs, vec!["openapi.yaml"]);
        assert_eq!(found.endpoints.iter().find(|e| e.spec == SpecState::SpecOnly).map(|e| (e.handler.clone(), e.auth.clone())), Some(("refundOrder".to_string(), vec!["bearerAuth".to_string()])));
    }

    #[test]
    fn swagger_json_and_specs_of_other_services() {
        let json = r##"{"swagger":"2.0","basePath":"/api","paths":{"/pets":{"get":{"tags":["pets"],"responses":{"200":{"schema":{"$ref":"#/definitions/Pet"}}}}}}}"##;
        let only = scan(&[("docs/swagger.json", json)]);
        assert_eq!(only.endpoints.iter().map(|e| (e.method.as_str(), e.path.as_str(), e.response.as_deref(), e.spec)).collect::<Vec<_>>(), vec![("GET", "/api/pets", Some("Pet"), SpecState::SpecOnly)]);
        let other = scan(&[("requirements.txt", "fastapi\n"), ("docs/swagger.json", json), ("main.py", "from fastapi import FastAPI\napp = FastAPI()\n\n@app.get(\"/health\")\ndef health():\n    ...\n")]);
        assert_eq!(other.endpoints.iter().map(|e| (e.path.as_str(), e.spec)).collect::<Vec<_>>(), vec![("/health", SpecState::None)], "a file that matches nothing in the code describes something else");
        assert!(other.specs.is_empty());
    }
}
