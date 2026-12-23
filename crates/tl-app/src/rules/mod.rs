mod enforce;

use crate::{App, AppError, AppResult};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::context::{self, BriefItem, Briefing};
use tl_core::ports::{AgentEvent, DocFiles, RunRequest};
use tl_core::rules::{self, Built, FileText, FindingKind, Roots, RuleHere, RulePlace, RulesLocal, RulesView, Stat, World};
use tl_core::{t, FeatureId, FeatureView};

pub(crate) use enforce::EnforceState;

/// The rule files as read are reused this long without looking; the screen asks in bursts.
const FRESH: Duration = Duration::from_secs(3);
/// After this they are read again anyway, to pick up files that are new.
const STILL: Duration = Duration::from_secs(60);
const AGENTS_FILE: &str = "AGENTS.md";

#[derive(Default)]
pub(crate) struct RulesState {
    /// When it was read, a stamp of the files read, and those files.
    cache: Option<(Instant, u64, Vec<String>, Arc<Built>)>,
    summarising: Vec<String>,
    /// Bumped whenever what was read stops being true, so a read that started before can't be kept as the answer.
    epoch: u64,
}

struct Disk<'a>(&'a dyn DocFiles);

impl World for Disk<'_> {
    fn stat(&self, path: &str) -> Stat {
        self.0.rule_stat(path)
    }
    fn read(&self, path: &str) -> Option<FileText> {
        self.0.rule_read(path)
    }
    fn children(&self, path: &str) -> Vec<String> {
        self.0.rule_children(path)
    }
}

/// A collected thread as a briefing lists it: its issue key and title, then where it stands.
fn thread_item(t: tl_core::capture::WorkThread) -> BriefItem {
    let what = match &t.issue_key {
        Some(key) if !t.title.to_uppercase().starts_with(&key.to_uppercase()) => format!("{key} {}", t.title),
        _ => t.title.clone(),
    };
    let state = format!("{:?}", t.state).chars().fold(String::new(), |mut out, c| {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
        out
    });
    let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let mut detail = vec![state, count(t.sessions.len(), "session"), count(t.commits as usize, "commit")];
    detail.extend(t.prs.iter().take(3).map(|p| format!("PR #{}", p.number)));
    detail.retain(|d| !d.is_empty());
    BriefItem { what, detail: detail.join(", "), paths: t.areas.into_iter().map(|a| a.dir).collect() }
}

/// `to` as written from the folder of `from`, both relative to the repository.
fn relative(from: &str, to: &str) -> String {
    let dir: Vec<&str> = from.split('/').collect();
    let dir = &dir[..dir.len() - 1];
    let target: Vec<&str> = to.split('/').collect();
    let shared = dir.iter().zip(target.iter()).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<&str> = vec![".."; dir.len() - shared];
    parts.extend(&target[shared..]);
    parts.join("/")
}

impl App {
    fn roots(&self) -> Roots {
        Roots { repo: self.repo().to_string_lossy().trim_end_matches('/').to_string(), home: self.inner.ports.docs.rule_home() }
    }

    pub(crate) fn rules_local(&self) -> RulesLocal {
        self.inner.ports.store.rules_local().unwrap_or_default()
    }

    pub(crate) fn save_rules_local(&self, change: impl FnOnce(&mut RulesLocal)) -> AppResult<()> {
        let mut local = self.rules_local();
        change(&mut local);
        self.inner.ports.store.set_rules_local(&local)?;
        self.forget_rules();
        Ok(())
    }

    pub(crate) fn forget_rules(&self) {
        if let Ok(mut s) = self.inner.rules.lock() {
            s.cache = None;
            s.epoch += 1;
        }
    }

