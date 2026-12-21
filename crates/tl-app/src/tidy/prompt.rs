use tl_core::docs::DocEntry;
use tl_core::map::{FeatureMap, ScreenKind};

const SCREENS: usize = 240;
const DOCS: usize = 160;

pub fn tidy(map: &FeatureMap, docs: &[DocEntry]) -> String {
    let mut screens = Vec::new();
    for a in &map.areas {
        screens.push(format!("## {}", a.name));
        for s in a.screens.iter().take(SCREENS) {
            let mut line = format!("- {} · \"{}\" · {}", s.id, s.name, s.route);
            if let Some(p) = &s.parent {
                line.push_str(&format!(" · parent {p}"));
            }
            if s.kind != ScreenKind::Page {
                line.push_str(&format!(" · {:?}", s.kind).to_lowercase());
            }
            if s.locked {
                line.push_str(" · locked");
            }
            screens.push(line);
        }
    }
    let screens = if screens.is_empty() { "-".to_string() } else { screens.join("\n") };
    let docs = if docs.is_empty() {
        "-".to_string()
    } else {
        docs.iter()
            .take(DOCS)
            .map(|d| {
                let mut line = format!("- {} · \"{}\" · {}", d.path, d.title, format!("{:?}", d.kind).to_lowercase());
                if let Some(p) = d.purpose {
                    line.push_str(&format!(" · purpose {}", p.key()));
                }
                if let Some(a) = d.areas.first() {
                    line.push_str(&format!(" · area {a}"));
                }
                if let Some(of) = &d.dup_of {
                    line.push_str(&format!(" · repeats {of}"));
                }
                if d.placed == tl_core::doc_index::Placed::Hand {
                    line.push_str(" · filed by hand");
                }
                if d.obsolete {
                    line.push_str(" · obsolete");
                }
                if !d.summary.is_empty() {
                    line.push_str(&format!("\n  {}", d.summary.chars().take(160).collect::<String>()));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "Tidy this project's app map and docs index. Both were drafted by rules from the code, so names and groups can be poor: \
         generic screen names (\"Id\", \"Index\", \"Page\"), detail screens listed flat beside the list they open from, areas that should be one, \
         areas holding unrelated screens, docs of the wrong type, near-copies, and docs that no longer describe the project. \
         Read the code and docs in this checkout as needed. Do not change any files: only reply with proposals.\n\n\
         Map (areas, then screens as id · \"name\" · route):\n{screens}\n\n\
         Docs (path · \"title\" · type):\n{docs}\n\n\
         Rules:\n\
         - Propose only clear improvements a person would agree with at a glance; fewer is better. Nothing to fix is a fine answer.\n\
         - Never touch a screen marked locked or a doc filed by hand.\n\
         - Use the ids, area names and paths exactly as listed. Screen names are short, in the app's own words.\n\
         - Doc types: guide, reference, spec, decision, runbook, changelog, agent, meta.\n\
         - Doc purposes (Diátaxis): tutorial (learning by doing), how_to (steps for one task), reference (facts to look up), explanation (why and how it fits). \
         Propose repurpose_doc only when the doc's text clearly serves another purpose than listed.\n\n\
         Reply with one sentence, then end with a ```tidy block holding a JSON array. Each item has \"op\", its fields and a one-line \"reason\":\n\
         ```tidy\n\
         [{{\"op\": \"rename_screen\", \"screen\": \"<id>\", \"name\": \"<new name>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"rename_area\", \"area\": \"<area>\", \"name\": \"<new name>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"move_screen\", \"screen\": \"<id>\", \"area\": \"<area, new or existing>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"nest_screen\", \"screen\": \"<detail screen id>\", \"parent\": \"<screen it opens from>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"merge_areas\", \"from\": \"<area>\", \"into\": \"<area>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"split_area\", \"area\": \"<area>\", \"name\": \"<new area>\", \"screens\": [\"<id>\"], \"reason\": \"…\"}},\n \
         {{\"op\": \"retype_doc\", \"path\": \"<path>\", \"kind\": \"<type>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"mark_duplicate\", \"path\": \"<path>\", \"of\": \"<path it repeats>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"move_doc\", \"path\": \"<path>\", \"area\": \"<map area it is about>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"obsolete_doc\", \"path\": \"<path>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"repurpose_doc\", \"path\": \"<path>\", \"purpose\": \"<tutorial|how_to|reference|explanation>\", \"reason\": \"…\"}}]\n\
         ```\n\
         Return an empty array when nothing needs tidying.",
    )
}
