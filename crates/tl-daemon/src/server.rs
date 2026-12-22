use crate::handler::handle;
use crate::repos::Repos;
use std::path::PathBuf;
use std::sync::Arc;
use tl_api::{split_request, Request, ServerMessage};
use tl_core::plugin::PluginManifest;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{broadcast, mpsc};

pub fn socket_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("daemon.sock")
}

/// The language the app last sent, so text written before it connects (CLI, bots, automations) follows it after a restart.
pub fn locale_file(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("locale")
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
    tl_core::i18n::set_korean(std::fs::read_to_string(locale_file(&data_dir)).is_ok_and(|l| l.trim() == "ko"));
    let repos = Arc::new(Repos::new(data_dir));
    repos.companion.attach(&repos);
    if repos.machine.prefs().start_at_login
        && let Err(e) = crate::login::sync(true, &repos.data_dir)
    {
        eprintln!("threadline-daemon: could not update the login item: {e}");
    }
    repos.capture_catch_up();
    watch_pull_requests(repos.clone());
    renew_sign_ins(repos.clone());
    crate::bots::start(&repos);
    run_automations(repos.clone());
    save_terminals_on_stop(repos.clone());
    crate::monitor::Monitor::watch(&repos);
    crate::pings::watch(repos.pings.clone(), &repos);
    crate::pings::brief_daily(repos.pings.clone(), &repos);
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
        repos.plugins.stop_all();
        repos.browsers.close_all();
        repos.stop_processes();
        std::process::exit(0);
    });
}

/// Open pull requests are checked from here, so a merge on GitHub lands in the thread even with no screen open.
fn watch_pull_requests(repos: Arc<Repos>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(15));
        for app in repos.apps() {
            app.poll_prs();
            app.poll_ci(false);
            repos.linear.follow(&app.repo().display().to_string(), || crate::linear::facts(&app), false);
            app.prepare_report_if_due();
            let _ = app.follow_code();
            app.follow_domains();
            app.follow_calls();
        }
    });
}

/// Browser sign-ins are renewed from here, so they stay good with no screen open.
fn renew_sign_ins(repos: Arc<Repos>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(10 * 60));
        repos.connections.refresh_due();
    });
}

/// Schedules are looked at from here, so automations run with the app closed.
fn run_automations(repos: Arc<Repos>) {
    std::thread::spawn(move || loop {
        let cap = repos.agents_at_once();
        for app in repos.automated() {
            let mut running = app.running_runs();
            app.tick_automations(&mut running, cap);
        }
        std::thread::sleep(std::time::Duration::from_secs(15));
    });
}

async fn connection(stream: UnixStream, repos: Arc<Repos>) {
    use std::sync::atomic::Ordering;
    repos.clients.fetch_add(1, Ordering::Relaxed);
    serve_client(stream, repos.clone()).await;
    repos.clients.fetch_sub(1, Ordering::Relaxed);
}

async fn serve_client(stream: UnixStream, repos: Arc<Repos>) {
    let (read, mut write) = stream.into_split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let mut events = repos.events.subscribe();
    let event_tx = tx.clone();
    let plugin: Arc<std::sync::Mutex<Option<PluginManifest>>> = Arc::default();
    let scoped = plugin.clone();
    let forward = tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(line) => {
                    // A plugin hears only what is sent to it, not the app's events.
                    if scoped.lock().map(|p| p.is_some()).unwrap_or(true) {
                        continue;
                    }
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
            let method = msg.get("method").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
            if let Some(m) = plugin.lock().ok().and_then(|p| p.clone())
                && !m.allows(&method)
            {
                let id = msg.get("id").and_then(serde_json::Value::as_u64).unwrap_or(0);
                send(&tx, ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(format!("{method} isn't allowed for {}; add the permission to its manifest", m.id)) });
                continue;
            }
            pass_on(&repos, &tx, host, msg).await;
            continue;
        }
        let parsed = split_request(&line);
        if let Ok((id, req)) = &parsed
            && let Some(reply) = plugin_request(&repos, &plugin, &tx, *id, req)
        {
            send(&tx, reply);
            continue;
        }
        match parsed {
            Ok((id, req)) if req.ordered() => {
                let _ = ordered_tx.send((id, req));
            }
            Ok((id, req)) => {
                let repos = repos.clone();
                let tx = tx.clone();
                tokio::spawn(async move { send(&tx, answer(repos, id, req).await) });
            }
            Err(err) => {
                // A caller waits on its own id, so an unknown method still answers that id.
                let id = serde_json::from_str::<serde_json::Value>(&line).ok().and_then(|v| v.get("id").and_then(serde_json::Value::as_u64)).unwrap_or(0);
                send(&tx, ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(err) });
            }
        }
    }
    if let Some(manifest) = plugin.lock().ok().and_then(|p| p.clone()) {
        repos.plugins.disconnected(&manifest.id);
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

/// Answers what only a plugin connection may ask, and refuses what its permissions don't cover. None: handle it as usual.
fn plugin_request(repos: &Repos, plugin: &std::sync::Mutex<Option<PluginManifest>>, tx: &mpsc::UnboundedSender<String>, id: u64, req: &Request) -> Option<ServerMessage> {
    let reply = |r: Result<serde_json::Value, String>| match r {
        Ok(result) => ServerMessage::Reply { id, ok: true, result },
        Err(err) => ServerMessage::Reply { id, ok: false, result: serde_json::Value::String(err) },
    };
    let current = plugin.lock().ok()?.clone();
    match (req, current) {
        (Request::PluginHello { token }, None) => Some(reply(match repos.plugins.hello(token, tx.clone()) {
            Some(manifest) => {
                let hello = tl_api::PluginHello { id: manifest.id.clone(), permissions: manifest.permissions.clone() };
                if let Ok(mut p) = plugin.lock() {
                    *p = Some(manifest);
                }
                serde_json::to_value(hello).map_err(|e| e.to_string())
            }
            None => Err("unknown plugin token".into()),
        })),
        (Request::PluginHello { .. }, Some(_)) => Some(reply(Err("this connection already said hello".into()))),
        (Request::PluginPanel { nodes }, Some(m)) if m.allows("plugin.panel") => Some(reply(repos.plugins.set_panel(&m.id, nodes.clone()).map(|_| serde_json::Value::Null))),
        (_, Some(m)) if !m.allows(&req.method()) => Some(reply(Err(format!("{} isn't allowed for {}; add the permission to its manifest", req.method(), m.id)))),
        _ => None,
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
