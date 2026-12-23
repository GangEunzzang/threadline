use crate::repos::Repos;
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tl_core::resources::{memory_view, own_processes, parse_ps_named, MemoryView, parse_df, parse_df_total, parse_ps, parse_vm_stat, state_for, FolderUsage, MachineStats, Pressure, ProcSample, ProcTree, ResourceItem, ResourceKind, ResourcesView};

/// Every 2 s while the Resources screen is open, every 15 s otherwise.
const FAST: Duration = Duration::from_secs(2);
const SLOW: Duration = Duration::from_secs(15);
const SLEEP_CHECK_MS: i64 = 30_000;
/// Folder sizes are measured again when older than this.
const FOLDERS_FRESH_MS: i64 = 5 * 60_000;
/// Work counted as busy: a share of one core above this.
const BUSY_CPU: f32 = 2.0;

struct Sample {
    procs: Vec<ProcSample>,
    machine: Option<MachineStats>,
    at: i64,
}

#[derive(Default)]
pub struct Monitor {
    latest: Mutex<Option<Sample>>,
    panel_until: AtomicI64,
    folders: Mutex<HashMap<String, (Option<u64>, i64)>>,
    measuring: AtomicBool,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Chip name, core count and memory size; they don't change while the daemon runs.
fn hardware() -> &'static (String, u32, u64) {
    static HW: OnceLock<(String, u32, u64)> = OnceLock::new();
    HW.get_or_init(|| {
        let text = run("sysctl", &["-n", "machdep.cpu.brand_string", "hw.ncpu", "hw.memsize"]).unwrap_or_default();
        let mut lines = text.lines();
        let chip = lines.next().unwrap_or_default().trim().to_string();
        let cores = lines.next().and_then(|l| l.trim().parse().ok()).unwrap_or(1);
        let memory = lines.next().and_then(|l| l.trim().parse().ok()).unwrap_or(0);
        (chip, cores, memory)
    })
}

fn sample(data_dir: &Path) -> Sample {
    let procs = run("ps", &["-axo", "pid=,ppid=,%cpu=,rss="]).map(|t| parse_ps(&t)).unwrap_or_default();
    let machine = cfg!(target_os = "macos").then(|| {
        let (chip, cores, memory_total) = hardware().clone();
        let level = run("sysctl", &["-n", "kern.memorystatus_vm_pressure_level"]).and_then(|t| t.trim().parse().ok()).unwrap_or(1);
        let total_cpu: f32 = procs.iter().map(|p| p.cpu).sum();
        let df = run("df", &["-kP", &data_dir.to_string_lossy()]);
        MachineStats {
            chip,
            cores,
            cpu: (total_cpu / cores.max(1) as f32).min(100.0),
            memory_total,
            memory_used: run("vm_stat", &[]).and_then(|t| parse_vm_stat(&t)).unwrap_or(0),
            pressure: Pressure::from_level(level),
            disk_free: df.as_deref().and_then(parse_df),
            disk_total: df.as_deref().and_then(parse_df_total),
        }
    });
    Sample { procs, machine, at: now_ms() }
}

fn du(path: &str) -> Option<u64> {
    let text = run("du", &["-sk", path])?;
    text.split_whitespace().next()?.parse::<u64>().ok().map(|kb| kb * 1024)
}

impl Monitor {
    pub fn watch(repos: &Arc<Repos>) {
        let weak = Arc::downgrade(repos);
        std::thread::spawn(move || {
            let mut last_sleep_check = 0;
            loop {
                let Some(repos) = weak.upgrade() else { return };
                let s = sample(&repos.data_dir);
                if let Ok(mut l) = repos.monitor.latest.lock() {
                    *l = Some(s);
                }
                let now = now_ms();
                let after = repos.machine.prefs().sleep_after_min;
                if after > 0 && now - last_sleep_check >= SLEEP_CHECK_MS {
                    last_sleep_check = now;
                    for app in repos.apps() {
                        app.sleep_idle(u64::from(after) * 60_000);
                    }
                }
                let monitor_open = || repos.monitor.panel_until.load(Ordering::Relaxed) > now_ms();
                let wait = if monitor_open() { FAST } else { SLOW };
                let started = std::time::Instant::now();
                let was_open = monitor_open();
                drop(repos);
                while started.elapsed() < wait {
                    std::thread::sleep(Duration::from_millis(250));
                    let Some(r) = weak.upgrade() else { return };
                    if !was_open && r.monitor.panel_until.load(Ordering::Relaxed) > now_ms() {
                        break;
                    }
                }
            }
        });
    }

