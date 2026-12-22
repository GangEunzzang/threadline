use crate::{App, AppError, AppResult};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::corrections::{self, CorrectionCluster, RuleProposal, Said};
use tl_core::ports::{AgentEvent, RunRequest};
use tl_core::rule_checks::{self, CheckEvent, ChecksFile, EnforceView, Inputs, RuleCheck, Stage, Violation, CONFIG};
use tl_core::rules::{FindingLine, RuleKind, RuleLayer, RulePlace};
use tl_core::{t, EventKind};

/// Corrections are read from every feature and collected session; they are reused this long.
const FRESH: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(crate) struct EnforceState {
    said: Option<(Instant, Arc<Vec<Said>>)>,
    naming: Vec<String>,
}

fn short(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max { flat } else { format!("{}…", flat.chars().take(max).collect::<String>().trim_end()) }
}

impl App {
    /// Collected sessions changed: corrections are read again next time.
    pub(crate) fn forget_said(&self) {
        if let Ok(mut s) = self.inner.enforce.lock() {
            s.said = None;
        }
    }

    fn read_checks(&self) -> Result<ChecksFile, String> {
        ChecksFile::parse(&self.inner.ports.records.read_text(self.repo(), CONFIG).unwrap_or_default())
    }

    fn write_checks(&self, file: &ChecksFile) -> AppResult<()> {
        self.inner.ports.records.write_text(self.repo(), CONFIG, &file.to_text())?;
        Ok(())
    }

    /// What people said to agents here: messages in Threadline's features, and prompts of collected sessions.
    fn said(&self) -> Arc<Vec<Said>> {
        if let Some((at, said)) = self.inner.enforce.lock().ok().and_then(|s| s.said.clone())
            && at.elapsed() < FRESH
        {
            return said;
        }
        let store = &self.inner.ports.store;
        let mut out: Vec<Said> = Vec::new();
        for id in store.feature_ids().unwrap_or_default() {
            let Ok(events) = store.events(&id) else { continue };
            let mut title = String::new();
            for e in &events {
                match &e.kind {
                    EventKind::FeatureCreated { title: t, .. } => title = t.clone(),
                    EventKind::MessageSent { text } => out.push(Said { at_ms: e.at_ms, text: text.clone(), session: id.to_string(), from: format!("{id} {title}"), link: Some(format!("feature:{id}")) }),
                    _ => {}
                }
            }
        }
        if self.capture_settings().on {
            let threads = self.work_threads();
            let thread_of: HashMap<&str, &str> = threads.iter().flat_map(|t| t.sessions.iter().map(move |s| (s.id.as_str(), t.id.as_str()))).collect();
            for s in self.inner.ports.capture.sessions(self.repo()).iter() {
                let agent = tl_core::agent_cli::known_label(&s.agent).unwrap_or(&s.agent);
                let from = match &s.branch {
                    Some(b) => format!("{agent} on {b}"),
                    None => agent.to_string(),
                };
                for p in &s.prompts {
                    out.push(Said { at_ms: p.at_ms.unwrap_or(s.started_ms), text: p.text.clone(), session: s.id.clone(), from: from.clone(), link: thread_of.get(s.id.as_str()).map(|t| format!("thread:{t}")) });
                }
            }
        }
        let said = Arc::new(out);
        if let Ok(mut s) = self.inner.enforce.lock() {
            s.said = Some((Instant::now(), said.clone()));
        }
        said
    }

    /// The repository's own instruction file for a layer, existing or not.
    fn rule_target(&self, layer: RuleLayer) -> (String, bool) {
        let built = self.rules_built();
        let own = |f: &&tl_core::rules::RuleFile| f.place == RulePlace::Repo && f.kind == RuleKind::Instructions && f.layer == layer;
        let mut files: Vec<&tl_core::rules::RuleFile> = built.files.iter().filter(own).collect();
        files.sort_by_key(|f| (f.path.matches('/').count(), !f.path.to_lowercase().ends_with("agents.md"), f.path.clone()));
        match files.first() {
            Some(f) => (f.path.clone(), true),
            None if layer == RuleLayer::Personal => ("CLAUDE.local.md".into(), false),
            None => ("AGENTS.md".into(), false),
        }
    }

    fn proposal(&self, line: &str, layer: RuleLayer) -> RuleProposal {
        let (file, exists) = self.rule_target(layer);
        let text = exists.then(|| self.rules_built().texts.get(&file).cloned()).flatten();
        let (_, diff) = corrections::place_rule(text.as_deref(), line);
        RuleProposal { layer, file, create: !exists, line: line.to_string(), diff }
    }

    fn correction_groups(&self) -> Vec<CorrectionCluster> {
        let built = self.rules_built();
        let local = self.rules_local();
        let mut lines: Vec<FindingLine> = Vec::new();
        for f in built.files.iter().filter(|f| f.kind != RuleKind::Linked || f.place == RulePlace::Repo) {
            if let Some(text) = built.texts.get(&f.path) {
                lines.extend(tl_core::rules::rule_lines(text).into_iter().map(|(line, text)| FindingLine { file: f.path.clone(), line, text }));
            }
        }
        let mut groups = corrections::clusters(&self.said(), self.inner.ports.clock.now_ms(), &lines, &local.correction_names);
        groups.retain(|g| !local.corrections_dismissed.contains(&g.id));
        for g in groups.iter_mut().filter(|g| g.rule.is_none()) {
            g.proposal = Some(self.proposal(&g.label, RuleLayer::Team));
        }
        groups
    }

