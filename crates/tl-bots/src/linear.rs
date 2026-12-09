use crate::http;
use crate::secrets;
use crate::time::{iso, now_secs};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tl_core::bot::{addressed, BotConfig, BotHealth, BotInbound, BotKind, BotMessage, BotPerson, BotPlace, BotTopic, HANDLE};
use tl_core::ports::{BotChannel, PortError, PortResult};
use tl_core::t;

/// Every reply starts with this; replies are posted with the person's own key, so this is how the bot skips them.
const MARK: &str = "**Threadline**";
const EVERY_SECS: i64 = 20;
const SECRET: &str = "linear";

const COMMENTS: &str = "query($since: DateTimeOrDuration!) { comments(first: 50, filter: { createdAt: { gt: $since }, or: [{ body: { containsIgnoreCase: \"@threadline\" } }, { body: { containsIgnoreCase: \"/threadline\" } }] }) { nodes { id body createdAt url parent { id } user { id name displayName email } issue { id identifier title description url team { key } } } } }";
const VIEWER: &str = "query { viewer { id name email } }";
const REPLY: &str = "mutation($input: CommentCreateInput!) { commentCreate(input: $input) { success } }";

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Cursor {
    since: String,
    seen: Vec<String>,
}

/// Comments that mention the bot on Linear issues, read with the Linear API key from Settings → Issues.
pub struct LinearBot {
    api: String,
    file: PathBuf,
    last: Mutex<i64>,
    viewer: Mutex<Option<(i64, Option<String>)>>,
    key: Box<dyn Fn() -> Option<String> + Send + Sync>,
}

impl LinearBot {
    pub fn new(data_dir: &Path) -> Self {
        let api = std::env::var("THREADLINE_LINEAR_API").unwrap_or_else(|_| "https://api.linear.app/graphql".into());
        Self::with(data_dir, &api, Box::new(|| secrets::read(SECRET)))
    }

    fn with(data_dir: &Path, api: &str, key: Box<dyn Fn() -> Option<String> + Send + Sync>) -> Self {
        Self { api: api.into(), file: data_dir.join("bots").join("linear.json"), last: Mutex::new(0), viewer: Mutex::new(None), key }
    }

    fn graphql(&self, key: &str, query: &str, variables: serde_json::Value) -> PortResult<serde_json::Value> {
        let body = serde_json::json!({ "query": query, "variables": variables });
        let v = http::request(&self.api, &[("Authorization", key), ("Content-Type", "application/json")], Some(&body))?;
        if let Some(err) = v["errors"].as_array().and_then(|e| e.first()) {
            return Err(PortError(err["message"].as_str().unwrap_or("Linear refused the request").to_string()));
        }
        Ok(v["data"].clone())
    }

    fn me(&self, key: &str) -> Option<String> {
        let now = now_secs();
        if let Some((at, me)) = self.viewer.lock().ok().and_then(|v| v.clone())
            && now - at < 120
        {
            return me;
        }
        let me = self.graphql(key, VIEWER, serde_json::json!({})).ok().and_then(|d| d["viewer"]["email"].as_str().or(d["viewer"]["name"].as_str()).map(String::from));
        if let Ok(mut v) = self.viewer.lock() {
            *v = Some((now, me.clone()));
        }
        me
    }

    fn cursor(&self) -> Cursor {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| Cursor { since: iso(now_secs()), seen: Vec::new() })
    }

    fn save_cursor(&self, cursor: &Cursor) {
        if let Some(dir) = self.file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string(cursor) {
            let _ = std::fs::write(&self.file, json);
        }
    }
}

pub(crate) fn inbound(nodes: &serde_json::Value, cursor: &mut Cursor) -> Vec<BotInbound> {
    let mut list: Vec<&serde_json::Value> = nodes.as_array().into_iter().flatten().collect();
    list.sort_by_key(|c| c["createdAt"].as_str().unwrap_or_default().to_string());
    let mut out = Vec::new();
    for c in list {
        let id = c["id"].as_str().unwrap_or_default().to_string();
        if let Some(at) = c["createdAt"].as_str()
            && at > cursor.since.as_str()
        {
            cursor.since = at.to_string();
        }
        if id.is_empty() || cursor.seen.contains(&id) {
            continue;
        }
        cursor.seen.push(id.clone());
        let body = c["body"].as_str().unwrap_or_default();
        if body.trim_start().starts_with(MARK) {
            continue;
        }
        let Some(text) = addressed(body, HANDLE) else { continue };
        let issue = &c["issue"];
        let identifier = issue["identifier"].as_str().unwrap_or_default().to_string();
        let user = &c["user"];
        out.push(BotInbound {
            place: BotPlace {
                kind: BotKind::Linear,
                key: issue["id"].as_str().unwrap_or_default().to_string(),
                channel: issue["team"]["key"].as_str().unwrap_or_default().to_string(),
                direct: false,
                label: identifier.clone(),
                url: c["url"].as_str().or(issue["url"].as_str()).map(String::from),
                reply_to: Some(c["parent"]["id"].as_str().unwrap_or(&id).to_string()),
            },
            who: BotPerson {
                id: user["email"].as_str().or(user["id"].as_str()).unwrap_or_default().to_string(),
                name: user["name"].as_str().unwrap_or_default().to_string(),
                handle: user["displayName"].as_str().unwrap_or_default().to_string(),
            },
            text,
            action: None,
            topic: Some(BotTopic {
                key: identifier,
                title: issue["title"].as_str().unwrap_or_default().to_string(),
                body: issue["description"].as_str().unwrap_or_default().to_string(),
                url: issue["url"].as_str().unwrap_or_default().to_string(),
            }),
            repo: None,
            branch: None,
        });
    }
    let excess = cursor.seen.len().saturating_sub(500);
    cursor.seen.drain(..excess);
    out
}

