//! What Threadline is running on this Mac, how much CPU and memory each part uses, and when idle parts are put to sleep.
use crate::FeatureId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    /// An agent run started from the chat.
    Agent,
    /// Claude Code or Codex in a terminal pane.
    AgentPane,
    Terminal,
    Preview,
    /// A command run from the feature's command box.
    Command,
    Journey,
    Daemon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    Working,
    Idle,
    Asleep,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Pressure {
    #[default]
    Normal,
    Warn,
    Critical,
}

impl Pressure {
    /// From `kern.memorystatus_vm_pressure_level`: 1 normal, 2 warning, 4 critical.
    pub fn from_level(level: i64) -> Self {
        match level {
            4.. => Pressure::Critical,
            2 | 3 => Pressure::Warn,
            _ => Pressure::Normal,
        }
    }
}

/// One process as `ps` lists it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProcSample {
    pub pid: u32,
    pub ppid: u32,
    pub cpu: f32,
    pub rss_kb: u64,
}

/// CPU (percent of one core) and memory of a process and everything it started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub cpu: f32,
    pub memory: u64,
    pub processes: u32,
}

/// Reads `ps -axo pid=,ppid=,%cpu=,rss=`.
pub fn parse_ps(text: &str) -> Vec<ProcSample> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            let pid = f.next()?.parse().ok()?;
            let ppid = f.next()?.parse().ok()?;
            let cpu = f.next()?.replace(',', ".").parse().ok()?;
            let rss_kb = f.next()?.parse().ok()?;
            Some(ProcSample { pid, ppid, cpu, rss_kb })
        })
        .collect()
}

/// The process table, to add up what each started process and its children use.
pub struct ProcTree {
    by_pid: HashMap<u32, ProcSample>,
    children: HashMap<u32, Vec<u32>>,
}

impl ProcTree {
    pub fn new(samples: &[ProcSample]) -> Self {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for s in samples {
            if s.pid != s.ppid {
                children.entry(s.ppid).or_default().push(s.pid);
            }
        }
        Self { by_pid: samples.iter().map(|s| (s.pid, *s)).collect(), children }
    }

    /// `root` and every process below it, leaving out the subtrees in `skip`.
    pub fn usage(&self, root: u32, skip: &[u32]) -> Usage {
        let mut total = Usage::default();
        let mut stack = vec![root];
        let mut seen = std::collections::HashSet::new();
        while let Some(pid) = stack.pop() {
            if !seen.insert(pid) || (pid != root && skip.contains(&pid)) {
                continue;
            }
            if let Some(s) = self.by_pid.get(&pid) {
                total.cpu += s.cpu;
                total.memory += s.rss_kb * 1024;
                total.processes += 1;
            }
            stack.extend(self.children.get(&pid).into_iter().flatten());
        }
        total
    }

    pub fn total_cpu(&self) -> f32 {
        self.by_pid.values().map(|s| s.cpu).sum()
    }
}

/// Memory in use from `vm_stat`: active, wired and compressed pages.
pub fn parse_vm_stat(text: &str) -> Option<u64> {
    let page = text.lines().next().and_then(|l| l.split("page size of ").nth(1)).and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse::<u64>().ok())?;
    let pages = |name: &str| -> u64 {
        text.lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.rsplit(':').next())
            .and_then(|v| v.trim().trim_end_matches('.').parse().ok())
            .unwrap_or(0)
    };
    Some((pages("Pages active") + pages("Pages wired down") + pages("Pages occupied by compressor")) * page)
}

/// Free bytes from `df -kP <path>`.
pub fn parse_df(text: &str) -> Option<u64> {
    text.lines().nth(1)?.split_whitespace().nth(3)?.parse::<u64>().ok().map(|kb| kb * 1024)
}

