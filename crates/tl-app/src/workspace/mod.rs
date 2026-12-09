use tl_core::t;
use crate::{App, AppError, AppResult};
use std::path::PathBuf;
use tl_core::workspace::{PreviewView, ProcessKind};
use tl_core::ports::ProcessView;
use tl_core::FeatureId;

impl App {
    fn process_key(&self, id: &FeatureId, kind: ProcessKind) -> String {
        format!("{}#{}#{:?}", self.repo().display(), id, kind)
    }

    /// The feature's own folder once the agent has started, otherwise the repository.
    fn feature_dir(&self, id: &FeatureId) -> AppResult<PathBuf> {
        let feature = self.load(id)?;
        Ok(feature.last_run.map(|r| PathBuf::from(r.worktree)).filter(|p| p.exists()).unwrap_or_else(|| self.repo().to_path_buf()))
    }

    pub fn run_command(&self, id: &FeatureId, command: &str) -> AppResult<ProcessView> {
        let command = command.trim();
        if command.is_empty() {
            return Err(AppError::Rejected(t!("Type a command first.", "먼저 명령을 입력해 주세요.")));
        }
        let key = self.process_key(id, ProcessKind::Terminal);
        self.inner.ports.processes.start(&key, &self.feature_dir(id)?, command)?;
        self.inner.ports.processes.view(&key).ok_or_else(|| AppError::Rejected(t!("The command didn't start.", "명령이 시작되지 않았어요.")))
    }

    pub fn process(&self, id: &FeatureId, kind: ProcessKind) -> Option<ProcessView> {
        self.inner.ports.processes.view(&self.process_key(id, kind))
    }

    pub fn stop_process(&self, id: &FeatureId, kind: ProcessKind) {
        self.inner.ports.processes.stop(&self.process_key(id, kind));
    }

    pub fn preview(&self, id: &FeatureId) -> AppResult<PreviewView> {
        let preview = self.inner.ports.config.read(self.repo())?.and_then(|c| c.preview).unwrap_or_default();
        let process = self.process(id, ProcessKind::Preview);
        let ready = process.as_ref().is_some_and(|p| p.running) && answers(&preview.url);
        Ok(PreviewView { configured: !preview.command.trim().is_empty(), command: preview.command, url: preview.url, ready, process })
    }

    pub fn start_preview(&self, id: &FeatureId) -> AppResult<PreviewView> {
        let view = self.preview(id)?;
        if !view.configured {
            return Err(AppError::Rejected(t!("Add a preview command in Repository setup first.", "먼저 저장소 설정에서 미리보기 명령을 추가해 주세요.")));
        }
        self.inner.ports.processes.start(&self.process_key(id, ProcessKind::Preview), &self.feature_dir(id)?, &view.command)?;
        self.preview(id)
    }

    /// Opens Terminal in the feature's folder, optionally picking the agent's chat back up there.
    pub fn open_terminal(&self, id: &FeatureId, resume: bool) -> AppResult<()> {
        let dir = self.feature_dir(id)?;
        let command = if resume {
            let run = self.load(id)?.last_run.ok_or_else(|| AppError::Rejected(t!("The agent hasn't started yet.", "에이전트가 아직 시작하지 않았어요.")))?;
            let session = run.session_id.ok_or_else(|| AppError::Rejected(t!("This chat has no session to continue yet.", "이 대화에는 이어 갈 세션이 아직 없어요.")))?;
            Some(if run.agent == "codex" { format!("codex resume {session}") } else { format!("claude --resume {session}") })
        } else {
            None
        };
        Ok(self.inner.ports.processes.open_terminal(&dir, command.as_deref())?)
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

#[cfg(test)]
mod tests {
    #[test]
    fn checks_the_port_in_the_url() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("binds");
        let port = listener.local_addr().expect("addr").port();
        assert!(super::answers(&format!("http://127.0.0.1:{port}/app")));
        drop(listener);
        assert!(!super::answers("http://127.0.0.1:1"));
    }
}
