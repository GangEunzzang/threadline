use crate::http;
use crate::secrets;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tl_core::bot::{BotAction, BotConfig, BotHealth, BotInbound, BotKind, BotMessage, BotPerson, BotPlace, HANDLE};
use tl_core::ports::{BotChannel, PortError, PortResult};
use tl_core::t;
use tokio_tungstenite::tungstenite::Message;

const BOT_TOKEN: &str = "slack-bot";
const APP_TOKEN: &str = "slack-app";

type Tokens = Box<dyn Fn() -> Option<(String, String)> + Send + Sync>;

#[derive(Clone, Default)]
struct Auth {
    user_id: String,
    user: String,
    team: String,
    url: String,
}

#[derive(Default)]
struct State {
    auth: Option<Auth>,
    connected: bool,
    error: Option<String>,
}

struct Conn {
    stop: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
}

/// A Slack app the person made from the manifest, reached over Socket Mode: no public address, no hosted server.
pub struct SlackBot {
    api: String,
    tokens: Tokens,
    inbox: Arc<Mutex<VecDeque<Value>>>,
    state: Arc<Mutex<State>>,
    conn: Mutex<Option<Conn>>,
    names: Mutex<HashMap<String, String>>,
}

/// What one Socket Mode envelope asked, before names are looked up.
#[derive(Debug, PartialEq)]
pub(crate) struct Raw {
    channel: String,
    thread: String,
    user: String,
    user_name: Option<String>,
    text: String,
    direct: bool,
    action: Option<BotAction>,
}

impl SlackBot {
    pub fn new() -> Self {
        let api = std::env::var("THREADLINE_SLACK_API").unwrap_or_else(|_| "https://slack.com/api".into());
        Self::with(api, Box::new(|| Some((secrets::read(BOT_TOKEN)?, secrets::read(APP_TOKEN)?))))
    }

    fn with(api: String, tokens: Tokens) -> Self {
        Self { api, tokens, inbox: Arc::default(), state: Arc::default(), conn: Mutex::new(None), names: Mutex::new(HashMap::new()) }
    }

    fn web(&self, token: &str, method: &str, body: Option<&Value>) -> PortResult<Value> {
        web(&self.api, token, method, body)
    }

