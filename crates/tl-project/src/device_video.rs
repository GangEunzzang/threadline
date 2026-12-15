//! Live video of the simulator or Android device a run drives, captured as H.264 and served on this Mac's loopback.
//! iOS: raw `idb video-stream --format rbga` frames encoded by ffmpeg with VideoToolbox, or `idb video-stream --format h264`
//! without ffmpeg. Android: `adb exec-out screenrecord --output-format=h264`.
//! One capture per device, shared by every viewer and by back-to-back runs; it starts with the first viewer and stops a little after the last.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tl_core::evidence::{device_id, LiveStream};

const FPS: &str = "30";
/// How long a capture outlives its last viewer, so the next run on the same device picks it straight up.
const LINGER: Duration = Duration::from_secs(4);
/// A device's booted state is asked again after this long.
const SEEN_FOR: Duration = Duration::from_secs(5);
/// Bytes kept since the last key frame for viewers who join late; past this they wait for the next key frame.
const MAX_GOP: usize = 24 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Ios,
    Android,
}

/// One H.264 access unit: a whole picture, with the stream's parameter sets in front of each key frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub key: bool,
    pub data: Vec<u8>,
}

/// Cuts an Annex B byte stream into access units. A unit is complete when the next one starts, or on `flush` once the
/// capture pauses, so a frame is sent as soon as it arrives instead of one frame late.
#[derive(Default)]
pub struct AccessUnits {
    buf: Vec<u8>,
    unit: Vec<u8>,
    has_picture: bool,
    has_params: bool,
    key: bool,
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
}

fn start_code(b: &[u8], from: usize) -> Option<usize> {
    b.get(from..)?.windows(3).position(|w| w == [0, 0, 1]).map(|p| from + p)
}

/// A NAL unit's type and whether its slice starts a picture (first_mb_in_slice is 0), from the bytes after its start code.
fn header(nal: &[u8]) -> Option<(u8, bool)> {
    let head = if nal.starts_with(&[0, 0, 0, 1]) { 4 } else if nal.starts_with(&[0, 0, 1]) { 3 } else { return None };
    let kind = nal.get(head)? & 0x1f;
    let first_slice = nal.get(head + 1).is_some_and(|b| b & 0x80 != 0);
    Some((kind, first_slice))
}

impl AccessUnits {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Unit> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        let Some(first) = start_code(&self.buf, 0) else {
            let keep = self.buf.len().saturating_sub(3);
            self.buf.drain(..keep);
            return out;
        };
        let mut at = if first > 0 && self.buf[first - 1] == 0 { first - 1 } else { first };
        while let Some(next) = start_code(&self.buf, at + 3) {
            let end = if next > at + 3 && self.buf[next - 1] == 0 { next - 1 } else { next };
            let nal = self.buf[at..end].to_vec();
            self.nal(nal, &mut out);
            at = end;
        }
        self.buf.drain(..at);
        if let Some((kind, first_slice)) = header(&self.buf)
            && self.starts_unit(kind, first_slice)
        {
            out.extend(self.finish());
        }
        out
    }

    /// Takes what is buffered as finished: the capture has paused, so the last picture is whole.
    pub fn flush(&mut self) -> Vec<Unit> {
        let mut out = Vec::new();
        if (self.buf.starts_with(&[0, 0, 1]) || self.buf.starts_with(&[0, 0, 0, 1])) && self.buf.len() > 4 {
            let nal = std::mem::take(&mut self.buf);
            self.nal(nal, &mut out);
        }
        out.extend(self.finish());
        out
    }

    /// Whether a NAL unit of this kind begins the next picture, which ends the current one.
    fn starts_unit(&self, kind: u8, first_slice: bool) -> bool {
        self.has_picture && (matches!(kind, 6..=9) || (matches!(kind, 1 | 5) && first_slice))
    }

    fn nal(&mut self, nal: Vec<u8>, out: &mut Vec<Unit>) {
        let Some((kind, first_slice)) = header(&nal) else { return };
        let picture = matches!(kind, 1 | 5);
        if self.starts_unit(kind, first_slice) {
            out.extend(self.finish());
        }
        match kind {
            7 => {
                self.sps = Some(nal.clone());
                self.has_params = true;
            }
            8 => self.pps = Some(nal.clone()),
            _ => {}
        }
        if kind == 5
            && !self.has_params
            && let (Some(sps), Some(pps)) = (&self.sps, &self.pps)
        {
            self.unit.extend_from_slice(sps);
            self.unit.extend_from_slice(pps);
            self.has_params = true;
        }
        self.unit.extend_from_slice(&nal);
        self.has_picture |= picture;
        self.key |= kind == 5;
    }

    fn finish(&mut self) -> Option<Unit> {
        let had = self.has_picture;
        let unit = Unit { key: self.key, data: std::mem::take(&mut self.unit) };
        self.has_picture = false;
        self.has_params = false;
        self.key = false;
        had.then_some(unit)
    }
}

