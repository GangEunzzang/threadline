//! Small lexical helpers the drafters share. None of them parse a language; they find calls, arguments and string
//! literals well enough to read routing code.

/// Byte offsets where each line starts.
pub(crate) fn line_starts(text: &str) -> Vec<usize> {
    let mut out = vec![0];
    out.extend(text.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1));
    out
}

pub(crate) fn line_at(starts: &[usize], offset: usize) -> u32 {
    starts.partition_point(|s| *s <= offset) as u32
}

/// At most `max` bytes from the start, cut where a character ends.
pub(crate) fn clip(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

pub(crate) fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The end of the string literal that opens at `at`, past its closing quote. Handles Python's triple quotes.
pub(crate) fn string_end(text: &str, at: usize) -> usize {
    let bytes = text.as_bytes();
    let q = bytes[at];
    let triple = q != b'`' && bytes.get(at + 1) == Some(&q) && bytes.get(at + 2) == Some(&q);
    let mut i = at + if triple { 3 } else { 1 };
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b if b == q => {
                if !triple {
                    return i + 1;
                }
                if bytes.get(i + 1) == Some(&q) && bytes.get(i + 2) == Some(&q) {
                    return i + 3;
                }
            }
            b'\n' if !triple && q != b'`' => return i,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

/// The text between the bracket at `open` and its match, and the offset just past the match.
pub(crate) fn balanced(text: &str, open: usize) -> Option<(&str, usize)> {
    let bytes = text.as_bytes();
    let (o, c) = match bytes.get(open)? {
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        b'{' => (b'{', b'}'),
        _ => return None,
    };
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' || b == b'`' {
            i = string_end(text, i);
            continue;
        }
        if b == o {
            depth += 1;
        } else if b == c {
            depth -= 1;
            if depth == 0 {
                return Some((&text[open + 1..i], i + 1));
            }
        }
        i += 1;
        if i - open > 20_000 {
            return None;
        }
    }
    None
}

/// Splits at commas that sit outside every bracket and string.
pub(crate) fn split_top(s: &str, sep: u8) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let (mut depth, mut start, mut i) = (0i32, 0usize, 0usize);
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' || b == b'`' {
            i = string_end(s, i);
            continue;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ if b == sep && depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    let last = s[s.floor_char_boundary(start)..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// The value of `name=value` (Python) among call arguments.
pub(crate) fn kwarg<'a>(args: &[&'a str], name: &str) -> Option<&'a str> {
    args.iter().find_map(|a| {
        let rest = a.strip_prefix(name)?.trim_start();
        let rest = rest.strip_prefix('=')?;
        (!rest.starts_with('=')).then(|| rest.trim())
    })
}

/// The value of `name: value` in a JavaScript object's text.
pub(crate) fn prop<'a>(object: &'a str, name: &str) -> Option<&'a str> {
    split_top(object, b',').into_iter().find_map(|p| {
        let p = p.trim();
        let rest = p.strip_prefix(name).or_else(|| p.strip_prefix(&format!("'{name}'"))).or_else(|| p.strip_prefix(&format!("\"{name}\"")))?;
        rest.trim_start().strip_prefix(':').map(str::trim)
    })
}

/// The content of the string literal `s` starts with, prefixes like `r`, `f` or `b` allowed.
pub(crate) fn str_lit(s: &str) -> Option<String> {
    let s = s.trim();
    let body = s.trim_start_matches(|c: char| "rRbBfFuU".contains(c));
    if s.len() - body.len() > 2 {
        return None;
    }
    let q = body.chars().next().filter(|c| "\"'`".contains(*c))?;
    let triple: String = std::iter::repeat_n(q, 3).collect();
    if let Some(rest) = body.strip_prefix(&triple) {
        return rest.find(&triple).map(|end| rest[..end].to_string());
    }
    let rest = &body[1..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            c if c == q => return Some(out),
            c => out.push(c),
        }
    }
    None
}