    /// Starts the Socket Mode connection unless it is already up.
    fn ensure(&self, bot: String, app: String) {
        let Ok(mut conn) = self.conn.lock() else { return };
        if conn.as_ref().is_some_and(|c| !c.done.load(Ordering::Relaxed)) {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        let (api, inbox, state) = (self.api.clone(), self.inbox.clone(), self.state.clone());
        let (s, d) = (stop.clone(), done.clone());
        std::thread::spawn(move || {
            run(&api, &bot, &app, &inbox, &state, &s);
            d.store(true, Ordering::Relaxed);
        });
        *conn = Some(Conn { stop, done });
    }

    fn name(&self, token: &str, kind: &str, id: &str) -> Option<String> {
        let key = format!("{kind}:{id}");
        if let Some(n) = self.names.lock().ok().and_then(|n| n.get(&key).cloned()) {
            return Some(n);
        }
        let name = match kind {
            "user" => self.web(token, &format!("users.info?user={id}"), None).ok().and_then(|v| {
                let p = &v["user"]["profile"];
                [p["display_name"].as_str(), p["real_name"].as_str(), v["user"]["name"].as_str()].into_iter().flatten().find(|s| !s.is_empty()).map(String::from)
            }),
            _ => self.web(token, &format!("conversations.info?channel={id}"), None).ok().and_then(|v| v["channel"]["name"].as_str().map(|n| format!("#{n}"))),
        }?;
        if let Ok(mut n) = self.names.lock() {
            n.insert(key, name.clone());
        }
        Some(name)
    }

    fn inbound(&self, token: &str, raw: Raw) -> BotInbound {
        let auth = self.state.lock().ok().and_then(|s| s.auth.clone()).unwrap_or_default();
        let label = if raw.direct { t!("Direct message", "DM") } else { self.name(token, "channel", &raw.channel).unwrap_or_else(|| raw.channel.clone()) };
        let name = raw.user_name.clone().or_else(|| self.name(token, "user", &raw.user)).unwrap_or_else(|| raw.user.clone());
        let url = (!auth.url.is_empty()).then(|| format!("{}archives/{}/p{}", auth.url, raw.channel, raw.thread.replace('.', "")));
        BotInbound {
            place: BotPlace { kind: BotKind::Slack, key: format!("{}:{}", raw.channel, raw.thread), channel: raw.channel.clone(), direct: raw.direct, label, url, reply_to: Some(raw.thread) },
            who: BotPerson { id: raw.user, name, handle: String::new() },
            text: raw.text,
            action: raw.action,
            topic: None,
            repo: None,
            branch: None,
        }
    }
}

impl Default for SlackBot {
    fn default() -> Self {
        Self::new()
    }
}

fn web(api: &str, token: &str, method: &str, body: Option<&Value>) -> PortResult<Value> {
    let auth = format!("Bearer {token}");
    let v = http::request(&format!("{api}/{method}"), &[("Authorization", &auth), ("Content-Type", "application/json; charset=utf-8")], body)?;
    if v["ok"].as_bool() != Some(true) {
        return Err(PortError(v["error"].as_str().unwrap_or("Slack refused the request").to_string()));
    }
    Ok(v)
}

fn run(api: &str, bot: &str, app: &str, inbox: &Mutex<VecDeque<Value>>, state: &Mutex<State>, stop: &AtomicBool) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    rt.block_on(async {
        let mut wait = 1u64;
        let mut seen: VecDeque<String> = VecDeque::new();
        while !stop.load(Ordering::Relaxed) {
            let result = match (web(api, bot, "auth.test", None), web(api, app, "apps.connections.open", None)) {
                (Ok(a), Ok(open)) => {
                    if let Ok(mut s) = state.lock() {
                        s.auth = Some(Auth {
                            user_id: a["user_id"].as_str().unwrap_or_default().into(),
                            user: a["user"].as_str().unwrap_or_default().into(),
                            team: a["team"].as_str().unwrap_or_default().into(),
                            url: a["url"].as_str().unwrap_or_default().into(),
                        });
                    }
                    session(open["url"].as_str().unwrap_or_default(), inbox, state, stop, &mut seen).await
                }
                (Err(e), _) | (_, Err(e)) => Err(e.0),
            };
            if let Ok(mut s) = state.lock() {
                s.connected = false;
                match result {
                    Ok(()) => wait = 1,
                    Err(e) => s.error = Some(e),
                }
            }
            for _ in 0..wait {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            wait = (wait * 2).min(60);
        }
    });
}

/// One Socket Mode connection, until Slack asks for a new one, it drops, or the bot is turned off.
async fn session(url: &str, inbox: &Mutex<VecDeque<Value>>, state: &Mutex<State>, stop: &AtomicBool, seen: &mut VecDeque<String>) -> Result<(), String> {
    let (ws, _) = tokio_tungstenite::connect_async(url).await.map_err(|e| e.to_string())?;
    let (mut sink, mut stream) = ws.split();
    loop {
        let next = tokio::time::timeout(Duration::from_secs(1), stream.next()).await;
        if stop.load(Ordering::Relaxed) {
            let _ = sink.close().await;
            return Ok(());
        }
        let Ok(next) = next else { continue };
        match next {
            None | Some(Ok(Message::Close(_))) => return Ok(()),
            Some(Err(e)) => return Err(e.to_string()),
            Some(Ok(Message::Ping(p))) => {
                let _ = sink.send(Message::Pong(p)).await;
            }
            Some(Ok(Message::Text(text))) => {
                let Ok(v) = serde_json::from_str::<Value>(text.as_str()) else { continue };
                if let Some(id) = v["envelope_id"].as_str() {
                    sink.send(Message::Text(json!({ "envelope_id": id }).to_string().into())).await.map_err(|e| e.to_string())?;
                }
                match v["type"].as_str() {
                    Some("hello") => {
                        if let Ok(mut s) = state.lock() {
                            s.connected = true;
                            s.error = None;
                        }
                    }
                    Some("disconnect") => return Ok(()),
                    Some("events_api" | "interactive") => {
                        let event_id = v["payload"]["event_id"].as_str().map(String::from);
                        if let Some(id) = &event_id {
                            if seen.contains(id) {
                                continue;
                            }
                            seen.push_back(id.clone());
                            if seen.len() > 200 {
                                seen.pop_front();
                            }
                        }
                        if let Ok(mut q) = inbox.lock() {
                            q.push_back(v);
                        }
                    }
                    _ => {}
                }
            }
            Some(Ok(_)) => {}
        }
    }
}

fn without_mentions(text: &str, bot_user: &str) -> String {
    let text = text.replace(&format!("<@{bot_user}>"), " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads a mention, a direct message or a pressed button out of a Socket Mode envelope.
pub(crate) fn parse_envelope(v: &Value, bot_user: &str) -> Option<Raw> {
    match v["type"].as_str()? {
        "events_api" => {
            let e = &v["payload"]["event"];
            let direct = match e["type"].as_str()? {
                "app_mention" => e["channel"].as_str().is_some_and(|c| c.starts_with('D')),
                "message" if e["channel_type"] == "im" && e["bot_id"].is_null() && e["subtype"].is_null() => true,
                _ => return None,
            };
            let user = e["user"].as_str()?.to_string();
            if user == bot_user {
                return None;
            }
            let ts = e["ts"].as_str()?;
            Some(Raw {
                channel: e["channel"].as_str()?.to_string(),
                thread: e["thread_ts"].as_str().unwrap_or(ts).to_string(),
                user,
                user_name: None,
                text: without_mentions(e["text"].as_str().unwrap_or_default(), bot_user),
                direct,
                action: None,
            })
        }
        "interactive" => {
            let p = &v["payload"];
            if p["type"] != "block_actions" {
                return None;
            }
            let a = p["actions"].get(0)?;
            let action: BotAction = serde_json::from_str(a["value"].as_str()?).ok()?;
            let channel = p["channel"]["id"].as_str().or(p["container"]["channel_id"].as_str())?.to_string();
            let thread = p["message"]["thread_ts"].as_str().or(p["container"]["thread_ts"].as_str()).or(p["message"]["ts"].as_str())?.to_string();
            Some(Raw {
                direct: channel.starts_with('D'),
                channel,
                thread,
                user: p["user"]["id"].as_str()?.to_string(),
                user_name: p["user"]["name"].as_str().or(p["user"]["username"].as_str()).map(String::from),
                text: a["text"]["text"].as_str().unwrap_or_default().to_string(),
                action: Some(action),
            })
        }
        _ => None,
    }
}

/// `chat.postMessage` arguments: the text, with the buttons underneath when there are any.
pub(crate) fn message_body(place: &BotPlace, message: &BotMessage) -> Value {
    let mut body = json!({ "channel": place.channel, "unfurl_links": false });
    if let Some(ts) = &place.reply_to {
        body["thread_ts"] = json!(ts);
    }
    if message.buttons.is_empty() {
        body["text"] = json!(message.as_text());
        return body;
    }
    let section: String = message.text.chars().take(2900).collect();
    let buttons: Vec<Value> = message
        .buttons
        .iter()
        .take(25)
        .enumerate()
        .map(|(i, b)| {
            let mut button = json!({
                "type": "button",
                "text": { "type": "plain_text", "text": b.label.chars().take(75).collect::<String>() },
                "action_id": format!("threadline-{i}"),
                "value": serde_json::to_string(&b.action).unwrap_or_default(),
            });
            if b.primary {
                button["style"] = json!("primary");
            }
            button
        })
        .collect();
    body["text"] = json!(message.text);
    body["blocks"] = json!([{ "type": "section", "text": { "type": "mrkdwn", "text": section } }, { "type": "actions", "elements": buttons }]);
    body
}

impl BotChannel for SlackBot {
    fn kind(&self) -> BotKind {
        BotKind::Slack
    }

    fn health(&self, config: &BotConfig) -> BotHealth {
        let ready = (self.tokens)().is_some();
        let running = self.conn.lock().ok().is_some_and(|c| c.as_ref().is_some_and(|c| !c.done.load(Ordering::Relaxed)));
        let (connected, error, auth) = self.state.lock().map(|s| (s.connected && running, s.error.clone(), s.auth.clone())).unwrap_or_default();
        let handle = auth.as_ref().map(|a| a.user.clone()).filter(|u| !u.is_empty()).unwrap_or_else(|| HANDLE.into());
        let detail = if !ready {
            t!("Needs your Slack app tokens", "Slack 앱 토큰 필요")
        } else if connected {
            let team = auth.map(|a| a.team).unwrap_or_default();
            t!("Connected as @{handle} in {team}", "{team}에 @{handle}로 연결됨")
        } else if let Some(e) = error.filter(|_| running) {
            t!("Can't reach Slack: {e}. Trying again.", "Slack에 연결 못 함: {e}. 다시 시도 중")
        } else if running {
            t!("Connecting…", "연결 중…")
        } else if config.enabled {
            t!("Starting…", "시작 중…")
        } else {
            t!("Tokens saved. Turn it on to connect.", "토큰 저장됨. 켜면 연결")
        };
        BotHealth { kind: BotKind::Slack, ready, connected, detail, handle, watching: Vec::new(), me: None }
    }

    fn receive(&self, _config: &BotConfig) -> PortResult<Vec<BotInbound>> {
        let (bot, app) = (self.tokens)().ok_or_else(|| PortError::new("no Slack tokens"))?;
        self.ensure(bot.clone(), app);
        let raw: Vec<Value> = self.inbox.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
        let bot_user = self.state.lock().ok().and_then(|s| s.auth.as_ref().map(|a| a.user_id.clone())).unwrap_or_default();
        Ok(raw.iter().filter_map(|v| parse_envelope(v, &bot_user)).map(|r| self.inbound(&bot, r)).collect())
    }

    fn post(&self, place: &BotPlace, message: &BotMessage) -> PortResult<()> {
        let (bot, _) = (self.tokens)().ok_or_else(|| PortError::new("no Slack tokens"))?;
        self.web(&bot, "chat.postMessage", Some(&message_body(place, message)))?;
        Ok(())
    }

    fn connect(&self, fields: &BTreeMap<String, String>) -> PortResult<()> {
        let bot = fields.get("bot_token").map(|s| s.trim().to_string()).unwrap_or_default();
        let app = fields.get("app_token").map(|s| s.trim().to_string()).unwrap_or_default();
        self.stop();
        if bot.is_empty() && app.is_empty() {
            secrets::remove(BOT_TOKEN);
            secrets::remove(APP_TOKEN);
            return Ok(());
        }
        if !bot.starts_with("xoxb-") {
            return Err(PortError(t!("The bot token starts with xoxb-. It's under OAuth & Permissions after you install the app.", "봇 토큰은 xoxb-로 시작해요. 앱을 설치한 뒤 OAuth & Permissions에 있어요.")));
        }
        if !app.starts_with("xapp-") {
            return Err(PortError(t!("The app-level token starts with xapp-. Make one under Basic Information with connections:write.", "앱 수준 토큰은 xapp-로 시작해요. Basic Information에서 connections:write로 만들어 주세요.")));
        }
        self.web(&bot, "auth.test", None).map_err(|e| PortError(t!("Slack didn't accept the bot token: {}", "Slack이 봇 토큰을 받지 않았어요: {}", e.0)))?;
        self.web(&app, "apps.connections.open", None).map_err(|e| PortError(t!("Slack didn't accept the app-level token: {}", "Slack이 앱 수준 토큰을 받지 않았어요: {}", e.0)))?;
        secrets::write(BOT_TOKEN, &bot)?;
        secrets::write(APP_TOKEN, &app)?;
        if let Ok(mut s) = self.state.lock() {
            *s = State::default();
        }
        Ok(())
    }

    fn stop(&self) {
        if let Some(c) = self.conn.lock().ok().and_then(|mut c| c.take()) {
            c.stop.store(true, Ordering::Relaxed);
        }
        if let Ok(mut s) = self.state.lock() {
            s.connected = false;
        }
    }
}

#[cfg(test)]
pub(crate) fn fixed(api: &str, bot: &str, app: &str) -> SlackBot {
    let (bot, app) = (bot.to_string(), app.to_string());
    SlackBot::with(api.into(), Box::new(move || Some((bot.clone(), app.clone()))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_mentions_direct_messages_and_buttons() {
        let mention = json!({ "type": "events_api", "envelope_id": "e1", "payload": { "event": { "type": "app_mention", "user": "U1", "text": "<@UBOT> fix the coupon error", "channel": "C1", "ts": "1700.1" } } });
        let raw = parse_envelope(&mention, "UBOT").expect("mention");
        assert_eq!((raw.text.as_str(), raw.thread.as_str(), raw.direct), ("fix the coupon error", "1700.1", false));
        let in_thread = json!({ "type": "events_api", "payload": { "event": { "type": "app_mention", "user": "U1", "text": "<@UBOT> approve", "channel": "C1", "ts": "1700.9", "thread_ts": "1700.1" } } });
        assert_eq!(parse_envelope(&in_thread, "UBOT").expect("reply").thread, "1700.1");
        let dm = json!({ "type": "events_api", "payload": { "event": { "type": "message", "channel_type": "im", "user": "U1", "text": "status", "channel": "D9", "ts": "1.2" } } });
        assert!(parse_envelope(&dm, "UBOT").expect("dm").direct);
        let own = json!({ "type": "events_api", "payload": { "event": { "type": "message", "channel_type": "im", "bot_id": "B1", "user": "UBOT", "text": "Started", "channel": "D9", "ts": "1.3" } } });
        assert_eq!(parse_envelope(&own, "UBOT"), None);
        let button = json!({ "type": "interactive", "payload": { "type": "block_actions", "user": { "id": "U1", "name": "mina" }, "channel": { "id": "C1" },
            "message": { "ts": "1700.5", "thread_ts": "1700.1" }, "actions": [{ "value": "{\"type\":\"approve\"}", "text": { "text": "Approve and build" } }] } });
        let raw = parse_envelope(&button, "UBOT").expect("button");
        assert_eq!((raw.action, raw.thread.as_str()), (Some(BotAction::Approve), "1700.1"));
    }

    #[test]
    fn buttons_carry_their_action() {
        let place = BotPlace { kind: BotKind::Slack, key: "C1:1.1".into(), channel: "C1".into(), direct: false, label: "#dev".into(), url: None, reply_to: Some("1.1".into()) };
        let message = BotMessage { text: "Ready".into(), buttons: vec![tl_core::bot::BotButton { label: "Approve".into(), action: BotAction::Approve, primary: true }], hint: Some("type approve".into()) };
        let body = message_body(&place, &message);
        assert_eq!(body["thread_ts"], "1.1");
        let value = body["blocks"][1]["elements"][0]["value"].as_str().expect("value");
        assert_eq!(serde_json::from_str::<BotAction>(value).expect("action"), BotAction::Approve);
        let plain = message_body(&place, &BotMessage { buttons: Vec::new(), ..message });
        assert_eq!(plain["text"], "Ready\n\ntype approve");
        assert!(plain["blocks"].is_null());
    }
}
