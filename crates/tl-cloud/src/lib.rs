//! Cloud machines through the person's own CLIs: Docker on this Mac, GitHub Codespaces, and
//! command-line providers (Fly.io, Daytona, E2B) described by command templates.

mod codespaces;
mod command;
mod docker;
mod run;
mod ssh;

pub use codespaces::Codespaces;
pub use command::{CommandProvider, Templates};
pub use docker::Docker;
pub use ssh::{hosts, SshHost};

use std::sync::Arc;
use tl_core::ports::WorkspaceProvider;

/// Every provider Threadline knows, in the order they are offered: Docker, the remote hosts added to
/// Threadline (read from `data_dir`), then the cloud CLIs.
pub fn builtin(data_dir: &std::path::Path) -> Vec<Arc<dyn WorkspaceProvider>> {
    let mut all: Vec<Arc<dyn WorkspaceProvider>> = vec![Arc::new(Docker)];
    all.extend(hosts(data_dir).into_iter().map(|h| Arc::new(h) as Arc<dyn WorkspaceProvider>));
    all.extend(cloud_clis());
    all
}

fn cloud_clis() -> Vec<Arc<dyn WorkspaceProvider>> {
    vec![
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
