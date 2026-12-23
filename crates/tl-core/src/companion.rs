//! The phone companion: a paired phone reads and answers features over the local network.
use crate::event::EventKind;
use crate::automation::{RunOutcome, SkipReason};
use crate::event::ShipMethod;
use crate::say::Say;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

pub const DEFAULT_PORT: u16 = 7463;
/// A pairing code is good for this long, and for one phone.
pub const CODE_TTL_MS: i64 = 10 * 60 * 1000;
/// Wrong codes in a row before the current code is thrown away.
pub const CODE_TRIES: u32 = 5;
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CompanionPrefs {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_port")]
    pub port: u16,
    /// Replies from a phone run with the same command permission as the Mac's composer.
    #[serde(default = "yes")]
    pub allow_commands: bool,
    /// Same switch as the Mac's notifications; off sends nothing to phones.
    #[serde(default = "yes")]
    pub notify: bool,
    /// Phones on the same Tailscale network may connect too; off keeps it to the local network.
    #[serde(default)]
    pub tunnel: bool,
    /// `repo#FEAT-n` keys muted on the Mac.
    #[serde(default)]
    pub muted: Vec<String>,
}

fn default_port() -> u16 {
    DEFAULT_PORT
}

fn yes() -> bool {
    true
}

impl Default for CompanionPrefs {
    fn default() -> Self {
        Self { enabled: false, port: DEFAULT_PORT, allow_commands: true, notify: true, tunnel: false, muted: Vec::new() }
    }
}

