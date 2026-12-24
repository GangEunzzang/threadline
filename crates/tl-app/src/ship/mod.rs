mod pr;
mod stack;
mod threads;
mod watch;

pub(crate) use pr::{pr_url, Poll};
pub(crate) use watch::CiBook;
pub use watch::CiListener;
use tl_core::t;
use crate::qa::idle_run;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::ports::PullRequest;
use tl_core::{EventKind, FeatureId, FeatureView, PrDraft, PrStatus, RunPurpose, ShipMethod, ShipOptions};

impl App {
    pub fn ship_options(&self, id: &FeatureId) -> AppResult<ShipOptions> {
        let feature = self.load(id)?;
        let run = idle_run(&feature)?;
        let ports = &self.inner.ports;
        let target = ports.vcs.current_branch(&self.inner.repo)?;
        let merge_blocked = if target == "HEAD" {
            Some(t!("Your main checkout isn’t on a branch. Check out the branch to merge into, then try again.", "메인 작업 폴더가 브랜치에 있지 않아요. 병합할 브랜치로 체크아웃한 뒤 다시 시도해 주세요."))
        } else if ports.vcs.has_uncommitted(&self.inner.repo)? {
            Some(t!("Your main checkout has uncommitted changes on {target}. Commit or stash them, then merge.", "메인 작업 폴더의 {target} 브랜치에 커밋하지 않은 변경이 있어요. 커밋하거나 stash한 뒤 병합해 주세요."))
        } else {
            None
        };
        let no_origin = !ports.vcs.has_remote(&self.inner.repo);
        let pull_request_blocked = if no_origin {
            Some(t!("This repository has no origin remote to push to.", "이 저장소에는 푸시할 origin 원격이 없어요."))
        } else {
            ports.prs.unavailable_at(&self.inner.repo)
        };
        let merge_blocked = match &feature.stacked_on {
            Some(parent) => Some(t!("This builds on {parent}. Ship {parent} first, or open a pull request into its branch.", "{parent} 위에 쌓은 기능이에요. {parent}을(를) 먼저 출시하거나 그 브랜치로 PR을 열어 주세요.")),
            None => merge_blocked,
        };
        let pr_base = tl_core::branch::short_name(&self.upstream(&feature)).to_string();
        let host = ports.prs.host(&self.inner.repo);
        Ok(ShipOptions { branch: run.branch, target, pr_base, merge_blocked, pull_request_blocked, host, no_origin })
    }

    /// Gives a repository without `origin` one: `url`, or a new private repository on GitHub named after the folder.
    pub fn add_origin(&self, url: Option<&str>) -> AppResult<()> {
        let ports = &self.inner.ports;
        let repo = &self.inner.repo;
        if ports.vcs.has_remote(repo) {
            return Err(AppError::Rejected(t!("This repository already has an origin remote.", "이 저장소에는 이미 origin 원격이 있어요.")));
        }
        match url.map(str::trim).filter(|u| !u.is_empty()) {
            Some(url) => ports.vcs.add_origin(repo, url)?,
            None => {
                let name = repo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ports.prs.publish(repo, &name)?;
            }
        }
        if !ports.vcs.has_remote(repo) {
            return Err(AppError::Rejected(t!("The repository was made, but origin isn't set here. Add its address below.", "저장소는 만들었지만 여기에 origin이 설정되지 않았어요. 아래에 주소를 넣어 주세요.")));
        }
        Ok(())
    }

