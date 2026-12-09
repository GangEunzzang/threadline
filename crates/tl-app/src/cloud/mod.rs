//! Cloud workspaces (CL): a feature runs on a machine elsewhere through a `WorkspaceProvider`.
//! Before each run the feature folder goes up as a git bundle; after it, what the agent changed
//! there comes back as a patch, so the Code tab, checks and shipping keep working on this Mac.

use crate::{App, AppError, AppResult};
use std::path::Path;
use std::sync::Arc;
use tl_core::cloud::{CloudProvider, CloudState, CloudStop, CloudView, RemoteExec};
use tl_core::ports::{Machine, MachineState, WorkspaceProvider};
use tl_core::{t, EventKind, FeatureId, FeatureView};

const BUNDLE_REF: &str = "refs/threadline/cloud";
const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// The command an agent's CLI is started with, to look for it on the machine.
fn agent_bin(agent: &str) -> &'static str {
    match agent {
        "codex" => "codex",
        _ => "claude",
    }
}

fn agent_package(agent: &str) -> &'static str {
    match agent {
        "codex" => "@openai/codex",
        _ => "@anthropic-ai/claude-code",
    }
}

fn machine_of(view: &CloudView) -> Option<Machine> {
    Some(Machine { name: view.name.clone()?, dir: view.dir.clone()? })
}

/// Makes the feature folder on the machine match `commit`, fetched from the bundle on stdin.
fn checkout_script(dir: &str, commit: &str, feature: &FeatureId) -> String {
    let q = tl_core::cloud::shell_quote;
    let bundle = format!("/tmp/threadline-{feature}.bundle");
    format!(
        "set -e; mkdir -p {d}; cd {d}; [ -d .git ] || git init -q; cat > {b}; git fetch -q {b} '+{r}/*:{r}/*'; rm -f {b}; git checkout -q -f --detach {c}; git clean -qfd",
        d = q(dir),
        b = q(&bundle),
        r = BUNDLE_REF,
        c = q(commit),
    )
}

/// Everything that changed on the machine since `commit`, untracked files too, as a binary patch.
fn changes_script(dir: &str, commit: &str) -> String {
    let q = tl_core::cloud::shell_quote;
    format!("set -e; cd {d}; git add -A; git diff --cached --binary {c}", d = q(dir), c = q(commit))
}

impl App {
    fn providers(&self) -> &[Arc<dyn WorkspaceProvider>] {
        &self.inner.ports.providers
    }

    fn provider(&self, id: &str) -> AppResult<Arc<dyn WorkspaceProvider>> {
        self.providers().iter().find(|p| p.id() == id).cloned().ok_or_else(|| AppError::Rejected(t!("Unknown cloud provider: {id}", "알 수 없는 클라우드 제공자예요: {id}")))
    }

    /// Every provider and whether it can be used now, asked side by side since each runs its CLI.
    pub fn cloud_providers(&self) -> Vec<CloudProvider> {
        let repo = self.inner.repo.clone();
        let lang = tl_core::i18n::korean();
        let jobs: Vec<_> = self
            .providers()
            .iter()
            .cloned()
            .map(|p| {
                let repo = repo.clone();
                std::thread::spawn(move || {
                    tl_core::i18n::set_korean(lang);
                    p.info(&repo)
                })
            })
            .collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    }

    fn cloud_busy(&self, id: &FeatureId) -> bool {
        self.inner.cloud_busy.lock().is_ok_and(|b| b.contains(id))
    }

    /// Runs `work` on its own thread, one cloud job per feature at a time; a failure is recorded on the thread.
    fn cloud_job(&self, id: &FeatureId, work: impl FnOnce(&App) -> AppResult<()> + Send + 'static) -> AppResult<()> {
        {
            let mut busy = self.inner.cloud_busy.lock().map_err(|_| AppError::Rejected("lock".into()))?;
            if !busy.insert(id.clone()) {
                return Err(AppError::Rejected(t!("The cloud machine is busy. Try again in a moment.", "클라우드 머신이 작업 중이에요. 잠시 뒤 다시 시도해 주세요.")));
            }
        }
        let app = self.clone();
        let feature = id.clone();
        let lang = tl_core::i18n::korean();
        std::thread::spawn(move || {
            tl_core::i18n::set_korean(lang);
            if let Err(e) = work(&app) {
                let _ = app.record(&feature, EventKind::CloudFailed { message: e.to_string() });
            }
            if let Ok(mut busy) = app.inner.cloud_busy.lock() {
                busy.remove(&feature);
            }
        });
        Ok(())
    }

