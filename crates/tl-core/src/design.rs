use serde::{Deserialize, Serialize};

/// Design options are drawn for a window this size; pins are CSS pixels inside it.
pub const FRAME_WIDTH: u32 = 1280;
pub const FRAME_HEIGHT: u32 = 800;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PinAuthor {
    Person,
    Agent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Pin {
    pub id: String,
    pub round: u32,
    pub key: String,
    pub x: u32,
    pub y: u32,
    pub text: String,
    pub by: PinAuthor,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VariantTarget {
    pub round: u32,
    pub key: String,
}

/// One change a person made to an option by hand in the design editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignEdit {
    /// In plain words: `Button text “Pay” → “Pay now”`.
    pub summary: String,
    /// A CSS selector that finds the element in the saved file.
    pub selector: String,
    /// What it was and what it is now, as CSS or HTML.
    pub before: String,
    pub after: String,
    /// The design token the new value comes from, when one was picked.
    #[serde(default)]
    pub token: Option<String>,
}

/// A pin the agent returns in a ```pins block; `key` may be left out when one option is being revised.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AgentPin {
    #[serde(default)]
    pub key: Option<String>,
    pub x: f64,
    pub y: f64,
    pub text: String,
}

pub fn pins_block(text: &str) -> Option<Vec<AgentPin>> {
    let mut list: Vec<AgentPin> = serde_json::from_str(crate::spec::fenced(text, "pins")?).ok()?;
    list.retain(|p| !p.text.trim().is_empty() && p.x.is_finite() && p.y.is_finite());
    list.truncate(9);
    Some(list)
}

pub fn clamp_point(x: f64, y: f64) -> (u32, u32) {
    (x.clamp(0.0, FRAME_WIDTH as f64).round() as u32, y.clamp(0.0, FRAME_HEIGHT as f64 * 4.0).round() as u32)
}

/// Where revision `n` (2 and up) of an option is written, next to the original.
pub fn revision_path(dir: &str, key: &str, revision: u32) -> String {
    format!("{dir}/{key}.r{revision}.html")
}

/// The option a message is about, when it names exactly one: "option B", "B안", "시안 B", "variant b".
pub fn aimed_variant(text: &str, keys: &[String]) -> Option<String> {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut found: Vec<String> = Vec::new();
    for key in keys {
        let k: Vec<char> = key.to_lowercase().chars().collect();
        if k.is_empty() {
            continue;
        }
        let mut i = 0;
        while i + k.len() <= chars.len() {
            if chars[i..i + k.len()] == k[..] {
                let before = chars[..i].iter().collect::<String>();
                let after = chars[i + k.len()..].iter().collect::<String>();
                let left_ok = i == 0 || !chars[i - 1].is_alphanumeric();
                let right_ok = after.chars().next().is_none_or(|c| !c.is_ascii_alphanumeric());
                let before_t = before.trim_end();
                let named = ["option", "variant", "시안", "옵션"].iter().any(|w| before_t.ends_with(w))
                    || ["안", "시안", " 시안", " 안"].iter().any(|w| after.starts_with(w));
                if left_ok && right_ok && named && !found.contains(key) {
                    found.push(key.clone());
                }
            }
            i += 1;
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

/// Unresolved pins, as one message for the agent.
pub fn pins_message(pins: &[Pin], titles: &[(String, String)]) -> String {
    let mut keys: Vec<&str> = pins.iter().map(|p| p.key.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut out = format!(
        "Please address these pinned comments on the designs. Each pin is at x, y in CSS pixels of the {FRAME_WIDTH}×{FRAME_HEIGHT} window the option is drawn for.\n"
    );
    for key in keys {
        let title = titles.iter().find(|(k, _)| k == key).map_or(key, |(_, t)| t.as_str());
        out.push_str(&format!("\nOption {key} ({title}):\n"));
        for (n, p) in pins.iter().filter(|p| p.key == key).enumerate() {
            out.push_str(&format!("{}. at ({}, {}): {}\n", n + 1, p.x, p.y, p.text.trim()));
        }
    }
    out.trim_end().to_string()
}

/// The first words of a hand-edits message; the chat folds messages that start with it.
pub const EDITS_PREFIX: &str = "Hand edits to design option ";

fn code(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.contains('`') { format!("`` {one} ``") } else { format!("`{one}`") }
}

/// Hand edits of one option, as one message for the agent. `built` says the code already exists and has to follow.
pub fn edits_message(key: &str, title: &str, path: &str, original: Option<&str>, edits: &[DesignEdit], built: bool) -> String {
    let mut out = format!("{EDITS_PREFIX}{key} ({title})\n\nI changed this option by hand in the design editor. The edited design is saved at `{path}`");
    match original {
        Some(o) if o != path => out.push_str(&format!("; the version before my edits is `{o}`.\n\n")),
        _ => out.push_str(".\n\n"),
    }
    let n = edits.len();
    let changes = if n == 1 { "this change".to_string() } else { format!("these {n} changes") };
    if built {
        out.push_str(&format!("Apply exactly {changes} to the code so the built screen matches the edited design. Use the named design token where one is given, and change nothing else.\n"));
    } else {
        out.push_str(&format!("Keep exactly {changes} in the next version of this option. Where the same element or pattern repeats, carry the change through so the option stays consistent, and change nothing else.\n"));
    }
    for (i, e) in edits.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n   - Element: {}\n   - Before: {}\n   - After: {}\n", i + 1, e.summary.trim(), code(&e.selector), code(&e.before), code(&e.after)));
        if let Some(token) = e.token.as_deref().filter(|t| !t.trim().is_empty()) {
            out.push_str(&format!("   - Token: {}\n", code(token)));
        }
    }
    out.trim_end().to_string()
}

pub const PINS_CONTRACT: &str = "If something in an option deserves my attention (a trade-off, a question, a part you weren't sure about), you may end your reply with at most 3 pins per option:\n```pins\n[{\"key\": \"A\", \"x\": 640, \"y\": 120, \"text\": \"<one short line>\"}]\n```\nx and y are CSS pixels in the 1280×800 window the option is drawn for, pointing at the part you mean.";

/// The largest image a design can start from.
pub const SOURCE_IMAGE_BYTES: u64 = 20 * 1024 * 1024;

/// The media type of an image a design can start from, by its file name.
pub fn image_mime(path: &str) -> Option<&'static str> {
    let ext = path.rsplit('.').next().filter(|e| *e != path)?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => return None,
    })
}

