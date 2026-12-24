use tl_core::design::PINS_CONTRACT;
use tl_core::{DesignSources, DesignVariant, FeatureView};

pub fn first_run(feature: &FeatureView, message: &str) -> String {
    let design = feature
        .design
        .as_ref()
        .and_then(|d| d.approved.as_ref())
        .map(|v| format!("Approved design: {} ({}). Build the screen to match it, using the project's real components and styles.\n\n{}", v.path, v.title, live_cleanup(feature)))
        .unwrap_or_default();
    format!(
        "You are building {id}: {title}.\n\n\
         Approved spec:\n{spec}\n\n\
         {design}Work directly in this folder. It is a git worktree on its own branch. Do not commit; Threadline records your changes.\n\
         To check a desktop app (not a web page) on this Mac, drive it with the `threadline-computer` command (`threadline-computer help`); I'm asked before each app is used.\n\
         Keep replies short: say what you changed and anything you need from me.\n\n\
         {notes}\n\n\
         My message:\n{message}{reminder}",
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
        notes = tl_core::notes::NOTES_CONTRACT,
        reminder = criteria_reminder(feature),
    )
}

/// A conversation that started elsewhere (another folder, a fork, a session from the terminal) goes on in this feature's folder.
pub fn carried(feature: &FeatureView, folder: &str, message: &str) -> String {
    format!(
        "We're continuing our conversation as {id}: {title}. From now on, work only in this folder: {folder}. \
         It is a git worktree on its own branch; paths you used before may point somewhere else. Do not commit; Threadline records your changes.\n\n\
         My message:\n{message}{reminder}",
        id = feature.id,
        title = feature.title,
        reminder = criteria_reminder(feature),
    )
}

/// The design set a round is drawn with. `variables` is false for a set with no tokens yet, `alone` when the repository has no other set.
pub struct DrawnWith {
    pub name: String,
    pub notes: String,
    pub variables: bool,
    pub alone: bool,
}

fn set_lines(set: Option<&DrawnWith>, drawn: bool) -> Vec<String> {
    let Some(set) = set else { return Vec::new() };
    let mut lines = vec![if set.alone {
        format!("Design system: {}.", set.name)
    } else {
        format!("Design set: {}. This repository has more than one design system; use this one and no other.", set.name)
    }];
    if set.variables && drawn {
        lines.push(
            "Declare the set's tokens once, in `:root` in the option's <style>, with their exact names and values, and write `var(--name)` wherever a token covers the value. \
             Don't hard-code a colour, size, radius or shadow that a token covers: the same option is shown under other design sets by swapping those variables."
                .to_string(),
        );
    }
    if !set.notes.trim().is_empty() {
        lines.push(format!("Notes on this set's components:\n{}", set.notes.trim()));
    }
    lines
}