/// Every string literal in `s`, in order.
pub(crate) fn strings(s: &str) -> Vec<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' || bytes[i] == b'`' {
            let end = string_end(s, i);
            if let Some(lit) = str_lit(&s[i..end]) {
                out.push(lit);
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// The dotted name that ends right before `at`: `self.app` in `self.app.get(`.
pub(crate) fn name_before(text: &str, at: usize) -> &str {
    let head = &text[..at];
    let start = head.char_indices().rev().take_while(|(_, c)| is_ident(*c) || *c == '.').last().map(|(i, _)| i).unwrap_or(at);
    head[start..].trim_matches('.')
}

/// The identifier `s` starts with.
pub(crate) fn ident(s: &str) -> &str {
    let end = s.char_indices().find(|(_, c)| !is_ident(*c)).map(|(i, _)| i).unwrap_or(s.len());
    &s[..end]
}

/// The last identifier of a dotted name or generic: `settings.API_V1` → `API_V1`, `List[UserOut]` → `UserOut`.
pub(crate) fn last_ident(s: &str) -> &str {
    let s = s.trim().trim_end_matches([']', ')', '>', '?', ' ', '"', '\'']);
    let start = s.char_indices().rev().take_while(|(_, c)| is_ident(*c)).last().map(|(i, _)| i).unwrap_or(s.len());
    &s[start..]
}

/// Every place `needle` starts as a whole word.
pub(crate) fn words<'a>(text: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(needle).map(|(i, _)| i).filter(move |i| {
        let before = text[..*i].chars().next_back();
        let after = text[*i + needle.len()..].chars().next();
        let first = needle.chars().next().is_some_and(is_ident);
        let last = needle.chars().next_back().is_some_and(is_ident);
        !(first && before.is_some_and(is_ident)) && !(last && after.is_some_and(is_ident))
    })
}

/// `//` and `/* */` comments blanked out, keeping every offset and line where it was.
pub(crate) fn without_comments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' | b'`' => i = string_end(text, i).max(i + 1),
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    out[i] = b' ';
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let end = text[i + 2..].find("*/").map(|e| i + 2 + e + 2).unwrap_or(bytes.len());
                for b in out.iter_mut().take(end).skip(i) {
                    if *b != b'\n' {
                        *b = b' ';
                    }
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// Python with its comments and docstrings blanked out, keeping every offset and line where it was. A string that is a
/// value stays; one that stands alone as a statement is documentation, whatever code it quotes.
pub(crate) fn python_code(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    let (mut line_start, mut depth) = (true, 0i32);
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                line_start = depth <= 0;
                i += 1;
            }
            b' ' | b'\t' | b'\r' => i += 1,
            b'#' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    out[i] = b' ';
                    i += 1;
                }
            }
            b'"' | b'\'' => {
                let end = string_end(text, i).max(i + 1);
                if line_start && ["\"\"\"", "\'\'\'"].iter().any(|q| text[i..].starts_with(q)) {
                    out[i..end].iter_mut().filter(|b| **b != b'\n').for_each(|b| *b = b' ');
                }
                line_start = false;
                i = end;
            }
            b => {
                depth += i32::from(matches!(b, b'(' | b'[' | b'{')) - i32::from(matches!(b, b')' | b']' | b'}'));
                // `r"""…"""` is a docstring too.
                line_start = line_start && matches!(b, b'r' | b'R' | b'u' | b'U') && bytes.get(i + 1).is_some_and(|n| matches!(n, b'"' | b'\''));
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// Where quoted strings sit, so a pattern found inside one isn't read as code. Template literals hold code and are left out.
pub(crate) struct Quoted(Vec<(usize, usize)>);

impl Quoted {
    pub(crate) fn of(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            // An apostrophe inside a word is text between tags: `Don't`.
            let word = bytes[i] == b'\'' && i > 0 && bytes[i - 1].is_ascii_alphanumeric();
            if word || !matches!(bytes[i], b'"' | b'\'' | b'`') {
                i += 1;
                continue;
            }
            let end = string_end(text, i).max(i + 1);
            if bytes[i] != b'`' {
                out.push((i, end));
            }
            i = end;
        }
        Self(out)
    }

    pub(crate) fn holds(&self, at: usize) -> bool {
        let i = self.0.partition_point(|(start, _)| *start < at);
        i > 0 && at < self.0[i - 1].1
    }
}

