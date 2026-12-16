use tl_core::{DocEntry, FeatureView};

pub fn draft(feature: &FeatureView, summary: &str, docs: &[DocEntry]) -> String {
    let files = feature.files.iter().map(|f| format!("- {} (+{} -{})", f.path, f.added, f.removed)).collect::<Vec<_>>().join("\n");
    let list = docs.iter().map(|d| format!("- {} · {}", d.path, d.title)).collect::<Vec<_>>().join("\n");
    format!(
        "{id}: {title} has shipped. Find the project docs this change makes wrong or incomplete, and draft the edits. \
         Read the code on this branch and the docs below. Do not change any files: only reply with the proposed edits.\n\n\
         Spec:\n{spec}\n\n\
         What shipped:\n{summary}\n\n\
         Files changed:\n{files}\n\n\
         Docs in this repository:\n{list}\n\n\
         Rules:\n\
         - Only touch docs that describe what this feature changed. Most features need one or two small edits, or none.\n\
         - Keep each doc's voice, language, headings and formatting. Prefer small edits over rewrites.\n\
         - Don't invent behavior; describe only what the code does.\n\n\
         Reply with one or two sentences, then end with:\n\
         ```docs\n\
         [{{\"path\": \"docs/guide.md\", \"reason\": \"<one short line>\", \"edits\": [{{\"find\": \"<exact text from the doc, long enough to be unique>\", \"replace\": \"<the new text>\"}}]}}]\n\
         ```\n\
         An empty \"find\" adds the text at the end of the doc. For a new doc, give \"content\" with its whole text instead of \"edits\". \
         If no doc needs to change, return an empty list.",
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
        summary = if summary.trim().is_empty() { "-" } else { summary.trim() },
        files = if files.is_empty() { "-".to_string() } else { files },
    )
}

const REPLY: &str = "Reply with one or two sentences, then end with:\n\
```docs\n\
[{\"path\": \"docs/guide.md\", \"reason\": \"<one short line>\", \"edits\": [{\"find\": \"<exact text from the doc, long enough to be unique>\", \"replace\": \"<the new text>\"}]}]\n\
```\n\
An empty \"find\" adds the text at the end of the doc. For a new doc, give \"content\" with its whole text instead of \"edits\".";

pub fn update(doc: &DocEntry, changed: &[String], commits: &[String]) -> String {
    let files = if changed.is_empty() { "- (none found; check the files the doc names)".to_string() } else { changed.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n") };
    let commits = if commits.is_empty() { "-".to_string() } else { commits.iter().map(|c| format!("- {c}")).collect::<Vec<_>>().join("\n") };
    format!(
        "Bring the doc {path} (\"{title}\") up to date with the code. These files it points at changed after the doc was last edited:\n{files}\n\n\
         Commits that changed them:\n{commits}\n\n\
         Read the doc and those files in this checkout. Do not change any files: only reply with the proposed edits.\n\n\
         Rules:\n\
         - Only edit {path}. Change what the code now does differently; leave everything else as it is.\n\
         - Keep the doc's voice, language, headings and formatting. Prefer small edits over rewrites.\n\
         - Don't invent behavior; describe only what the code does. If the doc is still right, return an empty list.\n\n\
         {REPLY}",
        path = doc.path,
        title = doc.title,
    )
}

pub fn starter(map: &tl_core::map::FeatureMap, existing: &[DocEntry]) -> String {
    let screens: Vec<String> = map.areas.iter().flat_map(|a| a.screens.iter().map(move |s| format!("- {} · {} ({})", a.name, s.name, s.route))).take(60).collect();
    let screens = if screens.is_empty() { "-".to_string() } else { screens.join("\n") };
    let existing = if existing.is_empty() { "-".to_string() } else { existing.iter().map(|d| format!("- {}", d.path)).collect::<Vec<_>>().join("\n") };
    format!(
        "This repository has almost no docs. Draft a short starter set from the code: a README.md at the root if there is none, and docs/overview.md \
         that says what the app does, how the code is laid out and how to run it, and one page per map area under docs/areas/ (for example \
         docs/areas/checkout.md) that says what its screens do and which files make them. Read the code; base every sentence on it.\n\n\
         Screens on the map:\n{screens}\n\n\
         Docs already there:\n{existing}\n\n\
         Do not change any files: only reply with the proposed docs. Keep them short and plain; no badges, no placeholders.\n\n\
         {REPLY}",
    )
}

pub fn sort(docs: &[(&DocEntry, &str)], map: &tl_core::map::FeatureMap) -> String {
    let areas = if map.areas.is_empty() { "-".to_string() } else { map.areas.iter().map(|a| format!("- {}", a.name)).collect::<Vec<_>>().join("\n") };
    let list = docs
        .iter()
        .map(|(d, text)| {
            let excerpt: String = text.chars().take(1200).collect();
            format!("### {}\nTitle: {}\n~~~\n{}\n~~~", d.path, d.title, excerpt.replace("~~~", "---"))
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    format!(
        "Sort these project docs. For each, pick one type: guide, reference, spec, decision, runbook, changelog, agent or meta \
         (meta is repository housekeeping such as licenses and contribution rules). Pick the map area it is about, if any, from the list, \
         and write a one-sentence summary. Do not change any files.\n\n\
         Map areas:\n{areas}\n\n\
         Docs:\n{list}\n\n\
         Reply with one sentence, then end with:\n\
         ```sort\n\
         [{{\"path\": \"docs/notes.md\", \"kind\": \"runbook\", \"area\": \"Checkout\", \"summary\": \"<one sentence>\"}}]\n\
         ```\n\
         Use null for the area when none fits.",
    )
}
