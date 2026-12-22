//! Files Claude Code is writing, read from the tool call's input while it still streams, so a file can be shown before it is on disk.

use serde_json::Value;
use std::collections::HashMap;
use tl_core::ports::AgentEvent;

/// How much more of a file has to arrive before it is reported again.
const STEP: usize = 96;

struct Open {
    json: String,
    told: usize,
}

/// A line that is a piece of a message still being written, parsed.
pub fn partial(line: &str) -> Option<Value> {
    if !line.contains("stream_event") {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    (v.get("type").and_then(Value::as_str) == Some("stream_event")).then_some(v)
}

/// Follows the `stream_event` lines of one run.
#[derive(Default)]
pub struct Drafts {
    open: HashMap<u64, Open>,
}

impl Drafts {
    /// The file a piece adds to, as far as it has come.
    pub fn read(&mut self, v: &Value) -> Option<AgentEvent> {
        if v.get("parent_tool_use_id").is_some_and(|p| !p.is_null()) {
            return None;
        }
        let event = v.get("event")?;
        let index = event.get("index").and_then(Value::as_u64);
        match event.get("type").and_then(Value::as_str)? {
            "message_start" => {
                self.open.clear();
                None
            }
            "content_block_start" => {
                let block = event.get("content_block")?;
                if block.get("type").and_then(Value::as_str) == Some("tool_use") && block.get("name").and_then(Value::as_str) == Some("Write") {
                    self.open.insert(index?, Open { json: String::new(), told: 0 });
                }
                None
            }
            "content_block_delta" => {
                let piece = event.pointer("/delta/partial_json").and_then(Value::as_str)?;
                let open = self.open.get_mut(&index?)?;
                open.json.push_str(piece);
                if open.json.len() < open.told + STEP {
                    return None;
                }
                open.told = open.json.len();
                draft(&open.json)
            }
            "content_block_stop" => draft(&self.open.remove(&index?)?.json),
            _ => None,
        }
    }
}

fn draft(json: &str) -> Option<AgentEvent> {
    let path = partial_string(json, "file_path")?;
    let text = partial_string(json, "content")?;
    Some(AgentEvent::Draft { path, text })
}

/// A JSON string that may stop anywhere: what has been written of it, where it ends in `src`, and whether it was closed.
fn string_at(src: &str, from: usize) -> (String, usize, bool) {
    let mut out = String::new();
    let mut chars = src[from..].char_indices().peekable();
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return (out, from + i + 1, true),
            '\\' => {
                let Some((j, e)) = chars.next() else { break };
                match e {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => {
                        let at = from + j + 1;
                        let Some(first) = src.get(at..at + 4).and_then(hex) else { break };
                        let mut skip = 4;
                        let code = if (0xD800..0xDC00).contains(&first) {
                            // Half of a pair: the other half has to be there too.
                            let Some(second) = src.get(at + 4..at + 10).filter(|s| s.starts_with("\\u")).and_then(|s| hex(&s[2..])) else { break };
                            skip = 10;
                            0x10000 + ((first - 0xD800) << 10) + (second.wrapping_sub(0xDC00) & 0x3FF)
                        } else {
                            first
                        };
                        out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        for _ in 0..skip {
                            chars.next();
                        }
                    }
                    other => out.push(other),
                }
            }
            c => out.push(c),
        }
    }
    (out, src.len(), false)
}

