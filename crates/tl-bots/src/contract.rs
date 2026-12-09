//! Contract tests against stand-in Slack and Linear servers that answer in the shapes their docs give.

use crate::fake::FakeApi;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::bot::{BotAction, BotButton, BotConfig, BotInbound, BotKind, BotMessage};
use tl_core::ports::BotChannel;
use tokio_tungstenite::tungstenite::Message;

/// A Socket Mode server: says hello, sends each envelope and waits for its acknowledgement.
fn socket(envelopes: Vec<Value>) -> (String, Arc<Mutex<Vec<String>>>) {
    let acks: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = acks.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
        rt.block_on(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
            tx.send(format!("ws://{}/", listener.local_addr().expect("addr"))).expect("send");
            let (stream, _) = listener.accept().await.expect("accept");
            let mut ws = tokio_tungstenite::accept_async(stream).await.expect("handshake");
            ws.send(Message::Text(json!({ "type": "hello" }).to_string().into())).await.expect("hello");
            for envelope in envelopes {
                ws.send(Message::Text(envelope.to_string().into())).await.expect("envelope");
                if let Some(Ok(Message::Text(t))) = ws.next().await {
                    log.lock().expect("lock").push(t.to_string());
                }
            }
            while let Some(Ok(m)) = ws.next().await {
                if m.is_close() {
                    break;
                }
            }
        });
    });
    (rx.recv().expect("url"), acks)
}

fn gather(channel: &dyn BotChannel, config: &BotConfig, want: usize) -> Vec<BotInbound> {
    let start = Instant::now();
    let mut got = Vec::new();
    while got.len() < want && start.elapsed() < Duration::from_secs(15) {
        got.extend(channel.receive(config).expect("receives"));
        std::thread::sleep(Duration::from_millis(100));
    }
    got
}

