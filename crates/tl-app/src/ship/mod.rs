use crate::qa::idle_run;
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::ports::PullRequest;
use tl_core::{EventKind, FeatureId, FeatureView, ShipMethod, ShipOptions};

impl App {
    pub fn ship_options(&self, id: &FeatureId) -> AppResult<ShipOptions> {
        let feature = self.load(id)?;
        let run = idle_run(&feature)?;
        let ports = &self.inner.ports;
        let target = ports.vcs.current_branch(&self.inner.repo)?;
        let merge_blocked = if target == "HEAD" {
            Some("Your main checkout isn’t on a branch. Check out the branch to merge into, then try again.".into())
        } else if ports.vcs.has_uncommitted(&self.inner.repo)? {
            Some(format!("Your main checkout has uncommitted changes on {target}. Commit or stash them, then merge."))
        } else {
            None
        };
        let pull_request_blocked = if !ports.vcs.has_remote(&self.inner.repo) {
            Some("This repository has no origin remote to push to.".into())
        } else {
            ports.prs.unavailable_reason()
        };
        Ok(ShipOptions { branch: run.branch, target, merge_blocked, pull_request_blocked })
    }

    pub fn ship(&self, id: &FeatureId, method: ShipMethod) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        if feature.files.is_empty() {
            return Err(AppError::Rejected("There’s nothing to ship yet.".into()));
        }
        if feature.checks.as_ref().is_some_and(|c| c.running) {
            return Err(AppError::Rejected("Checks are running. Wait for them to finish first.".into()));
        }
        let options = self.ship_options(id)?;
        let blocked = match method {
            ShipMethod::Merge => options.merge_blocked,
            ShipMethod::PullRequest => options.pull_request_blocked,
        };
        if let Some(reason) = blocked {
            return Err(AppError::Rejected(reason));
        }
        let run = idle_run(&feature)?;
        let ports = &self.inner.ports;
        let worktree = Path::new(&run.worktree);
        let title = format!("{id}: {}", feature.title);
        ports.specs.write(worktree, id, &feature.title, &feature.spec)?;
        ports.vcs.commit_all(worktree, &format!("{title}\n\nSpec: threadline/specs/{id}.md"))?;

        let (commit, url) = match method {
            ShipMethod::Merge => {
                let commit = ports.vcs.merge(&self.inner.repo, &run.branch, &format!("Merge {title}")).map_err(|e| {
                    AppError::Rejected(format!(
                        "Couldn’t merge {} into {}. Ask the agent to merge {} into its branch and resolve any conflicts, then ship again. ({e})",
                        run.branch, options.target, options.target
                    ))
                })?;
                (commit, None)
            }
            ShipMethod::PullRequest => {
                ports.vcs.push(worktree, &run.branch)?;
                let body = format!("{}\n\n---\nShipped from Threadline · {id}", feature.spec.trim());
                let url = ports.prs.open(PullRequest {
                    dir: worktree,
                    branch: &run.branch,
                    base: &options.target,
                    title: &title,
                    body: &body,
                })?;
                (ports.vcs.head(worktree)?, Some(url))
            }
        };
        self.record(id, EventKind::Shipped { method, commit, target: options.target, url })?;
        self.load(id)
    }
}
