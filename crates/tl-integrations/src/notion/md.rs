//! Notion blocks as Markdown and Markdown as Notion blocks. A block's children sit under its type, the way Notion takes them when creating.

use serde_json::{json, Map, Value};

/// Notion's limits for one request.
pub const MAX_TEXT: usize = 2000;
pub const MAX_RICH: usize = 100;
pub const MAX_CHILDREN: usize = 100;
pub const MAX_BLOCKS: usize = 1000;
pub const MAX_BYTES: usize = 400 * 1024;
/// Levels of children one request may carry below a block.
pub const MAX_NEST: u32 = 2;

const LANGS: &[&str] = &[
    "abap", "agda", "arduino", "ascii art", "assembly", "bash", "basic", "bnf", "c", "c#", "c++", "clojure", "coffeescript", "coq", "css", "dart", "dhall", "diff", "docker", "ebnf", "elixir", "elm", "erlang", "f#", "flow", "fortran", "gherkin", "glsl", "go", "graphql", "groovy",
    "haskell", "hcl", "html", "idris", "java", "javascript", "json", "julia", "kotlin", "latex", "less", "lisp", "livescript", "llvm ir", "lua", "makefile", "markdown", "markup", "matlab", "mathematica", "mermaid", "nix", "notion formula", "objective-c", "ocaml", "pascal", "perl",
    "php", "plain text", "powershell", "prolog", "protobuf", "purescript", "python", "r", "racket", "reason", "ruby", "rust", "sass", "scala", "scheme", "scss", "shell", "smalltalk", "solidity", "sql", "swift", "toml", "typescript", "vb.net", "verilog", "vhdl", "visual basic",
    "webassembly", "xml", "yaml",
];
const ALIASES: &[(&str, &str)] = &[
    ("", "plain text"), ("text", "plain text"), ("txt", "plain text"), ("plaintext", "plain text"), ("js", "javascript"), ("jsx", "javascript"), ("mjs", "javascript"), ("ts", "typescript"), ("tsx", "typescript"), ("py", "python"), ("rb", "ruby"), ("rs", "rust"),
    ("sh", "shell"), ("zsh", "shell"), ("console", "shell"), ("yml", "yaml"), ("cpp", "c++"), ("csharp", "c#"), ("cs", "c#"), ("fsharp", "f#"), ("md", "markdown"), ("dockerfile", "docker"), ("golang", "go"), ("kt", "kotlin"), ("objc", "objective-c"), ("proto", "protobuf"),
    ("tf", "hcl"), ("make", "makefile"), ("ps1", "powershell"), ("tex", "latex"), ("jsonc", "json"), ("json5", "json"),
];
const ALERTS: &[(&str, &str)] = &[("NOTE", "ℹ️"), ("TIP", "💡"), ("IMPORTANT", "❗"), ("WARNING", "⚠️"), ("CAUTION", "🚨")];

fn is_emoji(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 8 && s.chars().all(|c| matches!(c as u32, 0x200D | 0x20E3 | 0xFE0F | 0x2100..=0x2BFF | 0x3030 | 0x303D | 0x1F000..=0x1FAFF)) && s.chars().any(|c| !matches!(c as u32, 0x200D | 0xFE0F))
}

fn notion_lang(md: &str) -> &'static str {
    let l = md.trim().to_ascii_lowercase();
    if let Some((_, to)) = ALIASES.iter().find(|(from, _)| *from == l) {
        return to;
    }
    LANGS.iter().find(|n| **n == l).copied().unwrap_or("plain text")
}

fn md_lang(notion: &str) -> &str {
    match notion {
        "plain text" => "",
        "c++" => "cpp",
        "c#" => "csharp",
        "f#" => "fsharp",
        other if other.contains(' ') => "",
        other => other,
    }
}