/// `{id:[0-9]{4}}`, `{sku: [A-Z]+}` and `{path:path}` without what limits the parameter, which no caller writes.
pub(crate) fn plain_params(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(open) = rest.find('{') {
        let Some((inner, end)) = balanced(rest, open) else { break };
        let name = inner.split(':').next().unwrap_or(inner).trim();
        out.push_str(&rest[..open]);
        out.push_str(&format!("{{{name}}}"));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Where the decorators or annotations stacked above the line of `at` begin.
pub(crate) fn stack_start(text: &str, at: usize) -> usize {
    let mut start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    while start > 0 {
        let prev = text[..start - 1].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line = text[prev..start - 1].trim();
        if !(line.starts_with('@') || line.starts_with(')') || line.starts_with("})") || line.ends_with(',') || line.ends_with('(') || line.ends_with("({")) {
            break;
        }
        start = prev;
    }
    start
}

/// Joins a prefix and a path with one slash between them.
pub(crate) fn join(prefix: &str, path: &str) -> String {
    let a = prefix.trim_end_matches('/');
    let joined = if path.is_empty() { a.to_string() } else { format!("{a}/{}", path.trim_start_matches('/')) };
    if joined.starts_with('/') { joined } else { format!("/{joined}") }
}

pub(crate) fn camel(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_uppercase()) && s.chars().any(|c| c.is_lowercase()) && s.chars().all(is_ident)
}

pub(crate) fn snake(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_uppercase() && prev_lower {
            out.push('_');
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        out.extend(c.to_lowercase());
    }
    out
}

pub(crate) fn plural(s: &str) -> String {
    if s.ends_with('y') && !s.ends_with("ay") && !s.ends_with("ey") && !s.ends_with("oy") {
        format!("{}ies", &s[..s.len() - 1])
    } else if s.ends_with('s') || s.ends_with('x') || s.ends_with("ch") || s.ends_with("sh") {
        format!("{s}es")
    } else {
        format!("{s}s")
    }
}

/// A host from a URL literal on the line, such as `api.stripe.com`.
pub(crate) fn host_in(line: &str) -> Option<String> {
    let at = line.find("https://").map(|i| i + 8).or_else(|| line.find("http://").map(|i| i + 7))?;
    let host: String = line[at..].chars().take_while(|c| c.is_alphanumeric() || ".-".contains(*c)).collect();
    (host.contains('.') && !host.starts_with("localhost") && !host.starts_with("127.")).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_calls_arguments_and_literals() {
        let text = "router = APIRouter(prefix=\"/a(b)\", tags=[\"x\", 'y'],\n  dependencies=[Depends(f)])\nnext()";
        let open = text.find('(').expect("paren");
        let (inner, end) = balanced(text, open).expect("balanced");
        assert!(text[end..].starts_with("\nnext"));
        let args = split_top(inner, b',');
        assert_eq!(args.len(), 3);
        assert_eq!(kwarg(&args, "prefix").and_then(str_lit).as_deref(), Some("/a(b)"));
        assert_eq!(strings(kwarg(&args, "tags").expect("tags")), vec!["x", "y"]);
        assert_eq!(kwarg(&args, "pre"), None);
        assert_eq!(str_lit("f\"/v1/{x}\""), Some("/v1/{x}".into()));
        assert_eq!(str_lit("\"\"\"doc\nmore\"\"\""), Some("doc\nmore".into()));
        assert_eq!(str_lit("name"), None);
        assert_eq!(name_before("  self.app.get(", 14), "self.app.get");
        assert_eq!(last_ident("List[UserOut]"), "UserOut");
        assert_eq!(prop("method: 'GET', url: '/x'", "url").and_then(str_lit).as_deref(), Some("/x"));
        assert_eq!(line_at(&line_starts("a\nb\nc"), 2), 2);
        assert_eq!(without_comments("a(); // b('x')\n/* c\n d */ e(\"// kept\");"), "a();          \n    \n      e(\"// kept\");");
        let stacked = "x();\n\n@A({ a: 1 })\n@B(\n  'p',\n)\n@C()\nfoo() {}";
        assert_eq!(&stacked[stack_start(stacked, stacked.find("@C").expect("C"))..], "@A({ a: 1 })\n@B(\n  'p',\n)\n@C()\nfoo() {}");
        assert_eq!(clip("가나다", 4), "가");
    }

    #[test]
    fn joins_paths_and_names() {
        assert_eq!(join("/api/", "/users"), "/api/users");
        assert_eq!(join("", "users/"), "/users/");
        assert_eq!(join("/api", ""), "/api");
        assert_eq!(join("", ""), "/");
        assert_eq!(snake("OrderItem"), "order_item");
        assert_eq!(plural("category"), "categories");
        assert_eq!(plural("box"), "boxes");
        assert_eq!(host_in("requests.get(\"https://api.stripe.com/v1/charges\")").as_deref(), Some("api.stripe.com"));
        assert_eq!(host_in("http://localhost:8000"), None);
        assert_eq!(words("router.get(x); subrouter.get(y)", "router.get").collect::<Vec<_>>(), vec![0]);
    }
}
