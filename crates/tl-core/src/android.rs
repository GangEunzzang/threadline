//! Android devices for map runs: the SDK on this Mac, its virtual devices, and the device a run drives.

use crate::blocker::Probe;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The device a repository's map runs drive, set in `threadline/config.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MobilePlatform {
    Ios,
    Android,
}

/// A device `adb devices` lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AndroidDevice {
    pub serial: String,
    /// `device` when adb can drive it, else `offline`, `unauthorized` and the like.
    pub state: String,
    pub emulator: bool,
}

impl AndroidDevice {
    pub fn usable(&self) -> bool {
        self.state == "device"
    }
}

/// What this Mac has for Android: the SDK and its tools, virtual devices and installed system images.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AndroidFacts {
    pub sdk: Option<String>,
    pub adb: Option<String>,
    pub emulator: Option<String>,
    pub sdkmanager: Option<String>,
    pub avdmanager: Option<String>,
    pub avds: Vec<String>,
    /// Installed system images as sdkmanager names them, e.g. `system-images;android-35;google_apis;arm64-v8a`.
    pub images: Vec<String>,
    /// The CPU's system image ABI: `arm64-v8a` on Apple silicon, `x86_64` on Intel.
    pub abi: String,
}

/// The repository's Android setup as the Mac is now, for Repository setup.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AndroidView {
    pub platform: Option<MobilePlatform>,
    pub sdk: Option<String>,
    pub adb: Option<String>,
    pub emulator: Option<String>,
    pub avds: Vec<String>,
    pub devices: Vec<AndroidDevice>,
    /// The device map runs drive: `ANDROID_SERIAL` for the journey command.
    pub device: Option<String>,
    /// The first thing missing before a run can drive a device, as a card to fix it.
    pub next: Option<Probe>,
}

/// The name Threadline gives the virtual device it creates.
pub const AVD_NAME: &str = "threadline_api35";
const API: &str = "android-35";

pub fn default_image(abi: &str) -> String {
    format!("system-images;{API};google_apis;{abi}")
}

pub fn abi() -> &'static str {
    if cfg!(target_arch = "aarch64") { "arm64-v8a" } else { "x86_64" }
}

/// Where an SDK may be, most specific first. `THREADLINE_ANDROID_SDK_DIRS` replaces the usual places.
pub fn sdk_candidates(var: impl Fn(&str) -> Option<String>, home: &Path) -> Vec<PathBuf> {
    if let Some(dirs) = var("THREADLINE_ANDROID_SDK_DIRS") {
        return std::env::split_paths(&dirs).filter(|d| !d.as_os_str().is_empty()).collect();
    }
    let mut out: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(|k| var(k)).filter(|v| !v.trim().is_empty()).map(PathBuf::from).collect();
    out.push(home.join("Library/Android/sdk"));
    out.push(PathBuf::from("/opt/homebrew/share/android-commandlinetools"));
    out.push(PathBuf::from("/usr/local/share/android-commandlinetools"));
    out
}

fn env_var(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// The first SDK folder that is there.
pub fn find_sdk() -> Option<PathBuf> {
    sdk_candidates(env_var, &home()).into_iter().find(|d| d.is_dir())
}

/// A tool inside an SDK: `adb`, `emulator`, `sdkmanager` or `avdmanager`.
pub fn sdk_tool(sdk: &Path, name: &str) -> Option<PathBuf> {
    let mut places = match name {
        "adb" => vec![sdk.join("platform-tools/adb")],
        "emulator" => vec![sdk.join("emulator/emulator")],
        _ => vec![sdk.join("cmdline-tools/latest/bin").join(name)],
    };
    if matches!(name, "sdkmanager" | "avdmanager") {
        let mut others: Vec<PathBuf> = std::fs::read_dir(sdk.join("cmdline-tools")).into_iter().flatten().flatten().map(|e| e.path().join("bin").join(name)).collect();
        others.sort();
        places.extend(others);
        places.push(sdk.join("tools/bin").join(name));
    }
    places.into_iter().find(|p| p.is_file())
}

/// Where virtual devices are kept: `ANDROID_AVD_HOME`, `$ANDROID_USER_HOME/avd` or `~/.android/avd`.
pub fn avd_home() -> PathBuf {
    if let Some(d) = env_var("ANDROID_AVD_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    if let Some(d) = env_var("ANDROID_USER_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(d).join("avd");
    }
    home().join(".android/avd")
}

/// Virtual devices by name, from the `<name>.ini` files in the AVD folder.
pub fn avds_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".ini")).map(str::to_string))
        .filter(|n| !n.is_empty())
        .collect();
    names.sort();
    names
}

/// Installed system images, from `system-images/<api>/<tag>/<abi>` in the SDK.
pub fn images_in(sdk: &Path) -> Vec<String> {
    let list = |p: &Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().to_str().map(str::to_string)).collect();
        v.sort();
        v
    };
    let root = sdk.join("system-images");
    let mut out = Vec::new();
    for api in list(&root) {
        for tag in list(&root.join(&api)) {
            for abi in list(&root.join(&api).join(&tag)) {
                out.push(format!("system-images;{api};{tag};{abi}"));
            }
        }
    }
    out
}

