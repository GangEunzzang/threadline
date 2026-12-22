//! Git hosts behind the `PullRequests` port, one folder per host, and the router that picks one from the repository's origin.

pub mod azure;
pub mod bitbucket;
pub mod confluence;
pub mod connect;
pub mod gitea;
pub mod github;
pub mod gitlab;
pub mod http;
pub mod linear;
pub mod notion;
pub mod remote;
pub mod secrets;

#[cfg(test)]
mod contract;

use http::Http;
use remote::Remote;
use secrets::{Fields, Secrets};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tl_core::ci::CiProblem;
use tl_core::ports::{PortError, PortResult, PullRequest, PullRequests};
use tl_core::{t, GitHost, HostField, HostStatus, MergeStyle, PrStatus, PrThreads, Reaction};

/// The id of a pull request's general conversation, which every host shows as one thread.
pub const CONVERSATION: &str = "conversation";

/// Hosts checked end to end against a real server; the rest are built from their API documentation and recorded fixtures.
const VERIFIED: [GitHost; 2] = [GitHost::Github, GitHost::Gitea];

type OriginOf = dyn Fn(&Path) -> Option<String> + Send + Sync;

pub struct Hosts {
    github: github::Github,
    http: Arc<dyn Http>,
    secrets: Arc<dyn Secrets>,
    origin: Arc<OriginOf>,
}

impl Hosts {
    /// The real thing: `gh`, curl and the macOS keychain.
    pub fn system() -> Self {
        Self::new(Arc::new(github::GhCommand), Arc::new(http::Curl), Arc::new(secrets::Keychain), Arc::new(remote::origin))
    }

    pub fn new(gh: Arc<dyn github::Gh>, http: Arc<dyn Http>, secrets: Arc<dyn Secrets>, origin: Arc<OriginOf>) -> Self {
        Self { github: github::Github::new(gh), http, secrets, origin }
    }

    fn remote(&self, dir: &Path) -> Option<Remote> {
        (self.origin)(dir).and_then(|u| remote::parse(&u))
    }

    /// Which host the origin points at: a known address, or the server saved for a self-hosted GitLab or Gitea.
    pub fn kind(&self, remote: Option<&Remote>) -> GitHost {
        let Some(r) = remote else { return GitHost::Github };
        let saved = |h: GitHost| self.secrets.get(h).and_then(|f| f.get("url").and_then(|u| remote::host_of(u))).is_some_and(|host| host == r.host);
        match r.host.as_str() {
            "github.com" => GitHost::Github,
            "gitlab.com" => GitHost::Gitlab,
            "bitbucket.org" => GitHost::Bitbucket,
            h if h == "dev.azure.com" || h == "ssh.dev.azure.com" || h.ends_with(".visualstudio.com") => GitHost::Azure,
            _ if saved(GitHost::Gitlab) => GitHost::Gitlab,
            _ if saved(GitHost::Gitea) => GitHost::Gitea,
            _ => GitHost::Github,
        }
    }

