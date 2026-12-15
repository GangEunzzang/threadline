use crate::evidence::{pair_steps, EvidenceStep, MapRun, Pixels, PIXEL_TOLERANCE, SCREEN_CHANGED};
use serde::{Deserialize, Serialize};

/// An area of a screenshot that changed, in fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Region {
    pub const ALL: Region = Region { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
}

/// How two screenshots differ: the share of changed pixels and where.
#[derive(Clone, Debug, PartialEq)]
pub struct PixelDiff {
    pub share: f32,
    pub regions: Vec<Region>,
}

/// Regions past this many are folded into one box around them all.
const MAX_REGIONS: usize = 6;

/// Compares two screenshots pixel by pixel, ignoring compression noise, and boxes the changed areas on a coarse grid.
pub fn diff_pixels(a: &Pixels, b: &Pixels) -> PixelDiff {
    let (w, h) = (a.width as usize, a.height as usize);
    let n = w * h;
    if a.width != b.width || a.height != b.height || n == 0 || a.rgba.len() != n * 4 || b.rgba.len() != n * 4 {
        return PixelDiff { share: 1.0, regions: vec![Region::ALL] };
    }
    let cell = (w.max(h) / 48).max(8);
    let (cols, rows) = (w.div_ceil(cell), h.div_ceil(cell));
    let mut grid = vec![false; cols * rows];
    let mut changed = 0usize;
    for (i, (p, q)) in a.rgba.as_chunks::<4>().0.iter().zip(b.rgba.as_chunks::<4>().0).enumerate() {
        if p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > PIXEL_TOLERANCE) {
            changed += 1;
            grid[(i / w / cell) * cols + (i % w) / cell] = true;
        }
    }
    let boxes = merge(components(&grid, cols, rows));
    let to_region = |(c0, r0, c1, r1): (usize, usize, usize, usize)| {
        let (x0, y0) = (c0 * cell, r0 * cell);
        let (x1, y1) = (((c1 + 1) * cell).min(w), ((r1 + 1) * cell).min(h));
        Region { x: x0 as f32 / w as f32, y: y0 as f32 / h as f32, w: (x1 - x0) as f32 / w as f32, h: (y1 - y0) as f32 / h as f32 }
    };
    PixelDiff { share: changed as f32 / n as f32, regions: boxes.into_iter().map(to_region).collect() }
}

type Cells = (usize, usize, usize, usize);

/// Bounding boxes, in cells, of the groups of changed cells that touch (diagonals count).
fn components(grid: &[bool], cols: usize, rows: usize) -> Vec<Cells> {
    let mut seen = vec![false; grid.len()];
    let mut out = Vec::new();
    for start in 0..grid.len() {
        if !grid[start] || seen[start] {
            continue;
        }
        let mut b = (start % cols, start / cols, start % cols, start / cols);
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (c, r) = (i % cols, i / cols);
            b = (b.0.min(c), b.1.min(r), b.2.max(c), b.3.max(r));
            for dr in -1i64..=1 {
                for dc in -1i64..=1 {
                    let (nc, nr) = (c as i64 + dc, r as i64 + dr);
                    if nc < 0 || nr < 0 || nc >= cols as i64 || nr >= rows as i64 {
                        continue;
                    }
                    let j = nr as usize * cols + nc as usize;
                    if grid[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        out.push(b);
    }
    out
}

/// Joins boxes that overlap or sit a cell apart, then folds them into one when too many are left.
fn merge(mut boxes: Vec<Cells>) -> Vec<Cells> {
    let near = |a: &Cells, b: &Cells| a.0 <= b.2 + 2 && b.0 <= a.2 + 2 && a.1 <= b.3 + 2 && b.1 <= a.3 + 2;
    let join = |a: Cells, b: Cells| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
    loop {
        let found = (0..boxes.len()).find_map(|i| (i + 1..boxes.len()).find(|&j| near(&boxes[i], &boxes[j])).map(|j| (i, j)));
        let Some((i, j)) = found else { break };
        let b = boxes.remove(j);
        boxes[i] = join(boxes[i], b);
    }
    if boxes.len() > MAX_REGIONS {
        let all = boxes.iter().copied().reduce(join).into_iter().collect();
        return all;
    }
    boxes.sort_by_key(|b| (b.1, b.0));
    boxes
}

/// What a feature did to a screen, judged by how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VisualKind {
    /// More than `SCREEN_CHANGED` of some screenshot changed, or a step's screenshot is only on one side.
    Changed,
    Same,
    /// Nothing on the repository to compare with: the screen is new, or was never captured there.
    New,
}

/// One step's screenshot before (the repository) and after (the feature).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ShotCompare {
    pub journey: String,
    pub step: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub share: f32,
    pub regions: Vec<Region>,
}

/// A feature's capture of a screen next to the repository's newest one; kept with the feature's run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VisualDiff {
    /// The repository run it was compared with.
    pub base: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub base_ms: Option<i64>,
    pub kind: VisualKind,
    /// The largest share of changed pixels over the steps.
    pub share: f32,
    /// Changed steps first, most changed first.
    pub shots: Vec<ShotCompare>,
}

