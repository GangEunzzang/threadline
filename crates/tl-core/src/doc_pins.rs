use crate::doc_index::text_hash;
use crate::docs::frontmatter;
use serde::{Deserialize, Serialize};

/// A paragraph or heading of a doc held to a range of code: a symbol in a file, or lines of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocPin {
    pub id: String,
    /// The block's text as it read when pinned, whitespace collapsed.
    pub block: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub start: u32,
    pub end: u32,
    /// A hash of the code as it was when the paragraph was last checked against it.
    pub code_hash: String,
    /// That code, so a change can be shown.
    pub code: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocPinState"))]
#[serde(rename_all = "snake_case")]
pub enum PinState {
    Fresh,
    /// The same code, found somewhere else.
    Moved,
    Changed,
    /// Neither the symbol nor the lines can be found.
    Missing,
}

/// A pin as the Docs screen shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocPinView"))]
pub struct PinView {
    pub id: String,
    pub block: String,
    pub heading: Option<String>,
    pub file: String,
    pub symbol: Option<String>,
    pub start: u32,
    pub end: u32,
    pub state: PinState,
    /// Where the code is now, when it was found.
    pub now_file: Option<String>,
    pub now_start: u32,
    pub now_end: u32,
    /// The code as pinned and as it is now, only when it changed.
    pub before: Option<String>,
    pub after: Option<String>,
    /// 1-based line of the block in the doc now, 0 when the block itself is gone.
    pub line: u32,
}

/// A pin Threadline would add from a code reference in the text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocPinSuggestion"))]
pub struct PinSuggestion {
    pub id: String,
    pub block: String,
    pub heading: Option<String>,
    pub file: String,
    pub symbol: Option<String>,
    pub start: u32,
    pub end: u32,
    pub line: u32,
}

/// A doc's pins as they stand, and the ones its text suggests.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DocPins {
    pub path: String,
    pub pins: Vec<PinView>,
    pub suggested: Vec<PinSuggestion>,
}

/// What to do with a doc's pins.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "DocPinOp"))]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PinOp {
    /// Pin a suggestion, by its id.
    Add { id: String },
    AddAll,
    Remove { id: String },
    /// The paragraph still holds: take the code as it is now.
    Keep { id: String },
    /// Draft a rewrite of just that paragraph from the code change.
    Rewrite { id: String },
}

/// What pins read: the repository's files and their text.
pub trait Code {
    fn read(&self, path: &str) -> Option<String>;
    /// Every file, relative to the root.
    fn files(&self) -> &[String];
}

const MAX_CODE_LINES: usize = 160;

/// A block of a doc: a paragraph, list, table or heading, with the heading it sits under and its first line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub text: String,
    pub heading: Option<String>,
    pub line: u32,
}

pub fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The doc's blocks outside code, in order. A heading is its own block.
pub fn blocks(text: &str) -> Vec<Block> {
    let (_, body) = frontmatter(text);
    let skipped = (text.lines().count() - body.lines().count()) as u32;
    let mut out: Vec<Block> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    let mut start = 0u32;
    let mut heading: Option<String> = None;
    let mut fence = false;
    let flush = |cur: &mut Vec<&str>, out: &mut Vec<Block>, heading: &Option<String>, start: u32| {
        if !cur.is_empty() {
            out.push(Block { text: collapse(&cur.join(" ")), heading: heading.clone(), line: start });
            cur.clear();
        }
    };
    for (i, line) in body.lines().enumerate() {
        let t = line.trim();
        let n = skipped + i as u32 + 1;
        if t.starts_with("```") || t.starts_with("~~~") {
            flush(&mut cur, &mut out, &heading, start);
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if t.is_empty() || t.starts_with("<!--") {
            flush(&mut cur, &mut out, &heading, start);
            continue;
        }
        if t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') {
            flush(&mut cur, &mut out, &heading, start);
            let h = t.trim_start_matches('#').trim().to_string();
            out.push(Block { text: collapse(t), heading: heading.clone(), line: n });
            heading = Some(h);
            continue;
        }
        if cur.is_empty() {
            start = n;
        }
        cur.push(t);
    }
    flush(&mut cur, &mut out, &heading, start);
    out
}

