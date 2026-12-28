use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use tl_core::ports::{
    AgentDriver, AgentEvent, AgentSink, Captures, CheckOutcome, Checks, Clock, ConfigFile, DesignFiles, DesignSystems, Detection, PortResult, Project, PullRequest,
    PullRequests, RunHandle, RunRequest, SpecFiles, Vcs,
};
use tl_core::{Capture, DesignSystemView, OffSystem, PresetInfo, SystemSource, Token, TokenKind, TokenValue, DesignSources, DesignVariant, FeatureId, FileChange, Preview, RepoConfig};

/// What every agent driver's stream must look like for the app to record a run.
pub fn agent_contract(events: &[AgentEvent]) {
    assert!(matches!(events.first(), Some(AgentEvent::Session(id)) if !id.is_empty()), "the session comes first: {events:?}");
    let finished: Vec<_> = events.iter().filter(|e| matches!(e, AgentEvent::Finished { .. })).collect();
    assert_eq!(finished.len(), 1, "exactly one end: {events:?}");
    assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "nothing after the end");
    for e in events {
        match e {
            AgentEvent::Text(t) => assert!(!t.trim().is_empty() && t.trim() == t),
            AgentEvent::Tool { name, target } => assert!(!name.is_empty() && target.chars().count() <= 160 || name == "TodoWrite"),
            _ => {}
        }
    }
}

#[derive(Default)]
pub struct FixedClock(AtomicI64);

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.0.fetch_add(1000, Ordering::SeqCst)
    }
}