/// `adb devices` output, without its header and daemon notices.
pub fn parse_devices(out: &str) -> Vec<AndroidDevice> {
    out.lines()
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let serial = parts.next()?;
            let state = parts.next()?;
            (crate::evidence::device_id(serial) && !l.starts_with('*') && !l.starts_with("List of")).then(|| AndroidDevice { serial: serial.into(), state: state.into(), emulator: serial.starts_with("emulator-") })
        })
        .collect()
}

/// The device a run drives: the one `ANDROID_SERIAL` names when it is up, else the first usable one, emulators first.
pub fn pick_device<'a>(devices: &'a [AndroidDevice], wanted: Option<&str>) -> Option<&'a AndroidDevice> {
    let usable = || devices.iter().filter(|d| d.usable());
    wanted.and_then(|w| usable().find(|d| d.serial == w)).or_else(|| usable().find(|d| d.emulator)).or_else(|| usable().next())
}

/// What to fix first before a run can drive a device, in order: the SDK, adb, a device already up, the emulator, a virtual device, then starting it.
pub fn next_step(f: &AndroidFacts, devices: &[AndroidDevice]) -> Option<Probe> {
    if f.sdk.is_none() && f.adb.is_none() {
        return Some(Probe::AndroidSdk);
    }
    if f.adb.is_none() {
        return Some(Probe::AndroidTool { name: "adb".into() });
    }
    if devices.iter().any(AndroidDevice::usable) {
        return None;
    }
    if f.emulator.is_none() {
        return Some(Probe::AndroidTool { name: "emulator".into() });
    }
    if f.avds.is_empty() {
        return Some(Probe::Avd);
    }
    Some(Probe::Emulator)
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Starts a virtual device with no window: the run panel shows its screen, so nothing opens on the Mac's screen.
pub fn start_command(emulator: &str, avd: &str) -> String {
    let avd: String = avd.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')).collect();
    format!("nohup {} -avd {avd} -no-window -no-audio -no-boot-anim -no-snapshot-save >/dev/null 2>&1 &", quote(emulator))
}

/// Installs one SDK package, accepting its licence.
pub fn install_command(sdkmanager: &str, sdk: Option<&str>, package: &str) -> String {
    let root = sdk.map(|s| format!(" --sdk_root={}", quote(s))).unwrap_or_default();
    format!("yes | {}{root} {}", quote(sdkmanager), quote(package))
}

/// Downloads a system image when none is there and creates Threadline's virtual device from it.
pub fn create_avd_command(f: &AndroidFacts) -> Option<String> {
    let avdmanager = f.avdmanager.as_deref()?;
    let abi = if f.abi.is_empty() { abi() } else { f.abi.as_str() };
    let image = f.images.iter().rev().find(|i| i.ends_with(&format!(";{abi}")) && i.contains(";google_apis")).or_else(|| f.images.iter().rev().find(|i| i.ends_with(&format!(";{abi}")))).cloned();
    let create = |image: &str| format!("echo no | {} create avd -n {AVD_NAME} -k {} -d pixel_7", quote(avdmanager), quote(image));
    match image {
        Some(image) => Some(create(&image)),
        None => {
            let image = default_image(abi);
            Some(format!("{} && {}", install_command(f.sdkmanager.as_deref()?, f.sdk.as_deref(), &image), create(&image)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> AndroidFacts {
        AndroidFacts {
            sdk: Some("/sdk".into()),
            adb: Some("/sdk/platform-tools/adb".into()),
            emulator: Some("/sdk/emulator/emulator".into()),
            sdkmanager: Some("/sdk/cmdline-tools/latest/bin/sdkmanager".into()),
            avdmanager: Some("/sdk/cmdline-tools/latest/bin/avdmanager".into()),
            avds: vec!["Pixel_7".into()],
            images: vec![],
            abi: "arm64-v8a".into(),
        }
    }

    #[test]
    fn reads_adb_devices() {
        let out = "* daemon not running; starting now at tcp:5037\n* daemon started successfully\nList of devices attached\nemulator-5554\tdevice\n192.168.0.5:5555\toffline\nR58M\tunauthorized\n\n";
        let d = parse_devices(out);
        assert_eq!(d.iter().map(|d| (d.serial.as_str(), d.state.as_str(), d.emulator)).collect::<Vec<_>>(), vec![("emulator-5554", "device", true), ("192.168.0.5:5555", "offline", false), ("R58M", "unauthorized", false)]);
        assert_eq!(parse_devices("List of devices attached\n\n"), vec![]);
    }

    #[test]
    fn picks_the_named_device_then_an_emulator() {
        let d = parse_devices("List of devices attached\nR58M\tdevice\nemulator-5556\tdevice\nemulator-5554\toffline\n");
        assert_eq!(pick_device(&d, None).map(|d| d.serial.as_str()), Some("emulator-5556"));
        assert_eq!(pick_device(&d, Some("R58M")).map(|d| d.serial.as_str()), Some("R58M"));
        assert_eq!(pick_device(&d, Some("emulator-5554")).map(|d| d.serial.as_str()), Some("emulator-5556"), "an offline one isn't driven");
        assert_eq!(pick_device(&[], None), None);
    }

    #[test]
    fn the_next_step_goes_sdk_adb_emulator_avd_then_start() {
        let up = parse_devices("List of devices attached\nemulator-5554\tdevice\n");
        assert_eq!(next_step(&AndroidFacts::default(), &[]), Some(Probe::AndroidSdk));
        assert_eq!(next_step(&AndroidFacts { adb: None, ..facts() }, &[]), Some(Probe::AndroidTool { name: "adb".into() }));
        assert_eq!(next_step(&AndroidFacts { sdk: None, emulator: None, ..facts() }, &up), None, "a phone on USB needs no emulator");
        assert_eq!(next_step(&AndroidFacts { emulator: None, ..facts() }, &[]), Some(Probe::AndroidTool { name: "emulator".into() }));
        assert_eq!(next_step(&AndroidFacts { avds: vec![], ..facts() }, &[]), Some(Probe::Avd));
        assert_eq!(next_step(&facts(), &[]), Some(Probe::Emulator));
        assert_eq!(next_step(&facts(), &up), None);
    }

    #[test]
    fn the_emulator_always_starts_without_a_window() {
        let c = start_command("/sdk/emulator/emulator", "Pixel_7; rm -rf /");
        assert_eq!(c, "nohup '/sdk/emulator/emulator' -avd Pixel_7rm-rf -no-window -no-audio -no-boot-anim -no-snapshot-save >/dev/null 2>&1 &");
    }

    #[test]
    fn a_virtual_device_uses_an_installed_image_or_downloads_one() {
        let with = AndroidFacts { images: vec!["system-images;android-34;google_apis;arm64-v8a".into(), "system-images;android-34;default;x86_64".into()], ..facts() };
        assert_eq!(create_avd_command(&with).as_deref(), Some("echo no | '/sdk/cmdline-tools/latest/bin/avdmanager' create avd -n threadline_api35 -k 'system-images;android-34;google_apis;arm64-v8a' -d pixel_7"));
        let without = create_avd_command(&facts()).expect("command");
        assert!(without.starts_with("yes | '/sdk/cmdline-tools/latest/bin/sdkmanager' --sdk_root='/sdk' 'system-images;android-35;google_apis;arm64-v8a' && echo no |"), "{without}");
        assert_eq!(create_avd_command(&AndroidFacts { avdmanager: None, ..facts() }), None);
    }

    #[test]
    fn finds_the_sdk_its_tools_avds_and_images() {
        let root = std::env::temp_dir().join(format!("tl-android-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sdk = root.join("sdk");
        for p in ["platform-tools/adb", "emulator/emulator", "cmdline-tools/19.0/bin/sdkmanager"] {
            std::fs::create_dir_all(sdk.join(p).parent().expect("parent")).expect("dir");
            std::fs::write(sdk.join(p), "").expect("w");
        }
        std::fs::create_dir_all(sdk.join("system-images/android-35/google_apis/arm64-v8a")).expect("dir");
        std::fs::create_dir_all(root.join("avd")).expect("dir");
        std::fs::write(root.join("avd/Pixel_7.ini"), "").expect("w");
        std::fs::write(root.join("avd/notes.txt"), "").expect("w");
        assert_eq!(sdk_tool(&sdk, "adb"), Some(sdk.join("platform-tools/adb")));
        assert_eq!(sdk_tool(&sdk, "sdkmanager"), Some(sdk.join("cmdline-tools/19.0/bin/sdkmanager")), "any cmdline-tools version");
        assert_eq!(sdk_tool(&sdk, "avdmanager"), None);
        assert_eq!(images_in(&sdk), vec!["system-images;android-35;google_apis;arm64-v8a".to_string()]);
        assert_eq!(avds_in(&root.join("avd")), vec!["Pixel_7".to_string()]);
        let var = |k: &str| (k == "ANDROID_HOME").then(|| "/a".to_string());
        let c = sdk_candidates(var, Path::new("/h"));
        assert_eq!(c.first(), Some(&PathBuf::from("/a")));
        assert!(c.contains(&PathBuf::from("/h/Library/Android/sdk")) && c.contains(&PathBuf::from("/opt/homebrew/share/android-commandlinetools")));
        let only = |k: &str| (k == "THREADLINE_ANDROID_SDK_DIRS").then(|| "/x:/y".to_string());
        assert_eq!(sdk_candidates(only, Path::new("/h")), vec![PathBuf::from("/x"), PathBuf::from("/y")]);
        let _ = std::fs::remove_dir_all(root);
    }
}