/// The value of a string field at the top of a JSON object that is still being written, as far as it has come. `None` until its opening quote is there.
pub fn partial_string(json: &str, key: &str) -> Option<String> {
    let bytes = json.as_bytes();
    let skip = |mut i: usize| {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        i
    };
    let mut i = skip(0);
    if bytes.get(i) != Some(&b'{') {
        return None;
    }
    i += 1;
    loop {
        i = skip(i);
        if bytes.get(i) != Some(&b'"') {
            return None;
        }
        let (name, after, closed) = string_at(json, i + 1);
        if !closed {
            return None;
        }
        i = skip(after);
        if bytes.get(i) != Some(&b':') {
            return None;
        }
        i = skip(i + 1);
        match bytes.get(i)? {
            b'"' => {
                let (value, after, closed) = string_at(json, i + 1);
                if name == key {
                    return Some(value);
                }
                if !closed {
                    return None;
                }
                i = after;
            }
            _ => {
                // A value that isn't a string: step over it, minding what it nests.
                let mut depth = 0usize;
                loop {
                    match bytes.get(i)? {
                        b'"' => {
                            let (_, after, closed) = string_at(json, i + 1);
                            if !closed {
                                return None;
                            }
                            i = after;
                            continue;
                        }
                        b'{' | b'[' => depth += 1,
                        b'}' | b']' if depth == 0 => return None,
                        b'}' | b']' => depth -= 1,
                        b',' if depth == 0 => break,
                        _ => {}
                    }
                    i += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_read_as_far_as_it_has_been_written() {
        let whole = r#"{"file_path":"/w/threadline/designs/cart/v1/A.html","content":"<h1 class=\"t\">Pay \u00a9 \ud83d\ude00</h1>\n<p>Total</p>"}"#;
        assert_eq!(partial_string(whole, "content").as_deref(), Some("<h1 class=\"t\">Pay © 😀</h1>\n<p>Total</p>"));
        assert_eq!(partial_string(whole, "file_path").as_deref(), Some("/w/threadline/designs/cart/v1/A.html"));
        let mut last = 0;
        for n in 0..=whole.len() {
            if !whole.is_char_boundary(n) {
                continue;
            }
            let got = partial_string(&whole[..n], "content");
            let Some(text) = got else { continue };
            assert!("<h1 class=\"t\">Pay © 😀</h1>\n<p>Total</p>".starts_with(&text), "cut at {n}: {text:?}");
            assert!(text.len() >= last, "the text never shrinks");
            last = text.len();
        }
        assert!(partial_string(r#"{"file_path":"/w/a.ht"#, "content").is_none());
        assert_eq!(partial_string(r#"{"n":[1,{"a":"}"}],"content":"x"#, "content").as_deref(), Some("x"));
        assert!(partial_string("[1]", "content").is_none());
    }

    fn fed(drafts: &mut Drafts, line: &str) -> Option<AgentEvent> {
        partial(line).and_then(|v| drafts.read(&v))
    }

    fn event(body: &str) -> String {
        format!(r#"{{"type":"stream_event","event":{body},"session_id":"s","parent_tool_use_id":null}}"#)
    }

    #[test]
    fn a_write_is_reported_while_its_input_streams() {
        let mut drafts = Drafts::default();
        assert!(fed(&mut drafts, r#"{"type":"assistant","message":{"content":[]}}"#).is_none());
        assert!(fed(&mut drafts, &event(r#"{"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"t","name":"Write","input":{}}}"#)).is_none());
        let content = "<main>".to_string() + &"<p>row</p>".repeat(40) + "</main>";
        let json = format!(r#"{{"file_path":"/w/A.html","content":{}}}"#, serde_json::Value::String(content));
        let mut seen: Vec<String> = Vec::new();
        for piece in json.as_bytes().chunks(30) {
            let delta = serde_json::json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "input_json_delta", "partial_json": String::from_utf8_lossy(piece) } }).to_string();
            if let Some(AgentEvent::Draft { path, text }) = fed(&mut drafts, &event(&delta)) {
                assert_eq!(path, "/w/A.html");
                seen.push(text);
            }
        }
        assert!(seen.len() >= 3, "it was reported {} times", seen.len());
        assert!(seen.windows(2).all(|w| w[1].starts_with(&w[0]) && w[1].len() > w[0].len()));
        match fed(&mut drafts, &event(r#"{"type":"content_block_stop","index":1}"#)) {
            Some(AgentEvent::Draft { text, .. }) => assert!(text.ends_with("</main>")),
            other => panic!("the end of the block reports the whole file, got {other:?}"),
        }
    }

    #[test]
    fn a_file_whose_path_comes_last_is_reported_once_it_is_known() {
        let mut drafts = Drafts::default();
        fed(&mut drafts, &event(r#"{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"Write","input":{}}}"#));
        let json = format!(r#"{{"content":"{}","file_path":"/w/B.html"}}"#, "x".repeat(400));
        let delta = serde_json::json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "input_json_delta", "partial_json": &json[..300] } }).to_string();
        assert!(fed(&mut drafts, &event(&delta)).is_none(), "nothing says which file this is yet");
        let rest = serde_json::json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "input_json_delta", "partial_json": &json[300..] } }).to_string();
        assert!(matches!(fed(&mut drafts, &event(&rest)), Some(AgentEvent::Draft { path, .. }) if path == "/w/B.html"));
    }

    #[test]
    fn only_partial_messages_are_taken_out_of_the_stream() {
        assert!(partial(&event(r#"{"type":"content_block_stop","index":1}"#)).is_some());
        assert!(partial(r#"{ "event": {"type": "content_block_stop", "index": 1}, "type": "stream_event" }"#).is_some(), "whatever order and spacing the keys come in");
        assert!(partial(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"it mentions a stream_event"}]}}"#).is_none());
        assert!(partial(r#"{"type":"result","result":"done"}"#).is_none());
    }

    #[test]
    fn other_tools_and_helpers_are_left_alone() {
        let mut drafts = Drafts::default();
        fed(&mut drafts, &event(r#"{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"Bash","input":{}}}"#));
        let delta = r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"file_path\":\"/w/A.html\",\"content\":\"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\"}"}}"#;
        assert!(fed(&mut drafts, &event(delta)).is_none());
        let helper = r#"{"type":"stream_event","event":{"type":"content_block_start","index":2,"content_block":{"type":"tool_use","name":"Write","input":{}}},"parent_tool_use_id":"toolu_1"}"#;
        assert!(fed(&mut drafts, helper).is_none());
        assert!(fed(&mut drafts, &event(&delta.replace("\"index\":0", "\"index\":2"))).is_none());
    }
}
