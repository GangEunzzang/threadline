use crate::repos::{Repos, SystemClock};
use std::sync::Arc;
use std::time::Duration;
use tl_api::{DaemonEvent, ServerMessage};
use tl_app::bots::BotDesk;
use tl_core::ports::BotChannel;

/// Starts the bots: one loop takes in what people asked, another posts what happened to their features.
pub fn start(repos: &Arc<Repos>) {
    let weak = Arc::downgrade(repos);
    let open: tl_app::bots::Opener = Arc::new(move |path: &str| weak.upgrade().ok_or_else(|| "stopping".to_string())?.get(path));
    let tx = repos.events.clone();
    let changed = Arc::new(move || {
        if let Ok(line) = serde_json::to_string(&ServerMessage::Event { event: DaemonEvent::Bots }) {
            let _ = tx.send(line);
        }
    });
    let channels: Vec<Arc<dyn BotChannel>> = vec![
        Arc::new(tl_bots::SlackBot::new()),
        Arc::new(tl_bots::GithubBot::new(&repos.data_dir)),
        Arc::new(tl_bots::LinearBot::new(&repos.data_dir)),
    ];
    let counted = Arc::downgrade(repos);
    let at_once = Arc::new(move || counted.upgrade().map(|r| r.agents_at_once()).unwrap_or(1));
    let desk = Arc::new(BotDesk::new(channels, Arc::new(tl_bots::FileBook::new(&repos.data_dir)), open, Arc::new(SystemClock), changed, at_once));
    if repos.desk.set(desk.clone()).is_err() {
        return;
    }
    let ticking = desk.clone();
    std::thread::spawn(move || loop {
        ticking.tick();
        std::thread::sleep(Duration::from_secs(1));
    });
    let mut events = repos.events.subscribe();
    std::thread::spawn(move || loop {
        match events.blocking_recv() {
            Ok(line) => {
                if !line.contains("\"thread\"") {
                    continue;
                }
                if let Ok(ServerMessage::Event { event: DaemonEvent::Thread { repo, event } }) = serde_json::from_str::<ServerMessage>(&line) {
                    desk.follow(&repo, &event);
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
        }
    });
}