/// The volume's size in bytes from `df -kP <path>`.
pub fn parse_df_total(text: &str) -> Option<u64> {
    text.lines().nth(1)?.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MachineStats {
    pub chip: String,
    pub cores: u32,
    /// Share of the whole Mac's CPU in use, 0 to 100.
    pub cpu: f32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub memory_total: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub memory_used: u64,
    pub pressure: Pressure,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub disk_free: Option<u64>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub disk_total: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ResourceItem {
    /// What `resources.stop` and `resources.wake` take.
    pub id: String,
    pub repo: String,
    pub repo_name: String,
    pub feature: Option<FeatureId>,
    pub title: Option<String>,
    pub kind: ResourceKind,
    /// The command or agent behind it.
    pub label: String,
    /// Percent of one core.
    pub cpu: f32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub memory: u64,
    pub processes: u32,
    pub state: ResourceState,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub idle_ms: Option<u64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub asleep_since_ms: Option<i64>,
    /// The agent session a hibernated terminal resumes.
    #[serde(default)]
    pub session: Option<String>,
}

/// A feature folder and the disk it takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FolderUsage {
    pub repo: String,
    pub feature: FeatureId,
    pub title: String,
    pub path: String,
    /// None while it is being measured.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub bytes: Option<u64>,
    pub shipped: bool,
    pub running: bool,
    pub kept: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ResourcesView {
    pub machine: Option<MachineStats>,
    pub items: Vec<ResourceItem>,
    pub folders: Vec<FolderUsage>,
    /// Threadline's own share: every item added up.
    pub cpu: f32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub memory: u64,
    /// Memory idle items would give back if put to sleep now.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub idle_memory: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub sampled_ms: i64,
}

/// A part stopped while idle, kept on this Mac so it can be woken after the background service restarts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AsleepPart {
    pub id: String,
    pub feature: FeatureId,
    pub kind: ResourceKind,
    pub label: String,
    pub since_ms: i64,
    /// The agent session the terminal picks up again, when it has one.
    #[serde(default)]
    pub session: Option<String>,
}

/// What can be put to sleep: a preview server, or an agent CLI in a terminal pane that can pick its session back up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sleeper {
    Preview,
    AgentPane { resumable: bool },
}

/// Whether an idle part should go to sleep. Never while the feature's agent is working.
pub fn should_sleep(sleeper: Sleeper, idle_ms: u64, after_ms: u64, agent_working: bool) -> bool {
    if agent_working {
        return false;
    }
    match sleeper {
        Sleeper::AgentPane { resumable: false } => false,
        _ => idle_ms >= after_ms,
    }
}

/// Idle time shown for an item: working parts show none.
pub fn state_for(working: bool, asleep: bool) -> ResourceState {
    match (asleep, working) {
        (true, _) => ResourceState::Asleep,
        (false, true) => ResourceState::Working,
        (false, false) => ResourceState::Idle,
    }
}

/// What one of Threadline's own programs is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OwnRole {
    /// `threadline-daemon` itself, without what it started.
    Daemon,
    /// The app window.
    App,
    Voice,
    /// A `threadline` command, such as the MCP server an agent started.
    Cli,
    /// The headless browser agents drive.
    Browser,
    /// `caffeinate`, while the Mac is kept awake.
    Awake,
    Other,
}

/// One of Threadline's own processes (and what it started) with its memory.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OwnProcess {
    pub role: OwnRole,
    /// The program's file name.
    pub name: String,
    pub pid: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub memory: u64,
    pub cpu: f32,
    pub processes: u32,
}

/// Settings → This Mac → Memory: Threadline's own programs, then what it runs, and the same as text to paste.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MemoryView {
    pub own: Vec<OwnProcess>,
    pub items: Vec<ResourceItem>,
    /// Everything above added up.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub total: u64,
    pub machine: Option<MachineStats>,
    /// Plain text for an issue or a message: kinds, feature ids and sizes, no titles or paths.
    pub report: String,
}

/// One process from `ps -axo pid=,ppid=,%cpu=,rss=,comm=`, with its program.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedProc {
    pub sample: ProcSample,
    pub command: String,
}

pub fn parse_ps_named(text: &str) -> Vec<NamedProc> {
    text.lines()
        .filter_map(|line| {
            let mut rest = line.trim_start();
            let mut field = || {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                let (f, r) = rest.split_at(end);
                rest = r.trim_start();
                f.to_string()
            };
            let pid = field().parse().ok()?;
            let ppid = field().parse().ok()?;
            let cpu = field().replace(',', ".").parse().ok()?;
            let rss_kb = field().parse().ok()?;
            let command = rest.trim_end().to_string();
            (!command.is_empty()).then_some(NamedProc { sample: ProcSample { pid, ppid, cpu, rss_kb }, command })
        })
        .collect()
}

fn role_of(command: &str) -> (OwnRole, String) {
    let name = command.rsplit('/').next().unwrap_or(command).to_string();
    let lower = name.to_ascii_lowercase();
    let role = if lower == "threadline-daemon" {
        OwnRole::Daemon
    } else if name == "Threadline" {
        OwnRole::App
    } else if lower == "threadline-voice" {
        OwnRole::Voice
    } else if name == "threadline" {
        OwnRole::Cli
    } else if lower.contains("chrome") || lower.contains("chromium") || lower.contains("headless_shell") || lower.contains("edge") || lower.contains("brave") {
        OwnRole::Browser
    } else if lower == "caffeinate" {
        OwnRole::Awake
    } else {
        OwnRole::Other
    };
    (role, name)
}

