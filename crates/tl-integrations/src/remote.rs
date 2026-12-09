/// Where a git remote points: the server and the repository's path on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    /// Lower-case host name without port or user, such as `gitlab.com`.
    pub host: String,
    /// The path after the host, without `.git`: `group/sub/project`, or `org/project/_git/repo` on Azure.
    pub path: String,
}

pub fn parse(url: &str) -> Option<Remote> {
    let url = url.trim();
    let (host, path) = if let Some((_, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/')?;
        (authority.rsplit('@').next()?.split(':').next()?.to_string(), path.to_string())
    } else {
        let (authority, path) = url.split_once(':')?;
        (authority.rsplit('@').next()?.to_string(), path.to_string())
    };
    let path = path.trim_matches('/').trim_end_matches(".git").to_string();
    (!host.is_empty() && !path.is_empty()).then(|| Remote { host: host.to_ascii_lowercase(), path })
}

/// The host part of a URL someone typed in Settings, like `https://git.example.com/`.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.trim().split_once("://").map(|(_, r)| r).unwrap_or(url.trim());
    let host = rest.split(['/', ':']).next()?.to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

pub fn origin(dir: &std::path::Path) -> Option<String> {
    let out = std::process::Command::new("git").args(["remote", "get-url", "origin"]).current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_https_ssh_and_scp_remotes() {
        let r = |u| parse(u).map(|r| (r.host, r.path));
        assert_eq!(r("https://gitlab.com/group/sub/app.git"), Some(("gitlab.com".into(), "group/sub/app".into())));
        assert_eq!(r("git@gitlab.example.com:group/app.git"), Some(("gitlab.example.com".into(), "group/app".into())));
        assert_eq!(r("ssh://git@git.example.com:2222/o/r.git"), Some(("git.example.com".into(), "o/r".into())));
        assert_eq!(r("https://org@dev.azure.com/org/proj/_git/repo"), Some(("dev.azure.com".into(), "org/proj/_git/repo".into())));
        assert_eq!(r("git@ssh.dev.azure.com:v3/org/proj/repo"), Some(("ssh.dev.azure.com".into(), "v3/org/proj/repo".into())));
        assert_eq!(r("/local/path"), None);
        assert_eq!(host_of("https://Git.Example.com:3000/"), Some("git.example.com".into()));
    }
}
