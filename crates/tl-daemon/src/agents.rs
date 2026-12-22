use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tl_api::{AgentTrial, AgentUpdateRun};
use tl_core::agent_cli::{AgentCliView, AgentSpec, AgentUpdate};
use tl_core::ports::{AgentEvent, AgentList, RunRequest};
use tl_core::t;

const UPDATES_FRESH_MS: i64 = 60 * 60_000;

/// The agents this Mac runs: native drivers and presets, plus the person's own in `agents.yaml`.
pub struct Agents {
    file: PathBuf,
    claude: Arc<tl_agents::ClaudeSetup>,
    pub list: AgentList,
    custom: Mutex<Vec<AgentSpec>>,
    updates: Mutex<HashMap<String, AgentUpdate>>,
}

/// One **Try it** run of an agent entry, for the run ledger.
pub struct TrialRun {
    pub agent: String,
    pub started_ms: i64,
    pub duration_ms: u64,
    pub cost_usd: Option<f64>,
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl Agents {
    pub fn load(data_dir: &Path, claude: Arc<tl_agents::ClaudeSetup>) -> Self {
        let file = data_dir.join("agents.yaml");
        let custom = match std::fs::read_to_string(&file) {
            Ok(text) => tl_agents::parse_specs(&text).unwrap_or_else(|e| {
                eprintln!("threadline-daemon: {} can't be read: {e}", file.display());
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        let list = AgentList::from(tl_agents::all(claude.clone(), &custom));
        Self { file, claude, list, custom: Mutex::new(custom), updates: Mutex::new(HashMap::new()) }
    }

    fn custom(&self) -> Vec<AgentSpec> {
        self.custom.lock().map(|c| c.clone()).unwrap_or_default()
    }

    pub fn views(&self) -> Vec<AgentCliView> {
        tl_agents::cli_views(&self.list.all(), &self.custom())
    }

    fn store(&self, custom: Vec<AgentSpec>) -> Result<(), String> {
        let yaml = tl_agents::specs_yaml(&custom)?;
        let header = "# Agents added in Threadline. Same shape as the presets: see docs/guide.md, \"Add another agent\".\n";
        std::fs::write(&self.file, format!("{header}{yaml}")).map_err(|e| e.to_string())?;
        self.list.replace(tl_agents::all(self.claude.clone(), &custom));
        if let Ok(mut c) = self.custom.lock() {
            *c = custom;
        }
        Ok(())
    }

    pub fn save(&self, spec: AgentSpec, editing: Option<&str>) -> Result<Vec<AgentCliView>, String> {
        let mut custom = self.custom();
        let taken: Vec<String> = self.list.all().iter().map(|a| a.id().to_string()).filter(|id| Some(id.as_str()) != editing).collect();
        let taken: Vec<&str> = taken.iter().map(String::as_str).chain(tl_agents::NATIVE).collect();
        let problems = spec.problems(&taken);
        if let Some(first) = problems.into_iter().next() {
            return Err(first);
        }
        custom.retain(|s| Some(s.id.as_str()) != editing && s.id != spec.id);
        custom.push(spec);
        self.store(custom)?;
        Ok(self.views())
    }

    pub fn remove(&self, agent: &str) -> Result<Vec<AgentCliView>, String> {
        let mut custom = self.custom();
        let before = custom.len();
        custom.retain(|s| s.id != agent);
        if custom.len() == before {
            return Err(t!("Only agents you added can be removed.", "직접 추가한 에이전트만 지울 수 있어요."));
        }
        self.store(custom)?;
        Ok(self.views())
    }

    pub fn updates(&self, refresh: bool) -> Vec<AgentUpdate> {
        let now = now_ms();
        let custom = self.custom();
        let has_feed = |agent: &str| tl_agents::source_of(agent, &custom).is_some_and(|(_, s)| s.npm.is_some() || s.github.is_some() || s.brew.is_some());
        let views: Vec<AgentCliView> = self.views().into_iter().filter(|v| v.installed && has_feed(&v.agent)).collect();
        let due: Vec<&AgentCliView> = {
            let cache = self.updates.lock().map(|c| c.clone()).unwrap_or_default();
            views.iter().filter(|v| refresh || cache.get(&v.agent).is_none_or(|u| now - u.checked_ms > UPDATES_FRESH_MS || u.installed != v.version)).collect()
        };
        let fresh: Vec<AgentUpdate> = std::thread::scope(|s| {
            let jobs: Vec<_> = due
                .iter()
                .map(|v| {
                    let custom = &custom;
                    s.spawn(move || {
                        let (command, source) = tl_agents::source_of(&v.agent, custom).unwrap_or_default();
                        let (latest, error) = match tl_agents::updates::latest(&source) {
                            Ok(Some(l)) => (Some(l), None),
                            Ok(None) => (None, None),
                            Err(e) => (None, Some(e)),
                        };
                        let command = v.path.as_deref().and_then(|p| tl_agents::updates::update_command(Path::new(p), &command, &source));
                        AgentUpdate::new(v.agent.clone(), v.version.clone(), latest, command, error, now)
                    })
                })
                .collect();
            jobs.into_iter().filter_map(|j| j.join().ok()).collect()
        });
        let Ok(mut cache) = self.updates.lock() else { return fresh };
        for u in fresh {
            cache.insert(u.agent.clone(), u);
        }
        views.iter().filter_map(|v| cache.get(&v.agent).cloned()).collect()
    }

    pub fn update(&self, agent: &str) -> Result<AgentUpdateRun, String> {
        let command = self
            .updates(false)
            .into_iter()
            .find(|u| u.agent == agent)
            .and_then(|u| u.command)
            .ok_or_else(|| t!("There's no update command for this agent.", "이 에이전트는 업데이트 명령이 없어요."))?;
        let run = tl_agents::updates::run_update(&command);
        if let Ok(mut cache) = self.updates.lock() {
            cache.remove(agent);
        }
        let version = self.list.find(agent).and_then(|d| d.detect().version);
        Ok(AgentUpdateRun { ok: run.ok, output: run.output, version })
    }

    /// Runs the entry once, read-only, in an empty scratch folder, and reports what came back.
    /// The trial, and the run it made when the agent was started: when, how long and what it said it cost.
    pub fn try_spec_run(&self, spec: AgentSpec) -> (AgentTrial, Option<TrialRun>) {
        let problems = spec.problems(&[]);
        if let Some(first) = problems.into_iter().next() {
            return (AgentTrial { ok: false, lines: Vec::new(), error: Some(first) }, None);
        }
        let agent = spec.id.clone();
        let started_ms = now_ms();
        let began = Instant::now();
        let trial = self.try_checked(spec);
        let run = trial.1.then(|| TrialRun { agent, started_ms, duration_ms: began.elapsed().as_millis() as u64, cost_usd: trial.2 });
        (trial.0, run)
    }

    /// The trial, whether the agent was started, and its reported cost.
    fn try_checked(&self, spec: AgentSpec) -> (AgentTrial, bool, Option<f64>) {
        let dir = std::env::temp_dir().join(format!("threadline-try-{}", now_ms()));
        if std::fs::create_dir_all(&dir).is_err() || std::fs::write(dir.join("README.md"), "# Sample\n\nA scratch folder for trying an agent.\n").is_err() {
            return (AgentTrial { ok: false, lines: Vec::new(), error: Some(t!("Couldn't make a scratch folder.", "임시 폴더를 만들지 못했어요.")) }, false, None);
        }
        let driver = tl_agents::Generic::new(spec);
        let events: Arc<Mutex<Vec<AgentEvent>>> = Arc::default();
        let sink_events = events.clone();
        let req = RunRequest { remote: None,
            cwd: dir.clone(),
            prompt: "Reply with the single word READY.".into(),
            resume_session: None,
            allow_commands: false,
            read_only: true,
            extra_dirs: Vec::new(),
            model: Default::default(),
            allowed_tools: Vec::new(),
            resume_at: None,
            fork_session: false,
            home: None,
            env: Vec::new(),
        };
        use tl_core::ports::AgentDriver;
        let handle = match driver.start(req, Arc::new(move |e| sink_events.lock().map(|mut v| v.push(e)).unwrap_or(()))) {
            Ok(h) => h,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return (AgentTrial { ok: false, lines: Vec::new(), error: Some(e.to_string()) }, false, None);
            }
        };
        let until = Instant::now() + Duration::from_secs(120);
        let finished = loop {
            let done = events.lock().map(|v| v.iter().any(|e| matches!(e, AgentEvent::Finished { .. }))).unwrap_or(true);
            if done || Instant::now() > until {
                break done;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        if !finished {
            handle.cancel();
        }
        let _ = std::fs::remove_dir_all(&dir);
        let events = events.lock().map(|v| v.clone()).unwrap_or_default();
        let lines = events
            .iter()
            .filter_map(|e| match e {
                AgentEvent::Session(id) => Some(t!("Session {id}", "세션 {id}")),
                AgentEvent::Text(text) => Some(text.clone()),
                AgentEvent::Tool { name, target } => Some(format!("{name} {target}").trim().to_string()),
                _ => None,
            })
            .collect();
        let cost = events.iter().find_map(|e| if let AgentEvent::Finished { cost_usd, .. } = e { *cost_usd } else { None });
        let trial = match events.iter().find_map(|e| if let AgentEvent::Finished { ok, summary, .. } = e { Some((*ok, summary.clone())) } else { None }) {
            Some((true, _)) => AgentTrial { ok: true, lines, error: None },
            Some((false, summary)) => AgentTrial { ok: false, lines, error: Some(summary.unwrap_or_else(|| t!("It stopped with an error.", "오류로 멈췄어요."))) },
            None => AgentTrial { ok: false, lines, error: Some(t!("No answer within 2 minutes.", "2분 안에 답이 없었어요.")) },
        };
        (trial, true, cost)
    }
}