/// The daemon with the short-lived helpers it runs, the browsers and `caffeinate` it started (each with its children),
/// and Threadline's other programs (the app, voice, `threadline` commands) from the same folder as the daemon.
/// Parts in `owned` (agent runs, terminals, previews) are left out; they are listed on their own.
pub fn own_processes(procs: &[NamedProc], daemon: u32, owned: &[u32], install_dir: Option<&str>) -> Vec<OwnProcess> {
    let samples: Vec<ProcSample> = procs.iter().map(|p| p.sample).collect();
    let tree = ProcTree::new(&samples);
    let by_pid: HashMap<u32, &NamedProc> = procs.iter().map(|p| (p.sample.pid, p)).collect();
    let mut inside: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut stack = vec![daemon];
    while let Some(pid) = stack.pop() {
        if inside.insert(pid) {
            stack.extend(tree.children.get(&pid).into_iter().flatten());
        }
    }
    let mut broken_out = Vec::new();
    let mut rows = Vec::new();
    for child in tree.children.get(&daemon).into_iter().flatten() {
        let Some(p) = by_pid.get(child) else { continue };
        let (role, name) = role_of(&p.command);
        if owned.contains(child) || !matches!(role, OwnRole::Browser | OwnRole::Awake) {
            continue;
        }
        let u = tree.usage(*child, owned);
        broken_out.push(*child);
        rows.push(OwnProcess { role, name, pid: *child, memory: u.memory, cpu: u.cpu, processes: u.processes });
    }
    for p in procs {
        let dir = p.command.rsplit_once('/').map(|(d, _)| d);
        if inside.contains(&p.sample.pid) || install_dir.is_none() || dir != install_dir {
            continue;
        }
        let (role, name) = role_of(&p.command);
        if matches!(role, OwnRole::App | OwnRole::Voice | OwnRole::Cli) {
            rows.push(OwnProcess { role, name, pid: p.sample.pid, memory: p.sample.rss_kb * 1024, cpu: p.sample.cpu, processes: 1 });
        }
    }
    rows.sort_by_key(|p| std::cmp::Reverse(p.memory));
    let mut out = Vec::new();
    if let Some(d) = by_pid.get(&daemon) {
        let skip: Vec<u32> = owned.iter().chain(&broken_out).copied().collect();
        let u = tree.usage(daemon, &skip);
        out.push(OwnProcess { role: OwnRole::Daemon, name: role_of(&d.command).1, pid: daemon, memory: u.memory, cpu: u.cpu, processes: u.processes });
    }
    out.extend(rows);
    out
}

/// `512 KB`, `38 MB`, `1.3 GB`, as the app shows sizes.
pub fn size(bytes: u64) -> String {
    let b = bytes as f64;
    let k = 1024.0;
    if b >= k * k * k {
        format!("{:.1} GB", b / (k * k * k))
    } else if b >= k * k {
        format!("{} MB", (b / (k * k)).round() as u64)
    } else {
        format!("{} KB", (b / k).round() as u64)
    }
}

fn own_label(role: OwnRole) -> &'static str {
    match role {
        OwnRole::Daemon => "Background service",
        OwnRole::App => "App window",
        OwnRole::Voice => "Voice",
        OwnRole::Cli => "threadline command",
        OwnRole::Browser => "Agent browser",
        OwnRole::Awake => "Keep awake",
        OwnRole::Other => "Other",
    }
}

fn kind_label(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Agent => "Agent run",
        ResourceKind::AgentPane => "Agent terminal",
        ResourceKind::Terminal => "Terminal",
        ResourceKind::Preview => "Preview",
        ResourceKind::Command => "Command",
        ResourceKind::Journey => "Journey",
        ResourceKind::Daemon => "Background service",
    }
}

