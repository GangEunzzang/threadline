use std::collections::BTreeMap;
use tl_core::docs::DocEntry;
use tl_core::domains::Assembled;
use tl_core::map::{FeatureMap, ScreenKind};

const SCREENS: usize = 240;
const DOCS: usize = 160;

const DOMAINS: usize = 200;
const SPLIT_FROM: usize = 30;

/// The domain map as the agent reads it: areas, then each domain with its folders; big domains list their sub-folders.
fn domains(found: Option<&Assembled>) -> String {
    let Some(found) = found.filter(|f| !f.map.is_empty()) else { return "-".to_string() };
    let mut lines = Vec::new();
    for a in &found.map.areas {
        lines.push(format!("## {}", a.name));
        for d in a.domains.iter().take(DOMAINS) {
            let detail = found.detail(&d.id);
            let endpoints = detail.map_or(0, |x| x.endpoints.len());
            let mut line = format!("- {} · \"{}\" · {} endpoints · {} tables · {}", d.id, d.name, endpoints, detail.map_or(0, |x| x.tables.len()), d.dirs.join(", "));
            if d.locked {
                line.push_str(" · locked");
            }
            lines.push(line);
            if endpoints >= SPLIT_FROM
                && let Some(detail) = detail
            {
                let mut inside: BTreeMap<String, usize> = BTreeMap::new();
                for e in &detail.endpoints {
                    let Some(dir) = d.dirs.iter().filter(|dir| e.file.starts_with(&format!("{dir}/"))).max_by_key(|dir| dir.len()) else { continue };
                    if let Some((sub, _)) = e.file[dir.len() + 1..].split_once('/') {
                        *inside.entry(format!("{dir}/{sub}")).or_default() += 1;
                    }
                }
                let mut inside: Vec<(String, usize)> = inside.into_iter().collect();
                inside.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
                for (sub, n) in inside.into_iter().take(8) {
                    lines.push(format!("  - {sub} · {n} endpoints"));
                }
            }
        }
    }
    lines.join("\n")
}

pub fn tidy(map: &FeatureMap, docs: &[DocEntry], found: Option<&Assembled>) -> String {
    let domains = domains(found);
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
    let opener = tl_core::system_text::TIDY_OPENER;
    format!(
        "{opener} Both were drafted by rules from the code, so names and groups can be poor: \
         generic screen names (\"Id\", \"Index\", \"Page\"), detail screens listed flat beside the list they open from, areas that should be one, \
         areas holding unrelated screens, docs of the wrong type, near-copies, and docs that no longer describe the project. \
         Read the code and docs in this checkout as needed. Do not change any files: only reply with proposals.\n\n\
         Map (areas, then screens as id · \"name\" · route):\n{screens}\n\n\
         Docs (path · \"title\" · type):\n{docs}\n\n\
         Backend domains (areas, then domains as id · \"name\" · size · folders; sub-folders of big domains under them):\n{domains}\n\n\
         Rules:\n\
         - Propose only clear improvements a person would agree with at a glance; fewer is better. Nothing to fix is a fine answer.\n\
         - Never touch a screen marked locked or a doc filed by hand.\n\
         - Use the ids, area names and paths exactly as listed. Screen names are short, in the app's own words.\n\
         - Doc types: guide, reference, spec, decision, runbook, changelog, agent, meta.\n\
         - Doc purposes (Diátaxis): tutorial (learning by doing), how_to (steps for one task), reference (facts to look up), explanation (why and how it fits). \
         Propose repurpose_doc only when the doc's text clearly serves another purpose than listed.\n\
         - Domains: group them into areas people would recognise, merge folders that are one domain, split one that holds unrelated sub-folders, and never touch a domain marked locked. A split names sub-folders exactly as listed.\n\n\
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
         {{\"op\": \"repurpose_doc\", \"path\": \"<path>\", \"purpose\": \"<tutorial|how_to|reference|explanation>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"rename_domain\", \"domain\": \"<id>\", \"name\": \"<new name>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"move_domain\", \"domain\": \"<id>\", \"area\": \"<area, new or existing>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"merge_domains\", \"from\": \"<id>\", \"into\": \"<id>\", \"reason\": \"…\"}},\n \
         {{\"op\": \"split_domain\", \"domain\": \"<id>\", \"name\": \"<new domain>\", \"dirs\": [\"<sub-folder>\"], \"reason\": \"…\"}}]\n\
         ```\n\
         Return an empty array when nothing needs tidying.",
    )
}
