use crate::workspace::{answers, replies};
use crate::{App, AppError, AppResult};
use std::time::{Duration, Instant};
use tl_core::map::{all_one_page, MapScreen, PhotoPhase, PhotosView};
use tl_core::ports::Photographed;
use tl_core::ready::{checkout_of, holder_title};
use tl_core::setup::Preview;
use tl_core::t;
use tl_core::test_account::is_sign_in_page;

const POLL: Duration = Duration::from_millis(300);
const START_LIMIT: Duration = Duration::from_secs(180);
/// A dev server builds its first page before it says anything.
const REPLY_LIMIT: Duration = Duration::from_secs(90);

fn silent(url: &str) -> String {
    t!("The server at {url} takes connections but never answers, so it is probably stuck. Stop it, then take the photos again.", "{url} 서버가 켜져 있지만 응답하지 않아요. 멈춘 것 같으니 그 서버를 끈 뒤 다시 찍어 주세요.")
}

#[derive(Default)]
pub(crate) struct Photos {
    pub view: Option<PhotosView>,
    stop: bool,
}

fn port_of(url: &str) -> Option<u16> {
    let host = url.split("://").nth(1)?.split('/').next()?;
    host.rsplit_once(':').map_or(Some(if url.starts_with("https") { 443 } else { 80 }), |(_, p)| p.parse().ok())
}

impl App {
    fn photo_app(&self) -> Option<Preview> {
        self.inner.ports.config.read(self.repo()).ok().flatten()?.preview.filter(|p| !p.command.trim().is_empty() && p.url.starts_with("http"))
    }

    pub(super) fn can_photo(&self) -> bool {
        self.photo_app().is_some()
    }

    pub(super) fn photos_view(&self) -> Option<PhotosView> {
        self.inner.photos.lock().ok()?.view.clone()
    }

    fn photo_key(&self) -> String {
        format!("{}#photos", self.repo().display())
    }

    fn update_photos(&self, change: impl FnOnce(&mut PhotosView)) {
        if let Ok(mut p) = self.inner.photos.lock()
            && let Some(v) = p.view.as_mut()
        {
            change(v);
        }
    }

    fn sign_in_needed(&self, why: String) -> PhotoPhase {
        self.update_photos(|v| v.error = Some(why));
        PhotoPhase::SignIn
    }

    fn photos_stopped(&self) -> bool {
        self.inner.photos.lock().map_or(true, |p| p.stop)
    }

