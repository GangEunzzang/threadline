use tl_core::{DocEntry, FeatureView};

pub fn draft(feature: &FeatureView, summary: &str, docs: &[DocEntry]) -> String {
    let files = feature.files.iter().map(|f| format!("- {} (+{} -{})", f.path, f.added, f.removed)).collect::<Vec<_>>().join("\n");
    let list = docs.iter().map(|d| format!("- {} · {}", d.path, d.title)).collect::<Vec<_>>().join("\n");
    format!(
        "{opener}{id}: {title}. Find the project docs this change makes wrong or incomplete, and draft the edits. \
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
        opener = tl_core::system_text::DOCS_SHIPPED_OPENER,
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
    let opener = tl_core::system_text::DOCS_SORT_OPENER;
    format!(
        "{opener} For each, pick one type: guide, reference, spec, decision, runbook, changelog, agent or meta \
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

pub struct GapAsk<'a> {
    pub area: &'a str,
    pub need: tl_core::doc_health::GapKind,
    pub dirs: &'a [String],
    pub screens: Vec<String>,
    /// The area's docs, and every doc's path.
    pub mine: Vec<&'a DocEntry>,
    pub all: Vec<&'a str>,
    /// For stale docs: the files that changed; for broken links: the links.
    pub details: Vec<String>,
}

pub fn gap(ask: &GapAsk) -> String {
    use tl_core::doc_health::GapKind;
    let slug: String = ask.area.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect::<String>().split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    let task = match ask.need {
        GapKind::NoDocs | GapKind::NoOverview => format!(
            "Write an explanation page for the \"{area}\" area: what it is for, the main ideas and how its parts fit together, and why it works the way it does. \
             Suggested path: docs/{slug}/overview.md (or next to the docs already there).",
            area = ask.area
        ),
        GapKind::NoReference => format!(
            "Write a reference page for the \"{area}\" area: the facts someone looks up while working, such as its endpoints, settings, data fields, \
             commands or public functions, as tables and short lists. No tutorials, no opinions. Suggested path: docs/{slug}/reference.md.",
            area = ask.area
        ),
        GapKind::NoHowTo => format!(
            "Write a how-to page for the main task people do in the \"{area}\" area: a goal in the title (\"How to …\"), prerequisites, \
             then numbered steps. Suggested path: docs/{slug}/how-to.md.",
            area = ask.area
        ),
        GapKind::Stale => format!("Bring these docs of the \"{area}\" area up to date with the code. Edit only what the code now does differently.", area = ask.area),
        GapKind::Broken => format!("Fix the broken links in these docs of the \"{area}\" area: point each at the file or heading it meant, or drop the link and keep the text.", area = ask.area),
        GapKind::Duplicates => format!("These docs of the \"{area}\" area repeat each other. Keep the fuller one and turn the other into a short page that links to it.", area = ask.area),
    };
    let dirs = if ask.dirs.is_empty() { "-".to_string() } else { ask.dirs.iter().take(30).map(|d| format!("- {d}")).collect::<Vec<_>>().join("\n") };
    let screens = if ask.screens.is_empty() { "-".to_string() } else { ask.screens.iter().take(30).map(|s| format!("- {s}")).collect::<Vec<_>>().join("\n") };
    let mine = if ask.mine.is_empty() { "-".to_string() } else { ask.mine.iter().map(|d| format!("- {} · {}", d.path, d.title)).collect::<Vec<_>>().join("\n") };
    let details = if ask.details.is_empty() { String::new() } else { format!("Details:\n{}\n\n", ask.details.iter().map(|d| format!("- {d}")).collect::<Vec<_>>().join("\n")) };
    let all = ask.all.iter().take(120).map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n");
    format!(
        "{task}\n\n\
         Code of this area:\n{dirs}\n\n\
         Screens of this area:\n{screens}\n\n\
         The area's docs now:\n{mine}\n\n\
         {details}\
         Every doc in the repository:\n{all}\n\n\
         Read the code in this checkout and base every sentence on it. Do not change any files: only reply with the proposed docs. \
         Keep it short and plain, in the language the other docs use; link to the area's other docs where it helps.\n\n\
         {REPLY}",
    )
}

pub fn rewrite(doc: &DocEntry, pin: &tl_core::doc_pins::PinView) -> String {
    let target = match &pin.symbol {
        Some(s) => format!("{} ({s})", pin.now_file.as_deref().unwrap_or(&pin.file)),
        None => format!("{} lines {}-{}", pin.now_file.as_deref().unwrap_or(&pin.file), pin.now_start, pin.now_end),
    };
    format!(
        "One paragraph of the doc {path} (\"{title}\") is pinned to code that changed: {target}. Rewrite only that paragraph so it is true of the code now.\n\n\
         The paragraph:\n~~~\n{block}\n~~~\n\n\
         The code when the paragraph was written:\n~~~\n{before}\n~~~\n\n\
         The code now:\n~~~\n{after}\n~~~\n\n\
         Read {path} and that code in this checkout. Do not change any files: only reply with the proposed edit.\n\n\
         Rules:\n\
         - Edit only that paragraph of {path}; its \"find\" is text from the paragraph as it is in the file.\n\
         - Keep the doc's voice, language and formatting. Change only what the code now does differently.\n\
         - If the paragraph is still right, return an empty list.\n\n\
         {REPLY}",
        path = doc.path,
        title = doc.title,
        block = pin.block,
        before = pin.before.as_deref().unwrap_or("-"),
        after = pin.after.as_deref().unwrap_or("-"),
    )
}

pub fn wiki(page: &tl_core::wiki::WikiPageView, path: &str, text: &str) -> String {
    use tl_core::wiki::WikiKind;
    let task = match page.kind {
        WikiKind::Overview => "Write the introduction of this repository's architecture overview: what the system is for, the few ideas someone needs before reading the code, and how a request or a user action travels through the areas listed below.".to_string(),
        WikiKind::Tour => "Write a short welcome for someone new to this code: what to keep in mind while following the reading path below, and what is safe to skip at first.".to_string(),
        WikiKind::Area => format!("Write the prose of the wiki page for the \"{}\" area: what it is for, its main flows step by step, the data it owns and why, and how it works with the other areas.", page.title),
    };
    format!(
        "{task}\n\n\
         The page is {path}. Threadline already wrote its tables and diagrams from the code; they are below. Your text goes above them, so don't repeat the lists.\n\n\
         The page now:\n~~~\n{text}\n~~~\n\n\
         Read the code the page lists in this checkout and base every sentence on it. Do not change any files: only reply with the proposed text.\n\n\
         Rules:\n\
         - Two to five short paragraphs or a short list per heading, with `##` headings such as \"What it is\" and \"Main flows\". No top-level title.\n\
         - Name the code each paragraph is about as `path/to/file.ext:first-last` in backticks, so the paragraph can be checked against that code later.\n\
         - Don't invent behavior; say only what the code does. Write in the language the repository's other docs use.\n\n\
         Reply with one or two sentences, then end with:\n\
         ```docs\n\
         [{{\"path\": \"{path}\", \"reason\": \"<one short line>\", \"content\": \"<the prose only, as Markdown>\"}}]\n\
         ```",
    )
}

#[cfg(test)]
mod tests {
    use tl_core::doc_health::GapKind;
    use tl_core::wiki::WikiKind;
    use tl_core::system_text::{sent_prompt, system_run, SentPrompt, SystemRun};
    use tl_core::{DocEntry, Event, EventKind, FeatureId};

    #[test]
    fn every_docs_prompt_is_recognised_as_threadlines_by_its_first_line() {
        let id = FeatureId::from_number(7);
        let feature = tl_core::FeatureView::project(&id, &[Event { seq: 1, feature_id: id.clone(), at_ms: 1, v: 1, kind: EventKind::FeatureCreated { title: "Export".into(), description: "Export orders".into() } }]).expect("feature");
        let doc = DocEntry { path: "docs/guide.md".into(), title: "Guide".into(), ..DocEntry::default() };
        let mut prompts = vec![super::draft(&feature, "", &[]), super::update(&doc, &[], &[]), super::starter(&tl_core::map::FeatureMap::default(), &[])];
        for need in [GapKind::NoDocs, GapKind::NoOverview, GapKind::NoReference, GapKind::NoHowTo, GapKind::Stale, GapKind::Broken, GapKind::Duplicates] {
            prompts.push(super::gap(&super::GapAsk { area: "Orders", need, dirs: &[], screens: Vec::new(), mine: Vec::new(), all: Vec::new(), details: Vec::new() }));
        }
        for kind in [WikiKind::Overview, WikiKind::Tour, WikiKind::Area] {
            let page = tl_core::wiki::WikiPageView { path: "docs/wiki/orders.md".into(), title: "Orders".into(), kind, group: String::new(), has_prose: false, by_hand: false, drafting: false };
            prompts.push(super::wiki(&page, &page.path, "# Orders"));
        }
        let pin = tl_core::doc_pins::PinView { id: "p1".into(), block: "Orders export as CSV.".into(), heading: None, file: "app/orders.py".into(), symbol: None, start: 1, end: 4, state: tl_core::doc_pins::PinState::Changed, now_file: None, now_start: 1, now_end: 6, before: Some("a".into()), after: Some("b".into()), line: 3 };
        prompts.push(super::rewrite(&doc, &pin));
        prompts.push(super::sort(&[(&doc, "text")], &tl_core::map::FeatureMap::default()));
        for text in prompts {
            let first = text.lines().next().unwrap_or("").chars().take(80).collect::<String>();
            let sort = text.starts_with(tl_core::system_text::DOCS_SORT_OPENER);
            assert_eq!(sent_prompt(&text).map(|s| s.kind), (!sort).then_some(SentPrompt::Docs), "{first}");
            assert_eq!(system_run(&first), Some(if sort { SystemRun::DocsSort } else { SystemRun::DocsDraft }), "{first}");
        }
    }
}
