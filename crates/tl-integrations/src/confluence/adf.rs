//! Atlassian Document Format as Markdown, so a Confluence page can be searched, checked and handed to an agent like any other doc.

use serde_json::Value;
use tl_core::t;

fn kids(node: &Value) -> &[Value] {
    node["content"].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn kind(node: &Value) -> &str {
    node["type"].as_str().unwrap_or_default()
}

/// A day as `2026-01-31` from milliseconds since 1970.
pub fn day(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

/// The macro an extension node stands for.
pub fn macro_key(node: &Value) -> &str {
    node["attrs"]["extensionKey"].as_str().unwrap_or_default()
}

pub fn panel_label(kind: &str) -> String {
    match kind {
        "note" => t!("Note", "참고"),
        "tip" => t!("Tip", "팁"),
        "warning" => t!("Warning", "주의"),
        "error" => t!("Error", "오류"),
        "success" => t!("Success", "성공"),
        _ => t!("Info", "정보"),
    }
}

fn inline(nodes: &[Value]) -> String {
    let mut out = String::new();
    for n in nodes {
        let a = &n["attrs"];
        match kind(n) {
            "text" => {
                let mut s = n["text"].as_str().unwrap_or_default().to_string();
                let marks: Vec<&Value> = n["marks"].as_array().into_iter().flatten().collect();
                let has = |k: &str| marks.iter().any(|m| m["type"] == k);
                if has("code") {
                    s = format!("`{s}`");
                } else if !s.trim().is_empty() {
                    for (mark, wrap) in [("strong", "**"), ("em", "*"), ("strike", "~~")] {
                        if has(mark) {
                            let (lead, rest) = s.split_at(s.len() - s.trim_start().len());
                            let (body, tail) = rest.split_at(rest.trim_end().len());
                            s = format!("{lead}{wrap}{body}{wrap}{tail}");
                        }
                    }
                }
                if let Some(href) = marks.iter().find(|m| m["type"] == "link").and_then(|m| m["attrs"]["href"].as_str()) {
                    s = format!("[{s}]({href})");
                }
                out.push_str(&s);
            }
            "hardBreak" => out.push('\n'),
            "mention" => out.push_str(a["text"].as_str().unwrap_or("@someone")),
            "emoji" => out.push_str(a["text"].as_str().or_else(|| a["shortName"].as_str()).unwrap_or_default()),
            "date" => out.push_str(&a["timestamp"].as_str().and_then(|s| s.parse::<i64>().ok()).or_else(|| a["timestamp"].as_i64()).map(day).unwrap_or_default()),
            "status" => out.push_str(&format!("[{}]", a["text"].as_str().unwrap_or_default().to_uppercase())),
            "inlineCard" => out.push_str(&a["url"].as_str().map(|u| format!("<{u}>")).unwrap_or_default()),
            "inlineExtension" => out.push_str(&format!("[{}]", t!("Confluence macro: {}", "Confluence 매크로: {}", macro_key(n)))),
            "mediaInline" => out.push_str(&t!("[attachment]", "[첨부 파일]")),
            _ => out.push_str(&inline(kids(n))),
        }
    }
    out
}

fn indent(text: &str, first: &str, rest: &str) -> String {
    text.lines().enumerate().map(|(i, l)| if i == 0 { format!("{first}{l}") } else if l.is_empty() { String::new() } else { format!("{rest}{l}") }).collect::<Vec<_>>().join("\n")
}

fn quote(text: &str) -> String {
    text.lines().map(|l| if l.is_empty() { ">".to_string() } else { format!("> {l}") }).collect::<Vec<_>>().join("\n")
}

fn media(node: &Value) -> String {
    kids(node)
        .iter()
        .filter(|m| kind(m) == "media")
        .map(|m| {
            let a = &m["attrs"];
            let alt = a["alt"].as_str().unwrap_or_default();
            match a["url"].as_str() {
                Some(url) => format!("![{alt}]({url})"),
                None if alt.is_empty() => t!("[attachment]", "[첨부 파일]"),
                None => t!("[attachment: {alt}]", "[첨부 파일: {alt}]"),
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn table(node: &Value) -> String {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut headed = false;
    for (i, row) in kids(node).iter().enumerate() {
        let mut cells = Vec::new();
        for cell in kids(row) {
            if i == 0 && kind(cell) == "tableHeader" {
                headed = true;
            }
            cells.push(blocks(kids(cell)).replace("\n\n", "<br>").replace('\n', "<br>").replace('|', "\\|"));
            for _ in 1..cell["attrs"]["colspan"].as_u64().unwrap_or(1) {
                cells.push(String::new());
            }
        }
        rows.push(cells);
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 {
        return String::new();
    }
    if !headed {
        rows.insert(0, vec![String::new(); width]);
    }
    let line = |cells: &[String]| format!("| {} |", (0..width).map(|i| cells.get(i).map(String::as_str).unwrap_or_default()).collect::<Vec<_>>().join(" | "));
    let mut out = vec![line(&rows[0]), format!("|{}", " --- |".repeat(width))];
    out.extend(rows[1..].iter().map(|r| line(r)));
    out.join("\n")
}

fn list(node: &Value, ordered: bool) -> String {
    let start = node["attrs"]["order"].as_u64().unwrap_or(1);
    kids(node)
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let mark = if ordered { format!("{}. ", start + i as u64) } else { "- ".to_string() };
            indent(&blocks_with(kids(item), "\n"), &mark, &" ".repeat(mark.len()))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn tasks(node: &Value) -> String {
    kids(node)
        .iter()
        .map(|item| match kind(item) {
            "taskList" => indent(&tasks(item), "  ", "  "),
            _ => format!("- [{}] {}", if item["attrs"]["state"] == "DONE" { "x" } else { " " }, inline(kids(item)).replace('\n', " ")),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn block(node: &Value) -> String {
    let a = &node["attrs"];
    match kind(node) {
        "paragraph" => inline(kids(node)),
        "heading" => format!("{} {}", "#".repeat(a["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize), inline(kids(node)).replace('\n', " ")),
        "bulletList" => list(node, false),
        "orderedList" => list(node, true),
        "taskList" => tasks(node),
        "decisionList" => kids(node).iter().map(|d| format!("- **{}** {}", t!("Decision:", "결정:"), inline(kids(d)).replace('\n', " "))).collect::<Vec<_>>().join("\n"),
        "codeBlock" => format!("```{}\n{}\n```", a["language"].as_str().unwrap_or_default(), kids(node).iter().map(|t| t["text"].as_str().unwrap_or_default()).collect::<String>()),
        "blockquote" => quote(&blocks(kids(node))),
        "rule" => "---".into(),
        "panel" => quote(&format!("**{}**\n\n{}", panel_label(a["panelType"].as_str().unwrap_or("info")), blocks(kids(node)))),
        "expand" | "nestedExpand" => {
            let title = a["title"].as_str().unwrap_or_default();
            let body = blocks(kids(node));
            if title.is_empty() { body } else { format!("**{title}**\n\n{body}") }
        }
        "table" => table(node),
        "mediaSingle" | "mediaGroup" => media(node),
        "layoutSection" | "layoutColumn" => blocks(kids(node)),
        "blockCard" | "embedCard" => a["url"].as_str().map(|u| format!("<{u}>")).unwrap_or_default(),
        "extension" | "bodiedExtension" | "multiBodiedExtension" => {
            let body = blocks(kids(node));
            match macro_key(node) {
                "toc" | "children" => body,
                key => format!("[{}]{}{body}", t!("Confluence macro: {key}", "Confluence 매크로: {key}"), if body.is_empty() { "" } else { "\n\n" }),
            }
        }
        _ if node["content"].is_array() => blocks(kids(node)),
        _ => String::new(),
    }
}

fn blocks_with(nodes: &[Value], sep: &str) -> String {
    nodes.iter().map(block).filter(|b| !b.trim().is_empty()).collect::<Vec<_>>().join(sep)
}

fn blocks(nodes: &[Value]) -> String {
    blocks_with(nodes, "\n\n")
}

pub fn to_markdown(doc: &Value) -> String {
    blocks(kids(doc))
}

/// A page as a doc: its title as the heading, then its text.
pub fn page_markdown(title: &str, doc: &Value) -> String {
    let body = to_markdown(doc);
    if body.is_empty() { format!("# {title}\n") } else { format!("# {title}\n\n{body}\n") }
}

/// The document out of a page as the API returns it, where it is a string of JSON.
pub fn of_page(page: &Value) -> Value {
    let raw = &page["body"]["atlas_doc_format"]["value"];
    let doc = match raw {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    if doc.is_object() { doc } else { serde_json::json!({ "version": 1, "type": "doc", "content": [] }) }
}

// ───────────────────────── Markdown → a page document ─────────────────────────

fn text_node(s: &str, marks: &[Value]) -> Value {
    let mut n = serde_json::json!({ "type": "text", "text": s });
    if !marks.is_empty() {
        n["marks"] = Value::Array(marks.to_vec());
    }
    n
}

/// A line of Markdown as text nodes: code, bold, italic, strikethrough and links.
fn spans(line: &str, marks: &[Value], out: &mut Vec<Value>) {
    let chars: Vec<char> = line.chars().collect();
    let mut plain = String::new();
    let mut i = 0;
    let flush = |plain: &mut String, out: &mut Vec<Value>| {
        if !plain.is_empty() {
            out.push(text_node(plain, marks));
            plain.clear();
        }
    };
    let find = |from: usize, pat: &str| -> Option<usize> {
        let p: Vec<char> = pat.chars().collect();
        (from..chars.len().saturating_sub(p.len() - 1)).find(|&j| chars[j..j + p.len()] == p[..])
    };
    let with = |kind: &str| -> Vec<Value> {
        let mut m = marks.to_vec();
        m.push(serde_json::json!({ "type": kind }));
        m
    };
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let wrapped = [("`", "code"), ("**", "strong"), ("~~", "strike"), ("*", "em"), ("_", "em")].into_iter().find_map(|(mark, kind)| {
            let n = mark.chars().count();
            let end = rest.starts_with(mark).then(|| find(i + n, mark)).flatten().filter(|&e| e > i + n)?;
            (kind != "em" || !chars[i + n].is_whitespace()).then_some((n, kind, end))
        });
        if let Some((n, kind, end)) = wrapped {
            flush(&mut plain, out);
            let inner: String = chars[i + n..end].iter().collect();
            if kind == "code" {
                out.push(text_node(&inner, &[serde_json::json!({ "type": "code" })]));
            } else {
                spans(&inner, &with(kind), out);
            }
            i = end + n;
            continue;
        }
        if chars[i] == '['
            && let Some(close) = find(i + 1, "](")
            && let Some(end) = find(close + 2, ")")
        {
            flush(&mut plain, out);
            let (label, href): (String, String) = (chars[i + 1..close].iter().collect(), chars[close + 2..end].iter().collect());
            let mut m = marks.to_vec();
            m.push(serde_json::json!({ "type": "link", "attrs": { "href": href } }));
            spans(&label, &m, out);
            i = end + 1;
            continue;
        }
        plain.push(chars[i]);
        i += 1;
    }
    flush(&mut plain, out);
}

fn para(text: &str) -> Value {
    let mut content = Vec::new();
    spans(text, &[], &mut content);
    serde_json::json!({ "type": "paragraph", "content": content })
}

/// The marker a list line starts with: how wide it is, whether it is numbered, and a task's tick.
fn marker(line: &str) -> Option<(usize, bool, Option<bool>)> {
    let t = line.trim_start();
    let lead = line.len() - t.len();
    if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
        let task = if rest.starts_with("[ ] ") { Some(false) } else if rest.starts_with("[x] ") || rest.starts_with("[X] ") { Some(true) } else { None };
        return Some((lead + 2 + if task.is_some() { 4 } else { 0 }, false, task));
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    (digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") "))).then_some((lead + digits + 2, true, None))
}

fn cells(row: &str) -> Vec<String> {
    row.trim().trim_matches('|').replace("\\|", "\u{1}").split('|').map(|c| c.trim().replace('\u{1}', "|").replace("<br>", "\n")).collect()
}

fn parse(lines: &[&str]) -> Vec<Value> {
    use serde_json::json;
    let mut out = Vec::new();
    let mut i = 0;
    let mut seq = 0u32;
    let mut id = move || {
        seq += 1;
        format!("tl-{seq}")
    };
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        if t.is_empty() {
            i += 1;
        } else if let Some(lang) = t.strip_prefix("```") {
            let end = (i + 1..lines.len()).find(|&j| lines[j].trim_start().starts_with("```")).unwrap_or(lines.len());
            let code = lines[i + 1..end].join("\n");
            let mut node = json!({ "type": "codeBlock", "content": if code.is_empty() { json!([]) } else { json!([{ "type": "text", "text": code }]) } });
            if !lang.trim().is_empty() {
                node["attrs"] = json!({ "language": lang.trim() });
            }
            out.push(node);
            i = end + 1;
        } else if t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') && t.chars().take_while(|c| *c == '#').count() <= 6 {
            let level = t.chars().take_while(|c| *c == '#').count();
            let mut content = Vec::new();
            spans(t[level..].trim(), &[], &mut content);
            out.push(json!({ "type": "heading", "attrs": { "level": level }, "content": content }));
            i += 1;
        } else if matches!(t, "---" | "***" | "___") {
            out.push(json!({ "type": "rule" }));
            i += 1;
        } else if t.starts_with('>') {
            let end = (i..lines.len()).find(|&j| !lines[j].trim_start().starts_with('>')).unwrap_or(lines.len());
            let inner: Vec<String> = lines[i..end].iter().map(|l| l.trim_start().trim_start_matches('>').strip_prefix(' ').unwrap_or_else(|| l.trim_start().trim_start_matches('>')).to_string()).collect();
            let alert = inner.first().and_then(|f| f.trim().strip_prefix("[!")).and_then(|f| f.strip_suffix(']')).map(str::to_lowercase);
            let body: Vec<&str> = inner.iter().skip(usize::from(alert.is_some())).map(String::as_str).collect();
            let content = parse(&body);
            out.push(match alert.as_deref() {
                Some(kind) => json!({ "type": "panel", "attrs": { "panelType": match kind { "warning" | "caution" => "warning", "tip" => "success", "important" => "note", _ => "info" } }, "content": content }),
                None => json!({ "type": "blockquote", "content": content }),
            });
            i = end;
        } else if t.starts_with('|') && lines.get(i + 1).is_some_and(|n| n.trim().starts_with('|') && n.contains("---")) {
            let end = (i..lines.len()).find(|&j| !lines[j].trim().starts_with('|')).unwrap_or(lines.len());
            let row = |r: &str, kind: &str| json!({ "type": "tableRow", "content": cells(r).iter().map(|c| json!({ "type": kind, "content": [para(c)] })).collect::<Vec<_>>() });
            let mut rows = vec![row(lines[i], "tableHeader")];
            rows.extend(lines[i + 2..end].iter().map(|r| row(r, "tableCell")));
            out.push(json!({ "type": "table", "attrs": { "isNumberColumnEnabled": false, "layout": "default" }, "content": rows }));
            i = end;
        } else if let Some((_, ordered, task)) = marker(line).filter(|_| line.len() - line.trim_start().len() < 2) {
            let mut items: Vec<(Option<bool>, Vec<String>)> = Vec::new();
            let mut j = i;
            while j < lines.len() {
                let l = lines[j];
                let top = marker(l).filter(|(_, o, k)| l.len() - l.trim_start().len() < 2 && *o == ordered && k.is_some() == task.is_some());
                if let Some((width, _, tick)) = top {
                    items.push((tick, vec![l[l.floor_char_boundary(width)..].to_string()]));
                } else if l.trim().is_empty() && lines.get(j + 1).is_some_and(|n| n.starts_with("  ")) || l.starts_with("  ") {
                    let cut = l.len().min(l.len() - l.trim_start().len()).min(if ordered { 3 } else { 2 });
                    if let Some(last) = items.last_mut() {
                        last.1.push(l[l.floor_char_boundary(cut)..].to_string());
                    }
                } else {
                    break;
                }
                j += 1;
            }
            out.push(if task.is_some() {
                let content: Vec<Value> = items
                    .iter()
                    .flat_map(|(tick, body)| {
                        let mut text = Vec::new();
                        spans(body[0].trim(), &[], &mut text);
                        let mut nodes = vec![json!({ "type": "taskItem", "attrs": { "localId": id(), "state": if *tick == Some(true) { "DONE" } else { "TODO" } }, "content": text })];
                        nodes.extend(parse(&body[1..].iter().map(String::as_str).collect::<Vec<_>>()).into_iter().filter(|n| n["type"] == "taskList"));
                        nodes
                    })
                    .collect();
                json!({ "type": "taskList", "attrs": { "localId": id() }, "content": content })
            } else {
                let content: Vec<Value> = items
                    .iter()
                    .map(|(_, body)| {
                        let mut inner = vec![para(body[0].trim())];
                        inner.extend(parse(&body[1..].iter().map(String::as_str).collect::<Vec<_>>()));
                        json!({ "type": "listItem", "content": inner })
                    })
                    .collect();
                json!({ "type": if ordered { "orderedList" } else { "bulletList" }, "content": content })
            });
            i = j;
        } else {
            let end = (i + 1..lines.len()).find(|&j| {
                let n = lines[j].trim();
                n.is_empty() || n.starts_with('#') || n.starts_with("```") || n.starts_with('>') || n.starts_with('|') || marker(lines[j]).is_some()
            });
            let end = end.unwrap_or(lines.len());
            out.push(para(&lines[i..end].iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ")));
            i = end;
        }
    }
    out
}

/// A Markdown doc as a page document, with its front matter left out. Returns the first heading as the title when the doc opens with one.
pub fn from_markdown(markdown: &str) -> (Option<String>, Value) {
    let text = markdown.replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.lines().collect();
    if lines.first().is_some_and(|l| l.trim() == "---")
        && let Some(end) = lines.iter().skip(1).position(|l| l.trim() == "---")
    {
        lines.drain(..end + 2);
    }
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    let title = lines.first().and_then(|l| l.strip_prefix("# ")).map(|t| t.trim().to_string());
    if title.is_some() {
        lines.remove(0);
    }
    (title, serde_json::json!({ "version": 1, "type": "doc", "content": parse(&lines) }))
}
