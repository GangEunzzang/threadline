use crate::session::DesignJob;
use crate::{App, AppError, AppResult};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tl_core::timeline::{timeline_path, BuildFile, BuildView, Recorder, Timeline};
use tl_core::{t, FeatureId};

const EVERY: Duration = Duration::from_millis(100);
const LONGEST: Duration = Duration::from_secs(3 * 60 * 60);

enum Watch {
    Dir(String),
    File(String),
}

#[derive(Default)]
struct Track {
    recorder: Recorder,
    /// What the file looked like from outside when it was last read, and the build's stamp when its text last changed.
    seen: u64,
    changed: u64,
}

#[derive(Default)]
struct Files {
    by_path: BTreeMap<String, Track>,
    stamp: u64,
}

/// Follows the option files of one design run from when it starts, so their timelines exist whether or not anyone watches.
pub(crate) struct DesignBuild {
    worktree: PathBuf,
    watch: Watch,
    started: Instant,
    files: Mutex<Files>,
    stop: AtomicBool,
}

fn key_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split('.').next().unwrap_or(name).to_string()
}

impl DesignBuild {
    /// Reads the files that changed since the last look. `all` reads every file, for the last look of a run.
    fn sample(&self, app: &App, all: bool) {
        let designs = &app.inner.ports.designs;
        let listed = match &self.watch {
            Watch::Dir(dir) => designs.drafts(&self.worktree, dir),
            Watch::File(path) => vec![(path.clone(), 0)],
        };
        let known: Vec<(String, u64)> = match self.files.lock() {
            Ok(files) => listed.into_iter().filter(|(path, seen)| all || *seen == 0 || files.by_path.get(path).is_none_or(|t| t.seen != *seen)).collect(),
            Err(_) => return,
        };
        let read: Vec<(String, u64, String)> = known.into_iter().filter_map(|(path, seen)| designs.draft(&self.worktree, &path).map(|text| (path, seen, text))).collect();
        let at = self.started.elapsed().as_millis().min(u32::MAX as u128) as u32;
        let Ok(mut files) = self.files.lock() else { return };
        let next = files.stamp + 1;
        let mut changed = false;
        for (path, seen, text) in read {
            let track = files.by_path.entry(path).or_default();
            track.seen = seen;
            if track.recorder.note(at, &text) {
                track.changed = next;
                changed = true;
            }
        }
        if changed {
            files.stamp = next;
        }
    }

    /// The files that changed after `since`; every file when nothing is known yet.
    fn view(&self, since: Option<u64>) -> BuildView {
        let Ok(files) = self.files.lock() else { return BuildView { running: true, stamp: 0, files: None } };
        let list = (since != Some(files.stamp)).then(|| {
            files
                .by_path
                .iter()
                .filter(|(_, t)| since.is_none_or(|s| t.changed > s || s > files.stamp))
                .map(|(path, t)| BuildFile { key: key_of(path), path: path.clone(), html: t.recorder.text().to_string() })
                .collect()
        });
        BuildView { running: true, stamp: files.stamp, files: list }
    }
}

impl App {
    /// Starts following a design run's files. Call it before the agent starts, so the first bytes are seen.
    pub(crate) fn begin_build(&self, id: &FeatureId, worktree: &Path, job: &DesignJob) {
        let watch = match job {
            DesignJob::Round { dir, .. } => Watch::Dir(dir.clone()),
            DesignJob::Revision { path, .. } => Watch::File(path.clone()),
        };
        let build = Arc::new(DesignBuild { worktree: worktree.to_path_buf(), watch, started: Instant::now(), files: Mutex::default(), stop: AtomicBool::new(false) });
        if let Ok(mut builds) = self.inner.builds.lock()
            && let Some(old) = builds.insert(id.clone(), build.clone())
        {
            old.stop.store(true, Ordering::Relaxed);
        }
        let app = self.clone();
        std::thread::spawn(move || {
            while !build.stop.load(Ordering::Relaxed) && build.started.elapsed() < LONGEST {
                build.sample(&app, false);
                std::thread::sleep(EVERY);
            }
        });
    }

    /// The run never started: nothing to follow.
    pub(crate) fn drop_build(&self, id: &FeatureId) {
        if let Some(build) = self.inner.builds.lock().ok().and_then(|mut b| b.remove(id)) {
            build.stop.store(true, Ordering::Relaxed);
        }
    }

    /// The run ended: looks one last time and writes each file's timeline beside it.
    pub(crate) fn end_build(&self, id: &FeatureId) {
        let Some(build) = self.inner.builds.lock().ok().and_then(|mut b| b.remove(id)) else { return };
        build.stop.store(true, Ordering::Relaxed);
        build.sample(self, true);
        let Ok(mut files) = build.files.lock() else { return };
        for (path, track) in std::mem::take(&mut files.by_path) {
            if track.recorder.is_empty() {
                continue;
            }
            let _ = self.inner.ports.designs.write(&build.worktree, &timeline_path(&path), &track.recorder.finish().to_json());
        }
    }

    /// The option files of the design run in progress, as far as the agent has written them.
    pub fn design_build(&self, id: &FeatureId, since: Option<u64>) -> BuildView {
        match self.inner.builds.lock().ok().and_then(|b| b.get(id).cloned()) {
            Some(build) => build.view(since),
            None => BuildView { running: false, stamp: 0, files: None },
        }
    }

    /// How the design file at `path` was built, when that was recorded.
    pub fn design_timeline(&self, id: &FeatureId, path: &str) -> AppResult<Option<Timeline>> {
        let feature = self.load(id)?;
        if !path.starts_with("threadline/designs/") || path.contains("..") || !path.ends_with(".html") {
            return Err(AppError::Rejected(t!("Only design files can be opened here.", "여기서는 디자인 파일만 열 수 있어요.")));
        }
        let text = self.inner.ports.designs.read(&self.worktree_path(id, &feature), &timeline_path(path)).ok();
        Ok(text.as_deref().and_then(Timeline::from_json))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_option_is_named_by_its_file() {
        assert_eq!(key_of("threadline/designs/cart/v1/A.html"), "A");
        assert_eq!(key_of("threadline/designs/cart/v1/B.r3.html"), "B");
    }
}