    pub fn enforce_view(&self) -> AppResult<EnforceView> {
        let ports = &self.inner.ports;
        let (checks, error) = match self.read_checks() {
            Ok(f) => (f.checks, None),
            Err(e) => (Vec::new(), Some(t!("{CONFIG} can't be read: {e}", "{CONFIG}를 읽을 수 없어요: {e}"))),
        };
        let mut corrections = self.correction_groups();
        let mut rows = rule_checks::rows(&checks, &ports.vcs.check_log(self.repo()), ports.clock.now_ms());
        let covers = |g: &CorrectionCluster, c: &RuleCheck| g.rule.as_ref().is_some_and(|l| l.text == c.rule && l.file == c.file) || g.label == c.rule;
        for r in &mut rows {
            if let Some(g) = corrections.iter().find(|g| covers(g, &r.check)) {
                r.corrections = g.weeks.clone();
            }
        }
        corrections.retain(|g| !checks.iter().any(|c| covers(g, c)));
        let private = self.record_private();
        let config = if private { ports.records.path(self.repo(), CONFIG).to_string_lossy().into_owned() } else { CONFIG.to_string() };
        let naming = self.inner.enforce.lock().map(|s| s.naming.clone()).unwrap_or_default();
        Ok(EnforceView { checks: rows, hooks: ports.vcs.rule_hooks(self.repo()), corrections, config, private, error, naming, ready: false, density_min: rule_checks::DENSITY_MIN as u32 })
    }

    /// Adds a check, or changes the one with the same id.
    pub fn save_check(&self, mut check: RuleCheck) -> AppResult<EnforceView> {
        check.rule = check.rule.trim().to_string();
        rule_checks::validate(&check).map_err(AppError::Rejected)?;
        let mut file = self.read_checks().map_err(AppError::Rejected)?;
        let taken: Vec<String> = file.checks.iter().map(|c| c.id.clone()).collect();
        match file.checks.iter_mut().find(|c| !check.id.is_empty() && c.id == check.id) {
            Some(c) => *c = check,
            None => {
                let asked = rule_checks::id_from(&check.id);
                check.id = if asked.is_empty() { rule_checks::new_id(&check.rule, &check.check, &taken) } else { asked };
                if taken.contains(&check.id) {
                    let id = &check.id;
                    return Err(AppError::Rejected(t!("Another check already has the id {id}. Pick a different one.", "{id}는 다른 검사가 쓰고 있는 id예요. 다른 이름을 골라 주세요.")));
                }
                file.checks.push(check);
            }
        }
        self.write_checks(&file)?;
        self.enforce_view()
    }

    /// The id a new check for `rule` would get, for the person to keep or change.
    pub fn check_id(&self, rule: &str) -> String {
        let taken: Vec<String> = self.read_checks().map(|f| f.checks.into_iter().map(|c| c.id).collect()).unwrap_or_default();
        let kind = rule_checks::suggest(rule).unwrap_or(rule_checks::CheckKind::DiffPattern { pattern: String::new(), paths: Vec::new() });
        rule_checks::new_id(rule, &kind, &taken)
    }

    pub fn remove_check(&self, id: &str) -> AppResult<EnforceView> {
        let mut file = self.read_checks().map_err(AppError::Rejected)?;
        file.checks.retain(|c| c.id != id);
        self.write_checks(&file)?;
        self.enforce_view()
    }

    /// Adds the checks to the repository's git hooks, calling `cli`, or takes them out.
    pub fn set_rule_hooks(&self, on: bool, cli: Option<&str>) -> AppResult<EnforceView> {
        if on && cli.is_none() {
            return Err(AppError::Rejected(t!("This copy of Threadline has no command-line tool for the hooks to call.", "이 Threadline에는 훅이 부를 명령줄 도구가 없어요.")));
        }
        self.inner.ports.vcs.set_rule_hooks(self.repo(), cli, on)?;
        self.enforce_view()
    }

    /// Writes a group's rule line into the layer's instruction file.
    pub fn accept_correction(&self, id: &str, layer: RuleLayer, line: Option<&str>) -> AppResult<EnforceView> {
        let group = self.correction_groups().into_iter().find(|g| g.id == id).ok_or_else(|| AppError::Rejected(t!("That correction is already handled.", "이미 처리된 교정이에요.")))?;
        if layer == RuleLayer::Global {
            return Err(AppError::Rejected(t!("Threadline writes rules into this repository's files only.", "Threadline은 이 저장소의 파일에만 규칙을 써요.")));
        }
        let line = line.map(str::trim).filter(|l| !l.is_empty()).unwrap_or(&group.label).to_string();
        let (file, exists) = self.rule_target(layer);
        let text = if exists { self.inner.ports.docs.read(self.repo(), &file)? } else { None };
        let (out, _) = corrections::place_rule(text.as_deref(), &line);
        self.inner.ports.docs.write(self.repo(), &file, &out)?;
        self.forget_rules();
        self.forget_doc_index();
        self.enforce_view()
    }

