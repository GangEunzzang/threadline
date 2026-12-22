use crate::repos::Repos;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tl_core::ping::{self, Brief, Ping, PingFailure, PingKind, PingPrefs, PingSent, PingTarget, PingView, SlackVia};
use tl_core::{t, BotKind};
use tl_integrations::http::{call, Curl, Request};
use tokio::sync::broadcast;

const DISCORD: &str = "ping-discord";
const SLACK: &str = "ping-slack";

/// Tells you when a feature in any repository starts waiting on you: macOS, Discord and Slack, one message per burst.
pub struct Pings {
    file: PathBuf,
    prefs: Mutex<PingPrefs>,
    /// The reason each feature waited on you when last looked at, by `repo#FEAT-n`.
    seen: Mutex<HashMap<String, Option<String>>>,
    pending: Mutex<Vec<Ping>>,
    flushing: AtomicBool,
    last: Mutex<Option<PingSent>>,
    /// The local date the daily brief last went out.
    briefed: Mutex<Option<chrono::NaiveDate>>,
}

fn hook_service(target: PingTarget) -> Option<String> {
    let name = match target {
        PingTarget::Discord => DISCORD,
        PingTarget::Slack => SLACK,
        PingTarget::Mac => return None,
    };
    Some(tl_integrations::secrets::keychain_service(name))
}

fn hook(target: PingTarget) -> Option<String> {
    tl_keychain::get(&hook_service(target)?, "threadline").filter(|s| !s.trim().is_empty())
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn minute_now() -> u16 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    (now.hour() * 60 + now.minute()) as u16
}

