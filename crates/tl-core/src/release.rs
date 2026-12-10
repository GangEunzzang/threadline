use crate::feature::FeatureView;
use crate::ids::FeatureId;
use crate::t;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EnvKind {
    Preview,
    #[default]
    Staging,
    Production,
}

/// A place the app is deployed to by the person's own command.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Environment {
    pub name: String,
    #[serde(default)]
    pub kind: EnvKind,
    /// Runs from a clean copy of the release's code.
    pub deploy: String,
    /// Where the deployed app answers. For previews, `{branch}` becomes the branch name.
    #[serde(default)]
    pub url: String,
    /// A command that succeeds once the deployed app is up, e.g. `curl -fsS "$THREADLINE_BASE_URL"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
}

/// Shared by the team as the `deploy` part of `threadline/config.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeployConfig {
    /// Runs once per release, before the first deploy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    #[serde(default)]
    pub environments: Vec<Environment>,
}

impl DeployConfig {
    pub fn cleaned(&self) -> Self {
        let text = |s: &str| s.trim().to_string();
        let opt = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        Self {
            build: opt(&self.build),
            environments: self
                .environments
                .iter()
                .map(|e| Environment { name: text(&e.name), kind: e.kind, deploy: text(&e.deploy), url: text(&e.url), health: opt(&e.health) })
                .filter(|e| !e.name.is_empty() || !e.deploy.is_empty())
                .collect(),
        }
    }

    /// Why the config can't be saved, in words.
    pub fn problem(&self) -> Option<String> {
        let mut names = Vec::new();
        for e in &self.environments {
            if e.name.is_empty() {
                return Some(t!("Every environment needs a name.", "모든 환경에 이름이 있어야 해요."));
            }
            if e.deploy.is_empty() {
                return Some(t!("Give {} a deploy command.", "{} 환경에 배포 명령을 넣어 주세요.", e.name));
            }
            if names.contains(&e.name.to_lowercase()) {
                return Some(t!("Two environments are called {}.", "{} 이름의 환경이 두 개예요.", e.name));
            }
            names.push(e.name.to_lowercase());
        }
        if self.environments.iter().filter(|e| e.kind == EnvKind::Production).count() > 1 {
            return Some(t!("Only one environment can be production.", "프로덕션 환경은 하나만 둘 수 있어요."));
        }
        if self.environments.iter().filter(|e| e.kind == EnvKind::Preview).count() > 1 {
            return Some(t!("Only one environment can be the branch preview.", "브랜치 미리보기 환경은 하나만 둘 수 있어요."));
        }
        None
    }

    pub fn production(&self) -> Option<&Environment> {
        self.environments.iter().find(|e| e.kind == EnvKind::Production)
    }

    pub fn preview(&self) -> Option<&Environment> {
        self.environments.iter().find(|e| e.kind == EnvKind::Preview)
    }

    pub fn find(&self, name: &str) -> Option<&Environment> {
        self.environments.iter().find(|e| e.name == name)
    }
}

/// A branch name as it can appear in a URL or folder name.
pub fn slug(branch: &str) -> String {
    let s: String = branch.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "branch".into() } else { s }
}

