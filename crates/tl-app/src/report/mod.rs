use crate::{App, AppError, AppResult};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tl_core::capture::PrState;
use tl_core::ports::{load_local, save_local, AgentEvent, RunRequest};
use tl_core::report::{self, FeatureWork, Inputs, Period, Prepared, Range, RepoWork, Report, ReportPr, ReportSettings};
use tl_core::{t, FeatureView};

/// Told when a report was prepared on schedule.
pub type ReportListener = Arc<dyn Fn(&Prepared) + Send + Sync>;

const SETTINGS: &str = "report";
const DAY_MS: i64 = 86_400_000;
const POLISH_WAIT: Duration = Duration::from_secs(180);

impl App {
    pub fn on_report(&self, listener: ReportListener) {
        if let Ok(mut l) = self.inner.report_listener.lock() {
            *l = Some(listener);
        }
    }

    pub fn report_settings(&self) -> ReportSettings {
        load_local(self.inner.ports.store.as_ref(), SETTINGS)
    }

    /// Saves the template and the schedule; where the last report ended and what was prepared stay as they are.
    pub fn set_report_settings(&self, settings: ReportSettings) -> AppResult<ReportSettings> {
        let kept = self.report_settings();
        let settings = ReportSettings { last_ms: kept.last_ms, prepared: kept.prepared, ..settings.cleaned() };
        save_local(self.inner.ports.store.as_ref(), SETTINGS, &settings)?;
        Ok(settings)
    }

    /// Remembers where the report you copied ended, for "since the last report".
    pub fn mark_reported(&self, to_ms: i64) -> AppResult<ReportSettings> {
        let now = self.inner.ports.clock.now_ms();
        let settings = ReportSettings { last_ms: Some(to_ms.min(now)), ..self.report_settings() };
        save_local(self.inner.ports.store.as_ref(), SETTINGS, &settings)?;
        Ok(settings)
    }

    fn feature_work(&self, f: &FeatureView) -> FeatureWork {
        let said = self.build_summary(&f.id).unwrap_or_default();
        let pr = f.shipped.as_ref().and_then(|s| {
            let url = s.url.clone()?;
            let state = if s.merged_ms.is_some() { PrState::Merged } else if s.closed { PrState::Closed } else { PrState::Open };
            Some(ReportPr { number: tl_core::ci::pr_number(&url)?, title: f.title.clone(), state, url })
        });
        FeatureWork {
            id: Some(f.id.clone()),
            title: f.title.clone(),
            summary: if said.trim().is_empty() { f.spec.lines().filter(|l| l.trim() != f.title.trim()).collect::<Vec<_>>().join("\n") } else { said },
            pr,
            landed_ms: f.shipped.as_ref().filter(|s| s.landed()).map(|s| s.merged_ms.unwrap_or(s.at_ms)),
            started_ms: f.created_ms,
            updated_ms: f.updated_ms,
            files: f.files.iter().map(|c| c.path.clone()).collect(),
            waiting: tl_core::ping::waiting_on_you(f).map(|(_, _, need)| need),
            adopted_thread: f.adopted_thread.clone(),
        }
    }

    /// What this repository adds to a report: its features, its collected threads and its open pull requests' checks.
    pub fn report_work(&self) -> RepoWork {
        let collected = self.capture_settings().on;
        RepoWork {
            name: self.repo().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            threads: if collected { self.work_details() } else { Vec::new() },
            features: self.list_features().unwrap_or_default().iter().filter(|f| f.parent.is_none() && f.automation.is_none()).map(|f| self.feature_work(f)).collect(),
            watch: self.ci_view().prs,
            collected,
            me: self.inner.ports.vcs.author(self.repo()),
        }
    }

    /// The time a period covers here, in this Mac's time zone.
    pub fn report_range(&self, period: Period) -> Range {
        let clock = &self.inner.ports.clock;
        let now = clock.now_ms();
        report::range(period, now, clock.local_offset_ms(now), self.report_settings().last_ms)
    }

