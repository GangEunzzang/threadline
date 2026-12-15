use crate::session::SendOptions;
use crate::{App, AppError};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tl_core::bot::{self, BotAccess, BotAction, BotActivity, BotCommand, BotConfig, BotInbound, BotKind, BotLink, BotMessage, BotOutcome, BotPending, BotSettings, BotsView};
use tl_core::ports::{BotBook, BotChannel, Clock};
use tl_core::{t, Event, FeatureView, Issue, IssueSource, ShipMethod};

pub type Opener = Arc<dyn Fn(&str) -> Result<App, String> + Send + Sync>;

const BUILD_TEXT: &str = "Build it from the approved spec.";

/// Bots across every repository: what people ask in Slack, GitHub and Linear, and what happens to the features they started.
pub struct BotDesk {
    channels: Vec<Arc<dyn BotChannel>>,
    book: Arc<dyn BotBook>,
    open: Opener,
    clock: Arc<dyn Clock>,
    changed: Arc<dyn Fn() + Send + Sync>,
    /// How many agents may work at once in one repository (Settings → This Mac).
    at_once: Arc<dyn Fn() -> u32 + Send + Sync>,
    /// One request at a time, so links and pending requests aren't written over.
    busy: Mutex<()>,
}

struct Ask<'a> {
    config: &'a BotConfig,
    settings: &'a BotSettings,
    channel: &'a dyn BotChannel,
    inbound: &'a BotInbound,
}

impl BotDesk {
    pub fn new(channels: Vec<Arc<dyn BotChannel>>, book: Arc<dyn BotBook>, open: Opener, clock: Arc<dyn Clock>, changed: Arc<dyn Fn() + Send + Sync>, at_once: Arc<dyn Fn() -> u32 + Send + Sync>) -> Self {
        Self { channels, book, open, clock, changed, at_once, busy: Mutex::new(()) }
    }

    pub fn view(&self) -> BotsView {
        let settings = self.book.settings().normalized();
        BotsView {
            health: self.channels.iter().map(|c| c.health(&settings.bot(c.kind()))).collect(),
            activity: self.book.activity(100),
            pending: self.book.pending(),
            following: self.book.links().len() as u32,
            manifest: bot::slack_manifest(),
            settings,
        }
    }

    pub fn save(&self, settings: BotSettings) -> Result<BotsView, AppError> {
        let settings = settings.normalized();
        self.book.save_settings(&settings)?;
        for c in &self.channels {
            if !settings.on || !settings.bot(c.kind()).enabled {
                c.stop();
            }
        }
        (self.changed)();
        Ok(self.view())
    }

    pub fn connect(&self, kind: BotKind, fields: &BTreeMap<String, String>) -> Result<BotsView, AppError> {
        let channel = self.channel(kind).ok_or_else(|| AppError::Rejected(t!("That bot isn't available here.", "여기서는 쓸 수 없는 봇이에요.")))?;
        if fields.values().all(|v| v.trim().is_empty()) {
            channel.stop();
        }
        channel.connect(fields)?;
        (self.changed)();
        Ok(self.view())
    }

    /// Whether the bot of `kind` has its credentials, so it can post for Threadline's own pings.
    pub fn ready(&self, kind: BotKind) -> bool {
        let settings = self.book.settings().normalized();
        self.channel(kind).is_some_and(|c| c.health(&settings.bot(kind)).ready)
    }

    /// Posts a plain message in a channel, outside any feature's conversation.
    pub fn post_text(&self, kind: BotKind, channel: &str, text: &str) -> Result<(), AppError> {
        let bot = self.channel(kind).ok_or_else(|| AppError::Rejected(t!("That bot isn't available here.", "여기서는 쓸 수 없는 봇이에요.")))?;
        let place = bot::BotPlace { kind, key: String::new(), channel: channel.to_string(), direct: false, label: channel.to_string(), url: None, reply_to: None };
        bot.post(&place, &BotMessage::plain(text))?;
        Ok(())
    }

    fn channel(&self, kind: BotKind) -> Option<&dyn BotChannel> {
        self.channels.iter().find(|c| c.kind() == kind).map(|c| c.as_ref())
    }

