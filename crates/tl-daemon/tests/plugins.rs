//! Plugins against a real daemon: they start as child processes, connect over its socket with their token,
//! get only the methods their permissions open, and draw their panel. Needs `node` on PATH.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Daemon {
    child: Child,
    data: PathBuf,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

fn daemon(name: &str) -> Daemon {
    let data = std::env::temp_dir().join(format!("tl-plugins-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("data dir");
    let child = Command::new(env!("CARGO_BIN_EXE_threadline-daemon"))
        .env("THREADLINE_DATA_DIR", &data)
        .env("THREADLINE_PATH_READY", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("starts the daemon");
    let deadline = Instant::now() + Duration::from_secs(20);
    while UnixStream::connect(data.join("daemon.sock")).is_err() {
        assert!(Instant::now() < deadline, "daemon never listened");
        std::thread::sleep(Duration::from_millis(50));
    }
    Daemon { child, data }
}

struct Conn {
    write: UnixStream,
    read: BufReader<UnixStream>,
    next: u64,
}

impl Conn {
    fn open(data: &Path) -> Self {
        let s = UnixStream::connect(data.join("daemon.sock")).expect("connects");
        s.set_read_timeout(Some(Duration::from_secs(20))).expect("timeout");
        Self { read: BufReader::new(s.try_clone().expect("clone")), write: s, next: 1 }
    }

    fn call(&mut self, method: &str, params: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = if params.is_null() { json!({ "id": id, "method": method }) } else { json!({ "id": id, "method": method, "params": params }) };
        writeln!(self.write, "{msg}").expect("writes");
        loop {
            let mut line = String::new();
            self.read.read_line(&mut line).expect("reads");
            let v: Value = serde_json::from_str(&line).expect("json");
            if v["id"] == id {
                return (v["ok"] == true, v["result"].clone());
            }
        }
    }
}

fn node() -> bool {
    Command::new("node").arg("--version").output().is_ok_and(|o| o.status.success())
}

fn until(conn: &mut Conn, what: &str, ok: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let (_, list) = conn.call("plugins.list", Value::Null);
        if let Some(p) = list.as_array().and_then(|l| l.first()).filter(|p| ok(p)) {
            return p.clone();
        }
        assert!(Instant::now() < deadline, "{what}: {list}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn the_example_plugin_connects_draws_its_panel_and_runs_its_command() {
    if !node() {
        eprintln!("skipped: node isn't installed");
        return;
    }
    let d = daemon("example");
    let mut app = Conn::open(&d.data);
    let (ok, added) = app.call("plugins.add_example", Value::Null);
    assert!(ok, "{added}");
    assert_eq!(added["enabled"], false, "a plugin starts switched off");
    assert_eq!(added["state"], "off");
    let (ok, _) = app.call("plugins.enable", json!({ "id": "feature-pulse", "enabled": true }));
    assert!(ok);
    let running = until(&mut app, "the plugin connects and sets its panel", |p| p["state"] == "running" && p["panel"]["nodes"].as_array().is_some_and(|n| !n.is_empty()));
    assert_eq!(running["panel"]["title"], "Feature pulse");
    assert!(running["log"].as_str().unwrap_or_default().contains("connected as feature-pulse"));
    let first = running["panel"]["updated_ms"].as_i64().unwrap_or_default();

    std::thread::sleep(Duration::from_millis(20));
    let (ok, err) = app.call("plugins.run", json!({ "id": "feature-pulse", "command": "refresh" }));
    assert!(ok, "{err}");
    until(&mut app, "the command redraws the panel", |p| p["panel"]["updated_ms"].as_i64().unwrap_or_default() > first);
    let (ok, err) = app.call("plugins.run", json!({ "id": "feature-pulse", "command": "rm-rf" }));
    assert!(!ok && err.as_str().unwrap_or_default().contains("rm-rf"), "only declared commands run");

    let (ok, _) = app.call("plugins.enable", json!({ "id": "feature-pulse", "enabled": false }));
    assert!(ok);
    until(&mut app, "switched off", |p| p["state"] == "off");
    let (ok, _) = app.call("plugins.remove", json!({ "id": "feature-pulse" }));
    assert!(ok);
    assert_eq!(app.call("plugins.list", Value::Null).1, json!([]));
}

#[test]
fn a_plugin_gets_only_what_its_permissions_open() {
    if !node() {
        eprintln!("skipped: node isn't installed");
        return;
    }
    let d = daemon("scope");
    let folder = d.data.join("probe-plugin");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(
        folder.join("threadline-plugin.json"),
        r#"{"id":"probe","name":"Probe","command":"node","args":["probe.mjs"],"permissions":["panel"],"panel":{"title":"Probe"}}"#,
    )
    .expect("manifest");
    std::fs::write(
        folder.join("probe.mjs"),
        r#"import net from "node:net";
const s = net.createConnection(process.env.THREADLINE_SOCKET);
let n = 1; const waiting = new Map(); let buf = "";
const call = (method, params) => new Promise((res) => { const id = n++; waiting.set(id, res); s.write(JSON.stringify({ id, method, params }) + "\n"); });
s.on("data", (c) => { buf += c; let i; while ((i = buf.indexOf("\n")) >= 0) { const m = JSON.parse(buf.slice(0, i)); buf = buf.slice(i + 1); if (waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); } } });
s.on("close", () => process.exit(0));
const bad = await call("plugin.hello", { token: "nope" });
const hello = await call("plugin.hello", { token: process.env.THREADLINE_PLUGIN_TOKEN });
const read = await call("features.list", { repo: "/" });
const write = await call("plugins.add", { folder: "/" });
await call("plugin.panel", { nodes: [{ type: "text", text: JSON.stringify({ bad: bad.ok, hello: hello.ok, read: read.result, write: write.result }) }] });
setInterval(() => {}, 1000);
"#,
    )
    .expect("script");
    let mut app = Conn::open(&d.data);
    let (ok, err) = app.call("plugins.add", json!({ "folder": folder }));
    assert!(ok, "{err}");
    app.call("plugins.enable", json!({ "id": "probe", "enabled": true }));
    let p = until(&mut app, "the probe reports", |p| p["panel"]["nodes"].as_array().is_some_and(|n| !n.is_empty()));
    let report: Value = serde_json::from_str(p["panel"]["nodes"][0]["text"].as_str().unwrap_or("{}")).expect("report");
    assert_eq!(report["bad"], false, "a wrong token is refused");
    assert_eq!(report["hello"], true);
    assert!(report["read"].as_str().unwrap_or_default().contains("features.list isn't allowed"), "{report}");
    assert!(report["write"].as_str().unwrap_or_default().contains("plugins.add isn't allowed"), "{report}");

    let (ok, _) = app.call("plugin.panel", json!({ "nodes": [] }));
    assert!(!ok, "the app's own connection can't pose as a plugin");
}

#[test]
fn a_plugin_that_crashes_is_shown_failed_with_its_output() {
    let d = daemon("crash");
    let folder = d.data.join("crashy");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("threadline-plugin.json"), r#"{"id":"crashy","name":"Crashy","command":"sh","args":["-c","echo boom >&2; exit 4"]}"#).expect("manifest");
    let mut app = Conn::open(&d.data);
    let (ok, err) = app.call("plugins.add", json!({ "folder": folder }));
    assert!(ok, "{err}");
    app.call("plugins.enable", json!({ "id": "crashy", "enabled": true }));
    let p = until(&mut app, "it gives up after a few tries", |p| p["state"] == "failed" && p["log"].as_str().unwrap_or_default().matches("boom").count() >= 4);
    assert!(p["error"].as_str().unwrap_or_default().contains('4'), "{p}");
    let (ok, err) = app.call("plugins.add", json!({ "folder": d.data }));
    assert!(!ok && err.as_str().unwrap_or_default().contains("threadline-plugin.json"));
}