/// How a unit goes on the wire: 4-byte big-endian length, a key flag byte, then the Annex B bytes.
pub fn frame(unit: &Unit) -> Vec<u8> {
    let mut out = Vec::with_capacity(unit.data.len() + 5);
    out.extend_from_slice(&(unit.data.len() as u32).to_be_bytes());
    out.push(unit.key as u8);
    out.extend_from_slice(&unit.data);
    out
}

#[derive(Default)]
struct FeedState {
    /// Units since the last key frame, the first being `first_seq`.
    gop: Vec<Arc<Unit>>,
    gop_bytes: usize,
    first_seq: u64,
    viewers: usize,
    left_at: Option<Instant>,
    capturing: bool,
    /// The capture couldn't start or kept dying; viewers are told the stream ended.
    failed: bool,
}

impl FeedState {
    /// The units a viewer at `next` gets now. One that fell behind a key frame starts at that key frame, never at a
    /// delta frame whose references it skipped.
    fn after(&self, next: &mut u64) -> Vec<Arc<Unit>> {
        if *next < self.first_seq {
            *next = self.first_seq;
        }
        let units = self.gop.get((*next - self.first_seq) as usize..).map(<[Arc<Unit>]>::to_vec).unwrap_or_default();
        *next += units.len() as u64;
        units
    }
}

#[derive(Default)]
struct Feed {
    state: Mutex<FeedState>,
    changed: Condvar,
}

impl Feed {
    fn add(&self, unit: Unit) {
        let Ok(mut s) = self.state.lock() else { return };
        let size = unit.data.len();
        if unit.key {
            s.first_seq += s.gop.len() as u64;
            s.gop.clear();
            s.gop_bytes = 0;
        } else if s.gop.is_empty() || s.gop_bytes + size > MAX_GOP {
            s.first_seq += s.gop.len() as u64;
            s.gop.clear();
            s.gop_bytes = 0;
            drop(s);
            self.changed.notify_all();
            return;
        }
        s.gop_bytes += size;
        s.gop.push(Arc::new(unit));
        drop(s);
        self.changed.notify_all();
    }

    fn unwatched_for(&self) -> Option<Duration> {
        let s = self.state.lock().ok()?;
        if s.viewers > 0 { None } else { Some(s.left_at.map_or(LINGER, |t| t.elapsed())) }
    }
}

struct Devices {
    port: u16,
    feeds: Mutex<HashMap<String, Arc<Feed>>>,
    seen: Mutex<HashMap<String, (Instant, Option<Platform>)>>,
}

static DEVICES: OnceLock<Option<Arc<Devices>>> = OnceLock::new();

/// The video stream for a device this Mac can capture right now, or `None` so the run keeps its screenshots.
pub fn stream(device: &str) -> Option<LiveStream> {
    if !device_id(device) {
        return None;
    }
    let d = DEVICES.get_or_init(Devices::start).clone()?;
    d.platform(device)?;
    Some(LiveStream { kind: "h264".into(), url: format!("http://127.0.0.1:{}/device/{device}", d.port) })
}

fn on_path(tool: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(tool)).find(|p| p.is_file())
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The SDK's adb, which an app opened from Finder doesn't have on its PATH, else whatever `adb` the PATH has.
fn adb() -> String {
    tl_core::android::find_sdk().and_then(|s| tl_core::android::sdk_tool(&s, "adb")).map(|p| p.display().to_string()).unwrap_or_else(|| "adb".into())
}

fn detect(device: &str) -> Option<Platform> {
    if on_path("idb").is_some() && output("xcrun", &["simctl", "list", "devices", "booted"]).is_some_and(|o| o.contains(&format!("({device}) (Booted)"))) {
        return Some(Platform::Ios);
    }
    let adb = output(&adb(), &["devices"])?;
    adb.lines().any(|l| l.split_whitespace().collect::<Vec<_>>() == [device, "device"]).then_some(Platform::Android)
}