fn words(s: &str) -> std::collections::HashSet<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(str::to_lowercase).collect()
}

/// The block a pin holds now: the same text, else the most similar block under the same heading, else anywhere when it is close.
pub fn find_block<'a>(pin: &DocPin, blocks: &'a [Block]) -> Option<&'a Block> {
    if let Some(b) = blocks.iter().find(|b| b.text == pin.block) {
        return Some(b);
    }
    let want = words(&pin.block);
    if want.is_empty() {
        return None;
    }
    let score = |b: &Block| {
        let have = words(&b.text);
        let shared = want.intersection(&have).count() as f64;
        shared / want.len().max(have.len()) as f64
    };
    let best = |list: Vec<&'a Block>, min: f64| list.into_iter().map(|b| (score(b), b)).filter(|(s, _)| *s >= min).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, b)| b);
    best(blocks.iter().filter(|b| b.heading == pin.heading).collect(), 0.45).or_else(|| best(blocks.iter().collect(), 0.7))
}

fn normalized(code: &str) -> String {
    let lines: Vec<&str> = code.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let pad = lines.iter().map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    lines.iter().map(|l| &l[l.floor_char_boundary(pad)..]).collect::<Vec<_>>().join("\n")
}

pub fn code_hash(code: &str) -> String {
    text_hash(&normalized(code))
}