/// The view for the Memory section, with its text report.
pub fn memory_view(own: Vec<OwnProcess>, items: Vec<ResourceItem>, machine: Option<MachineStats>) -> MemoryView {
    let items: Vec<ResourceItem> = items.into_iter().filter(|i| i.kind != ResourceKind::Daemon).collect();
    let total = own.iter().map(|p| p.memory).sum::<u64>() + items.iter().map(|i| i.memory).sum::<u64>();
    let mut r = String::from("Threadline memory report\n");
    if let Some(m) = &machine {
        let pressure = match m.pressure {
            Pressure::Normal => "normal",
            Pressure::Warn => "warning",
            Pressure::Critical => "critical",
        };
        r.push_str(&format!("Mac: {}, {} cores, {} of {} in use, memory pressure {pressure}\n", m.chip, m.cores, size(m.memory_used), size(m.memory_total)));
    }
    r.push_str(&format!("Threadline in all: {}\n\nThreadline\n", size(total)));
    for p in &own {
        let extra = if p.processes > 1 { format!(", {} processes", p.processes) } else { String::new() };
        r.push_str(&format!("  {:>9}  {} ({}, pid {}{extra})\n", size(p.memory), own_label(p.role), p.name, p.pid));
    }
    let groups: [(&str, &[ResourceKind]); 3] = [
        ("Agents", &[ResourceKind::Agent, ResourceKind::AgentPane]),
        ("Terminals", &[ResourceKind::Terminal]),
        ("Previews and commands", &[ResourceKind::Preview, ResourceKind::Command, ResourceKind::Journey]),
    ];
    for (title, kinds) in groups {
        let list: Vec<&ResourceItem> = items.iter().filter(|i| kinds.contains(&i.kind)).collect();
        r.push_str(&format!("\n{title}\n"));
        if list.is_empty() {
            r.push_str("  none\n");
        }
        for i in list {
            let feature = i.feature.as_ref().map(|f| format!(" · {f}")).unwrap_or_default();
            let state = match i.state {
                ResourceState::Asleep => "asleep",
                ResourceState::Working => "working",
                ResourceState::Idle => "idle",
            };
            let who = if matches!(i.kind, ResourceKind::Agent | ResourceKind::AgentPane) { format!(" ({})", i.label) } else { String::new() };
            r.push_str(&format!("  {:>9}  {}{who}{feature}, {state}\n", if i.state == ResourceState::Asleep { "–".to_string() } else { size(i.memory) }, kind_label(i.kind)));
        }
    }
    MemoryView { own, items, total, machine, report: r }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, cpu: f32, rss_kb: u64) -> ProcSample {
        ProcSample { pid, ppid, cpu, rss_kb }
    }

    fn named(pid: u32, ppid: u32, rss_kb: u64, command: &str) -> NamedProc {
        NamedProc { sample: p(pid, ppid, 0.0, rss_kb), command: command.into() }
    }

    #[test]
    fn ps_lines_with_programs_keep_spaces_in_paths() {
        let got = parse_ps_named("  10     1   0.5  2048 /Applications/Threadline.app/Contents/MacOS/Threadline\n 11 10 0,0 100 /Applications/Google Chrome.app/Contents/MacOS/Google Chrome\nbad line\n");
        assert_eq!(got.len(), 2);
        assert_eq!(got[1].command, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
        assert_eq!(got[1].sample.rss_kb, 100);
    }

    #[test]
    fn own_processes_split_the_daemon_from_what_it_started_and_find_the_app() {
        const APP: &str = "/Applications/Threadline.app/Contents/MacOS";
        let procs = vec![
            named(1, 0, 10, "/sbin/launchd"),
            named(100, 1, 40_000, &format!("{APP}/Threadline")),
            named(200, 1, 30_000, &format!("{APP}/threadline-daemon")),
            named(201, 200, 100_000, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
            named(202, 201, 50_000, "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Helper"),
            named(203, 200, 500_000, "/usr/local/bin/claude"),
            named(204, 203, 9_000, &format!("{APP}/threadline")),
            named(205, 200, 100, "/usr/bin/caffeinate"),
            named(206, 200, 2_000, "/usr/bin/git"),
            named(300, 1, 7_000, &format!("{APP}/threadline")),
            named(301, 1, 31_000, "/Users/me/dev/target/debug/threadline-daemon"),
            named(302, 1, 5_000, "/usr/local/bin/threadline"),
            named(400, 1, 900_000, "/usr/bin/some-other-app"),
        ];
        let own = own_processes(&procs, 200, &[203], Some(APP));
        let rows: Vec<(OwnRole, u32, u64, u32)> = own.iter().map(|p| (p.role, p.pid, p.memory / 1024, p.processes)).collect();
        assert_eq!(rows[0], (OwnRole::Daemon, 200, 32_000, 2), "the daemon first, with the helpers it runs: {rows:?}");
        assert_eq!(rows[1], (OwnRole::Browser, 201, 150_000, 2), "then the biggest: the browser with its helpers");
        assert!(rows.contains(&(OwnRole::Awake, 205, 100, 1)));
        assert!(rows.contains(&(OwnRole::App, 100, 40_000, 1)));
        assert!(rows.contains(&(OwnRole::Cli, 300, 7_000, 1)), "a threadline command from the same app");
        for other in [203, 204, 206, 301, 302, 400] {
            assert!(!rows.iter().any(|r| r.1 == other), "{other} isn't one of this Threadline's own rows: {rows:?}");
        }
    }

    #[test]
    fn the_report_lists_groups_without_titles_or_paths() {
        let own = vec![OwnProcess { role: OwnRole::Daemon, name: "threadline-daemon".into(), pid: 7, memory: 31 << 20, cpu: 0.0, processes: 1 }];
        let item = |kind, memory, state, title: &str| ResourceItem {
            id: "x".into(),
            repo: "/Users/me/secret-repo".into(),
            repo_name: "secret-repo".into(),
            feature: Some(FeatureId::from_number(3)),
            title: Some(title.into()),
            kind,
            label: "Claude Code".into(),
            cpu: 0.0,
            memory,
            processes: 1,
            state,
            idle_ms: None,
            asleep_since_ms: None,
            session: None,
        };
        let v = memory_view(own, vec![item(ResourceKind::AgentPane, 420 << 20, ResourceState::Idle, "Private plan"), item(ResourceKind::Terminal, 0, ResourceState::Asleep, "Other")], None);
        assert_eq!(v.total, 451 << 20);
        assert!(v.report.contains("Threadline in all: 451 MB"), "{}", v.report);
        assert!(v.report.contains("31 MB  Background service (threadline-daemon, pid 7)"), "{}", v.report);
        assert!(v.report.contains("420 MB  Agent terminal (Claude Code) · FEAT-3, idle"), "{}", v.report);
        assert!(v.report.contains("Previews and commands\n  none"), "{}", v.report);
        assert!(!v.report.contains("secret") && !v.report.contains("Private plan"), "{}", v.report);
    }

    #[test]
    fn ps_lines_parse_and_bad_lines_are_skipped() {
        let text = "    1     0   0.3  12000\n  812     1  12,5   2048\ngarbage\n";
        assert_eq!(parse_ps(text), vec![p(1, 0, 0.3, 12000), p(812, 1, 12.5, 2048)]);
    }

    #[test]
    fn a_tree_adds_up_children_and_leaves_out_other_owners() {
        let tree = ProcTree::new(&[p(10, 1, 1.0, 100), p(11, 10, 20.0, 1000), p(12, 11, 5.0, 500), p(13, 10, 30.0, 4000), p(14, 13, 1.0, 10), p(99, 1, 50.0, 9)]);
        let agent = tree.usage(11, &[]);
        assert_eq!((agent.cpu, agent.memory, agent.processes), (25.0, 1500 * 1024, 2));
        let daemon = tree.usage(10, &[11, 13]);
        assert_eq!((daemon.cpu, daemon.memory, daemon.processes), (1.0, 100 * 1024, 1));
        assert_eq!(tree.usage(500, &[]).processes, 0, "a process that ended adds nothing");
        assert_eq!(tree.total_cpu(), 107.0);
    }

    #[test]
    fn vm_stat_and_df_read_what_is_in_use_and_free() {
        let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:                               10.\nPages active:                            100.\nPages wired down:                         50.\nPages occupied by compressor:             10.\n";
        assert_eq!(parse_vm_stat(vm), Some(160 * 16384));
        assert_eq!(parse_vm_stat("nonsense"), None);
        let df = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s1s1 971350180 13980000 94000000 13% /\n";
        assert_eq!(parse_df(df), Some(94000000 * 1024));
        assert_eq!(parse_df_total(df), Some(971350180 * 1024));
    }

    #[test]
    fn pressure_levels() {
        assert_eq!(Pressure::from_level(1), Pressure::Normal);
        assert_eq!(Pressure::from_level(2), Pressure::Warn);
        assert_eq!(Pressure::from_level(4), Pressure::Critical);
        assert_eq!(Pressure::from_level(0), Pressure::Normal);
    }

    #[test]
    fn only_idle_resumable_parts_sleep_and_never_while_the_agent_works() {
        let min = 60_000;
        assert!(should_sleep(Sleeper::Preview, 31 * min, 30 * min, false));
        assert!(!should_sleep(Sleeper::Preview, 29 * min, 30 * min, false));
        assert!(!should_sleep(Sleeper::Preview, 90 * min, 30 * min, true), "a running run keeps its preview");
        assert!(should_sleep(Sleeper::AgentPane { resumable: true }, 31 * min, 30 * min, false));
        assert!(!should_sleep(Sleeper::AgentPane { resumable: false }, 90 * min, 30 * min, false));
        assert_eq!(state_for(true, false), ResourceState::Working);
        assert_eq!(state_for(false, true), ResourceState::Asleep);
    }
}