/// `live` means the app has a preview: options are built as real pages and screenshotted, not drawn.
#[allow(clippy::too_many_arguments)]
pub fn design(feature: &FeatureView, dir: &str, previous: Option<&str>, brief: &str, sources: &DesignSources, references: &[String], live: bool, set: Option<&DrawnWith>) -> String {
    let mut lines = vec![
        "These options must look like they already belong in this app. Before drawing anything:".to_string(),
        "1. Find the 2-3 existing screens closest to this feature (same kind of user, same area of the navigation) and read their source, plus the layout around them (sidebar, header, page title, content width).".to_string(),
        "2. Draw every option inside that same layout, built from the same components the app uses there, with their real spacing, font sizes, colors, borders and radii. Copy values from the source; don't guess them.".to_string(),
        "3. Don't invent navigation, icons, colors or components the app doesn't have. If something new is truly needed, make it from existing pieces.".to_string(),
    ];
    if !sources.guides.is_empty() {
        lines.push("Design rules: read these first and follow them; they win over your own taste (layout skeleton, color use, type sizes, tables, empty states):".to_string());
        lines.extend(sources.guides.iter().map(|g| format!("- {g}")));
    }
    lines.push("Use the layout most of the app's screens share (the full navigation, page header and toolbar pattern), not a stripped-down or special-purpose layout, unless the spec says the screen lives elsewhere.".to_string());
    if !sources.libraries.is_empty() {
        lines.push(format!(
            "UI kit: {}. Draw its components the way they actually render (read their styles in node_modules if needed) and keep their names in class names.",
            sources.libraries.join(", ")
        ));
    }
    lines.extend(set_lines(set, !live));
    lines.extend(sources.tokens.iter().map(|t| format!("Design tokens: {t} (use the exact values)")));
    if let Some(c) = &sources.components {
        lines.push(format!("App components: {c}"));
    }
    let shots: Vec<&String> = references.iter().filter(|r| [".png", ".jpg", ".jpeg", ".webp", ".gif"].iter().any(|e| r.to_ascii_lowercase().ends_with(e))).collect();
    if !shots.is_empty() {
        lines.push("Screenshots of the existing app are attached. The options must look like these screens (same shell, density, type and colors):".to_string());
        lines.extend(shots.iter().map(|r| format!("- {r}")));
    }
    lines.push("In each option's <head>, add <meta name=\"threadline:reference\" content=\"path/to/ClosestScreen.tsx\"> naming the existing screens it follows.".to_string());
    let system = lines.join("\n");
    let round = match previous {
        Some(prev) => format!("This is a new round. The previous options are in {prev}. Keep what works and change what the feedback asks for."),
        None => "This is the first round.".to_string(),
    };
    let feedback = if brief.is_empty() { String::new() } else { format!("\n\nMy direction:\n{brief}") };
    let covers_list = feature.criteria.iter().enumerate().map(|(i, c)| format!("  {}. {c}", i + 1)).collect::<Vec<_>>().join("\n");
    if live {
        return format!(
            "You are designing {id}: {title}. Build 3 clearly different options as REAL, temporary pages of this app, so they render with the app's actual layout, components, fonts and styles. Hand-drawn HTML is not enough here.\n\n\
             Approved spec:\n{spec}\n\n\
             {system}\n\n\
             {round}{feedback}\n\n\
             For each option A, B and C:\n\
             - add a temporary page at a route starting with /threadline-preview/ (for example /threadline-preview/{screen_slug}-a), wired up the way this app adds pages, inside the same layout and access guard as the closest existing screen, so it shows the real sidebar and header\n\
             - build it from the app's existing components; put realistic sample data in the option's own file (no API calls, no lorem ipsum)\n\
             - don't change shared code, existing screens or routes; keep each option's code in new files only\n\
             Then write {dir}/options.json, a JSON array like [{{\"key\": \"A\", \"title\": \"A · Inline search\", \"route\": \"/threadline-preview/...\", \"files\": [\"src/...\"], \"covers\": [1, 3]}}]. covers lists which done-when items the option visibly shows:\n{covers_list}\n\
             Don't start the dev server yourself; Threadline runs the app and screenshots each route after you finish. Make sure the pages compile (run the type checker on your new files). Then reply with one short line per option.\n\n{pins}",
            pins = PINS_CONTRACT,
            id = feature.id,
            title = feature.title,
            spec = feature.spec.trim(),
            screen_slug = dir.split('/').nth(2).unwrap_or("screen"),
        );
    }
    format!(
        "You are designing {id}: {title}. Do not build it yet and do not change application code.\n\n\
         Approved spec:\n{spec}\n\n\
         {system}\n\n\
         {round}{feedback}\n\n\
         Make 3 clearly different options for the screen this feature needs. Write each as ONE self-contained HTML file:\n\
         - {dir}/A.html, {dir}/B.html, {dir}/C.html\n\
         - inline <style> only, no scripts, no external URLs, realistic content (no lorem ipsum)\n\
         - a <title> like \"A · Inline search\" naming the idea\n\
         - lay it out for a desktop window about 1280px wide\n\
         {covers}\
         Write the files one at a time so I can watch them appear. Then reply with one short line per option.\n\n{pins}",
        pins = PINS_CONTRACT,
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
        covers = if feature.criteria.is_empty() {
            String::new()
        } else {
            format!(
                "- in <head>, <meta name=\"threadline:covers\" content=\"1,3\"> listing which of these done-when items the option visibly shows:\n{}\n",
                feature.criteria.iter().enumerate().map(|(i, c)| format!("  {}. {c}", i + 1)).collect::<Vec<_>>().join("\n")
            )
        },
    )
}

