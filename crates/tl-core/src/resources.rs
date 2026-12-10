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

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, cpu: f32, rss_kb: u64) -> ProcSample {
        ProcSample { pid, ppid, cpu, rss_kb }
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
