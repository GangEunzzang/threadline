//! Listening TCP ports of what Threadline started, by feature, and when two features want the same one.
use crate::resources::ResourceKind;
use crate::FeatureId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// One listening socket as `lsof` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Socket {
    pub pid: u32,
    pub process: String,
    /// `*`, `127.0.0.1`, `::1` or another address, without brackets.
    pub host: String,
    pub port: u16,
}

/// Reads `lsof -nP -iTCP -sTCP:LISTEN -Fpcn`: a `p` line starts a process, `c` names it, each `n` is one socket.
pub fn parse_lsof(text: &str) -> Vec<Socket> {
    let mut out: Vec<Socket> = Vec::new();
    let mut pid = None;
    let mut process = String::new();
    for line in text.lines() {
        let Some(tag) = line.chars().next() else { continue };
        let rest = &line[tag.len_utf8()..];
        match tag {
            'p' => {
                pid = rest.trim().parse::<u32>().ok();
                process.clear();
            }
            'c' => process = rest.to_string(),
            'n' => {
                let (Some(pid), Some((host, port))) = (pid, rest.rsplit_once(':')) else { continue };
                let Ok(port) = port.trim().parse::<u16>() else { continue };
                if port == 0 || rest.contains("->") {
                    continue;
                }
                let host = host.trim_start_matches('[').trim_end_matches(']').to_string();
                let socket = Socket { pid, process: process.clone(), host, port };
                if !out.contains(&socket) {
                    out.push(socket);
                }
            }
            _ => {}
        }
    }
    out
}

/// One process as `ps -axo pid=,ppid=,etime=,command=` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub uptime_s: u64,
    pub command: String,
}

fn word<'a>(rest: &mut &'a str) -> Option<&'a str> {
    let s = rest.trim_start();
    if s.is_empty() {
        return None;
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    *rest = &s[end..];
    Some(&s[..end])
}

/// `ps` elapsed time, `[[dd-]hh:]mm:ss`, in seconds.
fn parse_etime(text: &str) -> Option<u64> {
    let (days, clock) = match text.split_once('-') {
        Some((d, c)) => (d.parse::<u64>().ok()?, c),
        None => (0, text),
    };
    let parts: Vec<u64> = clock.split(':').map(|p| p.parse::<u64>().ok()).collect::<Option<_>>()?;
    let (h, m, s) = match parts.as_slice() {
        [m, s] => (0, *m, *s),
        [h, m, s] => (*h, *m, *s),
        _ => return None,
    };
    Some(days * 86_400 + h * 3600 + m * 60 + s)
}

pub fn parse_procs(text: &str) -> Vec<Proc> {
    text.lines()
        .filter_map(|line| {
            let mut rest = line;
            let pid = word(&mut rest)?.parse().ok()?;
            let ppid = word(&mut rest)?.parse().ok()?;
            let uptime_s = parse_etime(word(&mut rest)?)?;
            Some(Proc { pid, ppid, uptime_s, command: rest.trim().to_string() })
        })
        .collect()
}

/// Working folders from `lsof -a -d cwd -p <pids> -Fpn`.
pub fn parse_cwds(text: &str) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    let mut pid = None;
    for line in text.lines() {
        if let Some(p) = line.strip_prefix('p') {
            pid = p.trim().parse::<u32>().ok();
        } else if let (Some(pid), Some(dir)) = (pid, line.strip_prefix('n')) {
            out.insert(pid, dir.to_string());
        }
    }
    out
}

/// The process table and every listening socket, read at the same moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub procs: Vec<Proc>,
    pub sockets: Vec<Socket>,
}

/// A process Threadline started, as Resources knows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Starter {
    pub pid: u32,
    pub repo: String,
    pub repo_name: String,
    pub feature: Option<FeatureId>,
    pub title: Option<String>,
    pub kind: ResourceKind,
    pub label: String,
    /// What `resources.stop` takes.
    pub id: String,
}

