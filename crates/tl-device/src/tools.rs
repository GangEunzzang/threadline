//! The command-line tools a device is driven with: `xcrun simctl` and `idb` for iOS simulators, `adb` for Android.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use tl_core::device::{self, DeviceInfo, DevicePlatform, UiNode};

const QUICK: Duration = Duration::from_secs(8);
const SLOW: Duration = Duration::from_secs(120);

fn extra_dirs() -> Vec<PathBuf> {
    if let Ok(dirs) = std::env::var("THREADLINE_TOOL_DIRS") {
        return std::env::split_paths(&dirs).filter(|d| !d.as_os_str().is_empty()).collect();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut dirs: Vec<PathBuf> = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].iter().map(PathBuf::from).collect();
    dirs.extend(["Library/Android/sdk/platform-tools", "Library/Android/sdk/emulator", ".local/bin"].iter().map(|d| home.join(d)));
    dirs
}

fn locate(bin: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(extra_dirs());
    dirs.into_iter().map(|d| d.join(bin)).find(|p| p.is_file())
}

/// Runs a tool and answers with what it printed, or with the first line of what went wrong.
fn run(program: &Path, args: &[&str], limit: Duration) -> Result<Vec<u8>, String> {
    let name = program.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let child = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{name} didn't start: {e}"))?;
    let pid = child.id();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    match rx.recv_timeout(limit) {
        Ok(Ok(out)) if out.status.success() => Ok(out.stdout),
        Ok(Ok(out)) => {
            let said = String::from_utf8_lossy(if out.stderr.is_empty() { &out.stdout } else { &out.stderr }).lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
            Err(if said.is_empty() { format!("{name} {} failed.", args.first().copied().unwrap_or("")) } else { format!("{name}: {said}") })
        }
        Ok(Err(e)) => Err(format!("{name}: {e}")),
        Err(_) => {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
            Err(format!("{name} {} didn't answer in {} s.", args.first().copied().unwrap_or(""), limit.as_secs()))
        }
    }
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Where each tool is on this Mac right now.
#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub xcrun: Option<PathBuf>,
    pub idb: Option<PathBuf>,
    pub adb: Option<PathBuf>,
    pub emulator: Option<PathBuf>,
    pub avds: Vec<String>,
    pub brew: bool,
    pub plutil: Option<PathBuf>,
}

impl Tools {
    /// `THREADLINE_DEVICE_TOOL_DIRS` replaces every place the tools are looked for, so a test run can't reach a real device.
    pub fn find() -> Self {
        let only: Option<Vec<PathBuf>> = std::env::var_os("THREADLINE_DEVICE_TOOL_DIRS").map(|d| std::env::split_paths(&d).filter(|p| !p.as_os_str().is_empty()).collect());
        let find = |bin: &str| match &only {
            Some(dirs) => dirs.iter().map(|d| d.join(bin)).find(|p| p.is_file()),
            None => locate(bin),
        };
        let sdk = if only.is_some() { None } else { tl_core::android::find_sdk() };
        let sdk_tool = |name: &str| sdk.as_deref().and_then(|s| tl_core::android::sdk_tool(s, name)).or_else(|| find(name));
        let emulator = sdk_tool("emulator");
        // `/usr/bin/xcrun` with no developer tools installed opens macOS's install dialog instead of answering.
        let xcrun = find("xcrun").filter(|p| p != Path::new("/usr/bin/xcrun") || run(Path::new("/usr/bin/xcode-select"), &["-p"], QUICK).is_ok());
        Self {
            xcrun,
            idb: find("idb"),
            adb: sdk_tool("adb"),
            avds: if emulator.is_some() { tl_core::android::avds_in(&tl_core::android::avd_home()) } else { Vec::new() },
            emulator,
            brew: find("brew").is_some(),
            plutil: find("plutil"),
        }
    }

