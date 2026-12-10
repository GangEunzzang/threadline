//! Computer use (CU): the agent drives desktop apps through the `threadline-computer` tool. The person
//! allows each app once per feature or always for the repository; every action is a step with its
//! screenshot, kept as map-run evidence (QA-6) and shown in the chat.

use crate::{App, AppError, AppResult};
use tl_core::computer::{same_app, ComputerAnswer, ComputerGate, EVIDENCE_SCREEN};
use tl_core::evidence::{EvidenceStep, MapRun, StepStatus};
use tl_core::{t, EventKind, FeatureId, FeatureView};

/// One action the tool reports after doing it.
#[derive(Clone, Debug, Default)]
pub struct ComputerStep {
    pub app: String,
    pub action: String,
    pub name: String,
    pub ok: bool,
    pub detail: String,
    pub shot: Option<String>,
    pub ms: u64,
}

/// Puts the folder with Threadline's tools (the `PATH` entry of `tools`) in front of the command's PATH.
pub(crate) fn add_path(env: &mut Vec<(String, String)>, tools: &[(String, String)]) {
    let Some((_, dir)) = tools.iter().find(|(k, _)| k == "PATH") else { return };
    match env.iter_mut().find(|(k, _)| k == "PATH") {
        Some((_, path)) => *path = format!("{dir}:{path}"),
        None => env.push(("PATH".into(), format!("{dir}:{}", std::env::var("PATH").unwrap_or_default()))),
    }
}

/// What an agent run needs to call `threadline-computer`: the tool on its PATH, the socket, and its feature.
pub(crate) fn add_tools(env: &mut Vec<(String, String)>, tools: &[(String, String)], id: &FeatureId, repo: &std::path::Path) {
    add_path(env, tools);
    let mut put = |k: &str, v: String| {
        if !env.iter().any(|(n, _)| n == k) {
            env.push((k.into(), v));
        }
    };
    for (k, v) in tools.iter().filter(|(k, _)| k != "PATH") {
        put(k, v.clone());
    }
    put("THREADLINE_FEATURE", id.to_string());
    put("THREADLINE_REPO", repo.to_string_lossy().into_owned());
}

impl App {
    /// The evidence run for the feature's current agent run, made on first use.
    fn computer_run(&self, id: &FeatureId, feature: &FeatureView, app: &str) -> AppResult<(String, String)> {
        let seq = feature.last_run.as_ref().map(|r| r.run_id.to_string()).unwrap_or_else(|| id.to_string());
        let run_id = format!("cu-{}", seq.replace(['/', ':', ' '], "-"));
        let mut runs = self.inner.computer_runs.lock().map_err(|_| AppError::Rejected("lock".into()))?;
        if !runs.contains_key(&run_id) {
            let dir = self.inner.ports.runs.folder(&self.inner.repo, &run_id)?;
            let run = MapRun {
                id: run_id.clone(),
                screen: EVIDENCE_SCREEN.into(),
                command: "threadline-computer".into(),
                started_ms: self.inner.ports.clock.now_ms(),
                target: app.into(),
                feature: Some(id.clone()),
                ..MapRun::default()
            };
            self.inner.ports.runs.save(&self.inner.repo, &run)?;
            runs.insert(run_id.clone(), (run, dir.to_string_lossy().into_owned()));
        }
        let dir = runs.get(&run_id).map(|(_, d)| d.clone()).unwrap_or_default();
        Ok((run_id, dir))
    }