    /// Every rule file with what it points to, read within what the person allowed.
    pub(crate) fn rules_built(&self) -> Arc<Built> {
        let ports = &self.inner.ports;
        let root = self.repo();
        let roots = self.roots();
        if let Some((at, stamp, paths, built)) = self.inner.rules.lock().ok().and_then(|s| s.cache.clone())
            && (at.elapsed() < FRESH || (at.elapsed() < STILL && ports.docs.stamp(root, &paths) == stamp))
        {
            return built;
        }
        let epoch = self.inner.rules.lock().map(|s| s.epoch).unwrap_or(0);
        let candidates = ports.docs.rule_candidates(root);
        let files = ports.files.index(root).map(|f| f.as_ref().clone()).unwrap_or_default();
        let map = ports.maps.read(root).ok().flatten().unwrap_or_default();
        let local = self.rules_local();
        let mut built = rules::build(rules::Inputs { world: &Disk(ports.docs.as_ref()), roots: &roots, candidates: &candidates, local: &local, files: &files, map: &map });
        let in_repo: Vec<String> = built.files.iter().filter(|f| f.place == RulePlace::Repo).map(|f| f.path.clone()).collect();
        let committed = ports.docs.committed_ms(root, &in_repo);
        let docs = self.doc_entries().ok();
        for f in built.files.iter_mut().filter(|f| f.place == RulePlace::Repo) {
            if let Some(at) = committed.get(&f.path) {
                f.changed_ms = Some(*at);
            }
            if docs.as_ref().is_some_and(|docs| !docs.iter().any(|d| d.path == f.path)) {
                f.in_docs = false;
            }
        }
        let built = Arc::new(built);
        let paths: Vec<String> = built.files.iter().map(|f| roots.abs(&f.path)).collect();
        if let Ok(mut s) = self.inner.rules.lock()
            && s.epoch == epoch
        {
            s.cache = Some((Instant::now(), ports.docs.stamp(root, &paths), paths, built.clone()));
        }
        built
    }

    pub fn rules_view(&self) -> AppResult<RulesView> {
        let built = self.rules_built();
        let local = self.rules_local();
        let summarising = self.inner.rules.lock().map(|s| s.summarising.clone()).unwrap_or_default();
        let draft_ready = self.docs_view().map(|v| v.pending.iter().any(|p| p.change.path == AGENTS_FILE && !p.dismissed) || v.ready.iter().any(|r| r.paths.iter().any(|p| p == AGENTS_FILE))).unwrap_or(false);
        Ok(RulesView {
            files: built.files.clone(),
            findings: built.findings.clone(),
            asks: built.asks.clone(),
            allowed: local.allowed.clone(),
            refused: local.refused.clone(),
            secrets: built.secrets.clone(),
            areas: built.areas.iter().map(|a| a.name.clone()).collect(),
            context_on_start: local.context_on_start,
            summarising,
            drafting: self.updating(AGENTS_FILE),
            draft_ready,
        })
    }

    fn consent_folder(&self, folder: &str) -> AppResult<String> {
        let folder = folder.trim().trim_end_matches('/').to_string();
        let roots = self.roots();
        let abs = roots.abs(&folder);
        if rules::is_secret(&folder) {
            return Err(AppError::Rejected(t!("{folder} looks like it holds secrets. Threadline never reads it.", "{folder}에는 비밀 값이 있어 보여요. Threadline은 읽지 않아요.")));
        }
        if folder.is_empty() || abs == "/" || roots.home.as_deref() == Some(abs.as_str()) || !(folder.starts_with("~/") || folder.starts_with('/')) {
            return Err(AppError::Rejected(t!("Pick one folder outside the repository, not the whole home folder.", "홈 폴더 전체가 아니라 저장소 밖의 폴더 하나를 골라 주세요.")));
        }
        Ok(folder)
    }

    /// Answers a consent card: `Some(true)` allows reading the folder, `Some(false)` refuses it, `None` forgets the answer.
    pub fn rules_consent(&self, folder: &str, allow: Option<bool>) -> AppResult<RulesView> {
        let folder = self.consent_folder(folder)?;
        self.save_rules_local(|l| {
            l.allowed.retain(|f| *f != folder);
            l.refused.retain(|f| *f != folder);
            match allow {
                Some(true) => l.allowed.push(folder),
                Some(false) => l.refused.push(folder),
                None => {}
            }
        })?;
        self.rules_view()
    }

    /// One answer for the folders the grouped consent card listed. Only folders that are waiting for an answer take it.
    pub fn rules_consent_all(&self, folders: &[String], allow: bool) -> AppResult<RulesView> {
        let waiting: Vec<String> = self.rules_built().asks.iter().map(|a| a.folder.clone()).collect();
        let mut answered = Vec::new();
        for f in folders {
            let folder = self.consent_folder(f)?;
            if waiting.contains(&folder) && !answered.contains(&folder) {
                answered.push(folder);
            }
        }
        self.save_rules_local(|l| {
            l.allowed.retain(|f| !answered.contains(f));
            l.refused.retain(|f| !answered.contains(f));
            if allow { l.allowed.extend(answered) } else { l.refused.extend(answered) }
        })?;
        self.rules_view()
    }