/// One option rebuilt from an image: real elements a person can go on editing, in the repository's own tokens.
pub fn from_image(feature: &FeatureView, dir: &str, image: &str, note: &str, sources: &DesignSources, set: Option<&DrawnWith>) -> String {
    let mut lines = vec![
        format!("You are designing {}: {}. Do not build it yet and do not change application code.", feature.id, feature.title),
        String::new(),
        format!("Start from this image: {image}"),
        "Open it and look at it before anything else. It may be a screenshot, a photo of a sketch, or an export from another design tool.".to_string(),
        String::new(),
        format!("Rebuild what it shows as ONE self-contained HTML file, {dir}/A.html, that a person can go on editing by hand:"),
        "- every visible part is a real element: text as text, buttons as <button>, fields as <input>, lists and tables as their own elements, each with a class name that says what it is".to_string(),
        "- never embed, link or trace the image itself: no <img> of it, no background image, no canvas, no base64 copy".to_string(),
        "- keep its layout, hierarchy, proportions and wording; where a sketch is rough or a word can't be read, make the tidy version of what was clearly meant".to_string(),
        "- icons become simple inline SVG; photos and illustrations become plain placeholder boxes of the same size".to_string(),
        "- inline <style> only, no scripts, no external URLs".to_string(),
        "- lay it out at the image's own width; when that is unclear, for a desktop window about 1280px wide".to_string(),
        "- a <title> like \"A · Checkout\" naming the screen".to_string(),
    ];
    lines.extend(set_lines(set, true));
    if sources.tokens.is_empty() {
        lines.push("Colors, type and spacing: there are no design tokens here, so take them from the app's existing screens when it has any, else from the image.".to_string());
    } else {
        lines.push("Colors, type, radii and spacing come from the design tokens, not from the image's pixels: for each value in the image use the closest token (declare the tokens you use as CSS variables in :root with their exact values and refer to them with var()). Only where no token is close, keep the image's own value.".to_string());
        lines.extend(sources.tokens.iter().map(|t| format!("Design tokens: {t} (use the exact values)")));
    }
    if !sources.guides.is_empty() {
        lines.push("Design rules to follow where the image leaves a choice:".to_string());
        lines.extend(sources.guides.iter().map(|g| format!("- {g}")));
    }
    if !sources.libraries.is_empty() {
        lines.push(format!("UI kit: {}. Where the image shows one of its components, draw it the way the kit renders it and keep its name in the class name.", sources.libraries.join(", ")));
    }
    if let Some(c) = &sources.components {
        lines.push(format!("App components: {c}"));
    }
    if !feature.spec.trim().is_empty() {
        lines.push(String::new());
        lines.push(format!("Approved spec, for what the screen is for (the image decides how it looks):\n{}", feature.spec.trim()));
    }
    if !note.trim().is_empty() {
        lines.push(String::new());
        lines.push(format!("My direction:\n{}", note.trim()));
    }
    lines.push(String::new());
    lines.push("Then reply with one short line saying what you rebuilt and anything you had to guess.".to_string());
    lines.push(String::new());
    lines.push(PINS_CONTRACT.to_string());
    lines.join("\n")
}

/// One option changes; the others and the app's own screens stay as they are.
pub fn revision(feature: &FeatureView, variant: &DesignVariant, new_path: &str, brief: &str, sources: &DesignSources, set: Option<&DrawnWith>) -> String {
    let mut rules = if sources.guides.is_empty() {
        String::new()
    } else {
        format!("Design rules to keep following:\n{}\n\n", sources.guides.iter().map(|g| format!("- {g}")).collect::<Vec<_>>().join("\n"))
    };
    let with = set_lines(set, variant.route.is_none());
    if !with.is_empty() {
        rules.push_str(&with.join("\n"));
        rules.push('\n');
        rules.extend(sources.tokens.iter().map(|t| format!("Design tokens: {t} (use the exact values)\n")));
        rules.push('\n');
    }
    let how = match &variant.route {
        Some(route) => format!(
            "Option {key} is a real, temporary page of this app at {route}, built from: {files}.\n\
             Change only those files. Don't change shared code, other options or existing screens. Make sure it still compiles (run the type checker on those files). Don't start the dev server; Threadline screenshots {route} again after you finish.",
            key = variant.key,
            files = if variant.files.is_empty() { "its own files".to_string() } else { variant.files.join(", ") },
        ),
        None => format!(
            "The current version is {current}. Write the revised option to {new_path} as ONE self-contained HTML file: start from a copy of the current file, keep inline <style> only, no scripts, no external URLs, the same <title>, and update <meta name=\"threadline:covers\"> if what it shows changes. Don't edit the current file, the other options or any application code.",
            current = variant.path,
        ),
    };
    format!(
        "You are revising ONE design option for {id}: {title}. Change only option {key} ({vtitle}), and only as I ask; keep everything else about it.\n\n\
         Approved spec:\n{spec}\n\n\
         {rules}{how}\n\n\
         My request for option {key}:\n{brief}\n\n\
         {pins}\n\n\
         Then reply with one short line saying what changed.",
        id = feature.id,
        title = feature.title,
        key = variant.key,
        vtitle = variant.title,
        spec = feature.spec.trim(),
        pins = PINS_CONTRACT,
    )
}