impl Devices {
    fn start() -> Option<Arc<Devices>> {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        let d = Arc::new(Devices { port, feeds: Mutex::default(), seen: Mutex::default() });
        let server = d.clone();
        std::thread::Builder::new()
            .name("device-video".into())
            .spawn(move || {
                for conn in listener.incoming().flatten() {
                    let d = server.clone();
                    let _ = std::thread::Builder::new().name("device-video-viewer".into()).spawn(move || d.serve(conn));
                }
            })
            .ok()?;
        Some(d)
    }

    fn platform(&self, device: &str) -> Option<Platform> {
        if let Some((at, p)) = self.seen.lock().ok()?.get(device).copied()
            && at.elapsed() < SEEN_FOR
        {
            return p;
        }
        let p = detect(device);
        self.seen.lock().ok()?.insert(device.to_string(), (Instant::now(), p));
        p
    }

    fn serve(self: Arc<Self>, mut conn: TcpStream) {
        let Some(device) = request_path(&conn).and_then(|p| p.strip_prefix("/device/").map(String::from)).filter(|d| device_id(d)) else {
            let _ = conn.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n");
            return;
        };
        let Some(platform) = self.platform(&device) else {
            let _ = conn.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n");
            return;
        };
        let head = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n";
        if conn.write_all(head.as_bytes()).is_err() {
            return;
        }
        let _ = conn.set_nodelay(true);
        let feed = self.feeds.lock().map(|mut f| f.entry(device.clone()).or_default().clone());
        let Ok(feed) = feed else { return };
        let start = {
            let Ok(mut s) = feed.state.lock() else { return };
            s.viewers += 1;
            s.failed = false;
            let start = !s.capturing;
            s.capturing = true;
            start
        };
        if start {
            let (feed, device) = (feed.clone(), device.clone());
            let _ = std::thread::Builder::new().name("device-video-capture".into()).spawn(move || capture(&feed, platform, &device));
        }
        watch(&feed, &mut conn);
        if let Ok(mut s) = feed.state.lock() {
            s.viewers -= 1;
            if s.viewers == 0 {
                s.left_at = Some(Instant::now());
            }
        }
    }
}

fn request_path(conn: &TcpStream) -> Option<String> {
    let mut reader = BufReader::new(conn.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.strip_prefix("GET ")?.split_whitespace().next()?.split('?').next()?.to_string();
    let mut rest = String::new();
    while reader.read_line(&mut rest).is_ok_and(|n| n > 2) {
        rest.clear();
    }
    Some(path)
}

/// Sends what the feed has from its last key frame on, then each new unit; a viewer that falls a key frame behind skips ahead.
fn watch(feed: &Feed, conn: &mut TcpStream) {
    let mut next: u64 = 0;
    loop {
        let units: Vec<Arc<Unit>> = {
            let Ok(guard) = feed.state.lock() else { return };
            let Ok((s, _)) = feed.changed.wait_timeout_while(guard, Duration::from_millis(500), |s| !s.failed && s.first_seq + s.gop.len() as u64 <= next) else { return };
            if s.failed {
                return;
            }
            s.after(&mut next)
        };
        for unit in units {
            if conn.write_all(&frame(&unit)).is_err() {
                return;
            }
        }
    }
}

fn command(platform: Platform, device: &str) -> Command {
    match platform {
        Platform::Ios => {
            let mut c = Command::new("idb");
            c.args(["video-stream", "--format", "h264", "--fps", FPS, "--udid", device]);
            // idb is Python: a pipe gets its output in 8 KB blocks, which holds quiet frames back for a second.
            c.env("PYTHONUNBUFFERED", "1");
            c
        }
        Platform::Android => {
            let mut c = Command::new(adb());
            c.args(["-s", device, "exec-out", "screenrecord", "--output-format=h264", "-"]);
            c
        }
    }
}

/// Pictures a second of the raw iOS capture, read from idb and sent to the encoder at a steady pace. idb relays raw frames
/// through Python at about 130 MB/s at best; asked for more, it falls behind and the picture lags by seconds.
const RAW_FPS: u32 = 10;

/// A simulator screen in pixels. idb's raw frames pad it to whole 16-pixel blocks, in BGRA despite the format's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Screen {
    width: u32,
    height: u32,
}

