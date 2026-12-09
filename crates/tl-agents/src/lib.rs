pub mod accounts;
pub mod drivers;
mod process;
pub mod sessions;
mod usage;

use std::sync::Arc;
use tl_core::ports::AgentDriver;

pub use accounts::LocalAccounts;
pub use drivers::claude_tools::ClaudeSetup;

pub fn builtin(claude: Arc<ClaudeSetup>) -> Vec<Arc<dyn AgentDriver>> {
    vec![Arc::new(drivers::claude_code::ClaudeCode { setup: claude }), Arc::new(drivers::codex::Codex)]
}