impl VisualDiff {
    /// The step that stands for the screen: the most changed, else the last one captured.
    pub fn lead(&self) -> Option<&ShotCompare> {
        self.shots.first()
    }
}

/// A feature's latest look at a screen, for the map card's badge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VisualBadge {
    pub kind: VisualKind,
    pub share: f32,
    /// The feature's run it comes from.
    pub run: String,
}

/// A feature's newest capture of a screen with its comparison, for the Compare view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreenVisual {
    pub screen: String,
    pub name: String,
    pub feature: crate::ids::FeatureId,
    pub run: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    pub visual: VisualDiff,
}

/// The repository's capture to compare a feature with: its newest finished run of the screen that has a screenshot. Runs are newest first.
pub fn base_run(runs: &[MapRun]) -> Option<&MapRun> {
    runs.iter().find(|r| r.feature.is_none() && !r.running() && !r.interrupted && r.steps.iter().any(|s| s.screenshot.is_some()))
}

/// Compares a feature's run of a screen with the repository's; `pixels` reads a screenshot as (run, file).
pub fn compare_runs(after: &MapRun, base: Option<&MapRun>, pixels: &dyn Fn(&str, &str) -> Option<PixelDiffInput>) -> Option<VisualDiff> {
    if after.running() || !after.steps.iter().any(|s| s.screenshot.is_some()) {
        return None;
    }
    let Some(base) = base else {
        let shots = after.steps.iter().filter(|s| s.screenshot.is_some()).rev().take(1).map(|s| shot(s, None, s.screenshot.clone(), 1.0, Vec::new())).collect();
        return Some(VisualDiff { base: None, base_ms: None, kind: VisualKind::New, share: 1.0, shots });
    };
    let mut shots: Vec<(usize, ShotCompare)> = Vec::new();
    for (order, (i, j)) in pair_steps(&after.steps, &base.steps).into_iter().enumerate() {
        let a = i.and_then(|i| after.steps.get(i));
        let b = j.and_then(|j| base.steps.get(j));
        let (sa, sb) = (a.and_then(|s| s.screenshot.clone()), b.and_then(|s| s.screenshot.clone()));
        if sa.is_none() && sb.is_none() {
            continue;
        }
        let (share, regions) = match (&sa, &sb) {
            (Some(x), Some(y)) => match (pixels(&after.id, x), pixels(&base.id, y)) {
                (Some(PixelDiffInput::Pixels(p)), Some(PixelDiffInput::Pixels(q))) => {
                    let d = diff_pixels(&q, &p);
                    (d.share, d.regions)
                }
                (Some(PixelDiffInput::Bytes(p)), Some(PixelDiffInput::Bytes(q))) if p == q => (0.0, Vec::new()),
                _ => (1.0, vec![Region::ALL]),
            },
            _ => (1.0, vec![Region::ALL]),
        };
        let step = a.or(b).expect("one side is there");
        shots.push((order, shot(step, sb, sa, share, if share > 0.0 { regions } else { Vec::new() })));
    }
    if shots.is_empty() {
        return None;
    }
    let changed = |s: &ShotCompare| s.share > SCREEN_CHANGED;
    shots.sort_by(|(oa, a), (ob, b)| changed(b).cmp(&changed(a)).then(b.share.total_cmp(&a.share)).then(ob.cmp(oa)));
    let shots: Vec<ShotCompare> = shots.into_iter().map(|(_, s)| s).collect();
    let share = shots.iter().map(|s| s.share).fold(0.0, f32::max);
    let kind = if shots.iter().any(changed) { VisualKind::Changed } else { VisualKind::Same };
    Some(VisualDiff { base: Some(base.id.clone()), base_ms: Some(base.started_ms), kind, share, shots })
}

/// A screenshot as read for comparing: decoded, or its bytes when it can't be decoded.
pub enum PixelDiffInput {
    Pixels(Pixels),
    Bytes(Vec<u8>),
}

