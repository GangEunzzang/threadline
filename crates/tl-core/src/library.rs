use crate::feature::FeatureView;
use crate::ids::FeatureId;
use crate::stage::{StageId, StageStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ScreenStatus {
    InDesign,
    ReadyToBuild,
    Building,
    Live,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreenVersion {
    pub feature: FeatureId,
    pub feature_title: String,
    pub round: u32,
    pub title: String,
    pub path: String,
    pub approved: bool,
    pub options: usize,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreenView {
    pub screen: String,
    pub title: String,
    pub status: ScreenStatus,
    pub latest: ScreenVersion,
    pub versions: Vec<ScreenVersion>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Capture {
    pub url: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub png_base64: String,
    /// Where the screenshot is on disk, so it can be attached to a message.
    pub path: String,
}

fn status_of(f: &FeatureView) -> ScreenStatus {
    let stage = |id: StageId| f.stages.iter().find(|s| s.id == id).map(|s| s.status);
    let approved = f.design.as_ref().is_some_and(|d| d.approved.is_some());
    if stage(StageId::Ship) == Some(StageStatus::Done) {
        ScreenStatus::Live
    } else if approved && f.build_started {
        ScreenStatus::Building
    } else if approved {
        ScreenStatus::ReadyToBuild
    } else {
        ScreenStatus::InDesign
    }
}

/// Every designed screen in the repository, newest change first, from all features' threads.
pub fn library(features: &[FeatureView]) -> Vec<ScreenView> {
    let mut screens: BTreeMap<String, Vec<(ScreenVersion, ScreenStatus)>> = BTreeMap::new();
    for f in features {
        let Some(design) = &f.design else { continue };
        let status = status_of(f);
        for round in design.rounds.iter().filter(|r| !r.variants.is_empty()) {
            let approved = design.approved.as_ref().filter(|a| round.variants.contains(a));
            let shown = approved.unwrap_or(&round.variants[0]);
            let version = ScreenVersion {
                feature: f.id.clone(),
                feature_title: f.title.clone(),
                round: round.round,
                title: shown.title.clone(),
                path: shown.path.clone(),
                approved: approved.is_some(),
                options: round.variants.len(),
                at_ms: round.at_ms,
            };
            screens.entry(design.screen.clone()).or_default().push((version, status));
        }
    }
    let mut out: Vec<ScreenView> = screens
        .into_iter()
        .filter_map(|(screen, mut versions)| {
            versions.sort_by_key(|(v, _)| std::cmp::Reverse(v.at_ms));
            let (latest, status) = versions.first().cloned()?;
            Some(ScreenView {
                screen,
                title: latest.feature_title.clone(),
                status,
                latest,
                versions: versions.into_iter().map(|(v, _)| v).collect(),
            })
        })
        .collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.latest.at_ms));
    out
}
