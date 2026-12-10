use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tl_core::{MachinePrefs, MachineView};

/// This Mac's settings, and the `caffeinate` held while the Mac should stay awake.
pub struct Machine {
    file: PathBuf,
    prefs: Mutex<MachinePrefs>,
    caffeinate: Mutex<Option<Child>>,
    awake: AtomicBool,
}

impl Machine {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("machine.json");
        let prefs = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Self { file, prefs: Mutex::new(prefs), caffeinate: Mutex::new(None), awake: AtomicBool::new(false) }
    }

    pub fn prefs(&self) -> MachinePrefs {
        self.prefs.lock().map(|p| *p).unwrap_or_default()
    }

    pub fn view(&self) -> MachineView {
        MachineView { prefs: self.prefs(), awake: self.awake.load(Ordering::Relaxed) }
    }

    pub fn save(&self, prefs: MachinePrefs) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&prefs).map_err(|e| e.to_string())?;
        std::fs::write(&self.file, json).map_err(|e| e.to_string())?;
        if let Ok(mut p) = self.prefs.lock() {
            *p = prefs;
        }
        Ok(())
    }

    /// Starts or ends `caffeinate` to match the setting and how many agents are working.
    pub fn keep_awake(&self, running: usize) {
        let wanted = self.prefs().keep_awake.wanted(running);
        let Ok(mut held) = self.caffeinate.lock() else { return };
        if let Some(child) = held.as_mut()
            && child.try_wait().ok().flatten().is_some()
        {
            *held = None;
        }
        match (wanted, held.is_some()) {
            (true, false) => *held = start_caffeinate(),
            (false, true) => {
                if let Some(mut child) = held.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            _ => {}
        }
        self.awake.store(held.is_some(), Ordering::Relaxed);
    }

    pub fn watch(self: &Arc<Self>, running: impl Fn() -> usize + Send + 'static) {
        let machine = self.clone();
        std::thread::spawn(move || loop {
            machine.keep_awake(running());
            std::thread::sleep(Duration::from_secs(3));
        });
    }
}

/// `-w` ties it to this process, so it ends with the daemon even if the daemon is killed.
fn start_caffeinate() -> Option<Child> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    Command::new("/usr/bin/caffeinate")
        .args(["-i", "-s", "-w", &std::process::id().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tl_core::{KeepAwake, UserTools};

    #[test]
    fn prefs_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("tl-machine-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("test files");
        let machine = Machine::load(&dir);
        assert_eq!(machine.prefs(), MachinePrefs::default());
        machine.save(MachinePrefs { keep_awake: KeepAwake::Off, user_tools: UserTools::All, allow_user_mcp: true, parallel_agents: 5, start_at_login: true, sleep_after_min: 15 }).expect("test files");
        assert_eq!(Machine::load(&dir).prefs(), MachinePrefs { keep_awake: KeepAwake::Off, user_tools: UserTools::All, allow_user_mcp: true, parallel_agents: 5, start_at_login: true, sleep_after_min: 15 });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn caffeinate_runs_only_while_wanted() {
        let dir = std::env::temp_dir().join(format!("tl-awake-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("test files");
        let machine = Machine::load(&dir);
        machine.keep_awake(0);
        assert!(!machine.view().awake, "no agents, nothing held");
        machine.keep_awake(1);
        assert!(machine.view().awake);
        machine.keep_awake(0);
        assert!(!machine.view().awake);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
