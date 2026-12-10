//! `threadline live -- <command>`: serves the JPEG frames a command writes to stdout as an MJPEG stream on this Mac,
//! so a journey can show the app moving in Threadline's run panel.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Latest {
    seq: u64,
    frame: Vec<u8>,
    ended: bool,
}

type Shared = Arc<(Mutex<Latest>, Condvar)>;

/// Splits a byte stream of back-to-back JPEGs at their start and end markers.
#[derive(Default)]
pub struct Frames {
    buf: Vec<u8>,
}

impl Frames {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            let Some(start) = self.buf.windows(2).position(|w| w == [0xFF, 0xD8]) else {
                self.buf.clear();
                break;
            };
            let Some(end) = self.buf[start + 2..].windows(2).position(|w| w == [0xFF, 0xD9]).map(|e| start + 2 + e + 2) else {
                self.buf.drain(..start);
                break;
            };
            out.push(self.buf[start..end].to_vec());
            self.buf.drain(..end);
        }
        out
    }
}

pub fn run(command: &[String]) -> Result<String, String> {
    let (program, args) = command.split_first().ok_or("Name the command that writes JPEG frames, e.g. threadline live -- idb video-stream --format mjpeg --udid <udid>")?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Couldn't open a local port: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let url = format!("http://127.0.0.1:{port}/stream");
    let mut child = Command::new(program).args(args).stdout(Stdio::piped()).stdin(Stdio::null()).spawn().map_err(|e| format!("Couldn't start {program}: {e}"))?;
    let mut stdout = child.stdout.take().ok_or("no output from the command")?;
    if let Ok(dir) = std::env::var("THREADLINE_RUN_DIR") {
        let body = serde_json::json!({ "kind": "mjpeg", "url": url }).to_string();
        let _ = std::fs::write(std::path::Path::new(&dir).join("stream.json"), body);
    }
    println!("{url}");
    let _ = std::io::stdout().flush();
    let shared: Shared = Arc::new((Mutex::new(Latest::default()), Condvar::new()));
    let reader = shared.clone();
    std::thread::spawn(move || {
        let mut frames = Frames::default();
        let mut chunk = vec![0u8; 64 * 1024];
        while let Ok(n) = stdout.read(&mut chunk) {
            if n == 0 {
                break;
            }
            for f in frames.push(&chunk[..n]) {
                let (lock, cv) = &*reader;
                if let Ok(mut l) = lock.lock() {
                    l.seq += 1;
                    l.frame = f;
                }
                cv.notify_all();
            }
        }
        let (lock, cv) = &*reader;
        if let Ok(mut l) = lock.lock() {
            l.ended = true;
        }
        cv.notify_all();
    });
    let server = shared.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let s = server.clone();
            std::thread::spawn(move || serve(conn, &s));
        }
    });
    let status = child.wait().map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(200));
    if status.success() { Ok(String::new()) } else { Err(format!("{program} stopped: {status}")) }
}

fn serve(mut conn: TcpStream, shared: &Shared) {
    let mut request = String::new();
    let mut reader = BufReader::new(match conn.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    });
    while reader.read_line(&mut request).is_ok_and(|n| n > 0) {
        if request.ends_with("\r\n\r\n") || request.ends_with("\n\n") {
            break;
        }
    }
    let head = "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=frame\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n";
    if conn.write_all(head.as_bytes()).is_err() {
        return;
    }
    let _ = conn.set_nodelay(true);
    let (lock, cv) = &**shared;
    let mut seen = 0;
    loop {
        let frame = {
            let Ok(guard) = lock.lock() else { return };
            let Ok((l, _)) = cv.wait_timeout_while(guard, Duration::from_millis(500), |l| l.seq == seen && !l.ended) else { return };
            if l.ended && l.seq == seen {
                return;
            }
            seen = l.seq;
            l.frame.clone()
        };
        if frame.is_empty() {
            continue;
        }
        let part = format!("--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n", frame.len());
        if conn.write_all(part.as_bytes()).and_then(|_| conn.write_all(&frame)).and_then(|_| conn.write_all(b"\r\n")).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_back_to_back_jpegs_across_reads() {
        let a = [0xFF, 0xD8, 1, 2, 0xFF, 0xD9];
        let b = [0xFF, 0xD8, 3, 0xFF, 0xD9];
        let mut f = Frames::default();
        let mut all: Vec<u8> = vec![9, 9];
        all.extend(a);
        all.extend(b);
        let (x, y) = all.split_at(5);
        let mut got = f.push(x);
        got.extend(f.push(y));
        assert_eq!(got, vec![a.to_vec(), b.to_vec()]);
        assert!(f.push(&[0xFF, 0xD8, 7]).is_empty());
        assert_eq!(f.push(&[0xFF, 0xD9]), vec![vec![0xFF, 0xD8, 7, 0xFF, 0xD9]]);
    }
}
