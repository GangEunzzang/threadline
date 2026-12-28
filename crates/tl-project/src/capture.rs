use tl_core::t;
use base64::Engine;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use std::sync::Arc;
use tl_core::ports::{Captures, PageCamera, Photographed, PortError, PortResult};
use tl_core::test_account::TestAccount;
use tl_core::Capture;

const CHROME: &[&str] = &[
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
];

/// Screenshots of the running app, kept in Threadline's data folder rather than the repository.
pub struct ChromeCaptures {
    dir: PathBuf,
    profile: PathBuf,
    camera: Option<Arc<dyn PageCamera>>,
}

impl ChromeCaptures {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("captures"), profile: data_dir.join("browser-profile"), camera: None }
    }

    pub fn with_camera(self, camera: Arc<dyn PageCamera>) -> Self {
        Self { camera: Some(camera), ..self }
    }

    fn folder(&self, repo: &Path) -> PathBuf {
        let mut h = DefaultHasher::new();
        repo.hash(&mut h);
        self.dir.join(format!("{:016x}", h.finish()))
    }
}

fn browser() -> Option<PathBuf> {
    std::env::var_os("THREADLINE_CHROME").map(PathBuf::from).into_iter().chain(CHROME.iter().map(PathBuf::from)).find(|p| p.exists())
}

/// Dev servers compile a page on its first request; asking once and waiting means the screenshot sees it built.
fn warm_up(url: &str) {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    let Some(rest) = url.strip_prefix("http://") else { return };
    let (host_port, path) = rest.split_once('/').map_or((rest, "/".to_string()), |(h, p)| (h, format!("/{p}")));
    let target = if host_port.contains(':') { host_port.to_string() } else { format!("{host_port}:80") };
    let Some(addr) = target.to_socket_addrs().ok().and_then(|mut a| a.next()) else { return };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2)) else { return };
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(180)));
    let _ = write!(stream, "GET {path} HTTP/1.0\r\nHost: {host_port}\r\n\r\n");
    let mut sink = [0u8; 8192];
    while matches!(stream.read(&mut sink), Ok(n) if n > 0) {}
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn safe(screen: &str) -> String {
    screen.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

/// A screenshot this small is almost always a blank page or a loading spinner.
const LOADING_BYTES: u64 = 20_000;
const WINDOW: (u32, u32) = (1440, 900);

impl ChromeCaptures {
    fn run_chrome(&self, chrome: &Path, url: &str, png: &Path, budget_ms: u32, size: (u32, u32)) -> PortResult<std::process::Output> {
        Command::new(chrome)
            .args(["--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--use-mock-keychain"])
            .arg(format!("--window-size={},{}", size.0, size.1))
            .arg(format!("--virtual-time-budget={budget_ms}"))
            .arg(format!("--user-data-dir={}", self.profile.display()))
            .arg(format!("--screenshot={}", png.display()))
            .arg(url)
            .output()
            .map_err(|e| PortError::new(t!("Could not start the browser: {e}", "브라우저를 시작하지 못했어요: {e}")))
    }

    fn shoot(&self, url: &str, png: &Path, size: (u32, u32), retry_blank: bool) -> PortResult<()> {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(PortError::new(t!("Use an address that starts with http:// or https://", "http:// 또는 https://로 시작하는 주소를 써 주세요.")));
        }
        let chrome = browser().ok_or_else(|| PortError::new(t!("Capturing needs Google Chrome, Chromium, Edge or Brave installed.", "화면을 캡처하려면 Google Chrome, Chromium, Edge, Brave 중 하나를 설치해 주세요.")))?;
        let _ = fs::remove_file(png);
        warm_up(url);
        let mut out = self.run_chrome(&chrome, url, png, 30_000, size)?;
        if retry_blank && fs::metadata(png).is_ok_and(|m| m.len() < LOADING_BYTES) {
            out = self.run_chrome(&chrome, url, png, 60_000, size)?;
        }
        if png.exists() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            Err(PortError::new(t!("The browser didn’t produce a screenshot. Is the app running at {url}? {}", "브라우저가 스크린샷을 만들지 못했어요. 앱이 {url}에서 실행 중인지 확인해 주세요. {}", err.lines().last().unwrap_or(""))))
        }
    }
}

impl ChromeCaptures {
    fn photo_file(&self, repo: &Path, screen: &str, full: bool) -> PathBuf {
        self.folder(repo).join(format!("map-{}{}.png", safe(screen), if full { "-full" } else { "" }))
    }

    /// The process holding the profile, from the link Chrome keeps while it is open.
    fn profile_holder(&self) -> Option<String> {
        let link = fs::read_link(self.profile.join("SingletonLock")).ok()?;
        let pid = link.to_string_lossy().rsplit('-').next()?.to_string();
        let out = Command::new("ps").args(["-o", "command=", "-p", &pid]).output().ok()?;
        String::from_utf8_lossy(&out.stdout).contains(&*self.profile.to_string_lossy()).then_some(pid)
    }
}

