use crate::evidence::{Hotspot, MapRun};
use crate::map::FeatureMap;
use serde::{Deserialize, Serialize};

/// One screenshot in a click-through prototype.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProtoFrame {
    pub run: String,
    pub screenshot: String,
    pub name: String,
    pub detail: String,
    pub hotspot: Option<Hotspot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProtoJourney {
    pub name: String,
    pub frames: Vec<ProtoFrame>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProtoScreen {
    pub id: String,
    pub name: String,
    pub area: String,
    pub route: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
    pub journeys: Vec<ProtoJourney>,
}

/// The map's screens as clickable frames, from each screen's last passing run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Prototype {
    pub screens: Vec<ProtoScreen>,
    /// Screens left out because no run of theirs passed with screenshots.
    pub missing: Vec<String>,
}

impl Prototype {
    pub fn frames(&self) -> usize {
        self.screens.iter().flat_map(|s| &s.journeys).map(|j| j.frames.len()).sum()
    }
}

/// `runs_of` gives a screen's runs, newest first.
pub fn build(map: &FeatureMap, runs_of: impl Fn(&str) -> Vec<MapRun>) -> Prototype {
    let mut out = Prototype::default();
    for area in &map.areas {
        for screen in &area.screens {
            let runs = runs_of(&screen.id);
            let Some(run) = runs.iter().find(|r| r.passed() && r.steps.iter().any(|s| s.screenshot.is_some())) else {
                out.missing.push(screen.name.clone());
                continue;
            };
            let only = (screen.journeys.len() == 1).then(|| screen.journeys[0].name.clone());
            let mut journeys: Vec<ProtoJourney> = screen.journeys.iter().map(|j| ProtoJourney { name: j.name.clone(), frames: Vec::new() }).collect();
            for step in &run.steps {
                let Some(shot) = &step.screenshot else { continue };
                let name = match step.journey.trim() {
                    "" => only.clone().unwrap_or_else(|| screen.name.clone()),
                    j => j.to_string(),
                };
                let frame = ProtoFrame { run: run.id.clone(), screenshot: shot.clone(), name: step.name.clone(), detail: step.detail.clone(), hotspot: step.hotspot };
                match journeys.iter_mut().find(|j| j.name == name) {
                    Some(j) => j.frames.push(frame),
                    None => journeys.push(ProtoJourney { name, frames: vec![frame] }),
                }
            }
            journeys.retain(|j| !j.frames.is_empty());
            out.screens.push(ProtoScreen { id: screen.id.clone(), name: screen.name.clone(), area: area.name.clone(), route: screen.route.clone(), started_ms: run.started_ms, journeys });
        }
    }
    out
}

const PAGE: &str = include_str!("prototype.html");

/// One self-contained HTML page. `image` turns a frame into a data URL; frames without one are left out.
pub fn render_html(p: &Prototype, title: &str, korean: bool, image: impl Fn(&ProtoFrame) -> Option<String>) -> String {
    let screens: Vec<serde_json::Value> = p
        .screens
        .iter()
        .map(|s| {
            let journeys: Vec<serde_json::Value> = s
                .journeys
                .iter()
                .map(|j| {
                    let frames: Vec<serde_json::Value> = j
                        .frames
                        .iter()
                        .filter_map(|f| image(f).map(|src| serde_json::json!({ "src": src, "name": f.name, "detail": f.detail, "hotspot": f.hotspot })))
                        .collect();
                    serde_json::json!({ "name": j.name, "frames": frames })
                })
                .collect();
            serde_json::json!({ "name": s.name, "area": s.area, "route": s.route, "journeys": journeys })
        })
        .collect();
    let data = serde_json::json!({ "title": title, "lang": if korean { "ko" } else { "en" }, "screens": screens });
    // Keeps the JSON from closing the <script> it sits in.
    let json = data.to_string().replace("</", "<\\/");
    PAGE.replace("__LANG__", if korean { "ko" } else { "en" }).replace("__TITLE__", &escape(title)).replace("__DATA__", &json)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::{EvidenceStep, StepStatus};
    use crate::map::{Journey, MapArea, MapScreen};

    fn step(journey: &str, name: &str, shot: Option<&str>) -> EvidenceStep {
        EvidenceStep { journey: journey.into(), name: name.into(), status: StepStatus::Pass, screenshot: shot.map(String::from), ..EvidenceStep::default() }
    }

    fn map() -> FeatureMap {
        let screen = |id: &str, journeys: &[&str]| MapScreen {
            id: id.into(),
            name: id.to_uppercase(),
            route: format!("/{id}"),
            journeys: journeys.iter().map(|j| Journey { name: (*j).into(), ..Journey::default() }).collect(),
            ..MapScreen::default()
        };
        FeatureMap { areas: vec![MapArea { name: "Shop".into(), screens: vec![screen("cart", &["Adds", "Pays"]), screen("home", &["Opens"]), screen("help", &[])] }] }
    }

    #[test]
    fn uses_each_screens_last_passing_run_grouped_by_journey() {
        let runs = |screen: &str| -> Vec<MapRun> {
            let run = |id: &str, code, steps| MapRun { id: id.into(), screen: screen.into(), exit_code: Some(code), finished_ms: Some(1), steps, ..MapRun::default() };
            match screen {
                "cart" => vec![
                    run("new", 1, vec![step("Adds", "Broken", Some("x.png"))]),
                    run("old", 0, vec![step("Pays", "Pay", Some("3.png")), step("Adds", "Open", Some("1.png")), step("Adds", "No shot", None), step("Other", "Extra", Some("4.png"))]),
                ],
                "home" => vec![run("h", 0, vec![step("", "Home", Some("h.png"))])],
                _ => vec![run("e", 0, vec![step("", "No shot", None)])],
            }
        };
        let p = build(&map(), runs);
        assert_eq!(p.missing, vec!["HELP"], "a passing run without screenshots has nothing to click through");
        let cart = &p.screens[0];
        assert_eq!(cart.journeys.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["Adds", "Pays", "Other"], "map order first");
        assert_eq!(cart.journeys[0].frames.len(), 1);
        assert_eq!(cart.journeys[0].frames[0].run, "old", "the failing newer run is skipped");
        assert_eq!(p.screens[1].journeys[0].name, "Opens", "a step without a journey goes to the screen's only journey");
        assert_eq!(p.frames(), 4);
    }

    #[test]
    fn renders_one_page_with_inlined_images() {
        let p = build(&map(), |s| if s == "home" { vec![MapRun { id: "h".into(), exit_code: Some(0), finished_ms: Some(1), steps: vec![step("", "Home </script>", Some("h.png"))], ..MapRun::default() }] } else { vec![] });
        let html = render_html(&p, "Shop <prototype>", false, |f| Some(format!("data:image/png;base64,{}", f.screenshot)));
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("<title>Shop &lt;prototype&gt;</title>"));
        assert!(html.contains("data:image/png;base64,h.png"));
        assert!(!html.contains("Home </script>"), "data can't end the script early");
        assert!(!html.contains("__DATA__"));
        let none = render_html(&p, "x", true, |_| None);
        assert!(!none.contains("Home <\\/script>"), "frames without an image are left out");
        assert!(none.contains("lang=\"ko\""));
    }
}