impl BotChannel for LinearBot {
    fn kind(&self) -> BotKind {
        BotKind::Linear
    }

    fn health(&self, _config: &BotConfig) -> BotHealth {
        let key = (self.key)();
        let me = key.as_deref().and_then(|k| self.me(k));
        let detail = match (&key, &me) {
            (None, _) => t!("Add a Linear API key, here or in Settings → Issues.", "Linear API 키 필요: 여기나 설정 → 이슈에서 추가"),
            (Some(_), None) => t!("Linear didn't accept the saved key.", "Linear가 저장된 키를 받지 않았어요."),
            (Some(_), Some(me)) => t!("Signed in as {me}", "{me} 로그인됨"),
        };
        BotHealth { kind: BotKind::Linear, ready: me.is_some(), connected: me.is_some(), detail, handle: HANDLE.into(), watching: Vec::new(), me }
    }

    fn receive(&self, _config: &BotConfig) -> PortResult<Vec<BotInbound>> {
        let now = now_secs();
        {
            let Ok(mut last) = self.last.lock() else { return Ok(Vec::new()) };
            if now - *last < EVERY_SECS {
                return Ok(Vec::new());
            }
            *last = now;
        }
        let key = (self.key)().ok_or_else(|| PortError::new("no Linear key"))?;
        let mut cursor = self.cursor();
        let data = self.graphql(&key, COMMENTS, serde_json::json!({ "since": cursor.since }))?;
        let out = inbound(&data["comments"]["nodes"], &mut cursor);
        self.save_cursor(&cursor);
        Ok(out)
    }

    fn post(&self, place: &BotPlace, message: &BotMessage) -> PortResult<()> {
        let key = (self.key)().ok_or_else(|| PortError::new("no Linear key"))?;
        let mut input = serde_json::json!({ "issueId": place.key, "body": format!("{MARK}\n\n{}", message.as_text()) });
        if let Some(parent) = &place.reply_to {
            input["parentId"] = serde_json::json!(parent);
        }
        let data = self.graphql(&key, REPLY, serde_json::json!({ "input": input }))?;
        if data["commentCreate"]["success"].as_bool() != Some(true) {
            return Err(PortError::new("Linear didn't post the reply"));
        }
        Ok(())
    }

    fn connect(&self, fields: &BTreeMap<String, String>) -> PortResult<()> {
        let key = fields.get("key").map(|k| k.trim().to_string()).unwrap_or_default();
        if key.is_empty() {
            secrets::remove(SECRET);
            return Ok(());
        }
        self.graphql(&key, VIEWER, serde_json::json!({})).map_err(|e| PortError(t!("Linear didn't accept that key: {}", "Linear가 그 키를 받지 않았어요: {}", e.0)))?;
        secrets::write(SECRET, &key)?;
        if let Ok(mut v) = self.viewer.lock() {
            *v = None;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn fixed(data_dir: &Path, api: &str, key: &str) -> LinearBot {
    let key = key.to_string();
    LinearBot::with(data_dir, api, Box::new(move || Some(key.clone())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_mentions_once_and_skips_its_own_replies() {
        let nodes = serde_json::json!([
            { "id": "c2", "body": "**Threadline**\n\nStarted", "createdAt": "2026-12-10T08:02:00.000Z", "user": {}, "issue": { "id": "i1" } },
            { "id": "c1", "body": "@threadline please fix", "createdAt": "2026-12-10T08:01:00.000Z", "url": "https://linear.app/c1",
              "user": { "id": "u1", "name": "Mina Kim", "displayName": "mina", "email": "mina@shop.dev" },
              "issue": { "id": "i1", "identifier": "SHOP-12", "title": "Coupon error", "description": "On mobile", "url": "https://linear.app/i1", "team": { "key": "SHOP" } } }
        ]);
        let mut cursor = Cursor { since: "2026-12-10T08:00:00.000Z".into(), seen: Vec::new() };
        let got = inbound(&nodes, &mut cursor);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].text.as_str(), got[0].place.label.as_str(), got[0].place.channel.as_str()), ("please fix", "SHOP-12", "SHOP"));
        assert_eq!(got[0].place.reply_to.as_deref(), Some("c1"));
        assert_eq!(got[0].who.id, "mina@shop.dev");
        assert_eq!(cursor.since, "2026-12-10T08:02:00.000Z");
        assert!(inbound(&nodes, &mut cursor).is_empty(), "seen once");
    }
}
