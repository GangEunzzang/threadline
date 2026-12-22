//! Edits made here go to Notion as block operations: only the blocks that changed are updated, added or removed,
//! so everything else on the page, comments included, stays as it was.

use super::{md, publish, Client, Res};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A block's id as the editor sent it: Notion's own, or one it made up for a block that isn't in Notion yet.
fn id_of(block: &Value) -> Option<&str> {
    block["id"].as_str().filter(|s| !s.is_empty())
}

fn kind_of(block: &Value) -> &str {
    block["type"].as_str().unwrap_or_default()
}

fn kids(block: &Value) -> &[Value] {
    block[kind_of(block)]["children"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// Sub-pages and databases live on in Notion whatever the page's text says; nothing here removes or recreates one.
fn protected(block: &Value) -> bool {
    matches!(kind_of(block), "child_page" | "child_database")
}

/// Rich text as what it says and how it looks, whatever way it was cut into pieces.
fn rich_sig(rich: &Value) -> Value {
    let mut out: Vec<(String, String)> = Vec::new();
    for r in rich.as_array().into_iter().flatten() {
        let text = r["plain_text"].as_str().or_else(|| r["text"]["content"].as_str()).unwrap_or_default();
        if text.is_empty() && r["type"] != "equation" {
            continue;
        }
        let a = &r["annotations"];
        let on = |k: &str| a[k].as_bool().unwrap_or(false);
        let color = a["color"].as_str().filter(|c| *c != "default").unwrap_or_default();
        let href = r["href"].as_str().or_else(|| r["text"]["link"]["url"].as_str()).unwrap_or_default();
        let kind = match r["type"].as_str() {
            Some("mention") => "m",
            Some("equation") => "e",
            _ => "t",
        };
        let look = format!("{kind}{}{}{}{}{}|{color}|{href}", on("bold") as u8, on("italic") as u8, on("strikethrough") as u8, on("underline") as u8, on("code") as u8);
        let text = if kind == "e" { r["equation"]["expression"].as_str().unwrap_or(text) } else { text };
        match out.last_mut() {
            Some((l, t)) if *l == look && kind == "t" => t.push_str(text),
            _ => out.push((look, text.to_string())),
        }
    }
    json!(out)
}

fn url_sig(v: &Value) -> Value {
    // A file Notion hosts gets a new signed address on every read, so only an outside address counts.
    v["external"]["url"].as_str().or_else(|| v["url"].as_str()).map(Value::from).unwrap_or_else(|| json!(v["type"].as_str().unwrap_or_default()))
}

/// What a block itself holds, without its children: two blocks with the same signature need no update.
pub fn sig(block: &Value) -> String {
    let kind = kind_of(block);
    let v = &block[kind];
    let mut s = Map::new();
    s.insert("type".into(), kind.into());
    for key in ["rich_text", "caption"] {
        if v[key].as_array().is_some_and(|a| !a.is_empty()) {
            s.insert(key.into(), rich_sig(&v[key]));
        }
    }
    for key in ["checked", "language", "expression", "title", "table_width", "has_column_header", "has_row_header", "page_id", "database_id"] {
        if !v[key].is_null() && v[key] != false {
            s.insert(key.into(), v[key].clone());
        }
    }
    if v["is_toggleable"] == true {
        s.insert("is_toggleable".into(), true.into());
    }
    if let Some(color) = v["color"].as_str().filter(|c| *c != "default") {
        s.insert("color".into(), color.into());
    }
    if !v["icon"].is_null() {
        s.insert("icon".into(), v["icon"]["emoji"].as_str().map(Value::from).unwrap_or_else(|| url_sig(&v["icon"])));
    }
    if matches!(kind, "image" | "video" | "file" | "pdf" | "audio" | "bookmark" | "embed" | "link_preview") {
        s.insert("url".into(), url_sig(v));
    }
    if let Some(cells) = v["cells"].as_array() {
        s.insert("cells".into(), cells.iter().map(rich_sig).collect());
    }
    Value::Object(s).to_string()
}

/// A whole tree's signature: the same for two reads of a page nobody edited in between.
pub fn tree_sig(blocks: &[Value]) -> String {
    fn walk(blocks: &[Value], out: &mut String) {
        for b in blocks {
            out.push_str(&sig(b));
            if !protected(b) {
                out.push('[');
                walk(kids(b), out);
                out.push(']');
            }
        }
    }
    let mut out = String::new();
    walk(blocks, &mut out);
    out
}

/// Where a new block goes: after a block that is already in Notion, after the block the step before made, or wherever Notion puts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    End,
    Block(String),
    /// The block appended by the operation at this index.
    Made(usize),
}

/// A parent that may itself be made by an earlier operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Delete { id: String },
    Update { id: String, body: Value },
    Append { parent: String, after: After, block: Value, key: Option<String> },
}