// ───────────────────────── blocks → Markdown ─────────────────────────

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '`' | '[') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Rich text as inline Markdown.
pub fn rich_md(rich: &Value) -> String {
    let mut out = String::new();
    for r in rich.as_array().into_iter().flatten() {
        if r["type"] == "equation" {
            out.push_str(&format!("${}$", r["equation"]["expression"].as_str().unwrap_or_default()));
            continue;
        }
        let text = r["plain_text"].as_str().or_else(|| r["text"]["content"].as_str()).unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        let a = &r["annotations"];
        let on = |k: &str| a[k].as_bool().unwrap_or(false);
        let lead: String = text.chars().take_while(|c| c.is_whitespace()).collect();
        let core = text.trim();
        if core.is_empty() {
            out.push_str(text);
            continue;
        }
        let trail = &text[lead.len() + core.len()..];
        let mut s = if on("code") { format!("`{core}`") } else { escape(core) };
        if on("bold") {
            s = format!("**{s}**");
        }
        if on("italic") {
            s = format!("*{s}*");
        }
        if on("strikethrough") {
            s = format!("~~{s}~~");
        }
        let href = r["href"].as_str().or_else(|| r["text"]["link"]["url"].as_str());
        if let Some(url) = href.filter(|u| !u.is_empty()) {
            s = format!("[{s}]({url})");
        }
        out.push_str(&lead);
        out.push_str(&s);
        out.push_str(trail);
    }
    out
}

