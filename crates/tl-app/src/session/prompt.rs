use tl_core::FeatureView;

pub fn first_run(feature: &FeatureView, message: &str) -> String {
    format!(
        "You are building {id}: {title}.\n\n\
         Approved spec:\n{spec}\n\n\
         Work directly in this folder. It is a git worktree on its own branch. Do not commit; Threadline records your changes.\n\
         Keep replies short: say what you changed and anything you need from me.\n\n\
         My message:\n{message}",
        id = feature.id,
        title = feature.title,
        spec = feature.spec.trim(),
    )
}
