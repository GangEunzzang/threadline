use super::round_dir;
use crate::session::{design_open, prompt, DesignJob, SendOptions};
use crate::{App, AppError, AppResult};
use std::path::Path;
use tl_core::design::{clamp_point, pins_block, pins_message, revision_path, Pin, PinAuthor};
use tl_core::{t, DesignView, EventKind, FeatureId, FeatureView, LiveOption, RunPurpose, VariantTarget};

fn closed() -> AppError {
    AppError::Rejected(t!("Design is closed for this feature. It was approved, skipped, or building has started.", "이 기능은 디자인이 닫혔어요. 승인했거나 건너뛰었거나 빌드를 시작했어요."))
}

fn next_pin_id(design: &DesignView) -> String {
    format!("pin-{}", design.pins.len() + 1)
}

impl App {
    /// Revises one option of a round; the new version replaces it and the old one stays in its history.
    pub fn revise_design(&self, id: &FeatureId, target: &VariantTarget, brief: &str, options: SendOptions) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        if !design_open(&feature) {
            return Err(closed());
        }
        let brief = brief.trim().to_string();
        if brief.is_empty() {
            return Err(AppError::Rejected(t!("Say what to change in option {}.", "시안 {}에서 바꿀 점을 적어 주세요.", target.key)));
        }
        let design = feature.design.as_ref().ok_or_else(|| AppError::Rejected(t!("No designs yet.", "아직 디자인 시안이 없어요.")))?;
        let round = design.rounds.iter().find(|r| r.round == target.round);
        let variant = round
            .and_then(|r| r.variants.iter().find(|v| v.key == target.key))
            .cloned()
            .ok_or_else(|| AppError::Rejected(t!("There is no design {} in round {}.", "{}회차에 디자인 시안 {}이(가) 없어요.", target.key, target.round)))?;
        let revision = round.map_or(1, |r| r.versions.iter().filter(|v| v.key == target.key).map(|v| v.revision).max().unwrap_or(1)) + 1;
        let dir = round_dir(&design.screen, target.round);
        let path = revision_path(&dir, &target.key, revision);
        let live = variant.route.clone().map(|route| LiveOption { key: variant.key.clone(), title: variant.title.clone(), route, files: variant.files.clone(), covers: variant.covers.clone() });
        let sent = self.record(id, EventKind::DesignRevisionRequested { round: target.round, key: target.key.clone(), revision, brief: brief.clone() })?;
        self.record(id, EventKind::MessageSent { text: brief.clone() })?;
        let asked = crate::session::with_attachments(&brief, &options.attachments);
        let mut options = options;
        let sets = self.design_sets(None);
        let set = round.and_then(|r| r.set.clone()).filter(|s| sets.sets.iter().any(|x| x.id == *s)).unwrap_or_else(|| self.design_set_of(&feature, &sets));
        let (sources, _, drawn_with) = self.design_context(&feature, &mut options, &set);
        let text = prompt::revision(&feature, &variant, &path, &asked, &sources, drawn_with.as_ref());
        let job = DesignJob::Revision { round: target.round, key: target.key.clone(), revision, path, live };
        self.follow_build(id, &feature, &job);
        self.launch(id, &feature, sent.seq, text, RunPurpose::Design, Some(job), &options).inspect_err(|_| {
            self.drop_build(id);
            let _ = self.record(id, EventKind::DesignRevised { round: target.round, key: target.key.clone(), revision, variant: None });
        })
    }

    pub(crate) fn finish_design(&self, id: &FeatureId, worktree: &Path, job: &DesignJob, said: &str, ok: bool) {
        self.end_build(id);
        let designs = &self.inner.ports.designs;
        let (round, keys) = match job {
            DesignJob::Round { round, dir } => {
                self.render_live_options(id, worktree, dir);
                let variants = designs.variants(worktree, dir);
                let keys: Vec<String> = variants.iter().map(|v| v.key.clone()).collect();
                let _ = self.record(id, EventKind::DesignRoundFinished { round: *round, variants });
                (*round, keys)
            }
            DesignJob::Revision { round, key, revision, path, live } => {
                // A real-page option renders whether or not the agent changed it, so a failed run produces no new version.
                if let (true, Some(option)) = (ok, live) {
                    self.render_live_option(id, worktree, path, option);
                }
                let variant = if ok { designs.variant_at(worktree, path, key).map(Box::new) } else { None };
                let _ = self.record(id, EventKind::DesignRevised { round: *round, key: key.clone(), revision: *revision, variant });
                (*round, vec![key.clone()])
            }
        };
        let Some(pins) = pins_block(said) else { return };
        let Ok(feature) = self.load(id) else { return };
        let Some(mut design) = feature.design else { return };
        for p in pins {
            let key = match (&p.key, keys.as_slice()) {
                (Some(k), _) if keys.contains(k) => k.clone(),
                (None, [only]) => only.clone(),
                _ => continue,
            };
            let (x, y) = clamp_point(p.x, p.y);
            let pin = Pin { id: next_pin_id(&design), round, key, x, y, text: p.text.trim().to_string(), by: PinAuthor::Agent };
            if let Ok(e) = self.record(id, EventKind::PinAdded { pin: pin.clone() }) {
                design.pins.push(tl_core::PinView { id: pin.id, round, key: pin.key, x, y, text: pin.text, by: pin.by, resolved: false, sent: false, at_ms: e.at_ms });
            }
        }
    }

    pub fn add_pin(&self, id: &FeatureId, target: &VariantTarget, x: u32, y: u32, text: &str) -> AppResult<FeatureView> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::Rejected(t!("Write a comment for the pin first.", "먼저 핀에 남길 말을 적어 주세요.")));
        }
        let feature = self.load(id)?;
        let design = feature.design.as_ref().ok_or_else(|| AppError::Rejected(t!("No designs yet.", "아직 디자인 시안이 없어요.")))?;
        let exists = design.rounds.iter().find(|r| r.round == target.round).is_some_and(|r| r.variants.iter().any(|v| v.key == target.key));
        if !exists {
            return Err(AppError::Rejected(t!("There is no design {} in round {}.", "{}회차에 디자인 시안 {}이(가) 없어요.", target.key, target.round)));
        }
        let (x, y) = clamp_point(x as f64, y as f64);
        let pin = Pin { id: next_pin_id(design), round: target.round, key: target.key.clone(), x, y, text: text.to_string(), by: PinAuthor::Person };
        self.record(id, EventKind::PinAdded { pin })?;
        self.load(id)
    }

    pub fn resolve_pin(&self, id: &FeatureId, pin: &str) -> AppResult<FeatureView> {
        let feature = self.load(id)?;
        let found = feature.design.as_ref().and_then(|d| d.pins.iter().find(|p| p.id == pin));
        match found {
            Some(p) if !p.resolved => {
                self.record(id, EventKind::PinResolved { id: pin.into() })?;
                self.load(id)
            }
            Some(_) => Ok(feature),
            None => Err(AppError::Rejected(t!("That pin was not found.", "그 핀을 찾지 못했어요."))),
        }
    }

    /// Unresolved pins not sent yet go to the agent in one message: one option revises it, several start a new round.
    pub fn send_pins(&self, id: &FeatureId, options: SendOptions) -> AppResult<FeatureView> {
        let feature = self.ready_to_run(id)?;
        if !design_open(&feature) {
            return Err(closed());
        }
        let design = feature.design.as_ref().ok_or_else(|| AppError::Rejected(t!("No designs yet.", "아직 디자인 시안이 없어요.")))?;
        let latest = design.rounds.iter().rev().find(|r| !r.variants.is_empty()).map(|r| r.round);
        let open: Vec<Pin> = design
            .pins
            .iter()
            .filter(|p| !p.resolved && !p.sent && Some(p.round) == latest)
            .map(|p| Pin { id: p.id.clone(), round: p.round, key: p.key.clone(), x: p.x, y: p.y, text: p.text.clone(), by: p.by })
            .collect();
        let Some(round) = latest.filter(|_| !open.is_empty()) else {
            return Err(AppError::Rejected(t!("There are no open pins on the latest designs.", "최신 시안에 남은 핀이 없어요.")));
        };
        let titles: Vec<(String, String)> = design.rounds.iter().find(|r| r.round == round).map(|r| r.variants.iter().map(|v| (v.key.clone(), v.title.clone())).collect()).unwrap_or_default();
        let message = pins_message(&open, &titles);
        let mut keys: Vec<&str> = open.iter().map(|p| p.key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        let ids = open.iter().map(|p| p.id.clone()).collect();
        match keys.as_slice() {
            [only] => self.revise_design(id, &VariantTarget { round, key: (*only).to_string() }, &message, options)?,
            _ => self.request_design(id, &message, options)?,
        };
        self.record(id, EventKind::PinsSent { ids })?;
        self.load(id)
    }
}