    /// Takes in what each bot that is on has received, and answers it.
    pub fn tick(&self) {
        let settings = self.book.settings().normalized();
        if !settings.on {
            return;
        }
        for channel in &self.channels {
            let config = settings.bot(channel.kind());
            if !config.enabled {
                continue;
            }
            let Ok(inbound) = channel.receive(&config) else { continue };
            for message in inbound {
                tl_core::i18n::in_language(config.language.korean(), || self.handle(&Ask { config: &config, settings: &settings, channel: channel.as_ref(), inbound: &message }));
            }
        }
    }

    fn handle(&self, ask: &Ask<'_>) {
        let Ok(_one) = self.busy.lock() else { return };
        let inbound = ask.inbound;
        if !ask.config.listens_in(&inbound.place) {
            return;
        }
        if !ask.config.allows(&inbound.who) {
            self.reply(ask, &BotMessage::plain(t!("You can't start work with this bot. Ask its owner to add you in Threadline.", "이 봇으로 작업을 시작할 수 없어요. 봇 주인에게 Threadline에서 추가해 달라고 하세요.")));
            self.log(ask, BotOutcome::Refused, Some(t!("Not on the list of people who may ask", "요청할 수 있는 사람 목록에 없음")), None);
            return;
        }
        let link = self.book.links().into_iter().find(|l| l.place.key == inbound.place.key && l.place.kind == inbound.place.kind);
        let result = match (&inbound.action, &link) {
            (Some(action), Some(link)) => self.act(ask, link, action),
            (Some(_), None) => Err(AppError::Rejected(t!("That feature isn't followed here any more.", "이 기능은 더 이상 여기서 따라가지 않아요."))),
            (None, _) => self.command(ask, link.as_ref()),
        };
        if let Err(e) = result {
            self.reply(ask, &BotMessage::plain(e.to_string()));
            self.log(ask, BotOutcome::Failed, Some(e.to_string()), link.as_ref());
        }
    }

    fn command(&self, ask: &Ask<'_>, link: Option<&BotLink>) -> Result<(), AppError> {
        let command = bot::parse_command(&ask.inbound.text);
        let Some(link) = link else {
            return match command {
                BotCommand::Say(text) => self.start(ask, &text),
                BotCommand::Help => {
                    self.reply(ask, &BotMessage::plain(bot::help_text(ask.config.access)));
                    Ok(())
                }
                _ => {
                    self.reply(ask, &BotMessage::plain(t!("Nothing started here yet. Mention me with what you need.", "여기서 시작한 작업이 아직 없어요. 필요한 일을 적어 멘션해 주세요.")));
                    Ok(())
                }
            };
        };
        let app = (self.open)(&link.repo).map_err(AppError::Rejected)?;
        match command {
            BotCommand::Help => self.reply(ask, &BotMessage::plain(bot::help_text(ask.config.access))),
            BotCommand::Status => self.reply(ask, &BotMessage::plain(bot::status_text(&app.feature(&link.feature)?))),
            BotCommand::Approve => return self.act(ask, link, &BotAction::Approve),
            BotCommand::Ship => return self.act(ask, link, &BotAction::Ship),
            BotCommand::Stop => {
                app.stop_run(&link.feature)?;
                self.reply(ask, &BotMessage::plain(t!("Stopped the agent.", "에이전트를 멈췄어요.")));
                self.log(ask, BotOutcome::Replied, None, Some(link));
            }
            BotCommand::Say(text) => return self.say(ask, link, &app, &text),
        }
        Ok(())
    }

    /// A message in a conversation that already has a feature: an answer, a question about the spec, or a message to the agent.
    fn say(&self, ask: &Ask<'_>, link: &BotLink, app: &App, text: &str) -> Result<(), AppError> {
        let feature = app.feature(&link.feature)?;
        if let Some(q) = feature.questions.iter().find(|q| q.answer.is_none()) {
            let answer = bot::pick_answer(&q.options, text);
            return self.answer(ask, link, app, &q.id.clone(), &answer);
        }
        let running = feature.last_run.as_ref().is_some_and(|r| r.running);
        if !feature.spec_approved && !running {
            app.ask_spec(&link.feature, text)?;
            self.reply(ask, &BotMessage::plain(t!("Asked the agent. Its answer comes here.", "에이전트에게 물어봤어요. 답은 여기에 올라와요.")));
            self.log(ask, BotOutcome::Replied, None, Some(link));
            return Ok(());
        }
        self.needs_build(ask)?;
        app.send_message(&link.feature, text, self.options(ask.settings))?;
        self.reply(ask, &BotMessage::plain(t!("Sent to the agent.", "에이전트에게 보냈어요.")));
        self.log(ask, BotOutcome::Replied, None, Some(link));
        Ok(())
    }