    /// Moves the feature to a new machine at `provider`, stopped after `idle_min` minutes without runs.
    pub fn start_cloud(&self, id: &FeatureId, provider: &str, idle_min: u32) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        if let Some(cloud) = &feature.cloud
            && cloud.state != CloudState::Failed
        {
            return Err(AppError::Rejected(t!("This feature already runs on a cloud machine.", "이 기능은 이미 클라우드 머신에서 실행 중이에요.")));
        }
        let p = self.provider(provider)?;
        let info = p.info(&self.inner.repo);
        if !info.ready {
            return Err(AppError::Rejected(info.reason.unwrap_or_else(|| t!("{} can’t be used yet.", "{}를 아직 쓸 수 없어요.", info.label))));
        }
        if let Some(old) = feature.cloud.as_ref().and_then(machine_of) {
            let _ = self.provider(&feature.cloud.as_ref().map(|c| c.provider.clone()).unwrap_or_default()).map(|p| p.destroy(&old));
        }
        let (_, worktree, _, _) = self.ensure_worktree_for(id, &feature)?;
        let idle_min = if tl_core::cloud::IDLE_CHOICES.contains(&idle_min) { idle_min } else { tl_core::cloud::DEFAULT_IDLE_MIN };
        self.record(id, EventKind::CloudRequested { provider: info.id.clone(), label: info.label.clone(), machine: info.machine.clone(), idle_min, cost_per_hour: info.cost_per_hour })?;
        let repo_name = self.inner.repo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "repo".into());
        let name = tl_core::cloud::machine_name(&repo_name, id.as_str());
        let feature_id = id.clone();
        self.cloud_job(id, move |app| {
            let log = |text: &str| {
                let _ = app.record(&feature_id, EventKind::CloudStep { text: text.to_string() });
            };
            let machine = p.create(&app.inner.repo, &name, feature_id.as_str(), idle_min, &log)?;
            log(&t!("Copying the feature folder", "기능 폴더 복사 중"));
            if let Err(e) = app.push_folder(&feature_id, p.as_ref(), &machine, Path::new(&worktree)) {
                let _ = p.destroy(&machine);
                return Err(e);
            }
            app.record(&feature_id, EventKind::CloudReady { name: machine.name.clone(), dir: machine.dir.clone(), region: p.region(&machine), shell: p.shell(&machine) })?;
            // The agent's saved session stays on this Mac; on the machine it starts from a recap of the thread.
            app.record(&feature_id, EventKind::SessionCleared)?;
            Ok(())
        })?;
        self.load(id)
    }

    /// Sends the folder's files as they are now, and makes the machine's copy match them.
    fn push_folder(&self, id: &FeatureId, p: &dyn WorkspaceProvider, machine: &Machine, worktree: &Path) -> AppResult<String> {
        let vcs = &self.inner.ports.vcs;
        let commit = vcs.snapshot(worktree)?;
        let since = self.inner.cloud_synced.lock().ok().and_then(|s| s.get(id).cloned());
        let name = format!("{BUNDLE_REF}/{id}");
        let bundle = match vcs.bundle(worktree, &commit, &name, since.as_deref()) {
            Ok(b) => b,
            Err(_) => vcs.bundle(worktree, &commit, &name, None)?,
        };
        let mut out = p.exec(machine, &checkout_script(&machine.dir, &commit, id), &bundle)?;
        if !out.ok && since.is_some() {
            out = p.exec(machine, &checkout_script(&machine.dir, &commit, id), &vcs.bundle(worktree, &commit, &name, None)?)?;
        }
        if !out.ok {
            return Err(AppError::Rejected(t!("Copying the feature folder failed: {}", "기능 폴더를 복사하지 못했어요: {}", out.stderr.trim())));
        }
        if let Ok(mut synced) = self.inner.cloud_synced.lock() {
            synced.insert(id.clone(), commit.clone());
        }
        Ok(commit)
    }

    /// Brings what changed on the machine since the last copy back into the feature folder.
    fn pull_folder(&self, id: &FeatureId, p: &dyn WorkspaceProvider, machine: &Machine, worktree: &Path) -> AppResult<u32> {
        let Some(commit) = self.inner.cloud_synced.lock().ok().and_then(|s| s.get(id).cloned()) else {
            return Ok(0);
        };
        let out = p.exec(machine, &changes_script(&machine.dir, &commit), &[])?;
        if !out.ok {
            return Err(AppError::Rejected(t!("Reading the changes on the machine failed: {}", "머신의 변경을 읽지 못했어요: {}", out.stderr.trim())));
        }
        let files = self.inner.ports.vcs.apply_patch(worktree, &out.stdout)?;
        Ok(files.len() as u32)
    }

    /// Before a run of `agent`: when the feature is in the cloud, makes sure the machine is up and has
    /// the folder as it is now, and says how to start the agent there.
    pub(crate) fn cloud_before_run(&self, id: &FeatureId, feature: &FeatureView, agent: &str, worktree: &Path) -> AppResult<Option<RemoteExec>> {
        let Some(cloud) = &feature.cloud else { return Ok(None) };
        let not_ready = |why: String| Err(AppError::Rejected(why));
        match cloud.state {
            CloudState::Ready | CloudState::Stopped => {}
            CloudState::Starting => return not_ready(t!("The cloud machine is still starting.", "클라우드 머신이 아직 시작 중이에요.")),
            CloudState::Stopping => return not_ready(t!("The cloud machine is stopping.", "클라우드 머신이 멈추는 중이에요.")),
            CloudState::Failed => return not_ready(t!("The cloud machine failed. Remove it or start a new one.", "클라우드 머신에 문제가 생겼어요. 지우거나 새로 시작해 주세요.")),
        }
        if self.cloud_busy(id) {
            return not_ready(t!("The cloud machine is busy. Try again in a moment.", "클라우드 머신이 작업 중이에요. 잠시 뒤 다시 시도해 주세요."));
        }
        let p = self.provider(&cloud.provider)?;
        let machine = machine_of(cloud).ok_or_else(|| AppError::Rejected(t!("The cloud machine isn’t ready.", "클라우드 머신이 준비되지 않았어요.")))?;
        if cloud.state == CloudState::Stopped || p.state(&machine) != MachineState::Running {
            if p.state(&machine) == MachineState::Gone {
                self.record(id, EventKind::CloudFailed { message: t!("The cloud machine is gone.", "클라우드 머신이 없어졌어요.") })?;
                return not_ready(t!("The cloud machine is gone.", "클라우드 머신이 없어졌어요."));
            }
            p.start(&machine)?;
            self.record(id, EventKind::CloudReady { name: machine.name.clone(), dir: machine.dir.clone(), region: p.region(&machine), shell: p.shell(&machine) })?;
        }
        let bin = agent_bin(agent);
        let found = p.exec(&machine, &format!("command -v {bin}"), &[])?;
        if !found.ok {
            return not_ready(t!(
                "{bin} isn’t installed on the cloud machine. Use Install {bin} there, or open its shell.",
                "클라우드 머신에 {bin}이 설치돼 있지 않아요. ‘거기에 {bin} 설치’를 누르거나 셸을 열어 설치해 주세요."
            ));
        }
        self.push_folder(id, p.as_ref(), &machine, worktree)?;
        Ok(Some(p.remote(&machine)))
    }

    /// After a run on the machine: its changes come back to the feature folder.
    pub(crate) fn cloud_after_run(&self, id: &FeatureId, worktree: &Path) {
        let Ok(feature) = self.load(id) else { return };
        let Some(cloud) = feature.cloud.as_ref() else { return };
        let (Ok(p), Some(machine)) = (self.provider(&cloud.provider), machine_of(cloud)) else { return };
        match self.pull_folder(id, p.as_ref(), &machine, worktree) {
            Ok(files) => {
                let _ = self.record(id, EventKind::CloudPulled { files });
            }
            Err(e) => {
                let _ = self.record(id, EventKind::CloudStep { text: e.to_string() });
            }
        }
    }

    pub fn stop_cloud(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        let cloud = feature.cloud.clone().filter(|c| c.state == CloudState::Ready).ok_or_else(|| AppError::Rejected(t!("The cloud machine isn’t running.", "클라우드 머신이 실행 중이 아니에요.")))?;
        self.stop_machine(id, &cloud, CloudStop::You)?;
        self.load(id)
    }

    fn stop_machine(&self, id: &FeatureId, cloud: &CloudView, by: CloudStop) -> AppResult<()> {
        let p = self.provider(&cloud.provider)?;
        let machine = machine_of(cloud).ok_or_else(|| AppError::Rejected("no machine".into()))?;
        self.record(id, EventKind::CloudStopping)?;
        let feature_id = id.clone();
        self.cloud_job(id, move |app| {
            p.stop(&machine)?;
            app.record(&feature_id, EventKind::CloudStopped { by })?;
            Ok(())
        })
    }

    /// Starts a stopped machine again.
    pub fn resume_cloud(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        let cloud = feature.cloud.clone().filter(|c| c.state == CloudState::Stopped).ok_or_else(|| AppError::Rejected(t!("The cloud machine isn’t stopped.", "클라우드 머신이 멈춰 있지 않아요.")))?;
        let p = self.provider(&cloud.provider)?;
        let machine = machine_of(&cloud).ok_or_else(|| AppError::Rejected("no machine".into()))?;
        let feature_id = id.clone();
        self.record(id, EventKind::CloudStep { text: t!("Starting the machine", "머신 시작 중") })?;
        self.cloud_job(id, move |app| {
            p.start(&machine)?;
            app.record(&feature_id, EventKind::CloudReady { name: machine.name.clone(), dir: machine.dir.clone(), region: p.region(&machine), shell: p.shell(&machine) })?;
            Ok(())
        })?;
        self.load(id)
    }

    /// Brings the last changes back, deletes the machine, and the feature runs on this Mac again.
    pub fn bring_back(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        let cloud = feature.cloud.clone().ok_or_else(|| AppError::Rejected(t!("This feature runs on this Mac.", "이 기능은 이 Mac에서 실행 중이에요.")))?;
        let p = self.provider(&cloud.provider)?;
        let worktree = self.worktree_path(id, &feature);
        let feature_id = id.clone();
        let Some(machine) = machine_of(&cloud) else {
            self.record(id, EventKind::CloudRemoved { files: 0 })?;
            return self.load(id);
        };
        self.record(id, EventKind::CloudStep { text: t!("Bringing the changes back", "변경 가져오는 중") })?;
        self.cloud_job(id, move |app| {
            let files = match p.state(&machine) {
                MachineState::Gone => 0,
                state => {
                    if state == MachineState::Stopped {
                        p.start(&machine)?;
                    }
                    app.pull_folder(&feature_id, p.as_ref(), &machine, &worktree)?
                }
            };
            let _ = p.destroy(&machine);
            if let Ok(mut synced) = app.inner.cloud_synced.lock() {
                synced.remove(&feature_id);
            }
            app.record(&feature_id, EventKind::CloudRemoved { files })?;
            app.record(&feature_id, EventKind::SessionCleared)?;
            Ok(())
        })?;
        self.load(id)
    }

    /// Installs the agent's CLI on the machine with npm.
    pub fn cloud_install_agent(&self, id: &FeatureId, agent: &str) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let cloud = feature.cloud.clone().filter(|c| c.state == CloudState::Ready).ok_or_else(|| AppError::Rejected(t!("The cloud machine isn’t running.", "클라우드 머신이 실행 중이 아니에요.")))?;
        let p = self.provider(&cloud.provider)?;
        let machine = machine_of(&cloud).ok_or_else(|| AppError::Rejected("no machine".into()))?;
        let package = agent_package(agent);
        let bin = agent_bin(agent);
        self.record(id, EventKind::CloudStep { text: t!("Installing {bin}", "{bin} 설치 중") })?;
        let feature_id = id.clone();
        self.cloud_job(id, move |app| {
            let out = p.exec(&machine, &format!("npm install -g --silent {package} 2>&1 || sudo npm install -g --silent {package} 2>&1"), &[])?;
            let text = if out.ok { t!("{bin} is installed", "{bin}을 설치했어요") } else { t!("Installing {bin} failed: {}", "{bin}을 설치하지 못했어요: {}", String::from_utf8_lossy(&out.stdout).lines().last().unwrap_or_default()) };
            app.record(&feature_id, EventKind::CloudStep { text })?;
            Ok(())
        })?;
        self.load(id)
    }

    /// Opens Terminal with a shell on the machine; returns the command.
    pub fn cloud_shell(&self, id: &FeatureId) -> AppResult<String> {
        let feature = self.load(id)?;
        let shell = feature.cloud.as_ref().filter(|c| c.state == CloudState::Ready).and_then(|c| c.shell.clone());
        let shell = shell.ok_or_else(|| AppError::Rejected(t!("The cloud machine isn’t running.", "클라우드 머신이 실행 중이 아니에요.")))?;
        self.inner.ports.processes.open_terminal(&self.worktree_path(id, &feature), Some(&shell))?;
        Ok(shell)
    }

    /// Removes a failed machine's record (and the machine, if it's still there).
    pub fn remove_cloud(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let feature = self.idle(id)?;
        let Some(cloud) = feature.cloud.clone() else { return Ok(feature) };
        if cloud.state != CloudState::Failed {
            return Err(AppError::Rejected(t!("Bring the feature back to this Mac first.", "먼저 기능을 이 Mac으로 가져와 주세요.")));
        }
        if let (Ok(p), Some(machine)) = (self.provider(&cloud.provider), machine_of(&cloud)) {
            let _ = p.destroy(&machine);
        }
        self.record(id, EventKind::CloudRemoved { files: 0 })?;
        self.load(id)
    }

    /// Watches machines left idle and stops them; also settles machines a restart left half-way.
    pub fn arm_cloud(&self) {
        if self.inner.cloud_watching.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        if let Ok(features) = self.list_features() {
            for f in features {
                if f.cloud.as_ref().is_some_and(|c| matches!(c.state, CloudState::Starting | CloudState::Stopping)) {
                    let _ =self.record(&f.id, EventKind::CloudFailed { message: t!("Threadline stopped while the machine was changing state. Remove it and start again.", "머신 상태가 바뀌는 중에 Threadline이 멈췄어요. 지우고 다시 시작해 주세요.") });
                }
            }
        }
        let app = self.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(WATCH_EVERY);
            app.stop_idle_machines();
        });
    }

    fn stop_idle_machines(&self) {
        let now = self.inner.ports.clock.now_ms();
        let Ok(ids) = self.inner.ports.store.feature_ids() else { return };
        for id in ids {
            let Ok(events) = self.inner.ports.store.events(&id) else { continue };
            let Some(cloud) = CloudView::project(&events) else { continue };
            let running = FeatureView::project(&id, &events).is_some_and(|f| f.last_run.is_some_and(|r| r.running));
            let last = tl_core::cloud::last_active_ms(&events).unwrap_or(cloud.started_ms);
            if !running && !self.cloud_busy(&id) && cloud.idle_for(last, now) {
                let _ = self.stop_machine(&id, &cloud, CloudStop::Idle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_copy_is_fetched_from_the_bundle_and_checked_out_clean() {
        let script = checkout_script("/root/threadline/FEAT-1", "abc123", &FeatureId::from_number(1));
        assert!(script.contains("cat > /tmp/threadline-FEAT-1.bundle"));
        assert!(script.contains("git fetch -q /tmp/threadline-FEAT-1.bundle '+refs/threadline/cloud/*:refs/threadline/cloud/*'"));
        assert!(script.ends_with("git checkout -q -f --detach abc123; git clean -qfd"));
    }

    #[test]
    fn changes_include_new_files() {
        assert_eq!(changes_script("/w", "abc"), "set -e; cd /w; git add -A; git diff --cached --binary abc");
    }
}