impl CompanionPrefs {
    pub fn is_muted(&self, repo: &str, feature: &str) -> bool {
        self.muted.iter().any(|k| *k == format!("{repo}#{feature}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AddressKind {
    Lan,
    Tailscale,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CompanionAddress {
    pub kind: AddressKind,
    pub host: String,
}

/// Which network an address is on; anything else (public, loopback) isn't offered to phones.
pub fn address_kind(ip: IpAddr) -> Option<AddressKind> {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            if a == 100 && (64..128).contains(&b) {
                Some(AddressKind::Tailscale)
            } else if v4.is_private() || v4.is_link_local() {
                Some(AddressKind::Lan)
            } else {
                None
            }
        }
        IpAddr::V6(_) => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub paired_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seen_ms: i64,
    /// The phone turned on notifications.
    pub push: bool,
}

/// Tailscale on this Mac: the name a phone on the same tailnet can reach.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TailnetInfo {
    pub name: String,
    /// The command that gives the name a real certificate through `tailscale serve`.
    pub serve: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CompanionView {
    pub prefs: CompanionPrefs,
    pub running: bool,
    pub error: Option<String>,
    pub addresses: Vec<CompanionAddress>,
    pub devices: Vec<DeviceView>,
    /// SHA-256 of this Mac's certificate authority, as the phone sees it when installing it.
    pub fingerprint: String,
    pub tailnet: Option<TailnetInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PairCode {
    pub code: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub expires_ms: i64,
    /// Opens the companion with the code filled in.
    pub url: String,
    /// Plain-http page that installs this Mac's certificate on the phone; empty through `tailscale serve`, whose certificate phones already trust.
    pub setup_url: String,
    pub qr_svg: String,
    pub setup_qr_svg: String,
}

/// Eight characters from bytes of randomness, without look-alikes (0/O, 1/I).
pub fn make_code(random: &[u8]) -> String {
    random.iter().take(8).map(|b| CODE_ALPHABET[*b as usize % CODE_ALPHABET.len()] as char).collect()
}

/// `abcd-efgh`, `ABCD EFGH` and `abcdefgh` are the same code.
pub fn normalize_code(input: &str) -> String {
    input.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

pub fn show_code(code: &str) -> String {
    if code.len() == 8 && code.is_ascii() { format!("{}-{}", &code[..4], &code[4..]) } else { code.to_string() }
}

/// A name for a newly paired phone, from its browser.
pub fn device_name(user_agent: &str) -> String {
    let ua = user_agent.to_ascii_lowercase();
    let name = if ua.contains("iphone") {
        "iPhone"
    } else if ua.contains("ipad") {
        "iPad"
    } else if ua.contains("android") {
        "Android"
    } else if ua.contains("macintosh") {
        "Mac"
    } else {
        "Browser"
    };
    name.to_string()
}

/// The notification for a thread event, the same moments the Mac notifies about. The phone writes it in its own language.
pub fn push_say(kind: &EventKind) -> Option<Say> {
    Some(match kind {
        EventKind::RunFinished { ok: true, .. } => Say::new("run_done"),
        EventKind::RunFinished { ok: false, .. } => Say::new("run_failed"),
        EventKind::AgentAsked { question, .. } => Say::new("asked").with("question", question),
        EventKind::ToolRefused { tool, target, .. } => Say::new("blocked").with("what", if target.is_empty() { tool } else { target }),
        EventKind::SpecQuestions { questions } if !questions.is_empty() => Say::new("spec_questions").with("n", questions.len()),
        EventKind::DesignRoundFinished { variants, .. } if variants.is_empty() => Say::new("no_designs"),
        EventKind::DesignRoundFinished { variants, .. } => Say::new("designs_ready").with("n", variants.len()),
        EventKind::ChecksFinished { ok: true, .. } => Say::new("checks_passed"),
        EventKind::ChecksFinished { ok: false, .. } => Say::new("checks_failed"),
        EventKind::Shipped { method: ShipMethod::Merge, target, .. } => Say::new("merged").with("target", target),
        EventKind::Shipped { .. } => Say::new("pr_opened"),
        EventKind::DocsDrafted { ok: true, changes, .. } if !changes.is_empty() => Say::new("docs_ready"),
        EventKind::ScreenRunFinished { passed: false, name, .. } => Say::new("screen_failed").with("name", name),
        EventKind::PrChecks { failing, .. } if !failing.is_empty() => Say::new("ci_failed").with("names", failing.join(", ")),
        EventKind::PrMerged { .. } => Say::new("pr_merged"),
        EventKind::PrClosed { .. } => Say::new("pr_closed"),
        _ => return None,
    })
}

/// The notification for an automation run, the same ones the Mac shows.
pub fn automation_say(outcome: &RunOutcome) -> Option<Say> {
    Some(match outcome {
        RunOutcome::NeedsYou { checks_failed: true } => Say::new("auto_checks_failed"),
        RunOutcome::NeedsYou { checks_failed: false } => Say::new("auto_question"),
        RunOutcome::Done { pr: Some(url), .. } => match url.rsplit('/').next().filter(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()) {
            Some(n) => Say::new("auto_pr_number").with("n", n),
            None => Say::new("auto_pr"),
        },
        RunOutcome::Done { files: 0, .. } => Say::new("auto_nothing"),
        RunOutcome::Done { files, .. } => Say::new("auto_files").with("n", files),
        RunOutcome::Failed { reason } => Say::new("auto_failed").with("reason", reason.lines().next().unwrap_or("").chars().take(120).collect::<String>()),
        RunOutcome::Skipped { reason: SkipReason::Missed } => Say::new("auto_missed"),
        RunOutcome::Skipped { reason: SkipReason::Limit } => Say::new("auto_near_limit"),
        RunOutcome::Skipped { reason: SkipReason::StillRunning } => Say::new("auto_still_running"),
        RunOutcome::Waiting { .. } | RunOutcome::Running | RunOutcome::Checking => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_that_is_not_plain_letters_is_shown_as_it_is() {
        assert_eq!(show_code("ABCD2345"), "ABCD-2345");
        for odd in ["가가ab", "😀😀", "e\u{301}e\u{301}ab", "ab가cde"] {
            assert_eq!(show_code(odd), odd);
        }
    }
    use crate::{FeatureId, RunId};

    #[test]
    fn codes_read_the_same_however_typed() {
        let code = make_code(&[0, 1, 2, 3, 30, 31, 32, 255]);
        assert_eq!(code.len(), 8);
        assert!(!code.contains('0') && !code.contains('O') && !code.contains('1') && !code.contains('I'));
        assert_eq!(normalize_code(&show_code(&code).to_lowercase()), code);
        assert_eq!(normalize_code(" abcd efgh "), "ABCDEFGH");
    }

    #[test]
    fn only_private_networks_are_offered() {
        let kind = |s: &str| address_kind(s.parse().expect("ip"));
        assert_eq!(kind("192.168.0.12"), Some(AddressKind::Lan));
        assert_eq!(kind("10.1.2.3"), Some(AddressKind::Lan));
        assert_eq!(kind("100.101.5.6"), Some(AddressKind::Tailscale));
        assert_eq!(kind("100.20.5.6"), None);
        assert_eq!(kind("8.8.8.8"), None);
        assert_eq!(kind("127.0.0.1"), None);
    }

    #[test]
    fn mutes_follow_the_mac() {
        let prefs = CompanionPrefs { muted: vec!["/r#FEAT-2".into()], ..Default::default() };
        assert!(prefs.is_muted("/r", "FEAT-2"));
        assert!(!prefs.is_muted("/r", "FEAT-3"));
        let old: CompanionPrefs = serde_json::from_str("{}").expect("defaults");
        assert!(old.allow_commands && old.notify && !old.enabled);
    }

    #[test]
    fn notifies_on_the_moments_that_need_you() {
        let run = RunId::new(&FeatureId::from_number(1), 1);
        assert_eq!(push_say(&EventKind::RunFinished { run_id: run.clone(), ok: true, summary: None, duration_ms: 1, cost_usd: None }), Some(Say::new("run_done")));
        assert_eq!(push_say(&EventKind::ToolRefused { run_id: run.clone(), tool: "Bash".into(), target: "npm i".into(), rule: "Bash(npm i)".into() }), Some(Say::new("blocked").with("what", "npm i")));
        assert_eq!(push_say(&EventKind::ToolRefused { run_id: run.clone(), tool: "WebFetch".into(), target: String::new(), rule: "WebFetch".into() }), Some(Say::new("blocked").with("what", "WebFetch")));
        assert_eq!(push_say(&EventKind::AgentText { run_id: run, text: "hi".into() }), None);
        assert_eq!(push_say(&EventKind::PrClosed { url: "u".into() }), Some(Say::new("pr_closed")));
        assert_eq!(automation_say(&RunOutcome::Done { pr: Some("https://github.com/o/r/pull/42".into()), files: 3 }), Some(Say::new("auto_pr_number").with("n", "42")));
        assert_eq!(automation_say(&RunOutcome::Done { pr: None, files: 0 }), Some(Say::new("auto_nothing")));
        assert_eq!(automation_say(&RunOutcome::Running), None);
        assert_eq!(device_name("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)"), "iPhone");
    }
}