impl Environment {
    pub fn url_for(&self, branch: &str) -> String {
        self.url.replace("{branch}", &slug(branch))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Build,
    Deploy,
    Health,
    Smoke,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    #[default]
    Waiting,
    Running,
    Passed,
    Failed,
    Skipped,
    /// Stopped part way because the release was cancelled.
    Cancelled,
}

/// One screen's journeys run against a deployed environment; the evidence is kept as a map run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SmokeScreen {
    pub screen: String,
    pub name: String,
    pub run: String,
    pub passed: bool,
    pub steps: u32,
    pub steps_passed: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReleaseStep {
    pub kind: StepKind,
    pub environment: Option<String>,
    pub command: String,
    /// Runs only after someone approves the release for production.
    pub production: bool,
    pub state: StepState,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub started_ms: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub finished_ms: Option<i64>,
    pub log: String,
    #[serde(default)]
    pub smoke: Vec<SmokeScreen>,
}

impl ReleaseStep {
    fn new(kind: StepKind, environment: Option<&Environment>, command: &str) -> Self {
        ReleaseStep {
            kind,
            environment: environment.map(|e| e.name.clone()),
            command: command.to_string(),
            production: environment.is_some_and(|e| e.kind == EnvKind::Production),
            state: StepState::Waiting,
            started_ms: None,
            finished_ms: None,
            log: String::new(),
            smoke: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReleaseKind {
    #[default]
    Release,
    Preview,
    Rollback,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReleaseState {
    #[default]
    Running,
    WaitingForUser,
    Done,
    Failed,
    Cancelled,
}

/// One trip of the code through build, deploy, smoke run and promote. Kept in `.threadline/releases/`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Release {
    pub id: u32,
    pub kind: ReleaseKind,
    /// The branch the code came from.
    pub branch: String,
    /// The commit that was built and deployed, filled in once it's checked out.
    pub commit: String,
    pub rollback_to: Option<u32>,
    pub note: String,
    pub features: Vec<FeatureId>,
    pub state: ReleaseState,
    pub steps: Vec<ReleaseStep>,
    /// Why it stopped, in words.
    pub error: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub approved_ms: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub finished_ms: Option<i64>,
}

impl Release {
    pub fn active(&self) -> bool {
        matches!(self.state, ReleaseState::Running | ReleaseState::WaitingForUser)
    }

    /// Environments this release's code reached: its deploy step passed.
    pub fn deployed_to(&self) -> Vec<&str> {
        self.steps.iter().filter(|s| s.kind == StepKind::Deploy && s.state == StepState::Passed).filter_map(|s| s.environment.as_deref()).collect()
    }

    pub fn deployed_ms(&self, env: &str) -> Option<i64> {
        self.steps.iter().find(|s| s.kind == StepKind::Deploy && s.state == StepState::Passed && s.environment.as_deref() == Some(env)).and_then(|s| s.finished_ms)
    }

    pub fn short(&self) -> &str {
        &self.commit[..self.commit.len().min(7)]
    }

    pub fn waiting_steps_to_skipped(&mut self) {
        for s in self.steps.iter_mut().filter(|s| s.state == StepState::Waiting) {
            s.state = StepState::Skipped;
        }
    }
}

/// The steps a new release goes through. Production steps wait for approval; previews and rollbacks deploy to one place.
pub fn plan(config: &DeployConfig, kind: ReleaseKind, smoke: bool) -> Vec<ReleaseStep> {
    let mut steps = Vec::new();
    if let Some(build) = &config.build {
        steps.push(ReleaseStep::new(StepKind::Build, None, build));
    }
    let targets: Vec<&Environment> = match kind {
        ReleaseKind::Release => config
            .environments
            .iter()
            .filter(|e| e.kind == EnvKind::Staging)
            .chain(config.production())
            .collect(),
        ReleaseKind::Preview => config.preview().into_iter().collect(),
        ReleaseKind::Rollback => config.production().into_iter().collect(),
    };
    for env in targets {
        steps.push(ReleaseStep::new(StepKind::Deploy, Some(env), &env.deploy));
        if let Some(h) = &env.health {
            steps.push(ReleaseStep::new(StepKind::Health, Some(env), h));
        }
        if smoke {
            steps.push(ReleaseStep::new(StepKind::Smoke, Some(env), ""));
        }
    }
    if kind != ReleaseKind::Release {
        for s in &mut steps {
            s.production = false;
        }
    }
    steps
}

/// The release now live on an environment: the one whose deploy there finished last.
pub fn live_on<'a>(releases: &'a [Release], env: &str) -> Option<&'a Release> {
    releases.iter().filter_map(|r| r.deployed_ms(env).map(|at| (at, r))).max_by_key(|(at, r)| (*at, r.id)).map(|(_, r)| r)
}

/// Features shipped since the last finished release and not part of one yet, oldest first.
pub fn unreleased<'a>(features: &'a [FeatureView], releases: &[Release]) -> Vec<&'a FeatureView> {
    let done: Vec<&Release> = releases.iter().filter(|r| r.kind == ReleaseKind::Release && r.state == ReleaseState::Done).collect();
    let since = done.iter().map(|r| r.created_ms).max().unwrap_or(i64::MIN);
    let mut out: Vec<&FeatureView> = features
        .iter()
        .filter(|f| f.shipped.as_ref().is_some_and(|s| s.landed() && s.at_ms > since))
        .filter(|f| !done.iter().any(|r| r.features.contains(&f.id)))
        .collect();
    out.sort_by_key(|f| f.shipped.as_ref().map(|s| s.at_ms).unwrap_or_default());
    out
}