    fn measure_folders(self: &Arc<Self>, paths: Vec<String>) {
        if paths.is_empty() || self.measuring.swap(true, Ordering::SeqCst) {
            return;
        }
        let monitor = self.clone();
        std::thread::spawn(move || {
            for path in paths {
                let size = du(&path);
                if let Ok(mut f) = monitor.folders.lock() {
                    f.insert(path, (size, now_ms()));
                }
            }
            monitor.measuring.store(false, Ordering::SeqCst);
        });
    }

    /// Threadline's own programs, measured now, and what it runs.
    pub fn memory(self: &Arc<Self>, repos: &Repos) -> MemoryView {
        let view = self.view(repos, false);
        let procs = run("ps", &["-axo", "pid=,ppid=,%cpu=,rss=,comm="]).map(|t| parse_ps_named(&t)).unwrap_or_default();
        let roots: Vec<u32> = repos.apps().iter().flat_map(|a| a.resource_owners()).map(|o| o.pid).collect();
        let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_string_lossy().into_owned()));
        memory_view(own_processes(&procs, std::process::id(), &roots, dir.as_deref()), view.items, view.machine)
    }

    /// What Threadline runs now. `full` is the Resources screen: it samples often while open and lists feature folders.
    pub fn view(self: &Arc<Self>, repos: &Repos, full: bool) -> ResourcesView {
        if full {
            self.panel_until.store(now_ms() + 6_000, Ordering::Relaxed);
        }
        let (procs, machine, sampled_ms) = match self.latest.lock().ok().and_then(|l| l.as_ref().map(|s| (s.procs.clone(), s.machine.clone(), s.at))) {
            Some(s) => s,
            None => {
                let s = sample(&repos.data_dir);
                (s.procs, s.machine, s.at)
            }
        };
        let tree = ProcTree::new(&procs);
        let mut items = Vec::new();
        let mut roots = Vec::new();
        let mut folders = Vec::new();
        let mut stale = Vec::new();
        let sizes = self.folders.lock().map(|f| f.clone()).unwrap_or_default();
        for app in repos.apps() {
            let repo = app.repo().to_string_lossy().into_owned();
            let repo_name = app.repo().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            for o in app.resource_owners() {
                roots.push(o.pid);
                let u = tree.usage(o.pid, &[]);
                if u.processes == 0 {
                    continue;
                }
                let working = o.kind == ResourceKind::Agent || u.cpu >= BUSY_CPU;
                let idle_ms = if working { None } else { o.idle_ms.filter(|ms| *ms != u64::MAX) };
                items.push(ResourceItem { id: o.id, repo: repo.clone(), repo_name: repo_name.clone(), feature: o.feature, title: o.title, kind: o.kind, label: o.label, cpu: u.cpu, memory: u.memory, processes: u.processes, state: state_for(working, false), idle_ms, asleep_since_ms: None, session: None });
            }
            for a in app.asleep_parts() {
                let title = app.feature(&a.feature).ok().map(|f| f.title);
                items.push(ResourceItem { id: a.id, repo: repo.clone(), repo_name: repo_name.clone(), feature: Some(a.feature), title, kind: a.kind, label: a.label, cpu: 0.0, memory: 0, processes: 0, state: state_for(false, true), idle_ms: None, asleep_since_ms: Some(a.since_ms), session: a.session });
            }
            if full {
                for w in app.worktrees().unwrap_or_default().into_iter().filter(|w| w.exists) {
                    let known = sizes.get(&w.path);
                    if known.is_none_or(|(_, at)| now_ms() - at > FOLDERS_FRESH_MS) {
                        stale.push(w.path.clone());
                    }
                    folders.push(FolderUsage { repo: repo.clone(), feature: w.feature, title: w.title, path: w.path, bytes: known.and_then(|(b, _)| *b), shipped: w.shipped, running: w.running, kept: w.kept });
                }
            }
        }
        if full {
            self.measure_folders(stale);
        }
        let me = std::process::id();
        let daemon = tree.usage(me, &roots);
        items.push(ResourceItem {
            id: "daemon".into(),
            repo: String::new(),
            repo_name: String::new(),
            feature: None,
            title: None,
            kind: ResourceKind::Daemon,
            label: "threadline-daemon".into(),
            cpu: daemon.cpu,
            memory: daemon.memory,
            processes: daemon.processes,
            state: state_for(daemon.cpu >= BUSY_CPU, false),
            idle_ms: None,
            asleep_since_ms: None,
            session: None,
        });
        let cpu = items.iter().map(|i| i.cpu).sum();
        let memory = items.iter().map(|i| i.memory).sum();
        let idle_memory = items.iter().filter(|i| matches!(i.kind, ResourceKind::Preview | ResourceKind::AgentPane) && i.idle_ms.is_some_and(|ms| ms >= 60_000)).map(|i| i.memory).sum();
        folders.sort_by_key(|f| std::cmp::Reverse(f.bytes));
        ResourcesView { machine, items, folders, cpu, memory, idle_memory, sampled_ms }
    }
}
