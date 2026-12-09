use crate::handler::handle;
use crate::repos::Repos;
use std::path::PathBuf;
use std::sync::Arc;
use tl_api::{split_request, Request, ServerMessage};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{broadcast, mpsc};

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
    save_terminals_on_stop(repos.clone());
    let counted = Arc::downgrade(&repos);
    repos.machine.watch(move || counted.upgrade().map(|r| r.running()).unwrap_or(0));
    loop {
        let (stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
        tokio::spawn(connection(stream, repos.clone()));
    }
}

/// A daemon told to stop keeps its terminals' output on disk first.
fn save_terminals_on_stop(repos: Arc<Repos>) {
    use tokio::signal::unix::{signal, SignalKind};
    let (Ok(mut term), Ok(mut int), Ok(mut hup)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt()), signal(SignalKind::hangup())) else { return };
    tokio::spawn(async move {
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
            _ = hup.recv() => {}
        }
        repos.save_terminals();
        repos.remotes.shutdown();
        std::process::exit(0);
    });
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
        loop {
            match events.recv().await {
                Ok(line) => {
                    if event_tx.send(line).is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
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
    let (ordered_tx, mut ordered_rx) = mpsc::unbounded_channel::<(u64, Request)>();
    let ordered = {
        let repos = repos.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            while let Some((id, req)) = ordered_rx.recv().await {
                send(&tx, answer(repos.clone(), id, req).await);
            }
        })
    };
    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Ok(msg) = serde_json::from_str::<serde_json::Value>(&line)
            && let Some(host) = crate::remote::target(&msg)
        {
            pass_on(&repos, &tx, host, msg).await;
            continue;
        }
        match split_request(&line) {
            Ok((id, req)) if req.ordered() => {
                let _ = ordered_tx.send((id, req));
            }
            Ok((id, req)) => {
                let repos = repos.clone();
                let tx = tx.clone();
                tokio::spawn(async move { send(&tx, answer(repos, id, req).await) });
            }
            Err(err) => send(&tx, ServerMessage::Reply { id: 0, ok: false, result: serde_json::Value::String(err) }),
        }
    }
    forward.abort();
    ordered.abort();
    writer.abort();
}

/// Sent on in the order it came, so typing reaches a remote terminal in order; the reply is awaited apart.
async fn pass_on(repos: &Arc<Repos>, tx: &mpsc::UnboundedSender<String>, host: String, mut msg: serde_json::Value) {
    let Some(id) = msg.get("id").and_then(serde_json::Value::as_u64) else { return };
    let method = msg.get("method").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
    if let Some(obj) = msg.as_object_mut() {
        obj.remove("id");
    }
    if method == "open.in" {
        let repos = repos.clone();
        let tx = tx.clone();
        let params = msg.get("params").cloned().unwrap_or_default();
        tokio::spawn(async move {
            let reply = match repos.remotes.open_in(&host, params).await {
                Ok(result) => ServerMessage::Reply { id, ok: true, result },
                Err(err) => ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(err) },
            };
            send(&tx, reply);
        });
        return;
    }
    match repos.remotes.forward(&host, msg).await {
        Ok(rx) => {
            let repos = repos.clone();
            let tx = tx.clone();
            tokio::spawn(async move {
                let reply = match rx.await {
                    Ok((ok, mut result)) => {
                        repos.remotes.finish(&host, &method, &mut result).await;
                        if ok && method == "repo.open"
                            && let Ok(info) = serde_json::from_value::<tl_api::RepoInfo>(result.clone())
                        {
                            repos.remember(&info);
                        }
                        ServerMessage::Reply { id, ok, result }
                    }
                    Err(_) => ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(tl_core::t!("Lost the connection to the host.", "호스트와 연결이 끊겼어요.")) },
                };
                send(&tx, reply);
            });
        }
        Err(err) => send(tx, ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(err) }),
    }
}

async fn answer(repos: Arc<Repos>, id: u64, req: Request) -> ServerMessage {
    let result = tokio::task::spawn_blocking(move || handle(&repos, req)).await.unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(result) => ServerMessage::Reply { id, ok: true, result },
        Err(err) => ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(err) },
    }
}

fn send(tx: &mpsc::UnboundedSender<String>, reply: ServerMessage) {
    if let Ok(text) = serde_json::to_string(&reply) {
        let _ = tx.send(text);
    }
}
