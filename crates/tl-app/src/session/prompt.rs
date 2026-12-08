use tl_core::{DesignSources, FeatureView};

pub fn first_run(feature: &FeatureView, message: &str) -> String {
    let design = feature
        .design
        .as_ref()
        .and_then(|d| d.approved.as_ref())
        .map(|v| format!("Approved design: {} ({}). Build the screen to match it, using the project's real components and styles.\n\n", v.path, v.title))
        .unwrap_or_default();
    format!(
        "You are building {id}: {title}.\n\n\
         Approved spec:\n{spec}\n\n\
         {design}Work directly in this folder. It is a git worktree on its own branch. Do not commit; Threadline records your changes.\n\
         Keep replies short: say what you changed and anything you need from me.\n\n\
         My message:\n{message}{reminder}",
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
        reminder = criteria_reminder(feature),
    )
}

pub fn design(feature: &FeatureView, dir: &str, previous: Option<&str>, brief: &str, sources: &DesignSources) -> String {
    let system = if sources.tokens.is_empty() && sources.components.is_none() {
        "No design tokens were found. Match the look of the existing screens: read the main stylesheet and a few screens first.".to_string()
    } else {
        let mut lines = vec!["Read the design system first and use its exact values (colors, fonts, sizes, spacing, radii):".to_string()];
        lines.extend(sources.tokens.iter().map(|t| format!("- tokens: {t}")));
        if let Some(c) = &sources.components {
            lines.push(format!("- components: {c} (draw them as they look, with the same names)"));
        }
        lines.join("\n")
    };
    let round = match previous {
        Some(prev) => format!("This is a new round. The previous options are in {prev}. Keep what works and change what the feedback asks for."),
        None => "This is the first round.".to_string(),
    };
    let feedback = if brief.is_empty() { String::new() } else { format!("\n\nMy direction:\n{brief}") };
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
         Write the files one at a time so I can watch them appear. Then reply with one short line per option.",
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

const CRITERIA_FORMAT: &str = "```criteria\n[{\"criterion\": \"<the item, as written>\", \"status\": \"done\" | \"partial\" | \"todo\", \"note\": \"<one short line>\"}]\n```";

pub fn criteria_reminder(feature: &FeatureView) -> String {
    if feature.criteria.is_empty() {
        return String::new();
    }
    format!("\n\n(When you finish, end your reply with a criteria block for each \"Done when\" item:\n{CRITERIA_FORMAT})")
}

pub fn review(feature: &FeatureView) -> String {
    format!(
        "Review the spec for {id}: {title}. Read the code it touches so your questions are concrete. Do not change any files.\n\n\
         Spec:\n{spec}\n\n\
         Find the gaps that would make you guess while building: unclear behavior, edge cases, missing \"Done when\" items, and decisions the spec doesn't make.\n\
         Ask at most 5 questions. Each has 2 to 4 short answers to pick from, with the one you'd recommend first.\n\
         Reply with one or two sentences, then end with:\n\
         ```questions\n[{{\"id\": \"q1\", \"question\": \"...\", \"options\": [\"...\", \"...\"]}}]\n```\n\
         If nothing is unclear, return an empty list.",
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
    )
}

pub fn verify(feature: &FeatureView) -> String {
    let items = feature.criteria.iter().map(|c| format!("- {c}")).collect::<Vec<_>>().join("\n");
    format!(
        "Check whether the work on this branch meets each \"Done when\" item of {id}: {title}. Read the code, and run the tests or the app if that helps. Do not change any files.\n\n\
         Done when:\n{items}\n\n\
         Reply with a short summary, then end with:\n{CRITERIA_FORMAT}",
        id = feature.id,
        title = feature.title,
    )
}

/// After a design is approved mid-build, the next message tells the agent to follow it.
pub fn design_update(feature: &FeatureView) -> String {
    match feature.design.as_ref().and_then(|d| d.approved.as_ref()) {
        Some(v) if feature.design_to_build => format!(
            "(The design for this feature changed. Follow the approved design in {} ({}): compare the running screens with it and change the code until they match, using the project's components and design tokens.)\n\n",
            v.path, v.title
        ),
        _ => String::new(),
    }
}