impl Pings {
    pub fn load(data_dir: &std::path::Path) -> Self {
        let file = data_dir.join("pings.json");
        let prefs = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str::<PingPrefs>(&s).ok()).unwrap_or_default().normalized();
        Self { file, prefs: Mutex::new(prefs), seen: Mutex::default(), pending: Mutex::default(), flushing: AtomicBool::new(false), last: Mutex::new(None), briefed: Mutex::new(None) }
    }

    pub fn prefs(&self) -> PingPrefs {
        self.prefs.lock().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn view(&self, repos: &Repos) -> PingView {
        PingView {
            prefs: self.prefs(),
            discord_hook: hook(PingTarget::Discord).is_some(),
            slack_hook: hook(PingTarget::Slack).is_some(),
            slack_bot: repos.bots().is_ok_and(|b| b.ready(BotKind::Slack)),
            last: self.last.lock().ok().and_then(|l| l.clone()),
        }
    }

    pub fn save(&self, prefs: PingPrefs) -> Result<(), String> {
        let prefs = prefs.normalized();
        let text = serde_json::to_string_pretty(&prefs).map_err(|e| e.to_string())?;
        std::fs::write(&self.file, text).map_err(|e| e.to_string())?;
        if let Ok(mut p) = self.prefs.lock() {
            *p = prefs;
        }
        Ok(())
    }

    /// Saves a webhook address in the keychain, or removes it when empty. Turning a place on needs its address first.
    pub fn set_hook(&self, target: PingTarget, url: &str) -> Result<(), String> {
        let service = hook_service(target).ok_or_else(|| t!("Mac notifications have no address.", "Mac 알림에는 주소가 없어요."))?;
        let url = url.trim();
        if url.is_empty() {
            tl_keychain::delete(&service, "threadline");
            let mut prefs = self.prefs();
            match target {
                PingTarget::Discord => prefs.discord = false,
                PingTarget::Slack if prefs.slack_via == SlackVia::Webhook => prefs.slack = false,
                _ => {}
            }
            return self.save(prefs);
        }
        ping::check_hook(target, url)?;
        tl_keychain::set(&service, "threadline", url)?;
        let mut prefs = self.prefs();
        match target {
            PingTarget::Discord => prefs.discord = true,
            _ => {
                prefs.slack = true;
                prefs.slack_via = SlackVia::Webhook;
            }
        }
        self.save(prefs)
    }

    /// Looks at the feature after one of its events, and queues a ping when it has just started waiting on you.
    fn consider(self: &Arc<Self>, repos: &Arc<Repos>, repo: &str, event: &tl_core::Event) {
        if !ping::may_change(&event.kind) {
            return;
        }
        let Ok(app) = repos.get(repo) else { return };
        let Ok(view) = app.feature(&event.feature_id) else { return };
        let now = ping::waiting_on_you(&view);
        let key = format!("{repo}#{}", event.feature_id);
        let code = now.as_ref().map(|(_, code, _)| code.clone());
        // Events are looked at out of order, so only an event that can ping records a new reason; the finished run that caused it still finds the change.
        if code.is_some() && !ping::can_ping(&event.kind) {
            return;
        }
        let was = self.seen.lock().ok().and_then(|mut s| s.insert(key, code.clone()));
        let Some((kind, code, need)) = now else { return };
        if was.flatten().as_deref() == Some(code.as_str()) || view.automation.is_some() {
            return;
        }
        let prefs = self.prefs();
        if !prefs.wants(kind) || repos.companion.prefs().is_muted(repo, event.feature_id.as_str()) {
            return;
        }
        let repo_name = std::path::Path::new(tl_core::remote::split_key(repo).map(|(_, p)| p).unwrap_or(repo)).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| repo.to_string());
        let p = Ping { repo: repo.to_string(), repo_name, feature: event.feature_id.to_string(), title: view.title.clone(), kind, need, link: ping::link(repo, event.feature_id.as_str()) };
        self.queue(repos, p, prefs.debounce_secs);
    }

    /// A pull request's checks failed, or it became ready to merge: told like a feature that needs you, to the same places.
    pub fn checks(self: &Arc<Self>, repos: &Arc<Repos>, repo: &str, notice: &tl_core::ci::CiNotice) {
        let kind = if notice.kind == tl_core::ci::CiNoticeKind::Failed { PingKind::Failed } else { PingKind::Ship };
        let prefs = self.prefs();
        if !prefs.wants(kind) {
            return;
        }
        let repo_name = std::path::Path::new(repo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| repo.to_string());
        let p = Ping { repo: repo.to_string(), repo_name, feature: format!("#{}", notice.number), title: notice.title.clone(), kind, need: notice.text(), link: notice.url.clone() };
        self.queue(repos, p, prefs.debounce_secs);
    }

    fn queue(self: &Arc<Self>, repos: &Arc<Repos>, p: Ping, debounce: u32) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.retain(|q| !(q.repo == p.repo && q.feature == p.feature));
            pending.push(p);
        }
        if self.flushing.swap(true, Ordering::SeqCst) {
            return;
        }
        let (me, weak) = (self.clone(), Arc::downgrade(repos));
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(u64::from(debounce)));
            me.flushing.store(false, Ordering::SeqCst);
            let burst: Vec<Ping> = me.pending.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default();
            if let Some(repos) = weak.upgrade() {
                me.deliver(&repos, &burst, false);
            }
        });
    }

    /// Sends a burst to every place that is on, unless it is quiet hours or pings are paused. A test goes out whatever the hour.
    pub fn deliver(&self, repos: &Repos, burst: &[Ping], test: bool) -> PingSent {
        let prefs = self.prefs();
        let mut sent = PingSent { at_ms: now_ms(), count: burst.len() as u32, delivered: Vec::new(), failed: Vec::new() };
        if burst.is_empty() || (!test && (prefs.quiet_at(minute_now()) || prefs.paused_at(sent.at_ms))) {
            return sent;
        }
        if prefs.mac && repos.clients.load(Ordering::Relaxed) == 0 {
            let (title, body) = match burst {
                [one] => (ping::headline(one), one.need.clone()),
                _ => (t!("{} features are waiting on you", "기능 {}개가 확인을 기다려요", burst.len()), burst.iter().map(|p| format!("{} · {}", p.feature, p.need)).collect::<Vec<_>>().join("\n")),
            };
            crate::notify::post_text(&title, &body);
            sent.delivered.push(PingTarget::Mac);
        }
        let mut outcome = |target: PingTarget, r: Result<(), String>| match r {
            Ok(()) => sent.delivered.push(target),
            Err(error) => {
                eprintln!("threadline-daemon: ping to {target:?} failed: {error}");
                sent.failed.push(PingFailure { target, error });
            }
        };
        if prefs.discord {
            outcome(PingTarget::Discord, post_hook(PingTarget::Discord, json!({ "content": ping::compose(PingTarget::Discord, burst), "allowed_mentions": { "parse": [] } })));
        }
        if prefs.slack {
            let text = ping::compose(PingTarget::Slack, burst);
            let r = match prefs.slack_via {
                SlackVia::Webhook => post_hook(PingTarget::Slack, json!({ "text": text, "unfurl_links": false })),
                SlackVia::Bot if prefs.slack_channel.is_empty() => Err(t!("Pick the Slack channel the bot posts in.", "봇이 글을 올릴 Slack 채널을 정해 주세요.")),
                SlackVia::Bot => repos.bots().and_then(|b| b.post_text(BotKind::Slack, &prefs.slack_channel, &text).map_err(|e| e.to_string())),
            };
            outcome(PingTarget::Slack, r);
        }
        if let Ok(mut last) = self.last.lock() {
            *last = Some(sent.clone());
        }
        sent
    }

    /// What needs you and what is blocked in every recent repository, and how much finished in the last day.
    pub fn brief(&self, repos: &Repos) -> Brief {
        let since = now_ms() - 24 * 60 * 60 * 1000;
        let muted = repos.companion.prefs();
        let mut brief = Brief::default();
        for info in repos.recent() {
            let Ok(app) = repos.get(&info.path) else { continue };
            brief.finished += app.finished().map(|f| f.iter().filter(|x| x.at_ms >= since).count() as u32).unwrap_or(0);
            for f in app.list_features().unwrap_or_default() {
                if f.automation.is_some() || muted.is_muted(&info.path, f.id.as_str()) {
                    continue;
                }
                let Some((kind, _, need)) = ping::waiting_on_you(&f) else { continue };
                let p = Ping { repo: info.path.clone(), repo_name: info.name.clone(), feature: f.id.to_string(), title: f.title.clone(), kind, need, link: ping::link(&info.path, f.id.as_str()) };
                if kind == PingKind::Failed {
                    brief.blocked.push(p);
                } else {
                    brief.needs.push(p);
                }
            }
        }
        brief.sorted()
    }

    /// Sends the brief to every place that is on, whatever the hour: you picked the time.
    pub fn send_brief(&self, repos: &Repos) -> PingSent {
        let prefs = self.prefs();
        let brief = self.brief(repos);
        let mut sent = PingSent { at_ms: now_ms(), count: (brief.needs.len() + brief.blocked.len()) as u32, delivered: Vec::new(), failed: Vec::new() };
        if prefs.mac {
            crate::notify::post_text(&brief.title(), &brief.text(PingTarget::Mac, 4).lines().skip(1).collect::<Vec<_>>().join("\n"));
            sent.delivered.push(PingTarget::Mac);
        }
        let mut outcome = |target: PingTarget, r: Result<(), String>| match r {
            Ok(()) => sent.delivered.push(target),
            Err(error) => sent.failed.push(PingFailure { target, error }),
        };
        if prefs.discord {
            outcome(PingTarget::Discord, post_hook(PingTarget::Discord, json!({ "content": brief.text(PingTarget::Discord, 10), "allowed_mentions": { "parse": [] } })));
        }
        if prefs.slack {
            let text = brief.text(PingTarget::Slack, 10);
            let r = match prefs.slack_via {
                SlackVia::Webhook => post_hook(PingTarget::Slack, json!({ "text": text, "unfurl_links": false })),
                SlackVia::Bot => repos.bots().and_then(|b| b.post_text(BotKind::Slack, &prefs.slack_channel, &text).map_err(|e| e.to_string())),
            };
            outcome(PingTarget::Slack, r);
        }
        sent
    }

    /// A sample ping to one place, so you can see it arrive.
    pub fn test(&self, repos: &Repos, target: PingTarget) -> Result<PingSent, String> {
        let sample = Ping {
            repo: String::new(),
            repo_name: "threadline".into(),
            feature: "FEAT-0".into(),
            title: t!("Test ping", "테스트 알림"),
            kind: PingKind::Question,
            need: t!("This is how Threadline tells you a feature is waiting on you.", "기능이 확인을 기다릴 때 이렇게 알려 드려요."),
            link: "threadline://open".into(),
        };
        let r = match target {
            PingTarget::Mac => {
                crate::notify::post_text(&ping::headline(&sample), &sample.need);
                Ok(())
            }
            PingTarget::Discord => post_hook(target, json!({ "content": ping::compose(target, std::slice::from_ref(&sample)), "allowed_mentions": { "parse": [] } })),
            PingTarget::Slack => {
                let prefs = self.prefs();
                let text = ping::compose(target, std::slice::from_ref(&sample));
                if prefs.slack_via == SlackVia::Bot {
                    if prefs.slack_channel.is_empty() {
                        Err(t!("Pick the Slack channel the bot posts in.", "봇이 글을 올릴 Slack 채널을 정해 주세요."))
                    } else {
                        repos.bots().and_then(|b| b.post_text(BotKind::Slack, &prefs.slack_channel, &text).map_err(|e| e.to_string()))
                    }
                } else {
                    post_hook(target, json!({ "text": text }))
                }
            }
        };
        r.map(|()| PingSent { at_ms: now_ms(), count: 1, delivered: vec![target], failed: Vec::new() })
    }
}

