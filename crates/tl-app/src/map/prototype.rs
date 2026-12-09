use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::prototype::{build, render_html};
use tl_core::{t, Prototype};

impl App {
    /// Every screen's last passing run as clickable frames, grouped by journey.
    pub fn prototype(&self) -> AppResult<Prototype> {
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        Ok(build(&map, |screen| self.settle_runs(screen)))
    }

    /// Writes the prototype as one HTML file with its screenshots inside, and returns where it went.
    pub fn export_prototype(&self, path: &str) -> AppResult<String> {
        let target = Path::new(path.trim());
        if !target.is_absolute() {
            return Err(AppError::Rejected(t!("Choose where to save the file.", "저장할 곳 선택 필요")));
        }
        let proto = self.prototype()?;
        if proto.frames() == 0 {
            return Err(AppError::Rejected(t!(
                "Nothing to export yet. Run a screen's journeys until a run passes with screenshots.",
                "아직 내보낼 화면 없음. 스크린샷을 남기고 통과한 실행 필요."
            )));
        }
        let name = self.repo().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let title = t!("{name} prototype", "{name} 프로토타입");
        let runs = &self.inner.ports.runs;
        let html = render_html(&proto, &title, tl_core::i18n::korean(), |f| runs.file(self.repo(), &f.run, &f.screenshot).ok().filter(|d| d.starts_with("data:image/")));
        runs.export(target, &html)?;
        Ok(target.display().to_string())
    }
}