fn kids(block: &Value) -> &[Value] {
    let kind = block["type"].as_str().unwrap_or_default();
    block[kind]["children"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn is_list(kind: &str) -> bool {
    matches!(kind, "bulleted_list_item" | "numbered_list_item" | "to_do")
}

fn indent(lines: Vec<String>, by: usize) -> Vec<String> {
    let pad = " ".repeat(by);
    lines.into_iter().map(|l| if l.is_empty() { l } else { format!("{pad}{l}") }).collect()
}

fn file_url(v: &Value) -> String {
    v["external"]["url"].as_str().or_else(|| v["file"]["url"].as_str()).or_else(|| v["url"].as_str()).unwrap_or_default().to_string()
}

fn cell(rich: &Value) -> String {
    rich_md(rich).replace('|', "\\|").replace('\n', "<br>")
}

fn lines_of(blocks: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut number = 0;
    let mut prev = "";
    for b in blocks {
        let kind = b["type"].as_str().unwrap_or_default();
        let v = &b[kind];
        number = if kind == "numbered_list_item" { number + 1 } else { 0 };
        let text = || rich_md(&v["rich_text"]);
        let nested = || lines_of(kids(b));
        let item = |marker: String| {
            let mut l: Vec<String> = text().split('\n').enumerate().map(|(i, t)| if i == 0 { format!("{marker}{t}") } else { format!("{}{t}", " ".repeat(marker.chars().count())) }).collect();
            let inner = nested();
            if !inner.is_empty() {
                if !kids(b).first().is_some_and(|k| is_list(k["type"].as_str().unwrap_or_default())) {
                    l.push(String::new());
                }
                l.extend(indent(inner, marker.chars().count()));
            }
            l
        };
        let lines: Vec<String> = match kind {
            "paragraph" => {
                let mut l: Vec<String> = text().split('\n').map(String::from).collect();
                let inner = nested();
                if !inner.is_empty() {
                    l.push(String::new());
                    l.extend(inner);
                }
                if l.len() == 1 && l[0].trim().is_empty() { Vec::new() } else { l }
            }
            "heading_1" | "heading_2" | "heading_3" | "heading_4" => {
                let level = kind.rsplit('_').next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(1);
                let mut l = vec![format!("{} {}", "#".repeat(level), text().replace('\n', " "))];
                let inner = nested();
                if !inner.is_empty() {
                    l.push(String::new());
                    l.extend(inner);
                }
                l
            }
            "bulleted_list_item" => item("- ".into()),
            "numbered_list_item" => item(format!("{number}. ")),
            "to_do" => item(if v["checked"].as_bool().unwrap_or(false) { "- [x] ".into() } else { "- [ ] ".into() }),
            "code" => {
                let body = super::plain(&v["rich_text"]);
                let fence = if body.contains("```") { "````" } else { "```" };
                let mut l = vec![format!("{fence}{}", md_lang(v["language"].as_str().unwrap_or("plain text")))];
                l.extend(body.split('\n').map(String::from));
                l.push(fence.to_string());
                l
            }
            "quote" | "callout" => {
                let mut inner: Vec<String> = Vec::new();
                let t = match kind {
                    "callout" => format!("{} {}", v["icon"]["emoji"].as_str().filter(|e| is_emoji(e)).unwrap_or("💡"), text()),
                    _ => text(),
                };
                if !t.is_empty() {
                    inner.extend(t.split('\n').map(String::from));
                }
                let more = nested();
                if !more.is_empty() {
                    if !t.is_empty() {
                        inner.push(String::new());
                    }
                    inner.extend(more);
                }
                inner.into_iter().map(|l| if l.is_empty() { ">".to_string() } else { format!("> {l}") }).collect()
            }
            "toggle" => {
                let mut l = vec!["<details>".to_string(), format!("<summary>{}</summary>", text().replace('\n', " ")), String::new()];
                l.extend(nested());
                l.push(String::new());
                l.push("</details>".into());
                l
            }
            "divider" => vec!["---".into()],
            "image" => vec![format!("![{}]({})", rich_md(&v["caption"]).replace('\n', " "), file_url(v))],
            "bookmark" | "embed" | "link_preview" | "video" | "file" | "pdf" | "audio" => {
                let url = file_url(v);
                let label = rich_md(&v["caption"]);
                let label = if label.trim().is_empty() { v["name"].as_str().map(String::from).unwrap_or_else(|| url.clone()) } else { label };
                if url.is_empty() { Vec::new() } else { vec![format!("[{}]({url})", label.replace('\n', " "))] }
            }
            "equation" => vec![format!("$${}$$", v["expression"].as_str().unwrap_or_default())],
            "child_page" | "child_database" => {
                let id: String = b["id"].as_str().unwrap_or_default().chars().filter(|c| *c != '-').collect();
                vec![format!("[{}](https://www.notion.so/{id})", escape(v["title"].as_str().unwrap_or_default()))]
            }
            "table" => {
                let rows = kids(b);
                let width = v["table_width"].as_u64().unwrap_or(0).max(rows.iter().map(|r| r["table_row"]["cells"].as_array().map(Vec::len).unwrap_or(0) as u64).max().unwrap_or(0)) as usize;
                let mut l = Vec::new();
                for (i, r) in rows.iter().enumerate() {
                    let cells: Vec<String> = (0..width).map(|c| cell(&r["table_row"]["cells"][c])).collect();
                    l.push(format!("| {} |", cells.join(" | ")));
                    if i == 0 {
                        l.push(format!("| {} |", vec!["---"; width].join(" | ")));
                    }
                }
                l
            }
            "column_list" | "column" | "synced_block" => nested(),
            _ => Vec::new(),
        };
        if lines.is_empty() {
            continue;
        }
        if !out.is_empty() && !(is_list(prev) && is_list(kind) && (prev == "numbered_list_item") == (kind == "numbered_list_item")) {
            out.push(String::new());
        }
        out.extend(lines);
        prev = kind;
    }
    out
}

pub fn to_markdown(blocks: &[Value]) -> String {
    let mut text = lines_of(blocks).join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

// ───────────────────────── Markdown → blocks ─────────────────────────

fn text_item(content: &str, marks: &Marks) -> Value {
    let mut text = json!({ "content": content });
    if let Some(url) = &marks.link {
        text["link"] = json!({ "url": url });
    }
    let mut item = json!({ "type": "text", "text": text });
    if marks.bold || marks.italic || marks.strike || marks.code {
        let mut a = Map::new();
        for (k, on) in [("bold", marks.bold), ("italic", marks.italic), ("strikethrough", marks.strike), ("code", marks.code)] {
            if on {
                a.insert(k.into(), true.into());
            }
        }
        item["annotations"] = Value::Object(a);
    }
    item
}

#[derive(Clone, Default, PartialEq)]
struct Marks {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

fn push_text(out: &mut Vec<(String, Marks)>, text: &str, marks: &Marks) {
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some((t, m)) if m == marks => t.push_str(text),
        _ => out.push((text.to_string(), marks.clone())),
    }
}

fn linkable(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")) && url.chars().count() <= MAX_TEXT
}

fn spans(text: &str, marks: &Marks, out: &mut Vec<(String, Marks)>) {
    let chars: Vec<char> = text.chars().collect();
    let has = |from: usize, pat: &str| {
        let p: Vec<char> = pat.chars().collect();
        (from..chars.len().saturating_sub(p.len() - 1)).find(|&i| chars[i..i + p.len()] == p[..])
    };
    let at = |i: usize, pat: &str| {
        let p: Vec<char> = pat.chars().collect();
        i + p.len() <= chars.len() && chars[i..i + p.len()] == p[..]
    };
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() && chars[i + 1].is_ascii_punctuation() {
            buf.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if at(i, "<br>") || at(i, "<br/>") || at(i, "<br />") {
            buf.push('\n');
            i += chars[i..].iter().position(|c| *c == '>').unwrap_or(0) + 1;
            continue;
        }
        if c == '`'
            && let Some(end) = has(i + 1, "`")
            && end > i + 1
        {
            push_text(out, &buf, marks);
            buf.clear();
            push_text(out, &chars[i + 1..end].iter().collect::<String>(), &Marks { code: true, ..marks.clone() });
            i = end + 1;
            continue;
        }
        let mut wrapped = false;
        for (pat, kind) in [("***", 3), ("**", 0), ("__", 0), ("~~", 2), ("*", 1)] {
            let n = pat.chars().count();
            if at(i, pat)
                && i + n < chars.len()
                && !chars[i + n].is_whitespace()
                && let Some(end) = has(i + n, pat)
                && end > i + n
                && !chars[end - 1].is_whitespace()
            {
                push_text(out, &buf, marks);
                buf.clear();
                let inner: String = chars[i + n..end].iter().collect();
                let mut m = marks.clone();
                match kind {
                    0 => m.bold = true,
                    1 => m.italic = true,
                    2 => m.strike = true,
                    _ => {
                        m.bold = true;
                        m.italic = true;
                    }
                }
                spans(&inner, &m, out);
                i = end + n;
                wrapped = true;
                break;
            }
        }
        if wrapped {
            continue;
        }
        let image = c == '!' && at(i + 1, "[");
        if (c == '[' || image)
            && let Some(close) = bracket_end(&chars, if image { i + 1 } else { i })
            && chars.get(close + 1) == Some(&'(')
            && let Some(paren) = has(close + 2, ")")
        {
            let label: String = chars[(if image { i + 2 } else { i + 1 })..close].iter().collect();
            let url: String = chars[close + 2..paren].iter().collect::<String>().split_whitespace().next().unwrap_or_default().to_string();
            push_text(out, &buf, marks);
            buf.clear();
            let label = if label.trim().is_empty() { url.clone() } else { label };
            let m = if linkable(&url) { Marks { link: Some(url), ..marks.clone() } } else { marks.clone() };
            spans(&label, &m, out);
            i = paren + 1;
            continue;
        }
        buf.push(c);
        i += 1;
    }
    push_text(out, &buf, marks);
}

fn bracket_end(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in chars.iter().enumerate().skip(open) {
        match c {
            '\\' => continue,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Inline Markdown as rich text, cut to Notion's limits.
pub fn rich(text: &str) -> Value {
    let mut parts = Vec::new();
    spans(text, &Marks::default(), &mut parts);
    let mut out = Vec::new();
    for (t, m) in parts {
        let chars: Vec<char> = t.chars().collect();
        for piece in chars.chunks(MAX_TEXT) {
            out.push(text_item(&piece.iter().collect::<String>(), &m));
        }
    }
    if out.len() > MAX_RICH {
        let rest: String = out[MAX_RICH - 1..].iter().map(|r| r["text"]["content"].as_str().unwrap_or_default()).collect();
        out.truncate(MAX_RICH - 1);
        out.push(text_item(&rest.chars().take(MAX_TEXT).collect::<String>(), &Marks::default()));
    }
    Value::Array(out)
}

fn plain_rich(text: &str) -> Value {
    let chars: Vec<char> = text.chars().collect();
    Value::Array(chars.chunks(MAX_TEXT).take(MAX_RICH).map(|p| text_item(&p.iter().collect::<String>(), &Marks::default())).collect())
}

fn block(kind: &str, body: Value) -> Value {
    json!({ "object": "block", "type": kind, kind: body })
}

fn with_children(kind: &str, mut body: Value, children: Vec<Value>) -> Value {
    if !children.is_empty() {
        body["children"] = Value::Array(children);
    }
    block(kind, body)
}

fn lead(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count() + line.chars().take_while(|c| *c == '\t').count() * 4
}

/// A list marker at the start of `line` (already without its indent): its width, and what kind of item it opens.
fn marker(line: &str) -> Option<(usize, &'static str, bool)> {
    let bullet = line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ");
    if bullet {
        let rest = &line[2..];
        for (pat, done) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
            if rest.starts_with(pat) {
                return Some((6, "to_do", done));
            }
        }
        return Some((2, "bulleted_list_item", false));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits) && (line[digits..].starts_with(". ") || line[digits..].starts_with(") ")) {
        return Some((digits + 2, "numbered_list_item", false));
    }
    None
}

fn is_rule(t: &str) -> bool {
    let s: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    s.len() >= 3 && (s.chars().all(|c| c == '-') || s.chars().all(|c| c == '*') || s.chars().all(|c| c == '_'))
}

fn heading(t: &str) -> Option<(usize, &str)> {
    let level = t.chars().take_while(|c| *c == '#').count();
    ((1..=6).contains(&level) && t[level..].starts_with(' ')).then(|| (level, t[level..].trim().trim_end_matches('#').trim_end()))
}

fn fence(t: &str) -> Option<(&str, &str)> {
    for f in ["````", "```", "~~~"] {
        if let Some(rest) = t.strip_prefix(f) {
            return Some((f, rest.trim()));
        }
    }
    None
}

fn row_cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').filter(|r| !r.ends_with('\\')).unwrap_or(t);
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cur.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

fn is_separator(line: &str) -> bool {
    let cells = row_cells(line);
    line.contains('-') && !cells.is_empty() && cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':') && c.contains('-'))
}

fn starts_block(line: &str) -> bool {
    let t = line.trim_start();
    heading(t).is_some() || fence(t).is_some() || marker(t).is_some() || t.starts_with('>') || is_rule(t) || t.starts_with("<details") || t.starts_with('|') || t.starts_with("$$")
}

fn only_image(t: &str) -> Option<(String, String)> {
    let rest = t.strip_prefix("![")?;
    let (alt, rest) = rest.split_once("](")?;
    let url = rest.strip_suffix(')')?;
    (!url.contains(')') && !alt.contains(']')).then(|| (alt.to_string(), url.split_whitespace().next().unwrap_or_default().to_string()))
}

fn parse(lines: &[&str]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        if t.is_empty() || (t.starts_with("<!--") && t.ends_with("-->")) {
            i += 1;
            continue;
        }
        let pad = lead(line);
        if let Some((mark, lang)) = fence(t) {
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with(mark) {
                let l = lines[i];
                body.push(l.get(pad.min(lead(l))..).unwrap_or(l));
                i += 1;
            }
            i += 1;
            out.push(block("code", json!({ "rich_text": plain_rich(&body.join("\n")), "language": notion_lang(lang.split_whitespace().next().unwrap_or_default()) })));
            continue;
        }
        if let Some((level, text)) = heading(t) {
            out.push(block(&format!("heading_{}", level.min(3)), json!({ "rich_text": rich(text) })));
            i += 1;
            continue;
        }
        if is_rule(t) {
            out.push(block("divider", json!({})));
            i += 1;
            continue;
        }
        if t.starts_with("<details") {
            let mut depth = 0;
            let mut end = i;
            for (k, l) in lines.iter().enumerate().skip(i) {
                depth += l.matches("<details").count() as i32;
                depth -= l.matches("</details>").count() as i32;
                end = k;
                if depth <= 0 {
                    break;
                }
            }
            let joined = lines[i..=end].join("\n");
            let inner = joined.trim().strip_prefix("<details").and_then(|r| r.split_once('>')).map(|(_, r)| r).unwrap_or_default();
            let inner = inner.strip_suffix("</details>").unwrap_or(inner);
            let (summary, rest) = match inner.trim_start().strip_prefix("<summary>").and_then(|r| r.split_once("</summary>")) {
                Some((s, rest)) => (s.trim().to_string(), rest),
                None => (String::new(), inner),
            };
            let body: Vec<&str> = rest.lines().collect();
            out.push(with_children("toggle", json!({ "rich_text": rich(&summary) }), parse(&body)));
            i = end + 1;
            continue;
        }
        if t.starts_with('>') {
            let mut inner = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('>') {
                let l = lines[i].trim_start();
                let l = l.strip_prefix('>').unwrap_or(l);
                inner.push(l.strip_prefix(' ').unwrap_or(l));
                i += 1;
            }
            let alert = inner.first().and_then(|f| f.trim().strip_prefix("[!")).and_then(|r| r.strip_suffix(']')).and_then(|n| ALERTS.iter().find(|(a, _)| a.eq_ignore_ascii_case(n))).map(|(_, e)| e.to_string());
            if alert.is_some() {
                inner.remove(0);
            }
            // A quote that opens with an emoji is how a callout reads in Markdown.
            let icon = inner.first().and_then(|f| f.split_once(' ')).filter(|(e, _)| is_emoji(e)).map(|(e, rest)| (e.to_string(), rest));
            let alert = match icon {
                Some((emoji, rest)) if alert.is_none() => {
                    inner[0] = rest;
                    Some(emoji)
                }
                _ => alert,
            };
            let mut blocks = parse(&inner);
            let text = if blocks.first().is_some_and(|b| b["type"] == "paragraph" && b["paragraph"]["children"].is_null()) { blocks.remove(0)["paragraph"]["rich_text"].take() } else { json!([]) };
            out.push(match alert {
                Some(emoji) => with_children("callout", json!({ "rich_text": text, "icon": { "type": "emoji", "emoji": emoji } }), blocks),
                None => with_children("quote", json!({ "rich_text": text }), blocks),
            });
            continue;
        }
        if t.starts_with('|') && lines.get(i + 1).is_some_and(|n| is_separator(n)) {
            let header = row_cells(t);
            let width = header.len();
            let mut rows = vec![header];
            i += 2;
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(row_cells(lines[i]));
                i += 1;
            }
            let rows: Vec<Value> = rows.into_iter().map(|r| block("table_row", json!({ "cells": (0..width).map(|c| rich(r.get(c).map(String::as_str).unwrap_or_default())).collect::<Vec<_>>() }))).collect();
            out.push(block("table", json!({ "table_width": width, "has_column_header": true, "has_row_header": false, "children": rows })));
            continue;
        }
        if let Some((width, kind, done)) = marker(line.trim_start()) {
            let first = line.trim_start()[width..].to_string();
            let offset = pad + width.min(if kind == "to_do" { 2 } else { width });
            let mut inner: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() {
                let l = lines[i];
                if l.trim().is_empty() {
                    let next = lines[i + 1..].iter().find(|n| !n.trim().is_empty());
                    if next.is_some_and(|n| lead(n) >= pad + 2) {
                        inner.push("");
                        i += 1;
                        continue;
                    }
                    break;
                }
                if lead(l) < pad + 2 {
                    break;
                }
                inner.push(l.get(offset.min(lead(l))..).unwrap_or(l));
                i += 1;
            }
            let mut text = first;
            while inner.first().is_some_and(|l| !l.trim().is_empty() && lead(l) == 0 && !starts_block(l)) {
                text.push('\n');
                text.push_str(inner.remove(0).trim());
            }
            let mut body = json!({ "rich_text": rich(text.trim()) });
            if kind == "to_do" {
                body["checked"] = done.into();
            }
            out.push(with_children(kind, body, parse(&inner)));
            continue;
        }
        if t.starts_with("$$") && t.ends_with("$$") && t.len() > 4 {
            out.push(block("equation", json!({ "expression": t[2..t.len() - 2].trim() })));
            i += 1;
            continue;
        }
        if let Some((alt, url)) = only_image(t) {
            i += 1;
            if linkable(&url) && !url.starts_with("mailto:") {
                let mut body = json!({ "type": "external", "external": { "url": url } });
                if !alt.is_empty() {
                    body["caption"] = rich(&alt);
                }
                out.push(block("image", body));
            } else {
                out.push(block("paragraph", json!({ "rich_text": rich(if alt.is_empty() { &url } else { &alt }) })));
            }
            continue;
        }
        let mut para = vec![t];
        i += 1;
        while i < lines.len() && !lines[i].trim().is_empty() && !starts_block(lines[i]) {
            para.push(lines[i].trim());
            i += 1;
        }
        out.push(block("paragraph", json!({ "rich_text": rich(&para.join("\n")) })));
    }
    out
}

/// Markdown as blocks. Front matter is left out; Mermaid stays a code block Notion draws.
pub fn to_blocks(markdown: &str) -> Vec<Value> {
    let (_, body) = tl_core::docs::frontmatter(markdown);
    let lines: Vec<&str> = body.lines().collect();
    parse(&lines)
}

/// The doc's title and its blocks without the heading that carries it.
pub fn titled(path: &str, markdown: &str) -> (String, Vec<Value>) {
    let title = tl_core::docs::title_with(path, markdown, None);
    let mut blocks = to_blocks(markdown);
    if blocks.first().is_some_and(|b| b["type"] == "heading_1" && super::plain(&b["heading_1"]["rich_text"]).trim() == title.trim()) {
        blocks.remove(0);
    }
    (title, blocks)
}

/// How many levels of children sit below a block.
pub fn depth(block: &Value) -> u32 {
    kids(block).iter().map(|k| 1 + depth(k)).max().unwrap_or(0)
}

/// Every block in the trees, nested ones included.
pub fn count(blocks: &[Value]) -> u32 {
    blocks.iter().map(|b| 1 + count(kids(b))).sum()
}

/// Top-level blocks split into requests that stay under Notion's limits: children per request, blocks per request and bytes.
pub fn chunks(blocks: &[Value]) -> Vec<Vec<Value>> {
    let mut out: Vec<Vec<Value>> = Vec::new();
    let (mut n, mut bytes) = (0usize, 0usize);
    for b in blocks {
        let (bn, bb) = (count(std::slice::from_ref(b)) as usize, b.to_string().len());
        let full = out.last().is_none_or(|c| c.len() >= MAX_CHILDREN || n + bn > MAX_BLOCKS || bytes + bb > MAX_BYTES);
        if full {
            out.push(Vec::new());
            n = 0;
            bytes = 0;
        }
        n += bn;
        bytes += bb;
        if let Some(c) = out.last_mut() {
            c.push(b.clone());
        }
    }
    out
}

/// A block without what Notion adds when it stores one, so it can be sent back as new.
pub fn fresh(block: &Value) -> Value {
    let kind = block["type"].as_str().unwrap_or_default();
    let mut body = block[kind].clone();
    if let Some(children) = body.get("children").and_then(Value::as_array) {
        body["children"] = Value::Array(children.iter().map(fresh).collect());
    }
    json!({ "object": "block", "type": kind, kind: body })
}

fn prop_text(p: &Value) -> Option<String> {
    let kind = p["type"].as_str()?;
    let v = &p[kind];
    let names = |v: &Value| v.as_array().into_iter().flatten().filter_map(|o| o["name"].as_str().map(String::from)).collect::<Vec<_>>().join(", ");
    let s = match kind {
        "title" => return None,
        "rich_text" => super::plain(v),
        "number" => v.as_f64().map(|n| if n.fract() == 0.0 { format!("{}", n as i64) } else { n.to_string() }).unwrap_or_default(),
        "select" | "status" => v["name"].as_str().unwrap_or_default().to_string(),
        "multi_select" => names(v),
        "people" => names(v),
        "date" => match (v["start"].as_str(), v["end"].as_str()) {
            (Some(a), Some(b)) => format!("{a} → {b}"),
            (Some(a), None) => a.to_string(),
            _ => String::new(),
        },
        "checkbox" => v.as_bool().map(|b| b.to_string()).unwrap_or_default(),
        "url" | "email" | "phone_number" | "created_time" | "last_edited_time" => v.as_str().unwrap_or_default().to_string(),
        "created_by" | "last_edited_by" => v["name"].as_str().unwrap_or_default().to_string(),
        "formula" => {
            let f = v["type"].as_str().unwrap_or_default();
            match &v[f] {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                o => o["start"].as_str().unwrap_or_default().to_string(),
            }
        }
        "unique_id" => format!("{}{}", v["prefix"].as_str().map(|p| format!("{p}-")).unwrap_or_default(), v["number"].as_i64().unwrap_or_default()),
        "relation" => v.as_array().map(|a| a.len().to_string()).filter(|n| n != "0").unwrap_or_default(),
        _ => String::new(),
    };
    let s = s.replace('\n', " ");
    (!s.trim().is_empty()).then(|| s.trim().to_string())
}

fn key(name: &str) -> String {
    let mut k = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            k.extend(c.to_lowercase());
        } else if !k.ends_with('_') && !k.is_empty() {
            k.push('_');
        }
    }
    k.trim_matches('_').to_string()
}