fn path_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let path = rest.find('/').map_or("/", |i| &rest[i..]);
    let path = path.split(['?', '#']).next().unwrap_or(path).trim_end_matches('/');
    if path.is_empty() { "/" } else { path }
}

/// The path a page ended up on when it isn't the one asked for.
fn led_away(asked: &str, ended: &str) -> Option<String> {
    let to = path_of(ended);
    (path_of(asked) != to).then(|| to.to_string())
}

type Rgb = [u32; 3];

/// A picture at half its size, and what it looks like in a 16 × 16 grid of coarse greys.
fn halved(png: &[u8]) -> Option<(Vec<u8>, u64)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h, n) = (info.width as usize, info.height as usize, info.color_type.samples());
    let at = |x: usize, y: usize| -> Rgb {
        let p = &buf[y * info.line_size + x * n..];
        if n >= 3 { [p[0].into(), p[1].into(), p[2].into()] } else { [p[0].into(); 3] }
    };
    let (hw, hh) = (w / 2, h / 2);
    if hw < 16 || hh < 16 {
        return None;
    }
    let mut small = Vec::with_capacity(hw * hh * 3);
    for y in 0..hh {
        for x in 0..hw {
            let four = [at(2 * x, 2 * y), at(2 * x + 1, 2 * y), at(2 * x, 2 * y + 1), at(2 * x + 1, 2 * y + 1)];
            small.extend((0..3).map(|c| (four.iter().map(|p| p[c]).sum::<u32>() / 4) as u8));
        }
    }
    let mut look = DefaultHasher::new();
    let (cw, ch) = (hw / 16, hh / 16);
    for cell in 0..256 {
        let (cx, cy) = (cell % 16 * cw, cell / 16 * ch);
        let sum: u32 = (0..ch).flat_map(|y| (0..cw).map(move |x| ((cy + y) * hw + cx + x) * 3)).map(|i| u32::from(small[i]) + u32::from(small[i + 1]) + u32::from(small[i + 2])).sum();
        (sum / (3 * (cw * ch) as u32) / 16).hash(&mut look);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, hw as u32, hh as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&small).ok()?;
    Some((out, look.finish()))
}

impl Captures for ChromeCaptures {
    fn photograph(&self, repo: &Path, screen: &str, url: &str) -> PortResult<Photographed> {
        let camera = self.camera.as_ref().ok_or_else(|| PortError::new("no camera"))?;
        let shot = camera.shoot(&self.profile, url)?;
        if let Some(to) = led_away(url, &shot.url) {
            let mut look = DefaultHasher::new();
            to.hash(&mut look);
            self.forget_photo(repo, screen);
            return Ok(Photographed { look: look.finish(), led_to: Some(to), asks_password: shot.asks_password });
        }
        let (small, look) = halved(&shot.png).ok_or_else(|| PortError::new(t!("The screenshot couldn’t be read.", "스크린샷을 읽지 못했어요.")))?;
        fs::create_dir_all(self.folder(repo)).map_err(|e| PortError::new(e.to_string()))?;
        fs::write(self.photo_file(repo, screen, true), shot.png).map_err(|e| PortError::new(e.to_string()))?;
        fs::write(self.photo_file(repo, screen, false), small).map_err(|e| PortError::new(e.to_string()))?;
        Ok(Photographed { look, led_to: None, asks_password: shot.asks_password })
    }

    fn sign_in_with(&self, url: &str, account: &TestAccount) -> PortResult<()> {
        self.camera.as_ref().ok_or_else(|| PortError::new("no camera"))?.sign_in(&self.profile, url, account)
    }

    fn end_photos(&self) {
        if let Some(c) = &self.camera {
            c.close();
        }
    }

