//! Small readers for source text: quoted strings, keyword arguments and calls that span lines.

/// The text from `open` (an opening bracket) to its matching close, quotes respected; to the end when it never closes.
pub fn balanced(text: &str, open: usize) -> &str {
    let bytes = text.as_bytes();
    let (o, c) = match bytes.get(open) {
        Some(b'(') => (b'(', b')'),
        Some(b'[') => (b'[', b']'),
        Some(b'{') => (b'{', b'}'),
        _ => return "",
    };
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' || b == b'`' {
            quote = Some(b);
        } else if b == o {
            depth += 1;
        } else if b == c {
            depth -= 1;
            if depth == 0 {
                return &text[open + 1..i];
            }
        }
        i += 1;
    }
    &text[open + 1..]
}

/// The quoted strings in `s`, in order.
pub fn strings(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = s.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if c == '"' || c == '\'' || c == '`' {
            let mut v = String::new();
            let mut escaped = false;
            for (_, d) in chars.by_ref() {
                if escaped {
                    v.push(d);
                    escaped = false;
                } else if d == '\\' {
                    escaped = true;
                } else if d == c {
                    break;
                } else {
                    v.push(d);
                }
            }
            out.push(v);
        }
    }
    out
}

/// Splits arguments on top-level commas.
pub fn args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut cur = String::new();
    let mut prev = ' ';
    for c in s.chars() {
        if let Some(q) = quote {
            cur.push(c);
            if c == q && prev != '\\' {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' | '`' => {
                    quote = Some(c);
                    cur.push(c);
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    cur.push(c);
                }
                ')' | ']' | '}' => {
                    depth -= 1;
                    cur.push(c);
                }
                ',' if depth == 0 => {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
                _ => cur.push(c),
            }
        }
        prev = c;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// A `key=value` (Python) or `key: value` argument's raw value.
pub fn kwarg(parts: &[String], key: &str) -> Option<String> {
    parts.iter().find_map(|p| {
        let rest = p.strip_prefix(key)?.trim_start();
        let rest = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':'))?;
        (!rest.starts_with('=')).then(|| rest.trim().to_string())
    })
}

/// A literal as written, without its quotes.
pub fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && (t.starts_with('"') && t.ends_with('"') || t.starts_with('\'') && t.ends_with('\'') || t.starts_with('`') && t.ends_with('`')) { t[1..t.len() - 1].to_string() } else { t.to_string() }
}

/// The 1-based line `at` (a byte offset) falls on.
pub fn line_of(text: &str, at: usize) -> u32 {
    text.as_bytes()[..at.min(text.len())].iter().filter(|b| **b == b'\n').count() as u32 + 1
}

pub fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// An identifier at the start of `s`.
pub fn ident(s: &str) -> &str {
    let end = s.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(s.len());
    &s[..end]
}

/// `snake_case` of a class name.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Every place `needle` starts in `text`.
pub fn find_all<'a>(text: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(needle).map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_calls_and_arguments() {
        let src = "router.get(\"/a\", response_model=list[Order], summary='Read (all)')\nnext";
        let open = src.find('(').expect("open");
        let inner = balanced(src, open);
        assert_eq!(inner, "\"/a\", response_model=list[Order], summary='Read (all)'");
        let parts = args(inner);
        assert_eq!(parts.len(), 3);
        assert_eq!(kwarg(&parts, "response_model").as_deref(), Some("list[Order]"));
        assert_eq!(unquote(&kwarg(&parts, "summary").expect("summary")), "Read (all)");
        assert_eq!(strings("x('a', \"b\\\"c\")"), vec!["a", "b\"c"]);
        assert_eq!(snake("OrderLine"), "order_line");
        assert_eq!(line_of("a\nb\nc", 3), 2);
    }
}
