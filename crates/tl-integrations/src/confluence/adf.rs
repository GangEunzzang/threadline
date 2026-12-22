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