/// The first paragraph of a spec, without headings or the title line it usually starts with.
pub(crate) fn summary(spec: &str, title: &str) -> String {
    spec.split("\n\n")
        .map(|p| p.lines().map(str::trim).filter(|l| !l.is_empty() && *l != title.trim()).collect::<Vec<_>>().join(" "))
        .find(|p| !p.is_empty() && !p.starts_with('#'))
        .unwrap_or_default()
}

pub(crate) fn decisions(spec: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in spec.lines() {
        let l = line.trim();
        if l.starts_with('#') {
            inside = l.trim_start_matches('#').trim().eq_ignore_ascii_case("decisions");
            continue;
        }
        if inside && let Some(item) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            let item = item.trim();
            if !item.is_empty() {
                out.push(item.to_string());
            }
        }
    }
    out
}

/// A release note drafted from each feature's thread: what it is, its decisions, its done-when items and its checks.
pub fn draft_note(features: &[&FeatureView]) -> String {
    if features.is_empty() {
        return String::new();
    }
    let mut note = String::new();
    for f in features {
        note.push_str(&format!("## {} ({})\n\n", f.title, f.id));
        let about = summary(&f.spec, &f.title);
        if !about.is_empty() && about != f.title {
            note.push_str(&format!("{about}\n\n"));
        }
        let decided = decisions(&f.spec);
        if !decided.is_empty() {
            note.push_str(&t!("**Decisions**\n", "**결정**\n"));
            for d in decided {
                note.push_str(&format!("- {d}\n"));
            }
            note.push('\n');
        }
        if !f.criteria.is_empty() {
            note.push_str(&t!("**Done when**\n", "**완료 조건**\n"));
            for c in &f.criteria {
                let done = f.progress.as_ref().and_then(|p| p.items.iter().find(|i| i.criterion.trim().eq_ignore_ascii_case(c.trim()))).is_some_and(|i| i.status == crate::spec::CriterionState::Done);
                note.push_str(&format!("- [{}] {c}\n", if done { "x" } else { " " }));
            }
            note.push('\n');
        }
        match &f.checks {
            Some(c) if c.ok == Some(true) && !c.stale => note.push_str(&t!("Checks: `{}` passed.\n\n", "점검: `{}` 통과\n\n", c.command)),
            Some(c) if c.ok == Some(false) => note.push_str(&t!("Checks: `{}` failed on the last run.\n\n", "점검: `{}` 마지막 실행 실패\n\n", c.command)),
            _ if f.qa_verified => note.push_str(&t!("Checked by hand.\n\n", "직접 확인함\n\n")),
            _ => {}
        }
        if let Some(url) = f.shipped.as_ref().and_then(|s| s.url.as_deref()) {
            note.push_str(&format!("{url}\n\n"));
        }
    }
    note.trim_end().to_string() + "\n"
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NoteDraft {
    pub note: String,
    pub features: Vec<FeatureId>,
    /// The branch a new release takes its code from.
    pub branch: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EnvView {
    pub environment: Environment,
    pub live: Option<u32>,
    pub live_commit: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub live_ms: Option<i64>,
    /// For a preview: where the newest preview is, with its branch filled in.
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReleasesView {
    pub config: DeployConfig,
    pub environments: Vec<EnvView>,
    /// Newest first.
    pub releases: Vec<Release>,
    /// Branches a preview can be made from: the main checkout's and every feature's.
    pub branches: Vec<String>,
    /// Map screens with journey commands, run as the smoke run.
    pub smoke_screens: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(name: &str, kind: EnvKind, health: bool) -> Environment {
        Environment { name: name.into(), kind, deploy: format!("deploy {name}"), url: format!("http://{name}/{{branch}}"), health: health.then(|| "curl".into()) }
    }

    fn config() -> DeployConfig {
        DeployConfig { build: Some("make".into()), environments: vec![env("prod", EnvKind::Production, true), env("pr", EnvKind::Preview, false), env("staging", EnvKind::Staging, true)] }
    }

    #[test]
    fn plans_staging_before_a_gated_production() {
        let steps = plan(&config(), ReleaseKind::Release, true);
        let names: Vec<(StepKind, Option<&str>, bool)> = steps.iter().map(|s| (s.kind, s.environment.as_deref(), s.production)).collect();
        assert_eq!(
            names,
            vec![
                (StepKind::Build, None, false),
                (StepKind::Deploy, Some("staging"), false),
                (StepKind::Health, Some("staging"), false),
                (StepKind::Smoke, Some("staging"), false),
                (StepKind::Deploy, Some("prod"), true),
                (StepKind::Health, Some("prod"), true),
                (StepKind::Smoke, Some("prod"), true),
            ]
        );
        let preview = plan(&config(), ReleaseKind::Preview, false);
        assert_eq!(preview.iter().map(|s| s.kind).collect::<Vec<_>>(), vec![StepKind::Build, StepKind::Deploy]);
        let back = plan(&config(), ReleaseKind::Rollback, false);
        assert!(back.iter().all(|s| !s.production), "a rollback was approved when it was asked for");
        assert_eq!(back.last().and_then(|s| s.environment.as_deref()), Some("prod"));
    }

    #[test]
    fn checks_the_config_and_fills_preview_urls() {
        assert_eq!(config().problem(), None);
        let mut c = config();
        c.environments.push(env("Prod", EnvKind::Staging, false));
        assert!(c.problem().is_some());
        let blank = DeployConfig { build: Some("  ".into()), environments: vec![Environment::default(), Environment { name: " qa ".into(), deploy: "x".into(), ..Environment::default() }] };
        let cleaned = blank.cleaned();
        assert_eq!(cleaned.build, None);
        assert_eq!(cleaned.environments.len(), 1);
        assert_eq!(cleaned.environments[0].name, "qa");
        assert_eq!(env("pr", EnvKind::Preview, false).url_for("feat/Cancel reasons"), "http://pr/feat-cancel-reasons");
    }

    fn released(id: u32, env: &str, at: i64, state: StepState) -> Release {
        let mut s = ReleaseStep::new(StepKind::Deploy, Some(&Environment { name: env.into(), ..Environment::default() }), "d");
        s.state = state;
        s.finished_ms = Some(at);
        Release { id, steps: vec![s], commit: format!("c{id}"), ..Release::default() }
    }

    #[test]
    fn the_last_good_deploy_is_live() {
        let rs = vec![released(1, "prod", 10, StepState::Passed), released(2, "prod", 30, StepState::Failed), released(3, "prod", 20, StepState::Passed), released(4, "staging", 40, StepState::Passed)];
        assert_eq!(live_on(&rs, "prod").map(|r| r.id), Some(3));
        assert_eq!(live_on(&rs, "staging").map(|r| r.id), Some(4));
        assert!(live_on(&rs, "preview").is_none());
        assert_eq!(rs[0].short(), "c1");
    }

    #[test]
    fn drafts_the_note_from_shipped_features() {
        use crate::event::{Event, EventKind, ShipMethod};
        let id = FeatureId::from_number(3);
        let spec = "Cancel reasons\nAsk why people cancel.\n\n## Done when\n- A reason is required\n\n## Decisions\n- Reasons are a fixed list\n";
        let ev = |seq: i64, at_ms: i64, kind: EventKind| Event { seq, feature_id: id.clone(), at_ms, v: 1, kind };
        let events = vec![
            ev(1, 100, EventKind::FeatureCreated { title: "Cancel reasons".into(), description: spec.into() }),
            ev(2, 200, EventKind::ChecksFinished { command: "npm test".into(), ok: true, output: String::new(), duration_ms: 1 }),
            ev(3, 300, EventKind::Shipped { method: ShipMethod::Merge, commit: "abc".into(), target: "main".into(), url: None }),
        ];
        let f = FeatureView::project(&id, &events).expect("projects");
        let features = vec![f];
        crate::i18n::set_korean(false);
        let list = unreleased(&features, &[]);
        let note = draft_note(&list);
        assert!(note.starts_with("## Cancel reasons (FEAT-3)\n\nAsk why people cancel."));
        assert!(note.contains("**Decisions**\n- Reasons are a fixed list"));
        assert!(note.contains("- [ ] A reason is required"));
        assert!(note.contains("Checks: `npm test` passed."));
        let mut done = Release { state: ReleaseState::Done, created_ms: 250, ..Release::default() };
        assert_eq!(unreleased(&features, std::slice::from_ref(&done)).len(), 1, "shipped after that release started");
        done.created_ms = 400;
        assert!(unreleased(&features, &[done]).is_empty());
        assert!(draft_note(&[]).is_empty());
    }
}
