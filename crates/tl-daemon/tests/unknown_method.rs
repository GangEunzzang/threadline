use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn reply(lines: &mut impl Iterator<Item = std::io::Result<String>>, id: u64) -> serde_json::Value {
    for line in lines {
        let msg: serde_json::Value = serde_json::from_str(&line.expect("line")).expect("json");
        if msg.get("id").and_then(serde_json::Value::as_u64) == Some(id) {
            return msg;
        }
    }
    panic!("the connection closed before reply {id}");
}

#[test]
fn an_unknown_method_gets_an_error_for_its_id_and_the_connection_keeps_working() {
    let data = std::env::temp_dir().join(format!("tl-daemon-unknown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let mut child = Command::new(env!("CARGO_BIN_EXE_threadline-daemon"))
        .env("THREADLINE_DATA_DIR", &data)
        .env("THREADLINE_PATH_READY", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("starts the daemon");
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut socket = loop {
        if let Ok(s) = UnixStream::connect(data.join("daemon.sock")) {
            break s;
        }
        assert!(Instant::now() < deadline, "daemon never listened");
        std::thread::sleep(Duration::from_millis(50));
    };
    socket.set_read_timeout(Some(Duration::from_secs(10))).expect("timeout");
    let mut lines = BufReader::new(socket.try_clone().expect("clone")).lines();

    writeln!(socket, r#"{{"id":7,"method":"no.such_method","params":{{}}}}"#).expect("write");
    let bad = reply(&mut lines, 7);
    assert_eq!(bad["ok"], false);
    assert!(bad["result"].as_str().is_some_and(|m| !m.is_empty()), "says why: {bad}");

    writeln!(socket, r#"{{"id":8,"method":"daemon.info"}}"#).expect("write");
    let good = reply(&mut lines, 8);
    assert_eq!(good["ok"], true, "the same connection still answers: {good}");

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&data);
}
