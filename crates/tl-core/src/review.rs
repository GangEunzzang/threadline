use crate::event::FileChange;
use crate::map::FeatureMap;
use serde::{Deserialize, Serialize};

/// Lines changed in one part of the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AreaDiff {
    /// A map area, else the file's top folder; empty for files at the root.
    pub area: String,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}

/// Everything to review a finished feature on one page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewPack {
    pub feature: crate::feature::FeatureView,
    /// What was asked: the spec's opening, or its Problem section.
    pub asked: String,
    pub areas: Vec<AreaDiff>,
    pub screens: crate::map::FeatureScreens,
    /// The feature's newest finished map run with a recording, else with screenshots.
    pub replay: Option<crate::evidence::MapRun>,
}

const ASKED_MAX: usize = 600;

/// The spec in a few lines: its Problem section when it has one, else the text before the first section.
pub fn asked(spec: &str, title: &str) -> String {
    let mut problem = None;
    let mut lead = Vec::new();
    let mut section: Option<String> = None;
    for line in spec.lines() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("## ") {
            section = Some(h.trim().to_lowercase());
            continue;
        }
        if t.starts_with("# ") || (t.is_empty() && lead.is_empty() && section.is_none()) {
            continue;
        }
        match section.as_deref() {
            None => lead.push(t),
            Some("problem") => problem.get_or_insert_with(Vec::new).push(t),
            _ => {}
        }
    }
    if lead.first().is_some_and(|l| l.eq_ignore_ascii_case(title.trim())) {
        lead.remove(0);
    }
    let pick = problem.filter(|p| p.iter().any(|l| !l.is_empty())).unwrap_or(lead);
    let text = pick.join("\n").trim().to_string();
    let text = if text.is_empty() { title.trim().to_string() } else { text };
    if text.chars().count() <= ASKED_MAX {
        return text;
    }
    let cut: String = text.chars().take(ASKED_MAX).collect();
    format!("{}…", cut.trim_end())
}

/// Changed lines by the map area whose screens own the files, else by top folder. Biggest first.
pub fn areas(files: &[FileChange], map: Option<&FeatureMap>) -> Vec<AreaDiff> {
    let mut out: Vec<AreaDiff> = Vec::new();
    for f in files {
        let area = map
            .and_then(|m| m.areas.iter().find(|a| a.screens.iter().any(|s| s.touches(&f.path))).map(|a| a.name.clone()))
            .unwrap_or_else(|| f.path.split_once('/').map(|(top, _)| top.to_string()).unwrap_or_default());
        match out.iter_mut().find(|a| a.area == area) {
            Some(a) => {
                a.files += 1;
                a.added += f.added;
                a.removed += f.removed;
            }
            None => out.push(AreaDiff { area, files: 1, added: f.added, removed: f.removed }),
        }
    }
    out.sort_by(|a, b| (b.added + b.removed).cmp(&(a.added + a.removed)).then(a.area.cmp(&b.area)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{MapArea, MapScreen};

    #[test]
    fn what_was_asked_is_the_problem_or_the_opening() {
        assert_eq!(asked("Let customers remove an item.\nOne tap per line.\n\n## Done when\n- a\n", "Remove"), "Let customers remove an item.\nOne tap per line.");
        assert_eq!(asked("# Remove\n\n## Problem\nCarts can't shrink.\n\n## Done when\n- a\n", "Remove"), "Carts can't shrink.");
        assert_eq!(asked("## Done when\n- a\n", "Remove items"), "Remove items");
        assert_eq!(asked("Remove items\nOne tap per line.\n", "Remove items"), "One tap per line.", "the title isn't repeated");
        let long = "word ".repeat(300);
        assert!(asked(&long, "t").ends_with('…') && asked(&long, "t").chars().count() <= ASKED_MAX + 1);
    }

    #[test]
    fn changes_add_up_by_map_area_then_folder() {
        let screen = |id: &str, files: &[&str]| MapScreen { id: id.into(), name: id.into(), route: "/".into(), files: files.iter().map(|f| (*f).into()).collect(), ..MapScreen::default() };
        let map = FeatureMap { areas: vec![MapArea { name: "Shop".into(), screens: vec![screen("cart", &["src/cart.js"]), screen("home", &["index.html"])] }] };
        let f = |path: &str, added, removed| FileChange { path: path.into(), added, removed };
        let got = areas(&[f("src/cart.js", 10, 2), f("index.html", 1, 0), f("docs/a.md", 3, 3), f("README.md", 1, 1), f("docs/b.md", 1, 0)], Some(&map));
        let rows: Vec<(&str, u32, u32, u32)> = got.iter().map(|a| (a.area.as_str(), a.files, a.added, a.removed)).collect();
        assert_eq!(rows, vec![("Shop", 2, 11, 2), ("docs", 2, 4, 3), ("", 1, 1, 1)]);
        assert_eq!(areas(&[f("src/cart.js", 1, 0)], None)[0].area, "src");
    }
}