    /// The report over `repos` (this repository's own work when empty) with this repository's template.
    pub fn report_over(&self, repos: &[RepoWork], range: Range) -> Report {
        let clock = &self.inner.ports.clock;
        let now = clock.now_ms();
        let own;
        let repos = if repos.is_empty() {
            own = [self.report_work()];
            &own[..]
        } else {
            repos
        };
        report::build(&Inputs { repos, range, template: &self.report_settings().template, now_ms: now, offset_ms: clock.local_offset_ms(range.from_ms) })
    }

    pub fn report(&self, period: Period) -> Report {
        self.report_over(&[], self.report_range(period))
    }

    /// Prepares last week's report when the schedule says one is due and none was prepared since. Nothing is sent anywhere.
    pub fn prepare_report_if_due(&self) -> Option<Prepared> {
        let settings = self.report_settings();
        if !settings.schedule.on {
            return None;
        }
        let clock = &self.inner.ports.clock;
        let now = clock.now_ms();
        let offset = clock.local_offset_ms(now);
        if !report::due(&settings, now, offset) {
            return None;
        }
        let due = report::last_due(&settings.schedule, now, offset);
        let to_ms = due - i64::from(settings.schedule.minute) * 60_000;
        let made = self.report_over(&[], Range { from_ms: to_ms - 7 * DAY_MS, to_ms });
        let prepared = Prepared { at_ms: now, from_ms: made.from_ms, to_ms: made.to_ms, markdown: made.markdown, text: made.text };
        save_local(self.inner.ports.store.as_ref(), SETTINGS, &ReportSettings { prepared: Some(prepared.clone()), ..settings }).ok()?;
        let listener = self.inner.report_listener.lock().ok().and_then(|l| l.clone());
        if let Some(l) = listener {
            l(&prepared);
        }
        Some(prepared)
    }

    /// Asks the repository's agent, read-only, to reword a report. The facts and the structure must come back unchanged, or the wording isn't used.
    pub fn polish_report(&self, markdown: &str) -> AppResult<String> {
        let driver = self.agent_driver(None)?;
        let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
        let (tx, rx) = mpsc::channel::<(bool, String)>();
        let said = Arc::new(Mutex::new(String::new()));
        let tx = Mutex::new(tx);
        let sink = Arc::new(move |ev: AgentEvent| match ev {
            AgentEvent::Text(text) => {
                if let Ok(mut s) = said.lock() {
                    s.push_str(&text);
                    s.push('\n');
                }
            }
            AgentEvent::Finished { ok, summary, .. } => {
                let reply = summary.filter(|s| s.trim_start().starts_with('#') || s.contains("```")).unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                if let Ok(tx) = tx.lock() {
                    let _ = tx.send((ok, reply));
                }
            }
            _ => {}
        });
        let cwd = self.repo().to_path_buf();
        let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
        let request = RunRequest { env: self.repo_agent_env(&cwd).unwrap_or_default(), cwd, prompt: report::polish_prompt(markdown), resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
        let handle = self.start_side(tl_core::housekeeping::SideKind::ReportWording, false, None, &driver, request, sink)?;
        let (ok, reply) = rx.recv_timeout(POLISH_WAIT).map_err(|_| {
            handle.cancel();
            AppError::Rejected(t!("The agent took too long. The report is unchanged.", "에이전트가 너무 오래 걸려요. 보고서는 그대로예요."))
        })?;
        if !ok {
            return Err(AppError::Rejected(t!("The agent couldn't reword it. The report is unchanged.", "에이전트가 다듬지 못했어요. 보고서는 그대로예요.")));
        }
        report::polished(&reply, markdown).ok_or_else(|| AppError::Rejected(t!("The agent changed more than the wording, so its version wasn't used.", "에이전트가 문장 말고 다른 것도 바꿔서 쓰지 않았어요.")))
    }
}