#[test]
fn slack_socket_mode_mentions_buttons_and_threaded_replies() {
    let (ws, acks) = socket(vec![
        json!({ "type": "events_api", "envelope_id": "env-1", "payload": { "event_id": "Ev1", "event": { "type": "app_mention", "user": "U1", "text": "<@UBOT> customers can't see why a coupon failed", "channel": "C1", "ts": "1765350000.000100" } } }),
        json!({ "type": "interactive", "envelope_id": "env-2", "payload": { "type": "block_actions", "user": { "id": "U1", "name": "mina" }, "channel": { "id": "C1" },
            "message": { "ts": "1765350100.000200", "thread_ts": "1765350000.000100" }, "actions": [{ "action_id": "threadline-0", "value": "{\"type\":\"approve\"}", "text": { "type": "plain_text", "text": "Approve and build" } }] } }),
    ]);
    let api = FakeApi::start(move |path, _| match path.trim_start_matches('/').split('?').next().unwrap_or_default() {
        "auth.test" => json!({ "ok": true, "user_id": "UBOT", "user": "threadline", "team": "Shop", "url": "https://shop.slack.com/" }),
        "apps.connections.open" => json!({ "ok": true, "url": ws }),
        "conversations.info" => json!({ "ok": true, "channel": { "id": "C1", "name": "shop-dev" } }),
        "users.info" => json!({ "ok": true, "user": { "id": "U1", "name": "mina.kim", "profile": { "display_name": "Mina", "real_name": "Mina Kim" } } }),
        "chat.postMessage" => json!({ "ok": true, "ts": "1765350200.000300" }),
        _ => json!({ "ok": false, "error": "unknown_method" }),
    });
    let bot = crate::slack::fixed(&api.base, "xoxb-test", "xapp-test");
    let config = BotConfig { enabled: true, ..BotConfig::new(BotKind::Slack) };
    let got = gather(&bot, &config, 2);
    assert_eq!(got.len(), 2, "a mention and a button press");
    assert_eq!(got[0].text, "customers can't see why a coupon failed");
    assert_eq!((got[0].place.key.as_str(), got[0].place.label.as_str()), ("C1:1765350000.000100", "#shop-dev"));
    assert_eq!(got[0].who.name, "Mina");
    assert_eq!(got[0].place.url.as_deref(), Some("https://shop.slack.com/archives/C1/p1765350000000100"));
    assert_eq!((got[1].action.clone(), got[1].place.key.as_str()), (Some(BotAction::Approve), "C1:1765350000.000100"), "the button belongs to the same thread");
    assert!(bot.health(&config).connected);

    let message = BotMessage { text: "FEAT-1 · Coupon error\nThe spec is ready.".into(), buttons: vec![BotButton { label: "Approve and build".into(), action: BotAction::Approve, primary: true }], hint: None };
    bot.post(&got[0].place, &message).expect("posts");
    let post = api.calls("chat.postMessage").pop().expect("posted");
    assert_eq!(post.auth, "Bearer xoxb-test", "posts with the bot token");
    assert_eq!((post.body["channel"].as_str(), post.body["thread_ts"].as_str()), (Some("C1"), Some("1765350000.000100")));
    assert_eq!(post.body["blocks"][1]["elements"][0]["style"], "primary");
    assert_eq!(api.calls("apps.connections.open")[0].auth, "Bearer xapp-test", "opens the socket with the app-level token");
    let acks = acks.lock().expect("lock").clone();
    assert_eq!(acks.iter().map(|a| serde_json::from_str::<Value>(a).expect("json")["envelope_id"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>(), vec!["env-1", "env-2"]);
    bot.stop();
}

#[test]
fn linear_comment_mentions_and_threaded_replies() {
    let api = FakeApi::start(|_, body| {
        let query = body["query"].as_str().unwrap_or_default();
        if query.contains("commentCreate") {
            json!({ "data": { "commentCreate": { "success": true } } })
        } else if query.contains("comments(") {
            json!({ "data": { "comments": { "nodes": [{
                "id": "c1", "body": "@threadline the coupon error needs a reason", "createdAt": "2999-01-01T00:00:01.000Z", "url": "https://linear.app/shop/issue/SHOP-12#comment-c1", "parent": null,
                "user": { "id": "u1", "name": "Mina Kim", "displayName": "mina", "email": "mina@shop.dev" },
                "issue": { "id": "issue-1", "identifier": "SHOP-12", "title": "Coupon error on mobile", "description": "Customers can't see why.", "url": "https://linear.app/shop/issue/SHOP-12", "team": { "key": "SHOP" } }
            }] } } })
        } else {
            json!({ "data": { "viewer": { "id": "u1", "name": "Mina Kim", "email": "mina@shop.dev" } } })
        }
    });
    let dir = std::env::temp_dir().join(format!("tl-bots-linear-{}", std::process::id()));
    let bot = crate::linear::fixed(&dir, &api.base, "lin_api_test");
    let config = BotConfig { enabled: true, places: vec!["SHOP".into()], ..BotConfig::new(BotKind::Linear) };
    let got = bot.receive(&config).expect("receives");
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].text.as_str(), got[0].place.label.as_str()), ("the coupon error needs a reason", "SHOP-12"));
    assert!(config.listens_in(&got[0].place), "team key filter");
    assert_eq!(got[0].topic.as_ref().map(|t| t.title.as_str()), Some("Coupon error on mobile"));
    let ask = api.calls("").pop().expect("asked");
    assert_eq!(ask.auth, "lin_api_test", "personal keys go without Bearer");
    assert!(ask.body["variables"]["since"].is_string());

    bot.post(&got[0].place, &BotMessage::plain("Started FEAT-3")).expect("posts");
    let reply = api.calls("").pop().expect("replied");
    let input = &reply.body["variables"]["input"];
    assert_eq!((input["issueId"].as_str(), input["parentId"].as_str()), (Some("issue-1"), Some("c1")));
    assert!(input["body"].as_str().unwrap_or_default().starts_with("**Threadline**"));
    assert!(bot.health(&config).connected);
    let _ = std::fs::remove_dir_all(&dir);
}
