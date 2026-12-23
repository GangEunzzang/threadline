//! Pings when a feature starts waiting on you: what to send, where, and when to stay quiet.
use crate::event::EventKind;
use crate::feature::FeatureView;
use crate::stage::StageStatus;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PingKind {
    Question,
    Spec,
    Design,
    Failed,
    Ship,
}

impl PingKind {
    pub const ALL: [PingKind; 5] = [PingKind::Question, PingKind::Spec, PingKind::Design, PingKind::Failed, PingKind::Ship];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct QuietHours {
    /// Minutes after local midnight.
    pub from: u16,
    pub to: u16,
}

impl QuietHours {
    pub fn covers(&self, minute: u16) -> bool {
        match self.from.cmp(&self.to) {
            std::cmp::Ordering::Equal => false,
            std::cmp::Ordering::Less => minute >= self.from && minute < self.to,
            std::cmp::Ordering::Greater => minute >= self.from || minute < self.to,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SlackVia {
    #[default]
    Webhook,
    /// Threadline's Slack bot from Settings → Bots, posting in `slack_channel`.
    Bot,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PingPrefs {
    /// A macOS notification when no Threadline window is open; with a window open the app notifies itself.
    #[serde(default = "yes")]
    pub mac: bool,
    #[serde(default)]
    pub discord: bool,
    #[serde(default)]
    pub slack: bool,
    #[serde(default)]
    pub slack_via: SlackVia,
    #[serde(default)]
    pub slack_channel: String,
    /// Kinds that are off; everything else pings.
    #[serde(default)]
    pub off: Vec<PingKind>,
    #[serde(default)]
    pub quiet: Option<QuietHours>,
    /// Pings within this many seconds of the first go out as one message.
    #[serde(default = "default_debounce")]
    pub debounce_secs: u32,
    /// A daily brief at this many minutes after local midnight, to the same places.
    #[serde(default)]
    pub brief_at: Option<u16>,
    /// Nothing is sent until this time, like quiet hours you start by hand.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub paused_until_ms: Option<i64>,
}

fn yes() -> bool {
    true
}

fn default_debounce() -> u32 {
    20
}

impl Default for PingPrefs {
    fn default() -> Self {
        Self { mac: true, discord: false, slack: false, slack_via: SlackVia::Webhook, slack_channel: String::new(), off: Vec::new(), quiet: None, debounce_secs: default_debounce(), brief_at: None, paused_until_ms: None }
    }
}

impl PingPrefs {
    pub fn wants(&self, kind: PingKind) -> bool {
        !self.off.contains(&kind)
    }

    pub fn quiet_at(&self, minute: u16) -> bool {
        self.quiet.is_some_and(|q| q.covers(minute))
    }

    pub fn paused_at(&self, now_ms: i64) -> bool {
        self.paused_until_ms.is_some_and(|until| now_ms < until)
    }

    pub fn normalized(mut self) -> Self {
        self.off.sort();
        self.off.dedup();
        self.debounce_secs = self.debounce_secs.min(600);
        self.slack_channel = self.slack_channel.trim().to_string();
        self.brief_at = self.brief_at.map(|m| m % (24 * 60));
        if let Some(q) = &mut self.quiet {
            q.from %= 24 * 60;
            q.to %= 24 * 60;
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PingTarget {
    Mac,
    Discord,
    Slack,
}

/// What Settings shows. Webhook addresses never leave the keychain; only whether one is saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PingView {
    pub prefs: PingPrefs,
    pub discord_hook: bool,
    pub slack_hook: bool,
    /// Threadline's Slack bot has its tokens, so it can post for you.
    pub slack_bot: bool,
    pub last: Option<PingSent>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PingSent {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub count: u32,
    /// Where it went, and the error of each place that refused it.
    pub delivered: Vec<PingTarget>,
    pub failed: Vec<PingFailure>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PingFailure {
    pub target: PingTarget,
    pub error: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ping {
    pub repo: String,
    pub repo_name: String,
    pub feature: String,
    pub title: String,
    pub kind: PingKind,
    pub need: String,
    pub link: String,
}

/// Why the feature waits on you now, from its first stage that wants attention. Only the moments worth a ping count.
pub fn waiting_on_you(view: &FeatureView) -> Option<(PingKind, String, String)> {
    let stage = view.stages.iter().find(|s| s.status.wants_attention())?;
    let kind = if stage.status == StageStatus::Failed {
        PingKind::Failed
    } else {
        match stage.say.code.as_str() {
            // Threadline ended the run, or nobody recorded why: worth a ping, in the stage's own neutral words. One you stopped is not.
            "limit_hit" | "build_interrupted" | "build_ended" => PingKind::Failed,
            "spec_questions" | "build_asked" | "build_gate" | "build_permission" | "build_computer" => PingKind::Question,
            "spec_draft" => PingKind::Spec,
            "design_pick" => PingKind::Design,
            "ship_ready" | "ship_unmet" => PingKind::Ship,
            _ => return None,
        }
    };
    Some((kind, stage.say.code.clone(), stage.note.clone()))
}

/// Events that can put a feature in front of you on their own. What you did yourself never pings you.
pub fn can_ping(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::RunFinished { end: None | Some(crate::event::RunEnd::Finished | crate::event::RunEnd::Failed | crate::event::RunEnd::Interrupted | crate::event::RunEnd::Unknown), .. }
            | EventKind::RunPaused { .. }
            | EventKind::AgentAsked { .. }
            | EventKind::GateOpened { .. }
            | EventKind::ToolRefused { .. }
            | EventKind::SpecQuestions { .. }
            | EventKind::DesignRoundFinished { .. }
            | EventKind::DesignRevised { .. }
            | EventKind::ChecksFinished { .. }
            | EventKind::CriteriaReport { .. }
            | EventKind::PrChecks { .. }
            | EventKind::PrClosed { .. }
            | EventKind::LinkedChecksFinished { .. }
            | EventKind::LinkedPrChecked { .. }
    )
}

/// Events that may change whether a feature waits on you; the busy stream of agent text and tools doesn't.
pub fn may_change(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::AgentText { .. } | EventKind::AgentTool { .. } | EventKind::AgentUsage { .. } | EventKind::PromptCacheTtl { .. } | EventKind::AgentContext { .. } | EventKind::TaskStep { .. })
}

/// `threadline://open?repo=…&feature=FEAT-3`, which the app opens on that feature.
pub fn link(repo: &str, feature: &str) -> String {
    format!("threadline://open?repo={}&feature={}", encode(repo), encode(feature))
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// One line for a notification title or a chat message head.
pub fn headline(p: &Ping) -> String {
    format!("{} · {} · {}", p.repo_name, p.feature, p.title)
}

/// One message for a burst, a paragraph per feature. Slack and Discord each get their own link markup.
pub fn compose(target: PingTarget, pings: &[Ping]) -> String {
    let line = |p: &Ping| match target {
        PingTarget::Slack => format!("*{}* · <{}|{}> · {}\n{}", p.repo_name, p.link, p.feature, p.title, p.need),
        PingTarget::Discord => format!("**{}** · {} · {}\n{}\n{}", p.repo_name, p.feature, p.title, p.need, p.link),
        PingTarget::Mac => format!("{}\n{}", headline(p), p.need),
    };
    let mut out = String::new();
    if pings.len() > 1 {
        out.push_str(&crate::t!("{} features are waiting on you", "기능 {}개가 확인을 기다려요", pings.len()));
        out.push_str("\n\n");
    }
    out.push_str(&pings.iter().map(line).collect::<Vec<_>>().join("\n\n"));
    out
}

/// What the daily brief says: counts, then the features that need you first, a line each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brief {
    pub needs: Vec<Ping>,
    pub blocked: Vec<Ping>,
    pub finished: u32,
}

impl Brief {
    pub fn title(&self) -> String {
        crate::t!("Brief · {} need you · {} blocked · {} finished", "브리핑 · 내 차례 {} · 막힘 {} · 완료 {}", self.needs.len(), self.blocked.len(), self.finished)
    }

    /// Questions first, then ready to ship, then approvals; blocked after.
    pub fn sorted(mut self) -> Self {
        let rank = |k: PingKind| match k {
            PingKind::Question => 0,
            PingKind::Ship => 1,
            PingKind::Spec | PingKind::Design => 2,
            PingKind::Failed => 3,
        };
        self.needs.sort_by_key(|p| rank(p.kind));
        self
    }

    pub fn text(&self, target: PingTarget, limit: usize) -> String {
        let mut lines = vec![self.title()];
        let all: Vec<&Ping> = self.needs.iter().chain(self.blocked.iter()).collect();
        for p in all.iter().take(limit) {
            lines.push(match target {
                PingTarget::Slack => format!("• *{}* · <{}|{}> · {} — {}", p.repo_name, p.link, p.feature, p.title, p.need),
                _ => format!("• {} · {} · {} — {}", p.repo_name, p.feature, p.title, p.need),
            });
        }
        if all.len() > limit {
            lines.push(crate::t!("…and {} more", "…외 {}개", all.len() - limit));
        }
        match target {
            PingTarget::Slack => lines.push(format!("<threadline://brief|{}>", crate::t!("Open the Brief", "브리핑 열기"))),
            PingTarget::Discord => lines.push("threadline://brief".to_string()),
            PingTarget::Mac => {}
        }
        lines.join("\n")
    }
}

/// Keeps only a webhook's scheme and host, for error text that must never carry the secret part.
pub fn scrub(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    let mut out = text.replace(secret, "[webhook]");
    if let Some(path) = secret.split_once("://").and_then(|(_, rest)| rest.split_once('/')).map(|(_, p)| p)
        && !path.is_empty()
    {
        out = out.replace(path, "[webhook]");
    }
    out
}

/// A Discord or Slack incoming-webhook address, checked before it goes to the keychain.
pub fn check_hook(target: PingTarget, url: &str) -> Result<(), String> {
    let url = url.trim();
    let ok = match target {
        PingTarget::Discord => ["https://discord.com/api/webhooks/", "https://discordapp.com/api/webhooks/", "https://ptb.discord.com/api/webhooks/", "https://canary.discord.com/api/webhooks/"].iter().any(|p| url.starts_with(p)),
        PingTarget::Slack => url.starts_with("https://hooks.slack.com/"),
        PingTarget::Mac => false,
    } || (cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:"));
    if ok {
        Ok(())
    } else {
        Err(match target {
            PingTarget::Discord => crate::t!("That isn't a Discord webhook address. It starts with https://discord.com/api/webhooks/.", "Discord 웹훅 주소가 아니에요. https://discord.com/api/webhooks/로 시작해요."),
            _ => crate::t!("That isn't a Slack webhook address. It starts with https://hooks.slack.com/.", "Slack 웹훅 주소가 아니에요. https://hooks.slack.com/으로 시작해요."),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ping(feature: &str) -> Ping {
        Ping { repo: "/r/shop".into(), repo_name: "shop".into(), feature: feature.into(), title: "Coupons".into(), kind: PingKind::Question, need: "The agent asked you something".into(), link: link("/r/shop", feature) }
    }

    #[test]
    fn quiet_hours_wrap_past_midnight() {
        let q = QuietHours { from: 22 * 60, to: 7 * 60 };
        assert!(q.covers(23 * 60));
        assert!(q.covers(3 * 60));
        assert!(!q.covers(7 * 60));
        assert!(!q.covers(12 * 60));
        let day = QuietHours { from: 12 * 60, to: 13 * 60 };
        assert!(day.covers(12 * 60 + 30));
        assert!(!day.covers(13 * 60));
        assert!(!QuietHours { from: 60, to: 60 }.covers(60));
    }

    #[test]
    fn links_open_the_feature() {
        assert_eq!(link("/Users/me/my shop", "FEAT-3"), "threadline://open?repo=%2FUsers%2Fme%2Fmy%20shop&feature=FEAT-3");
    }

    #[test]
    fn a_burst_is_one_message() {
        crate::i18n::set_korean(false);
        let one = compose(PingTarget::Mac, &[ping("FEAT-1")]);
        assert_eq!(one, "shop · FEAT-1 · Coupons\nThe agent asked you something");
        let two = compose(PingTarget::Mac, &[ping("FEAT-1"), ping("FEAT-2")]);
        assert!(two.starts_with("2 features are waiting on you"));
        assert!(two.contains("FEAT-2"));
        assert!(compose(PingTarget::Slack, &[ping("FEAT-1")]).contains("<threadline://open?repo=%2Fr%2Fshop&feature=FEAT-1|FEAT-1>"));
        assert!(compose(PingTarget::Discord, &[ping("FEAT-1")]).ends_with("asked you something\nthreadline://open?repo=%2Fr%2Fshop&feature=FEAT-1"));
    }

    #[test]
    fn webhook_addresses_never_show_in_errors() {
        let url = "https://discord.com/api/webhooks/123/SECRET";
        assert_eq!(scrub(&format!("404 POST {url}"), url), "404 POST [webhook]");
        assert_eq!(scrub("bad api/webhooks/123/SECRET here", url), "bad [webhook] here");
        assert!(check_hook(PingTarget::Discord, url).is_ok());
        assert!(check_hook(PingTarget::Discord, "https://example.com/x").is_err());
        assert!(check_hook(PingTarget::Slack, "https://hooks.slack.com/services/T/B/x").is_ok());
    }

    #[test]
    fn the_brief_puts_questions_first() {
        crate::i18n::set_korean(false);
        let mut ship = ping("FEAT-2");
        ship.kind = PingKind::Ship;
        ship.need = "Ready to ship".into();
        let brief = Brief { needs: vec![ship, ping("FEAT-1")], blocked: vec![], finished: 4 }.sorted();
        assert_eq!(brief.needs[0].feature, "FEAT-1");
        let text = brief.text(PingTarget::Discord, 1);
        assert!(text.starts_with("Brief · 2 need you · 0 blocked · 4 finished\n• shop · FEAT-1 · Coupons — The agent asked you something\n…and 1 more"));
        assert!(text.ends_with("threadline://brief"));
        assert!(!brief.text(PingTarget::Mac, 5).contains("threadline://"));
    }

    #[test]
    fn kinds_can_be_turned_off() {
        let p = PingPrefs { off: vec![PingKind::Ship, PingKind::Ship], ..Default::default() }.normalized();
        assert_eq!(p.off, vec![PingKind::Ship]);
        assert!(!p.wants(PingKind::Ship));
        assert!(p.wants(PingKind::Failed));
        let old: PingPrefs = serde_json::from_str("{}").expect("defaults");
        assert!(old.mac && old.debounce_secs == 20);
    }

    #[test]
    fn a_pause_holds_pings_until_its_time() {
        let p = PingPrefs { paused_until_ms: Some(5_000), ..Default::default() };
        assert!(p.paused_at(4_999));
        assert!(!p.paused_at(5_000));
        assert!(!PingPrefs::default().paused_at(0));
        let old: PingPrefs = serde_json::from_str(r#"{"mac":true}"#).expect("no pause saved");
        assert_eq!(old.paused_until_ms, None);
    }
}
