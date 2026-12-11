use crate::{GitHost, IssueSource};
use serde::{Deserialize, Serialize};

/// An outside account Threadline signs in to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Github,
    Gitlab,
    Bitbucket,
    Azure,
    Gitea,
    Linear,
    Jira,
}

impl Service {
    pub const ALL: [Service; 7] = [Service::Github, Service::Gitlab, Service::Bitbucket, Service::Azure, Service::Gitea, Service::Linear, Service::Jira];

    pub fn key(self) -> &'static str {
        match self {
            Service::Github => "github",
            Service::Gitlab => "gitlab",
            Service::Bitbucket => "bitbucket",
            Service::Azure => "azure",
            Service::Gitea => "gitea",
            Service::Linear => "linear",
            Service::Jira => "jira",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Service::Github => "GitHub",
            Service::Gitlab => "GitLab",
            Service::Bitbucket => "Bitbucket",
            Service::Azure => "Azure DevOps",
            Service::Gitea => "Gitea",
            Service::Linear => "Linear",
            Service::Jira => "Jira",
        }
    }

    pub fn host(self) -> Option<GitHost> {
        match self {
            Service::Github => Some(GitHost::Github),
            Service::Gitlab => Some(GitHost::Gitlab),
            Service::Bitbucket => Some(GitHost::Bitbucket),
            Service::Azure => Some(GitHost::Azure),
            Service::Gitea => Some(GitHost::Gitea),
            Service::Linear | Service::Jira => None,
        }
    }

    pub fn from_host(host: GitHost) -> Self {
        match host {
            GitHost::Github => Service::Github,
            GitHost::Gitlab => Service::Gitlab,
            GitHost::Bitbucket => Service::Bitbucket,
            GitHost::Azure => Service::Azure,
            GitHost::Gitea => Service::Gitea,
        }
    }

    pub fn from_source(source: IssueSource) -> Self {
        match source {
            IssueSource::Github => Service::Github,
            IssueSource::Linear => Service::Linear,
            IssueSource::Jira => Service::Jira,
        }
    }

    /// Lives on a server the person names, so signing in asks where it is.
    pub fn self_hosted(self) -> bool {
        matches!(self, Service::Gitea)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    Connected,
    /// The sign-in ran out and couldn't be renewed; one click signs in again.
    Expired,
    Off,
}

/// How the account was connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LinkVia {
    /// Signed in through the browser; renewed on its own.
    Browser,
    /// Another tool's sign-in on this Mac, such as the GitHub CLI.
    Cli,
    /// An environment variable on this Mac.
    Env,
    /// A key pasted by hand.
    Key,
}

/// What the main button does when the account isn't connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SignInWay {
    /// Opens the service's sign-in page in the browser.
    Browser,
    /// Opens the browser with a one-time code to enter there.
    Code,
    /// Browser sign-in needs an app registered with the service once.
    Register,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedAccount {
    pub name: String,
    pub login: String,
    pub avatar: Option<String>,
}

/// A sign-in already on this Mac that can be used with one click.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FoundLogin {
    pub id: String,
    pub via: LinkVia,
    /// The tool or variable, e.g. `glab` or `LINEAR_API_KEY`.
    pub source: String,
}

/// What registering an app with the service takes, shown once before the first browser sign-in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RegisterHelp {
    /// The page where the app is created.
    pub url: String,
    pub redirect: String,
    pub scopes: String,
    /// The service hands out a secret with the client ID and wants it back.
    pub secret: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Connection {
    pub service: Service,
    pub state: LinkState,
    pub via: Option<LinkVia>,
    /// The tool or variable behind a `cli` or `env` connection.
    pub source: Option<String>,
    pub account: Option<LinkedAccount>,
    /// The server for a self-hosted service, or the site or organization it's connected to.
    pub place: Option<String>,
    pub way: SignInWay,
    pub found: Vec<FoundLogin>,
    /// Set when `way` is register.
    pub register: Option<RegisterHelp>,
    /// Signing in asks for a server address first.
    pub needs_server: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SignInStarted {
    pub id: String,
    /// The page to open in the browser.
    pub url: String,
    /// A one-time code to enter on that page.
    pub code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SignInStatus {
    Waiting,
    Done { connection: Box<Connection> },
    Failed { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_hosts_and_trackers() {
        for host in GitHost::ALL {
            assert_eq!(Service::from_host(host).host(), Some(host));
        }
        assert_eq!(Service::from_source(IssueSource::Linear).host(), None);
        assert_eq!(Service::ALL.iter().map(|s| s.key()).collect::<std::collections::BTreeSet<_>>().len(), 7);
    }
}