    pub fn rules_dismiss(&self, id: &str) -> AppResult<RulesView> {
        self.save_rules_local(|l| {
            if !l.dismissed.iter().any(|d| d == id) {
                l.dismissed.push(id.to_string());
            }
        })?;
        self.rules_view()
    }

    /// The text of a rule file Threadline has read: in the repository, in an agent's folder, or in a folder the person allowed.
    pub fn rules_read(&self, path: &str) -> AppResult<String> {
        self.rules_built().texts.get(path).cloned().ok_or_else(|| AppError::Rejected(t!("{path} isn't one of this repository's rule files.", "{path}은(는) 이 저장소의 규칙 파일이 아니에요.")))
    }

    /// Points a broken pointer at the file it most likely means, in the rule file itself.
    pub fn rules_repoint(&self, id: &str) -> AppResult<RulesView> {
        let built = self.rules_built();
        let gone = || AppError::Rejected(t!("That pointer is already fixed.", "그 연결은 이미 고쳐졌어요."));
        let finding = built.findings.iter().find(|f| f.id == id && f.kind == FindingKind::Broken).ok_or_else(gone)?;
        let (Some(line), Some(to)) = (finding.lines.first(), finding.suggest.as_deref()) else { return Err(gone()) };
        let text = built.texts.get(&line.file).ok_or_else(gone)?;
        let written = relative(&line.file, to);
        let mut done = false;
        let fixed: Vec<String> = text
            .lines()
            .enumerate()
            .map(|(i, l)| {
                if i as u32 + 1 == line.line && l.contains(&line.text) && !done {
                    done = true;
                    l.replacen(&line.text, &written, 1)
                } else {
                    l.to_string()
                }
            })
            .collect();
        if !done {
            return Err(gone());
        }
        let mut out = fixed.join("\n");
        if text.ends_with('\n') {
            out.push('\n');
        }
        self.inner.ports.docs.write(self.repo(), &line.file, &out)?;
        self.forget_rules();
        self.forget_doc_index();
        self.rules_view()
    }

    /// Starts a feature that settles a conflict, a restatement or a broken pointer in the repository's rule files.
    pub fn rules_settle(&self, id: &str) -> AppResult<FeatureView> {
        let built = self.rules_built();
        let finding = built.findings.iter().find(|f| f.id == id).ok_or_else(|| AppError::Rejected(t!("That is already settled.", "이미 정리됐어요.")))?;
        let in_repo: Vec<&String> = finding.files.iter().filter(|f| !f.starts_with(['~', '/'])).collect();
        if in_repo.is_empty() {
            return Err(AppError::Rejected(t!("Neither file is in this repository. Open them and change one by hand.", "두 파일 모두 이 저장소에 없어요. 열어서 직접 고쳐 주세요.")));
        }
        let quoted: Vec<String> = finding.lines.iter().map(|l| format!("- `{}` line {}: {}", l.file, l.line, l.text)).collect();
        let (title, ask) = match finding.kind {
            FindingKind::Broken => (format!("Fix a broken pointer in {}", finding.files[0]), "The file below points to something that isn't there. Point it at the right file, or remove the pointer if the document is gone."),
            FindingKind::Conflict => (format!("Settle conflicting rules in {}", in_repo[0]), "These rule files tell agents opposite things. Keep one instruction and change or remove the other so they agree."),
            FindingKind::Differs | FindingKind::Duplicate => (format!("Say each rule once in {}", in_repo[0]), "These rule files state the same rules more than once. Keep each rule in one place and point to it from the other."),
        };
        let editable = in_repo.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ");
        let description = format!("{title}\n\n{ask}\n\n{}\n\nOnly change {editable}. Files outside the repository stay as they are.\n\n## Out of scope\n- Code changes\n", quoted.join("\n"));
        self.create_feature(&description)
    }