fn slice(text: &str, start: u32, end: u32) -> String {
    text.lines().skip(start.saturating_sub(1) as usize).take((end.saturating_sub(start) + 1) as usize).take(MAX_CODE_LINES).collect::<Vec<_>>().join("\n")
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Where `name` is defined in `text`, as 1-based start and end lines: Python by indentation, others by braces.
pub fn find_symbol(text: &str, name: &str) -> Option<(u32, u32)> {
    if let Some((outer, inner)) = name.split_once('.').or_else(|| name.split_once("::")) {
        let (s, e) = find_symbol(text, outer)?;
        let part = slice(text, s, e);
        let (is, ie) = find_symbol(&part, inner)?;
        return Some((s + is - 1, s + ie - 1));
    }
    let lines: Vec<&str> = text.lines().collect();
    const BEFORE: &[&str] = &["def ", "async def ", "class ", "function ", "function* ", "async function ", "const ", "let ", "var ", "fn ", "struct ", "enum ", "trait ", "impl ", "type ", "interface ", "func ", "module ", "object "];
    let at = lines.iter().position(|l| {
        let t = l.trim_start();
        let t = ["export default ", "export ", "pub(crate) ", "pub ", "async ", "static ", "public ", "private ", "protected ", "override "].iter().fold(t, |t, p| t.strip_prefix(p).unwrap_or(t));
        BEFORE.iter().any(|b| {
            let Some(rest) = t.strip_prefix(b) else { return false };
            let rest = if *b == "func " && rest.starts_with('(') { rest.split_once(')').map(|(_, r)| r.trim_start()).unwrap_or(rest) } else { rest };
            rest.starts_with(name) && !rest[name.len()..].starts_with(is_ident)
        })
    })?;
    let start = at as u32 + 1;
    let first = lines[at];
    let python = first.trim_end().ends_with(':') && !first.contains('{');
    if python {
        let own = first.len() - first.trim_start().len();
        let mut end = at;
        for (i, l) in lines.iter().enumerate().skip(at + 1) {
            if l.trim().is_empty() {
                continue;
            }
            if l.len() - l.trim_start().len() <= own && !l.trim_start().starts_with(')') {
                break;
            }
            end = i;
        }
        return Some((start, end as u32 + 1));
    }
    let mut depth = 0i32;
    let mut opened = false;
    for (i, l) in lines.iter().enumerate().skip(at) {
        for c in l.chars() {
            if c == '{' {
                depth += 1;
                opened = true;
            } else if c == '}' {
                depth -= 1;
            }
        }
        if opened && depth <= 0 {
            return Some((start, i as u32 + 1));
        }
        if !opened && (l.trim_end().ends_with(';') || i > at + 3) {
            return Some((start, i as u32 + 1));
        }
    }
    Some((start, start))
}

/// Where the pinned code is now and whether it still reads the same.
pub fn locate(pin: &DocPin, code: &dyn Code) -> (PinState, Option<(String, u32, u32, String)>) {
    let check = |file: &str, text: &str, s: u32, e: u32, moved: bool| {
        let now = slice(text, s, e);
        let same = code_hash(&now) == pin.code_hash;
        let state = match (same, moved || s != pin.start) {
            (true, false) => PinState::Fresh,
            (true, true) => PinState::Moved,
            (false, _) => PinState::Changed,
        };
        (state, Some((file.to_string(), s, e, now)))
    };
    let own = code.read(&pin.file);
    if let Some(sym) = &pin.symbol {
        if let Some(text) = &own
            && let Some((s, e)) = find_symbol(text, sym)
        {
            return check(&pin.file, text, s, e, false);
        }
        let name = pin.file.rsplit('/').next().unwrap_or(&pin.file);
        let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        let mut list: Vec<&String> = code.files().iter().filter(|f| f.rsplit('/').next() == Some(name) && **f != pin.file).collect();
        list.extend(code.files().iter().filter(|f| f.ends_with(&format!(".{ext}")) && !ext.is_empty() && **f != pin.file).take(4000));
        for f in list {
            if let Some(text) = code.read(f)
                && let Some((s, e)) = find_symbol(&text, sym)
            {
                return check(f, &text, s, e, true);
            }
        }
        return (PinState::Missing, None);
    }
    let len = pin.end.saturating_sub(pin.start);
    let window = |text: &str| -> Option<(u32, u32)> {
        let total = text.lines().count() as u32;
        (1..=total.saturating_sub(len)).find(|s| code_hash(&slice(text, *s, s + len)) == pin.code_hash).map(|s| (s, s + len))
    };
    if let Some(text) = &own {
        if code_hash(&slice(text, pin.start, pin.end)) == pin.code_hash {
            return (PinState::Fresh, Some((pin.file.clone(), pin.start, pin.end, slice(text, pin.start, pin.end))));
        }
        if let Some((s, e)) = window(text) {
            return check(&pin.file, text, s, e, true);
        }
        return check(&pin.file, text, pin.start, pin.end, false);
    }
    let name = pin.file.rsplit('/').next().unwrap_or(&pin.file);
    for f in code.files().iter().filter(|f| f.rsplit('/').next() == Some(name)) {
        if let Some(text) = code.read(f)
            && let Some((s, e)) = window(&text)
        {
            return check(f, &text, s, e, true);
        }
    }
    (PinState::Missing, None)
}

/// A pin of `block` to `file` (a symbol in it, or lines), taken from the code as it is now.
pub fn pin(block: &Block, file: &str, symbol: Option<&str>, lines: Option<(u32, u32)>, code: &dyn Code) -> Option<DocPin> {
    let text = code.read(file)?;
    let (start, end) = match (symbol, lines) {
        (Some(s), _) => find_symbol(&text, s)?,
        (None, Some((s, e))) if s >= 1 && e >= s => (s, e.min(text.lines().count() as u32)),
        _ => return None,
    };
    let now = slice(&text, start, end);
    Some(DocPin { id: text_hash(&format!("{}|{file}|{}|{start}", block.text, symbol.unwrap_or(""))), block: block.text.clone(), heading: block.heading.clone(), file: file.to_string(), symbol: symbol.map(String::from), start, end, code_hash: code_hash(&now), code: now })
}

/// The pin's view now: where its block and code are, and the change when there is one.
pub fn view(pin: &DocPin, blocks: &[Block], code: &dyn Code) -> PinView {
    let (state, now) = locate(pin, code);
    let block = find_block(pin, blocks);
    let (now_file, now_start, now_end, after) = match now {
        Some((f, s, e, text)) => (Some(f), s, e, Some(text)),
        None => (None, 0, 0, None),
    };
    PinView {
        id: pin.id.clone(),
        block: block.map(|b| b.text.clone()).unwrap_or_else(|| pin.block.clone()),
        heading: pin.heading.clone(),
        file: pin.file.clone(),
        symbol: pin.symbol.clone(),
        start: pin.start,
        end: pin.end,
        state,
        now_file,
        now_start,
        now_end,
        before: (state == PinState::Changed).then(|| pin.code.clone()),
        after: after.filter(|_| state == PinState::Changed),
        line: block.map(|b| b.line).unwrap_or(0),
    }
}

/// Keeps pins following what people did: a paragraph edited since the code changed counts as checked again, and code found elsewhere moves the pin.
pub fn settle(pin: &mut DocPin, blocks: &[Block], code: &dyn Code) -> bool {
    let Some(block) = find_block(pin, blocks).cloned() else { return false };
    let (state, now) = locate(pin, code);
    let mut changed = false;
    if block.text != pin.block {
        pin.block = block.text.clone();
        changed = true;
        if state == PinState::Changed
            && let Some((f, s, e, text)) = &now
        {
            *pin = DocPin { file: f.clone(), start: *s, end: *e, code_hash: code_hash(text), code: text.clone(), ..pin.clone() };
        }
    }
    if state == PinState::Moved
        && let Some((f, s, e, _)) = now
    {
        pin.file = f;
        pin.start = s;
        pin.end = e;
        changed = true;
    }
    changed
}

/// Takes the code as it is now as what the paragraph describes.
pub fn keep(pin: &mut DocPin, code: &dyn Code) -> bool {
    let (_, now) = locate(pin, code);
    let Some((f, s, e, text)) = now else { return false };
    pin.file = f;
    pin.start = s;
    pin.end = e;
    pin.code_hash = code_hash(&text);
    pin.code = text;
    true
}

fn spans(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else { break };
        out.push(after[..close].trim().to_string());
        rest = &after[close + 1..];
    }
    out
}

