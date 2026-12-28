mod app_notes;
mod browser;
mod env;
mod partial;
pub use env::secrets_to_lend;
mod terminal;

use tl_core::t;
use crate::{App, AppError, AppResult};
use std::path::PathBuf;
use tl_core::workspace::{PreviewView, ProcessKind};
use tl_core::ports::ProcessView;
use tl_core::FeatureId;

impl App {
    pub(crate) fn process_key(&self, id: &FeatureId, kind: ProcessKind) -> String {
        format!("{}#{}#{:?}", self.repo().display(), id, kind)
    }

    /// The feature's own folder once the agent has started, otherwise the repository.
    pub(crate) fn feature_dir(&self, id: &FeatureId) -> AppResult<PathBuf> {
        let feature = self.load(id)?;
        Ok(feature.last_run.map(|r| PathBuf::from(r.worktree)).filter(|p| p.exists()).unwrap_or_else(|| self.repo().to_path_buf()))
    }

    /// Where the feature's files are now, without making anything: its own folder once the agent has started, otherwise the repository.
    pub fn files_dir(&self, id: &FeatureId) -> AppResult<PathBuf> {
        self.feature_dir(id)
    }

    /// Opens the feature's folder in an editor or Finder, making the folder first when the agent hasn't yet.
    pub fn open_in(&self, id: &FeatureId, app: tl_core::OpenApp) -> AppResult<String> {
        let feature = self.load(id)?;
        let (_, worktree, _, _) = self.ensure_worktree_for(id, &feature)?;
        self.inner.ports.processes.open_in(app, std::path::Path::new(&worktree))?;
        Ok(worktree)
    }

    /// The feature's folder, made if the agent hasn't yet.
    pub fn feature_folder(&self, id: &FeatureId) -> AppResult<String> {
        let feature = self.load(id)?;
        Ok(self.ensure_worktree_for(id, &feature)?.1)
    }

    pub fn run_command(&self, id: &FeatureId, command: &str) -> AppResult<ProcessView> {
        let command = command.trim();
        if command.is_empty() {
            return Err(AppError::Rejected(t!("Type a command first.", "먼저 명령을 입력해 주세요.")));
        }
        let key = self.process_key(id, ProcessKind::Terminal);
        let dir = self.feature_dir(id)?;
        let env = self.run_env(Some(id), &dir)?;
        self.inner.ports.processes.start_with(&key, &dir, command, &env)?;
        self.process(id, ProcessKind::Terminal).ok_or_else(|| AppError::Rejected(t!("The command didn't start.", "명령이 시작되지 않았어요.")))
    }

    pub fn process(&self, id: &FeatureId, kind: ProcessKind) -> Option<ProcessView> {
        let mut view = self.inner.ports.processes.view(&self.process_key(id, kind))?;
        view.output = self.inner.ports.redactor.mask(&view.output);
        view.command = self.inner.ports.redactor.mask(&view.command);
        Some(view)
    }

    pub fn stop_process(&self, id: &FeatureId, kind: ProcessKind) {
        self.inner.ports.processes.stop(&self.process_key(id, kind));
    }

    pub fn preview(&self, id: &FeatureId) -> AppResult<PreviewView> {
        self.touch(id);
        let preview = self.inner.ports.config.read(self.repo())?.and_then(|c| c.preview).unwrap_or_default();
        let process = self.process(id, ProcessKind::Preview);
        let running = process.as_ref().is_some_and(|p| p.running);
        let asleep = !running && self.is_asleep(&self.preview_part(id));
        let ready = process.as_ref().is_some_and(|p| p.running) && answers(&preview.url);
        let profile = self.browser().active;
        let picker = if ready {
            let jar = self.inner.ports.browser.jar(self.repo(), &profile);
            self.inner.ports.processes.picker_with(&preview.url, jar).ok().filter(|p| *p != preview.url)
        } else {
            None
        };
        Ok(PreviewView { configured: !preview.command.trim().is_empty(), command: preview.command, url: preview.url, ready, process, picker, profile, asleep })
    }

    pub fn start_preview(&self, id: &FeatureId) -> AppResult<PreviewView> {
        let view = self.preview(id)?;
        if !view.configured {
            return Err(AppError::Rejected(t!("Add a preview command in Repository setup first.", "먼저 저장소 설정에서 미리보기 명령을 추가해 주세요.")));
        }
        let dir = self.feature_dir(id)?;
        let env = self.run_env(Some(id), &dir)?;
        self.reset_guest();
        self.inner.ports.processes.start_with(&self.process_key(id, ProcessKind::Preview), &dir, &view.command, &env)?;
        self.wake_mark(&self.preview_part(id));
        self.preview(id)
    }

    /// A screenshot of the preview page the person is looking at, in a window their size, so a picked element can be cut out of it.
    pub fn pick_shot(&self, id: &FeatureId, url: &str, width: u32, height: u32) -> AppResult<String> {
        let preview = self.preview(id)?;
        if !preview.ready {
            return Err(AppError::Rejected(t!("Start the preview first.", "먼저 미리보기를 시작해 주세요.")));
        }
        let page = match &preview.picker {
            Some(picker) => upstream_url(url, picker, &preview.url),
            None => url.to_string(),
        };
        if !page.starts_with(origin(&preview.url)) {
            return Err(AppError::Rejected(t!("Only pages of the preview can be captured here.", "여기서는 미리보기 화면만 캡처할 수 있어요.")));
        }
        let page = self.through_profile(&page);
        let out = self.picks_dir(id).join("page.png");
        Ok(self.inner.ports.captures.capture_sized(&page, width, height, &out)?)
    }

