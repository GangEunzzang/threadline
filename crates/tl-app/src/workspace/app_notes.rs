use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use tl_core::app_notes::{compose, resolve_source, AppNote, AppNotes, AppNotesView, AppNoteDraft};
use tl_core::{t, FeatureId};

fn key(id: &FeatureId) -> String {
    format!("app-notes:{}", id.as_str())
}

fn view(notes: AppNotes) -> AppNotesView {
    let unsent = notes.unsent().len() as u32;
    AppNotesView { notes: notes.notes, unsent }
}

impl App {
    fn stored_app_notes(&self, id: &FeatureId) -> AppNotes {
        self.inner.ports.store.local(&key(id)).ok().flatten().map(|text| AppNotes::from_json(&text)).unwrap_or_default()
    }

    fn keep_app_notes(&self, id: &FeatureId, notes: &AppNotes) -> AppResult<()> {
        Ok(self.inner.ports.store.set_local(&key(id), &notes.to_json())?)
    }

    fn no_note(n: u32) -> AppError {
        AppError::Rejected(t!("There is no note {n}.", "{n}번 메모가 없어요."))
    }

    /// The notes pinned to the feature's running app, oldest first.
    pub fn app_notes(&self, id: &FeatureId) -> AppResult<AppNotesView> {
        self.load(id)?;
        Ok(view(self.stored_app_notes(id)))
    }

    /// Pins a note to an element. The page's hint about its source becomes a file of the feature's folder, or nothing.
    pub fn add_app_note(&self, id: &FeatureId, draft: AppNoteDraft) -> AppResult<AppNotesView> {
        let dir = self.feature_dir(id)?;
        let mut notes = self.stored_app_notes(id);
        let mut anchor = draft.anchor;
        anchor.source = anchor.source.take().and_then(|raw| {
            let files = self.inner.ports.files.index(&dir).ok()?;
            resolve_source(&raw, &files, &dir.to_string_lossy())
        });
        let now = self.inner.ports.clock.now_ms();
        let number = notes.add(&draft.text, anchor, draft.surface, None, now).ok_or_else(|| AppError::Rejected(t!("Write the note first.", "먼저 메모를 적어 주세요.")))?;
        if let Some(png) = draft.png_base64.filter(|p| !p.is_empty()) {
            let out = self.repo().join(".threadline").join("picks").join(id.as_str()).join(format!("note-{number}-{now}.png"));
            if self.inner.ports.captures.write_png(&out, &png).is_ok()
                && let Some(n) = notes.notes.iter_mut().find(|n| n.id == number)
            {
                n.shot = Some(out.to_string_lossy().into_owned());
            }
        }
        self.keep_app_notes(id, &notes)?;
        Ok(view(notes))
    }

    pub fn resolve_app_note(&self, id: &FeatureId, note: u32, resolved: bool) -> AppResult<AppNotesView> {
        self.load(id)?;
        let mut notes = self.stored_app_notes(id);
        if !notes.set_resolved(note, resolved, self.inner.ports.clock.now_ms()) {
            return Err(Self::no_note(note));
        }
        self.keep_app_notes(id, &notes)?;
        Ok(view(notes))
    }

    pub fn remove_app_note(&self, id: &FeatureId, note: u32) -> AppResult<AppNotesView> {
        self.load(id)?;
        let mut notes = self.stored_app_notes(id);
        notes.remove(note).ok_or_else(|| Self::no_note(note))?;
        self.keep_app_notes(id, &notes)?;
        Ok(view(notes))
    }

    /// Sends the open notes (or the named ones) to the feature's agent as one message.
    pub fn send_app_notes(&self, id: &FeatureId, only: Option<&[u32]>) -> AppResult<AppNotesView> {
        let mut notes = self.stored_app_notes(id);
        let (text, ids) = {
            let list = notes.to_send(only);
            if list.is_empty() {
                return Err(AppError::Rejected(t!("There are no notes to send.", "보낼 메모가 없어요.")));
            }
            (compose(&list), list.iter().map(|n| n.id).collect::<Vec<_>>())
        };
        let options = SendOptions { allow_commands: true, ..SendOptions::default() };
        self.send_message(id, &text, options)?;
        notes.mark_sent(&ids, self.inner.ports.clock.now_ms());
        self.keep_app_notes(id, &notes)?;
        Ok(view(notes))
    }

    /// A note's picture as a data URL.
    pub fn app_note_shot(&self, id: &FeatureId, note: u32) -> AppResult<Option<String>> {
        let notes = self.stored_app_notes(id);
        let Some(shot) = notes.notes.iter().find(|n| n.id == note).and_then(|n| n.shot.clone()) else { return Ok(None) };
        let Ok(relative) = std::path::Path::new(&shot).strip_prefix(self.repo()) else { return Ok(None) };
        Ok(self.inner.ports.files.read(self.repo(), &relative.to_string_lossy()).ok().and_then(|c| c.body))
    }

    /// Notes that are still open, for pinning on the page.
    pub fn open_app_notes(&self, id: &FeatureId) -> Vec<AppNote> {
        self.stored_app_notes(id).notes.into_iter().filter(|n| n.resolved_ms.is_none()).collect()
    }
}