const CRITERIA_FORMAT: &str = "```criteria\n[{\"id\": \"<the item's id>\", \"criterion\": \"<the item, as written>\", \"status\": \"done\" | \"partial\" | \"todo\", \"note\": \"<one short line>\"}]\n```";

/// The items an agent reports on, each with the id it echoes back. Lines nested under an item explain it; they are not items.
fn criteria_items(feature: &FeatureView) -> String {
    let mut out = Vec::new();
    for item in &feature.done_when.items {
        out.push(format!("- [{}] {}", item.id, item.text));
        out.extend(item.details.iter().map(|d| format!("    {d}")));
    }
    out.join("\n")
}

pub fn criteria_reminder(feature: &FeatureView) -> String {
    if feature.criteria.is_empty() {
        return String::new();
    }
    format!(
        "\n\n(When you finish, end your reply with a criteria block with exactly one entry for each of these {n} \"Done when\" items, and none for the lines nested under them:\n{items}\n{CRITERIA_FORMAT}{language})",
        n = feature.done_when.total,
        items = criteria_items(feature),
        language = reader_language(tl_core::i18n::korean()),
    )
}

/// What the person reads comes back in the app's language. Section names and block keys stay as Threadline parses them.
fn reader_language(korean: bool) -> &'static str {
    if korean {
        "\nWrite what the person reads (sentences, notes, questions, answer options, decisions) in Korean. Keep code, paths, `## ` section names and the keys of each block exactly as given."
    } else {
        ""
    }
}

pub fn review(feature: &FeatureView) -> String {
    format!(
        "Review the spec for {id}: {title}. Read the code it touches so your questions are concrete. Do not change any files.\n\n\
         Spec:\n{spec}\n\n\
         Find the gaps that would make you guess while building: unclear behavior, edge cases, missing \"Done when\" items, and decisions the spec doesn't make.\n\
         Ask at most 5 questions. Each has 2 to 4 short answers to pick from, with the one you'd recommend first.\n\
         Reply with one or two sentences, then end with:\n\
         ```questions\n[{{\"id\": \"q1\", \"question\": \"...\", \"options\": [\"...\", \"...\"]}}]\n```\n\
         If nothing is unclear, return an empty list.{language}",
        language = reader_language(tl_core::i18n::korean()),
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
    )
}

/// Turns a one-line request into a whole spec the person only has to edit.
pub fn draft(feature: &FeatureView, map: &tl_core::map::FeatureMap) -> String {
    let screens: Vec<String> = map
        .areas
        .iter()
        .flat_map(|a| a.screens.iter().map(move |s| format!("- {} ({}, {}): {}", s.name, a.name, s.route, s.journeys.iter().map(|j| j.name.as_str()).collect::<Vec<_>>().join("; "))))
        .collect();
    let screens = if screens.is_empty() { "(no map yet)".to_string() } else { screens.join("\n") };
    format!(
        "Draft the spec for {id}: {title}. Read the code it touches so the spec is concrete. Do not change any files.\n\n\
         The request:\n{request}\n\n\
         Screens on the app's map (name, area, route: journeys):\n{screens}\n\n\
         Write the whole spec in plain, short sentences, so the person only edits it. Use exactly these sections, in this order: \
         the title on the first line, then ## Problem, ## Who it's for, ## Done when (checkable items), ## Out of scope, \
         {across}## Screens (one per line, using the map's screen names; prefix a screen that doesn't exist yet with \"New: \"), \
         ## Journeys (one line each: name: steps; what passes), ## Risks.\n\
         Reply with one sentence, then the spec in a block:\n```spec\n<the spec in Markdown>\n```\n\
         then the decisions only the person can make, at most 5, each with 2 to 4 short answers, the one you'd recommend first:\n\
         ```questions\n[{{\"id\": \"q1\", \"question\": \"...\", \"options\": [\"...\", \"...\"]}}]\n```{language}",
        language = reader_language(tl_core::i18n::korean()),
        id = feature.id,
        title = feature.title,
        request = feature.spec.trim(),
        across = if feature.planned.is_empty() && feature.linked.is_empty() { "" } else { ACROSS_REPOS },
    )
}