/// A feature's own folder, for a server whose starter has ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub path: String,
    pub repo: String,
    pub repo_name: String,
    pub feature: FeatureId,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PortStarter {
    Agent,
    AgentPane,
    Terminal,
    Preview,
    Command,
    Journey,
    /// It runs in the feature's folder, and what started it has ended or was outside Threadline.
    Folder,
}

impl PortStarter {
    fn of(kind: ResourceKind) -> Option<Self> {
        Some(match kind {
            ResourceKind::Agent => Self::Agent,
            ResourceKind::AgentPane => Self::AgentPane,
            ResourceKind::Terminal => Self::Terminal,
            ResourceKind::Preview => Self::Preview,
            ResourceKind::Command => Self::Command,
            ResourceKind::Journey => Self::Journey,
            ResourceKind::Daemon => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PortItem {
    pub port: u16,
    /// `*` for every interface, `localhost` for both loopback addresses, else the address.
    pub host: String,
    pub url: String,
    pub pid: u32,
    pub process: String,
    pub command: String,
    pub repo: String,
    pub repo_name: String,
    pub feature: Option<FeatureId>,
    pub title: Option<String>,
    pub started_by: PortStarter,
    /// The command or agent that started it; empty for a shell.
    pub starter: String,
    /// Set when stopping the port stops what started it: the id `resources.stop` takes.
    pub owner: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub uptime_s: Option<u64>,
}

/// Claude Code and Codex keep a local helper port of their own; that is not a server of the feature.
fn is_agent_cli(command: &str) -> bool {
    command.split_whitespace().take(2).any(|w| matches!(w.rsplit('/').next(), Some("claude" | "codex")))
}

/// The program a command line runs. `lsof` names a process by its main thread, which on Linux can read `MainThread`.
fn program(command: &str) -> Option<String> {
    let first = command.split_whitespace().next()?;
    first.rsplit('/').next().map(|n| n.trim_start_matches('-').trim_end_matches(':').to_string()).filter(|n| !n.is_empty())
}

fn wildcard(host: &str) -> bool {
    matches!(host, "*" | "0.0.0.0" | "::")
}

fn show_host(hosts: &[&str]) -> String {
    if hosts.iter().any(|h| wildcard(h)) {
        return "*".into();
    }
    match (hosts.contains(&"127.0.0.1"), hosts.contains(&"::1")) {
        (true, true) => "localhost".into(),
        (true, false) => "127.0.0.1".into(),
        (false, true) => "::1".into(),
        _ => hosts.iter().min().map(|h| h.to_string()).unwrap_or_default(),
    }
}

/// The address a browser on this Mac reaches the port at.
pub fn url_of(host: &str, port: u16) -> String {
    let host = host.split('%').next().unwrap_or(host);
    match host {
        "*" | "localhost" | "127.0.0.1" | "0.0.0.0" | "::" => format!("http://localhost:{port}"),
        h if h.contains(':') => format!("http://[{h}]:{port}"),
        h => format!("http://{h}:{port}"),
    }
}

struct Table<'a> {
    by_pid: HashMap<u32, &'a Proc>,
    starters: HashMap<u32, &'a Starter>,
    own: u32,
}

enum Above<'a> {
    Starter(&'a Starter),
    /// Under the background service but under nothing it started for a feature: its browsers and helpers.
    Service,
    Nothing,
}

impl<'a> Table<'a> {
    fn new(procs: &'a [Proc], starters: &'a [Starter], own: u32) -> Self {
        Self { by_pid: procs.iter().map(|p| (p.pid, p)).collect(), starters: starters.iter().map(|s| (s.pid, s)).collect(), own }
    }

    /// `pid` and the processes above it, nearest first.
    fn chain(&self, pid: u32) -> Vec<u32> {
        let mut out = vec![pid];
        let mut at = pid;
        while let Some(p) = self.by_pid.get(&at) {
            if p.ppid == at || p.ppid == 0 || out.contains(&p.ppid) || out.len() > 64 {
                break;
            }
            out.push(p.ppid);
            at = p.ppid;
        }
        out
    }

    fn above(&self, chain: &[u32]) -> Above<'a> {
        for pid in chain {
            if let Some(s) = self.starters.get(pid) {
                return Above::Starter(s);
            }
            if *pid == self.own {
                return Above::Service;
            }
        }
        Above::Nothing
    }
}

/// Listening processes no starter stands above, outside the background service: candidates to match by working folder.
pub fn unowned(reading: &Reading, starters: &[Starter], own: u32) -> Vec<u32> {
    let table = Table::new(&reading.procs, starters, own);
    let mut out: Vec<u32> = reading.sockets.iter().map(|s| s.pid).filter(|pid| matches!(table.above(&table.chain(*pid)), Above::Nothing)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn inside<'a>(dir: &str, folders: &'a [Folder]) -> Option<&'a Folder> {
    folders
        .iter()
        .filter(|f| {
            let root = f.path.trim_end_matches('/');
            !root.is_empty() && dir.strip_prefix(root).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .max_by_key(|f| f.path.len())
}

/// The ports that belong to features.
///
/// A socket belongs to the nearest starter above the listening process. With no starter above it and outside the
/// background service, it belongs to the feature whose folder the process works in. Anything else is not listed.
/// A process that inherited the socket from one above it (a server's workers) is folded into that one.
pub fn attribute(reading: &Reading, starters: &[Starter], folders: &[Folder], cwds: &HashMap<u32, String>, own: u32) -> Vec<PortItem> {
    let table = Table::new(&reading.procs, starters, own);
    let mut hosts: BTreeMap<(u32, u16), Vec<&str>> = BTreeMap::new();
    let mut names: HashMap<u32, &str> = HashMap::new();
    for s in &reading.sockets {
        hosts.entry((s.pid, s.port)).or_default().push(&s.host);
        names.insert(s.pid, &s.process);
    }
    let holders: HashSet<(u32, u16)> = hosts.keys().copied().collect();
    let mut out = Vec::new();
    for ((pid, port), hosts) in &hosts {
        let chain = table.chain(*pid);
        if chain[1..].iter().any(|up| holders.contains(&(*up, *port))) {
            continue;
        }
        let proc = table.by_pid.get(pid);
        let command = proc.map(|p| p.command.clone()).unwrap_or_default();
        if is_agent_cli(&command) {
            continue;
        }
        let (repo, repo_name, feature, title, started_by, starter, owner) = match table.above(&chain) {
            Above::Starter(s) => {
                let Some(by) = PortStarter::of(s.kind) else { continue };
                let owner = matches!(by, PortStarter::Preview | PortStarter::Command).then(|| s.id.clone());
                (s.repo.clone(), s.repo_name.clone(), s.feature.clone(), s.title.clone(), by, s.label.clone(), owner)
            }
            Above::Service => continue,
            Above::Nothing => {
                let Some(f) = cwds.get(pid).and_then(|dir| inside(dir, folders)) else { continue };
                (f.repo.clone(), f.repo_name.clone(), Some(f.feature.clone()), Some(f.title.clone()), PortStarter::Folder, String::new(), None)
            }
        };
        let host = show_host(hosts);
        out.push(PortItem {
            port: *port,
            url: url_of(&host, *port),
            host,
            pid: *pid,
            process: program(&command).or_else(|| names.get(pid).map(|n| n.to_string())).unwrap_or_default(),
            command,
            repo,
            repo_name,
            feature,
            title,
            started_by,
            starter,
            owner,
            uptime_s: proc.map(|p| p.uptime_s),
        });
    }
    out.sort_by(|a, b| (&a.repo_name, &a.repo, feature_rank(&a.feature), a.port, a.pid).cmp(&(&b.repo_name, &b.repo, feature_rank(&b.feature), b.port, b.pid)));
    out
}

fn feature_rank(f: &Option<FeatureId>) -> (usize, String) {
    let s = f.as_ref().map(|f| f.as_str().to_string()).unwrap_or_default();
    (s.len(), s)
}

/// How a feature wants a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PortClaim {
    /// One of its processes listens on it.
    Listening,
    /// Its preview or command tried to start on it and found it taken.
    Refused,
    /// Its preview is running and the repository's preview address points at it.
    Preview,
}

/// A feature that wants a port without holding it.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub repo: String,
    pub repo_name: String,
    pub feature: Option<FeatureId>,
    pub title: Option<String>,
    pub port: u16,
    pub claim: PortClaim,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PortParty {
    pub repo: String,
    pub repo_name: String,
    pub feature: Option<FeatureId>,
    pub title: Option<String>,
    pub claim: PortClaim,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PortConflict {
    pub port: u16,
    /// Two or more features, the ones listening first.
    pub parties: Vec<PortParty>,
}

/// Two or more features want the same port number and at least one of them listens on it.
pub fn conflicts(items: &[PortItem], wants: &[Want]) -> Vec<PortConflict> {
    let mut by_port: BTreeMap<u16, Vec<PortParty>> = BTreeMap::new();
    let listening = items.iter().map(|i| (i.port, PortParty { repo: i.repo.clone(), repo_name: i.repo_name.clone(), feature: i.feature.clone(), title: i.title.clone(), claim: PortClaim::Listening }));
    let wanting = wants.iter().map(|w| (w.port, PortParty { repo: w.repo.clone(), repo_name: w.repo_name.clone(), feature: w.feature.clone(), title: w.title.clone(), claim: w.claim }));
    for (port, party) in listening.chain(wanting) {
        let parties = by_port.entry(port).or_default();
        match parties.iter_mut().find(|p| p.repo == party.repo && p.feature == party.feature) {
            Some(known) => known.claim = known.claim.min(party.claim),
            None => parties.push(party),
        }
    }
    by_port
        .into_iter()
        .filter(|(_, parties)| parties.len() > 1 && parties.iter().any(|p| p.claim == PortClaim::Listening))
        .map(|(port, mut parties)| {
            parties.sort_by(|a, b| (a.claim, &a.repo_name, feature_rank(&a.feature)).cmp(&(b.claim, &b.repo_name, feature_rank(&b.feature))));
            PortConflict { port, parties }
        })
        .collect()
}

fn says_taken(low: &str) -> bool {
    low.contains("eaddrinuse") || low.contains("already in use") || low.contains("address in use")
}

/// Whether a command's output says the address it wanted was taken.
pub fn refused(output: &str) -> bool {
    says_taken(&output.to_lowercase())
}

/// A number written as a port: after a colon or the word "port", and not part of a clock time or an address.
fn port_in(line: &str) -> Option<u16> {
    let bytes = line.as_bytes();
    let mut found = None;
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let led = line[..start].ends_with(':') || line[..start].ends_with("port ");
        let goes_on = match bytes.get(i) {
            Some(b'.') => true,
            Some(b':') => bytes.get(i + 1).is_some_and(u8::is_ascii_digit),
            _ => false,
        };
        if led && !goes_on {
            found = line[start..i].parse::<u16>().ok().filter(|p| *p >= 80).or(found);
        }
    }
    found
}

/// The port a command's output says was taken, e.g. `EADDRINUSE: address already in use :::3000`.
pub fn refused_port(output: &str) -> Option<u16> {
    output.lines().rev().map(str::to_lowercase).filter(|l| says_taken(l)).find_map(|l| port_in(&l))
}

/// The port on this Mac a preview address points at: `http://localhost:4173/cart` is 4173.
pub fn local_port(url: &str) -> Option<u16> {
    let (scheme, rest) = url.trim().split_once("://").unwrap_or(("http", url.trim()));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => {
            let (host, after) = v6.split_once(']')?;
            (host, after.strip_prefix(':'))
        }
        None => match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        },
    };
    let host = host.to_lowercase();
    if !(host == "localhost" || host.ends_with(".localhost") || host == "127.0.0.1" || host == "0.0.0.0" || host == "::1") {
        return None;
    }
    match port {
        Some(p) => p.parse().ok().filter(|p| *p > 0),
        None => Some(if scheme.eq_ignore_ascii_case("https") { 443 } else { 80 }),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PortsView {
    pub items: Vec<PortItem>,
    pub conflicts: Vec<PortConflict>,
    /// False when `lsof`, which lists the sockets, wasn't found; nothing is listed then.
    pub available: bool,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub sampled_ms: i64,
}

impl PortsView {
    /// Only one repository's ports, or one feature's, with the conflicts they are part of.
    pub fn only(mut self, repo: Option<&str>, feature: Option<&FeatureId>) -> Self {
        let keep = |r: &str, f: &Option<FeatureId>| repo.is_none_or(|want| want == r) && feature.is_none_or(|want| f.as_ref() == Some(want));
        self.items.retain(|i| keep(&i.repo, &i.feature));
        self.conflicts.retain(|c| c.parties.iter().any(|p| keep(&p.repo, &p.feature)));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> FeatureId {
        FeatureId::parse(s).expect("feature id")
    }

    fn proc(pid: u32, ppid: u32, command: &str) -> Proc {
        Proc { pid, ppid, uptime_s: 90, command: command.into() }
    }

    fn sock(pid: u32, process: &str, host: &str, port: u16) -> Socket {
        Socket { pid, process: process.into(), host: host.into(), port }
    }

    fn starter(pid: u32, feature: &str, kind: ResourceKind, label: &str) -> Starter {
        Starter { pid, repo: "/r/shop".into(), repo_name: "shop".into(), feature: Some(id(feature)), title: Some(format!("Title of {feature}")), kind, label: label.into(), id: format!("x:{pid}") }
    }

    fn folder(path: &str, feature: &str) -> Folder {
        Folder { path: path.into(), repo: "/r/shop".into(), repo_name: "shop".into(), feature: id(feature), title: format!("Title of {feature}") }
    }

    #[test]
    fn lsof_sockets_parse_with_ipv4_and_ipv6_forms() {
        let text = "p812\ncnode\nf21\nn*:3000\nf22\nn*:3000\np900\ncPython\nf3\nn127.0.0.1:8000\nf4\nn[::1]:8000\nf5\nn[fe80::1%lo0]:8001\np901\ncnc\nf3\nn127.0.0.1:5000->127.0.0.1:61000\nf4\nn*:*\ngarbage\n";
        assert_eq!(
            parse_lsof(text),
            vec![sock(812, "node", "*", 3000), sock(900, "Python", "127.0.0.1", 8000), sock(900, "Python", "::1", 8000), sock(900, "Python", "fe80::1%lo0", 8001)],
            "the IPv4 and IPv6 halves of *:3000 are one socket; connections and portless names are skipped"
        );
        assert!(parse_lsof("").is_empty());
    }

    #[test]
    fn ps_lines_parse_with_elapsed_time_and_spaces_in_commands() {
        let text = "  812     1    01:05 node /a b/server.js --port 3000\n 900 812 02:03:04 python3 -m http.server 8000\n  7 1 3-00:00:10 /sbin/launchd\nbad line\n";
        assert_eq!(
            parse_procs(text),
            vec![
                Proc { pid: 812, ppid: 1, uptime_s: 65, command: "node /a b/server.js --port 3000".into() },
                Proc { pid: 900, ppid: 812, uptime_s: 7384, command: "python3 -m http.server 8000".into() },
                Proc { pid: 7, ppid: 1, uptime_s: 3 * 86_400 + 10, command: "/sbin/launchd".into() },
            ]
        );
        assert_eq!(parse_cwds("p42\nfcwd\nn/r/shop/.threadline/worktrees/FEAT-2\np43\nfcwd\nn/\n").get(&42).map(String::as_str), Some("/r/shop/.threadline/worktrees/FEAT-2"));
    }

    #[test]
    fn hosts_collapse_and_make_an_address_a_browser_reaches() {
        assert_eq!(show_host(&["*", "*"]), "*");
        assert_eq!(show_host(&["127.0.0.1", "::1"]), "localhost");
        assert_eq!(show_host(&["127.0.0.1"]), "127.0.0.1");
        assert_eq!(show_host(&["::1"]), "::1");
        assert_eq!(show_host(&["192.168.0.4"]), "192.168.0.4");
        assert_eq!(url_of("*", 3000), "http://localhost:3000");
        assert_eq!(url_of("127.0.0.1", 3000), "http://localhost:3000");
        assert_eq!(url_of("::1", 3000), "http://[::1]:3000");
        assert_eq!(url_of("fe80::1%lo0", 3000), "http://[fe80::1]:3000");
        assert_eq!(url_of("192.168.0.4", 3000), "http://192.168.0.4:3000");
    }

    /// The background service is 10; it started a shell, a preview and an agent run for FEAT-1, and a browser of its own.
    fn machine() -> (Reading, Vec<Starter>) {
        let procs = vec![
            proc(1, 0, "/sbin/launchd"),
            proc(10, 1, "threadline-daemon"),
            proc(20, 10, "-zsh"),
            proc(21, 20, "npm run dev"),
            proc(22, 21, "node /r/shop/node_modules/.bin/vite"),
            proc(30, 10, "sh -c { npm start\n} 2>&1"),
            proc(31, 30, "node server.mjs"),
            proc(40, 10, "claude -p build it"),
            proc(41, 40, "/bin/zsh -c python3 -m http.server 8000"),
            proc(42, 41, "python3 -m http.server 8000"),
            proc(50, 10, "chrome-headless-shell --remote-debugging-port=9222"),
            proc(60, 1, "node /r/shop/.threadline/worktrees/FEAT-2/server.js"),
            proc(70, 20, "gunicorn: master"),
            proc(71, 70, "gunicorn: worker"),
            proc(72, 70, "gunicorn: worker"),
            proc(99, 1, "ControlCenter"),
        ];
        let sockets = vec![
            sock(22, "node", "127.0.0.1", 5173),
            sock(22, "node", "::1", 5173),
            sock(31, "node", "*", 4173),
            sock(40, "claude", "127.0.0.1", 58325),
            sock(42, "python3", "*", 8000),
            sock(50, "chrome-headless-shell", "127.0.0.1", 9222),
            sock(60, "node", "::1", 3000),
            sock(70, "gunicorn", "0.0.0.0", 8080),
            sock(71, "gunicorn", "0.0.0.0", 8080),
            sock(72, "gunicorn", "0.0.0.0", 8080),
            sock(99, "ControlCenter", "*", 7000),
        ];
        let starters = vec![
            starter(20, "FEAT-1", ResourceKind::Terminal, ""),
            starter(30, "FEAT-1", ResourceKind::Preview, "npm start"),
            starter(40, "FEAT-1", ResourceKind::Agent, "Claude Code"),
        ];
        (Reading { procs, sockets }, starters)
    }

    #[test]
    fn a_port_belongs_to_the_nearest_starter_above_the_listening_process() {
        let (reading, starters) = machine();
        assert_eq!(unowned(&reading, &starters, 10), vec![60, 99], "only processes outside the service and under no starter are looked up by folder");
        let cwds = HashMap::from([(60, "/r/shop/.threadline/worktrees/FEAT-2/web".to_string()), (99, "/".to_string())]);
        let folders = [folder("/r/shop/.threadline/worktrees/FEAT-2", "FEAT-2"), folder("/r/shop/.threadline/worktrees/FEAT-20", "FEAT-20")];
        let items = attribute(&reading, &starters, &folders, &cwds, 10);
        let rows: Vec<(u16, u32, &str, PortStarter, &str)> = items.iter().map(|i| (i.port, i.pid, i.feature.as_ref().map(|f| f.as_str()).unwrap_or(""), i.started_by, i.host.as_str())).collect();
        assert_eq!(
            rows,
            vec![
                (4173, 31, "FEAT-1", PortStarter::Preview, "*"),
                (5173, 22, "FEAT-1", PortStarter::Terminal, "localhost"),
                (8000, 42, "FEAT-1", PortStarter::Agent, "*"),
                (8080, 70, "FEAT-1", PortStarter::Terminal, "*"),
                (3000, 60, "FEAT-2", PortStarter::Folder, "::1"),
            ],
            "the agent's own port, the service's browser, another program and the server's workers are left out"
        );
        let preview = &items[0];
        assert_eq!((preview.owner.as_deref(), preview.starter.as_str(), preview.url.as_str(), preview.uptime_s), (Some("x:30"), "npm start", "http://localhost:4173", Some(90)));
        assert_eq!((items[1].process.as_str(), items[3].process.as_str()), ("node", "gunicorn"), "named by the program in the command line");
        assert_eq!(items[1].owner, None, "stopping a port in a terminal stops the server, not the terminal");
        assert_eq!(items[4].url, "http://[::1]:3000");
    }

    #[test]
    fn a_folder_matches_whole_path_parts_and_the_deepest_wins() {
        let folders = [folder("/r/shop", "FEAT-9"), folder("/r/shop/.threadline/worktrees/FEAT-2/", "FEAT-2")];
        assert_eq!(inside("/r/shop/.threadline/worktrees/FEAT-2", &folders).map(|f| f.feature.as_str()), Some("FEAT-2"));
        assert_eq!(inside("/r/shop/.threadline/worktrees/FEAT-22/web", &folders).map(|f| f.feature.as_str()), Some("FEAT-9"));
        assert!(inside("/r/shopping", &folders).is_none());
    }

    #[test]
    fn nothing_is_listed_without_a_starter_or_a_feature_folder() {
        let reading = Reading { procs: vec![proc(1, 0, "launchd"), proc(99, 1, "node server.js")], sockets: vec![sock(99, "node", "*", 3000)] };
        assert!(attribute(&reading, &[], &[], &HashMap::new(), 10).is_empty());
        let looped = Reading { procs: vec![proc(5, 6, "a"), proc(6, 5, "b")], sockets: vec![sock(5, "a", "*", 1)] };
        assert!(attribute(&looped, &[], &[], &HashMap::new(), 10).is_empty(), "a broken process table ends");
    }

    fn item(feature: &str, port: u16) -> PortItem {
        PortItem {
            port,
            host: "*".into(),
            url: url_of("*", port),
            pid: 1,
            process: "node".into(),
            command: "node server.mjs".into(),
            repo: "/r/shop".into(),
            repo_name: "shop".into(),
            feature: Some(id(feature)),
            title: None,
            started_by: PortStarter::Preview,
            starter: String::new(),
            owner: None,
            uptime_s: None,
        }
    }

    fn want(repo: &str, feature: &str, port: u16, claim: PortClaim) -> Want {
        Want { repo: repo.into(), repo_name: "shop".into(), feature: Some(id(feature)), title: None, port, claim }
    }

    #[test]
    fn a_conflict_needs_two_features_on_one_port_with_one_listening() {
        let items = [item("FEAT-1", 4173), item("FEAT-1", 9000), item("FEAT-3", 9000)];
        let wants = [
            want("/r/shop", "FEAT-1", 4173, PortClaim::Preview),
            want("/r/shop", "FEAT-2", 4173, PortClaim::Preview),
            want("/r/shop", "FEAT-2", 4173, PortClaim::Refused),
            want("/r/shop", "FEAT-4", 7000, PortClaim::Preview),
            want("/r/shop", "FEAT-5", 7000, PortClaim::Refused),
        ];
        let found = conflicts(&items, &wants);
        let shape: Vec<(u16, Vec<(&str, PortClaim)>)> = found.iter().map(|c| (c.port, c.parties.iter().map(|p| (p.feature.as_ref().map(|f| f.as_str()).unwrap_or(""), p.claim)).collect())).collect();
        assert_eq!(
            shape,
            vec![(4173, vec![("FEAT-1", PortClaim::Listening), ("FEAT-2", PortClaim::Refused)]), (9000, vec![("FEAT-1", PortClaim::Listening), ("FEAT-3", PortClaim::Listening)])],
            "a feature counts once with its strongest claim; 7000, which nobody listens on, is no conflict"
        );
        assert!(conflicts(&[item("FEAT-1", 4173)], &[want("/r/shop", "FEAT-1", 4173, PortClaim::Preview)]).is_empty(), "a feature never conflicts with itself");
        assert_eq!(conflicts(&[item("FEAT-1", 4173)], &[want("/r/other", "FEAT-1", 4173, PortClaim::Preview)]).len(), 1, "the same id in another repository is another feature");
    }

    #[test]
    fn a_view_narrows_to_a_feature_and_keeps_its_conflicts() {
        let items = vec![item("FEAT-1", 4173), item("FEAT-3", 9000)];
        let conflicts = conflicts(&items, &[want("/r/shop", "FEAT-2", 4173, PortClaim::Preview)]);
        let view = PortsView { items, conflicts, available: true, sampled_ms: 1 };
        let two = view.clone().only(Some("/r/shop"), Some(&id("FEAT-2")));
        assert_eq!((two.items.len(), two.conflicts.len()), (0, 1), "the feature that only wants the port still hears about it");
        let three = view.clone().only(None, Some(&id("FEAT-3")));
        assert_eq!((three.items.len(), three.conflicts.len()), (1, 0));
        assert_eq!(view.only(Some("/r/other"), None).items.len(), 0);
    }

    #[test]
    fn output_that_says_the_address_was_taken_names_the_port() {
        assert_eq!(refused_port("Error: listen EADDRINUSE: address already in use :::4173\n    at Server.setupListenHandle"), Some(4173));
        assert_eq!(refused_port("OSError: [Errno 48] Address already in use"), None);
        assert_eq!(refused_port("listen tcp 127.0.0.1:8080: bind: address already in use"), Some(8080));
        assert_eq!(refused_port("Error: Port 3000 is already in use"), Some(3000));
        assert_eq!(refused_port("[12:30:45] error: address already in use 0.0.0.0:3001\nexited"), Some(3001));
        assert_eq!(refused_port("ready on http://localhost:3000"), None);
        assert!(refused("OSError: [Errno 48] Address already in use"));
        assert!(!refused("ready on http://localhost:3000"));
    }

    #[test]
    fn a_preview_address_gives_its_local_port() {
        assert_eq!(local_port("http://localhost:4173"), Some(4173));
        assert_eq!(local_port("http://127.0.0.1:8000/cart?x=1"), Some(8000));
        assert_eq!(local_port("localhost:3000"), Some(3000));
        assert_eq!(local_port("http://[::1]:5173/"), Some(5173));
        assert_eq!(local_port("http://app.localhost:3000"), Some(3000));
        assert_eq!(local_port("http://localhost"), Some(80));
        assert_eq!(local_port("https://localhost/"), Some(443));
        assert_eq!(local_port("https://staging.example.com:8443"), None);
        assert_eq!(local_port(""), None);
    }
}
