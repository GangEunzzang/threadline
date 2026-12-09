use crate::handler::handle;
use crate::repos::Repos;
use std::path::PathBuf;
use std::sync::Arc;
use tl_api::{split_request, ServerMessage};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

pub fn socket_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("daemon.sock")
}

pub async fn serve(data_dir: PathBuf) -> Result<(), String> {
    let sock = socket_path(&data_dir);
    if UnixStream::connect(&sock).await.is_ok() {
        eprintln!("threadline-daemon: already running at {}", sock.display());
        return Ok(());
    }
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).map_err(|e| format!("bind {}: {e}", sock.display()))?;
    eprintln!("threadline-daemon: listening on {}", sock.display());
    let repos = Arc::new(Repos::new(data_dir));
    watch_pull_requests(repos.clone());
    let counted = Arc::downgrade(&repos);
    repos.machine.watch(move || counted.upgrade().map(|r| r.running()).unwrap_or(0));
    loop {
        let (stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
        tokio::spawn(connection(stream, repos.clone()));
    }
}

/// Open pull requests are checked from here, so a merge on GitHub lands in the thread even with no screen open.
fn watch_pull_requests(repos: Arc<Repos>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(15));
        for app in repos.apps() {
            app.poll_prs();
        }
    });
}

async fn connection(stream: UnixStream, repos: Arc<Repos>) {
    let (read, mut write) = stream.into_split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let mut events = repos.events.subscribe();
    let event_tx = tx.clone();
    let forward = tokio::spawn(async move {
        while let Ok(line) = events.recv().await {
            if event_tx.send(line).is_err() {
                break;
            }
        }
    });
    let writer = tokio::spawn(async move {
        while let Some(mut line) = rx.recv().await {
            line.push('\n');
            if write.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let repos = repos.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let reply = match split_request(&line) {
                Ok((id, req)) => {
                    let result = tokio::task::spawn_blocking(move || handle(&repos, req))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                    match result {
                        Ok(result) => ServerMessage::Reply { id, ok: true, result },
                        Err(err) => ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(err) },
                    }
                }
                Err(err) => ServerMessage::Reply { id: 0, ok: false, result: serde_json::Value::String(err) },
            };
            if let Ok(text) = serde_json::to_string(&reply) {
                let _ = tx.send(text);
            }
        });
    }
    forward.abort();
    writer.abort();
}