/// Posts to a saved webhook. Errors are scrubbed of the address, which is a secret.
fn post_hook(target: PingTarget, body: Value) -> Result<(), String> {
    let url = hook(target).ok_or_else(|| t!("No webhook address is saved.", "저장된 웹훅 주소가 없어요."))?;
    call(&Curl, Request::new("POST", url.clone()).json(body)).map(|_| ()).map_err(|e| ping::scrub(&e.0, &url))
}

/// Sends the daily brief once a day at the chosen minute.
pub fn brief_daily(pings: Arc<Pings>, repos: &Arc<Repos>) {
    let weak = Arc::downgrade(repos);
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(20));
        let Some(at) = pings.prefs().brief_at else { continue };
        let today = chrono::Local::now().date_naive();
        if minute_now() != at || pings.briefed.lock().is_ok_and(|b| *b == Some(today)) {
            continue;
        }
        if let Ok(mut b) = pings.briefed.lock() {
            *b = Some(today);
        }
        let Some(repos) = weak.upgrade() else { break };
        pings.send_brief(&repos);
    });
}

/// Follows every repository's thread events from the daemon's own broadcast, so pings go out with no window open.
pub fn watch(pings: Arc<Pings>, repos: &Arc<Repos>) {
    let mut events = repos.events.subscribe();
    let weak = Arc::downgrade(repos);
    tokio::spawn(async move {
        loop {
            let line = match events.recv().await {
                Ok(line) => line,
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            };
            let about_checks = line.contains("\"kind\":\"ci\"");
            if !about_checks && !line.contains("\"kind\":\"thread\"") {
                continue;
            }
            let Some(value) = serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("event").cloned()) else { continue };
            if about_checks {
                if value["kind"] == "ci"
                    && let (Some(repo), Ok(notice)) = (value["repo"].as_str(), serde_json::from_value::<tl_core::ci::CiNotice>(value["notice"].clone()))
                    && let Some(repos) = weak.upgrade()
                {
                    pings.checks(&repos, repo, &notice);
                }
                continue;
            }
            let (Some(repo), Ok(event)) = (value.get("repo").and_then(Value::as_str).map(str::to_string), serde_json::from_value::<tl_core::Event>(value["event"].clone())) else { continue };
            if !ping::may_change(&event.kind) {
                continue;
            }
            let (pings, weak) = (pings.clone(), weak.clone());
            tokio::task::spawn_blocking(move || {
                if let Some(repos) = weak.upgrade() {
                    pings.consider(&repos, &repo, &event);
                }
            });
        }
    });
}