fn shot(s: &EvidenceStep, before: Option<String>, after: Option<String>, share: f32, regions: Vec<Region>) -> ShotCompare {
    let step = if s.name.trim().is_empty() { s.id.clone() } else { s.name.clone() };
    ShotCompare { journey: s.journey.clone(), step, before, after, share, regions }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::StepStatus;

    fn canvas(w: u32, h: u32, boxes: &[(u32, u32, u32, u32)]) -> Pixels {
        let mut rgba = vec![255u8; (w * h * 4) as usize];
        for &(x, y, bw, bh) in boxes {
            for yy in y..y + bh {
                for xx in x..x + bw {
                    let i = ((yy * w + xx) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&[200, 30, 30]);
                }
            }
        }
        Pixels { width: w, height: h, rgba }
    }

    #[test]
    fn a_changed_area_is_boxed_and_noise_is_not() {
        let a = canvas(400, 800, &[]);
        assert_eq!(diff_pixels(&a, &a), PixelDiff { share: 0.0, regions: vec![] });
        let mut noisy = a.clone();
        noisy.rgba.iter_mut().step_by(4).for_each(|p| *p -= 10);
        assert_eq!(diff_pixels(&a, &noisy).share, 0.0, "compression noise under the tolerance");
        let b = canvas(400, 800, &[(100, 200, 80, 40)]);
        let d = diff_pixels(&a, &b);
        assert!((d.share - 3200.0 / 320_000.0).abs() < 1e-6);
        assert_eq!(d.regions.len(), 1);
        let r = d.regions[0];
        assert!(r.x <= 0.25 && r.x + r.w >= 0.449 && r.y <= 0.25 && r.y + r.h >= 0.299, "{r:?}");
        assert!(r.w < 0.4 && r.h < 0.15, "the box stays near the change: {r:?}");
    }

    #[test]
    fn far_apart_changes_get_their_own_boxes_and_many_fold_into_one() {
        let a = canvas(400, 800, &[]);
        let two = diff_pixels(&a, &canvas(400, 800, &[(10, 10, 20, 20), (300, 700, 20, 20)]));
        assert_eq!(two.regions.len(), 2);
        assert!(two.regions[0].y < two.regions[1].y, "top to bottom");
        let many: Vec<_> = (0..10).map(|i| (10 + (i % 2) * 300, 10 + i * 78, 10, 10)).collect();
        let folded = diff_pixels(&a, &canvas(400, 800, &many));
        assert_eq!(folded.regions.len(), 1);
        assert_eq!(diff_pixels(&a, &canvas(400, 600, &[])), PixelDiff { share: 1.0, regions: vec![Region::ALL] }, "a different size is all changed");
    }

    fn run(id: &str, feature: bool, shots: &[(&str, &str)]) -> MapRun {
        let steps = shots.iter().map(|(name, file)| EvidenceStep { journey: "J".into(), name: (*name).into(), status: StepStatus::Pass, screenshot: (!file.is_empty()).then(|| (*file).into()), ..EvidenceStep::default() }).collect();
        MapRun { id: id.into(), screen: "home".into(), started_ms: 1, finished_ms: Some(2), exit_code: Some(0), steps, feature: feature.then(|| crate::ids::FeatureId::from_number(1)), ..MapRun::default() }
    }

    #[test]
    fn a_feature_run_is_compared_step_by_step_with_the_repository() {
        let px = |run: &str, file: &str| -> Option<PixelDiffInput> {
            Some(PixelDiffInput::Pixels(match (run, file) {
                ("after", "b.png") => canvas(100, 100, &[(0, 0, 50, 50)]),
                _ => canvas(100, 100, &[]),
            }))
        };
        let base = run("base", false, &[("Open", "a.png"), ("Tap", "b.png")]);
        let after = run("after", true, &[("Open", "a.png"), ("Tap", "b.png"), ("Extra", "")]);
        let d = compare_runs(&after, Some(&base), &px).expect("compared");
        assert_eq!(d.kind, VisualKind::Changed);
        assert_eq!(d.base.as_deref(), Some("base"));
        assert_eq!(d.shots.len(), 2, "a step with no screenshot on either side is left out");
        assert_eq!(d.lead().map(|s| s.step.as_str()), Some("Tap"), "the most changed step leads");
        assert!((d.share - 0.25).abs() < 1e-6);

        let same = compare_runs(&run("after", true, &[("Open", "a.png")]), Some(&run("base", false, &[("Open", "a.png")])), &px).expect("compared");
        assert_eq!(same.kind, VisualKind::Same);
        assert!(same.shots.iter().all(|s| s.regions.is_empty()));
        let gone = compare_runs(&run("after", true, &[("Open", "a.png")]), Some(&base), &px).expect("compared");
        assert_eq!(gone.kind, VisualKind::Changed, "a step the feature no longer reaches");

        let new = compare_runs(&after, None, &px).expect("new");
        assert_eq!((new.kind, new.shots.len()), (VisualKind::New, 1));
        assert!(compare_runs(&run("after", true, &[("Open", "")]), Some(&base), &px).is_none(), "nothing captured");
        let bytes = |_: &str, _: &str| Some(PixelDiffInput::Bytes(vec![1, 2]));
        assert_eq!(compare_runs(&run("after", true, &[("Open", "a.webp")]), Some(&run("base", false, &[("Open", "a.webp")])), &bytes).map(|d| d.kind), Some(VisualKind::Same));
    }

    #[test]
    fn the_base_is_the_newest_finished_repository_capture() {
        let mut going = run("going", false, &[("Open", "a.png")]);
        going.finished_ms = None;
        let blank = run("blank", false, &[("Open", "")]);
        let mine = run("mine", true, &[("Open", "a.png")]);
        let old = run("old", false, &[("Open", "a.png")]);
        let runs = [going, blank, mine, old];
        assert_eq!(base_run(&runs).map(|r| r.id.as_str()), Some("old"));
    }
}