    fn pick(&self, dir: &Path) -> Picked<'_> {
        let remote = self.remote(dir);
        let kind = self.kind(remote.as_ref());
        if kind == GitHost::Github {
            return Picked::Github(&self.github);
        }
        let fields = self.secrets.get(kind).unwrap_or_default();
        let made: Option<Box<dyn PullRequests>> = match kind {
            GitHost::Gitlab => gitlab::Gitlab::from_fields(self.http.clone(), &fields, remote.as_ref()).map(|h| Box::new(h) as Box<dyn PullRequests>),
            GitHost::Bitbucket => bitbucket::Bitbucket::from_fields(self.http.clone(), &fields, remote.as_ref()).map(|h| Box::new(h) as Box<dyn PullRequests>),
            GitHost::Azure => azure::Azure::from_fields(self.http.clone(), &fields, remote.as_ref()).map(|h| Box::new(h) as Box<dyn PullRequests>),
            GitHost::Gitea => gitea::Gitea::from_fields(self.http.clone(), &fields, remote.as_ref()).map(|h| Box::new(h) as Box<dyn PullRequests>),
            GitHost::Github => None,
        };
        match made {
            Some(h) => Picked::Other(h),
            None => Picked::Missing(kind),
        }
    }

    /// `owner/repository` on github.com, or why this repository's checks can't be read.
    fn github_slug(&self, dir: &Path) -> Result<String, CiProblem> {
        let remote = self.remote(dir).ok_or(CiProblem::NoRemote)?;
        match self.kind(Some(&remote)) {
            GitHost::Github if remote.host == "github.com" => Ok(remote.path),
            GitHost::Github => Err(CiProblem::OtherHost { host: remote.host }),
            other => Err(CiProblem::OtherHost { host: other.label().to_string() }),
        }
    }

    fn with<T>(&self, dir: &Path, f: impl FnOnce(&dyn PullRequests) -> PortResult<T>) -> PortResult<T> {
        match self.pick(dir) {
            Picked::Github(g) => f(g),
            Picked::Other(h) => f(h.as_ref()),
            Picked::Missing(kind) => Err(PortError::new(not_connected(kind))),
        }
    }

    /// Checks the fields against the host before they're saved.
    fn check(&self, host: GitHost, fields: &Fields) -> PortResult<String> {
        match host {
            GitHost::Github => Err(PortError::new(t!("GitHub uses the GitHub CLI sign-in: run gh auth login.", "GitHub는 GitHub CLI 로그인을 써요. gh auth login을 실행해 주세요."))),
            GitHost::Gitlab => gitlab::check(self.http.as_ref(), fields),
            GitHost::Bitbucket => bitbucket::check(self.http.as_ref(), fields),
            GitHost::Azure => azure::check(self.http.as_ref(), fields),
            GitHost::Gitea => gitea::check(self.http.as_ref(), fields),
        }
    }
}

enum Picked<'a> {
    Github(&'a github::Github),
    Other(Box<dyn PullRequests>),
    Missing(GitHost),
}

fn not_connected(host: GitHost) -> String {
    t!("This repository pushes to {}. Connect it in Settings → Integrations first.", "이 저장소는 {}에 푸시해요. 먼저 설정 → 연동에서 연결해 주세요.", host.label())
}

fn field(key: &str, secret: bool, placeholder: &str) -> HostField {
    HostField { key: key.into(), secret, placeholder: placeholder.into() }
}

/// What each host asks for in Settings.
pub fn fields_of(host: GitHost) -> Vec<HostField> {
    match host {
        GitHost::Github => Vec::new(),
        GitHost::Gitlab => vec![field("url", false, "https://gitlab.com"), field("token", true, "glpat-…")],
        GitHost::Bitbucket => vec![field("email", false, "you@company.com"), field("token", true, "ATATT…")],
        GitHost::Azure => vec![field("organization", false, "https://dev.azure.com/your-org"), field("token", true, "••••••••")],
        GitHost::Gitea => vec![field("url", false, "https://git.example.com"), field("token", true, "••••••••")],
    }
}

impl PullRequests for Hosts {
    fn unavailable_reason(&self) -> Option<String> {
        self.github.unavailable_reason()
    }

    fn unavailable_at(&self, dir: &Path) -> Option<String> {
        match self.pick(dir) {
            Picked::Github(g) => g.unavailable_reason(),
            Picked::Other(h) => h.unavailable_reason(),
            Picked::Missing(kind) => Some(not_connected(kind)),
        }
    }

    fn host(&self, dir: &Path) -> GitHost {
        self.kind(self.remote(dir).as_ref())
    }