    fn need<'a>(&self, tool: &'a Option<PathBuf>, name: &str) -> Result<&'a Path, String> {
        tool.as_deref().ok_or_else(|| format!("`{name}` isn't installed on this Mac. The Device pane offers to install it."))
    }

    fn adb(&self, d: &DeviceInfo, args: &[&str], limit: Duration) -> Result<Vec<u8>, String> {
        let mut all = vec!["-s", d.id.as_str()];
        all.extend_from_slice(args);
        run(self.need(&self.adb, "adb")?, &all, limit)
    }

    fn simctl(&self, args: &[&str], limit: Duration) -> Result<Vec<u8>, String> {
        let mut all = vec!["simctl"];
        all.extend_from_slice(args);
        run(self.need(&self.xcrun, "xcrun")?, &all, limit)
    }

    fn idb(&self, d: &DeviceInfo, args: &[&str]) -> Result<Vec<u8>, String> {
        let mut all = args.to_vec();
        all.extend_from_slice(&["--udid", d.id.as_str()]);
        run(self.need(&self.idb, "idb")?, &all, QUICK)
    }

    /// Simulators with an installed runtime and Android devices that answer, booted ones first.
    pub fn devices(&self) -> Vec<DeviceInfo> {
        let mut list = Vec::new();
        if self.xcrun.is_some()
            && let Ok(out) = self.simctl(&["list", "devices"], QUICK)
        {
            list.extend(device::parse_simulators(&text(out)));
        }
        if let Some(adb) = &self.adb
            && let Ok(out) = run(adb, &["devices", "-l"], QUICK)
        {
            list.extend(device::parse_adb_devices(&text(out)));
        }
        list.sort_by_key(|d| !d.booted);
        list
    }

    /// The screen's short and long side in the units taps are sent in.
    pub fn screen(&self, d: &DeviceInfo) -> Option<(f64, f64)> {
        let (w, h) = match d.platform {
            DevicePlatform::Ios => device::parse_idb_screen(&text(self.idb(d, &["describe", "--json"]).ok()?))?,
            DevicePlatform::Android => device::parse_wm_size(&text(self.adb(d, &["shell", "wm", "size"], QUICK).ok()?))?,
        };
        Some((w.min(h), w.max(h)))
    }

    pub fn screenshot(&self, d: &DeviceInfo, scratch: &Path) -> Result<Vec<u8>, String> {
        match d.platform {
            DevicePlatform::Ios => {
                // The live picture and an agent may both ask at once: each has a file of its own.
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let file = scratch.join(format!("{}-{}.jpg", d.id, NEXT.fetch_add(1, Ordering::Relaxed)));
                let path = file.to_string_lossy().into_owned();
                self.simctl(&["io", &d.id, "screenshot", "--type=jpeg", &path], QUICK)?;
                let bytes = std::fs::read(&file).map_err(|e| format!("The screenshot couldn't be read: {e}"))?;
                let _ = std::fs::remove_file(&file);
                Ok(bytes)
            }
            DevicePlatform::Android => self.adb(d, &["exec-out", "screencap", "-p"], QUICK),
        }
    }

    pub fn tap(&self, d: &DeviceInfo, x: f64, y: f64, hold_ms: Option<u32>) -> Result<(), String> {
        let (x, y) = (format!("{x:.0}"), format!("{y:.0}"));
        match (d.platform, hold_ms) {
            (DevicePlatform::Ios, None) => self.idb(d, &["ui", "tap", &x, &y]),
            (DevicePlatform::Ios, Some(ms)) => self.idb(d, &["ui", "tap", &x, &y, "--duration", &format!("{:.2}", f64::from(ms) / 1000.0)]),
            (DevicePlatform::Android, None) => self.adb(d, &["shell", "input", "tap", &x, &y], QUICK),
            (DevicePlatform::Android, Some(ms)) => self.adb(d, &["shell", "input", "swipe", &x, &y, &x, &y, &ms.to_string()], QUICK),
        }
        .map(|_| ())
    }

    pub fn swipe(&self, d: &DeviceInfo, from: (f64, f64), to: (f64, f64), ms: u32) -> Result<(), String> {
        let n = |v: f64| format!("{v:.0}");
        let (x1, y1, x2, y2) = (n(from.0), n(from.1), n(to.0), n(to.1));
        match d.platform {
            DevicePlatform::Ios => self.idb(d, &["ui", "swipe", &x1, &y1, &x2, &y2, "--duration", &format!("{:.2}", f64::from(ms) / 1000.0)]),
            DevicePlatform::Android => self.adb(d, &["shell", "input", "swipe", &x1, &y1, &x2, &y2, &ms.to_string()], QUICK),
        }
        .map(|_| ())
    }

    pub fn text(&self, d: &DeviceInfo, typed: &str) -> Result<(), String> {
        match d.platform {
            DevicePlatform::Ios => self.idb(d, &["ui", "text", typed]),
            DevicePlatform::Android => self.adb(d, &["shell", "input", "text", &device::adb_text(typed)], QUICK),
        }
        .map(|_| ())
    }

    pub fn button(&self, d: &DeviceInfo, name: &str) -> Result<(), String> {
        match d.platform {
            DevicePlatform::Ios => match (name, device::ios_button(name)) {
                ("enter", _) => self.idb(d, &["ui", "key", "40"]),
                ("backspace", _) => self.idb(d, &["ui", "key", "42"]),
                (_, Some(button)) => self.idb(d, &["ui", "button", button]),
                _ => Err(format!("A simulator has no {name} button that idb can press. It has home, lock, side, siri, enter and backspace.")),
            },
            DevicePlatform::Android => match device::android_key(name) {
                Some(key) => self.adb(d, &["shell", "input", "keyevent", key], QUICK),
                None => Err(format!("Android has no {name} button here. It has home, back, recents, lock, volume_up, volume_down, enter, backspace and menu.")),
            },
        }
        .map(|_| ())
    }

    pub fn rotate(&self, d: &DeviceInfo, landscape: bool) -> Result<(), String> {
        match d.platform {
            DevicePlatform::Ios => Err("simctl and idb can't turn a simulator. Turn it in the Simulator app (⌘← or ⌘→), or change the app's supported orientations.".into()),
            DevicePlatform::Android => {
                self.adb(d, &["shell", "settings", "put", "system", "accelerometer_rotation", "0"], QUICK)?;
                self.adb(d, &["shell", "settings", "put", "system", "user_rotation", if landscape { "1" } else { "0" }], QUICK).map(|_| ())
            }
        }
    }

    pub fn open_url(&self, d: &DeviceInfo, url: &str) -> Result<(), String> {
        match d.platform {
            DevicePlatform::Ios => self.simctl(&["openurl", &d.id, url], QUICK),
            DevicePlatform::Android => self.adb(d, &["shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", &quote(url)], QUICK),
        }
        .map(|_| ())
    }

    pub fn install(&self, d: &DeviceInfo, path: &Path) -> Result<(), String> {
        let path = path.to_string_lossy();
        match d.platform {
            DevicePlatform::Ios => self.simctl(&["install", &d.id, &path], SLOW),
            DevicePlatform::Android => self.adb(d, &["install", "-r", &path], SLOW),
        }
        .map(|_| ())
    }

    pub fn launch(&self, d: &DeviceInfo, app: &str) -> Result<(), String> {
        match d.platform {
            DevicePlatform::Ios => self.simctl(&["launch", &d.id, app], QUICK),
            DevicePlatform::Android => self.adb(d, &["shell", "monkey", "-p", app, "-c", "android.intent.category.LAUNCHER", "1"], QUICK),
        }
        .map(|_| ())
    }

    /// The bundle id of a built `.app`, from its Info.plist.
    pub fn bundle_id(&self, app: &Path) -> Option<String> {
        let plist = app.join("Info.plist");
        if let Some(id) = std::fs::read_to_string(&plist).ok().as_deref().and_then(device::plist_bundle_id) {
            return Some(id);
        }
        let out = run(self.plutil.as_deref()?, &["-extract", "CFBundleIdentifier", "raw", &plist.to_string_lossy()], QUICK).ok()?;
        Some(text(out).trim().to_string()).filter(|id| device::app_id(id))
    }

    /// Records the screen for `seconds` into `path` (an `.mp4`).
    pub fn record(&self, d: &DeviceInfo, path: &Path, seconds: u32) -> Result<(), String> {
        let target = path.to_string_lossy().into_owned();
        match d.platform {
            DevicePlatform::Ios => {
                let xcrun = self.need(&self.xcrun, "xcrun")?;
                let mut child = Command::new(xcrun)
                    .args(["simctl", "io", &d.id, "recordVideo", "--codec=h264", "--force", &target])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| format!("The recording didn't start: {e}"))?;
                std::thread::sleep(Duration::from_secs(u64::from(seconds)));
                let _ = Command::new("kill").args(["-INT", &child.id().to_string()]).status();
                for _ in 0..50 {
                    if matches!(child.try_wait(), Ok(Some(_))) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let _ = child.kill();
                let _ = child.wait();
            }
            DevicePlatform::Android => {
                let remote = "/sdcard/threadline-record.mp4";
                self.adb(d, &["shell", "screenrecord", "--time-limit", &seconds.to_string(), remote], Duration::from_secs(u64::from(seconds) + 15))?;
                self.adb(d, &["pull", remote, &target], SLOW)?;
                let _ = self.adb(d, &["shell", "rm", "-f", remote], QUICK);
            }
        }
        if path.is_file() { Ok(()) } else { Err("The recording wasn't saved.".into()) }
    }

    pub fn tree(&self, d: &DeviceInfo) -> Result<Vec<UiNode>, String> {
        Ok(match d.platform {
            DevicePlatform::Ios => device::ios_tree(&text(self.idb(d, &["ui", "describe-all", "--json"])?)),
            DevicePlatform::Android => device::android_tree(&text(self.adb(d, &["exec-out", "uiautomator", "dump", "/dev/tty"], QUICK)?)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Stands in for `xcrun simctl io <id> screenshot --type=jpeg <file>`: no picture is done until all four are taken.
    const XCRUN: &str = "#!/bin/sh\necho $$ > \"$6\"\necho $$ >> \"$(dirname \"$0\")/taken\"\nuntil [ \"$(wc -l < \"$(dirname \"$0\")/taken\")\" -ge 4 ]; do sleep 0.01; done\n";

    #[test]
    fn screenshots_taken_at_once_each_get_their_own_picture() {
        let dir = std::env::temp_dir().join(format!("tl-device-shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        let xcrun = dir.join("xcrun");
        std::fs::write(&xcrun, XCRUN).expect("script");
        std::fs::set_permissions(&xcrun, std::fs::Permissions::from_mode(0o755)).expect("runs");
        let tools = Tools { xcrun: Some(xcrun), ..Tools::default() };
        let phone = device::parse_simulators("== Devices ==\n-- iOS 26.0 --\n    iPhone 17 (0E6F1B1C-6C1B-4B7E-9C55-2D1A7E0F4A11) (Booted) \n").pop().expect("a simulator");
        let shots: Vec<Vec<u8>> = std::thread::scope(|s| {
            let asked: Vec<_> = (0..4).map(|_| s.spawn(|| tools.screenshot(&phone, &dir))).collect();
            asked.into_iter().map(|t| t.join().expect("ends").expect("a picture")).collect()
        });
        let own: std::collections::BTreeSet<&Vec<u8>> = shots.iter().collect();
        assert_eq!(own.len(), 4);
        assert!(!std::fs::read_dir(&dir).expect("folder").flatten().any(|f| f.path().extension().is_some_and(|e| e == "jpg")), "and none is left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
