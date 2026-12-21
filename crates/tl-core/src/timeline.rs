//! How a design version came to be: what the agent had written when, and the hand edits after it. Kept beside the design so it can be played back.

use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
const MAX_WRITES: usize = 400;
pub const MAX_STEPS: usize = 400;
pub const MAX_STEP_BYTES: usize = 512 * 1024;

/// One moment of a file being written: ms since the run began, the file's length in UTF-16 units, and how much of its start was the same as the moment before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Wrote(pub u32, pub u32, pub u32);

/// One hand edit as a splice of the HTML before it: at `at`, `cut` units go and `put` comes in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EditStep {
    pub t: u32,
    pub label: String,
    pub at: u32,
    pub cut: u32,
    pub put: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TimelineBy {
    Agent,
    Person,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Timeline {
    pub v: u32,
    pub by: TimelineBy,
    /// The version the edits started from; its own timeline plays first.
    #[serde(default)]
    pub base: Option<String>,
    pub ms: u32,
    #[serde(default)]
    pub writes: Vec<Wrote>,
    #[serde(default)]
    pub steps: Vec<EditStep>,
}

/// One option file as the agent has written it so far.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BuildFile {
    pub key: String,
    pub path: String,
    pub html: String,
}

/// The options of a design run in progress. `files` holds the ones that changed since the stamp that was asked for, and is left out when none did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BuildView {
    pub running: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub stamp: u64,
    pub files: Option<Vec<BuildFile>>,
}

impl Timeline {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// A timeline a client sent, cut down to what is worth keeping on disk.
    pub fn bounded(mut self) -> Self {
        self.v = VERSION;
        self.writes.truncate(MAX_WRITES);
        if self.steps.len() > MAX_STEPS {
            self.steps.drain(..self.steps.len() - MAX_STEPS);
        }
        let mut bytes = 0;
        let mut keep = self.steps.len();
        for (i, s) in self.steps.iter().enumerate().rev() {
            bytes += s.put.len() + s.label.len();
            if bytes > MAX_STEP_BYTES {
                break;
            }
            keep = i;
        }
        self.steps.drain(..keep);
        self
    }
}

/// `threadline/designs/x/v1/A.r2.html` → `threadline/designs/x/v1/A.r2.timeline.json`.
pub fn timeline_path(design: &str) -> String {
    format!("{}.timeline.json", design.strip_suffix(".html").unwrap_or(design))
}

fn units(text: &str) -> u32 {
    text.chars().map(|c| c.len_utf16() as u32).sum()
}

fn shared(a: &str, b: &str) -> u32 {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).map(|(c, _)| c.len_utf16() as u32).sum()
}

/// Follows one design file while an agent writes it.
#[derive(Default)]
pub struct Recorder {
    last: String,
    writes: Vec<Wrote>,
}

impl Recorder {
    /// What the file holds `t` ms in. Returns whether that differs from the last note.
    pub fn note(&mut self, t: u32, text: &str) -> bool {
        if text == self.last {
            return false;
        }
        let keep = if self.writes.is_empty() { 0 } else { shared(&self.last, text) };
        self.writes.push(Wrote(t, units(text), keep));
        self.last = text.to_string();
        if self.writes.len() > MAX_WRITES {
            self.thin();
        }
        true
    }

    pub fn text(&self) -> &str {
        &self.last
    }

    pub fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }

    /// Folds every other moment into the one after it; what stayed the same across both is the smaller of the two.
    fn thin(&mut self) {
        let mut out = Vec::with_capacity(self.writes.len() / 2 + 1);
        let mut pending: Option<Wrote> = None;
        for w in self.writes.drain(..) {
            match pending.take() {
                Some(p) => out.push(Wrote(w.0, w.1, w.2.min(p.2))),
                None => pending = Some(w),
            }
        }
        out.extend(pending);
        self.writes = out;
    }

    pub fn finish(self) -> Timeline {
        let ms = self.writes.last().map_or(0, |w| w.0);
        Timeline { v: VERSION, by: TimelineBy::Agent, base: None, ms, writes: self.writes, steps: Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_grows_is_recorded_as_appends() {
        let mut r = Recorder::default();
        assert!(r.note(100, "<h1>"));
        assert!(!r.note(150, "<h1>"), "the same text is not a new moment");
        assert!(r.note(300, "<h1>Hi</h1>"));
        assert!(r.note(450, "<h1>Hi</h1><p>가나</p>"));
        let t = r.finish();
        assert_eq!(t.writes, vec![Wrote(100, 4, 0), Wrote(300, 11, 4), Wrote(450, 20, 11)]);
        assert_eq!((t.ms, t.by, t.v), (450, TimelineBy::Agent, VERSION));
    }

    #[test]
    fn a_rewrite_keeps_only_what_stayed_the_same() {
        let mut r = Recorder::default();
        r.note(0, "<main><p>One</p><p>Two</p></main>");
        r.note(900, "<main><p>One</p><p>Three</p><p>Four</p></main>");
        let t = r.finish();
        assert_eq!(t.writes[1], Wrote(900, 46, 20), "everything up to the changed paragraph was kept");
    }

    #[test]
    fn lengths_count_utf16_units_so_they_match_the_app() {
        assert_eq!(units("a가😀"), 4);
        assert_eq!(shared("가😀b", "가😀c"), 3);
    }

    #[test]
    fn a_long_run_is_thinned_without_losing_a_rewrite() {
        let mut r = Recorder::default();
        let mut text = String::new();
        for i in 0..(MAX_WRITES as u32) {
            text.push('x');
            r.note(i, &text);
        }
        r.note(1000, "y");
        let t = r.finish();
        assert!(t.writes.len() <= MAX_WRITES / 2 + 1);
        let last = t.writes.last().expect("a last write");
        assert_eq!((last.0, last.1, last.2), (1000, 1, 0), "the rewrite still says nothing was kept");
        assert!(t.writes.windows(2).all(|w| w[0].0 <= w[1].0));
    }

    #[test]
    fn a_sent_timeline_is_cut_to_size_from_the_oldest_step() {
        let step = |n: u32| EditStep { t: n, label: "Moved".into(), at: 0, cut: 0, put: "x".repeat(4096) };
        let t = Timeline { v: 9, by: TimelineBy::Person, base: Some("a.html".into()), ms: 1, writes: Vec::new(), steps: (0..500).map(step).collect() }.bounded();
        assert_eq!(t.v, VERSION);
        assert!(t.steps.len() <= MAX_STEPS && t.steps.iter().map(|s| s.put.len()).sum::<usize>() <= MAX_STEP_BYTES);
        assert_eq!(t.steps.last().map(|s| s.t), Some(499), "the newest steps are the ones kept");
    }

    #[test]
    fn the_timeline_sits_beside_its_design() {
        assert_eq!(timeline_path("threadline/designs/cart/v1/A.html"), "threadline/designs/cart/v1/A.timeline.json");
        assert_eq!(timeline_path("threadline/designs/cart/v1/A.r2.html"), "threadline/designs/cart/v1/A.r2.timeline.json");
    }
}
