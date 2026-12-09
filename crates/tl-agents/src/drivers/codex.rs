use crate::process::{spawn_lines, version};
use tl_core::ports::{AgentDriver, AgentEvent, AgentSink, Detection, PortResult, RunHandle, RunRequest};

pub struct Codex;

const BIN: &str = "codex";

impl AgentDriver for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn label(&self) -> &'static str {
        "Codex"
    }

    fn detect(&self) -> Detection {
        let version = version(BIN, &["--version"]);
        Detection { agent: self.id().into(), label: self.label().into(), installed: version.is_some(), version, live_input: false }
    }

    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        let sandbox: &[&str] = if req.read_only { &["exec", "--sandbox", "read-only", "-"] } else { &["exec", "--full-auto", "-"] };
        let args: Vec<String> = sandbox.iter().map(|s| s.to_string()).collect();
        spawn_lines(BIN, &args, &req.cwd, &req.prompt, sink, |line, sink| {
            let text = line.trim();
            if !text.is_empty() {
                sink(AgentEvent::Text(text.to_string()));
            }
            false
        })
    }

    fn sessions(&self, root: &std::path::Path, query: &str) -> Vec<tl_core::session::SessionSummary> {
        crate::sessions::codex_list(root, query)
    }

    fn transcript(&self, id: &str) -> Option<tl_core::session::Transcript> {
        crate::sessions::codex_transcript(id)
    }
}
