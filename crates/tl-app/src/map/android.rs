use crate::App;
use tl_core::android::{self, AndroidView, MobilePlatform};

impl App {
    fn platform(&self) -> Option<MobilePlatform> {
        self.inner.ports.config.read(self.repo()).ok().flatten().and_then(|c| c.platform)
    }

    /// What this Mac has for Android and what to fix before a run can drive a device.
    pub fn android(&self) -> AndroidView {
        let probes = &self.inner.ports.probes;
        let f = probes.facts().android;
        let devices = f.adb.as_deref().map(|a| probes.android_devices(a)).unwrap_or_default();
        let wanted = std::env::var("ANDROID_SERIAL").ok();
        let device = android::pick_device(&devices, wanted.as_deref()).map(|d| d.serial.clone());
        AndroidView { platform: self.platform(), next: android::next_step(&f, &devices), sdk: f.sdk, adb: f.adb, emulator: f.emulator, avds: f.avds, devices, device }
    }

    /// When the repository's map runs on Android: the device to drive and adb on the PATH.
    pub(crate) fn add_device_env(&self, env: &mut Vec<(String, String)>) {
        if self.platform() != Some(MobilePlatform::Android) {
            return;
        }
        let view = self.android();
        env.push(("THREADLINE_PLATFORM".to_string(), "android".to_string()));
        if let Some(serial) = view.device {
            env.push(("ANDROID_SERIAL".into(), serial));
        }
        if let Some(sdk) = view.sdk {
            env.push(("ANDROID_HOME".into(), sdk));
        }
        if let Some(dir) = view.adb.as_deref().and_then(|a| std::path::Path::new(a).parent()) {
            crate::computer::add_path(env, &[("PATH".into(), dir.display().to_string())]);
        }
    }
}