    /// Whether the feature's agent may drive `app` now. Asking puts a card in the chat and waits for the person.
    pub fn computer_gate(&self, id: &FeatureId, app: &str) -> AppResult<ComputerGate> {
        let app = app.trim();
        if app.is_empty() {
            return Err(AppError::Rejected(t!("Name the app to use.", "사용할 앱 이름을 알려 주세요.")));
        }
        let feature = self.load(id)?;
        let always = self.inner.ports.computer.always(&self.inner.repo);
        if feature.computer.allows(app, &always) {
            let (run, dir) = self.computer_run(id, &feature, app)?;
            return Ok(ComputerGate::Allowed { dir, run });
        }
        if feature.computer.denies(app) {
            return Ok(ComputerGate::Denied);
        }
        if !feature.computer.asking.as_deref().is_some_and(|a| same_app(a, app)) {
            self.record(id, EventKind::ComputerAsked { app: app.into() })?;
        }
        Ok(ComputerGate::Waiting)
    }

    /// The person's answer to the agent asking for an app.
    pub fn computer_answer(&self, id: &FeatureId, app: &str, answer: ComputerAnswer) -> AppResult<FeatureView> {
        if answer == ComputerAnswer::Always {
            let mut always = self.inner.ports.computer.always(&self.inner.repo);
            if !always.iter().any(|a| same_app(a, app)) {
                always.push(app.to_string());
                self.inner.ports.computer.set_always(&self.inner.repo, &always)?;
            }
        }
        self.record(id, EventKind::ComputerAnswered { app: app.into(), answer })?;
        self.load(id)
    }

    /// Keeps one action as a chat step and a step of the run's evidence.
    pub fn computer_record(&self, id: &FeatureId, run: &str, step: ComputerStep) -> AppResult<()> {
        let mut runs = self.inner.computer_runs.lock().map_err(|_| AppError::Rejected("lock".into()))?;
        let (record, _) = runs.get_mut(run).ok_or_else(|| AppError::Rejected(t!("That computer-use run is over.", "끝난 컴퓨터 사용 실행이에요.")))?;
        let n = record.steps.len() + 1;
        record.steps.push(EvidenceStep {
            journey: step.app.clone(),
            id: format!("cu-{n}"),
            name: step.name.clone(),
            status: if step.ok { StepStatus::Pass } else { StepStatus::Fail },
            detail: step.detail.clone(),
            ms: Some(step.ms),
            screenshot: step.shot.clone(),
            ..EvidenceStep::default()
        });
        record.finished_ms = Some(self.inner.ports.clock.now_ms());
        record.exit_code = Some(if record.steps.iter().all(|s| s.status != StepStatus::Fail) { 0 } else { 1 });
        self.inner.ports.runs.save(&self.inner.repo, record)?;
        drop(runs);
        self.record(
            id,
            EventKind::ComputerUsed { run: run.into(), app: step.app, action: step.action, name: step.name, ok: step.ok, detail: step.detail, shot: step.shot, ms: step.ms },
        )?;
        Ok(())
    }

    /// Apps agents may drive in this repository without asking.
    pub fn computer_always(&self) -> Vec<String> {
        self.inner.ports.computer.always(&self.inner.repo)
    }

    pub fn computer_forget(&self, app: &str) -> AppResult<Vec<String>> {
        let mut always = self.computer_always();
        always.retain(|a| !same_app(a, app));
        self.inner.ports.computer.set_always(&self.inner.repo, &always)?;
        Ok(always)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tools_folder_goes_in_front_of_a_path_already_set() {
        let mut env = vec![("PATH".to_string(), "/cli:/usr/bin".to_string()), ("THREADLINE_FEATURE".to_string(), "FEAT-2".to_string())];
        add_tools(&mut env, &[("PATH".into(), "/data/bin".into()), ("THREADLINE_SOCKET".into(), "/data/daemon.sock".into())], &FeatureId::from_number(2), std::path::Path::new("/r"));
        assert_eq!(env[0].1, "/data/bin:/cli:/usr/bin");
        assert!(env.contains(&("THREADLINE_SOCKET".into(), "/data/daemon.sock".into())));
        assert_eq!(env.iter().filter(|(k, _)| k == "THREADLINE_FEATURE").count(), 1);
        assert!(env.contains(&("THREADLINE_REPO".into(), "/r".into())));
    }
}