/// The body Notion takes to change a block in place: its own fields, never its children.
fn update_body(block: &Value) -> Value {
    let kind = kind_of(block);
    let mut body = block[kind].clone();
    if let Some(o) = body.as_object_mut() {
        o.remove("children");
    }
    json!({ kind: body })
}

/// The longest run of `seq` that is already in rising order, as the positions kept.
fn rising(seq: &[usize]) -> HashSet<usize> {
    let n = seq.len();
    let mut best = vec![1usize; n];
    let mut prev = vec![usize::MAX; n];
    for i in 0..n {
        for j in 0..i {
            if seq[j] < seq[i] && best[j] + 1 > best[i] {
                best[i] = best[j] + 1;
                prev[i] = j;
            }
        }
    }
    let mut out = HashSet::new();
    let mut at = (0..n).max_by_key(|i| (best[*i], std::cmp::Reverse(*i))).unwrap_or(usize::MAX);
    while at != usize::MAX {
        out.insert(at);
        at = prev[at];
    }
    out
}

fn plan_children(parent: &str, old: &[Value], new: &[Value], ops: &mut Vec<Op>) {
    let old_at: HashMap<&str, usize> = old.iter().enumerate().filter_map(|(i, b)| id_of(b).map(|id| (id, i))).collect();
    // A block can stay where it is when Notion has it under this parent with the same type; a type can't be changed in place.
    let known: Vec<(usize, usize)> = new.iter().enumerate().filter_map(|(n, b)| id_of(b).and_then(|id| old_at.get(id)).filter(|o| kind_of(&old[**o]) == kind_of(b)).map(|o| (n, *o))).collect();
    let order: Vec<usize> = known.iter().map(|(_, o)| *o).collect();
    let kept = rising(&order);
    let mut stays: BTreeMap<usize, usize> = known.iter().enumerate().filter(|(i, _)| kept.contains(i)).map(|(_, (n, o))| (*n, *o)).collect();
    // Notion adds a block after another or at the end, never before the first. When something new has to lead,
    // the blocks after it are written again in order; sub-pages and databases stay put.
    let leads = new.iter().enumerate().find(|(_, b)| !protected(b)).map(|(i, _)| i);
    if leads.is_some_and(|i| !stays.contains_key(&i)) && !stays.is_empty() {
        stays.retain(|n, _| protected(&new[*n]));
    }
    let staying: HashSet<usize> = stays.values().copied().collect();
    for (o, b) in old.iter().enumerate() {
        if !staying.contains(&o) && !protected(b) && let Some(id) = id_of(b) {
            ops.push(Op::Delete { id: id.to_string() });
        }
    }
    let mut after = After::End;
    let mut anchored = false;
    for (n, b) in new.iter().enumerate() {
        if let Some(o) = stays.get(&n) {
            let was = &old[*o];
            let id = id_of(was).unwrap_or_default().to_string();
            if sig(was) != sig(b) {
                ops.push(Op::Update { id: id.clone(), body: update_body(b) });
            }
            if !protected(b) {
                plan_children(&id, kids(was), kids(b), ops);
            }
            after = After::Block(id);
            anchored = true;
            continue;
        }
        if protected(b) {
            continue;
        }
        ops.push(Op::Append { parent: parent.to_string(), after: if anchored { after.clone() } else { After::End }, block: md::fresh(b), key: id_of(b).map(String::from) });
        after = After::Made(ops.len() - 1);
        anchored = true;
    }
}