    fn publish(&self, dir: &Path, name: &str) -> PortResult<String> {
        if let Some(why) = self.github.unavailable_reason() {
            return Err(PortError::new(why));
        }
        self.github.publish(dir, name)
    }

    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        let dir = pr.dir;
        self.with(dir, |h| h.open(pr))
    }

    fn status(&self, dir: &Path, url: &str) -> PortResult<PrStatus> {
        self.with(dir, |h| h.status(dir, url))
    }

    fn merge(&self, dir: &Path, url: &str, style: MergeStyle, auto: bool) -> PortResult<()> {
        self.with(dir, |h| h.merge(dir, url, style, auto))
    }

    fn cancel_auto_merge(&self, dir: &Path, url: &str) -> PortResult<()> {
        self.with(dir, |h| h.cancel_auto_merge(dir, url))
    }

    fn request_review(&self, dir: &Path, url: &str, reviewer: &str) -> PortResult<()> {
        self.with(dir, |h| h.request_review(dir, url, reviewer))
    }

    fn mark_ready(&self, dir: &Path, url: &str) -> PortResult<()> {
        self.with(dir, |h| h.mark_ready(dir, url))
    }

    fn open_list(&self, dir: &Path) -> PortResult<Vec<tl_core::automation::OpenPr>> {
        self.with(dir, |h| h.open_list(dir))
    }

    fn recent(&self, dir: &Path, days: u32) -> PortResult<Vec<tl_core::capture::PrInfo>> {
        self.with(dir, |h| h.recent(dir, days))
    }

    fn link(&self, dir: &Path) -> Option<String> {
        let origin = (self.origin)(dir)?;
        pr_link(&origin, self.host(dir))
    }

    fn retarget(&self, dir: &Path, url: &str, base: &str) -> PortResult<()> {
        self.with(dir, |h| h.retarget(dir, url, base))
    }

    fn edit_body(&self, dir: &Path, url: &str, body: &str) -> PortResult<()> {
        self.with(dir, |h| h.edit_body(dir, url, body))
    }

    fn threads(&self, dir: &Path, url: &str) -> PortResult<PrThreads> {
        self.with(dir, |h| h.threads(dir, url))
    }

    fn details(&self, dir: &Path, url: &str) -> PortResult<tl_core::links::PrDetails> {
        self.with(dir, |h| h.details(dir, url))
    }

    fn reply(&self, dir: &Path, url: &str, thread: Option<&str>, body: &str) -> PortResult<()> {
        self.with(dir, |h| h.reply(dir, url, thread, body))
    }

    fn resolve(&self, dir: &Path, url: &str, thread: &str, resolved: bool) -> PortResult<()> {
        self.with(dir, |h| h.resolve(dir, url, thread, resolved))
    }

    fn react(&self, dir: &Path, url: &str, comment: &str, reaction: Reaction, on: bool) -> PortResult<()> {
        self.with(dir, |h| h.react(dir, url, comment, reaction, on))
    }

    fn mine(&self, dir: &Path) -> Result<Vec<tl_core::ci::PrWatch>, CiProblem> {
        self.github.mine(dir, &self.github_slug(dir)?)
    }

    fn watch(&self, dir: &Path, number: u64) -> Result<tl_core::ci::PrWatch, CiProblem> {
        self.github.watch_one(dir, &self.github_slug(dir)?, number)
    }

    fn failed_log(&self, dir: &Path, pr: &tl_core::ci::PrWatch, check: &tl_core::ci::CiCheck) -> PortResult<String> {
        self.github.job_log(dir, pr, check)
    }

    fn merge_methods(&self, dir: &Path) -> Vec<MergeStyle> {
        self.github_slug(dir).map(|slug| self.github.methods_of(dir, &slug)).unwrap_or_default()
    }

    fn hosts(&self, dir: &Path) -> Vec<HostStatus> {
        let current = self.host(dir);
        GitHost::ALL
            .into_iter()
            .map(|host| {
                let (connected, detail) = match host {
                    GitHost::Github => match self.github.unavailable_reason() {
                        None => (true, t!("Through the GitHub CLI.", "GitHub CLI로 연결했어요.")),
                        Some(why) => (false, why),
                    },
                    _ => match self.secrets.get(host) {
                        Some(f) => (true, f.get("url").or_else(|| f.get("organization")).or_else(|| f.get("email")).cloned().unwrap_or_default()),
                        None => (false, t!("Not set up", "설정 안 됨")),
                    },
                };
                HostStatus { host, connected, detail, current: host == current, fields: fields_of(host), verified: VERIFIED.contains(&host) }
            })
            .collect()
    }

    fn connect(&self, host: GitHost, fields: &BTreeMap<String, String>) -> PortResult<()> {
        if fields.is_empty() {
            return self.secrets.set(host, None);
        }
        let mut clean: Fields = fields.iter().map(|(k, v)| (k.clone(), v.trim().trim_end_matches('/').to_string())).filter(|(_, v)| !v.is_empty()).collect();
        if host == GitHost::Bitbucket {
            clean.remove("url");
        }
        for f in fields_of(host) {
            if !clean.contains_key(&f.key) && !(f.key == "url" && host == GitHost::Gitlab) {
                return Err(PortError::new(t!("Fill in every field.", "모든 칸을 채워 주세요.")));
            }
        }
        if host == GitHost::Gitlab {
            clean.entry("url".into()).or_insert_with(|| "https://gitlab.com".into());
        }
        self.check(host, &clean).map_err(|e| {
            let refused = e.0.starts_with("401") || e.0.starts_with("403");
            if refused {
                PortError::new(t!("{} didn't accept the token. Check it, and that it can read and write pull requests. ({})", "{}에서 토큰을 받지 않았어요. 토큰과 PR 읽기·쓰기 권한을 확인해 주세요. ({})", host.label(), e.0))
            } else {
                PortError::new(t!("Couldn't reach {}: {}", "{}에 연결하지 못했어요: {}", host.label(), e.0))
            }
        })?;
        self.secrets.set(host, Some(&clean))
    }
}

