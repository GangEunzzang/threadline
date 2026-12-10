use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Repositories on an SSH host are keyed `ssh://<host alias><absolute path>`.
pub const SCHEME: &str = "ssh://";

pub fn key(host: &str, path: &str) -> String {
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    format!("{SCHEME}{host}{path}")
}

/// The host alias and the path on that host.
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    let rest = key.strip_prefix(SCHEME)?;
    let slash = rest.find('/')?;
    let (host, path) = rest.split_at(slash);
    (!host.is_empty()).then_some((host, path))
}

/// A `Host` entry of an OpenSSH config file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SshConfigHost {
    pub alias: String,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
}

impl SshConfigHost {
    pub fn address(&self) -> String {
        let host = self.hostname.clone().unwrap_or_else(|| self.alias.clone());
        let user = self.user.as_ref().map(|u| format!("{u}@")).unwrap_or_default();
        let port = self.port.filter(|p| *p != 22).map(|p| format!(":{p}")).unwrap_or_default();
        format!("{user}{host}{port}")
    }
}

/// Concrete aliases of the `Host` blocks; patterns and `Match` blocks name no single machine.
pub fn parse_ssh_config(text: &str) -> Vec<SshConfigHost> {
    let mut hosts: Vec<SshConfigHost> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (word, value) = match line.split_once(|c: char| c.is_whitespace() || c == '=') {
            Some((w, v)) => (w.to_ascii_lowercase(), v.trim().trim_start_matches('=').trim().trim_matches('"').to_string()),
            None => (line.to_ascii_lowercase(), String::new()),
        };
        match word.as_str() {
            "host" => {
                current.clear();
                for alias in value.split_whitespace() {
                    if alias.contains(['*', '?', '!']) {
                        continue;
                    }
                    let at = match hosts.iter().position(|h| h.alias == alias) {
                        Some(i) => i,
                        None => {
                            hosts.push(SshConfigHost { alias: alias.to_string(), ..Default::default() });
                            hosts.len() - 1
                        }
                    };
                    current.push(at);
                }
            }
            "match" => current.clear(),
            "hostname" | "user" | "port" => {
                for &i in &current {
                    let h = &mut hosts[i];
                    match word.as_str() {
                        "hostname" if h.hostname.is_none() => h.hostname = Some(value.clone()),
                        "user" if h.user.is_none() => h.user = Some(value.clone()),
                        "port" if h.port.is_none() => h.port = value.parse().ok(),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    hosts
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HostState {
    Offline,
    Connecting,
    Installing,
    Connected,
    Reconnecting,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HostAgent {
    pub label: String,
    pub version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HostView {
    pub alias: String,
    pub address: String,
    pub state: HostState,
    pub latency_ms: Option<u32>,
    pub agents: Vec<HostAgent>,
    /// The Threadline service version running on the host.
    pub version: Option<String>,
    /// `Darwin arm64`, `Linux x86_64`, …
    pub platform: Option<String>,
    pub home: Option<String>,
    pub error: Option<String>,
    /// Failed connects in a row while reconnecting.
    pub attempts: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HostsView {
    pub hosts: Vec<HostView>,
    /// Hosts in the SSH config that aren't added yet.
    pub suggestions: Vec<SshConfigHost>,
}

/// Rust's name for the system and CPU `uname -s` and `uname -m` print, to pick a matching service binary.
pub fn platform(uname: &str) -> Option<(&'static str, &'static str)> {
    let mut parts = uname.split_whitespace();
    let os = match parts.next()? {
        "Darwin" => "macos",
        "Linux" => "linux",
        _ => return None,
    };
    let arch = match parts.next()? {
        "arm64" | "aarch64" => "aarch64",
        "x86_64" | "amd64" => "x86_64",
        _ => return None,
    };
    Some((os, arch))
}

/// The wait before reconnect attempt `n` (from 0): 1 s, doubling up to 30 s.
pub fn backoff_ms(attempt: u32) -> u64 {
    (1000u64 << attempt.min(5)).min(30_000)
}

/// For the host: every `ssh://<host>/path` string becomes `/path`; the `repo`, `path` and `other` fields stripped are added to `roots`.
pub fn strip_host(value: &mut Value, host: &str, roots: &mut Vec<String>) {
    strip(value, host, roots, false);
}

fn strip(value: &mut Value, host: &str, roots: &mut Vec<String>, root: bool) {
    match value {
        Value::String(s) => {
            if let Some((h, path)) = split_key(s)
                && h == host
            {
                let path = path.to_string();
                if root && !roots.contains(&path) {
                    roots.push(path.clone());
                }
                *s = path;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| strip(v, host, roots, false)),
        Value::Object(map) => map.iter_mut().for_each(|(k, v)| strip(v, host, roots, k == "repo" || k == "path" || k == "other")),
        _ => {}
    }
}

fn under(path: &str, root: &str) -> bool {
    path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

/// From the host: paths inside one of its repositories, and every `repo` field, become `ssh://` keys again.
pub fn add_host(value: &mut Value, host: &str, roots: &[String]) {
    match value {
        Value::String(s) => {
            if s.starts_with('/') && roots.iter().any(|r| under(s, r)) {
                *s = key(host, s);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| add_host(v, host, roots)),
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                match v {
                    Value::String(s) if k == "repo" && s.starts_with('/') => *s = key(host, s),
                    _ => add_host(v, host, roots),
                }
            }
        }
        _ => {}
    }
}

fn split_url(url: &str) -> Option<(&str, &str, Option<u16>, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.ends_with('[') && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h, Some(p.parse().ok()?)),
        _ => (authority, None),
    };
    Some((scheme, host, port, tail))
}

/// The port of an http(s) address on the host's own loopback, which this Mac reaches only through a forward.
pub fn loopback_port(url: &str) -> Option<u16> {
    let (scheme, host, port, _) = split_url(url)?;
    if !matches!(host, "localhost" | "127.0.0.1" | "0.0.0.0" | "[::1]") {
        return None;
    }
    match (scheme, port) {
        (_, Some(p)) => Some(p),
        ("http", None) => Some(80),
        ("https", None) => Some(443),
        _ => None,
    }
}

/// The same loopback address on another port, as `localhost`.
pub fn with_port(url: &str, port: u16) -> String {
    match split_url(url) {
        Some((scheme, _, _, tail)) => format!("{scheme}://localhost:{port}{tail}"),
        None => url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn loopback_addresses_move_to_a_forwarded_port() {
        assert_eq!(loopback_port("http://localhost:3000/cart?x=1"), Some(3000));
        assert_eq!(loopback_port("http://127.0.0.1"), Some(80));
        assert_eq!(loopback_port("https://0.0.0.0:8443"), Some(8443));
        assert_eq!(loopback_port("https://example.com:3000"), None);
        assert_eq!(loopback_port("not a url"), None);
        assert_eq!(with_port("http://127.0.0.1:3000/cart?x=1", 41000), "http://localhost:41000/cart?x=1");
        assert_eq!(with_port("http://localhost", 41000), "http://localhost:41000");
    }

    #[test]
    fn keys_round_trip() {
        let k = key("build-box", "/home/kang/api");
        assert_eq!(k, "ssh://build-box/home/kang/api");
        assert_eq!(split_key(&k), Some(("build-box", "/home/kang/api")));
        assert_eq!(split_key("/Users/me/api"), None);
        assert_eq!(split_key("ssh:///x"), None);
        assert_eq!(split_key("ssh://box"), None);
    }

    #[test]
    fn reads_concrete_hosts_from_ssh_config() {
        let text = "Host *\n  ServerAliveInterval 30\nHost build-box bb\n  HostName 10.0.4.12\n  User kang\n  Port 2222\n\nHost gpu-01\n  HostName=gpu-01.internal\n  User ubuntu\nHost !bad *.corp\nMatch host x\n  User nobody\n# Host commented\nHost old-staging\n  user deploy\n  hostname stg.myshop.dev\n";
        let hosts = parse_ssh_config(text);
        let aliases: Vec<&str> = hosts.iter().map(|h| h.alias.as_str()).collect();
        assert_eq!(aliases, vec!["build-box", "bb", "gpu-01", "old-staging"]);
        assert_eq!(hosts[0].address(), "kang@10.0.4.12:2222");
        assert_eq!(hosts[1].port, Some(2222));
        assert_eq!(hosts[2].address(), "ubuntu@gpu-01.internal");
        assert_eq!(hosts[3].address(), "deploy@stg.myshop.dev");
    }

    #[test]
    fn platforms_and_backoff() {
        assert_eq!(platform("Darwin arm64"), Some(("macos", "aarch64")));
        assert_eq!(platform("Linux x86_64\n"), Some(("linux", "x86_64")));
        assert_eq!(platform("FreeBSD amd64"), None);
        assert_eq!(backoff_ms(0), 1000);
        assert_eq!(backoff_ms(3), 8000);
        assert_eq!(backoff_ms(40), 30_000);
    }

    #[test]
    fn requests_and_replies_change_paths() {
        let mut params = json!({ "repo": "ssh://box/home/k/api", "paths": ["ssh://box/home/k/api/a.png", "ssh://other/x"], "text": "hi" });
        let mut seen = Vec::new();
        strip_host(&mut params, "box", &mut seen);
        assert_eq!(params, json!({ "repo": "/home/k/api", "paths": ["/home/k/api/a.png", "ssh://other/x"], "text": "hi" }));
        assert_eq!(seen, vec!["/home/k/api"]);

        let roots = vec!["/home/k/api".to_string()];
        let mut reply = json!({ "path": "/home/k/api", "worktree": "/home/k/api/.threadline/worktrees/FEAT-1", "other": "/home/k/api2", "name": "api" });
        add_host(&mut reply, "box", &roots);
        assert_eq!(reply, json!({ "path": "ssh://box/home/k/api", "worktree": "ssh://box/home/k/api/.threadline/worktrees/FEAT-1", "other": "/home/k/api2", "name": "api" }));
        let mut event = json!({ "kind": "thread", "repo": "/home/k/web", "event": { "kind": { "text": "/etc/hosts" } } });
        add_host(&mut event, "box", &roots);
        assert_eq!(event["repo"], "ssh://box/home/k/web");
        assert_eq!(event["event"]["kind"]["text"], "/etc/hosts");
    }
}