/// A path with lines, as `src/a.ts:10-20` or `src/a.ts#L10-L20`.
fn path_lines(s: &str) -> Option<(String, u32, u32)> {
    let (path, rest) = s.split_once("#L").or_else(|| s.rsplit_once(':'))?;
    let rest = rest.replace("-L", "-");
    let (a, b) = rest.split_once('-').unwrap_or((&rest, &rest));
    let (a, b) = (a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?);
    (!path.contains(char::is_whitespace) && path.contains('.')).then(|| (path.to_string(), a, b.max(a)))
}

/// A file, and the symbol or lines in it, a block could be pinned to.
type Target = (String, Option<String>, Option<(u32, u32)>);

/// A known route a block names, as method and path, so `GET /orders/{id}` can be pinned to its handler.
pub struct Route<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub file: &'a str,
    pub line: u32,
}

fn handler_name(text: &str, line: u32) -> Option<String> {
    for l in text.lines().skip(line.saturating_sub(1) as usize).take(12) {
        let t = l.trim_start();
        for p in ["async def ", "def ", "async function ", "function "] {
            if let Some(r) = t.strip_prefix(p) {
                let name: String = r.chars().take_while(|c| is_ident(*c)).collect();
                if !name.is_empty() {
                    return Some(name);
                }
            }
        }
    }
    None
}