/// An agent that can take a design from an image.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ImageAgent {
    pub agent: String,
    pub label: String,
}

/// Whether a feature's agent can rebuild an image as a design, and who else could.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ImageReady {
    pub agent: String,
    pub label: String,
    pub installed: bool,
    pub sees_images: bool,
    /// Installed agents that read images, the feature's own first when it is one.
    pub able: Vec<ImageAgent>,
}

impl ImageReady {
    pub fn ready(&self) -> bool {
        self.installed && self.sees_images
    }

    /// `(agent, label, installed, sees images)` of the feature's agent and of every agent on this Mac.
    pub fn of(own: (&str, &str, bool, bool), all: &[(String, String, bool, bool)]) -> Self {
        let mut able: Vec<ImageAgent> = all.iter().filter(|(_, _, installed, sees)| *installed && *sees).map(|(agent, label, _, _)| ImageAgent { agent: agent.clone(), label: label.clone() }).collect();
        able.sort_by_key(|a| a.agent != own.0);
        Self { agent: own.0.into(), label: own.1.into(), installed: own.2, sees_images: own.3, able }
    }
}

/// What a round that started from an image is called when the person wrote nothing.
pub fn image_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    if stem.starts_with("paste-") || stem.starts_with("design-source-") || stem.is_empty() { "image".into() } else { stem.into() }
}

