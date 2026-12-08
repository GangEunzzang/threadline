use tl_core::t;
use crate::{App, AppError, AppResult};
use std::collections::BTreeMap;
use tl_core::{EventKind, FeatureView, Issue, IssueSource, TrackerStatus};

impl App {
    pub fn trackers(&self) -> Vec<TrackerStatus> {
        self.inner.ports.issues.status(self.repo())
    }

    pub fn issues(&self, source: IssueSource, query: &str) -> AppResult<Vec<Issue>> {
        Ok(self.inner.ports.issues.list(self.repo(), source, query)?)
    }

    pub fn connect_tracker(&self, source: IssueSource, fields: &BTreeMap<String, String>) -> AppResult<Vec<TrackerStatus>> {
        self.inner.ports.issues.connect(source, fields)?;
        Ok(self.trackers())
    }

    /// Starts a feature whose spec is the issue, linked back so its pull request closes it.
    pub fn feature_from_issue(&self, issue: Issue) -> AppResult<FeatureView> {
        if issue.title.trim().is_empty() {
            return Err(AppError::Rejected(t!("That issue has no title.", "그 이슈에는 제목이 없어요.")));
        }
        let feature = self.create_feature(&issue.spec())?;
        self.record(&feature.id, EventKind::IssueLinked { issue })?;
        self.load(&feature.id)
    }
}