    /// Saves the cut-out of a picked element where the agent can read it.
    pub fn save_pick(&self, id: &FeatureId, png_base64: &str) -> AppResult<String> {
        self.load(id)?;
        let out = self.picks_dir(id).join(format!("pick-{}.png", self.inner.ports.clock.now_ms()));
        self.inner.ports.captures.write_png(&out, png_base64)?;
        Ok(out.to_string_lossy().into_owned())
    }

    fn picks_dir(&self, id: &FeatureId) -> PathBuf {
        self.repo().join(".threadline").join("picks").join(id.as_str())
    }

    /// Opens Terminal in the feature's folder, optionally picking the agent's chat back up there.
    pub fn open_terminal(&self, id: &FeatureId, resume: bool) -> AppResult<()> {
        let dir = self.feature_dir(id)?;
        let command = if resume {
            let feature = self.load(id)?;
            feature.last_run.as_ref().ok_or_else(|| AppError::Rejected(t!("The agent hasn't started yet.", "에이전트가 아직 시작하지 않았어요.")))?;
            let session = feature.session.next.ok_or_else(|| AppError::Rejected(t!("This chat has no session to continue yet.", "이 대화에는 이어 갈 세션이 아직 없어요.")))?;
            let resume = match self.inner.ports.agents.find(&session.agent).and_then(|d| d.terminal_command(Some(&session.id))) {
                Some(command) => command,
                None if session.agent == "codex" => format!("codex resume {}", session.id),
                None => format!("claude --resume {}", session.id),
            };
            let account = tl_core::account::session_account(&self.thread(id)?, &session.id).unwrap_or_else(|| tl_core::SYSTEM_ACCOUNT.into());
            Some(self.with_account(&session.agent, &account, resume))
        } else {
            None
        };
        Ok(self.inner.ports.processes.open_terminal(&dir, command.as_deref())?)
    }

    /// Prefixes an agent command with the folder of the account it should sign in with.
    pub(crate) fn with_account(&self, agent: &str, account: &str, command: String) -> String {
        let env = self.inner.ports.agents.find(agent).and_then(|a| a.sign_in()).map(|s| s.env);
        match (env, self.inner.ports.usage.home(agent, account)) {
            (Some(env), Some(home)) => format!("{env}='{}' {command}", home.to_string_lossy().replace('\'', "'\\''")),
            _ => command,
        }
    }
}

fn origin(url: &str) -> &str {
    let after = url.find("://").map_or(0, |i| i + 3);
    url[after..].find('/').map_or(url, |i| &url[..after + i])
}

/// The picker serves the preview from its own address; captures go to the app itself.
fn upstream_url(url: &str, picker: &str, upstream: &str) -> String {
    match url.strip_prefix(origin(picker)) {
        Some(rest) => format!("{}{rest}", origin(upstream)),
        None => url.to_string(),
    }
}

/// Whether something is listening at the URL's host and port yet.
pub(crate) fn answers(url: &str) -> bool {
    use std::net::{TcpStream, ToSocketAddrs};
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host_port = rest.split('/').next().unwrap_or_default();
    let target = if host_port.contains(':') { host_port.to_string() } else { format!("{host_port}:80") };
    target
        .to_socket_addrs()
        .map(|addrs| addrs.into_iter().any(|addr| TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(200)).is_ok()))
        .unwrap_or(false)
}

/// Whether the server at `url` sends anything back within `limit`; a hung one takes the connection and stays silent.
pub(crate) fn replies(url: &str, limit: std::time::Duration, stop: impl Fn() -> bool) -> bool {
    use std::io::{ErrorKind, Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    if !url.starts_with("http://") {
        return answers(url);
    }
    let rest = url.trim_start_matches("http://");
    let host = rest.split('/').next().unwrap_or_default();
    let target = if host.contains(':') { host.to_string() } else { format!("{host}:80") };
    let wait = std::time::Duration::from_millis(200);
    let Some(mut to) = target.to_socket_addrs().ok().and_then(|mut all| all.find_map(|a| TcpStream::connect_timeout(&a, wait).ok())) else { return false };
    let path = &rest[host.len()..];
    let path = if path.is_empty() { "/" } else { path };
    if to.set_read_timeout(Some(wait)).is_err() || write!(to, "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").is_err() {
        return false;
    }
    let begun = std::time::Instant::now();
    while begun.elapsed() < limit && !stop() {
        match to.read(&mut [0u8; 1]) {
            Ok(n) => return n > 0,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(_) => return false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_server_that_takes_the_connection_and_says_nothing_does_not_reply() {
        use std::io::Write;
        let limit = std::time::Duration::from_millis(500);
        let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let url = format!("http://{}", silent.local_addr().expect("address"));
        assert!(super::answers(&url));
        assert!(!super::replies(&url, limit, || false));
        let talks = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let url = format!("http://{}/shop", talks.local_addr().expect("address"));
        std::thread::spawn(move || talks.accept().map(|(mut s, _)| s.write_all(b"HTTP/1.1 500 Oops\r\n\r\n")));
        assert!(super::replies(&url, std::time::Duration::from_secs(5), || false));
    }

    #[test]
    fn picked_pages_map_back_to_the_app() {
        assert_eq!(super::upstream_url("http://localhost:5501/cart?x=1", "http://localhost:5501/", "http://localhost:3000"), "http://localhost:3000/cart?x=1");
        assert_eq!(super::origin("http://localhost:3000/app"), "http://localhost:3000");
    }

    #[test]
    fn checks_the_port_in_the_url() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let port = listener.local_addr().expect("addr").port();
        assert!(super::answers(&format!("http://127.0.0.1:{port}/app")));
        drop(listener);
        assert!(!super::answers("http://127.0.0.1:1"));
    }
}
