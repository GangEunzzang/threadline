//! Shortcut changes the person made, kept in the app data folder as `keybindings.json`.
use std::path::Path;
use tl_api::Keybindings;

const FILE: &str = "keybindings.json";

pub fn load(data_dir: &Path) -> Keybindings {
    std::fs::read_to_string(data_dir.join(FILE)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(data_dir: &Path, bindings: &Keybindings) -> Result<Keybindings, String> {
    let bad = |k: &String, v: &Option<String>| k.is_empty() || k.len() > 64 || v.as_ref().is_some_and(|c| c.is_empty() || c.len() > 40);
    if bindings.len() > 200 || bindings.iter().any(|(k, v)| bad(k, v)) {
        return Err(tl_core::t!("Those shortcuts couldn't be saved.", "단축키를 저장하지 못했어요."));
    }
    let json = serde_json::to_string_pretty(bindings).map_err(|e| e.to_string())?;
    std::fs::write(data_dir.join(FILE), json).map_err(|e| e.to_string())?;
    Ok(bindings.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_changes_and_refuses_junk() {
        let dir = std::env::temp_dir().join(format!("tl-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        assert!(load(&dir).is_empty());
        let mut b = Keybindings::new();
        b.insert("palette".into(), Some("Mod+P".into()));
        b.insert("back".into(), None);
        save(&dir, &b).expect("saves");
        assert_eq!(load(&dir), b);
        b.insert(String::new(), None);
        assert!(save(&dir, &b).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