impl Screen {
    /// From `idb describe --json`.
    fn described(json: &str) -> Option<Screen> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let d = v.get("screen_dimensions")?;
        let n = |k: &str| d.get(k)?.as_u64().and_then(|x| u32::try_from(x).ok()).filter(|x| *x > 0);
        Some(Screen { width: n("width")?, height: n("height")? })
    }

    fn padded(self) -> (u32, u32) {
        (self.width.div_ceil(16) * 16, self.height.div_ceil(16) * 16)
    }

    fn frame_bytes(self) -> usize {
        let (w, h) = self.padded();
        w as usize * h as usize * 4
    }

    /// ffmpeg turning raw frames into H.264 with VideoToolbox: half size, a key frame every second.
    fn encoder_args(self) -> Vec<String> {
        let (pw, ph) = self.padded();
        let fps = RAW_FPS.to_string();
        let half = (self.width / 2 + 1) & !1;
        let mut args: Vec<String> = ["-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "bgra"].map(String::from).to_vec();
        args.extend(["-s".into(), format!("{pw}x{ph}"), "-r".into(), fps.clone(), "-i".into(), "-".into()]);
        args.extend(["-vf".into(), format!("crop={}:{}:0:0,scale={half}:-2", self.width, self.height)]);
        args.extend(["-c:v", "h264_videotoolbox", "-realtime", "1", "-bf", "0"].map(String::from));
        // Without -flush_packets ffmpeg holds small pictures of a still screen in its 32 KB output buffer for seconds.
        args.extend(["-g".into(), fps, "-b:v".into(), "4M".into(), "-flush_packets".into(), "1".into(), "-f".into(), "h264".into(), "-".into()]);
        args
    }
}

/// The newest raw frame, which the encoder side takes; frames it didn't take in time are dropped.
#[derive(Default)]
struct Latest {
    frame: Mutex<(Option<Vec<u8>>, bool)>,
    changed: Condvar,
}

/// Reads whole frames from idb, keeping only the newest.
fn read_frames(mut from: impl Read, size: usize, latest: &Latest) {
    let mut buf = vec![0u8; size];
    while from.read_exact(&mut buf).is_ok() {
        let Ok(mut slot) = latest.frame.lock() else { break };
        let old = slot.0.replace(std::mem::take(&mut buf));
        buf = old.unwrap_or_else(|| vec![0u8; size]);
        drop(slot);
        latest.changed.notify_all();
    }
    if let Ok(mut slot) = latest.frame.lock() {
        slot.1 = true;
    }
    latest.changed.notify_all();
}

