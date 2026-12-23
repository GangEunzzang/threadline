use crate::App;
use std::path::Path;
use std::time::{Duration, Instant};
use tl_core::{t, FeatureId};

const START_WAIT: Duration = Duration::from_secs(240);

impl App {
    /// Real-page options render in the running app; each is screenshotted into its option file.
    pub(crate) fn render_live_options(&self, id: &FeatureId, worktree: &Path, dir: &str) {
        let designs = &self.inner.ports.designs;
        let options = designs.live_options(worktree, dir);
        if options.is_empty() {
            return;
        }
        let base = match self.ensure_preview(id) {
            Ok(url) => url,
            Err(note) => {
                for o in &options {
                    let _ = designs.save_live(worktree, &format!("{dir}/{}.html", o.key), o, None, &note);
                }
                return;
            }
        };
        let shots = worktree.join(dir);
        for (i, o) in options.iter().enumerate() {
            let url = format!("{}/{}", base.trim_end_matches('/'), o.route.trim_start_matches('/'));
            let png = shots.join(format!("{}.png", o.key));
            if i == 0 {
                let _ = self.inner.ports.captures.capture_to(&url, &png);
            }
            match self.inner.ports.captures.capture_to(&url, &png) {
                Ok(()) => {
                    let _ = designs.save_live(worktree, &format!("{dir}/{}.html", o.key), o, Some(&png), "");
                }
                Err(e) => {
                    let _ = designs.save_live(worktree, &format!("{dir}/{}.html", o.key), o, None, &t!("Couldn't capture {url}: {e}", "{url}을(를) 캡처하지 못했어요: {e}"));
                }
            }
        }
    }

    /// Screenshots one real-page option again, after a revision, into the HTML file at `path`.
    pub(crate) fn render_live_option(&self, id: &FeatureId, worktree: &Path, path: &str, option: &tl_core::LiveOption) {
        let designs = &self.inner.ports.designs;
        let base = match self.ensure_preview(id) {
            Ok(url) => url,
            Err(note) => {
                let _ = designs.save_live(worktree, path, option, None, &note);
                return;
            }
        };
        let url = format!("{}/{}", base.trim_end_matches('/'), option.route.trim_start_matches('/'));
        let png = worktree.join(format!("{}.png", path.trim_end_matches(".html")));
        match self.inner.ports.captures.capture_to(&url, &png) {
            Ok(()) => {
                let _ = designs.save_live(worktree, path, option, Some(&png), "");
            }
            Err(e) => {
                let _ = designs.save_live(worktree, path, option, None, &t!("Couldn't capture {url}: {e}", "{url}을(를) 캡처하지 못했어요: {e}"));
            }
        }
    }

    fn ensure_preview(&self, id: &FeatureId) -> Result<String, String> {
        let view = self.preview(id).map_err(|e| e.to_string())?;
        if !view.configured {
            return Err(t!("Add a preview command in Repository setup to see real-page options.", "실제 화면 시안을 보려면 저장소 설정에 미리보기 명령을 추가해 주세요."));
        }
        if !view.process.as_ref().is_some_and(|p| p.running) {
            if crate::workspace::answers(&view.url) {
                return Err(t!(
                    "Something else is already running at {}. Stop it so Threadline can run this feature's app there.",
                    "{}에서 다른 앱이 이미 실행 중이에요. 그걸 멈춰야 이 기능의 앱을 거기서 띄울 수 있어요.",
                    view.url
                ));
            }
            self.start_preview(id).map_err(|e| e.to_string())?;
        }
        let started = Instant::now();
        while !crate::workspace::answers(&view.url) {
            if let Some(p) = self.preview(id).ok().and_then(|v| v.process).filter(|p| !p.running) {
                let tail: String = p.output.lines().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
                return Err(t!("The app stopped before it was ready: {tail}", "앱이 준비되기 전에 멈췄어요: {tail}"));
            }
            if started.elapsed() > START_WAIT {
                return Err(t!("The app didn't answer at {} in time.", "앱이 {}에서 제시간에 응답하지 않았어요.", view.url));
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        Ok(view.url)
    }
}
