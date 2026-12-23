use crate::{App, AppError, AppResult};
use tl_core::links::{self, LinkFound, LinkKind, LinkedFeature, LinkedThread, Reference};
use tl_core::pr::CheckState;
use tl_core::{t, EventKind, FeatureId, FeatureView};

fn not_a_link(text: &str) -> AppError {
    AppError::Rejected(t!("“{text}” isn’t a pull request or issue address, or an issue key like ABC-123.", "“{text}”은(는) PR·이슈 주소나 ABC-123 같은 이슈 키가 아니에요."))
}

impl App {
    /// Features and collected threads tied to an address or issue key.
    pub fn find_link(&self, text: &str) -> AppResult<LinkFound> {
        let link = links::parse(text).ok_or_else(|| not_a_link(text.trim()))?;
        let features = self.list_features()?.into_iter().filter(|f| links::refers(f, &link)).map(|f| LinkedFeature { id: f.id, title: f.title }).collect();
        let threads = self.find_threads(link.url.as_deref().or(link.key.as_deref()).unwrap_or_default()).into_iter().filter(|t| t.adopted.is_none()).map(|t| LinkedThread { id: t.id, title: t.title }).collect();
        let can_start = match link.kind {
            LinkKind::PullRequest => link.url.is_some(),
            LinkKind::Issue => true,
            LinkKind::Link => false,
        };
        Ok(LinkFound { link, features, threads, can_start })
    }

    /// Starts a feature from a pull request address (on top of its branch, with its text, review comments and failing checks as the spec) or from an issue address or key.
    pub fn feature_from_link(&self, text: &str) -> AppResult<FeatureView> {
        let link = links::parse(text).ok_or_else(|| not_a_link(text.trim()))?;
        match link.kind {
            LinkKind::Issue => {
                let key = link.url.clone().filter(|_| link.source == Some(tl_core::IssueSource::Github)).or(link.key.clone()).unwrap_or_default();
                let issue = self.inner.ports.issues.get(self.repo(), link.source, &key)?;
                self.feature_from_issue(issue)
            }
            LinkKind::PullRequest => {
                let url = link.url.clone().ok_or_else(|| not_a_link(text.trim()))?;
                let prs = &self.inner.ports.prs;
                let pr = prs.details(self.repo(), &url).map_err(|e| AppError::Rejected(t!("Couldn’t read that pull request: {}", "그 PR을 읽지 못했어요: {}", e.0)))?;
                if pr.title.trim().is_empty() {
                    return Err(AppError::Rejected(t!("That pull request has no title.", "그 PR에는 제목이 없어요.")));
                }
                let comments: Vec<(String, String)> = prs
                    .threads(self.repo(), &url)
                    .map(|t| t.threads.into_iter().filter(|th| !th.resolved).filter_map(|th| th.comments.into_iter().next().map(|c| (c.author, c.body))).collect())
                    .unwrap_or_default();
                let failing: Vec<String> = prs.status(self.repo(), &url).map(|s| s.checks.into_iter().filter(|c| c.state == CheckState::Fail).map(|c| c.name).collect()).unwrap_or_default();
                let from = if pr.fork || pr.head.trim().is_empty() { None } else { self.branch_from(Some(&format!("origin/{}", pr.head))).ok().flatten() };
                let feature = self.create_feature(&links::pr_spec(&pr, &comments, &failing))?;
                self.record(&feature.id, EventKind::ReferenceAdded { url: pr.url.clone(), title: Some(pr.title.clone()) })?;
                self.start_from(&feature.id, from)
            }
            LinkKind::Link => Err(AppError::Rejected(t!(
                "A feature starts from a pull request or an issue. Attach other addresses to a feature under Links.",
                "기능은 PR이나 이슈에서 시작해요. 다른 주소는 기능의 링크에 붙여 주세요."
            ))),
        }
    }

    pub fn add_reference(&self, id: &FeatureId, url: &str, title: Option<String>) -> AppResult<FeatureView> {
        let now = self.inner.ports.clock.now_ms();
        let reference = Reference::new(url, title, now).ok_or_else(|| AppError::Rejected(t!("That isn’t an address. Paste one that starts with https://.", "주소가 아니에요. https://로 시작하는 주소를 붙여 주세요.")))?;
        if self.load(id)?.references.iter().any(|r| r.url == reference.url && r.title == reference.title) {
            return self.load(id);
        }
        self.record(id, EventKind::ReferenceAdded { url: reference.url, title: reference.title })?;
        self.load(id)
    }

    pub fn remove_reference(&self, id: &FeatureId, url: &str) -> AppResult<FeatureView> {
        let url = links::normalize(url);
        if !self.load(id)?.references.iter().any(|r| r.url == url) {
            return Err(AppError::Rejected(t!("{id} has no link {url}.", "{id}에 {url} 링크가 없어요.")));
        }
        self.record(id, EventKind::ReferenceRemoved { url })?;
        self.load(id)
    }
}