/// Writes the newest frame to the encoder at a steady RAW_FPS, again when nothing new came, so pictures go out evenly.
fn pace_frames(mut to: impl Write, latest: &Latest) {
    let period = Duration::from_secs(1) / RAW_FPS;
    let mut current: Option<Vec<u8>> = None;
    let mut next = Instant::now();
    loop {
        {
            let Ok(slot) = latest.frame.lock() else { return };
            let Ok(mut slot) = latest.changed.wait_while(slot, |s| current.is_none() && s.0.is_none() && !s.1) else { return };
            if slot.1 {
                return;
            }
            if let Some(f) = slot.0.take() {
                current = Some(f);
            }
        }
        let Some(frame) = current.as_ref() else { continue };
        if to.write_all(frame).is_err() {
            return;
        }
        next += period;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
}

/// A raw iOS capture encoded by ffmpeg: clean pictures, where `idb video-stream --format h264` smears after motion until
/// its next key frame, 6–10 s later. Needs ffmpeg and the screen's size.
fn raw_capture(device: &str) -> Option<(Vec<Child>, ChildStdout)> {
    on_path("ffmpeg")?;
    let screen = Screen::described(&output("idb", &["describe", "--udid", device, "--json"])?)?;
    let mut idb = Command::new("idb")
        .args(["video-stream", "--format", "rbga", "--fps", &RAW_FPS.to_string(), "--udid", device])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let Ok(mut ffmpeg) = Command::new("ffmpeg").args(screen.encoder_args()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        stop(&mut idb);
        return None;
    };
    let (Some(raw), Some(to), Some(out)) = (idb.stdout.take(), ffmpeg.stdin.take(), ffmpeg.stdout.take()) else {
        stop(&mut idb);
        stop(&mut ffmpeg);
        return None;
    };
    let latest = Arc::new(Latest::default());
    let l = latest.clone();
    let _ = std::thread::Builder::new().name("device-video-raw".into()).spawn(move || read_frames(raw, screen.frame_bytes(), &l));
    let _ = std::thread::Builder::new().name("device-video-pace".into()).spawn(move || pace_frames(to, &latest));
    Some((vec![idb, ffmpeg], out))
}

fn spawn(platform: Platform, device: &str) -> Option<(Vec<Child>, ChildStdout)> {
    if platform == Platform::Ios
        && let Some(raw) = raw_capture(device)
    {
        return Some(raw);
    }
    let mut child = command(platform, device).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    match child.stdout.take() {
        Some(out) => Some((vec![child], out)),
        None => {
            stop(&mut child);
            None
        }
    }
}

fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Runs the capture while anyone watches, restarting it when it ends by itself (screenrecord stops after three minutes).
fn capture(feed: &Feed, platform: Platform, device: &str) {
    let mut quick_ends = 0;
    loop {
        let started = Instant::now();
        let Some((mut children, mut out)) = spawn(platform, device) else { break };
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let _ = std::thread::Builder::new().name("device-video-read".into()).spawn(move || {
            let mut chunk = vec![0u8; 256 * 1024];
            while let Ok(n) = out.read(&mut chunk) {
                if n == 0 || tx.send(chunk[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let mut units = AccessUnits::default();
        let mut pending = false;
        let left = loop {
            match rx.recv_timeout(if pending { Duration::from_millis(4) } else { Duration::from_millis(250) }) {
                Ok(bytes) => {
                    for u in units.push(&bytes) {
                        feed.add(u);
                    }
                    pending = true;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if pending {
                        for u in units.flush() {
                            feed.add(u);
                        }
                    }
                    pending = false;
                    if feed.unwatched_for().is_some_and(|d| d >= LINGER) {
                        break true;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break false,
            }
        };
        children.iter_mut().for_each(stop);
        if left || feed.unwatched_for().is_some() {
            break;
        }
        quick_ends = if started.elapsed() < Duration::from_secs(3) { quick_ends + 1 } else { 0 };
        if quick_ends >= 3 {
            if let Ok(mut s) = feed.state.lock() {
                s.failed = true;
            }
            feed.changed.notify_all();
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if let Ok(mut s) = feed.state.lock() {
        s.capturing = false;
        s.gop.clear();
        s.gop_bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nal(kind: u8, first_slice: bool, body: &[u8]) -> Vec<u8> {
        let mut n = vec![0, 0, 0, 1, 0x60 | kind, if first_slice { 0x88 } else { 0x08 }];
        n.extend_from_slice(body);
        n
    }

    #[test]
    fn cuts_pictures_and_puts_parameter_sets_before_every_key_frame() {
        let (sps, pps) = (nal(7, true, &[0x64, 0, 0x33]), nal(8, true, &[1]));
        let idr = nal(5, true, &[2, 3]);
        let p1 = nal(1, true, &[4]);
        let p2 = nal(1, true, &[5]);
        let idr2 = nal(5, true, &[6]);
        let stream: Vec<u8> = [sps.clone(), pps.clone(), idr.clone(), p1.clone(), p2.clone(), idr2.clone()].concat();
        let mut cut = AccessUnits::default();
        let (a, b) = stream.split_at(9);
        let mut got = cut.push(a);
        got.extend(cut.push(b));
        got.extend(cut.flush());
        assert_eq!(got.len(), 4);
        assert_eq!(got[0], Unit { key: true, data: [sps.clone(), pps.clone(), idr].concat() });
        assert_eq!(got[1], Unit { key: false, data: p1 });
        assert_eq!(got[2], Unit { key: false, data: p2 });
        assert_eq!(got[3], Unit { key: true, data: [sps, pps, idr2].concat() }, "a later key frame gets the parameter sets too");
        assert!(cut.flush().is_empty());
    }

    #[test]
    fn a_picture_in_several_slices_is_one_unit_and_three_byte_start_codes_work() {
        let first = [vec![0, 0, 1, 0x65, 0x88, 1], vec![0, 0, 1, 0x65, 0x08, 2]].concat();
        let next = vec![0, 0, 1, 0x41, 0x88, 3];
        let mut cut = AccessUnits::default();
        let got = cut.push(&[first.clone(), next.clone()].concat());
        assert_eq!(got, vec![Unit { key: true, data: first }]);
        assert_eq!(cut.flush(), vec![Unit { key: false, data: next }]);
    }

    #[test]
    fn a_frame_on_the_wire_is_length_flag_bytes() {
        assert_eq!(frame(&Unit { key: true, data: vec![9, 8] }), vec![0, 0, 0, 2, 1, 9, 8]);
    }

    #[test]
    fn late_viewers_start_at_the_last_key_frame() {
        let feed = Feed::default();
        let unit = |key, b| Unit { key, data: vec![b] };
        feed.add(unit(false, 0));
        assert!(feed.state.lock().expect("lock").gop.is_empty(), "nothing to decode before a key frame");
        for (k, b) in [(true, 1), (false, 2), (true, 3), (false, 4)] {
            feed.add(unit(k, b));
        }
        let s = feed.state.lock().expect("lock");
        assert_eq!(s.gop.iter().map(|u| u.data[0]).collect::<Vec<_>>(), vec![3, 4]);
        assert_eq!(s.first_seq, 2);
    }

    #[test]
    fn a_viewer_that_falls_behind_gets_no_delta_frames_after_the_gap() {
        let feed = Feed::default();
        let unit = |key, b| Unit { key, data: vec![b] };
        for (k, b) in [(true, 1), (false, 2)] {
            feed.add(unit(k, b));
        }
        let mut next = 0;
        let got = feed.state.lock().expect("lock").after(&mut next);
        assert_eq!(got.iter().map(|u| u.data[0]).collect::<Vec<_>>(), vec![1, 2]);
        for (k, b) in [(false, 3), (false, 4), (true, 5), (false, 6)] {
            feed.add(unit(k, b));
        }
        let got = feed.state.lock().expect("lock").after(&mut next);
        assert_eq!(got.iter().map(|u| (u.key, u.data[0])).collect::<Vec<_>>(), vec![(true, 5), (false, 6)], "3 and 4 were missed, so it resumes at the key frame");
        assert!(feed.state.lock().expect("lock").after(&mut next).is_empty());
        feed.add(unit(false, 7));
        assert_eq!(feed.state.lock().expect("lock").after(&mut next).iter().map(|u| u.data[0]).collect::<Vec<_>>(), vec![7]);
    }

    #[test]
    fn raw_frames_are_sized_from_the_described_screen() {
        let json = r#"{"name":"iPhone 17 Pro","screen_dimensions":{"width":1206,"height":2622,"density":3.0,"width_points":402,"height_points":874}}"#;
        let screen = Screen::described(json).expect("screen");
        assert_eq!(screen, Screen { width: 1206, height: 2622 });
        assert_eq!(screen.padded(), (1216, 2624));
        assert_eq!(screen.frame_bytes(), 12_763_136, "what idb sends per frame for this screen");
        let args = screen.encoder_args().join(" ");
        assert!(args.contains("-pix_fmt bgra -s 1216x2624"), "{args}");
        assert!(args.contains("crop=1206:2622:0:0,scale=604:-2"), "{args}");
        assert!(args.contains("-c:v h264_videotoolbox") && args.contains(&format!("-g {RAW_FPS}")), "{args}");
        assert_eq!(Screen::described(r#"{"screen_dimensions":{"width":0,"height":10}}"#), None);
        assert_eq!(Screen::described("not json"), None);
    }

    #[test]
    fn only_the_newest_raw_frame_is_encoded_and_it_repeats_at_a_steady_pace() {
        let latest = Latest::default();
        let frames: Vec<u8> = [vec![1u8; 4], vec![2; 4], vec![3; 4]].concat();
        read_frames(&frames[..], 4, &latest);
        let slot = latest.frame.lock().expect("lock");
        assert_eq!(slot.0.as_deref(), Some(&[3u8; 4][..]), "1 and 2 were never taken, so only 3 is kept");
        assert!(slot.1, "the capture ended");
        drop(slot);

        let latest = Arc::new(Latest::default());
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        struct Sink(mpsc::Sender<Vec<u8>>);
        impl Write for Sink {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.send(b.to_vec()).map_err(|_| std::io::ErrorKind::BrokenPipe)?;
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let l = latest.clone();
        let pacer = std::thread::spawn(move || pace_frames(Sink(tx), &l));
        if let Ok(mut s) = latest.frame.lock() {
            s.0 = Some(vec![7; 4]);
        }
        latest.changed.notify_all();
        let period = Duration::from_secs(1) / RAW_FPS;
        let first = rx.recv_timeout(period * 4).expect("a frame");
        let again = rx.recv_timeout(period * 4).expect("the same frame again");
        assert_eq!((first, again), (vec![7; 4], vec![7; 4]));
        if let Ok(mut s) = latest.frame.lock() {
            s.1 = true;
        }
        latest.changed.notify_all();
        pacer.join().expect("pacer stops when the capture ends");
    }

    #[test]
    fn only_device_ids_reach_a_capture() {
        assert_eq!(stream("--help"), None);
        assert_eq!(stream("a/../b"), None);
    }
}