fn quoted(v: &str) -> String {
    if v.contains(':') || v.contains('#') || v.starts_with(['[', '{', '"', '\'', '-', '>', '|', '*', '&', '!', '%', '@', '`']) { format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"")) } else { v.to_string() }
}

/// A page as a doc: front matter that says where it came from (and a database row's properties), its title as the heading, then its blocks.
pub fn page_markdown(page: &Value, blocks: &[Value]) -> String {
    let title = super::page_title(page);
    let mut front = vec![("title".to_string(), title.clone()), ("source".into(), "notion".into()), ("notion_id".into(), page["id"].as_str().unwrap_or_default().to_string()), ("notion_url".into(), page["url"].as_str().unwrap_or_default().to_string())];
    let reserved = ["title", "source", "notion_id", "notion_url"];
    let mut props: Vec<(String, String)> = page["properties"].as_object().into_iter().flatten().filter_map(|(name, p)| Some((key(name), prop_text(p)?))).filter(|(k, _)| !k.is_empty() && !reserved.contains(&k.as_str())).collect();
    props.sort();
    front.extend(props);
    let mut out = String::from("---\n");
    for (k, v) in front {
        out.push_str(&format!("{k}: {}\n", quoted(&v)));
    }
    out.push_str("---\n\n");
    out.push_str(&format!("# {title}\n"));
    let body = to_markdown(blocks);
    if !body.is_empty() {
        out.push('\n');
        out.push_str(&body);
    }
    out
}
