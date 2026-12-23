use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use tl_core::evidence::{MapRun, StepStatus};
use tl_core::living::{ChangeCause, JourneyRepair, RepairState};
use tl_core::map::{MapScreen, MapView};
use tl_core::{t, FeatureId, QueuedRun};

const DIFF: usize = 12_000;
const OUTPUT: usize = 4_000;

fn clip(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let end = (0..=max).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0);
    format!("{}\n…", &text[..end])
}

/// `map_in_folder`: the map is a file of the feature folder, so the agent can change the journey's steps there too.
fn prompt(s: &MapScreen, failed: &MapRun, causes: &[ChangeCause], diff: &str, map_in_folder: bool) -> String {
    let what = if map_in_folder {
        format!("the steps and pass condition of screen \"{}\" in threadline/map.json, and the test or script its command runs", s.id)
    } else {
        "the test or script its command runs".to_string()
    };
    let mut text = format!("The {} screen ({}) changed on purpose, and its journey now fails. Update the journey so it checks the screen as it is now: {what}. Don't change the app's own code.\n\n", s.name, s.route);
    text.push_str("Journeys on this screen:\n");
    for j in &s.journeys {
        text.push_str(&format!("- {}", j.name));
        if !j.steps.is_empty() {
            text.push_str(&format!("; steps: {}", j.steps.join(" → ")));
        }
        if !j.pass_when.is_empty() {
            text.push_str(&format!("; passes when: {}", j.pass_when));
        }
        if let Some(c) = &j.command {
            text.push_str(&format!("; command: `{c}`"));
        }
        text.push('\n');
    }
    text.push_str(&format!("\nThe failing run ({}):\n", failed.id));
    for st in failed.steps.iter().filter(|s| s.status == StepStatus::Fail) {
        text.push_str(&format!("- {} · {}: {}\n", st.journey, st.name, if st.detail.is_empty() { "failed" } else { &st.detail }));
    }
    if !failed.output.trim().is_empty() {
        text.push_str(&format!("Output (end):\n```\n{}\n```\n", clip(failed.output.trim(), OUTPUT)));
    }
    if !causes.is_empty() {
        text.push_str("\nWhat changed since the journey last passed:\n");
        for c in causes {
            let what = match (&c.commit, &c.feature) {
                (Some(commit), _) => format!("commit {commit}"),
                (None, Some(f)) => f.to_string(),
                _ => String::new(),
            };
            text.push_str(&format!("- {what}: {}\n", c.title));
        }
    }
    if !diff.trim().is_empty() {
        text.push_str(&format!("```diff\n{}\n```\n", clip(diff.trim(), DIFF)));
    }
    text.push_str("\nThreadline runs the journey again when you finish and keeps your change only if it passes. Say what you changed in the journey.");
    if tl_core::i18n::korean() {
        text.push_str("\n\n(Reply in Korean. Keep code, file names and JSON keys as they are.)");
    }
    text
}

impl App {
    /// Starts an agent on updating a screen's journeys after a change broke them; it runs in its own feature.
    pub fn update_journey(&self, screen: &str) -> AppResult<MapView> {
        self.start_repair(screen, false)?;
        self.feature_map()
    }