    fn answer(&self, ask: &Ask<'_>, link: &BotLink, app: &App, question: &str, answer: &str) -> Result<(), AppError> {
        let feature = app.answer_question(&link.feature, question, answer)?;
        let mut note = BotMessage::plain(t!("Noted: {answer}", "반영했어요: {answer}"));
        if feature.questions.iter().all(|q| q.answer.is_some()) && !feature.reviewing && !feature.spec_approved {
            let ready = bot::spec_ready(&feature);
            note = BotMessage { text: format!("{}\n{}", note.text, ready.text), ..ready };
        }
        self.reply(ask, &note);
        self.log(ask, BotOutcome::Answered, None, Some(link));
        Ok(())
    }

    fn act(&self, ask: &Ask<'_>, link: &BotLink, action: &BotAction) -> Result<(), AppError> {
        let app = (self.open)(&link.repo).map_err(AppError::Rejected)?;
        match action {
            BotAction::Answer { question, answer } => self.answer(ask, link, &app, question, answer),
            BotAction::Approve => {
                self.needs_build(ask)?;
                self.under_limit(&link.repo)?;
                app.approve_spec(&link.feature)?;
                app.skip_design(&link.feature)?;
                let feature = app.send_message(&link.feature, BUILD_TEXT, self.options(ask.settings))?;
                self.reply(ask, &BotMessage::plain(t!("Approved {}. Building now.", "{} 승인. 빌드 시작", feature.id)));
                self.log(ask, BotOutcome::Approved, None, Some(link));
                Ok(())
            }
            BotAction::Ship => {
                self.needs_build(ask)?;
                app.ship_as(&link.feature, ShipMethod::PullRequest, None, false)?;
                self.log(ask, BotOutcome::Shipped, None, Some(link));
                Ok(())
            }
        }
    }

    fn needs_build(&self, ask: &Ask<'_>) -> Result<(), AppError> {
        if ask.config.access == BotAccess::Build {
            return Ok(());
        }
        Err(AppError::Rejected(t!("This bot can't build or ship. Do that in Threadline.", "이 봇은 빌드와 출시를 할 수 없어요. Threadline에서 해 주세요.")))
    }

    fn options(&self, settings: &BotSettings) -> SendOptions {
        SendOptions { agent: settings.agent.clone(), ..SendOptions::default() }
    }

    /// The repository already has as many agents working as Settings → This Mac allows.
    fn under_limit(&self, repo: &str) -> Result<(), AppError> {
        let limit = (self.at_once)().max(1) as usize;
        let n = (self.open)(repo).map(|app| app.running_runs()).unwrap_or(0);
        if n >= limit {
            return Err(AppError::Rejected(t!("Busy: {n} of {limit} agents are working in this repository. Try again when one finishes.", "바빠요: 이 저장소에서 에이전트 {limit}개 중 {n}개가 작업 중이에요. 하나가 끝나면 다시 요청해 주세요.")));
        }
        Ok(())
    }

    fn start(&self, ask: &Ask<'_>, text: &str) -> Result<(), AppError> {
        let inbound = ask.inbound;
        let repo = inbound
            .repo
            .clone()
            .filter(|r| ask.config.repos.contains(r))
            .or_else(|| bot::pick_repo(&ask.config.repos, text))
            .ok_or_else(|| AppError::Rejected(t!("No repository is set for this bot yet. Add one in Threadline → Settings → Bots.", "이 봇에 정한 저장소가 없어요. Threadline → 설정 → 봇에서 추가해 주세요.")))?;
        self.under_limit(&repo)?;
        if ask.settings.ask_first {
            let at_ms = self.clock.now_ms();
            let mut pending = self.book.pending();
            pending.push(BotPending { id: format!("{}-{at_ms}", inbound.place.kind.label().to_lowercase()), inbound: inbound.clone(), repo: repo.clone(), at_ms });
            self.book.save_pending(&pending)?;
            self.reply(ask, &BotMessage::plain(t!("Got it. An agent starts once it's OK'd in Threadline.", "받았어요. Threadline에서 확인하면 에이전트가 시작해요.")));
            self.log_in(ask, BotOutcome::Waiting, None, Some(&repo), None);
            (self.changed)();
            return Ok(());
        }
        let feature = self.begin(inbound, &repo, ask.settings)?;
        self.reply(ask, &started(&feature));
        self.log_in(ask, BotOutcome::Started, None, Some(&repo), Some(&feature));
        Ok(())
    }

