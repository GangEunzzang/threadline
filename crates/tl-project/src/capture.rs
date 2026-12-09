use tl_core::t;
use base64::Engine;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use tl_core::ports::{Captures, PortError, PortResult};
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
}

impl ChromeCaptures {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("captures"), profile: data_dir.join("browser-profile") }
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
            .args(["--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1"])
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

impl Captures for ChromeCaptures {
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
            .args(["--no-first-run", "--no-default-browser-check", "--new-window"])
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| PortError::new(t!("Could not start the browser: {e}", "브라우저를 시작하지 못했어요: {e}")))
    }
}