    /// The rule files that apply to a map area, a screen, a doc or a feature, most specific first.
    pub fn rules_here(&self, area: Option<&str>, screen: Option<&str>, doc: Option<&str>, feature: Option<&FeatureId>) -> AppResult<Vec<RuleHere>> {
        let built = self.rules_built();
        let mut paths: Vec<String> = Vec::new();
        let mut name: Option<String> = area.map(str::to_string);
        if let Some(a) = area.and_then(|a| built.areas.iter().find(|x| x.name == a)) {
            paths.extend(a.paths.iter().cloned());
        }
        if let Some(id) = screen {
            let map = self.inner.ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
            for a in &map.areas {
                if let Some(s) = a.screens.iter().find(|s| s.id == id) {
                    paths.extend(s.files.iter().cloned());
                    name = name.or_else(|| Some(a.name.clone()));
                }
            }
        }
        if let Some(path) = doc {
            paths.push(path.to_string());
            if let Some(d) = self.doc_entries()?.into_iter().find(|d| d.path == path) {
                paths.extend(d.refs);
                name = name.or_else(|| d.areas.first().cloned());
            }
        }
        if let Some(id) = feature {
            paths.extend(self.load(id)?.files.into_iter().map(|f| f.path));
        }
        let mut list = rules::rules_for(&built.files, &paths, name.as_deref());
        list.retain(|r| Some(r.path.as_str()) != doc);
        Ok(list)
    }