    /// Starts the web app when it isn't running and photographs every screen of the map that has a page of its own, or one screen.
    pub fn take_photos(&self, screen: Option<&str>) -> AppResult<PhotosView> {
        let app = self.photo_app().ok_or_else(|| AppError::Rejected(t!("Add the command and address that start your web app in Repository setup first.", "먼저 저장소 설정에 웹을 켜는 명령과 주소를 넣어 주세요.")))?;
        let map = self.inner.ports.maps.read(self.repo())?.unwrap_or_default();
        let screens: Vec<MapScreen> = map.areas.into_iter().flat_map(|a| a.screens).filter(|s| screen.is_none_or(|id| s.id == id) && s.page().is_some()).collect();
        if screens.is_empty() {
            return Err(AppError::Rejected(t!("No screen here has an address that opens on its own.", "주소만으로 열 수 있는 화면이 없어요.")));
        }
        let view = PhotosView { phase: PhotoPhase::Starting, done: 0, total: screens.len() as u32, current: None, error: None, missed: Vec::new() };
        {
            let Ok(mut p) = self.inner.photos.lock() else { return Ok(view) };
            if let Some(v) = p.view.as_ref().filter(|v| v.going()) {
                return Ok(v.clone());
            }
            p.view = Some(view.clone());
            p.stop = false;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let result = me.photo_round(&app, &screens);
            me.inner.ports.captures.end_photos();
            me.inner.ports.processes.stop(&me.photo_key());
            me.update_photos(|v| {
                v.current = None;
                match result {
                    Ok(phase) => v.phase = phase,
                    Err(e) => {
                        v.phase = PhotoPhase::Failed;
                        v.error = Some(e);
                    }
                }
            });
        });
        Ok(view)
    }

    fn photo_round(&self, app: &Preview, screens: &[MapScreen]) -> Result<PhotoPhase, String> {
        let captures = &self.inner.ports.captures;
        captures.end_sign_in();
        self.start_for_photos(app)?;
        let base = app.url.trim_end_matches('/');
        let mut looks: Vec<(u64, &str)> = Vec::new();
        let mut account = match self.test_account() {
            Ok(a) => a,
            Err(e) => return Ok(self.sign_in_needed(e)),
        };
        let no_account = account.is_none();
        let (mut walled, mut opened) = (0, 0);
        // Once signed in, a sign-in page usually leads away, so it goes first.
        let mut screens: Vec<&MapScreen> = screens.iter().collect();
        screens.sort_by_key(|s| !s.page().is_some_and(is_sign_in_page));
        for s in screens {
            if self.photos_stopped() {
                return Ok(PhotoPhase::Done);
            }
            self.update_photos(|v| {
                v.phase = PhotoPhase::Taking;
                v.current = Some(s.name.clone());
            });
            let url = format!("{base}{}", s.page().unwrap_or("/"));
            let mut shot = captures.photograph(self.repo(), &s.id, &url);
            let form = |p: &Photographed| p.asks_password && (p.led_to.is_some() || !s.page().is_some_and(is_sign_in_page));
            // Taken, so the account is sent once: repeated wrong tries can lock it.
            if shot.as_ref().is_ok_and(form)
                && let Some(account) = account.take()
            {
                if let Err(e) = captures.sign_in_with(&url, &account) {
                    captures.forget_photo(self.repo(), &s.id);
                    return Ok(self.sign_in_needed(e.to_string()));
                }
                shot = captures.photograph(self.repo(), &s.id, &url);
                if shot.as_ref().is_ok_and(form) {
                    captures.forget_photo(self.repo(), &s.id);
                    return Ok(self.sign_in_needed(t!("The test account went through, but the app asked to sign in again.", "테스트 계정을 넣었지만 앱이 다시 로그인을 요청했어요.")));
                }
            }
            if shot.as_ref().is_ok_and(form) {
                walled += 1;
                captures.forget_photo(self.repo(), &s.id);
            } else if !s.page().is_some_and(is_sign_in_page) {
                opened += 1;
            }
            self.update_photos(|v| {
                v.done += 1;
                if shot.as_ref().map_or(true, |s| s.led_to.is_some() || form(s)) {
                    v.missed.push(s.name.clone());
                }
            });
            match shot {
                Ok(p) => looks.push((p.look, &s.id)),
                Err(e) if looks.is_empty() => return Err(e.to_string()),
                Err(_) if answers(&app.url) && !replies(&app.url, REPLY_LIMIT / 3, || self.photos_stopped()) && !self.photos_stopped() => return Err(silent(&app.url)),
                Err(_) => {}
            }
            if no_account && walled >= 2 && opened == 0 {
                return Ok(PhotoPhase::SignIn);
            }
            if all_one_page(&looks.iter().map(|l| l.0).collect::<Vec<_>>()) {
                for (_, id) in &looks {
                    captures.forget_photo(self.repo(), id);
                }
                return Ok(PhotoPhase::SignIn);
            }
        }
        Ok(if no_account && walled > 0 { PhotoPhase::SignIn } else { PhotoPhase::Done })
    }

    fn start_for_photos(&self, app: &Preview) -> Result<(), String> {
        let ports = &self.inner.ports;
        if answers(&app.url) {
            let top = self.repo().to_string_lossy().into_owned();
            let other = port_of(&app.url).and_then(|p| ports.probes.port_holder(p).map(|h| (h, p))).filter(|(h, _)| h.dir.as_ref().is_some_and(|d| !checkout_of(d, &top)));
            return match other {
                Some((h, port)) => Err(t!("{}. Stop it, then take the photos again.", "{}. 그걸 끈 뒤 다시 찍어 주세요.", holder_title(&h, port, &std::env::var("HOME").unwrap_or_default()))),
                None if replies(&app.url, REPLY_LIMIT, || self.photos_stopped()) || self.photos_stopped() => Ok(()),
                None => Err(silent(&app.url)),
            };
        }
        let env = self.run_env(None, self.repo()).map_err(|e| e.to_string())?;
        let key = self.photo_key();
        ports.processes.start_with(&key, self.repo(), &app.command, &env).map_err(|e| e.to_string())?;
        let begun = Instant::now();
        while !answers(&app.url) {
            if self.photos_stopped() {
                return Ok(());
            }
            let process = ports.processes.view(&key);
            if process.as_ref().is_none_or(|p| !p.running) || begun.elapsed() > START_LIMIT {
                let said = process.map(|p| super::ready::last_lines(&super::tail(&p.output), 6)).unwrap_or_default();
                return Err(t!("`{}` didn’t open {}.\n{said}", "`{}` 명령으로 {} 주소가 열리지 않았어요.\n{said}", app.command, app.url));
            }
            std::thread::sleep(POLL);
        }
        Ok(())
    }

    pub fn stop_photos(&self) -> Option<PhotosView> {
        let mut p = self.inner.photos.lock().ok()?;
        if p.view.as_ref().is_some_and(PhotosView::going) {
            p.stop = true;
        } else {
            p.view = None;
        }
        p.view.clone()
    }

    /// A screen's photo as a data address.
    pub fn screen_photo(&self, screen: &str, full: bool) -> Option<String> {
        use base64::Engine;
        self.inner.ports.captures.photo(self.repo(), screen, full).map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
    }

    /// Opens the browser the photos use at the web app, so the person signs in once. The app keeps running until the photos are taken again.
    pub fn sign_in_for_photos(&self) -> AppResult<()> {
        let app = self.photo_app().ok_or_else(|| AppError::Rejected(t!("Add the command and address that start your web app in Repository setup first.", "먼저 저장소 설정에 웹을 켜는 명령과 주소를 넣어 주세요.")))?;
        if let Ok(mut p) = self.inner.photos.lock() {
            p.stop = false;
        }
        self.start_for_photos(&app).map_err(AppError::Rejected)?;
        Ok(self.inner.ports.captures.sign_in(&app.url)?)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_port_of_an_address() {
        assert_eq!(super::port_of("http://localhost:3000/app"), Some(3000));
        assert_eq!(super::port_of("https://shop.test"), Some(443));
    }
}
