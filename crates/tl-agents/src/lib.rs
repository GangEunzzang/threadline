pub mod drivers;
mod process;
pub mod sessions;

use std::sync::Arc;
use tl_core::ports::AgentDriver;

pub fn builtin() -> Vec<Arc<dyn AgentDriver>> {
    vec![Arc::new(drivers::claude_code::ClaudeCode), Arc::new(drivers::codex::Codex)]
}
