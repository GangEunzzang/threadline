use crate::event::{EventKind, RunPurpose};
use crate::feature::FeatureView;
use crate::ids::FeatureId;
use crate::t;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BotKind {
    Slack,
    Github,
    Linear,
}

impl BotKind {
    pub const ALL: [BotKind; 3] = [BotKind::Slack, BotKind::Github, BotKind::Linear];

    pub fn label(self) -> &'static str {
        match self {
            BotKind::Slack => "Slack",
            BotKind::Github => "GitHub",
            BotKind::Linear => "Linear",
        }
    }
}

/// What a bot may do once someone is allowed to ask it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BotAccess {
    /// Start features and talk about the spec; the agent never changes files.
    #[default]
    ReadOnly,
    /// Also approve the spec, build and open the pull request.
    Build,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotConfig {
    pub kind: BotKind,
    pub enabled: bool,
    /// Local repositories the bot may work in. The first one is used when a message names none.
    pub repos: Vec<String>,
    pub anyone: bool,
    /// Who may ask when `anyone` is off: Slack member IDs or names, GitHub logins, Linear names or emails.
    pub people: Vec<String>,
    pub access: BotAccess,
    /// Slack channels or Linear team keys to listen in; empty listens everywhere it is added.
    #[serde(default)]
    pub places: Vec<String>,
    /// The language the bot writes in where people ask it, whatever language this app is in.
    #[serde(default)]
    pub language: BotLanguage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BotLanguage {
    #[default]
    En,
    Ko,
}

impl BotLanguage {
    pub fn korean(self) -> bool {
        self == BotLanguage::Ko
    }
}

impl BotConfig {
    pub fn new(kind: BotKind) -> Self {
        Self { kind, enabled: false, repos: Vec::new(), anyone: false, people: Vec::new(), access: BotAccess::ReadOnly, places: Vec::new(), language: BotLanguage::En }
    }

    pub fn allows(&self, who: &BotPerson) -> bool {
        self.anyone || self.people.iter().any(|p| same_person(p, who))
    }

    pub fn listens_in(&self, place: &BotPlace) -> bool {
        self.places.is_empty() || place.direct || self.places.iter().any(|p| same_place(p, place))
    }
}

fn same_person(entry: &str, who: &BotPerson) -> bool {
    let e = entry.trim().trim_start_matches('@').to_lowercase();
    !e.is_empty() && [&who.id, &who.name, &who.handle].iter().any(|v| v.to_lowercase() == e)
}

fn same_place(entry: &str, place: &BotPlace) -> bool {
    let e = entry.trim().trim_start_matches('#').to_lowercase();
    !e.is_empty() && (place.channel.to_lowercase() == e || place.label.trim_start_matches('#').to_lowercase() == e)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotSettings {
    /// The off switch for every bot.
    pub on: bool,
    /// New work waits for an OK in Threadline before an agent starts.
    pub ask_first: bool,
    /// The agent bot work runs with; none uses the repository's default.
    pub agent: Option<String>,
    /// How many bot-started features may have an agent working at once.
    pub limit: u32,
    pub bots: Vec<BotConfig>,
}

impl Default for BotSettings {
    fn default() -> Self {
        Self { on: true, ask_first: true, agent: None, limit: 2, bots: BotKind::ALL.iter().map(|k| BotConfig::new(*k)).collect() }
    }
}

impl BotSettings {
    pub fn bot(&self, kind: BotKind) -> BotConfig {
        self.bots.iter().find(|b| b.kind == kind).cloned().unwrap_or_else(|| BotConfig::new(kind))
    }

    /// Every kind appears once, in the usual order.
    pub fn normalized(mut self) -> Self {
        let mut bots = Vec::new();
        for kind in BotKind::ALL {
            let mut b = self.bot(kind);
            b.repos.retain(|r| !r.trim().is_empty());
            b.repos.dedup();
            b.people = b.people.iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
            b.places = b.places.iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
            bots.push(b);
        }
        self.bots = bots;
        self.limit = self.limit.clamp(1, 10);
        self
    }
}

/// Where a message came from and where replies go.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotPlace {
    pub kind: BotKind,
    /// The conversation a feature is tied to: a Slack thread, a GitHub issue or a Linear issue.
    pub key: String,
    /// The Slack channel, the GitHub `owner/name` or the Linear team key.
    pub channel: String,
    /// A direct message to the bot.
    #[serde(default)]
    pub direct: bool,
    pub label: String,
    pub url: Option<String>,
    /// The thread replies go into: a Slack message time or a Linear comment.
    #[serde(default)]
    pub reply_to: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotPerson {
    pub id: String,
    pub name: String,
    /// The `@` handle, when the service has one.
    #[serde(default)]
    pub handle: String,
}

/// The issue a GitHub or Linear message was written on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotTopic {
    pub key: String,
    pub title: String,
    pub body: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotInbound {
    pub place: BotPlace,
    pub who: BotPerson,
    /// What was asked, without the mention.
    pub text: String,
    /// A button that was pressed instead of a message.
    pub action: Option<BotAction>,
    pub topic: Option<BotTopic>,
    /// The local repository the place belongs to, when the service tells (GitHub).
    pub repo: Option<String>,
    /// The pull request branch the message was written on; the feature is built on top of it.
    #[serde(default)]
    pub branch: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BotAction {
    Answer { question: String, answer: String },
    Approve,
    Ship,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotButton {
    pub label: String,
    pub action: BotAction,
    pub primary: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotMessage {
    pub text: String,
    pub buttons: Vec<BotButton>,
    /// What a reader without buttons types instead.
    pub hint: Option<String>,
}

impl BotMessage {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Self::default() }
    }

    /// The message for places without buttons: the text, then the typed form of each button.
    pub fn as_text(&self) -> String {
        match &self.hint {
            Some(h) => format!("{}\n\n{h}", self.text),
            None => self.text.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BotCommand {
    Help,
    Status,
    Approve,
    Ship,
    Stop,
    /// Anything else: a new request, an answer, or a message to the agent, depending on the conversation.
    Say(String),
}

/// Reads what someone wrote to the bot, after the mention.
pub fn parse_command(text: &str) -> BotCommand {
    let text = text.trim();
    let word = text.split_whitespace().next().unwrap_or_default().trim_end_matches(['.', '!']).to_lowercase();
    let alone = text.split_whitespace().count() == 1;
    match word.as_str() {
        "" | "help" | "도움말" if alone || word.is_empty() => BotCommand::Help,
        "status" | "상태" if alone => BotCommand::Status,
        "approve" | "승인" if alone => BotCommand::Approve,
        "ship" | "출시" if alone => BotCommand::Ship,
        "stop" | "멈춰" if alone => BotCommand::Stop,
        _ => BotCommand::Say(text.to_string()),
    }
}

/// Text after the bot's name: `@threadline fix it` or `/threadline fix it` gives `fix it`. None when it isn't addressed to the bot.
pub fn addressed(body: &str, handle: &str) -> Option<String> {
    let lower = body.to_lowercase();
    let handle = handle.to_lowercase();
    for prefix in ["@", "/"] {
        let needle = format!("{prefix}{handle}");
        let mut from = 0;
        while let Some(rel) = lower[from..].find(&needle) {
            let at = from + rel;
            let end = at + needle.len();
            let before_ok = at == 0 || !lower[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_');
            let after_ok = !lower[end..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_');
            if before_ok && after_ok {
                let rest = format!("{} {}", &body[..at], &body[end..]);
                return Some(rest.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            from = end;
        }
    }
    None
}

/// An answer typed to a question with options: a number picks that option.
pub fn pick_answer(options: &[String], text: &str) -> String {
    let t = text.trim();
    match t.parse::<usize>() {
        Ok(n) if n >= 1 && n <= options.len() => options[n - 1].clone(),
        _ => t.to_string(),
    }
}

/// A repository named in the message, by folder name; otherwise the bot's first one.
pub fn pick_repo(repos: &[String], text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    repos
        .iter()
        .find(|r| {
            let name = std::path::Path::new(r).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            !name.is_empty() && lower.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_' || c == '.')).any(|w| w == name)
        })
        .or_else(|| repos.first())
        .cloned()
}

/// A conversation that started a feature, so what happens to the feature is posted back there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotLink {
    pub place: BotPlace,
    pub repo: String,
    pub feature: FeatureId,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BotOutcome {
    Started,
    Waiting,
    Declined,
    Answered,
    Approved,
    Shipped,
    Replied,
    Refused,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotActivity {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub kind: BotKind,
    pub who: String,
    pub place: String,
    pub url: Option<String>,
    pub text: String,
    pub outcome: BotOutcome,
    /// Why, for refusals and failures.
    pub note: Option<String>,
    pub repo: Option<String>,
    pub feature: Option<FeatureId>,
}

/// A request waiting for an OK in Threadline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotPending {
    pub id: String,
    pub inbound: BotInbound,
    pub repo: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotHealth {
    pub kind: BotKind,
    /// Credentials are in place, so the bot can be turned on.
    pub ready: bool,
    pub connected: bool,
    pub detail: String,
    /// The name people mention, like `threadline`.
    pub handle: String,
    /// GitHub repositories watched, as `owner/name`.
    pub watching: Vec<String>,
    /// Who the bot is signed in as on the service, to suggest as the first person who may ask.
    pub me: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BotsView {
    pub settings: BotSettings,
    pub health: Vec<BotHealth>,
    pub activity: Vec<BotActivity>,
    pub pending: Vec<BotPending>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub following: u32,
    pub manifest: String,
}

pub const HANDLE: &str = "threadline";

/// What to post where a feature was started, after something happened to it. None for steps people don't need to hear about.
pub fn note_for(kind: &EventKind, feature: &FeatureView) -> Option<BotMessage> {
    let head = format!("{} · {}", feature.id, feature.title);
    match kind {
        EventKind::SpecQuestions { questions } if !questions.is_empty() => {
            let mut text = t!("{head}\nThe agent has questions about the spec:", "{head}\n스펙에 대한 에이전트 질문:");
            let mut buttons = Vec::new();
            let mut hint = Vec::new();
            for q in questions {
                text.push_str(&format!("\n• {}", q.question));
                for (i, o) in q.options.iter().enumerate() {
                    text.push_str(&format!("\n   {}. {o}", i + 1));
                    buttons.push(BotButton { label: o.clone(), action: BotAction::Answer { question: q.id.clone(), answer: o.clone() }, primary: false });
                }
            }
            hint.push(t!("Reply with a number or your own answer, one question at a time.", "번호나 직접 쓴 답으로 한 질문씩 답장"));
            Some(BotMessage { text, buttons, hint: Some(hint.join("\n")) })
        }
        EventKind::AgentAsked { question, .. } => Some(BotMessage {
            text: t!("{head}\nQuestion from the agent: {question}", "{head}\n에이전트 질문: {question}"),
            buttons: Vec::new(),
            hint: Some(t!("Reply here to answer.", "여기에 답장")),
        }),
        EventKind::RunFinished { ok, summary, .. } => {
            let run = feature.last_run.as_ref()?;
            let summary = summary.as_deref().map(crate::spec::without_blocks).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            if !ok {
                let why = summary.unwrap_or_else(|| t!("No reason given.", "이유 없음"));
                return Some(BotMessage::plain(t!("{head}\nThe agent stopped: {why}", "{head}\n에이전트 멈춤: {why}")));
            }
            match run.purpose {
                RunPurpose::SpecReview if feature.questions.iter().all(|q| q.answer.is_some()) && !feature.spec_approved => Some(spec_ready(feature)),
                RunPurpose::SpecAsk => summary.map(|s| BotMessage::plain(format!("{head}\n{s}"))),
                RunPurpose::Build if feature.shipped.is_none() => {
                    let (added, removed) = feature.files.iter().fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
                    let files = feature.files.len();
                    let mut text = if files == 1 {
                        t!("{head}\nBuilt. 1 file · +{added} −{removed}", "{head}\n빌드 완료 · 파일 1개 · +{added} −{removed}")
                    } else {
                        t!("{head}\nBuilt. {files} files · +{added} −{removed}", "{head}\n빌드 완료 · 파일 {files}개 · +{added} −{removed}")
                    };
                    if let Some(s) = summary {
                        text.push_str(&format!("\n{s}"));
                    }
                    Some(BotMessage {
                        text,
                        buttons: vec![BotButton { label: t!("Open pull request", "PR 열기"), action: BotAction::Ship, primary: true }],
                        hint: Some(t!("Reply \"ship\" to open the pull request.", "PR을 열려면 \"ship\"으로 답장")),
                    })
                }
                RunPurpose::Build => summary.map(|s| BotMessage::plain(format!("{head}\n{s}"))),
                _ => None,
            }
        }
        EventKind::RunPaused { .. } => Some(BotMessage::plain(t!("{head}\nPaused: the agent's plan limit ran out. It goes on by itself when the limit resets.", "{head}\n일시 정지: 에이전트 플랜 한도 소진. 한도가 풀리면 이어서 진행"))),
        EventKind::Shipped { url: Some(url), .. } => Some(BotMessage::plain(t!("{head}\nPull request is up: {url}", "{head}\nPR 열림: {url}"))),
        EventKind::Shipped { target, .. } => Some(BotMessage::plain(t!("{head}\nMerged into {target}.", "{head}\n{target}에 병합됨"))),
        EventKind::PrChecks { failing, .. } if failing.is_empty() => Some(BotMessage::plain(t!("{head}\nChecks pass.", "{head}\n체크 통과"))),
        EventKind::PrChecks { failing, .. } => Some(BotMessage::plain(t!("{head}\nChecks failing: {}", "{head}\n체크 실패: {}", failing.join(", ")))),
        EventKind::PrMerged { .. } => Some(BotMessage::plain(t!("{head}\nMerged.", "{head}\n병합됨"))),
        EventKind::PrClosed { .. } => Some(BotMessage::plain(t!("{head}\nPull request closed without merging.", "{head}\n병합 없이 PR 닫힘"))),
        _ => None,
    }
}

/// The spec has no open questions left: offer to approve it.
pub fn spec_ready(feature: &FeatureView) -> BotMessage {
    let head = format!("{} · {}", feature.id, feature.title);
    BotMessage {
        text: match feature.criteria.len() {
            0 => t!("{head}\nThe spec is ready.", "{head}\n스펙 준비됨"),
            1 => t!("{head}\nThe spec is ready with 1 done-when item.", "{head}\n스펙 준비됨 · 완료 조건 1개"),
            n => t!("{head}\nThe spec is ready with {n} done-when items.", "{head}\n스펙 준비됨 · 완료 조건 {n}개"),
        },
        buttons: vec![BotButton { label: t!("Approve and build", "승인하고 빌드"), action: BotAction::Approve, primary: true }],
        hint: Some(t!("Reply \"approve\" to build it.", "빌드하려면 \"approve\"로 답장")),
    }
}

/// A read-only bot can't approve or ship, so it doesn't offer to.
pub fn for_access(message: BotMessage, access: BotAccess) -> BotMessage {
    if access == BotAccess::Build || !message.buttons.iter().any(|b| matches!(b.action, BotAction::Approve | BotAction::Ship)) {
        return message;
    }
    BotMessage {
        buttons: message.buttons.into_iter().filter(|b| !matches!(b.action, BotAction::Approve | BotAction::Ship)).collect(),
        hint: Some(t!("Approve and ship it in Threadline.", "승인과 출시는 Threadline에서")),
        ..message
    }
}

/// The reply to "status".
pub fn status_text(feature: &FeatureView) -> String {
    let mut out = format!("{} · {}\n{}", feature.id, feature.title, feature.status_line);
    if let Some(url) = feature.shipped.as_ref().and_then(|s| s.url.as_deref()) {
        out.push_str(&format!("\n{url}"));
    }
    out
}

pub fn help_text(access: BotAccess) -> String {
    let mut out = t!(
        "Mention me with what you need and I start a feature for it. In its thread: answer my questions, \"status\" to see where it is, \"stop\" to stop the agent.",
        "필요한 일을 적어 멘션하면 기능을 시작해요. 그 스레드에서 질문에 답하거나 \"status\"로 진행 상황, \"stop\"으로 에이전트 중지."
    );
    if access == BotAccess::Build {
        out.push(' ');
        out.push_str(&t!("\"approve\" approves the spec and builds, \"ship\" opens the pull request.", "\"approve\"는 스펙 승인과 빌드, \"ship\"은 PR 열기."));
    }
    out
}

/// The Slack app manifest people paste at api.slack.com/apps to make their own bot.
pub fn slack_manifest() -> String {
    let manifest = serde_json::json!({
        "display_information": { "name": "Threadline", "description": "Start and follow Threadline features from Slack.", "background_color": "#3a50cf" },
        "features": {
            "app_home": { "home_tab_enabled": false, "messages_tab_enabled": true, "messages_tab_read_only_enabled": false },
            "bot_user": { "display_name": HANDLE, "always_online": true }
        },
        "oauth_config": { "scopes": { "bot": ["app_mentions:read", "chat:write", "im:history", "im:read", "im:write", "users:read", "channels:read"] } },
        "settings": {
            "event_subscriptions": { "bot_events": ["app_mention", "message.im"] },
            "interactivity": { "is_enabled": true },
            "org_deploy_enabled": false,
            "socket_mode_enabled": true,
            "token_rotation_enabled": false
        }
    });
    serde_json::to_string_pretty(&manifest).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, name: &str) -> BotPerson {
        BotPerson { id: id.into(), name: name.into(), handle: String::new() }
    }

    #[test]
    fn reads_commands() {
        assert_eq!(parse_command(""), BotCommand::Help);
        assert_eq!(parse_command("Approve."), BotCommand::Approve);
        assert_eq!(parse_command("ship"), BotCommand::Ship);
        assert_eq!(parse_command("승인"), BotCommand::Approve);
        assert_eq!(parse_command("ship the coupon fix"), BotCommand::Say("ship the coupon fix".into()));
        assert_eq!(parse_command("status"), BotCommand::Status);
    }

    #[test]
    fn finds_the_mention() {
        assert_eq!(addressed("@threadline fix the coupon error", "threadline").as_deref(), Some("fix the coupon error"));
        assert_eq!(addressed("Hey /Threadline ship", "threadline").as_deref(), Some("Hey ship"));
        assert_eq!(addressed("@threadlines ship", "threadline"), None);
        assert_eq!(addressed("mail me@threadline.dev", "threadline"), None);
        assert_eq!(addressed("nothing here", "threadline"), None);
    }

    #[test]
    fn who_may_ask_and_where() {
        let mut b = BotConfig::new(BotKind::Github);
        assert!(!b.allows(&person("1", "mina")));
        b.people = vec!["@Mina".into()];
        assert!(b.allows(&person("1", "mina")));
        assert!(!b.allows(&person("2", "joe")));
        b.anyone = true;
        assert!(b.allows(&person("2", "joe")));
        b.places = vec!["#shop-dev".into()];
        let place = |channel: &str, label: &str, direct| BotPlace { kind: BotKind::Slack, key: "k".into(), channel: channel.into(), direct, label: label.into(), url: None, reply_to: None };
        assert!(b.listens_in(&place("C1", "#shop-dev", false)));
        assert!(!b.listens_in(&place("C2", "#random", false)));
        assert!(b.listens_in(&place("D1", "DM", true)));
    }

    #[test]
    fn picks_repo_and_answer() {
        let repos = vec!["/w/my-shop-api".to_string(), "/w/my-shop-web".to_string()];
        assert_eq!(pick_repo(&repos, "fix the cart in my-shop-web please").as_deref(), Some("/w/my-shop-web"));
        assert_eq!(pick_repo(&repos, "fix the cart").as_deref(), Some("/w/my-shop-api"));
        assert_eq!(pick_repo(&[], "x"), None);
        let options = vec!["Under the field".to_string(), "Toast".to_string()];
        assert_eq!(pick_answer(&options, "2"), "Toast");
        assert_eq!(pick_answer(&options, "Neither"), "Neither");
        assert_eq!(pick_answer(&options, "3"), "3");
    }

    #[test]
    fn settings_keep_one_of_each_bot() {
        let s = BotSettings { bots: vec![BotConfig { repos: vec!["".into(), "/r".into()], ..BotConfig::new(BotKind::Linear) }], limit: 0, ..BotSettings::default() }.normalized();
        assert_eq!(s.bots.iter().map(|b| b.kind).collect::<Vec<_>>(), BotKind::ALL.to_vec());
        assert_eq!(s.bot(BotKind::Linear).repos, vec!["/r".to_string()]);
        assert_eq!(s.limit, 1);
    }

    #[test]
    fn manifest_turns_on_socket_mode() {
        let m: serde_json::Value = serde_json::from_str(&slack_manifest()).expect("json");
        assert_eq!(m["settings"]["socket_mode_enabled"], true);
        assert!(m["settings"]["event_subscriptions"]["bot_events"].as_array().expect("events").iter().any(|e| e == "app_mention"));
    }
}
