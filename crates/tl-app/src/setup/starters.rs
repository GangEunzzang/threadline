use crate::{App, AppError, AppResult};
use tl_core::starter::starters;
use tl_core::{t, Starter, StarterKind, StarterWritten};

impl App {
    /// Journey commands for each stack, with the ones this repository builds for first.
    pub fn starters(&self) -> AppResult<Vec<Starter>> {
        let ports = &self.inner.ports;
        let repo = self.repo();
        let config = self.repo_config()?.unwrap_or_default();
        let preview = config.preview.clone().or_else(|| ports.project.preview(repo));
        let hints = ports.project.stacks(repo, &config.scope());
        let mut all = starters(&hints, preview.as_ref());
        for s in &mut all {
            self.place_starter(s);
            s.exists = ports.project.has_file(repo, &s.path);
        }
        Ok(all)
    }

    /// While the record is kept on this Mac a starter lives outside the repository: its command names the file where it is, and the script looks for its flows there.
    fn place_starter(&self, s: &mut Starter) {
        if !self.record_private() {
            return;
        }
        let file = self.inner.ports.records.path(self.repo(), &s.path).to_string_lossy().into_owned();
        let dir = self.inner.ports.records.path(self.repo(), "threadline/journeys").to_string_lossy().into_owned();
        if file.contains(['"', '$', '`', '\\']) {
            return;
        }
        let runner = s.command.split(' ').next().unwrap_or("bash").to_string();
        s.command = format!("{runner} \"{file}\"");
        s.body = s.body.replace("$PWD/threadline/journeys", &dir);
    }

    /// Writes a starter into the repository. It never replaces a file; with `use_on_map`, journeys without a command get its command.
    pub fn write_starter(&self, kind: StarterKind, use_on_map: bool) -> AppResult<StarterWritten> {
        let ports = &self.inner.ports;
        let s = self.starters()?.into_iter().find(|s| s.kind == kind).ok_or_else(|| AppError::Rejected(t!("No such starter.", "없는 시작 명령")))?;
        if s.exists {
            return Err(AppError::Rejected(t!("{} is already in the repository. Nothing was changed.", "{} 파일이 이미 있음. 바꾼 것 없음.", s.path)));
        }
        ports.project.write_file(self.repo(), &s.path, &s.body, !s.path.ends_with(".mjs"))?;
        let mut journeys = 0;
        if use_on_map && let Some(mut map) = ports.maps.read(self.repo())? {
            for j in map.areas.iter_mut().flat_map(|a| a.screens.iter_mut()).flat_map(|s| s.journeys.iter_mut()) {
                if j.command.as_deref().is_none_or(|c| c.trim().is_empty()) {
                    j.command = Some(s.command.clone());
                    journeys += 1;
                }
            }
            if journeys > 0 {
                ports.maps.write(self.repo(), &map)?;
            }
        }
        Ok(StarterWritten { path: s.path, command: s.command, journeys })
    }
}
