use crate::{App, AppError, AppResult};
use base64::Engine;
use std::path::Path;
use tl_core::ports::DiffOptions;
use tl_core::{t, EventKind, FeatureId, FileChange, ReviewPoint, RunState};

const IMAGES: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("avif", "image/avif"),
    ("bmp", "image/bmp"),
    ("ico", "image/x-icon"),
    ("svg", "image/svg+xml"),
];

fn image_type(path: &str) -> Option<&'static str> {
    let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
    IMAGES.iter().find(|(e, _)| *e == ext).map(|(_, mime)| *mime)
}

impl App {
    fn run_of(&self, id: &FeatureId) -> AppResult<RunState> {
        self.load(id)?.last_run.ok_or_else(|| AppError::Rejected(t!("The agent hasn’t changed anything yet.", "에이전트가 아직 아무것도 바꾸지 않았어요.")))
    }

    /// The last time every file was marked viewed, if ever.
    pub fn review_point(&self, id: &FeatureId) -> AppResult<Option<ReviewPoint>> {
        Ok(self.inner.ports.store.events(id)?.iter().rev().find_map(|e| match &e.kind {
            EventKind::ReviewMarked { commit } => Some(ReviewPoint { commit: commit.clone(), at_ms: e.at_ms }),
            _ => None,
        }))
    }

    /// Keeps the folder as it is now, so later changes can be shown on their own.
    pub fn mark_reviewed(&self, id: &FeatureId) -> AppResult<ReviewPoint> {
        let run = self.run_of(id)?;
        let reference = format!("refs/threadline/reviews/{id}");
        let commit = self.inner.ports.vcs.review_snapshot(Path::new(&run.worktree), &reference)?;
        let event = self.record(id, EventKind::ReviewMarked { commit: commit.clone() })?;
        Ok(ReviewPoint { commit, at_ms: event.at_ms })
    }

    fn check_point(&self, id: &FeatureId, point: &str) -> AppResult<()> {
        match self.review_point(id)? {
            Some(p) if p.commit == point => Ok(()),
            _ => Err(AppError::Rejected(t!("That review point is no longer the latest. Open the changes again.", "더 이상 최신 검토 지점이 아니에요. 변경 내용을 다시 열어 주세요."))),
        }
    }

    pub fn changes_since_review(&self, id: &FeatureId, point: &str) -> AppResult<Vec<FileChange>> {
        self.check_point(id, point)?;
        let run = self.run_of(id)?;
        Ok(self.inner.ports.vcs.changes_since(Path::new(&run.worktree), point)?)
    }

    /// One file's diff since the review point.
    pub fn diff_since_review(&self, id: &FeatureId, path: &str, point: &str, options: DiffOptions) -> AppResult<String> {
        if !self.changes_since_review(id, point)?.iter().any(|f| f.path == path) {
            return Err(AppError::Rejected(t!("{path} hasn’t changed since your last review.", "{path}은(는) 마지막 검토 뒤로 바뀌지 않았어요.")));
        }
        let run = self.run_of(id)?;
        Ok(self.inner.ports.vcs.diff_since(Path::new(&run.worktree), point, path, options)?)
    }

    /// An image as it was (`old`) or is now, as a data URL; None when that side has no file.
    pub fn file_image(&self, id: &FeatureId, path: &str, old: bool, since: Option<&str>) -> AppResult<Option<String>> {
        let mime = image_type(path).ok_or_else(|| AppError::Rejected(t!("{path} isn’t an image.", "{path}은(는) 이미지가 아니에요.")))?;
        let run = self.run_of(id)?;
        let known = match since {
            Some(point) => self.changes_since_review(id, point)?.iter().any(|f| f.path == path),
            None => self.load(id)?.files.iter().any(|f| f.path == path),
        };
        if !known {
            return Err(AppError::Rejected(t!("{path} isn’t one of this feature’s changes.", "{path}은(는) 이 기능에서 바꾼 파일이 아니에요.")));
        }
        let rev = old.then(|| since.unwrap_or(&run.base));
        let bytes = self.inner.ports.vcs.file_bytes(Path::new(&run.worktree), rev, path)?;
        Ok(bytes.map(|b| format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(b))))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_image_types() {
        assert_eq!(super::image_type("web/Logo.PNG"), Some("image/png"));
        assert_eq!(super::image_type("icon.svg"), Some("image/svg+xml"));
        assert_eq!(super::image_type("main.rs"), None);
        assert_eq!(super::image_type("Makefile"), None);
    }
}