/// Waits for something another thread brings about, and says what it waited for when it never comes.
pub fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !done() {
        assert!(std::time::Instant::now() < until, "timed out waiting for {what}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[derive(Default)]
pub struct MemorySpecs(pub Mutex<Vec<(FeatureId, String)>>);

impl SpecFiles for MemorySpecs {
    fn write(&self, _root: &Path, feature: &FeatureId, _title: &str, body: &str) -> PortResult<()> {
        if let Ok(mut v) = self.0.lock() {
            v.push((feature.clone(), body.into()));
        }
        Ok(())
    }
}

pub struct FakeChecks {
    pub ok: bool,
}

impl Checks for FakeChecks {
    fn suggest(&self, _dir: &Path) -> Option<String> {
        Some("cargo test".into())
    }
    fn run(&self, dir: &Path, command: &str) -> CheckOutcome {
        self.run_with(dir, command, &[])
    }
    fn run_with(&self, _dir: &Path, command: &str, env: &[(String, String)]) -> CheckOutcome {
        let vars: String = env.iter().map(|(k, v)| format!(" {k}={v}")).collect();
        CheckOutcome { ok: self.ok, output: format!("ran {command}{vars}"), duration_ms: 5 }
    }
}

/// Environment settings, keychain secrets, `.env` files and 1Password answers held in memory.
#[derive(Default)]
pub struct FakeVault {
    pub settings: Mutex<tl_core::secrets::EnvSettings>,
    pub secrets: Mutex<std::collections::HashMap<String, String>>,
    /// (file name, contents) at the top of every folder.
    pub files: Mutex<Vec<(String, String)>>,
    pub op: Mutex<std::collections::HashMap<String, String>>,
}

impl tl_core::ports::Vault for FakeVault {
    fn settings(&self, _repo: &Path) -> tl_core::secrets::EnvSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }
    fn save(&self, _repo: &Path, settings: &tl_core::secrets::EnvSettings) -> PortResult<()> {
        *self.settings.lock().map_err(|_| tl_core::ports::PortError::new("lock"))? = settings.clone();
        Ok(())
    }
    fn secret(&self, _repo: &Path, name: &str) -> Option<String> {
        self.secrets.lock().ok()?.get(name).cloned()
    }
    fn set_secret(&self, _repo: &Path, name: &str, value: &str) -> PortResult<()> {
        self.secrets.lock().map_err(|_| tl_core::ports::PortError::new("lock"))?.insert(name.into(), value.into());
        Ok(())
    }
    fn remove_secret(&self, _repo: &Path, name: &str) {
        if let Ok(mut s) = self.secrets.lock() {
            s.remove(name);
        }
    }
    fn one_password(&self) -> tl_core::ProviderStatus {
        tl_core::ProviderStatus::Ready
    }
    fn doppler(&self) -> tl_core::ProviderStatus {
        tl_core::ProviderStatus::Ready
    }
    fn doppler_read(&self, reference: &str) -> PortResult<String> {
        self.op_read(reference)
    }
    fn op_read(&self, reference: &str) -> PortResult<String> {
        self.op.lock().ok().and_then(|o| o.get(reference).cloned()).ok_or_else(|| tl_core::ports::PortError::new("no item"))
    }
    fn env_files(&self, _dir: &Path) -> Vec<String> {
        self.files.lock().map(|f| f.iter().map(|(n, _)| n.clone()).collect()).unwrap_or_default()
    }
    fn read_env_file(&self, _dir: &Path, name: &str) -> Option<String> {
        self.files.lock().ok()?.iter().find(|(n, _)| n == name).map(|(_, b)| b.clone())
    }
    fn lend(&self, _repo: &Path, keychain: &std::collections::BTreeMap<String, String>, refs: &std::collections::BTreeMap<String, String>) -> PortResult<()> {
        let lock = |_| tl_core::ports::PortError::new("lock");
        self.secrets.lock().map_err(lock)?.extend(keychain.clone());
        self.op.lock().map_err(lock)?.extend(refs.clone());
        Ok(())
    }
}

/// Two built-in profiles and no cookies.
#[derive(Default)]
pub struct FakeBrowser {
    pub active: Mutex<Option<String>>,
}

impl tl_core::ports::Browser for FakeBrowser {
    fn view(&self, _repo: &Path) -> tl_core::BrowserView {
        let profile = |id: &str, guest| tl_core::BrowserProfile { id: id.into(), name: id.into(), guest, cookies: 0 };
        let active = self.active.lock().ok().and_then(|a| a.clone()).unwrap_or_else(|| "default".into());
        tl_core::BrowserView { profiles: vec![profile("default", false), profile("guest", true)], active, sources: Vec::new() }
    }
    fn add(&self, _repo: &Path, name: &str) -> PortResult<tl_core::BrowserProfile> {
        Ok(tl_core::BrowserProfile { id: name.into(), name: name.into(), guest: false, cookies: 0 })
    }
    fn rename(&self, _repo: &Path, _id: &str, _name: &str) -> PortResult<()> {
        Ok(())
    }
    fn remove(&self, _repo: &Path, _id: &str) -> PortResult<()> {
        Ok(())
    }
    fn clear(&self, _repo: &Path, _id: &str) -> PortResult<()> {
        Ok(())
    }
    fn select(&self, _repo: &Path, id: &str) -> PortResult<()> {
        *self.active.lock().map_err(|_| tl_core::ports::PortError::new("lock"))? = Some(id.into());
        Ok(())
    }
    fn jar(&self, _repo: &Path, _id: &str) -> Option<std::sync::Arc<dyn tl_core::ports::CookieJar>> {
        None
    }
    fn import(&self, _repo: &Path, _id: &str, _source: &str, _from_profile: Option<&str>, _domain: &str) -> PortResult<u32> {
        Ok(0)
    }
}

/// Files written into the repository are kept in `written` as (path, body).
#[derive(Default)]
pub struct FakeProject {
    pub written: Mutex<Vec<(String, String)>>,
}

impl Project for FakeProject {
    fn preview(&self, _dir: &Path) -> Option<Preview> {
        Some(Preview { command: "pnpm dev".into(), url: "http://localhost:5173".into() })
    }
    fn design_sources(&self, _dir: &Path, _scope: &tl_core::ScanScope) -> DesignSources {
        DesignSources { tokens: vec!["src/tokens.css".into()], components: Some("src/ui".into()), libraries: vec!["@acme/ui".into()], guides: vec!["docs/DESIGN.md".into()] }
    }
    fn stacks(&self, _dir: &Path, _scope: &tl_core::ScanScope) -> tl_core::StackHints {
        tl_core::StackHints { web: Some("package.json · vite".into()), add_dev: "pnpm add -D".into(), ..tl_core::StackHints::default() }
    }
    fn has_file(&self, _dir: &Path, path: &str) -> bool {
        self.written.lock().expect("lock").iter().any(|(p, _)| p == path)
    }
    fn package_tool(&self, _dir: &Path, tool: &str) -> bool {
        self.written.lock().expect("lock").iter().any(|(p, body)| p == "package.json" && body.contains(&format!("\"{tool}\"")))
    }
    fn write_file(&self, _dir: &Path, path: &str, body: &str, _executable: bool) -> PortResult<()> {
        self.written.lock().expect("lock").push((path.into(), body.into()));
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryConfig(pub Mutex<Option<RepoConfig>>);

impl ConfigFile for MemoryConfig {
    fn read(&self, _root: &Path) -> PortResult<Option<RepoConfig>> {
        Ok(self.0.lock().ok().and_then(|c| c.clone()))
    }
    fn write(&self, _root: &Path, config: &RepoConfig) -> PortResult<()> {
        if let Ok(mut c) = self.0.lock() {
            *c = Some(config.clone());
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeDesigns;

impl DesignFiles for FakeDesigns {
    fn variants(&self, _worktree: &Path, dir: &str) -> Vec<DesignVariant> {
        ["A", "B"].iter().map(|k| DesignVariant { key: (*k).into(), title: format!("{k} · Option"), path: format!("{dir}/{k}.html"), covers: vec![], route: None, files: vec![] }).collect()
    }
    fn read(&self, _worktree: &Path, path: &str) -> PortResult<String> {
        Ok(format!("<title>{path}</title>"))
    }
    fn write(&self, _worktree: &Path, _path: &str, _html: &str) -> PortResult<()> {
        Ok(())
    }
    fn import_image(&self, _worktree: &Path, dir: &str, key: &str, image: &Path) -> PortResult<DesignVariant> {
        let name = image.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(DesignVariant { key: key.into(), title: format!("{key} · {name}"), path: format!("{dir}/{key}.html"), covers: vec![], route: None, files: vec![] })
    }

    fn live_options(&self, _worktree: &Path, _dir: &str) -> Vec<tl_core::LiveOption> {
        Vec::new()
    }

    fn save_live(&self, _worktree: &Path, _path: &str, _option: &tl_core::LiveOption, _shot: Option<&Path>, _note: &str) -> PortResult<()> {
        Ok(())
    }

    fn variant_at(&self, _worktree: &Path, path: &str, key: &str) -> Option<DesignVariant> {
        Some(DesignVariant { key: key.into(), title: format!("{key} · Revised"), path: path.into(), covers: vec![], route: None, files: vec![] })
    }
}

#[derive(Default)]
pub struct FakeCaptures;

impl Captures for FakeCaptures {
    fn capture(&self, _repo: &Path, _screen: &str, url: &str) -> PortResult<Capture> {
        Ok(Capture { url: url.into(), at_ms: 1, png_base64: "iVBOR".into(), path: "/tmp/capture.png".into() })
    }
    fn last(&self, _repo: &Path, _screen: &str) -> Option<Capture> {
        None
    }

    fn sign_in(&self, _url: &str) -> PortResult<()> {
        Ok(())
    }

    fn capture_to(&self, _url: &str, out: &Path) -> PortResult<()> {
        std::fs::write(out, [0x89, b'P', b'N', b'G']).map_err(|e| tl_core::ports::PortError::new(e.to_string()))
    }

    fn capture_sized(&self, url: &str, width: u32, height: u32, _out: &Path) -> PortResult<String> {
        Ok(format!("{url}@{width}x{height}"))
    }

    fn write_png(&self, _out: &Path, png_base64: &str) -> PortResult<()> {
        if png_base64.is_empty() {
            return Err(tl_core::ports::PortError::new("empty"));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeSystems(pub Mutex<Vec<TokenValue>>);

impl DesignSystems for FakeSystems {
    fn read(&self, _repo: &Path, _scope: &tl_core::ScanScope) -> DesignSystemView {
        let tokens = self.0.lock().map(|t| t.clone()).unwrap_or_default();
        DesignSystemView {
            id: "test".into(),
            source: SystemSource { managed: !tokens.is_empty(), name: "Test".into(), base: None },
            themes: Vec::new(),
            notes: String::new(),
            files: vec!["src/tokens.css".into()],
            components_dir: None,
            tokens: tokens.into_iter().map(|t| Token { name: t.name, value: t.value, kind: TokenKind::Other, group: tl_core::TokenGroup::Other, uses: 0, file: String::new() }).collect(),
            components: Vec::new(),
            off_system: vec![OffSystem { value: "#222222".into(), file: "src/App.tsx".into(), line: 3, nearest: Some("--ink".into()) }],
        }
    }
    fn presets(&self) -> Vec<PresetInfo> {
        Vec::new()
    }
    fn fork(&self, _repo: &Path, _preset: &str, _name: &str) -> PortResult<()> {
        if let Ok(mut t) = self.0.lock() {
            *t = vec![TokenValue { name: "--brand".into(), value: "#0F62FE".into() }];
        }
        Ok(())
    }
    fn save(&self, _repo: &Path, tokens: &[TokenValue]) -> PortResult<()> {
        if let Ok(mut t) = self.0.lock() {
            *t = tokens.to_vec();
        }
        Ok(())
    }
    fn import(&self, repo: &Path, _file: &Path) -> PortResult<()> {
        self.fork(repo, "", "")
    }
}

pub struct FakePrs;

impl PullRequests for FakePrs {
    fn unavailable_reason(&self) -> Option<String> {
        None
    }
    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        Ok(format!("https://example.test/{}/pull/1", pr.branch))
    }
    fn status(&self, _dir: &Path, url: &str) -> PortResult<tl_core::PrStatus> {
        Ok(tl_core::PrStatus {
            url: url.into(),
            state: "OPEN".into(),
            checks: vec![tl_core::PrCheck { name: "test".into(), state: tl_core::CheckState::Fail, url: None }],
            comments: vec![tl_core::PrComment { author: "ana".into(), body: "Use the token".into(), path: Some("style.css".into()), line: Some(4) }],
            ..tl_core::PrStatus::default()
        })
    }
}

/// A pull request host whose answers a test sets, keeping what it was asked to do in `calls`.
#[derive(Default)]
pub struct ScriptedPrs {
    pub status: Mutex<tl_core::PrStatus>,
    pub calls: Mutex<Vec<String>>,
    /// The host can't be reached.
    pub down: AtomicBool,
    /// The addresses it was asked to merge, in order.
    pub merges: Mutex<Vec<String>>,
    /// States of single pull requests, where they differ from `status`.
    pub states: Mutex<std::collections::HashMap<String, String>>,
    /// Your open pull requests as the host lists them, for the checks watcher.
    pub watched: Mutex<Vec<tl_core::ci::PrWatch>>,
}

impl ScriptedPrs {
    pub fn set(&self, f: impl FnOnce(&mut tl_core::PrStatus)) {
        if let Ok(mut s) = self.status.lock() {
            f(&mut s);
        }
    }

    fn call(&self, what: String) -> PortResult<()> {
        if let Ok(mut c) = self.calls.lock() {
            c.push(what);
        }
        Ok(())
    }
}

impl PullRequests for ScriptedPrs {
    fn unavailable_reason(&self) -> Option<String> {
        None
    }
    fn open(&self, pr: PullRequest<'_>) -> PortResult<String> {
        self.call(format!("open {} into {}{}", pr.branch, pr.base, if pr.draft { " as draft" } else { "" }))?;
        let n = self.calls.lock().map(|c| c.iter().filter(|c| c.starts_with("open ")).count()).unwrap_or(1);
        Ok(format!("https://github.com/o/r/pull/{n}"))
    }
    fn status(&self, _dir: &Path, url: &str) -> PortResult<tl_core::PrStatus> {
        if self.down.load(Ordering::SeqCst) {
            return Err(tl_core::ports::PortError::new("gh: offline"));
        }
        self.call("status".into())?;
        let mut s = self.status.lock().map_err(|_| tl_core::ports::PortError::new("lock"))?.clone();
        s.url = url.into();
        if let Some(state) = self.states.lock().ok().and_then(|m| m.get(url).cloned()) {
            s.state = state;
        }
        Ok(s)
    }
    fn merge(&self, _dir: &Path, url: &str, style: tl_core::MergeStyle, auto: bool) -> PortResult<()> {
        if let Ok(mut m) = self.merges.lock() {
            m.push(url.into());
        }
        self.call(format!("merge {style:?}{}", if auto { " auto" } else { "" }))
    }
    fn mine(&self, _dir: &Path) -> Result<Vec<tl_core::ci::PrWatch>, tl_core::ci::CiProblem> {
        if self.down.load(Ordering::SeqCst) {
            return Err(tl_core::ci::CiProblem::Failed { message: "gh: offline".into() });
        }
        Ok(self.watched.lock().map(|w| w.clone()).unwrap_or_default())
    }
    fn failed_log(&self, _dir: &Path, _pr: &tl_core::ci::PrWatch, check: &tl_core::ci::CiCheck) -> PortResult<String> {
        self.call(format!("log {}", check.name))?;
        Ok("##[group]Run cargo test\n##[endgroup]\ntest cart::rounds ... FAILED\n##[error]Process completed with exit code 101.\n".into())
    }
    fn merge_methods(&self, _dir: &Path) -> Vec<tl_core::MergeStyle> {
        vec![tl_core::MergeStyle::Merge, tl_core::MergeStyle::Rebase]
    }
    fn cancel_auto_merge(&self, _dir: &Path, _url: &str) -> PortResult<()> {
        self.call("auto off".into())
    }
    fn mark_ready(&self, _dir: &Path, _url: &str) -> PortResult<()> {
        self.call("ready".into())
    }
    fn edit_body(&self, _dir: &Path, _url: &str, body: &str) -> PortResult<()> {
        self.call(format!("edit body: {body}"))
    }
    fn retarget(&self, _dir: &Path, url: &str, base: &str) -> PortResult<()> {
        self.call(format!("retarget {url} to {base}"))
    }
    fn threads(&self, _dir: &Path, _url: &str) -> PortResult<tl_core::PrThreads> {
        let comment = |id: &str, author: &str, body: &str| tl_core::ThreadComment { id: id.into(), author: author.into(), body: body.into(), at_ms: Some(1), reactions: Vec::new() };
        Ok(tl_core::PrThreads {
            host: tl_core::GitHost::Github,
            threads: vec![tl_core::ReviewThread {
                id: "T1".into(),
                path: Some("src/cart.rs".into()),
                line: Some(23),
                resolved: false,
                resolvable: true,
                comments: vec![comment("C1", "mina", "Should rounding happen per code?")],
            }],
            reactions: tl_core::Reaction::ALL.to_vec(),
        })
    }
    fn reply(&self, _dir: &Path, _url: &str, thread: Option<&str>, body: &str) -> PortResult<()> {
        self.call(format!("reply {} {body}", thread.unwrap_or("-")))
    }
    fn resolve(&self, _dir: &Path, _url: &str, thread: &str, resolved: bool) -> PortResult<()> {
        self.call(format!("resolve {thread} {resolved}"))
    }
    fn react(&self, _dir: &Path, _url: &str, comment: &str, reaction: tl_core::Reaction, on: bool) -> PortResult<()> {
        self.call(format!("react {comment} {reaction:?} {on}"))
    }
}

#[derive(Default)]
pub struct FakeVcs {
    pub removed: Mutex<Vec<String>>,
    pub restored: Mutex<Vec<String>>,
    pub worktrees: Mutex<Vec<String>>,
    pub commits: Mutex<Vec<String>>,
    /// The repository's history before the feature, newest first.
    pub subjects: Mutex<Vec<String>>,
    pub merges: Mutex<Vec<String>>,
    pub dirty: AtomicBool,
    pub snapshots: Mutex<Vec<String>>,
    /// `<folder>@<snapshot>` for every time files were put back.
    pub restored_snapshots: Mutex<Vec<String>>,
    /// Commits each new feature folder started from.
    pub bases: Mutex<Vec<String>>,
    pub fetches: Mutex<Vec<String>>,
    /// What `resolve` answers for a ref, instead of `tip-of-<ref>`.
    pub tips: Mutex<std::collections::HashMap<String, String>>,
    pub behind: std::sync::atomic::AtomicU32,
    /// Files the next merge from upstream conflicts on.
    pub conflicts: Mutex<Vec<String>>,
    /// `<commit> since <commit>` for every bundle made.
    pub bundles: Mutex<Vec<String>>,
    /// Every patch applied to a feature folder.
    pub patches: Mutex<Vec<String>>,
    pub pushes: Mutex<Vec<String>>,
    pub rebases: Mutex<Vec<String>>,
    /// Uncommitted files once something touched them; until then one unstaged change to `src/lib.rs`.
    pub work: Mutex<Option<Vec<tl_core::WorkFile>>>,
    pub renames: Mutex<Vec<String>>,
    /// What `head` answers instead of `c0ffee`.
    pub head: Mutex<Option<String>>,
    /// What `commits_since` answers.
    pub log: Mutex<Vec<tl_core::ports::CommitFiles>>,
    /// `<to> detached|fast-forward` for every checkout update.
    pub updates: Mutex<Vec<String>>,
    /// `<message>: <paths>` for every commit of chosen paths.
    pub path_commits: Mutex<Vec<String>>,
    /// Runs as chosen paths are committed: a test can read what is saved at that moment.
    #[allow(clippy::type_complexity)]
    pub on_commit_paths: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl FakeVcs {
    fn work_files(&self) -> Vec<tl_core::WorkFile> {
        let default = || vec![tl_core::WorkFile { path: "src/lib.rs".into(), kind: tl_core::ChangeKind::Modified, staged: None, unstaged: Some(tl_core::LineCount { added: 4, removed: 1 }) }];
        self.work.lock().ok().and_then(|w| w.clone()).unwrap_or_else(default)
    }

    fn set_work(&self, files: Vec<tl_core::WorkFile>) {
        if let Ok(mut w) = self.work.lock() {
            *w = Some(files);
        }
    }
}

impl Vcs for FakeVcs {
    fn remove_worktree(&self, _repo: &Path, path: &Path) -> PortResult<()> {
        self.removed.lock().expect("lock").push(path.to_string_lossy().into_owned());
        Ok(())
    }
    fn restore_worktree(&self, _repo: &Path, path: &Path, _branch: &str) -> PortResult<()> {
        self.restored.lock().expect("lock").push(path.to_string_lossy().into_owned());
        Ok(())
    }
    fn head(&self, _repo: &Path) -> PortResult<String> {
        Ok(self.head.lock().expect("lock").clone().unwrap_or_else(|| "c0ffee".into()))
    }
    fn commit_paths(&self, _repo: &Path, paths: &[&str], message: &str) -> PortResult<bool> {
        if let Some(hook) = self.on_commit_paths.lock().expect("lock").as_ref() {
            hook();
        }
        self.path_commits.lock().expect("lock").push(format!("{message}: {}", paths.join(" ")));
        Ok(false)
    }
    fn update_to(&self, _dir: &Path, to: &str, detach: bool) -> PortResult<()> {
        self.updates.lock().expect("lock").push(format!("{to} {}", if detach { "detached" } else { "fast-forward" }));
        self.behind.store(0, Ordering::SeqCst);
        Ok(())
    }
    fn commits_since(&self, _dir: &Path, _since: &str) -> PortResult<Vec<tl_core::ports::CommitFiles>> {
        Ok(self.log.lock().expect("lock").clone())
    }
    fn create_worktree(&self, _repo: &Path, _path: &Path, branch: &str, base: &str) -> PortResult<()> {
        if let Ok(mut w) = self.worktrees.lock() {
            w.push(branch.into());
        }
        if let Ok(mut b) = self.bases.lock() {
            b.push(base.into());
        }
        Ok(())
    }
    fn fetch(&self, _repo: &Path, branch: Option<&str>) -> PortResult<()> {
        if let Ok(mut f) = self.fetches.lock() {
            f.push(branch.unwrap_or("*").into());
        }
        Ok(())
    }
    fn default_branch(&self, _repo: &Path) -> Option<String> {
        Some("main".into())
    }
    fn resolve(&self, _repo: &Path, git_ref: &str) -> PortResult<String> {
        if git_ref.contains("missing") || git_ref.starts_with("0000000") {
            return Err(tl_core::ports::PortError::new(format!("There's no branch called {git_ref}.")));
        }
        if let Some(tip) = self.tips.lock().ok().and_then(|t| t.get(git_ref).cloned()) {
            return Ok(tip);
        }
        if tl_core::branch::is_commit(git_ref) {
            return Ok(format!("{git_ref:0<40}"));
        }
        Ok(format!("tip-of-{git_ref}"))
    }
    fn branches(&self, _repo: &Path) -> PortResult<tl_core::BranchList> {
        Ok(tl_core::BranchList { default: "origin/main".into(), local: vec!["main".into(), "stack-base".into()], remote: vec!["origin/main".into(), "origin/release".into()] })
    }
    fn behind(&self, _dir: &Path, _upstream: &str) -> PortResult<u32> {
        Ok(self.behind.load(Ordering::SeqCst))
    }
    fn merge_in(&self, _dir: &Path, git_ref: &str, _message: &str) -> PortResult<tl_core::MergeIn> {
        let conflicts = self.conflicts.lock().map(|c| c.clone()).unwrap_or_default();
        if !conflicts.is_empty() {
            return Ok(tl_core::MergeIn::Conflicts(conflicts));
        }
        if let Ok(mut m) = self.merges.lock() {
            m.push(format!("{git_ref} into feature"));
        }
        self.behind.store(0, Ordering::SeqCst);
        Ok(tl_core::MergeIn::Merged)
    }
    fn work_status(&self, _dir: &Path) -> PortResult<Vec<tl_core::WorkFile>> {
        Ok(self.work_files())
    }
    fn work_diff(&self, _dir: &Path, path: &str, _staged: bool) -> PortResult<String> {
        Ok(format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+new"))
    }
    fn stage(&self, _dir: &Path, paths: &[String]) -> PortResult<()> {
        let files = self.work_files().into_iter().map(|mut f| {
            if paths.contains(&f.path) {
                f.staged = f.unstaged.take().or(f.staged);
            }
            f
        });
        self.set_work(files.collect());
        Ok(())
    }
    fn unstage(&self, _dir: &Path, paths: &[String]) -> PortResult<()> {
        let files = self.work_files().into_iter().map(|mut f| {
            if paths.contains(&f.path) {
                f.unstaged = f.staged.take().or(f.unstaged);
            }
            f
        });
        self.set_work(files.collect());
        Ok(())
    }
    fn apply_to_index(&self, dir: &Path, patch: &str, reverse: bool) -> PortResult<()> {
        let paths: Vec<String> = patch.lines().filter_map(|l| l.strip_prefix("+++ b/")).map(str::to_string).collect();
        if reverse { self.unstage(dir, &paths) } else { self.stage(dir, &paths) }
    }
    fn commit_staged(&self, _dir: &Path, message: &str, amend: bool) -> PortResult<String> {
        let files = self.work_files();
        if !amend && files.iter().all(|f| f.staged.is_none()) {
            return Err(tl_core::ports::PortError::new("Nothing is staged to commit."));
        }
        self.set_work(files.into_iter().filter_map(|mut f| {
            f.staged = None;
            f.unstaged.is_some().then_some(f)
        }).collect());
        if let Ok(mut c) = self.commits.lock() {
            c.push(message.into());
        }
        Ok("c0mm1t".into())
    }
    fn recent_subjects(&self, _dir: &Path, _from: &str, count: u32) -> PortResult<Vec<String>> {
        Ok(self.subjects.lock().map(|s| s.iter().take(count as usize).cloned().collect()).unwrap_or_default())
    }
    fn subject(&self, _dir: &Path, _commit: &str) -> PortResult<String> {
        Ok(self.commits.lock().ok().and_then(|c| c.last().cloned()).unwrap_or_else(|| "Earlier work".into()).lines().next().unwrap_or_default().to_string())
    }
    fn review_snapshot(&self, _dir: &Path, reference: &str) -> PortResult<String> {
        Ok(format!("point-{}", reference.rsplit('/').next().unwrap_or_default()))
    }
    fn changes_since(&self, _dir: &Path, _point: &str) -> PortResult<Vec<FileChange>> {
        Ok(vec![FileChange { path: "logo.png".into(), added: 0, removed: 0 }, FileChange { path: "src/lib.rs".into(), added: 1, removed: 0 }])
    }
    fn diff_since(&self, _dir: &Path, _point: &str, path: &str, _options: tl_core::ports::DiffOptions) -> PortResult<String> {
        Ok(format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1,2 @@\n new\n+newer"))
    }
    fn file_bytes(&self, _dir: &Path, rev: Option<&str>, _path: &str) -> PortResult<Option<Vec<u8>>> {
        Ok(Some(if rev.is_some() { b"old".to_vec() } else { b"new".to_vec() }))
    }
    fn rename_branch(&self, _dir: &Path, from: &str, to: &str) -> PortResult<()> {
        if let Ok(mut r) = self.renames.lock() {
            r.push(format!("{from} -> {to}"));
        }
        Ok(())
    }
    fn changed_files(&self, _worktree: &Path, _base: &str) -> PortResult<Vec<FileChange>> {
        Ok(vec![FileChange { path: "src/lib.rs".into(), added: 4, removed: 1 }])
    }
    fn ignore_locally(&self, _repo: &Path, _pattern: &str) -> PortResult<()> {
        Ok(())
    }
    fn file_diff(&self, _worktree: &Path, _base: &str, path: &str) -> PortResult<String> {
        Ok(format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+new"))
    }
    fn current_branch(&self, _repo: &Path) -> PortResult<String> {
        Ok("main".into())
    }
    fn has_uncommitted(&self, _repo: &Path) -> PortResult<bool> {
        Ok(self.dirty.load(Ordering::SeqCst))
    }
    fn commit_all(&self, _worktree: &Path, message: &str) -> PortResult<()> {
        if let Ok(mut c) = self.commits.lock() {
            c.push(message.into());
        }
        Ok(())
    }
    fn merge(&self, _repo: &Path, branch: &str, _message: &str) -> PortResult<String> {
        if let Ok(mut m) = self.merges.lock() {
            m.push(branch.into());
        }
        Ok("m3rg3".into())
    }
    fn has_remote(&self, _repo: &Path) -> bool {
        true
    }
    fn push(&self, _worktree: &Path, branch: &str) -> PortResult<()> {
        self.pushes.lock().expect("lock").push(branch.into());
        Ok(())
    }
    fn bundle(&self, _worktree: &Path, commit: &str, _name: &str, since: Option<&str>) -> PortResult<Vec<u8>> {
        self.bundles.lock().expect("lock").push(format!("{commit} since {}", since.unwrap_or("-")));
        Ok(format!("bundle of {commit}").into_bytes())
    }
    fn apply_patch(&self, _worktree: &Path, patch: &[u8]) -> PortResult<Vec<String>> {
        let text = String::from_utf8_lossy(patch).into_owned();
        let files = text.lines().filter_map(|l| l.strip_prefix("+++ b/")).map(str::to_string).collect();
        self.patches.lock().expect("lock").push(text);
        Ok(files)
    }
    fn force_push(&self, _worktree: &Path, branch: &str) -> PortResult<()> {
        self.pushes.lock().expect("lock").push(format!("{branch} (force)"));
        Ok(())
    }
    fn rebase_onto(&self, _dir: &Path, onto: &str, old_base: &str) -> PortResult<tl_core::MergeIn> {
        self.rebases.lock().expect("lock").push(format!("{old_base}..HEAD onto {onto}"));
        Ok(tl_core::MergeIn::Merged)
    }
    fn snapshot(&self, _worktree: &Path) -> PortResult<String> {
        let mut snaps = self.snapshots.lock().expect("lock");
        let next = format!("snap-{}", snaps.len() + 1);
        snaps.push(next);
        Ok(snaps.last().cloned().unwrap_or_default())
    }
    fn snapshot_changes(&self, _worktree: &Path, _snapshot: &str) -> PortResult<Vec<tl_core::ports::SnapshotChange>> {
        Ok(vec![tl_core::ports::SnapshotChange { path: "src/lib.rs".into(), kind: tl_core::ports::SnapshotChangeKind::Changed }])
    }
    fn snapshot_patch(&self, worktree: &Path, base: &str, _snapshot: &str) -> PortResult<Vec<u8>> {
        Ok(format!("patch of {} since {base}\n", worktree.display()).into_bytes())
    }
    fn apply_reviewed_patch(&self, worktree: &Path, patch: &[u8]) -> PortResult<()> {
        self.patches.lock().expect("lock").push(format!("{} <- {}", worktree.display(), String::from_utf8_lossy(patch).trim()));
        Ok(())
    }
    fn restore_snapshot(&self, worktree: &Path, snapshot: &str) -> PortResult<Vec<tl_core::ports::SnapshotChange>> {
        self.restored_snapshots.lock().expect("lock").push(format!("{}@{snapshot}", worktree.display()));
        self.snapshot_changes(worktree, snapshot)
    }
}

/// Session, message to continue after, and whether to continue in a copy, per run.
pub type Resumes = Arc<Mutex<Vec<(Option<String>, Option<String>, bool)>>>;

pub type Prompts = Arc<Mutex<Vec<(String, Option<String>)>>>;

pub struct ScriptedAgent {
    pub script: Vec<AgentEvent>,
    pub prompts: Prompts,
}

struct NoopHandle;
impl RunHandle for NoopHandle {
    fn cancel(&self) {}
}

thread_local! {
    /// The environment the last scripted run on this thread was started with.
    pub static AGENT_ENV: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl AgentDriver for ScriptedAgent {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Scripted"
    }
    fn detect(&self) -> Detection {
        Detection { agent: "claude_code".into(), label: "Scripted".into(), installed: true, version: Some("test".into()), live_input: false }
    }
    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        if let Ok(mut p) = self.prompts.lock() {
            p.push((req.prompt, req.resume_session));
        }
        AGENT_ENV.with(|e| *e.borrow_mut() = req.env.clone());
        for e in &self.script {
            sink(e.clone());
        }
        Ok(Box::new(NoopHandle))
    }
}

/// An agent whose run stays open until the test ends it, to send messages while it works.
#[derive(Default)]
pub struct HeldAgent {
    pub live: bool,
    pub prompts: Prompts,
    /// Messages the running session received mid-run.
    pub received: Arc<Mutex<Vec<String>>>,
    /// The next start fails, as when the agent CLI can't be launched.
    pub refuse_next: AtomicBool,
    /// The environment each run started with.
    pub envs: Mutex<Vec<Vec<(String, String)>>>,
    /// How each run was asked to continue: session, message to continue after, copy or not.
    pub resumes: Resumes,
    /// Events each run reports right after it starts, before the session id.
    pub opening: Mutex<Vec<AgentEvent>>,
    /// The model each run was started with.
    pub models: Mutex<Vec<tl_core::ModelChoice>>,
    pub cancelled: Arc<AtomicBool>,
    sink: Mutex<Option<AgentSink>>,
}

impl HeldAgent {
    pub fn new(live: bool) -> Self {
        Self { live, ..Self::default() }
    }

    pub fn finish(&self, summary: &str) {
        let sink = self.sink.lock().ok().and_then(|mut s| s.take());
        if let Some(sink) = sink {
            let n = self.resumes.lock().map(|r| r.len()).unwrap_or(0);
            sink(AgentEvent::Checkpoint(format!("m{n}")));
            sink(AgentEvent::Finished { ok: true, summary: Some(summary.into()), duration_ms: 1, cost_usd: None });
        }
    }

    /// Hands the app an event from the running session, as the agent's output would.
    pub fn report(&self, event: AgentEvent) {
        let sink = self.sink.lock().ok().and_then(|s| s.clone());
        if let Some(sink) = sink {
            sink(event);
        }
    }
}

struct HeldHandle {
    live: bool,
    received: Arc<Mutex<Vec<String>>>,
    cancelled: Arc<AtomicBool>,
}

impl RunHandle for HeldHandle {
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
    fn send(&self, text: &str) -> PortResult<()> {
        if !self.live {
            return Err(tl_core::ports::PortError::new("not live"));
        }
        self.received.lock().map_err(|_| tl_core::ports::PortError::new("lock"))?.push(text.into());
        Ok(())
    }
}

impl AgentDriver for HeldAgent {
    fn id(&self) -> &'static str {
        "claude_code"
    }
    fn label(&self) -> &'static str {
        "Held"
    }
    fn detect(&self) -> Detection {
        Detection { agent: "claude_code".into(), label: "Held".into(), installed: true, version: None, live_input: self.live }
    }
    fn start(&self, req: RunRequest, sink: AgentSink) -> PortResult<Box<dyn RunHandle>> {
        if self.refuse_next.swap(false, Ordering::SeqCst) {
            return Err(tl_core::ports::PortError::new("could not start claude"));
        }
        if let Ok(mut r) = self.resumes.lock() {
            r.push((req.resume_session.clone(), req.resume_at.clone(), req.fork_session));
        }
        if let Ok(mut p) = self.prompts.lock() {
            p.push((req.prompt, req.resume_session));
        }
        if let Ok(mut e) = self.envs.lock() {
            e.push(req.env);
        }
        if let Ok(mut m) = self.models.lock() {
            m.push(req.model.clone());
        }
        self.cancelled.store(false, Ordering::SeqCst);
        let n = self.resumes.lock().map(|r| r.len()).unwrap_or(0);
        sink(AgentEvent::Session(format!("held-{n}")));
        for e in self.opening.lock().map(|o| o.clone()).unwrap_or_default() {
            sink(e);
        }
        if let Ok(mut s) = self.sink.lock() {
            *s = Some(sink);
        }
        Ok(Box::new(HeldHandle { live: self.live, received: self.received.clone(), cancelled: self.cancelled.clone() }))
    }
    fn can_resume(&self) -> bool {
        true
    }
    fn can_rewind(&self) -> bool {
        true
    }
}

#[derive(Default)]
pub struct FakeProcesses {
    pub started: Mutex<Vec<(String, PathBuf, String)>>,
    pub envs: Mutex<Vec<Vec<(String, String)>>>,
    /// Keys whose process has ended, with the exit code.
    pub finished: Mutex<Vec<(String, i32)>>,
    pub terminals: Mutex<Vec<(PathBuf, Option<String>)>>,
    /// Other background services that are up.
    pub services: Mutex<Vec<u32>>,
    /// Processes asked to end.
    pub terminated: Mutex<Vec<u32>>,
    /// What a process printed, by key.
    pub outputs: Mutex<Vec<(String, String)>>,
    /// Runs as a start begins, before the process exists: a test can read the app from another thread there.
    #[allow(clippy::type_complexity)]
    pub before_start: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl tl_core::ports::Processes for FakeProcesses {
    fn start_with(&self, key: &str, dir: &Path, command: &str, env: &[(String, String)]) -> PortResult<()> {
        if let Some(hook) = self.before_start.lock().expect("lock").as_ref() {
            hook();
        }
        self.started.lock().expect("lock").push((key.into(), dir.into(), command.into()));
        self.envs.lock().expect("lock").push(env.to_vec());
        self.finished.lock().expect("lock").retain(|f| f.0 != key);
        Ok(())
    }
    fn view(&self, key: &str) -> Option<tl_core::ports::ProcessView> {
        let started = self.started.lock().expect("lock");
        let exit = self.finished.lock().expect("lock").iter().find(|f| f.0 == key).map(|f| f.1);
        let output = self.outputs.lock().expect("lock").iter().rev().find(|o| o.0 == key).map(|o| o.1.clone()).unwrap_or_default();
        started.iter().rev().find(|s| s.0 == key).map(|s| tl_core::ports::ProcessView { command: s.2.clone(), running: exit.is_none(), exit_code: exit, output })
    }
    fn stop(&self, key: &str) {
        self.started.lock().expect("lock").retain(|s| s.0 != key);
    }
    fn running(&self) -> Vec<(String, u32)> {
        let finished = self.finished.lock().expect("lock");
        self.started.lock().expect("lock").iter().enumerate().filter(|(_, s)| !finished.iter().any(|f| f.0 == s.0)).map(|(i, s)| (s.0.clone(), 1000 + i as u32)).collect()
    }
    fn service_alive(&self, pid: u32) -> bool {
        self.services.lock().expect("lock").contains(&pid)
    }
    fn terminate(&self, pid: u32) -> PortResult<()> {
        self.terminated.lock().expect("lock").push(pid);
        Ok(())
    }
    fn open_terminal(&self, dir: &Path, command: Option<&str>) -> PortResult<()> {
        self.terminals.lock().expect("lock").push((dir.into(), command.map(String::from)));
        Ok(())
    }
}

/// Terminals that remember what they were asked to run; each open pane echoes nothing.
#[derive(Default)]
pub struct FakeTerminals {
    pub opened: Mutex<Vec<(String, PathBuf, Option<String>)>>,
    pub live: Mutex<Vec<String>>,
    pub written: Mutex<Vec<(String, Vec<u8>)>>,
    /// Output every pane reports from before a restart.
    pub before: Mutex<Vec<u8>>,
    /// How long every open pane has been idle.
    pub idle_ms: Mutex<u64>,
    /// Panes put to sleep, in order.
    pub slept: Mutex<Vec<String>>,
}

impl tl_core::ports::Terminals for FakeTerminals {
    fn open(&self, pane: &str, dir: &Path, command: Option<&str>, _cols: u16, _rows: u16) -> PortResult<bool> {
        let mut live = self.live.lock().expect("lock");
        if live.iter().any(|p| p == pane) {
            return Ok(false);
        }
        live.push(pane.into());
        self.opened.lock().expect("lock").push((pane.into(), dir.into(), command.map(String::from)));
        Ok(true)
    }
    fn snapshot(&self, pane: &str) -> Option<tl_core::ports::PaneSnapshot> {
        let live = self.live.lock().expect("lock").iter().any(|p| p == pane);
        let data: Vec<u8> = self.written.lock().expect("lock").iter().filter(|w| w.0 == pane).flat_map(|w| w.1.clone()).collect();
        live.then_some(tl_core::ports::PaneSnapshot { end: data.len() as u64, data, running: true, exit_code: None, before: self.before.lock().expect("lock").clone() })
    }
    fn write(&self, pane: &str, data: &[u8]) -> PortResult<()> {
        if !self.live.lock().expect("lock").iter().any(|p| p == pane) {
            return Err(tl_core::ports::PortError::new("closed"));
        }
        self.written.lock().expect("lock").push((pane.into(), data.to_vec()));
        Ok(())
    }
    fn resize(&self, _pane: &str, _cols: u16, _rows: u16) -> PortResult<()> {
        Ok(())
    }
    fn close(&self, pane: &str) {
        self.live.lock().expect("lock").retain(|p| p != pane);
    }
    fn activity(&self) -> Vec<tl_core::ports::PaneActivity> {
        let idle_ms = *self.idle_ms.lock().expect("lock");
        self.live.lock().expect("lock").iter().enumerate().map(|(i, p)| tl_core::ports::PaneActivity { pane: p.clone(), pid: Some(2000 + i as u32), idle_ms }).collect()
    }
    fn sleep(&self, pane: &str) {
        self.slept.lock().expect("lock").push(pane.into());
        self.close(pane);
    }
}

pub struct FakeTrackers;

impl tl_core::ports::IssueTrackers for FakeTrackers {
    fn status(&self, _repo: &Path) -> Vec<tl_core::TrackerStatus> {
        vec![tl_core::TrackerStatus { source: tl_core::IssueSource::Github, connected: true, detail: String::new() }]
    }
    fn list(&self, _repo: &Path, source: tl_core::IssueSource, _query: &str) -> PortResult<Vec<tl_core::Issue>> {
        Ok(vec![tl_core::Issue { source, key: "#7".into(), title: "Cancel reasons".into(), body: "Ask why people cancel.".into(), url: "https://github.com/o/r/issues/7".into(), labels: vec![] }])
    }
    fn connect(&self, _source: tl_core::IssueSource, _fields: &std::collections::BTreeMap<String, String>) -> PortResult<()> {
        Ok(())
    }
}

#[derive(Default)]
/// The saved map, and what a draft finds instead of the built-in one when set.
pub struct MemoryMaps(pub Mutex<Option<tl_core::map::FeatureMap>>, pub Mutex<Option<tl_core::map::FeatureMap>>);

impl tl_core::ports::FeatureMaps for MemoryMaps {
    fn read(&self, _repo: &Path) -> PortResult<Option<tl_core::map::FeatureMap>> {
        Ok(self.0.lock().expect("lock").clone())
    }
    fn write(&self, _repo: &Path, map: &tl_core::map::FeatureMap) -> PortResult<()> {
        *self.0.lock().expect("lock") = Some(map.clone());
        Ok(())
    }
    fn draft(&self, _repo: &Path, test_command: Option<&str>, _scope: &tl_core::ScanScope) -> tl_core::map::FeatureMap {
        use tl_core::map::*;
        if let Some(m) = self.1.lock().expect("lock").clone() {
            return m;
        }
        FeatureMap {
            areas: vec![MapArea {
                name: "Home".into(),
                screens: vec![MapScreen {
                    id: "home".into(),
                    name: "Home".into(),
                    route: "/".into(),
                    files: vec!["src".into()],
                    journeys: vec![Journey { name: "adds a todo".into(), command: test_command.map(String::from), ..Journey::default() }],
                    ..MapScreen::default()
                }],
            }],
        }
    }
}

/// Map runs in memory. Tests put a manifest or files in `files` under `(run id, name)`.
#[derive(Default)]
pub struct MemoryRuns {
    pub runs: Mutex<Vec<tl_core::MapRun>>,
    pub files: Mutex<Vec<((String, String), String)>>,
    pub exported: Mutex<Vec<(PathBuf, String)>>,
    /// Devices this pretend Mac can show as video.
    pub devices: Mutex<Vec<String>>,
}

impl tl_core::ports::MapRuns for MemoryRuns {
    fn device_stream(&self, device: &str) -> Option<tl_core::evidence::LiveStream> {
        self.devices.lock().expect("lock").iter().any(|d| d == device).then(|| tl_core::evidence::LiveStream { kind: "h264".into(), url: format!("http://127.0.0.1:9/device/{device}") })
    }
    fn folder(&self, _repo: &Path, id: &str) -> PortResult<PathBuf> {
        Ok(PathBuf::from(format!("/repo/.threadline/runs/{id}")))
    }
    fn save(&self, _repo: &Path, run: &tl_core::MapRun) -> PortResult<()> {
        let mut runs = self.runs.lock().expect("lock");
        runs.retain(|r| r.id != run.id);
        runs.push(run.clone());
        Ok(())
    }
    fn list(&self, _repo: &Path, screen: &str) -> Vec<tl_core::MapRun> {
        let mut runs: Vec<tl_core::MapRun> = self.runs.lock().expect("lock").iter().filter(|r| r.screen == screen).cloned().collect();
        runs.sort_by(|a, b| b.started_ms.cmp(&a.started_ms).then_with(|| b.id.cmp(&a.id)));
        runs
    }
    fn manifest(&self, repo: &Path, id: &str) -> Option<tl_core::evidence::Manifest> {
        tl_core::evidence::parse_manifest(&self.file(repo, id, "manifest.json").ok()?)
    }
    fn file(&self, _repo: &Path, id: &str, name: &str) -> PortResult<String> {
        let files = self.files.lock().expect("lock");
        files.iter().find(|f| f.0 .0 == id && f.0 .1 == name).map(|f| f.1.clone()).ok_or_else(|| tl_core::ports::PortError("missing".into()))
    }
    fn path(&self, _repo: &Path, id: &str, name: &str) -> Option<PathBuf> {
        self.file(Path::new("/repo"), id, name).ok().map(|_| PathBuf::from(format!("/repo/.threadline/runs/{id}/{name}")))
    }
    /// A file whose text is `gray:<n>` decodes to a 10×10 image of that gray.
    fn pixels(&self, repo: &Path, id: &str, name: &str) -> Option<tl_core::evidence::Pixels> {
        let level: u8 = self.file(repo, id, name).ok()?.strip_prefix("gray:")?.trim().parse().ok()?;
        Some(tl_core::evidence::Pixels { width: 10, height: 10, rgba: (0..100).flat_map(|_| [level, level, level, 255]).collect() })
    }
    fn same_file(&self, repo: &Path, a: (&str, &str), b: (&str, &str)) -> bool {
        matches!((self.file(repo, a.0, a.1), self.file(repo, b.0, b.1)), (Ok(x), Ok(y)) if x == y)
    }
    fn remove(&self, _repo: &Path, id: &str) {
        self.runs.lock().expect("lock").retain(|r| r.id != id);
        self.files.lock().expect("lock").retain(|f| f.0 .0 != id);
    }
    fn all(&self, _repo: &Path) -> Vec<tl_core::MapRun> {
        let mut runs = self.runs.lock().expect("lock").clone();
        runs.sort_by(|a, b| b.started_ms.cmp(&a.started_ms).then_with(|| b.id.cmp(&a.id)));
        runs
    }
    /// Each file counts as many bytes as its text is long.
    fn disk(&self, _repo: &Path) -> Vec<tl_core::storage::RunDisk> {
        let files = self.files.lock().expect("lock");
        let mut ids: Vec<String> = self.runs.lock().expect("lock").iter().map(|r| r.id.clone()).collect();
        ids.extend(files.iter().map(|f| f.0 .0.clone()));
        ids.sort();
        ids.dedup();
        ids.into_iter()
            .map(|id| {
                let mine: Vec<_> = files.iter().filter(|f| f.0 .0 == id).collect();
                tl_core::storage::RunDisk {
                    bytes: mine.iter().map(|f| f.1.len() as u64).sum(),
                    videos: mine.iter().filter(|f| tl_core::storage::is_video(&f.0 .1)).map(|f| (f.0 .1.clone(), f.1.len() as u64)).collect(),
                    id,
                }
            })
            .collect()
    }
    fn remove_file(&self, _repo: &Path, id: &str, name: &str) {
        self.files.lock().expect("lock").retain(|f| !(f.0 .0 == id && f.0 .1 == name));
    }
    fn export(&self, path: &Path, html: &str) -> PortResult<()> {
        self.exported.lock().expect("lock").push((path.to_path_buf(), html.into()));
        Ok(())
    }
}

/// Folder, command and environment of one command the fake deployer ran.
pub type Ran = (PathBuf, String, Vec<(String, String)>);

/// Runs nothing: records each command with its environment. A command containing "fail" exits 1; one containing "wait" runs until stopped.
#[derive(Default)]
pub struct FakeDeployer {
    pub ran: Mutex<Vec<Ran>>,
    pub removed: Mutex<Vec<u32>>,
}

impl tl_core::ports::Deployer for FakeDeployer {
    fn checkout(&self, _repo: &Path, release: u32, git_ref: &str) -> PortResult<tl_core::ports::Checkout> {
        let commit = if git_ref.starts_with("sha-") { git_ref.to_string() } else { format!("sha-{git_ref}-{release}") };
        Ok(tl_core::ports::Checkout { dir: PathBuf::from(format!("/repo/.threadline/releases/{release}/src")), commit, fresh: true })
    }
    fn remove_checkout(&self, _repo: &Path, release: u32) {
        self.removed.lock().expect("lock").push(release);
    }
    fn run(&self, step: tl_core::ports::StepCommand<'_>, log: &dyn Fn(&str), stop: &dyn Fn() -> bool) -> PortResult<tl_core::ports::StepEnd> {
        self.ran.lock().expect("lock").push((step.dir.to_path_buf(), step.command.to_string(), step.env.to_vec()));
        log(&format!("ran {}\n", step.command));
        if step.command.contains("wait") {
            while !stop() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            return Ok(tl_core::ports::StepEnd::Stopped);
        }
        Ok(tl_core::ports::StepEnd::Exited(if step.command.contains("fail") { 1 } else { 0 }))
    }
}

#[derive(Default)]
pub struct MemoryReleases(pub Mutex<Vec<tl_core::Release>>);

impl tl_core::ports::ReleaseStore for MemoryReleases {
    fn list(&self, _repo: &Path) -> Vec<tl_core::Release> {
        let mut list = self.0.lock().expect("lock").clone();
        list.sort_by_key(|r| std::cmp::Reverse(r.id));
        if list.iter().any(|r| r.state == tl_core::ReleaseState::Running && r.note == "slow listing") {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        list
    }
    fn save(&self, _repo: &Path, release: &tl_core::Release) -> PortResult<()> {
        let mut list = self.0.lock().expect("lock");
        list.retain(|r| r.id != release.id);
        list.push(release.clone());
        Ok(())
    }
}

/// Docs in memory, the same for every checkout. `writes` keeps each write's root and path.
#[derive(Default)]
pub struct MemoryDocs {
    pub files: Mutex<std::collections::BTreeMap<String, String>>,
    pub writes: Mutex<Vec<(PathBuf, String)>>,
    pub index: Mutex<Option<tl_core::doc_index::DocIndex>>,
}

impl MemoryDocs {
    pub fn with(files: &[(&str, &str)]) -> Self {
        let docs = Self::default();
        docs.files.lock().expect("lock").extend(files.iter().map(|(p, t)| (p.to_string(), t.to_string())));
        docs
    }
}

impl tl_core::ports::DocFiles for MemoryDocs {
    fn list(&self, _root: &Path, scope: &tl_core::ScanScope) -> Vec<tl_core::DocEntry> {
        let files = self.files.lock().expect("lock");
        files
            .iter()
            .filter(|(p, _)| tl_core::docs::is_doc(p, scope))
            .map(|(p, t)| tl_core::DocEntry { path: p.clone(), title: tl_core::docs::title_of(p, t), changed_ms: None, ..tl_core::DocEntry::default() })
            .collect()
    }
    fn read(&self, _root: &Path, path: &str) -> PortResult<Option<String>> {
        Ok(self.files.lock().expect("lock").get(path).cloned())
    }
    fn write(&self, root: &Path, path: &str, text: &str) -> PortResult<()> {
        self.files.lock().expect("lock").insert(path.into(), text.into());
        self.writes.lock().expect("lock").push((root.into(), path.into()));
        Ok(())
    }
    fn image(&self, _root: &Path, path: &str) -> PortResult<String> {
        Ok(format!("data:image/png;base64,{path}"))
    }
    fn load_index(&self, _root: &Path) -> Option<tl_core::doc_index::DocIndex> {
        self.index.lock().expect("lock").clone()
    }
    fn save_index(&self, _root: &Path, index: &tl_core::doc_index::DocIndex) -> PortResult<()> {
        *self.index.lock().expect("lock") = Some(index.clone());
        Ok(())
    }
}

/// Agent accounts kept in memory; each added one gets a folder under `/accounts/<agent>/<id>`.
#[derive(Default)]
pub struct MemoryAccounts {
    pub book: Mutex<tl_core::account::AccountBook>,
    pub removed: Mutex<Vec<PathBuf>>,
}

impl tl_core::ports::AccountFiles for MemoryAccounts {
    fn load(&self) -> tl_core::account::AccountBook {
        self.book.lock().map(|b| b.clone()).unwrap_or_default()
    }
    fn save(&self, book: &tl_core::account::AccountBook) -> PortResult<()> {
        if let Ok(mut b) = self.book.lock() {
            *b = book.clone();
        }
        Ok(())
    }
    fn create_profile(&self, agent: &str, id: &str) -> PortResult<PathBuf> {
        Ok(PathBuf::from(format!("/accounts/{agent}/{id}")))
    }
    fn remove_profile(&self, dir: &Path) {
        if let Ok(mut r) = self.removed.lock() {
            r.push(dir.to_path_buf());
        }
    }
}

/// Files in memory under any root; `folders` are the roots that exist on "disk".
#[derive(Default)]
pub struct MemoryFiles {
    pub files: Mutex<std::collections::BTreeMap<String, String>>,
    pub folders: Mutex<Vec<PathBuf>>,
    pub roots: Mutex<Vec<PathBuf>>,
    pub trashed: Mutex<Vec<(String, String)>>,
}

impl MemoryFiles {
    pub fn with(files: &[(&str, &str)]) -> Self {
        let f = Self::default();
        f.files.lock().expect("lock").extend(files.iter().map(|(p, t)| (p.to_string(), t.to_string())));
        f
    }
}

impl tl_core::ports::WorkFiles for MemoryFiles {
    fn is_folder(&self, path: &Path) -> bool {
        self.folders.lock().expect("lock").iter().any(|f| f == path)
    }
    fn index(&self, root: &Path) -> PortResult<Arc<Vec<String>>> {
        self.roots.lock().expect("lock").push(root.into());
        Ok(Arc::new(self.files.lock().expect("lock").keys().cloned().collect()))
    }
    fn changes(&self, _root: &Path, _base: Option<&str>) -> Vec<tl_core::ChangedPath> {
        Vec::new()
    }
    fn read(&self, root: &Path, path: &str) -> PortResult<tl_core::FileContent> {
        self.roots.lock().expect("lock").push(root.into());
        let text = self.files.lock().expect("lock").get(path).cloned().ok_or_else(|| tl_core::ports::PortError::new("missing"))?;
        Ok(tl_core::FileContent {
            path: path.into(),
            kind: tl_core::FileKind::Text,
            version: tl_core::files::version_of(text.as_bytes()),
            size: text.len() as u64,
            body: Some(text),
            read_only: false,
            truncated: false,
            pages: None,
        })
    }
    fn write(&self, _root: &Path, path: &str, text: &str, version: &str) -> PortResult<tl_core::FileWrite> {
        let mut files = self.files.lock().expect("lock");
        let current = files.get(path).cloned().unwrap_or_default();
        let now = tl_core::files::version_of(current.as_bytes());
        if now != version {
            return Ok(tl_core::FileWrite::Conflict { version: now, body: current });
        }
        files.insert(path.into(), text.into());
        Ok(tl_core::FileWrite::Saved { version: tl_core::files::version_of(text.as_bytes()) })
    }
    fn empty_dirs(&self, _root: &Path, _dir: &str) -> Vec<String> {
        Vec::new()
    }
    fn create(&self, _root: &Path, path: &str, _dir: bool) -> PortResult<()> {
        let mut files = self.files.lock().expect("lock");
        if files.contains_key(path) {
            return Err(tl_core::ports::PortError::new("exists"));
        }
        files.insert(path.into(), String::new());
        Ok(())
    }
    fn rename(&self, _root: &Path, from: &str, to: &str) -> PortResult<()> {
        let mut files = self.files.lock().expect("lock");
        let text = files.remove(from).ok_or_else(|| tl_core::ports::PortError::new("missing"))?;
        files.insert(to.into(), text);
        Ok(())
    }
    fn trash(&self, _root: &Path, path: &str, _bin: &Path) -> PortResult<tl_core::FileTrashed> {
        let text = self.files.lock().expect("lock").remove(path).ok_or_else(|| tl_core::ports::PortError::new("missing"))?;
        self.trashed.lock().expect("lock").push((path.into(), text));
        let token = format!("t{}", self.trashed.lock().expect("lock").len());
        Ok(tl_core::FileTrashed { token, path: path.into(), dir: false, at_ms: 0 })
    }
    fn trashed(&self, _root: &Path, _bin: &Path) -> Vec<tl_core::FileTrashed> {
        let files = self.files.lock().expect("lock");
        self.trashed
            .lock()
            .expect("lock")
            .iter()
            .enumerate()
            .filter(|(_, (p, _))| !files.contains_key(p))
            .map(|(i, (p, _))| tl_core::FileTrashed { token: format!("t{}", i + 1), path: p.clone(), dir: false, at_ms: 0 })
            .collect()
    }
    fn import(&self, _root: &Path, sources: &[PathBuf], dir: &str) -> PortResult<Vec<String>> {
        let mut files = self.files.lock().expect("lock");
        Ok(sources
            .iter()
            .filter_map(|s| s.file_name())
            .map(|n| {
                let path = format!("{dir}/{}", n.to_string_lossy());
                files.insert(path.clone(), String::new());
                path
            })
            .collect())
    }
    fn restore(&self, _root: &Path, _bin: &Path, token: &str) -> PortResult<String> {
        let i: usize = token.trim_start_matches('t').parse().map_err(|_| tl_core::ports::PortError::new("gone"))?;
        let (path, text) = self.trashed.lock().expect("lock").get(i - 1).cloned().ok_or_else(|| tl_core::ports::PortError::new("gone"))?;
        self.files.lock().expect("lock").insert(path.clone(), text);
        Ok(path)
    }
    fn read_base(&self, _root: &Path, _base: Option<&str>, _path: &str) -> PortResult<Option<tl_core::FileContent>> {
        Ok(None)
    }
}

/// A chat service whose incoming messages a test queues, keeping every post.
pub struct FakeBotChannel {
    pub kind: tl_core::BotKind,
    pub inbox: Mutex<Vec<tl_core::BotInbound>>,
    pub posts: Mutex<Vec<(tl_core::BotPlace, tl_core::BotMessage)>>,
}

impl FakeBotChannel {
    pub fn new(kind: tl_core::BotKind) -> Self {
        Self { kind, inbox: Mutex::default(), posts: Mutex::default() }
    }

    pub fn push(&self, inbound: tl_core::BotInbound) {
        if let Ok(mut i) = self.inbox.lock() {
            i.push(inbound);
        }
    }

    pub fn texts(&self) -> Vec<String> {
        self.posts.lock().map(|p| p.iter().map(|(_, m)| m.text.clone()).collect()).unwrap_or_default()
    }

    pub fn last(&self) -> Option<tl_core::BotMessage> {
        self.posts.lock().ok().and_then(|p| p.last().map(|(_, m)| m.clone()))
    }
}

impl tl_core::ports::BotChannel for FakeBotChannel {
    fn kind(&self) -> tl_core::BotKind {
        self.kind
    }
    fn health(&self, _config: &tl_core::BotConfig) -> tl_core::BotHealth {
        tl_core::BotHealth { kind: self.kind, ready: true, connected: true, detail: "Connected".into(), handle: "threadline".into(), watching: Vec::new(), me: None }
    }
    fn receive(&self, _config: &tl_core::BotConfig) -> PortResult<Vec<tl_core::BotInbound>> {
        Ok(self.inbox.lock().map(|mut i| i.drain(..).collect()).unwrap_or_default())
    }
    fn post(&self, place: &tl_core::BotPlace, message: &tl_core::BotMessage) -> PortResult<()> {
        if let Ok(mut p) = self.posts.lock() {
            p.push((place.clone(), message.clone()));
        }
        Ok(())
    }
    fn connect(&self, _fields: &std::collections::BTreeMap<String, String>) -> PortResult<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryBotBook {
    pub settings: Mutex<tl_core::BotSettings>,
    pub links: Mutex<Vec<tl_core::BotLink>>,
    pub pending: Mutex<Vec<tl_core::BotPending>>,
    pub activity: Mutex<Vec<tl_core::BotActivity>>,
}

impl tl_core::ports::BotBook for MemoryBotBook {
    fn settings(&self) -> tl_core::BotSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }
    fn save_settings(&self, settings: &tl_core::BotSettings) -> PortResult<()> {
        if let Ok(mut s) = self.settings.lock() {
            *s = settings.clone();
        }
        Ok(())
    }
    fn links(&self) -> Vec<tl_core::BotLink> {
        self.links.lock().map(|l| l.clone()).unwrap_or_default()
    }
    fn save_links(&self, links: &[tl_core::BotLink]) -> PortResult<()> {
        if let Ok(mut l) = self.links.lock() {
            *l = links.to_vec();
        }
        Ok(())
    }
    fn pending(&self) -> Vec<tl_core::BotPending> {
        self.pending.lock().map(|p| p.clone()).unwrap_or_default()
    }
    fn save_pending(&self, pending: &[tl_core::BotPending]) -> PortResult<()> {
        if let Ok(mut p) = self.pending.lock() {
            *p = pending.to_vec();
        }
        Ok(())
    }
    fn activity(&self, limit: usize) -> Vec<tl_core::BotActivity> {
        self.activity.lock().map(|a| a.iter().rev().take(limit).cloned().collect()).unwrap_or_default()
    }
    fn log(&self, entry: &tl_core::BotActivity) -> PortResult<()> {
        if let Ok(mut a) = self.activity.lock() {
            a.push(entry.clone());
        }
        Ok(())
    }
}

/// A cloud provider that keeps what it was asked to do. Its machines have `claude` unless `no_agent` is set.
#[derive(Default)]
pub struct FakeProvider {
    pub calls: Mutex<Vec<String>>,
    pub scripts: Mutex<Vec<String>>,
    pub no_agent: AtomicBool,
    pub stopped: AtomicBool,
    pub not_ready: AtomicBool,
    /// What the machine reports as changed after a run.
    pub changes: Mutex<String>,
}

impl FakeProvider {
    fn call(&self, what: String) {
        self.calls.lock().expect("lock").push(what);
    }
}

impl tl_core::ports::WorkspaceProvider for FakeProvider {
    fn id(&self) -> String {
        "fake".into()
    }
    fn info(&self, _repo: &Path) -> tl_core::cloud::CloudProvider {
        let ready = !self.not_ready.load(Ordering::SeqCst);
        tl_core::cloud::CloudProvider {
            id: "fake".into(),
            label: "Fake cloud".into(),
            machine: "2 cores".into(),
            ready,
            reason: (!ready).then(|| "Sign in first.".into()),
            fix: None,
            cost_per_hour: Some(0.36),
            free: false,
            tested: true,
        }
    }
    fn create(&self, _repo: &Path, name: &str, feature: &str, idle_min: u32, log: &dyn Fn(&str)) -> PortResult<tl_core::ports::Machine> {
        log("Creating");
        self.call(format!("create {name} {idle_min}"));
        Ok(tl_core::ports::Machine { name: name.into(), dir: format!("/home/me/threadline/{feature}") })
    }
    fn state(&self, _machine: &tl_core::ports::Machine) -> tl_core::ports::MachineState {
        if self.stopped.load(Ordering::SeqCst) {
            tl_core::ports::MachineState::Stopped
        } else {
            tl_core::ports::MachineState::Running
        }
    }
    fn start(&self, machine: &tl_core::ports::Machine) -> PortResult<()> {
        self.stopped.store(false, Ordering::SeqCst);
        self.call(format!("start {}", machine.name));
        Ok(())
    }
    fn stop(&self, machine: &tl_core::ports::Machine) -> PortResult<()> {
        self.stopped.store(true, Ordering::SeqCst);
        self.call(format!("stop {}", machine.name));
        Ok(())
    }
    fn destroy(&self, machine: &tl_core::ports::Machine) -> PortResult<()> {
        self.call(format!("destroy {}", machine.name));
        Ok(())
    }
    fn exec(&self, _machine: &tl_core::ports::Machine, script: &str, _input: &[u8]) -> PortResult<tl_core::ports::Exec> {
        self.scripts.lock().expect("lock").push(script.into());
        if script.starts_with("command -v") {
            return Ok(tl_core::ports::Exec { ok: !self.no_agent.load(Ordering::SeqCst), ..Default::default() });
        }
        let stdout = if script.contains("--binary") { self.changes.lock().expect("lock").clone().into_bytes() } else { Vec::new() };
        Ok(tl_core::ports::Exec { ok: true, stdout, stderr: String::new() })
    }
    fn remote(&self, machine: &tl_core::ports::Machine) -> tl_core::cloud::RemoteExec {
        self.call(format!("remote {}", machine.name));
        tl_core::cloud::RemoteExec { prefix: vec!["fake-ssh".into(), machine.name.clone()], dir: machine.dir.clone(), line: true }
    }
    fn shell(&self, machine: &tl_core::ports::Machine) -> String {
        format!("fake-ssh {}", machine.name)
    }
}

/// Collected work kept in memory.
#[derive(Default)]
pub struct MemoryCapture {
    settings: Mutex<tl_core::capture::CaptureSettings>,
    sessions: Mutex<Vec<tl_core::capture::OutsideSession>>,
    backfill: Mutex<Option<tl_core::capture::Backfill>>,
    adopted: Mutex<std::collections::BTreeMap<String, FeatureId>>,
}

impl tl_core::ports::CaptureStore for MemoryCapture {
    fn settings(&self, _repo: &Path) -> tl_core::capture::CaptureSettings {
        self.settings.lock().expect("lock").clone()
    }

    fn save_settings(&self, _repo: &Path, settings: &tl_core::capture::CaptureSettings) -> PortResult<()> {
        *self.settings.lock().expect("lock") = settings.clone();
        Ok(())
    }

    fn sessions(&self, _repo: &Path) -> Arc<Vec<tl_core::capture::OutsideSession>> {
        Arc::new(self.sessions.lock().expect("lock").clone())
    }

    fn save_session(&self, _repo: &Path, session: &tl_core::capture::OutsideSession) -> PortResult<()> {
        let mut all = self.sessions.lock().expect("lock");
        all.retain(|s| s.id != session.id);
        all.push(session.clone());
        Ok(())
    }

    fn backfill(&self, _repo: &Path) -> Option<Arc<tl_core::capture::Backfill>> {
        self.backfill.lock().expect("lock").clone().map(Arc::new)
    }

    fn save_backfill(&self, _repo: &Path, backfill: &tl_core::capture::Backfill) -> PortResult<()> {
        *self.backfill.lock().expect("lock") = Some(backfill.clone());
        Ok(())
    }

    fn adopted(&self, _repo: &Path) -> std::collections::BTreeMap<String, FeatureId> {
        self.adopted.lock().expect("lock").clone()
    }

    fn save_adopted(&self, _repo: &Path, adopted: &std::collections::BTreeMap<String, FeatureId>) -> PortResult<()> {
        *self.adopted.lock().expect("lock") = adopted.clone();
        Ok(())
    }

    fn forget(&self, _repo: &Path) -> PortResult<()> {
        self.sessions.lock().expect("lock").clear();
        *self.backfill.lock().expect("lock") = None;
        Ok(())
    }

    fn stored(&self, _repo: &Path) -> tl_core::capture::Stored {
        tl_core::capture::Stored { sessions: self.sessions.lock().expect("lock").len() as u32, ..Default::default() }
    }
}

#[derive(Default)]
pub struct MemoryComputerPrefs(pub Mutex<Vec<String>>);

impl tl_core::ports::ComputerPrefs for MemoryComputerPrefs {
    fn always(&self, _repo: &Path) -> Vec<String> {
        self.0.lock().map(|v| v.clone()).unwrap_or_default()
    }
    fn set_always(&self, _repo: &Path, apps: &[String]) -> PortResult<()> {
        if let Ok(mut v) = self.0.lock() {
            *v = apps.to_vec();
        }
        Ok(())
    }
}

/// What the Mac looks like to blocker cards: every probe ready unless a test says otherwise.
#[derive(Default)]
pub struct FakeProbes {
    pub states: Mutex<Vec<(tl_core::blocker::Probe, tl_core::blocker::ProbeState)>>,
    pub facts: Mutex<tl_core::blocker::MachineFacts>,
    pub auto: Mutex<Vec<String>>,
    pub holders: Mutex<Vec<(u16, tl_core::ready::PortHolder)>>,
    /// Folders that are checkouts of the same project.
    pub same: Mutex<Vec<String>>,
    pub strained: std::sync::atomic::AtomicBool,
    /// The process table and listening sockets; `None` stands for a Mac without `lsof`.
    pub listening: Mutex<Option<tl_core::listening::Reading>>,
    pub dirs: Mutex<std::collections::HashMap<u32, String>>,
}

impl FakeProbes {
    pub fn set(&self, probe: tl_core::blocker::Probe, state: tl_core::blocker::ProbeState) {
        let mut states = self.states.lock().expect("lock");
        states.retain(|(p, _)| *p != probe);
        states.push((probe, state));
    }
}

impl tl_core::ports::MachineProbes for FakeProbes {
    fn state(&self, probe: &tl_core::blocker::Probe) -> tl_core::blocker::ProbeState {
        self.states.lock().expect("lock").iter().find(|(p, _)| p == probe).map(|(_, s)| s.clone()).unwrap_or(tl_core::blocker::ProbeState::Ready)
    }
    fn facts(&self) -> tl_core::blocker::MachineFacts {
        self.facts.lock().expect("lock").clone()
    }
    fn auto_fixes(&self, _repo: &Path) -> Vec<String> {
        self.auto.lock().expect("lock").clone()
    }
    fn set_auto_fixes(&self, _repo: &Path, ids: &[String]) -> PortResult<()> {
        *self.auto.lock().expect("lock") = ids.to_vec();
        Ok(())
    }
    fn port_holder(&self, port: u16) -> Option<tl_core::ready::PortHolder> {
        self.holders.lock().expect("lock").iter().find(|(p, _)| *p == port).map(|(_, h)| h.clone())
    }
    fn same_project(&self, _repo: &Path, dir: &Path) -> bool {
        self.same.lock().expect("lock").iter().any(|d| Path::new(d) == dir)
    }
    fn strained(&self) -> bool {
        self.strained.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn listening(&self) -> Option<tl_core::listening::Reading> {
        self.listening.lock().expect("lock").clone()
    }
    fn working_dirs(&self, pids: &[u32]) -> std::collections::HashMap<u32, String> {
        self.dirs.lock().expect("lock").iter().filter(|(pid, _)| pids.contains(pid)).map(|(pid, dir)| (*pid, dir.clone())).collect()
    }
}
