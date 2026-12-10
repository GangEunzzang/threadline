//! Starts the background service when you log in, through a LaunchAgent the person turns on in Settings.
use std::path::{Path, PathBuf};

const BASE_LABEL: &str = "dev.threadline.daemon";

/// A data folder other than the default gets its own label, so a test copy never replaces the real one.
pub fn label(custom_data_dir: Option<&Path>) -> String {
    match custom_data_dir {
        None => BASE_LABEL.to_string(),
        Some(dir) => {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            dir.hash(&mut h);
            format!("{BASE_LABEL}.{:016x}", h.finish())
        }
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn plist(label: &str, exe: &Path, data_dir: &Path, custom: bool) -> String {
    let env = if custom {
        format!(
            "  <key>EnvironmentVariables</key>\n  <dict>\n    <key>THREADLINE_DATA_DIR</key>\n    <string>{}</string>\n  </dict>\n",
            escape(&data_dir.to_string_lossy())
        )
    } else {
        String::new()
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key>\n  <string>{label}</string>\n  <key>ProgramArguments</key>\n  <array>\n    <string>{exe}</string>\n  </array>\n{env}  <key>RunAtLoad</key>\n  <true/>\n  <key>StandardErrorPath</key>\n  <string>{log}</string>\n</dict>\n</plist>\n",
        label = escape(label),
        exe = escape(&exe.to_string_lossy()),
        log = escape(&data_dir.join("logs").join("daemon.log").to_string_lossy()),
    )
}

fn agents_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("Library").join("LaunchAgents"))
}

/// Writes the LaunchAgent when `on`, else removes it. Written again on every start, so it follows app updates.
pub fn sync(on: bool, data_dir: &Path) -> Result<(), String> {
    let custom = std::env::var_os("THREADLINE_DATA_DIR").is_some();
    let label = label(custom.then_some(data_dir));
    let Some(dir) = agents_dir() else { return Err("no home folder".into()) };
    let file = dir.join(format!("{label}.plist"));
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let text = plist(&label, &exe, data_dir, custom);
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&file, text).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if file.exists() {
        // Not unloaded: that would stop this service and the agents it runs. Without the file it isn't started at the next login.
        std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_data_folder_gets_its_own_label() {
        assert_eq!(label(None), "dev.threadline.daemon");
        let a = label(Some(Path::new("/tmp/a")));
        assert!(a.starts_with("dev.threadline.daemon.") && a != label(Some(Path::new("/tmp/b"))));
    }

    #[test]
    fn the_plist_runs_this_binary_at_login() {
        let text = plist("dev.threadline.daemon", Path::new("/Apps/Thread & line/daemon"), Path::new("/d"), false);
        assert!(text.contains("<string>/Apps/Thread &amp; line/daemon</string>"));
        assert!(text.contains("<key>RunAtLoad</key>\n  <true/>"));
        assert!(!text.contains("THREADLINE_DATA_DIR"));
        assert!(plist("x", Path::new("/e"), Path::new("/tmp/data"), true).contains("<string>/tmp/data</string>"));
    }
}