    /// Pull request text from what happened: the agent's last summary, done-when progress, decisions and checks.
    pub fn pr_draft(&self, id: &FeatureId) -> AppResult<PrDraft> {
        let feature = self.load(id)?;
        let summary = self.build_summary(id)?;
        let mut body = String::new();
        if !summary.is_empty() {
            body.push_str(&format!("## What changed

{summary}

"));
        }
        if !feature.criteria.is_empty() {
            body.push_str("## Done when

");
            for row in &feature.done_when.items {
                let mark = if row.status == Some(tl_core::CriterionState::Done) { "x" } else { " " };
                body.push_str(&format!("- [{mark}] {}
", row.text));
            }
            body.push('\n');
        }
        if let Some(at) = feature.spec.find("## Decisions") {
            let section = &feature.spec[at..];
            let end = section[3..].find("\n## ").map(|i| i + 3).unwrap_or(section.len());
            body.push_str(section[..end].trim());
            body.push_str("\n\n");
        }
        if let Some(design) = feature.design.as_ref().and_then(|d| d.approved.as_ref()) {
            body.push_str(&format!("Design: `{}`\n\n", design.path));
        }
        match feature.checks.as_ref() {
            Some(c) if c.ok == Some(true) && !c.stale => body.push_str(&format!("Checks: `{}` passed.\n\n", c.command)),
            Some(c) if c.ok == Some(false) => body.push_str(&format!("Checks: `{}` failed on the last run.\n\n", c.command)),
            _ => {}
        }
        if !self.record_private() {
            body.push_str(&format!("Spec: `threadline/specs/{id}.md`"));
        }
        if let Some(issue) = &feature.issue {
            body.push_str(&format!("\n\n{}", issue.closing_line()));
        }
        let body = body.trim_end().to_string();
        Ok(PrDraft { title: feature.title.clone(), body })
    }

    /// What the agent said it did in the build run that made most of the feature's change.
    /// A later run that changed nothing, or only touched it up, doesn't speak for the feature.
    pub(crate) fn build_summary(&self, id: &FeatureId) -> AppResult<String> {
        let mut build_runs = std::collections::HashSet::new();
        let mut moved: std::collections::HashMap<tl_core::RunId, u64> = std::collections::HashMap::new();
        let mut files: Vec<tl_core::FileChange> = Vec::new();
        let mut best = (0u64, String::new());
        for e in &self.inner.ports.store.events(id)? {
            match &e.kind {
                EventKind::RunStarted { run_id, purpose: RunPurpose::Build, .. } => {
                    build_runs.insert(run_id.clone());
                }
                EventKind::FilesChanged { run_id, files: now } => {
                    *moved.entry(run_id.clone()).or_default() += lines_moved(&files, now);
                    files = now.clone();
                }
                EventKind::RunFinished { run_id, summary: Some(s), .. } if build_runs.contains(run_id) && !s.trim().is_empty() => {
                    let share = moved.remove(run_id).unwrap_or(0);
                    if share > 0 && share >= best.0 {
                        best = (share, tl_core::spec::without_blocks(s));
                    }
                }
                _ => {}
            }
        }
        Ok(best.1)
    }

    pub fn pr_status(&self, id: &FeatureId) -> AppResult<PrStatus> {
        let feature = self.load(id)?;
        let url = pr_url(&feature)?;
        let status = self.inner.ports.prs.status(&self.inner.repo, &url)?;
        self.observe_pr(id, &feature, &status);
        Ok(status)
    }

    pub fn request_pr_review(&self, id: &FeatureId, reviewer: &str, head: &str) -> AppResult<()> {
        let reviewer = reviewer.trim();
        if reviewer.is_empty() || reviewer.len() > 39 || reviewer.starts_with('-') || reviewer.ends_with('-')
            || !reviewer.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err(AppError::Rejected(t!("Enter one GitHub username.", "GitHub 사용자 이름 한 개를 입력해 주세요.")));
        }
        let feature = self.load(id)?;
        let run = idle_run(&feature)?;
        let status = self.pr_status(id)?;
        let dir = Path::new(&run.worktree);
        let ports = &self.inner.ports;
        if !status.open() || status.draft || status.host != tl_core::GitHost::Github {
            return Err(AppError::Rejected(t!("Open the GitHub pull request for review first.", "먼저 GitHub PR을 리뷰할 수 있게 열어 주세요.")));
        }
        if head.is_empty() || status.head != head || ports.vcs.head(dir)? != head || !ports.vcs.work_status(dir)?.is_empty() {
            return Err(AppError::Rejected(t!("The pull request or worktree changed. Push the changes and refresh before requesting review.", "PR 또는 작업 폴더가 변경됐어요. 변경을 푸시하고 새로고침한 뒤 리뷰를 요청해 주세요.")));
        }
        if feature.screen_checks.iter().any(|check| check.stale || !check.passed) {
            return Err(AppError::Rejected(t!("Rerun the feature’s screen checks before requesting review.", "리뷰를 요청하기 전에 기능의 화면 점검을 다시 실행해 주세요.")));
        }
        let url = pr_url(&feature)?;
        ports.prs.request_review(self.repo(), &url, reviewer)?;
        Ok(())
    }

    /// Sends failing checks and review comments to the agent as one message.
    pub fn pr_feedback(&self, id: &FeatureId) -> AppResult<FeatureView> {
        let status = self.pr_status(id)?;
        let feature = self.load(id)?;
        let linked: Vec<String> = feature
            .linked
            .iter()
            .filter_map(|l| l.shipped.as_ref().filter(|s| !s.failing.is_empty()).map(|s| format!("- {} ({}): failing {}", l.name, l.folder, s.failing.join(", "))))
            .collect();
        let mut message = status.feedback().unwrap_or_default();
        if !linked.is_empty() {
            message.push_str(&format!("\n\nChecks failing on the other repositories' pull requests:\n{}", linked.join("\n")));
        }
        if message.trim().is_empty() {
            return Err(AppError::Rejected(t!("Nothing to fix: no failing checks or comments.", "고칠 게 없어요. 실패한 점검이나 코멘트가 없어요.")));
        }
        if status.checks.iter().any(|c| c.state == tl_core::CheckState::Fail) {
            let logs = self.ci_log_sections(&status.url);
            if !logs.trim().is_empty() {
                message.push_str(&format!("\n\nWhat the failing jobs' logs say:\n{}", logs.trim_end()));
            }
        }
        self.send_message(id, message.trim(), crate::session::SendOptions::default())
    }

    pub fn ship(&self, id: &FeatureId, method: ShipMethod) -> AppResult<FeatureView> {
        self.ship_with(id, method, None)
    }

    pub fn ship_with(&self, id: &FeatureId, method: ShipMethod, text: Option<PrDraft>) -> AppResult<FeatureView> {
        self.ship_as(id, method, text, false)
    }

    /// Like `ship_with`; `draft` opens a new pull request as a draft.
    pub fn ship_as(&self, id: &FeatureId, method: ShipMethod, text: Option<PrDraft>, as_draft: bool) -> AppResult<FeatureView> {
        self.ship_allowing(id, method, text, as_draft, &[])
    }

    /// Like `ship_as`; rule checks named in `allow` let this ship through once, and the override is logged.
    pub fn ship_allowing(&self, id: &FeatureId, method: ShipMethod, text: Option<PrDraft>, as_draft: bool, allow: &[String]) -> AppResult<FeatureView> {
        self.name_branch(id)?;
        let feature = self.load(id)?;
        if feature.files.is_empty() && feature.linked.is_empty() {
            return Err(AppError::Rejected(t!("There’s nothing to ship yet.", "아직 출시할 게 없어요.")));
        }
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected(t!("Checks are running. Wait for them to finish first.", "점검이 실행 중이에요. 끝날 때까지 기다려 주세요.")));
        }
        let options = self.ship_options(id)?;
        let blocked = match method {
            ShipMethod::Merge => options.merge_blocked.or_else(|| self.linked_merge_blocked(&feature)),
            ShipMethod::PullRequest => options.pull_request_blocked,
        };
        if let Some(reason) = blocked {
            return Err(AppError::Rejected(reason));
        }
        let run = idle_run(&feature)?;
        let ports = &self.inner.ports;
        let worktree = Path::new(&run.worktree);
        let draft = match text {
            Some(t) if !t.title.trim().is_empty() => t,
            _ => self.pr_draft(id)?,
        };
        let title = format!("{id}: {}", draft.title.trim());
        let open_pr = feature.shipped.as_ref().and_then(|s| s.open_pr()).map(str::to_string);
        ports.specs.write(worktree, id, &feature.title, &feature.spec)?;
        self.write_feature_doc(id, &feature, worktree);
        let message = if self.record_private() { title.clone() } else { format!("{title}\n\nSpec: threadline/specs/{id}.md") };
        let upstream = self.upstream(&feature);
        let base = ports.vcs.merge_base(worktree, &upstream).unwrap_or(upstream);
        let target = (method == ShipMethod::Merge).then_some(options.target.as_str());
        let allowed = self.ship_rule_checks(worktree, &base, &message, target, allow)?;
        let ids: Vec<String> = allowed.iter().map(|v| v.check.clone()).collect();
        let joined = ids.join(",");
        let env: Vec<(&str, &str)> = if ids.is_empty() { Vec::new() } else { vec![(tl_core::rule_checks::OVERRIDE_ENV, joined.as_str())] };
        ports.vcs.commit_all_with(worktree, &message, &env)?;
        let body = format!("{}\n\n---\nShipped from Threadline · {id}", draft.body.trim());
        let linked_prs = self.ship_linked(id, &feature, method, &title, &body, as_draft)?;

        let (commit, url) = match method {
            ShipMethod::Merge => {
                let commit = ports.vcs.merge(&self.inner.repo, &run.branch, &format!("Merge {title}")).map_err(|e| {
                    AppError::Rejected(t!(
                        "Couldn’t merge {} into {}. Ask the agent to merge {} into its branch and resolve any conflicts, then ship again. ({e})",
                        "{} 브랜치를 {} 브랜치에 병합하지 못했어요. 에이전트에게 {} 브랜치를 기능 브랜치에 병합하고 충돌을 해결해 달라고 한 뒤 다시 출시해 주세요. ({e})",
                        run.branch, options.target, options.target
                    ))
                })?;
                (commit, None)
            }
            ShipMethod::PullRequest if feature.files.is_empty() && open_pr.is_none() && !linked_prs.is_empty() => (ports.vcs.head(worktree)?, None),
            ShipMethod::PullRequest if open_pr.is_some() => {
                ports.vcs.push(worktree, &run.branch)?;
                (ports.vcs.head(worktree)?, open_pr)
            }
            ShipMethod::PullRequest => {
                if let Some(parent) = feature.stacked_on.as_ref().and_then(|p| self.load(p).ok()).and_then(|p| p.last_run) {
                    ports.vcs.push(&self.inner.repo, &parent.branch)?;
                }
                ports.vcs.push(worktree, &run.branch)?;
                let url = ports.prs.open(PullRequest {
                    dir: worktree,
                    branch: &run.branch,
                    base: &options.pr_base,
                    title: &title,
                    body: &body,
                    draft: as_draft,
                })?;
                (ports.vcs.head(worktree)?, Some(url))
            }
        };
        if linked_prs.iter().any(|p| feature.linked.iter().any(|l| l.name == p.name && l.shipped.is_none())) {
            let mut prs: Vec<crate::projects::OpenedPr> = url.iter().map(|url| crate::projects::OpenedPr { name: self.home_name(), url: url.clone(), dir: worktree.to_path_buf() }).collect();
            prs.extend(linked_prs);
            self.link_prs(id, &prs, &body);
        }
        let target = if method == ShipMethod::PullRequest { options.pr_base } else { options.target };
        self.record(id, EventKind::Shipped { method, commit, target, url })?;
        self.load(id)
    }
}

/// How far a feature's diff moved between two readings of it: lines added or removed per file, and files that came or went.
fn lines_moved(before: &[tl_core::FileChange], after: &[tl_core::FileChange]) -> u64 {
    let size = |list: &[tl_core::FileChange], path: &str| list.iter().find(|f| f.path == path).map(|f| (u64::from(f.added), u64::from(f.removed)));
    let mut paths: Vec<&str> = before.iter().chain(after).map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    paths
        .into_iter()
        .map(|p| match (size(before, p), size(after, p)) {
            (Some(a), Some(b)) => a.0.abs_diff(b.0) + a.1.abs_diff(b.1),
            (None, Some(n)) | (Some(n), None) => (n.0 + n.1).max(1),
            (None, None) => 0,
        })
        .sum()
}