    fn start_repair(&self, screen: &str, auto: bool) -> AppResult<FeatureId> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let s = self.screen(&map, screen)?;
        s.command().ok_or_else(|| AppError::Rejected(t!("Give a journey a command first, such as an end-to-end test.", "먼저 사용 흐름에 명령을 정해 주세요. 예: end-to-end 테스트")))?;
        let runs = self.settle_runs(screen);
        let failed = runs
            .iter()
            .find(|r| r.feature.is_none() && !r.running())
            .filter(|r| !r.passed() && !r.interrupted)
            .cloned()
            .ok_or_else(|| AppError::Rejected(t!("The screen's last run didn't fail, so there's nothing to update.", "마지막 실행이 실패하지 않아 고칠 것 없음")))?;
        let passed_ms = runs.iter().find(|r| r.feature.is_none() && r.passed()).map(|r| r.started_ms);
        let (causes, busy) = {
            let life = self.living();
            // On its own, one try per screen until the screen passes again; a person can always ask for another.
            let busy = life.repair_for(screen).is_some_and(|r| matches!(r.state, RepairState::Building | RepairState::Checking) || (auto && r.started_ms > passed_ms.unwrap_or(i64::MIN)));
            (life.out_of_date(screen, passed_ms), busy)
        };
        if busy {
            return Err(AppError::Rejected(t!("An agent is already updating this screen's journeys.", "이미 에이전트가 이 화면의 사용 흐름을 고치는 중")));
        }
        let diff = self.diff_since(&s, &causes);
        let text = prompt(&s, &failed, &causes, &diff, !self.record_private());
        let feature = self.create_feature(&t!(
            "Update the {} journey\nThe {} screen changed and its journey fails. Update the journey to match the screen as it is now, without changing the app.",
            "{} 사용 흐름 고치기\n{} 화면이 바뀌어 사용 흐름이 실패함. 앱은 그대로 두고 사용 흐름을 지금 화면에 맞게 고치기",
            s.name,
            s.name
        ))?;
        self.approve_spec(&feature.id)?;
        {
            let _guard = self.inner.living.lock();
            let mut life = self.living();
            life.repairs.push(JourneyRepair { screen: s.id.clone(), feature: feature.id.clone(), failed_run: failed.id.clone(), started_ms: self.inner.ports.clock.now_ms(), state: RepairState::Building, run: None, auto });
            if life.repairs.len() > 50 {
                life.repairs.remove(0);
            }
            let _ = self.inner.ports.store.set_map_living(&life);
        }
        if let Err(e) = self.send_message(&feature.id, &text, SendOptions::default()) {
            self.set_repair(&feature.id, RepairState::Failed, None);
            return Err(e);
        }
        Ok(feature.id)
    }

    fn diff_since(&self, s: &MapScreen, causes: &[ChangeCause]) -> String {
        let Some(first) = causes.iter().find_map(|c| c.commit.clone()) else { return String::new() };
        let base = format!("{first}^");
        let mut out = String::new();
        for f in &s.files {
            if let Ok(d) = self.inner.ports.vcs.file_diff(self.repo(), &base, f) {
                out.push_str(&d);
                out.push('\n');
            }
            if out.len() > DIFF {
                break;
            }
        }
        out
    }

    fn set_repair(&self, feature: &FeatureId, state: RepairState, run: Option<String>) {
        let _guard = self.inner.living.lock();
        let mut life = self.living();
        if let Some(r) = life.repairs.iter_mut().rev().find(|r| &r.feature == feature) {
            r.state = state;
            if run.is_some() {
                r.run = run;
            }
            let _ = self.inner.ports.store.set_map_living(&life);
        }
    }

    pub(crate) fn repair_of(&self, feature: &FeatureId) -> Option<JourneyRepair> {
        self.living().repairs.into_iter().rev().find(|r| &r.feature == feature)
    }

    /// The agent finished updating a journey: run it again in the feature's folder.
    pub(crate) fn repair_built(&self, feature: &FeatureId) -> bool {
        let Some(r) = self.repair_of(feature).filter(|r| r.state == RepairState::Building) else { return false };
        let Ok(map) = self.inner.ports.maps.read(self.repo()) else { return false };
        let Some(s) = map.and_then(|m| self.screen(&m, &r.screen).ok()) else { return false };
        self.set_repair(feature, RepairState::Checking, None);
        self.enqueue(vec![QueuedRun { feature: Some(feature.clone()), screen: s.id, name: s.name, auto: true, batch: false }]);
        true
    }

    /// The journey ran again in the repair's folder.
    pub(crate) fn repair_checked(&self, feature: &FeatureId, screen: &str, run: &str, passed: bool) {
        if self.repair_of(feature).is_some_and(|r| r.state == RepairState::Checking && r.screen == screen) {
            self.set_repair(feature, if passed { RepairState::Passed } else { RepairState::Failed }, Some(run.to_string()));
        }
    }

    /// Repairs whose agent run ended without building, or whose check is gone, are left for review.
    pub(crate) fn settle_repairs(&self) {
        let open: Vec<JourneyRepair> = self.living().repairs.into_iter().filter(|r| matches!(r.state, RepairState::Building | RepairState::Checking)).collect();
        for r in open {
            let Ok(f) = self.load(&r.feature) else {
                self.set_repair(&r.feature, RepairState::Failed, None);
                continue;
            };
            let ended = f.last_run.as_ref().is_some_and(|run| !run.running);
            match r.state {
                RepairState::Building if ended && f.last_run.as_ref().and_then(|run| run.ok) == Some(true) => {
                    self.repair_built(&r.feature);
                }
                RepairState::Building if ended => self.set_repair(&r.feature, RepairState::Failed, None),
                RepairState::Checking => {
                    let queued = self.queue_view().waiting.iter().chain(self.queue_view().current.iter()).any(|q| q.feature.as_ref() == Some(&r.feature));
                    if !queued
                        && let Some(done) = f.screen_checks.iter().rev().find(|c| c.screen == r.screen && c.at_ms >= r.started_ms)
                    {
                        self.set_repair(&r.feature, if done.passed { RepairState::Passed } else { RepairState::Failed }, Some(done.run.clone()));
                    }
                }
                _ => {}
            }
        }
    }

    /// A run of the repository's own screen ended: a pass clears its out-of-date marks; a failure of an out-of-date screen may start a repair.
    pub(crate) fn after_screen_run(&self, run: &MapRun) {
        if run.feature.is_some() || run.interrupted {
            return;
        }
        if run.passed() {
            let _guard = self.inner.living.lock();
            let mut life = self.living();
            life.passed(&run.screen, run.started_ms);
            let _ = self.inner.ports.store.set_map_living(&life);
            return;
        }
        let auto = self.repo_config().ok().flatten().is_some_and(|c| c.auto_repair);
        if auto && !self.living().out_of_date(&run.screen, None).is_empty() {
            let _ = self.start_repair(&run.screen, true);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_repair_prompt_is_recognised_as_threadlines() {
        use tl_core::system_text::{sent_prompt, SentPrompt};
        let screen = super::MapScreen { id: "cart".into(), name: "Cart".into(), route: "/cart".into(), ..Default::default() };
        let text = super::prompt(&screen, &super::MapRun::default(), &[], "", false);
        assert_eq!(sent_prompt(&text).map(|s| s.kind), Some(SentPrompt::JourneyRepair));
    }
}