    /// Creates the feature, ties it to the conversation and has the agent read the spec.
    fn begin(&self, inbound: &BotInbound, repo: &str, settings: &BotSettings) -> Result<FeatureView, AppError> {
        let app = (self.open)(repo).map_err(AppError::Rejected)?;
        let from = match &inbound.branch {
            Some(b) => app.branch_from(Some(&format!("origin/{b}")))?,
            None => None,
        };
        let feature = match &inbound.topic {
            Some(topic) => {
                let mut body = topic.body.trim().to_string();
                if !inbound.text.trim().is_empty() {
                    body = format!("{}\n\n{}", inbound.text.trim(), body).trim().to_string();
                }
                let source = if inbound.place.kind == BotKind::Linear { IssueSource::Linear } else { IssueSource::Github };
                let issue = Issue { source, key: topic.key.clone(), title: topic.title.clone(), body, url: topic.url.clone(), labels: Vec::new() };
                // A feature stacked on a pull request goes into its branch; it must not close that pull request.
                if inbound.branch.is_some() { app.create_feature(&issue.spec())? } else { app.feature_from_issue(issue)? }
            }
            None => app.create_feature(&inbound.text)?,
        };
        let mut links = self.book.links();
        links.retain(|l| l.place.key != inbound.place.key || l.place.kind != inbound.place.kind);
        links.push(BotLink { place: inbound.place.clone(), repo: repo.to_string(), feature: feature.id.clone(), at_ms: self.clock.now_ms() });
        self.book.save_links(&links)?;
        let feature = app.start_from(&feature.id, from)?;
        app.review_spec_with(&feature.id, settings.agent.clone())?;
        (self.changed)();
        Ok(feature)
    }

    /// The OK or no for a request that waited.
    pub fn decide(&self, id: &str, start: bool) -> Result<BotsView, AppError> {
        let _one = self.busy.lock().map_err(|_| AppError::Rejected("busy".into()))?;
        let mut pending = self.book.pending();
        let at = pending.iter().position(|p| p.id == id).ok_or_else(|| AppError::Rejected(t!("That request was already handled.", "이미 처리한 요청이에요.")))?;
        let request = pending.remove(at);
        self.book.save_pending(&pending)?;
        let settings = self.book.settings().normalized();
        let settled = tl_core::i18n::in_language(settings.bot(request.inbound.place.kind).language.korean(), || self.settle(request, start, &settings));
        (self.changed)();
        settled.map(|()| self.view())
    }

