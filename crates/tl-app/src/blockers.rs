use crate::{App, AppError, AppResult};
use tl_core::blocker::{blocker_for, clear, describe, detect, hint_probe, install_for, prepare_blocker, wait_for, Blocker, BlockerView, FixAction, FixProgress, Hint, Probe, ProbeState};
use tl_core::t;

pub(crate) const PACKAGES: &str = "packages";
const LOCKS: [(&str, &str); 6] = [
    ("pnpm-lock.yaml", "pnpm install"),
    ("yarn.lock", "yarn install"),
    ("bun.lock", "bun install"),
    ("bun.lockb", "bun install"),
    ("package-lock.json", "npm ci"),
    ("npm-shrinkwrap.json", "npm ci"),
];

/// The folder a checks command runs in: the feature's folder, or the one its leading `cd <dir> &&` names.
fn command_dir(command: &str) -> &str {
    command.trim_start().strip_prefix("cd ").and_then(|rest| rest.split_once("&&")).map(|(dir, _)| dir.trim().trim_matches(|c| c == '\'' || c == '"')).unwrap_or("")
}

fn quoted(path: &std::path::Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

/// A fix started from a card: what it said it would do and when.
#[derive(Clone)]
pub(crate) struct Started {
    label: String,
    command: String,
    started_ms: i64,
}

impl App {
    pub(crate) fn install_command(&self, dir: &std::path::Path) -> &'static str {
        LOCKS.iter().find(|(lock, _)| self.inner.ports.project.has_file(dir, lock)).map_or("npm install", |(_, cmd)| cmd)
    }

    /// The feature's checks ran in a folder with a package.json and no node_modules: its packages were never installed there. The card stays while its install is on show.
    pub fn missing_packages(&self, id: &tl_core::FeatureId, text: &str) -> Option<Blocker> {
        let feature = self.load(id).ok()?;
        let root = std::path::PathBuf::from(&feature.last_run.as_ref()?.worktree);
        let command = feature.checks.as_ref().map(|c| c.command.clone()).unwrap_or_default();
        let sub = command_dir(&command);
        if sub.split('/').any(|p| p == "..") {
            return None;
        }
        let dir = root.join(sub);
        let project = &self.inner.ports.project;
        let installing = self.inner.fixes.lock().is_ok_and(|f| f.contains_key(PACKAGES));
        if text.trim().is_empty() || !project.has_file(&dir, "package.json") || (project.has_file(&dir, "node_modules") && !installing) {
            return None;
        }
        let mut at = dir.clone();
        let install = loop {
            if let Some((_, cmd)) = LOCKS.iter().find(|(lock, _)| project.has_file(&at, lock)) {
                break (at.clone(), *cmd);
            }
            if at == root || !at.pop() || !at.starts_with(&root) {
                break (dir.clone(), "npm install");
            }
        };
        let (folder, cmd) = install;
        let shown = folder.strip_prefix(&root).ok().map(|p| p.to_string_lossy().into_owned()).filter(|p| !p.is_empty());
        Some(Blocker {
            id: PACKAGES.into(),
            title: t!("The packages aren’t installed in this feature’s folder", "기능 폴더에 패키지 설치 안 됨"),
            detail: match shown {
                Some(p) => t!("{p} has a package.json and no node_modules yet.", "{p}에 package.json은 있고 node_modules는 없음"),
                None => t!("It has a package.json and no node_modules yet.", "package.json은 있고 node_modules는 없음"),
            },
            fixes: vec![tl_core::blocker::BlockerFix { label: t!("Install dependencies", "패키지 설치"), action: FixAction::Command { command: format!("cd {} && {cmd}", quoted(&folder)) } }],
            probe: None,
        })
    }

    fn fix_key(&self, id: &str) -> String {
        format!("{}#fix#{id}", self.repo().display())
    }

    /// The cards for a failure: what its manifest said it needs, what its output points at, and the probes asked for, each once.
    pub fn find_blockers(&self, text: &str, needs: Vec<Blocker>, probes: Vec<Probe>) -> Vec<BlockerView> {
        self.find_blockers_for(text, needs, probes, None)
    }

    /// The same, for a run whose journey `command` completes fixes its harness only sketched.
    pub fn find_blockers_for(&self, text: &str, needs: Vec<Blocker>, probes: Vec<Probe>, command: Option<&str>) -> Vec<BlockerView> {
        let ports = &self.inner.ports;
        let facts = ports.probes.facts();
        let mut found: Vec<Blocker> = Vec::new();
        let packages = needs.iter().any(|b| b.id == PACKAGES);
        let mut push = |b: Blocker| {
            if !found.iter().any(|f| f.id == b.id) {
                found.push(b);
            }
        };
        for need in needs {
            match &need.probe {
                Some(p @ (Probe::Docker | Probe::Cli { .. })) if ports.probes.state(p) == ProbeState::Missing => push(blocker_for(p, &ProbeState::Missing, &facts, None)),
                _ => push(need),
            }
        }
        for hint in detect(text) {
            if let Hint::Cli(name) = &hint
                && ports.project.package_tool(self.repo(), name)
            {
                if !packages && !ports.project.has_file(self.repo(), &format!("node_modules/.bin/{name}")) {
                    push(Blocker {
                        id: PACKAGES.into(),
                        title: t!("The project’s packages aren’t installed", "프로젝트 패키지 설치 안 됨"),
                        detail: t!("The run needs {name}, which comes with them.", "실행에 필요한 {name}이(가) 패키지에 들어 있음"),
                        fixes: vec![tl_core::blocker::BlockerFix { label: t!("Install", "설치"), action: FixAction::Command { command: self.install_command(self.repo()).into() } }],
                        probe: None,
                    });
                }
                continue;
            }
            if packages && matches!(&hint, Hint::Cli(name) if install_for(name).is_none()) {
                continue;
            }
            match (&hint, hint_probe(&hint)) {
                (Hint::Prepare { label, why, fix }, _) => push(prepare_blocker(label, why, fix.as_deref(), command)),
                (Hint::Docker { needed_by }, Some(p)) => push(blocker_for(&p, &ports.probes.state(&p), &facts, needed_by.as_deref())),
                (_, Some(p)) => push(blocker_for(&p, &ports.probes.state(&p), &facts, None)),
                _ => {}
            }
        }
        if text.contains("Executable doesn't exist") && text.contains("playwright install") {
            let run = match self.install_command(self.repo()) {
                c if c.starts_with("yarn") => "yarn",
                c if c.starts_with("pnpm") => "pnpm exec",
                c if c.starts_with("bun") => "bunx",
                _ => "npx",
            };
            push(Blocker {
                id: "playwright-browser".into(),
                title: t!("Playwright’s browser isn’t installed", "Playwright 브라우저 설치 안 됨"),
                detail: t!("The test opens your pages in its own Chromium, which this version hasn’t downloaded yet.", "테스트가 페이지를 여는 전용 Chromium이 아직 없음"),
                fixes: vec![tl_core::blocker::BlockerFix { label: t!("Install", "설치"), action: FixAction::Command { command: format!("{run} playwright install chromium") } }],
                probe: None,
            });
        }
        for p in probes {
            push(Blocker { detail: String::new(), ..blocker_for(&p, &ports.probes.state(&p), &facts, None) });
        }
        let auto = ports.probes.auto_fixes(self.repo());
        found.into_iter().map(|b| self.blocker_view(b, &auto)).collect()
    }

    fn blocker_view(&self, blocker: Blocker, auto: &[String]) -> BlockerView {
        let ports = &self.inner.ports;
        let state = blocker.probe.as_ref().map(|p| ports.probes.state(p)).unwrap_or_default();
        let started = self.inner.fixes.lock().ok().and_then(|f| f.get(&blocker.id).cloned());
        let key = self.fix_key(&blocker.id);
        // Installed but not started yet: the card moved on to a new fix, so the finished install no longer stands for it.
        let moved_on = |s: &Started| !blocker.fixes.iter().any(|f| describe(&f.action) == s.command) && ports.processes.view(&key).is_some_and(|p| !p.running && p.exit_code == Some(0));
        let started = started.filter(|s| !moved_on(s));
        let fixing = started.map(|s| {
            let process = ports.processes.view(&self.fix_key(&blocker.id));
            let running = process.as_ref().is_some_and(|p| p.running);
            let ok = process.as_ref().filter(|p| !p.running).map(|p| p.exit_code == Some(0));
            FixProgress { label: s.label, command: s.command, started_ms: s.started_ms, running, ok, output: process.map(|p| crate::map::tail(&p.output)).unwrap_or_default() }
        });
        let cleared = match &blocker.probe {
            Some(p) => clear(p, &state),
            None => fixing.as_ref().is_some_and(|f| f.ok == Some(true)),
        };
        if cleared
            && fixing.as_ref().is_some_and(|f| !f.running)
            && let Ok(mut f) = self.inner.fixes.lock()
        {
            f.remove(&blocker.id);
        }
        BlockerView { wait_s: wait_for(blocker.probe.as_ref()), auto: auto.contains(&blocker.id), blocker, state, cleared, fixing }
    }

    /// Runs one of a card's fixes, after the person pressed it or chose to always allow it in this repository.
    pub fn fix_blocker(&self, blocker: Blocker, fix: usize) -> AppResult<BlockerView> {
        let chosen = blocker.fixes.get(fix).cloned().ok_or_else(|| AppError::Rejected(t!("That fix isn’t on the card.", "카드에 없는 해결 방법이에요.")))?;
        let command = match &chosen.action {
            FixAction::Command { command } => command.clone(),
            FixAction::OpenApp { app } => format!("open -a '{}'", app.replace('\'', "")),
            FixAction::Url { .. } | FixAction::Copy { .. } => return Err(AppError::Rejected(t!("This one opens or copies in the app.", "이건 앱에서 열거나 복사해요."))),
        };
        let ports = &self.inner.ports;
        let mut env = Vec::new();
        crate::computer::add_path(&mut env, &ports.agent_env);
        ports.processes.start_with(&self.fix_key(&blocker.id), self.repo(), &command, &env)?;
        let started = Started { label: chosen.label, command: describe(&chosen.action), started_ms: ports.clock.now_ms() };
        if let Ok(mut f) = self.inner.fixes.lock() {
            f.insert(blocker.id.clone(), started);
        }
        let auto = ports.probes.auto_fixes(self.repo());
        Ok(self.blocker_view(blocker, &auto))
    }

    /// Whether this repository fixes the blocker without asking from now on.
    pub fn set_blocker_auto(&self, id: &str, on: bool) -> AppResult<Vec<String>> {
        let probes = &self.inner.ports.probes;
        let mut ids: Vec<String> = probes.auto_fixes(self.repo()).into_iter().filter(|i| i != id).collect();
        if on {
            ids.push(id.to_string());
        }
        probes.set_auto_fixes(self.repo(), &ids)?;
        Ok(ids)
    }
}
