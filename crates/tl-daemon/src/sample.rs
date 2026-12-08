use std::fs;
use std::path::{Path, PathBuf};

const FILES: &[(&str, &str)] = &[
    ("index.html", include_str!("../sample/todo/index.html")),
    ("tokens.css", include_str!("../sample/todo/tokens.css")),
    ("style.css", include_str!("../sample/todo/style.css")),
    ("todo.js", include_str!("../sample/todo/todo.js")),
    ("app.js", include_str!("../sample/todo/app.js")),
    ("todo.test.js", include_str!("../sample/todo/todo.test.js")),
    ("package.json", include_str!("../sample/todo/package.json")),
    ("README.md", include_str!("../sample/todo/README.md")),
    ("threadline/config.json", include_str!("../sample/todo/threadline/config.json")),
];

pub const FEATURE: &str = "Let people mark a todo as done\n\nPeople lose track of what they finished.\n\n## Done when\n- Clicking a todo marks it done and crosses it out\n- Clicking it again undoes that\n- The list shows how many are left\n\n## Out of scope\n- Saving todos between visits\n";

/// Each call makes a fresh copy, so trying the sample twice starts clean.
pub fn create(data_dir: &Path) -> Result<PathBuf, String> {
    let root = data_dir.join("samples");
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let n = (1..1000).find(|n| !root.join(format!("sample-todos-{n}")).exists()).ok_or("Too many sample projects. Delete some from the samples folder in Threadline's data folder.")?;
    let dir = root.join(format!("sample-todos-{n}"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, body) in FILES {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, body).map_err(|e| e.to_string())?;
    }
    tl_git::init_repo(&dir, "Sample todo app").map_err(|e| e.to_string())?;
    Ok(dir)
}
