use crate::setup::Preview;
use crate::t;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StarterKind {
    Playwright,
    Simctl,
    Adb,
    Maestro,
    /// A desktop app on this Mac, driven with `threadline-computer`.
    MacApp,
}

/// What the repository says about the platforms it builds for. Each reason is set when that platform was found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StackHints {
    pub web: Option<String>,
    pub ios: Option<String>,
    pub android: Option<String>,
    pub maestro: Option<String>,
    pub mac: Option<String>,
    /// The macOS app's name as it shows in the Dock, e.g. `Shop`.
    pub mac_app: Option<String>,
    pub bundle_id: Option<String>,
    pub package: Option<String>,
    pub scheme: Option<String>,
    /// How this repository adds a dev dependency, e.g. `pnpm add -D`.
    pub add_dev: String,
}

/// A journey command Threadline can write into the repository, already writing `manifest.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Starter {
    pub kind: StarterKind,
    pub label: String,
    pub platform: String,
    /// Why it fits this repository, when it was detected.
    pub found: Option<String>,
    /// Where it goes, relative to the repository root.
    pub path: String,
    /// The journey command that runs it.
    pub command: String,
    /// What to install before it runs.
    pub needs: String,
    /// Run end to end against a real browser, simulator or emulator.
    pub verified: bool,
    pub body: String,
    pub exists: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StarterWritten {
    pub path: String,
    pub command: String,
    /// Journeys on the map that had no command and now use this one.
    pub journeys: u32,
}

const WEB: &str = include_str!("starters/web.mjs");
const IOS: &str = include_str!("starters/ios.sh");
const ANDROID: &str = include_str!("starters/android.sh");
const MAESTRO: &str = include_str!("starters/maestro.sh");
const MACOS: &str = include_str!("starters/macos.sh");

fn js(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap_or_default();
    quoted[1..quoted.len() - 1].to_string()
}

/// For values put inside double quotes in a shell script: ids and schemes only need these.
fn shell(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+')).collect()
}

/// An app name inside double quotes in a shell script: letters, digits, spaces and a few marks.
fn shell_name(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-' | '+')).collect::<String>().trim().to_string()
}

