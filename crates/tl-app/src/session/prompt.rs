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
         My message:\n{message}",
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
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
         Write the files one at a time so I can watch them appear. Then reply with one short line per option.",
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
    )
}