/// The address of pull request `{number}` for a repository at `origin`.
fn pr_link(origin: &str, host: GitHost) -> Option<String> {
    let r = remote::parse(origin)?;
    let tail = match host {
        GitHost::Github | GitHost::Gitea => "pull/{number}",
        GitHost::Gitlab => "-/merge_requests/{number}",
        GitHost::Bitbucket => "pull-requests/{number}",
        GitHost::Azure => return None,
    };
    Some(format!("https://{}/{}/{tail}", r.host, r.path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrets::MemorySecrets;

    fn hosts(origin: &'static str, secrets: MemorySecrets) -> Hosts {
        Hosts::new(Arc::new(github::GhCommand), Arc::new(http::Curl), Arc::new(secrets), Arc::new(move |_| Some(origin.to_string())))
    }

    #[test]
    fn picks_the_host_from_the_origin_and_saved_servers() {
        let dir = Path::new(".");
        assert_eq!(hosts("git@github.com:o/r.git", MemorySecrets::default()).host(dir), GitHost::Github);
        assert_eq!(hosts("https://gitlab.com/g/r.git", MemorySecrets::default()).host(dir), GitHost::Gitlab);
        assert_eq!(hosts("git@bitbucket.org:w/r.git", MemorySecrets::default()).host(dir), GitHost::Bitbucket);
        assert_eq!(hosts("https://org@dev.azure.com/org/p/_git/r", MemorySecrets::default()).host(dir), GitHost::Azure);
        let saved = MemorySecrets::default();
        saved.set(GitHost::Gitea, Some(&[("url".to_string(), "https://git.example.com".to_string()), ("token".into(), "t".into())].into())).expect("set");
        let h = hosts("ssh://git@git.example.com:2222/o/r.git", saved);
        assert_eq!(h.host(dir), GitHost::Gitea);
        let list = h.hosts(dir);
        assert!(list.iter().any(|s| s.host == GitHost::Gitea && s.connected && s.current && s.detail == "https://git.example.com"));
        assert!(list.iter().any(|s| s.host == GitHost::Bitbucket && !s.connected && !s.verified && s.fields.len() == 2));
    }

    #[test]
    fn a_host_without_credentials_says_where_to_connect_it() {
        let h = hosts("https://gitlab.com/g/r.git", MemorySecrets::default());
        let why = h.unavailable_at(Path::new(".")).expect("blocked");
        assert!(why.contains("GitLab"), "{why}");
        assert!(h.status(Path::new("."), "https://gitlab.com/g/r/-/merge_requests/1").is_err());
        assert!(h.connect(GitHost::Gitea, &[("url".to_string(), "https://x".to_string())].into()).is_err(), "a missing token is refused");
    }
}