    pub fn dismiss_correction(&self, id: &str) -> AppResult<EnforceView> {
        self.save_rules_local(|l| {
            if !l.corrections_dismissed.iter().any(|d| d == id) {
                l.corrections_dismissed.push(id.to_string());
            }
        })?;
        self.enforce_view()
    }

    /// Asks the agent to name the rule a group of corrections amounts to.
    pub fn name_correction(&self, id: &str) -> AppResult<EnforceView> {
        let group = self.correction_groups().into_iter().find(|g| g.id == id).ok_or_else(|| AppError::Rejected(t!("That correction is already handled.", "이미 처리된 교정이에요.")))?;
        {
            let mut s = self.inner.enforce.lock().map_err(|_| AppError::Rejected("lock".into()))?;
            if s.naming.iter().any(|n| n == id) {
                return Err(AppError::Rejected(t!("An agent is already naming this rule.", "에이전트가 이미 이 규칙의 이름을 짓고 있어요.")));
            }
            s.naming.push(id.to_string());
        }
        let done = {
            let app = self.clone();
            let id = id.to_string();
            Arc::new(move || {
                if let Ok(mut s) = app.inner.enforce.lock() {
                    s.naming.retain(|n| *n != id);
                }
            })
        };
        let quotes: Vec<String> = group.quotes.iter().map(|q| format!("- {}", short(&q.text, 200))).collect();
        let prompt = format!("A person keeps correcting coding agents with messages like these:\n\n{}\n\nWrite the one rule for an AGENTS.md that would have prevented them: a single imperative line, at most 90 characters, in the language they are written in. Reply with the line only.", quotes.join("\n"));
        let started = (|| -> AppResult<()> {
            let driver = self.agent_driver(None)?;
            let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
            let said = Arc::new(Mutex::new(String::new()));
            let app = self.clone();
            let (id, done) = (id.to_string(), done.clone());
            let sink = Arc::new(move |ev: AgentEvent| match ev {
                AgentEvent::Text(text) => {
                    if let Ok(mut s) = said.lock() {
                        s.push_str(&text);
                        s.push('\n');
                    }
                }
                AgentEvent::Finished { ok, summary, .. } => {
                    let reply = summary.unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                    let line = reply.lines().map(|l| l.trim().trim_start_matches(['-', '*', ' ']).trim_matches('`')).find(|l| !l.is_empty()).unwrap_or("").to_string();
                    if ok && !line.is_empty() {
                        let _ = app.save_rules_local(|l| {
                            l.correction_names.insert(id.clone(), short(&line, 120));
                        });
                    }
                    done();
                }
                _ => {}
            });
            let cwd = self.repo().to_path_buf();
            let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
            let request = RunRequest { env: self.repo_agent_env(&cwd).unwrap_or_default(), cwd, prompt, resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
            self.start_side(tl_core::housekeeping::SideKind::RuleName, false, None, &driver, request, sink)?;
            Ok(())
        })();
        if let Err(e) = started {
            done();
            return Err(e);
        }
        self.enforce_view()
    }

    /// Runs the checks on what a ship is about to commit. Blocks name the rule; `allow` lets checks through once, logged.
    pub(crate) fn ship_rule_checks(&self, worktree: &Path, base: &str, message: &str, target: Option<&str>, allow: &[String]) -> AppResult<Vec<Violation>> {
        let ports = &self.inner.ports;
        let checks = match self.read_checks() {
            Ok(f) if !f.checks.is_empty() => f.checks,
            _ => return Ok(Vec::new()),
        };
        let changes = ports.vcs.rule_changes(worktree, base);
        let mut messages = ports.vcs.messages_since(worktree, base);
        messages.push(message.to_string());
        let input = Inputs { branch: target, changes: &changes, messages: &messages };
        let mut run = |command: &str| {
            let out = ports.checks.run(worktree, command);
            if out.ok { Ok(()) } else { Err(out.output) }
        };
        let found = rule_checks::evaluate(&checks, Stage::Ship, &input, allow, &mut run);
        if !found.is_empty() {
            let at_ms = ports.clock.now_ms();
            let events: Vec<CheckEvent> = found.iter().map(|v| CheckEvent { at_ms, stage: Stage::Ship, check: v.check.clone(), rule: v.rule.clone(), file: v.file.clone(), reason: v.reason.clone(), overridden: v.overridden, agent: false }).collect();
            ports.vcs.log_checks(self.repo(), &events);
        }
        let blocked: Vec<String> = found.iter().filter(|v| !v.overridden).map(Violation::line).collect();
        if !blocked.is_empty() {
            return Err(AppError::Rejected(blocked.join("\n")));
        }
        Ok(found)
    }
}