/// Design options the agent drew; they go with the feature but aren't the build's changes.
pub fn is_draft(path: &str) -> bool {
    path.starts_with("threadline/designs/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_images_start_a_design() {
        assert_eq!(image_mime("/tmp/Login.PNG"), Some("image/png"));
        assert_eq!(image_mime("sketch.jpeg"), Some("image/jpeg"));
        assert_eq!(image_mime("a.b/export.webp"), Some("image/webp"));
        assert_eq!(image_mime("notes.pdf"), None);
        assert_eq!(image_mime("png"), None, "a name with no extension is not an image");
    }

    #[test]
    fn a_pasted_image_has_no_name_of_its_own() {
        assert_eq!(image_name("/r/.threadline/attachments/SHOP-1/paste-1700.png"), "image");
        assert_eq!(image_name("/Users/me/Desktop/Checkout sketch.jpg"), "Checkout sketch");
    }

    #[test]
    fn the_agents_that_read_images_are_offered_own_first() {
        let all = vec![("aider".to_string(), "Aider".to_string(), true, false), ("claude_code".to_string(), "Claude Code".to_string(), true, true), ("codex".to_string(), "Codex".to_string(), true, true), ("gemini".to_string(), "Gemini CLI".to_string(), false, true)];
        let blind = ImageReady::of(("aider", "Aider", true, false), &all);
        assert!(!blind.ready());
        assert_eq!(blind.able.iter().map(|a| a.agent.as_str()).collect::<Vec<_>>(), ["claude_code", "codex"], "not installed and blind agents are left out");
        let own = ImageReady::of(("codex", "Codex", true, true), &all);
        assert!(own.ready());
        assert_eq!(own.able[0].agent, "codex");
        let none = ImageReady::of(("claude_code", "Claude Code", false, true), &[]);
        assert!(!none.ready() && none.able.is_empty());
    }

    fn keys() -> Vec<String> {
        ["A", "B", "C"].iter().map(|k| (*k).to_string()).collect()
    }

    #[test]
    fn finds_the_option_a_message_is_about() {
        assert_eq!(aimed_variant("Make option B's header sticky", &keys()).as_deref(), Some("B"));
        assert_eq!(aimed_variant("variant c: bigger buttons", &keys()).as_deref(), Some("C"));
        assert_eq!(aimed_variant("B안 헤더를 고정해 주세요", &keys()).as_deref(), Some("B"));
        assert_eq!(aimed_variant("시안 A 색을 차분하게", &keys()).as_deref(), Some("A"));
        assert_eq!(aimed_variant("A 시안 버튼 키워 주세요", &keys()).as_deref(), Some("A"));
        assert_eq!(aimed_variant("Combine option A and option B", &keys()), None, "two options means a new round");
        assert_eq!(aimed_variant("Add a search bar", &keys()), None);
        assert_eq!(aimed_variant("A bit calmer please", &keys()), None, "the article a is not an option");
        assert_eq!(aimed_variant("Design a calmer header", &keys()), None);
    }

    #[test]
    fn reads_agent_pins_and_hides_them() {
        let reply = "Done.\n```pins\n[{\"key\":\"A\",\"x\":2000,\"y\":40.4,\"text\":\"Is two columns ok?\"},{\"x\":1,\"y\":1,\"text\":\" \"}]\n```";
        let pins = pins_block(reply).expect("parses");
        assert_eq!(pins.len(), 1);
        assert_eq!(clamp_point(pins[0].x, pins[0].y), (1280, 40));
        assert_eq!(crate::spec::without_blocks(reply), "Done.");
        assert!(pins_block("no pins").is_none());
    }

    #[test]
    fn pins_become_one_message_grouped_by_option() {
        let pin = |id: &str, key: &str, text: &str| Pin { id: id.into(), round: 1, key: key.into(), x: 10, y: 20, text: text.into(), by: PinAuthor::Person };
        let msg = pins_message(&[pin("p1", "B", "Sticky header"), pin("p2", "A", "Bigger"), pin("p3", "B", "Less gray")], &[("B".into(), "B · Cards".into())]);
        assert!(msg.contains("Option A (A):\n1. at (10, 20): Bigger"));
        assert!(msg.contains("Option B (B · Cards):\n1. at (10, 20): Sticky header\n2. at (10, 20): Less gray"));
        assert_eq!(revision_path("threadline/designs/x/v1", "B", 2), "threadline/designs/x/v1/B.r2.html");
        assert!(is_draft("threadline/designs/x/v1/A.html") && !is_draft("src/designs/a.ts"));
    }

    #[test]
    fn hand_edits_become_one_precise_message() {
        let edit = |summary: &str, before: &str, after: &str, token: Option<&str>| DesignEdit { summary: summary.into(), selector: "main > aside.card > a.btn".into(), before: before.into(), after: after.into(), token: token.map(Into::into) };
        let edits = [edit("Button text “Pay” → “Pay now”", "Pay", "Pay now", None), edit("Button padding 16px → 24px (space-5)", "padding: 16px", "padding: var(--space-5,\n 24px)", Some("--space-5"))];
        let msg = edits_message("B", "B · Calendar", "threadline/designs/x/v1/B.r2.html", Some("threadline/designs/x/v1/B.html"), &edits, true);
        assert!(msg.starts_with("Hand edits to design option B (B · Calendar)\n"));
        assert!(msg.contains("saved at `threadline/designs/x/v1/B.r2.html`; the version before my edits is `threadline/designs/x/v1/B.html`."));
        assert!(msg.contains("Apply exactly these 2 changes to the code"));
        assert!(msg.contains("1. Button text “Pay” → “Pay now”\n   - Element: `main > aside.card > a.btn`\n   - Before: `Pay`\n   - After: `Pay now`\n\n2."));
        assert!(msg.ends_with("   - After: `padding: var(--space-5, 24px)`\n   - Token: `--space-5`"));
        let design = edits_message("A", "A", "p.html", Some("p.html"), &edits[..1], false);
        assert!(design.contains("saved at `p.html`.\n\nKeep exactly this change in the next version of this option."));
    }
}
