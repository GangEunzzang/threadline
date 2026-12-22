//! Enough YAML for OpenAPI files: block maps and lists, plain and quoted scalars, and `[a, b]` / `{}` on one line.

use serde_json::{Map, Value};

struct Line<'a> {
    indent: usize,
    text: &'a str,
}

fn lines(src: &str) -> Vec<Line<'_>> {
    src.lines()
        .filter_map(|l| {
            let t = l.trim_end();
            let body = t.trim_start();
            if body.is_empty() || body.starts_with('#') || body == "---" {
                return None;
            }
            Some(Line { indent: t.len() - body.len(), text: strip_comment(body) })
        })
        .collect()
}

fn strip_comment(s: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    for (i, c) in s.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' && prev.is_whitespace() => return s[..i].trim_end(),
            None => {}
        }
        prev = c;
    }
    s
}

fn scalar(s: &str) -> Value {
    let t = s.trim();
    if t.is_empty() || t == "~" || t == "null" {
        return Value::Null;
    }
    if (t.starts_with('"') && t.ends_with('"') || t.starts_with('\'') && t.ends_with('\'')) && t.len() >= 2 {
        return Value::String(t[1..t.len() - 1].to_string());
    }
    if t.starts_with('[') && t.ends_with(']') {
        return Value::Array(super::text::args(&t[1..t.len() - 1]).iter().map(|x| scalar(x)).collect());
    }
    if t == "{}" {
        return Value::Object(Map::new());
    }
    if t == "true" || t == "false" {
        return Value::Bool(t == "true");
    }
    if let Ok(n) = t.parse::<i64>() {
        return Value::from(n);
    }
    Value::String(t.to_string())
}

/// `key: value` split on the first `: ` (or a trailing `:`) outside quotes.
fn key_value(s: &str) -> Option<(String, &str)> {
    let mut quote: Option<char> = None;
    for (i, c) in s.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == ':' && (i + 1 == s.len() || s[i + 1..].starts_with(' ')) => {
                let k = s[..i].trim().trim_matches(['"', '\'']).to_string();
                return Some((k, s[i + 1..].trim()));
            }
            None => {}
        }
    }
    None
}

fn block(ls: &[Line], at: &mut usize, indent: usize) -> Value {
    if *at >= ls.len() {
        return Value::Null;
    }
    if ls[*at].text.starts_with("- ") || ls[*at].text == "-" {
        let mut list = Vec::new();
        while *at < ls.len() && ls[*at].indent == indent && (ls[*at].text.starts_with("- ") || ls[*at].text == "-") {
            let rest = ls[*at].text[1..].trim_start();
            let inner = indent + 2;
            if rest.is_empty() {
                *at += 1;
                list.push(if *at < ls.len() && ls[*at].indent > indent { block(ls, at, ls[*at].indent) } else { Value::Null });
            } else if key_value(rest).is_some() && !rest.starts_with(['"', '\'']) {
                let mut map = Map::new();
                let (k, v) = key_value(rest).unwrap_or_default();
                *at += 1;
                map.insert(k, value_after(ls, at, inner, v));
                while *at < ls.len() && ls[*at].indent == inner && !ls[*at].text.starts_with("- ") {
                    let Some((k, v)) = key_value(ls[*at].text) else { break };
                    *at += 1;
                    map.insert(k, value_after(ls, at, inner, v));
                }
                list.push(Value::Object(map));
            } else {
                *at += 1;
                list.push(scalar(rest));
            }
        }
        return Value::Array(list);
    }
    let mut map = Map::new();
    while *at < ls.len() && ls[*at].indent == indent {
        let Some((k, v)) = key_value(ls[*at].text) else {
            *at += 1;
            continue;
        };
        *at += 1;
        map.insert(k, value_after(ls, at, indent, v));
    }
    Value::Object(map)
}

fn value_after(ls: &[Line], at: &mut usize, indent: usize, v: &str) -> Value {
    if v.is_empty() {
        if *at < ls.len() && (ls[*at].indent > indent || ls[*at].indent == indent && ls[*at].text.starts_with("- ")) {
            let next = ls[*at].indent;
            return block(ls, at, next);
        }
        return Value::Null;
    }
    if v == "|" || v == ">" || v.starts_with("|-") || v.starts_with(">-") {
        let mut text = Vec::new();
        while *at < ls.len() && ls[*at].indent > indent {
            text.push(ls[*at].text);
            *at += 1;
        }
        return Value::String(text.join(if v.starts_with('>') { " " } else { "\n" }));
    }
    scalar(v)
}

pub fn parse(src: &str) -> Value {
    let ls = lines(src);
    let mut at = 0;
    let indent = ls.first().map(|l| l.indent).unwrap_or(0);
    block(&ls, &mut at, indent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_openapi_shape() {
        let v = parse("openapi: 3.0.0\npaths:\n  /orders/{id}:\n    get:\n      summary: Read one  # comment\n      tags: [orders]\n      parameters:\n        - name: id\n          in: path\n          required: true\n          schema:\n            type: integer\n      responses:\n        '200':\n          description: |\n            An order\n            with lines\n");
        assert_eq!(v["paths"]["/orders/{id}"]["get"]["summary"], "Read one");
        assert_eq!(v["paths"]["/orders/{id}"]["get"]["tags"][0], "orders");
        assert_eq!(v["paths"]["/orders/{id}"]["get"]["parameters"][0]["in"], "path");
        assert_eq!(v["paths"]["/orders/{id}"]["get"]["parameters"][0]["schema"]["type"], "integer");
        assert_eq!(v["paths"]["/orders/{id}"]["get"]["responses"]["200"]["description"], "An order\nwith lines");
    }
}
