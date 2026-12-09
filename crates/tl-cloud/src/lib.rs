//! Cloud machines through the person's own CLIs: Docker on this Mac, GitHub Codespaces, and
//! command-line providers (Fly.io, Daytona, E2B) described by command templates.

mod codespaces;
mod command;
mod docker;
mod run;

pub use codespaces::Codespaces;
pub use command::{CommandProvider, Templates};
pub use docker::Docker;

use std::sync::Arc;
use tl_core::ports::WorkspaceProvider;

/// Every provider Threadline knows, in the order they are offered.
pub fn builtin() -> Vec<Arc<dyn WorkspaceProvider>> {
    vec![
        Arc::new(Docker),
        Arc::new(Codespaces),
        Arc::new(CommandProvider::new(command::FLY)),
        Arc::new(CommandProvider::new(command::DAYTONA)),
        Arc::new(CommandProvider::new(command::E2B)),
    ]
}

/// The folder a feature gets on a machine, under its home.
pub(crate) fn feature_dir(home: &str, feature: &str) -> String {
    format!("{}/threadline/{feature}", home.trim_end_matches('/'))
}