/// Pins the text suggests: a `path:lines` span, a symbol named next to a file that defines it, or a route with a known handler.
pub fn suggest(doc: &str, text: &str, existing: &[DocPin], routes: &[Route], code: &dyn Code, index: &crate::doc_index::RepoIndex) -> Vec<PinSuggestion> {
    let mut out: Vec<PinSuggestion> = Vec::new();
    let mut by_key: std::collections::HashMap<String, Vec<&Route>> = std::collections::HashMap::new();
    for r in routes {
        by_key.entry(crate::doc_index::route_key(r.path)).or_default().push(r);
    }
    let taken = |b: &Block| existing.iter().any(|p| find_block(p, std::slice::from_ref(b)).is_some());
    for b in blocks(text) {
        if taken(&b) || out.len() >= 40 {
            continue;
        }
        let sp = spans(&b.text);
        let mut files: Vec<String> = Vec::new();
        let mut found: Option<Target> = None;
        for s in &sp {
            if let Some((p, a, e)) = path_lines(s)
                && let Some((f, true)) = index.resolve(doc, &p)
            {
                found = Some((f, None, Some((a, e))));
                break;
            }
            if let Some((f, true)) = index.resolve(doc, s.split(['#', ':']).next().unwrap_or(s)) {
                if let Some((_, sym)) = s.split_once('#').or_else(|| s.split_once("::")).filter(|(_, sym)| !sym.is_empty() && !sym.starts_with('L')) {
                    found = Some((f, Some(sym.to_string()), None));
                    break;
                }
                files.push(f);
            }
        }
        if found.is_none() && !files.is_empty() {
            for s in &sp {
                let sym = s.trim_end_matches("()");
                if sym.len() < 3 || !sym.chars().all(|c| is_ident(c) || c == '.') || sym.contains('/') {
                    continue;
                }
                if let Some(f) = files.iter().find(|f| code.read(f).is_some_and(|t| find_symbol(&t, sym).is_some())) {
                    found = Some((f.clone(), Some(sym.to_string()), None));
                    break;
                }
            }
        }
        if found.is_none() {
            'spans: for s in &sp {
                let s = s.trim();
                let (m, p) = s.split_once(' ').unwrap_or(("", s));
                if !p.starts_with('/') {
                    continue;
                }
                for r in by_key.get(&crate::doc_index::route_key(p)).into_iter().flatten() {
                    if (m.is_empty() && p == r.path || !m.is_empty() && m.eq_ignore_ascii_case(r.method))
                        && let Some(text) = code.read(r.file)
                        && let Some(h) = handler_name(&text, r.line)
                    {
                        found = Some((r.file.to_string(), Some(h), None));
                        break 'spans;
                    }
                }
            }
        }
        let Some((file, symbol, lines)) = found else { continue };
        if let Some(p) = pin(&b, &file, symbol.as_deref(), lines, code)
            && !out.iter().any(|s| s.block == b.text)
        {
            out.push(PinSuggestion { id: p.id, block: b.text.clone(), heading: b.heading.clone(), file, symbol, start: p.start, end: p.end, line: b.line });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indentation_in_any_script_is_cut_between_characters() {
        assert_eq!(normalized("  let a = 1;\n\u{3000}let b = 2;"), "let a = 1;\n\u{3000}let b = 2;");
        assert_eq!(normalized("\u{a0}\u{a0}값 = 😀\n \u{3000}e\u{301}"), "값 = 😀\ne\u{301}");
    }

    struct Mem(Vec<(String, String)>, Vec<String>);

    impl Mem {
        fn new(files: &[(&str, &str)]) -> Self {
            Mem(files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect(), files.iter().map(|(p, _)| p.to_string()).collect())
        }
    }

    impl Code for Mem {
        fn read(&self, path: &str) -> Option<String> {
            self.0.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone())
        }
        fn files(&self) -> &[String] {
            &self.1
        }
    }

    const ROUTER: &str = "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"/{order_id}\")\ndef read_order(order_id: int) -> dict:\n    order = get(order_id)\n    return order\n\n\ndef other():\n    pass\n";

    #[test]
    fn finds_symbols_in_python_and_braces() {
        assert_eq!(find_symbol(ROUTER, "read_order"), Some((7, 9)));
        let ts = "import x;\n\nexport function total(items: Item[]) {\n  return items.reduce((s, i) => {\n    return s + i.price;\n  }, 0);\n}\n\nexport const tax = (n: number) => n * 0.2;\n";
        assert_eq!(find_symbol(ts, "total"), Some((3, 7)));
        assert_eq!(find_symbol(ts, "tax"), Some((9, 9)));
        let class = "class Cart:\n    def total(self):\n        return 1\n\n    def count(self):\n        return 2\n";
        assert_eq!(find_symbol(class, "Cart.count"), Some((5, 6)));
        assert_eq!(find_symbol(ts, "missing"), None);
    }

    #[test]
    fn pins_follow_moves_and_flag_changes() {
        let doc = "# Orders\n\nReading one order goes through `read_order` in `app/orders/router.py` and answers 404 when it's missing.\n";
        let code = Mem::new(&[("app/orders/router.py", ROUTER)]);
        let b = &blocks(doc)[1];
        let p = pin(b, "app/orders/router.py", Some("read_order"), None, &code).expect("pin");
        assert_eq!((p.start, p.end), (7, 9));
        assert_eq!(locate(&p, &code).0, PinState::Fresh);

        let moved = Mem::new(&[("app/orders/router.py", &format!("# a comment\n# another\n{ROUTER}"))]);
        assert_eq!(locate(&p, &moved).0, PinState::Moved, "same code, new lines");
        let renamed_file = Mem::new(&[("app/orders/routes.py", ROUTER)]);
        let (state, now) = locate(&p, &renamed_file);
        assert_eq!((state, now.map(|n| n.0)), (PinState::Moved, Some("app/orders/routes.py".to_string())), "found by symbol in another file");
        let changed = Mem::new(&[("app/orders/router.py", &ROUTER.replace("return order", "return order or {}"))]);
        let v = view(&p, &blocks(doc), &changed);
        assert_eq!(v.state, PinState::Changed);
        assert!(v.before.as_deref().is_some_and(|b| b.contains("return order")) && v.after.as_deref().is_some_and(|a| a.contains("order or {}")));
        assert_eq!(v.line, 3);
        assert_eq!(locate(&p, &Mem::new(&[("app/orders/router.py", "nothing here")])).0, PinState::Missing);

        let mut kept = p.clone();
        assert!(keep(&mut kept, &changed));
        assert_eq!(locate(&kept, &changed).0, PinState::Fresh, "still true takes the new code");
        let mut edited = p.clone();
        let rewritten = doc.replace("answers 404", "answers an empty order");
        assert!(settle(&mut edited, &blocks(&rewritten), &changed));
        assert_eq!(locate(&edited, &changed).0, PinState::Fresh, "a rewritten paragraph counts as checked");

        let lines = Mem::new(&[("cfg.py", "a = 1\nb = 2\nc = 3\nd = 4\n")]);
        let lp = pin(b, "cfg.py", None, Some((2, 3)), &lines).expect("lines");
        assert_eq!(locate(&lp, &Mem::new(&[("cfg.py", "z = 0\na = 1\nb = 2\nc = 3\nd = 4\n")])).0, PinState::Moved);
        assert_eq!(locate(&lp, &Mem::new(&[("cfg.py", "a = 1\nb = 5\nc = 3\nd = 4\n")])).0, PinState::Changed);
    }

    #[test]
    fn suggests_pins_from_code_references() {
        let code = Mem::new(&[("app/orders/router.py", ROUTER), ("app/config.py", "A = 1\nB = 2\nC = 3\n")]);
        let doc = "# Orders\n\nSee `read_order` in `app/orders/router.py`.\n\nLimits live in `app/config.py:2-3`.\n\n`GET /orders/{id}` returns one order.\n\nNothing to pin here.\n";
        let routes = [Route { method: "GET", path: "/orders/{order_id}", file: "app/orders/router.py", line: 6 }];
        let index = crate::doc_index::RepoIndex::new(code.files());
        let s = suggest("docs/orders.md", doc, &[], &routes, &code, &index);
        assert_eq!(s.iter().map(|x| (x.file.as_str(), x.symbol.as_deref(), x.start, x.end)).collect::<Vec<_>>(), vec![("app/orders/router.py", Some("read_order"), 7, 9), ("app/config.py", None, 2, 3), ("app/orders/router.py", Some("read_order"), 7, 9)]);
        let first = pin(&blocks(doc)[1], "app/orders/router.py", Some("read_order"), None, &code).expect("pin");
        assert_eq!(suggest("docs/orders.md", doc, &[first], &routes, &code, &index).len(), 2, "pinned blocks aren't suggested again");
    }
}