/// What it takes to make Notion's `old` blocks under `page` read as `new`, touching only what differs.
pub fn plan(page: &str, old: &[Value], new: &[Value]) -> Vec<Op> {
    let mut ops = Vec::new();
    plan_children(page, old, new, &mut ops);
    ops
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub updated: u32,
    pub appended: u32,
    pub deleted: u32,
}

/// Runs the operations in order. Returns what was done and, for each added block the editor named, the id Notion gave it.
pub fn apply(client: &Client, ops: &[Op]) -> Res<(Applied, Vec<(String, String)>)> {
    let mut done = Applied::default();
    let mut made: HashMap<usize, String> = HashMap::new();
    let mut names = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        match op {
            Op::Delete { id } => match client.delete_block(id) {
                // Gone already is what was wanted.
                Ok(()) | Err(super::Fail::NotShared(_)) => done.deleted += 1,
                Err(e) => return Err(e),
            },
            Op::Update { id, body } => {
                client.update_block(id, body.clone())?;
                done.updated += 1;
            }
            Op::Append { parent, after, block, key } => {
                let anchor = match after {
                    After::End => None,
                    After::Block(id) => Some(id.clone()),
                    After::Made(at) => made.get(at).cloned(),
                };
                let id = publish::append_tree(client, parent, std::slice::from_ref(block), anchor.as_deref())?.unwrap_or_default();
                if let Some(k) = key.as_ref().filter(|_| !id.is_empty()) {
                    names.push((k.clone(), id.clone()));
                }
                made.insert(i, id);
                done.appended += 1;
            }
        }
    }
    Ok((done, names))
}

/// The same tree with every id the editor made up, or that Notion has since replaced, swapped for the one Notion uses now.
pub fn renamed(blocks: &[Value], names: &BTreeMap<String, String>) -> Vec<Value> {
    blocks
        .iter()
        .map(|b| {
            let mut b = b.clone();
            if let Some(real) = id_of(&b).and_then(|id| names.get(id)) {
                b["id"] = real.as_str().into();
            }
            let kind = kind_of(&b).to_string();
            if let Some(children) = b[kind.as_str()]["children"].as_array() {
                let inner = renamed(children, names);
                b[kind.as_str()]["children"] = Value::Array(inner);
            }
            b
        })
        .collect()
}

/// Pairs what was sent with what Notion holds now, block by block, so blocks added inside a new block get their ids too.
pub fn learn(sent: &[Value], now: &[Value], names: &mut BTreeMap<String, String>) {
    let now: Vec<&Value> = now.iter().collect();
    if sent.len() != now.len() {
        return;
    }
    for (s, n) in sent.iter().zip(now) {
        if kind_of(s) != kind_of(n) {
            continue;
        }
        if let (Some(a), Some(b)) = (id_of(s), id_of(n)) && a != b {
            names.insert(a.to_string(), b.to_string());
        }
        if !protected(s) {
            learn(kids(s), kids(n), names);
        }
    }
}

/// Drops the names of blocks Notion no longer has.
pub fn prune(names: &mut BTreeMap<String, String>, now: &[Value]) {
    fn ids(blocks: &[Value], out: &mut HashSet<String>) {
        for b in blocks {
            if let Some(id) = id_of(b) {
                out.insert(id.to_string());
            }
            ids(kids(b), out);
        }
    }
    let mut live = HashSet::new();
    ids(now, &mut live);
    names.retain(|_, real| live.contains(real));
}