    /// Asks the agent for a one-line summary of a rule file; it shows in place of the first paragraph once written.
    pub fn rules_summarise(&self, path: &str) -> AppResult<RulesView> {
        let text = self.rules_read(path)?;
        {
            let mut s = self.inner.rules.lock().map_err(|_| AppError::Rejected("lock".into()))?;
            if s.summarising.iter().any(|p| p == path) {
                return Err(AppError::Rejected(t!("A summary of {path} is already being written.", "{path} 요약을 이미 쓰고 있어요.")));
            }
            s.summarising.push(path.to_string());
        }
        let done = {
            let app = self.clone();
            let path = path.to_string();
            move || {
                if let Ok(mut s) = app.inner.rules.lock() {
                    s.summarising.retain(|p| *p != path);
                    s.cache = None;
                }
            }
        };
        let started = (|| -> AppResult<()> {
            let driver = self.agent_driver(None)?;
            let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
            let app = self.clone();
            let prompt = rules::summary_prompt(path, &text);
            let (path, hash) = (path.to_string(), tl_core::doc_index::text_hash(&text));
            let said = Arc::new(Mutex::new(String::new()));
            let done = done.clone();
            let sink = Arc::new(move |ev: AgentEvent| match ev {
                AgentEvent::Text(text) => {
                    if let Ok(mut s) = said.lock() {
                        s.push_str(&text);
                        s.push('\n');
                    }
                }
                AgentEvent::Finished { ok, summary, .. } => {
                    let reply = summary.unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                    let line = reply.split_whitespace().collect::<Vec<_>>().join(" ");
                    if ok && !line.is_empty() {
                        let short: String = line.chars().take(320).collect();
                        let _ = app.save_rules_local(|l| {
                            l.summaries.insert(path.clone(), (hash.clone(), short));
                        });
                    }
                    done();
                }
                _ => {}
            });
            let cwd = self.repo().to_path_buf();
            let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
            let request = RunRequest { env: self.repo_agent_env(&cwd).unwrap_or_default(), cwd, prompt, resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
            self.start_side(tl_core::housekeeping::SideKind::RuleSummary, false, None, &driver, request, sink)?;
            Ok(())
        })();
        if let Err(e) = started {
            done();
            return Err(e);
        }
        self.rules_view()
    }

    /// Drafts an AGENTS.md from what the repository already does; the draft is reviewed on the Docs screen like any doc change.
    pub fn rules_draft(&self) -> AppResult<RulesView> {
        if self.updating(AGENTS_FILE) {
            return Err(AppError::Rejected(t!("AGENTS.md is already being drafted.", "AGENTS.md를 이미 만들고 있어요.")));
        }
        if self.inner.ports.docs.read(self.repo(), AGENTS_FILE)?.is_some() {
            return Err(AppError::Rejected(t!("This repository already has an AGENTS.md.", "이 저장소에는 이미 AGENTS.md가 있어요.")));
        }
        self.agent_driver(None)?;
        let files = self.inner.ports.files.index(self.repo()).map(|f| f.as_ref().clone()).unwrap_or_default();
        let id = self.docs_round(&t!("Write AGENTS.md", "AGENTS.md 쓰기"), "Instructions for coding agents, drafted from the conventions the code already follows.", AGENTS_FILE)?;
        self.run_docs_agent(&id, self.repo().to_string_lossy().into_owned(), rules::starter_prompt(&files), false)?;
        self.rules_view()
    }

    pub fn rules_context_on_start(&self) -> bool {
        self.rules_local().context_on_start
    }

    pub fn set_rules_context_on_start(&self, on: bool) -> AppResult<RulesView> {
        self.save_rules_local(|l| l.context_on_start = on)?;
        self.rules_view()
    }

    fn open_and_failing(&self) -> (Vec<BriefItem>, Vec<BriefItem>) {
        let mut open = Vec::new();
        let mut failing = Vec::new();
        for f in self.list_features().unwrap_or_default().into_iter().filter(|f| f.shipped.is_none()) {
            let paths: Vec<String> = f.files.iter().map(|c| c.path.clone()).collect();
            let state = if f.status_line.is_empty() { format!("{:?}", f.group).to_lowercase() } else { f.status_line.clone() };
            open.push(BriefItem { what: format!("{} {}", f.id, f.title), detail: state, paths: paths.clone() });
            if let Some(c) = f.checks.as_ref().filter(|c| c.ok == Some(false) && !c.stale) {
                failing.push(BriefItem { what: format!("{} checks", f.id), detail: format!("`{}` failed", c.command), paths: paths.clone() });
            }
            for s in f.screen_checks.iter().filter(|s| !s.passed && !s.stale) {
                failing.push(BriefItem { what: format!("{} journey of {}", f.id, s.name), detail: format!("{} of {} steps passed", s.steps_passed, s.steps), paths: paths.clone() });
            }
        }
        if let Ok(view) = self.feature_map() {
            for a in &view.map.areas {
                for s in &a.screens {
                    if view.screens.iter().any(|v| v.id == s.id && v.health == tl_core::map::Health::Failing) {
                        failing.push(BriefItem { what: format!("Map journey of {}", s.name), detail: format!("failing in {}", a.name), paths: s.files.clone() });
                    }
                }
            }
        }
        (open, failing)
    }

    /// One briefing for an agent about an area, a path, an issue or some words: rules, docs, recent changes, open work and failing checks.
    pub fn context(&self, query: &str, budget: Option<u32>) -> AppResult<Briefing> {
        let ports = &self.inner.ports;
        let built = self.rules_built();
        let files = ports.files.index(self.repo()).map(|f| f.as_ref().clone()).unwrap_or_default();
        let map = ports.maps.read(self.repo()).ok().flatten().unwrap_or_default();
        let docs = self.doc_entries().unwrap_or_default();
        let (history, _) = ports.docs.history(self.repo());
        let (open, failing) = self.open_and_failing();
        let threads: Vec<BriefItem> = self.work_threads().into_iter().map(thread_item).collect();
        let decisions = self.decision_items();
        let mut sources = context::Sources { rules: &built.files, areas: &built.areas, map: &map, files: &files, importers: &[], docs: &docs, history: &history, threads: &threads, decisions: &decisions, open: &open, failing: &failing };
        let target = context::resolve(query, &sources);
        let importers = if matches!(target.kind, context::TargetKind::Area | context::TargetKind::Path) { ports.docs.files_naming(self.repo(), &files, &context::import_needles(&target.paths)) } else { Vec::new() };
        sources.importers = &importers;
        Ok(context::brief(query, budget.unwrap_or(context::DEFAULT_BUDGET), &sources))
    }

    /// The few lines a session-start hook gives an agent.
    pub fn context_pointer(&self) -> String {
        let built = self.rules_built();
        let docs = self.doc_entries().map(|d| d.len()).unwrap_or(0);
        let name = self.repo().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let areas: Vec<String> = built.areas.iter().map(|a| a.name.clone()).collect();
        context::pointer(&name, built.files.len(), docs, &areas)
    }
}

#[cfg(test)]
mod tests {
    use super::relative;

    #[test]
    fn writes_a_pointer_relative_to_its_file() {
        assert_eq!(relative("AGENTS.md", "docs/guides/guide.md"), "docs/guides/guide.md");
        assert_eq!(relative(".claude/CLAUDE.md", "docs/style.md"), "../docs/style.md");
        assert_eq!(relative("docs/a/index.md", "docs/b/c.md"), "../b/c.md");
    }
}
