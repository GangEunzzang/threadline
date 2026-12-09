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