    fn settle(&self, request: BotPending, start: bool, settings: &BotSettings) -> Result<(), AppError> {
        let channel = self.channel(request.inbound.place.kind);
        let entry = |outcome, note: Option<String>, feature: Option<&FeatureView>| BotActivity {
            at_ms: self.clock.now_ms(),
            kind: request.inbound.place.kind,
            who: who(&request.inbound),
            place: request.inbound.place.label.clone(),
            url: request.inbound.place.url.clone(),
            text: short(&request.inbound.text),
            outcome,
            note,
            repo: Some(request.repo.clone()),
            feature: feature.map(|f| f.id.clone()),
        };
        let post = |message: &BotMessage| {
            if let Some(c) = channel {
                let _ = c.post(&request.inbound.place, message);
            }
        };
        if !start {
            post(&BotMessage::plain(t!("Not started: it was turned down in Threadline.", "시작 안 함: Threadline에서 거절했어요.")));
            self.book.log(&entry(BotOutcome::Declined, None, None))?;
        } else {
            match self.begin(&request.inbound, &request.repo, settings) {
                Ok(feature) => {
                    post(&started(&feature));
                    self.book.log(&entry(BotOutcome::Started, None, Some(&feature)))?;
                }
                Err(e) => {
                    post(&BotMessage::plain(e.to_string()));
                    self.book.log(&entry(BotOutcome::Failed, Some(e.to_string()), None))?;
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    /// Posts what happened to a feature back where it was asked for.
    pub fn follow(&self, repo: &str, event: &Event) {
        use tl_core::EventKind as K;
        if !matches!(event.kind, K::SpecQuestions { .. } | K::AgentAsked { .. } | K::RunFinished { .. } | K::RunPaused { .. } | K::Shipped { .. } | K::PrChecks { .. } | K::PrMerged { .. } | K::PrClosed { .. }) {
            return;
        }
        let links: Vec<BotLink> = self.book.links().into_iter().filter(|l| l.repo == repo && l.feature == event.feature_id).collect();
        if links.is_empty() {
            return;
        }
        let settings = self.book.settings().normalized();
        if !settings.on {
            return;
        }
        let Some(feature) = (self.open)(repo).ok().and_then(|app| app.feature(&event.feature_id).ok()) else { return };
        for link in links {
            let config = settings.bot(link.place.kind);
            if !config.enabled {
                continue;
            }
            let Some(note) = tl_core::i18n::in_language(config.language.korean(), || bot::note_for(&event.kind, &feature)) else { continue };
            if let Some(channel) = self.channel(link.place.kind) {
                let _ = channel.post(&link.place, &tl_core::i18n::in_language(config.language.korean(), || bot::for_access(note, config.access)));
            }
        }
    }

    fn reply(&self, ask: &Ask<'_>, message: &BotMessage) {
        let _ = ask.channel.post(&ask.inbound.place, &bot::for_access(message.clone(), ask.config.access));
    }

    fn log(&self, ask: &Ask<'_>, outcome: BotOutcome, note: Option<String>, link: Option<&BotLink>) {
        let entry = BotActivity {
            at_ms: self.clock.now_ms(),
            kind: ask.inbound.place.kind,
            who: who(ask.inbound),
            place: ask.inbound.place.label.clone(),
            url: ask.inbound.place.url.clone(),
            text: short(&ask.inbound.text),
            outcome,
            note,
            repo: link.map(|l| l.repo.clone()),
            feature: link.map(|l| l.feature.clone()),
        };
        let _ = self.book.log(&entry);
        (self.changed)();
    }

    fn log_in(&self, ask: &Ask<'_>, outcome: BotOutcome, note: Option<String>, repo: Option<&str>, feature: Option<&FeatureView>) {
        let entry = BotActivity {
            at_ms: self.clock.now_ms(),
            kind: ask.inbound.place.kind,
            who: who(ask.inbound),
            place: ask.inbound.place.label.clone(),
            url: ask.inbound.place.url.clone(),
            text: short(&ask.inbound.text),
            outcome,
            note,
            repo: repo.map(str::to_string),
            feature: feature.map(|f| f.id.clone()),
        };
        let _ = self.book.log(&entry);
        (self.changed)();
    }
}

fn started(feature: &FeatureView) -> BotMessage {
    if let Some(from) = &feature.branch_from {
        let from = from.trim_start_matches("origin/");
        return BotMessage::plain(t!(
            "Started {} · {} on top of {from}. The agent is reading the spec; its questions come here.",
            "{} · {} 시작 · {from} 위에서 작업. 에이전트가 스펙을 읽고 있고, 질문은 여기에 올라와요.",
            feature.id,
            feature.title
        ));
    }
    BotMessage::plain(t!(
        "Started {} · {}. The agent is reading the spec; its questions come here.",
        "{} · {} 시작. 에이전트가 스펙을 읽고 있고, 질문은 여기에 올라와요.",
        feature.id,
        feature.title
    ))
}

fn who(inbound: &BotInbound) -> String {
    if inbound.who.name.is_empty() { inbound.who.id.clone() } else { inbound.who.name.clone() }
}

fn short(text: &str) -> String {
    let t = text.trim();
    if t.chars().count() <= 200 {
        return t.to_string();
    }
    format!("{}…", t.chars().take(200).collect::<String>())
}
