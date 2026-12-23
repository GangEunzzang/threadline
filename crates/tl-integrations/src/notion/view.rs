//! What the reader shows of a page or database, from the objects Notion gave when they were read.

use super::{page_title, plain};
use serde_json::Value;
use std::collections::BTreeMap;
use tl_core::notion::{NotionCell, NotionColumn, NotionProp, NotionRow, NotionTag};

/// A page's or database's icon: its emoji, or the address of its picture.
pub fn icon_of(object: &Value) -> Option<String> {
    let icon = &object["icon"];
    match icon["type"].as_str()? {
        "emoji" => icon["emoji"].as_str().map(String::from),
        "external" => icon["external"]["url"].as_str().map(picture),
        "file" => icon["file"]["url"].as_str().map(picture),
        "custom_emoji" => icon["custom_emoji"]["url"].as_str().map(picture),
        _ => None,
    }
    .filter(|s| !s.is_empty())
}

/// A picture's address in full. Notion's own icons come as a path on its site, like `/icons/gear_pink.svg`.
pub fn picture(url: &str) -> String {
    if url.starts_with('/') { format!("https://www.notion.so{url}") } else { url.to_string() }
}

pub fn cover_of(page: &Value) -> Option<String> {
    let cover = &page["cover"];
    cover["external"]["url"].as_str().or_else(|| cover["file"]["url"].as_str()).filter(|s| !s.is_empty()).map(String::from)
}

fn tag(o: &Value) -> Option<NotionTag> {
    let name = o["name"].as_str().filter(|n| !n.is_empty())?;
    Some(NotionTag { name: name.to_string(), color: o["color"].as_str().unwrap_or("default").to_string() })
}

fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", n as i64) } else { n.to_string() }
}

fn date_text(v: &Value) -> String {
    match (v["start"].as_str(), v["end"].as_str()) {
        (Some(a), Some(b)) => format!("{a} → {b}"),
        (Some(a), None) => a.to_string(),
        _ => String::new(),
    }
}

/// One property value as a cell.
pub fn cell(prop: &Value) -> NotionCell {
    let kind = prop["type"].as_str().unwrap_or_default();
    let v = &prop[kind];
    let mut c = NotionCell::default();
    match kind {
        "title" | "rich_text" => c.text = plain(v),
        "number" => {
            c.number = v.as_f64();
            c.text = c.number.map(number_text).unwrap_or_default();
        }
        "select" | "status" => c.tags = tag(v).into_iter().collect(),
        "multi_select" => c.tags = v.as_array().into_iter().flatten().filter_map(tag).collect(),
        "people" => c.tags = v.as_array().into_iter().flatten().filter_map(tag).collect(),
        "created_by" | "last_edited_by" => c.tags = tag(v).into_iter().collect(),
        "date" => c.text = date_text(v),
        "checkbox" => c.checked = v.as_bool(),
        "url" => {
            c.url = v.as_str().filter(|u| !u.is_empty()).map(String::from);
            c.text = c.url.clone().unwrap_or_default();
        }
        "email" | "phone_number" | "created_time" | "last_edited_time" => c.text = v.as_str().unwrap_or_default().to_string(),
        "files" => c.text = v.as_array().into_iter().flatten().filter_map(|f| f["name"].as_str()).collect::<Vec<_>>().join(", "),
        "formula" => {
            let f = v["type"].as_str().unwrap_or_default();
            match &v[f] {
                Value::String(s) => c.text = s.clone(),
                Value::Number(n) => {
                    c.number = n.as_f64();
                    c.text = c.number.map(number_text).unwrap_or_default();
                }
                Value::Bool(b) => c.checked = Some(*b),
                o => c.text = date_text(o),
            }
        }
        "rollup" => {
            let r = v["type"].as_str().unwrap_or_default();
            match &v[r] {
                Value::Number(n) => {
                    c.number = n.as_f64();
                    c.text = c.number.map(number_text).unwrap_or_default();
                }
                Value::Array(items) => c.text = items.iter().map(|i| cell(i).text).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "),
                o => c.text = date_text(o),
            }
        }
        "unique_id" => c.text = format!("{}{}", v["prefix"].as_str().map(|p| format!("{p}-")).unwrap_or_default(), v["number"].as_i64().unwrap_or_default()),
        "relation" => c.text = v.as_array().map(Vec::len).filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default(),
        _ => {}
    }
    if c.text.is_empty() && !c.tags.is_empty() {
        c.text = c.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ");
    }
    c
}

/// A database's properties as columns: the title first, then the rest by name.
pub fn columns(source: &Value, rows: &[Value]) -> Vec<NotionColumn> {
    let mut seen: BTreeMap<String, NotionColumn> = BTreeMap::new();
    for (name, p) in source["properties"].as_object().into_iter().flatten() {
        let kind = p["type"].as_str().unwrap_or_default().to_string();
        let options = p[kind.as_str()]["options"].as_array().into_iter().flatten().filter_map(tag).collect();
        seen.insert(name.clone(), NotionColumn { name: name.clone(), kind, options });
    }
    // A property the schema didn't list still gets its column from the rows that carry it.
    for (name, p) in rows.iter().flat_map(|r| r["properties"].as_object().into_iter().flatten()) {
        seen.entry(name.clone()).or_insert_with(|| NotionColumn { name: name.clone(), kind: p["type"].as_str().unwrap_or_default().to_string(), options: Vec::new() });
    }
    let mut out: Vec<NotionColumn> = seen.into_values().collect();
    out.sort_by_key(|c| (c.kind != "title", c.name.to_lowercase()));
    out
}

pub fn row(page: &Value, path: Option<String>) -> NotionRow {
    NotionRow {
        page: page["id"].as_str().unwrap_or_default().to_string(),
        path,
        title: page_title(page),
        icon: icon_of(page),
        url: page["url"].as_str().unwrap_or_default().to_string(),
        cells: page["properties"].as_object().into_iter().flatten().map(|(name, p)| (name.clone(), cell(p))).collect(),
    }
}

/// A database row's own properties, for the head of its page. The title is the page's heading already.
pub fn props(page: &Value) -> Vec<NotionProp> {
    if !matches!(page["parent"]["type"].as_str(), Some("data_source_id" | "database_id")) {
        return Vec::new();
    }
    let mut out: Vec<NotionProp> = page["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, p)| p["type"] != "title")
        .map(|(name, p)| NotionProp { name: name.clone(), kind: p["type"].as_str().unwrap_or_default().to_string(), cell: cell(p) })
        .filter(|p| !p.cell.text.is_empty() || p.cell.checked.is_some())
        .collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// Whether a picture or file Notion hosts itself has a link that ran out.
pub fn expired(blocks: &Value, now_ms: i64) -> bool {
    match blocks {
        Value::Array(a) => a.iter().any(|b| expired(b, now_ms)),
        Value::Object(o) => o.iter().any(|(k, v)| if k == "expiry_time" { v.as_str().and_then(crate::http::parse_time).is_some_and(|at| at <= now_ms) } else { expired(v, now_ms) }),
        _ => false,
    }
}
