use crate::{App, AppError, AppResult};
use tl_core::record::{belongs_to_others, remote_owner, Committed, RecordMode, RecordView, DIR};
use tl_core::t;

/// Feature folders still hold design drafts under `threadline/`; this keeps them out of every commit.
const IGNORE: &str = "/threadline/";

impl App {
    /// The record stays on this Mac: nothing of it is written into the repository or committed.
    pub(crate) fn record_private(&self) -> bool {
        self.inner.ports.records.mode(self.repo()) == RecordMode::Private
    }

    pub fn record_view(&self) -> RecordView {
        let ports = &self.inner.ports;
        let repo = self.repo();
        let mode = ports.records.mode(repo);
        let committed = ports.vcs.tracked(repo, DIR);
        let owner = ports.vcs.remote_url(repo).as_deref().and_then(remote_owner);
        let suggested = mode == RecordMode::Repo && committed.is_empty() && belongs_to_others(owner.as_deref(), &ports.records.accounts());
        RecordView {
            mode,
            private_dir: ports.records.private_root(repo).join(DIR).to_string_lossy().into_owned(),
            in_repo: ports.records.files(repo, RecordMode::Repo).len() as u32,
            committed,
            on_mac: ports.records.files(repo, RecordMode::Private).len() as u32,
            owner,
            suggested,
        }
    }

    /// Moves the record between the repository and this Mac. Committed files are only deleted when `committed` says so.
    pub fn set_record_mode(&self, mode: RecordMode, committed: Option<Committed>) -> AppResult<RecordView> {
        let ports = &self.inner.ports;
        let repo = self.repo();
        if ports.records.mode(repo) == mode {
            return Ok(self.record_view());
        }
        {
            let _guard = self.inner.living.lock();
            match mode {
                RecordMode::Private => {
                    let tracked = ports.vcs.tracked(repo, DIR);
                    if !tracked.is_empty() && committed.is_none() {
                        return Err(AppError::Rejected(t!(
                            "This repository has {} committed Threadline files. Choose whether they stay or are removed.",
                            "이 저장소에 커밋된 Threadline 파일이 {}개 있어요. 그대로 둘지 지울지 골라 주세요.",
                            tracked.len()
                        )));
                    }
                    let copied = ports.records.copy(repo, RecordMode::Repo)?;
                    ports.records.set_mode(repo, RecordMode::Private)?;
                    let loose: Vec<String> = copied.into_iter().filter(|f| !tracked.contains(f)).collect();
                    ports.records.remove(repo, RecordMode::Repo, &loose)?;
                    if !tracked.is_empty() {
                        ports.vcs.restore_dir(repo, DIR)?;
                        if committed == Some(Committed::Remove) && !ports.vcs.remove_committed(repo, &tracked, "Remove Threadline's record from the repository")? {
                            return Err(AppError::Rejected(t!(
                                "The record now stays on this Mac. The committed files couldn't be removed here (no branch is checked out, or a merge is under way); they were left as committed.",
                                "기록은 이제 이 Mac에만 저장돼요. 커밋된 파일은 지금 지울 수 없어 그대로 뒀어요(체크아웃된 브랜치가 없거나 병합 중)."
                            )));
                        }
                    }
                    ports.vcs.ignore_locally(repo, IGNORE)?;
                }
                RecordMode::Repo => {
                    let copied = ports.records.copy(repo, RecordMode::Private)?;
                    ports.records.set_mode(repo, RecordMode::Repo)?;
                    ports.records.remove(repo, RecordMode::Private, &copied)?;
                    ports.vcs.unignore_locally(repo, IGNORE)?;
                }
            }
        }
        self.forget_doc_index();
        Ok(self.record_view())
    }
}