const ACROSS_REPOS: &str = "## Shared API (what the repositories agree on before any of them is built: method and path, request and response fields, errors; \
     say \"No API change\" when none is needed), ## Work by repository (a ### heading with each repository's name, then its tasks as bullets; \
     write \"Nothing to change\" under one this feature doesn't touch), ";

pub fn ask(feature: &FeatureView, question: &str) -> String {
    format!(
        "Answer my question about the spec for {id}: {title}. Read the code it touches if that helps. Do not change any files.\n\n\
         Spec:\n{spec}\n\n\
         My question:\n{question}\n\n\
         Answer in a few short sentences. If the answer means the spec should change, end with at most 3 lines to add:\n\
         ```suggestions\n[{{\"kind\": \"criterion\" | \"decision\", \"text\": \"<one line, as it should read in the spec>\"}}]\n```\n\
         \"criterion\" is a new \"Done when\" item; \"decision\" is a choice the spec should record. Leave the block out when the spec needs no change.{language}",
        language = reader_language(tl_core::i18n::korean()),
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
    )
}

pub fn verify(feature: &FeatureView) -> String {
    let items = criteria_items(feature);
    format!(
        "Check whether the work on this branch meets each \"Done when\" item of {id}: {title}. Read the code, and run the tests or the app if that helps. Do not change any files.\n\n\
         Done when ({n} items; indented lines explain the item above them):\n{items}\n\n\
         Reply with a short summary, then end with one entry per item:\n{CRITERIA_FORMAT}{language}",
        language = reader_language(tl_core::i18n::korean()),
        n = feature.done_when.total,
        id = feature.id,
        title = feature.title,
    )
}

/// After a design is approved mid-build, the next message tells the agent to follow it.
pub fn design_update(feature: &FeatureView) -> String {
    match feature.design.as_ref().and_then(|d| d.approved.as_ref()) {
        Some(v) if feature.design_to_build => format!(
            "(The design for this feature changed. Follow the approved design in {} ({}): compare the running screens with it and change the code until they match, using the project's components and design tokens.)\n\n{}",
            v.path,
            v.title,
            live_cleanup(feature)
        ),
        _ => String::new(),
    }
}

/// A real-page option is code already: reuse it, and remove every option's temporary page.
fn live_cleanup(feature: &FeatureView) -> String {
    let Some(design) = feature.design.as_ref() else { return String::new() };
    let Some(approved) = design.approved.as_ref().filter(|v| !v.files.is_empty()) else { return String::new() };
    let mut temporary: Vec<&str> = design.rounds.iter().flat_map(|r| r.variants.iter()).flat_map(|v| v.files.iter().map(String::as_str)).collect();
    temporary.sort_unstable();
    temporary.dedup();
    format!(
        "That option was built as a real page at {} from {}. Start from its code for the real screen at its proper route, then delete every temporary option page under /threadline-preview/ and its files:\n{}\n\n",
        approved.route.as_deref().unwrap_or("its route"),
        approved.files.join(", "),
        temporary.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")
    )
}