/// Every starter, the ones that fit the repository first.
pub fn starters(hints: &StackHints, preview: Option<&Preview>) -> Vec<Starter> {
    let url = preview.map(|p| p.url.trim()).filter(|u| !u.is_empty()).unwrap_or("http://localhost:3000");
    let start = preview.map(|p| p.command.trim()).unwrap_or("");
    let scheme = shell(hints.scheme.as_deref().unwrap_or(""));
    let bundle = shell(hints.bundle_id.as_deref().unwrap_or(""));
    let package = shell(hints.package.as_deref().unwrap_or(""));
    let app_id = if bundle.is_empty() { package.clone() } else { bundle.clone() };
    let make = |kind, label: &str, platform: String, found: &Option<String>, file: &str, needs: String, verified, body: String| Starter {
        kind,
        label: label.into(),
        platform,
        found: found.clone(),
        path: format!("threadline/journeys/{file}"),
        command: if file.ends_with(".mjs") { format!("node threadline/journeys/{file}") } else { format!("bash threadline/journeys/{file}") },
        needs,
        verified,
        body,
        exists: false,
    };
    let mut all = vec![
        make(
            StarterKind::Playwright,
            "Playwright",
            t!("Web", "웹"),
            &hints.web,
            "web.mjs",
            format!("{} playwright && npx playwright install chromium", hints.add_dev),
            true,
            WEB.replace("__BASE_URL__", &js(url)).replace("__START__", &js(start)),
        ),
        make(
            StarterKind::Simctl,
            "simctl · idb",
            t!("iOS Simulator", "iOS 시뮬레이터"),
            &hints.ios,
            "ios.sh",
            t!("Xcode and a booted simulator; idb for taps", "Xcode와 켜진 시뮬레이터, 탭에는 idb"),
            true,
            IOS.replace("__BUNDLE_ID__", &bundle).replace("__SCHEME__", &scheme),
        ),
        make(
            StarterKind::Adb,
            "adb",
            "Android".into(),
            &hints.android,
            "android.sh",
            t!("Android platform-tools and a running emulator", "Android platform-tools와 켜진 에뮬레이터"),
            true,
            ANDROID.replace("__PACKAGE__", &package).replace("__SCHEME__", &scheme),
        ),
        make(
            StarterKind::Maestro,
            "Maestro",
            "iOS · Android".into(),
            &hints.maestro,
            "maestro.sh",
            t!("Maestro CLI and a running simulator or emulator", "Maestro CLI와 켜진 시뮬레이터·에뮬레이터"),
            true,
            MAESTRO.replace("__APP_ID__", &app_id).replace("__SCHEME__", &scheme),
        ),
        make(
            StarterKind::MacApp,
            "threadline-computer",
            t!("macOS app", "macOS 앱"),
            &hints.mac,
            "macos.sh",
            t!(
                "The app built and installed; Accessibility and Screen Recording allowed for Threadline",
                "빌드해 설치한 앱, Threadline에 손쉬운 사용·화면 기록 권한"
            ),
            false,
            MACOS.replace("__APP__", &shell_name(hints.mac_app.as_deref().unwrap_or("TextEdit"))),
        ),
    ];
    all.sort_by_key(|s| s.found.is_none());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_in_what_the_repository_says_and_puts_found_stacks_first() {
        let hints = StackHints {
            android: Some("android/".into()),
            bundle_id: Some("com.acme.shop\"; rm -rf /".into()),
            package: Some("com.acme.shop".into()),
            scheme: Some("acme".into()),
            add_dev: "pnpm add -D".into(),
            ..StackHints::default()
        };
        let preview = Preview { command: "pnpm dev --port \"5173\"".into(), url: "http://localhost:5173".into() };
        let all = starters(&hints, Some(&preview));
        assert_eq!(all.iter().map(|s| s.kind).collect::<Vec<_>>(), vec![StarterKind::Adb, StarterKind::Playwright, StarterKind::Simctl, StarterKind::Maestro, StarterKind::MacApp]);
        let web = all.iter().find(|s| s.kind == StarterKind::Playwright).expect("web");
        assert!(web.body.contains(r#"|| "http://localhost:5173""#));
        assert!(web.body.contains(r#"?? "pnpm dev --port \"5173\"""#), "quotes stay inside the JS string");
        assert_eq!(web.command, "node threadline/journeys/web.mjs");
        assert!(web.needs.starts_with("pnpm add -D playwright"));
        assert!(web.verified);
        assert!(all.iter().filter(|s| s.kind != StarterKind::MacApp).all(|s| s.verified), "every device starter has been run on a browser or device");
        let ios = all.iter().find(|s| s.kind == StarterKind::Simctl).expect("ios");
        assert!(ios.body.contains(r#"${THREADLINE_BUNDLE_ID:-com.acme.shoprm-rf}"#), "nothing can break out of the shell string");
        let maestro = all.iter().find(|s| s.kind == StarterKind::Maestro).expect("maestro");
        assert!(maestro.body.contains("THREADLINE_APP_ID:-com.acme.shoprm-rf}") && maestro.body.contains("THREADLINE_SCHEME:-acme}"));
        assert!(all.iter().all(|s| !s.body.contains("__")), "every placeholder filled");
    }

    #[test]
    fn a_mac_app_gets_a_computer_use_journey_with_its_name() {
        let hints = StackHints { mac: Some("Shop.xcodeproj".into()), mac_app: Some("My Shop\"; rm".into()), ..StackHints::default() };
        let all = starters(&hints, None);
        let mac = all.first().expect("found first");
        assert_eq!(mac.kind, StarterKind::MacApp);
        assert_eq!(mac.command, "bash threadline/journeys/macos.sh");
        assert!(mac.body.contains(r#"APP="${THREADLINE_APP:-My Shop rm}""#), "{}", mac.body.lines().find(|l| l.starts_with("APP=")).unwrap_or_default());
        assert!(mac.body.contains("threadline-computer"));
    }
}
