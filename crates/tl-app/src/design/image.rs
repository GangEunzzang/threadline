use super::round_dir;
use crate::session::{design_open, prompt, slug, DesignJob, SendOptions};
use crate::{App, AppError, AppResult};
use std::path::{Path, PathBuf};
use tl_core::design::{image_mime, image_name, ImageReady};
use tl_core::{t, EventKind, FeatureId, FeatureView, RunPurpose};

fn not_an_image() -> AppError {
    AppError::Rejected(t!("Pick a PNG, JPEG, WebP or GIF image.", "PNG, JPEG, WebP, GIF 이미지를 골라 주세요."))
}

impl App {
    /// Where the images a feature's designs start from are kept: beside its pasted attachments, outside commits.
    fn image_dir(&self, id: &FeatureId) -> PathBuf {
        self.inner.repo.join(".threadline").join("attachments").join(id.as_str())
    }

    /// Whether the agent this feature's next run uses can rebuild an image, and which installed agents can.
    pub fn design_image_ready(&self, id: &FeatureId) -> AppResult<ImageReady> {
        let feature = self.load(id)?;
        let wanted = self.thread_agent(id, &feature);
        let own = self.agent_driver(wanted.as_deref()).ok();
        let (agent, label, installed, sees) = match &own {
            Some(d) => (d.id().to_string(), d.label().to_string(), d.detect().installed, d.sees_images()),
            None => {
                let id = wanted.unwrap_or_else(|| self.repo_config().ok().flatten().and_then(|c| c.agent).unwrap_or_default());
                (id.clone(), self.agent_label(&id), false, true)
            }
        };
        if installed && sees {
            return Ok(ImageReady::of((&agent, &label, true, true), &[(agent.clone(), label.clone(), true, true)]));
        }
        let all: Vec<(String, String, bool, bool)> = self.inner.ports.agents.all().iter().filter(|d| d.sees_images()).map(|d| (d.id().to_string(), d.label().to_string(), d.detect().installed, true)).collect();
        Ok(ImageReady::of((&agent, &label, installed, sees), &all))
    }

    /// Asks the agent to rebuild an image (a screenshot, a photo of a sketch, an export) as one editable design in the
    /// repository's tokens. The round keeps the image, so the result can be compared with it.
    pub fn design_from_image(&self, id: &FeatureId, image: &str, note: &str, options: SendOptions) -> AppResult<FeatureView> {
        let image = image.trim();
        if image_mime(image).is_none() {
            return Err(not_an_image());
        }
        let mut feature = self.ready_to_run(id)?;
        let driver = self.agent_driver(options.agent.clone().or_else(|| self.thread_agent(id, &feature)).as_deref())?;
        if !driver.sees_images() {
            return Err(AppError::Rejected(t!("{} can't read images. Pick an agent that can for this design.", "{}은(는) 이미지를 읽지 못해요. 이 디자인에는 이미지를 읽는 에이전트를 골라 주세요.", driver.label())));
        }
        let kept = self.inner.ports.designs.keep_image(Path::new(image), &self.image_dir(id), &format!("design-source-{}", self.inner.ports.clock.now_ms()))?;
        let source = kept.to_string_lossy().into_owned();
        if !design_open(&feature) {
            self.record(id, EventKind::DesignReopened)?;
            feature = self.load(id)?;
        }
        let round = feature.design.as_ref().map_or(0, |d| d.rounds.len() as u32) + 1;
        let screen = feature.design.as_ref().map_or_else(|| slug(&feature.title), |d| d.screen.clone());
        let dir = round_dir(&screen, round);
        let note = note.trim().to_string();
        let brief = if note.is_empty() { format!("From {}", image_name(image)) } else { note.clone() };
        let sets = self.design_sets(None);
        let set = options.design_set.clone().filter(|s| sets.sets.iter().any(|x| x.id == *s)).unwrap_or_else(|| self.design_set_of(&feature, &sets));
        let sent = self.record(id, EventKind::DesignRequested { round, screen, brief: brief.clone(), set: Some(set.clone()), source: Some(source.clone()) })?;
        self.record(id, EventKind::MessageSent { text: brief })?;
        let mut options = options;
        if !options.attachments.contains(&source) {
            options.attachments.push(source.clone());
        }
        let (sources, _, drawn_with) = self.design_context(&feature, &mut options, &set);
        let text = prompt::from_image(&feature, &dir, &source, &note, &sources, drawn_with.as_ref());
        let job = DesignJob::Round { round, dir };
        self.follow_build(id, &feature, &job);
        self.launch(id, &feature, sent.seq, text, RunPurpose::Design, Some(job), &options).inspect_err(|_| {
            self.drop_build(id);
            let _ = self.record(id, EventKind::DesignRoundFinished { round, variants: Vec::new() });
        })
    }

    /// An image of this feature as a `data:` URL: one a design round started from, or one waiting among its attachments.
    pub fn design_image(&self, id: &FeatureId, path: &str) -> AppResult<String> {
        let feature = self.load(id)?;
        let a_source = feature.design.as_ref().is_some_and(|d| d.rounds.iter().any(|r| r.source.as_deref() == Some(path)));
        let waiting = !path.contains("..") && Path::new(path).parent().is_some_and(|p| p == self.image_dir(id));
        if !a_source && !waiting {
            return Err(AppError::Rejected(t!("Only this feature's own images can be opened here.", "여기서는 이 기능의 이미지만 열 수 있어요.")));
        }
        Ok(self.inner.ports.designs.image_data(Path::new(path))?)
    }
}