/// What the last run did, for a session that can't pick it up itself (another account, or an agent that doesn't resume).
pub fn handoff(feature: &FeatureView, events: &[tl_core::Event]) -> String {
    use tl_core::EventKind;
    let clip = |s: &str, n: usize| -> String {
        let s = s.trim();
        if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>().trim_end()) }
    };
    let asked: Vec<String> = events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::MessageSent { text } => Some(clip(text, 400)),
            _ => None,
        })
        .collect();
    let said: Vec<&str> = events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::AgentText { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let mut lines = vec!["The previous session stopped at its plan limit and can't be resumed here. What happened so far:".to_string()];
    let recent: Vec<&String> = asked.iter().rev().take(4).rev().collect();
    if !recent.is_empty() {
        lines.push("Recent requests:".into());
        lines.extend(recent.iter().map(|m| format!("- {m}")));
    }
    if !feature.files.is_empty() {
        lines.push("Files changed so far (already in this folder):".into());
        lines.extend(feature.files.iter().take(30).map(|f| format!("- {} (+{} −{})", f.path, f.added, f.removed)));
    }
    if let Some(last) = said.last() {
        lines.push(format!("Its last words:\n{}", clip(last, 1200)));
    }
    lines.push("Check the files before you change them, then go on where it stopped.".into());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{from_image, handoff, set_lines, DrawnWith};

    #[test]
    fn korean_readers_get_korean_notes_and_the_formats_stay() {
        assert_eq!(super::reader_language(false), "");
        let ko = super::reader_language(true);
        assert!(ko.contains("in Korean") && ko.contains("section names"), "{ko}");
    }

    #[test]
    fn every_prompt_built_for_a_feature_is_recognised_as_threadlines() {
        use tl_core::system_text::{sent_prompt, SentPrompt};
        let id = FeatureId::from_number(7);
        let ev = |seq: i64, kind: EventKind| Event { seq, feature_id: id.clone(), at_ms: seq, v: 1, kind };
        let spec = "Export orders\n\n## Done when\n- Orders export as CSV\n";
        let feature = tl_core::FeatureView::project(&id, &[ev(1, EventKind::FeatureCreated { title: "Export".into(), description: spec.into() })]).expect("feature");
        let sources = tl_core::DesignSources { tokens: vec![], components: None, libraries: vec![], guides: vec![] };
        let kind = |text: String| sent_prompt(&text).map(|s| (s.kind, s.own));
        assert_eq!(kind(super::draft(&feature, &tl_core::map::FeatureMap::default())), Some((SentPrompt::SpecDraft, None)));
        assert_eq!(kind(super::review(&feature)), Some((SentPrompt::SpecReview, None)));
        assert_eq!(kind(super::verify(&feature)), Some((SentPrompt::Verify, None)));
        assert_eq!(kind(super::ask(&feature, "Is a reason required?")), Some((SentPrompt::SpecAnswer, Some("Is a reason required?".into()))));
        assert_eq!(kind(super::first_run(&feature, "Start with the route")), Some((SentPrompt::Build, Some("Start with the route".into()))));
        assert_eq!(kind(super::carried(&feature, "/r/x", "Go on here")), Some((SentPrompt::Carried, Some("Go on here".into()))));
        assert_eq!(kind(super::first_run(&feature, &format!("Go on\n\n{}", handoff(&feature, &[])))), Some((SentPrompt::Build, Some("Go on".into()))));
        assert_eq!(kind(format!("Add a column{}", super::criteria_reminder(&feature))), Some((SentPrompt::Wrapped, Some("Add a column".into()))));
        for live in [false, true] {
            assert_eq!(kind(super::design(&feature, "threadline/designs/x/v1", None, "", &sources, &[], live, None)), Some((SentPrompt::Design, None)));
        }
        assert_eq!(kind(from_image(&feature, "d", "/tmp/a.png", "", &sources, None)), Some((SentPrompt::Design, None)));
        let variant = tl_core::DesignVariant { key: "A".into(), title: "A · Inline".into(), path: "threadline/designs/x/v1/A.html".into(), covers: Vec::new(), route: None, files: Vec::new() };
        assert_eq!(kind(super::revision(&feature, &variant, "threadline/designs/x/v2/A.html", "Bigger title", &sources, None)), Some((SentPrompt::DesignRevision, None)));
    }

    #[test]
    fn prompts_list_done_when_items_with_their_ids_and_details() {
        let id = FeatureId::from_number(7);
        let ev = |seq: i64, kind: EventKind| Event { seq, feature_id: id.clone(), at_ms: seq, v: 1, kind };
        let spec = "Export orders\n\n## Done when\n- Orders export as CSV\n  - One row per order\n- A large export streams\n";
        let feature = tl_core::FeatureView::project(&id, &[ev(1, EventKind::FeatureCreated { title: "Export".into(), description: spec.into() })]).expect("feature");
        let first = &feature.done_when.items[0].id;
        for text in [super::verify(&feature), super::criteria_reminder(&feature)] {
            assert!(text.contains(&format!("- [{first}] Orders export as CSV\n    One row per order\n")), "{text}");
            assert!(text.contains("2 "), "{text}");
            assert!(text.contains("\"id\""), "{text}");
        }
    }

    #[test]
    fn a_design_from_an_image_is_one_editable_file_in_the_tokens() {
        let id = FeatureId::from_number(7);
        let ev = |seq: i64, kind: EventKind| Event { seq, feature_id: id.clone(), at_ms: seq, v: 1, kind };
        let feature = tl_core::FeatureView::project(&id, &[ev(1, EventKind::FeatureCreated { title: "Checkout".into(), description: "Pay in one step".into() })]).expect("feature");
        let sources = tl_core::DesignSources { tokens: vec!["src/tokens.css".into()], components: Some("src/ui".into()), libraries: vec!["@acme/kit".into()], guides: vec!["docs/DESIGN.md".into()] };
        let text = from_image(&feature, "threadline/designs/checkout/v1", "/r/.threadline/attachments/X-7/paste-1.png", "Keep the summary on the right", &sources, Some(&DrawnWith { name: "Mobile".into(), notes: String::new(), variables: true, alone: false }));
        assert!(text.contains("Design set: Mobile."));
        assert!(text.contains("Start from this image: /r/.threadline/attachments/X-7/paste-1.png"));
        assert!(text.contains("threadline/designs/checkout/v1/A.html"));
        assert!(!text.contains("B.html"), "one design, not three options");
        assert!(text.contains("never embed"));
        assert!(text.contains("Design tokens: src/tokens.css (use the exact values)"));
        assert!(text.contains("closest token"));
        assert!(text.contains("- docs/DESIGN.md") && text.contains("@acme/kit") && text.contains("App components: src/ui"));
        assert!(text.contains("My direction:\nKeep the summary on the right"));
        let bare = from_image(&feature, "d", "/tmp/a.png", " ", &tl_core::DesignSources { tokens: vec![], components: None, libraries: vec![], guides: vec![] }, None);
        assert!(bare.contains("there are no design tokens here") && !bare.contains("My direction"));
    }

    #[test]
    fn a_round_is_told_its_design_set_and_to_draw_with_variables() {
        let set = DrawnWith { name: "Mobile".into(), notes: "  Buttons are 44px tall.\n".into(), variables: true, alone: false };
        let drawn = set_lines(Some(&set), true).join("\n");
        assert!(drawn.starts_with("Design set: Mobile."));
        assert!(drawn.contains("write `var(--name)` wherever a token covers the value"));
        assert!(drawn.ends_with("Notes on this set's components:\nButtons are 44px tall."));
        let real_pages = set_lines(Some(&set), false).join("\n");
        assert!(!real_pages.contains("var(--name)"), "real pages use the app's own code, not variables written by hand");
        let empty = DrawnWith { name: "Blank".into(), notes: String::new(), variables: false, alone: false };
        assert_eq!(set_lines(Some(&empty), true).len(), 1);
        let only = DrawnWith { name: "Acme".into(), notes: String::new(), variables: true, alone: true };
        assert!(set_lines(Some(&only), true)[0] == "Design system: Acme.", "a repository with one system is not told about others");
        assert!(set_lines(None, true).is_empty());
    }
    use tl_core::{Event, EventKind, FeatureId, FileChange, RunId, RunPurpose};

    #[test]
    fn a_handoff_names_the_requests_files_and_last_words() {
        let id = FeatureId::from_number(1);
        let run = RunId::new(&id, 2);
        let ev = |seq: i64, kind: EventKind| Event { seq, feature_id: id.clone(), at_ms: seq, v: 1, kind };
        let events = vec![
            ev(1, EventKind::FeatureCreated { title: "Alerts".into(), description: "Low-stock alerts".into() }),
            ev(2, EventKind::MessageSent { text: "Add the banner".into() }),
            ev(3, EventKind::RunStarted { run_id: run.clone(), agent: "codex".into(), branch: "b".into(), worktree: "w".into(), base: "c".into(), purpose: RunPurpose::Build }),
            ev(4, EventKind::AgentText { run_id: run.clone(), text: "Added AlertBanner; next the count.".into() }),
            ev(5, EventKind::FilesChanged { run_id: run.clone(), files: vec![FileChange { path: "src/AlertBanner.tsx".into(), added: 14, removed: 3 }] }),
            ev(6, EventKind::RunFinished { run_id: run, ok: false, summary: Some("usage limit".into()), duration_ms: 1, cost_usd: None, end: None }),
        ];
        let feature = tl_core::FeatureView::project(&id, &events).expect("feature");
        let text = handoff(&feature, &events);
        assert!(text.contains("- Add the banner"));
        assert!(text.contains("src/AlertBanner.tsx (+14 −3)"));
        assert!(text.contains("Added AlertBanner; next the count."));
    }
}