    fn photo_at(&self, repo: &Path, screen: &str) -> Option<i64> {
        let changed = fs::metadata(self.photo_file(repo, screen, false)).ok()?.modified().ok()?;
        changed.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as i64)
    }

    fn photo(&self, repo: &Path, screen: &str, full: bool) -> Option<Vec<u8>> {
        fs::read(self.photo_file(repo, screen, full)).ok()
    }

    fn forget_photo(&self, repo: &Path, screen: &str) {
        for full in [true, false] {
            let _ = fs::remove_file(self.photo_file(repo, screen, full));
        }
    }

    fn end_sign_in(&self) {
        let Some(pid) = self.profile_holder() else { return };
        let _ = Command::new("kill").arg(&pid).status();
        for _ in 0..50 {
            if self.profile_holder().is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }

    fn capture_to(&self, url: &str, out: &Path) -> PortResult<()> {
        if let Some(dir) = out.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError::new(e.to_string()))?;
        }
        self.shoot(url, out, WINDOW, true)
    }

    fn capture_sized(&self, url: &str, width: u32, height: u32, out: &Path) -> PortResult<String> {
        if let Some(dir) = out.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError::new(e.to_string()))?;
        }
        self.shoot(url, out, (width.clamp(320, 3840), height.clamp(240, 8000)), false)?;
        let bytes = fs::read(out).map_err(|e| PortError::new(e.to_string()))?;
        Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
    }

    fn write_png(&self, out: &Path, png_base64: &str) -> PortResult<()> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(png_base64.trim()).map_err(|e| PortError::new(e.to_string()))?;
        if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            return Err(PortError::new(t!("That isn't a PNG image.", "PNG 이미지가 아니에요.")));
        }
        if let Some(dir) = out.parent() {
            fs::create_dir_all(dir).map_err(|e| PortError::new(e.to_string()))?;
        }
        fs::write(out, bytes).map_err(|e| PortError::new(e.to_string()))
    }

    fn capture(&self, repo: &Path, screen: &str, url: &str) -> PortResult<Capture> {
        let folder = self.folder(repo);
        fs::create_dir_all(&folder).map_err(|e| PortError::new(e.to_string()))?;
        let png = folder.join(format!("{}.png", safe(screen)));
        self.shoot(url, &png, WINDOW, true)?;
        let bytes = fs::read(&png).map_err(|e| PortError::new(e.to_string()))?;
        let capture = Capture { url: url.into(), at_ms: now_ms(), png_base64: base64::engine::general_purpose::STANDARD.encode(bytes), path: png.to_string_lossy().into_owned() };
        let meta = serde_json::json!({ "url": url, "at_ms": capture.at_ms });
        let _ = fs::write(folder.join(format!("{}.json", safe(screen))), meta.to_string());
        Ok(capture)
    }

    fn last(&self, repo: &Path, screen: &str) -> Option<Capture> {
        let folder = self.folder(repo);
        let png = folder.join(format!("{}.png", safe(screen)));
        let bytes = fs::read(&png).ok()?;
        let meta: serde_json::Value = serde_json::from_str(&fs::read_to_string(folder.join(format!("{}.json", safe(screen)))).ok()?).ok()?;
        Some(Capture {
            url: meta.get("url")?.as_str()?.to_string(),
            at_ms: meta.get("at_ms")?.as_i64()?,
            png_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
            path: png.to_string_lossy().into_owned(),
        })
    }

    fn sign_in(&self, url: &str) -> PortResult<()> {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(PortError::new(t!("Use an address that starts with http:// or https://", "http:// 또는 https://로 시작하는 주소를 써 주세요.")));
        }
        let chrome = browser().ok_or_else(|| PortError::new(t!("Signing in needs Google Chrome, Chromium, Edge or Brave installed.", "로그인하려면 Google Chrome, Chromium, Edge, Brave 중 하나를 설치해 주세요.")))?;
        Command::new(chrome)
            .arg(format!("--user-data-dir={}", self.profile.display()))
            .args(["--no-first-run", "--no-default-browser-check", "--new-window", "--password-store=basic", "--use-mock-keychain"])
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| PortError::new(t!("Could not start the browser: {e}", "브라우저를 시작하지 못했어요: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(shade: impl Fn(usize) -> u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, 64, 64);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let data: Vec<u8> = (0..64 * 64).flat_map(|i| [shade(i), shade(i), shade(i), 255]).collect();
        e.write_header().expect("header").write_image_data(&data).expect("data");
        out
    }

    #[test]
    fn a_page_that_sends_you_elsewhere_is_told_apart() {
        assert_eq!(led_away("http://localhost:3000/hrm", "http://localhost:3000/login/?next=/hrm").as_deref(), Some("/login"));
        assert_eq!(led_away("http://localhost:3000/hrm", "http://localhost:3000/hrm/?tab=1#a"), None);
        assert_eq!(led_away("http://localhost:3000/", "http://localhost:3000"), None);
    }

    #[test]
    fn a_page_is_halved_and_the_same_page_looks_the_same() {
        let (small, plain) = halved(&picture(|_| 200)).expect("reads");
        let info = png::Decoder::new(std::io::Cursor::new(&small)).read_info().expect("a png").info().size();
        assert_eq!(info, (32, 32));
        assert_eq!(halved(&picture(|i| if i == 5 { 190 } else { 200 })).expect("reads").1, plain, "a blinking cursor is still the same page");
        assert_ne!(halved(&picture(|i| if i < 2048 { 20 } else { 200 })).expect("reads").1, plain);
        assert!(halved(b"nope").is_none());
    }
}
