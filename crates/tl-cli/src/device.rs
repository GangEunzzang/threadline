//! `threadline device …`: the feature's simulator, emulator or device, for agents.

use crate::args::Args;
use crate::fail::Fail;
use tl_core::device::DeviceCmd;

fn rest(words: &[&str], from: usize) -> String {
    words.get(from..).map(|w| w.join(" ")).unwrap_or_default()
}

fn position(w: &str) -> Option<f64> {
    w.parse::<f64>().ok().filter(|n| (0.0..=1.0).contains(n))
}

fn positions<const N: usize>(words: &[&str], sub: &str) -> Result<[f64; N], Fail> {
    let mut out = [0.0; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = words.get(i + 1).and_then(|w| position(w)).ok_or_else(|| Fail::usage(format!("{sub} takes {N} positions from 0 to 1, measured from the top left of the screen.")))?;
    }
    Ok(out)
}

fn number(args: &Args, name: &str) -> Result<Option<u32>, Fail> {
    args.value(name).map(|v| v.parse::<u32>().map_err(|_| Fail::usage(format!("--{name} takes a whole number, not {v}.")))).transpose()
}

fn absolute(p: &str) -> String {
    let path = std::path::Path::new(p);
    if path.is_absolute() {
        return p.to_string();
    }
    std::env::current_dir().map(|d| d.join(path).to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string())
}

/// The words after `device`, as a command.
pub fn parse(words: &[&str], args: &Args) -> Result<DeviceCmd, Fail> {
    let sub = words.first().copied().ok_or_else(|| Fail::usage("Name a device command, like list, attach, snapshot or tap. threadline help lists them."))?;
    Ok(match sub {
        "list" | "devices" => DeviceCmd::List,
        "attach" => DeviceCmd::Attach { device: Some(rest(words, 1)).filter(|d| !d.is_empty()) },
        "detach" => DeviceCmd::Detach,
        "tap" | "press" => {
            let hold_ms = match number(args, "hold")? {
                Some(ms) => Some(ms),
                None if sub == "press" => Some(800),
                None => None,
            };
            match (words.get(1).and_then(|w| position(w)), words.get(2).and_then(|w| position(w))) {
                (Some(x), Some(y)) if words.len() == 3 => DeviceCmd::Tap { target: None, x: Some(x), y: Some(y), hold_ms },
                _ if words.len() > 1 => DeviceCmd::Tap { target: Some(rest(words, 1)), x: None, y: None, hold_ms },
                _ => return Err(Fail::usage("Say where: threadline device tap e3, tap \"Sign in\", or tap 0.5 0.8")),
            }
        }
        "swipe" => {
            let [x1, y1, x2, y2] = positions::<4>(words, "swipe")?;
            DeviceCmd::Swipe { x1, y1, x2, y2, duration_ms: number(args, "duration")? }
        }
        "pinch" => DeviceCmd::Pinch { scale: words.get(1).and_then(|w| w.parse().ok()).unwrap_or(2.0) },
        "type" => {
            let text = rest(words, 1);
            if text.is_empty() {
                return Err(Fail::usage("Write the text: threadline device type \"<text>\""));
            }
            DeviceCmd::Type { text }
        }
        "button" => DeviceCmd::Button { name: words.get(1).copied().ok_or_else(|| Fail::usage("Name the button: home, lock, back, recents, volume_up, volume_down or enter."))?.to_string() },
        "rotate" => DeviceCmd::Rotate { to: words.get(1).map(|w| w.to_string()) },
        "open" | "open-url" | "openurl" => DeviceCmd::OpenUrl { url: words.get(1).copied().ok_or_else(|| Fail::usage("Give the address: threadline device open https://… or myapp://path"))?.to_string() },
        "install" => DeviceCmd::Install { path: absolute(words.get(1).copied().ok_or_else(|| Fail::usage("Give the build: threadline device install <path to .app or .apk>"))?) },
        "launch" => DeviceCmd::Launch { app: words.get(1).copied().ok_or_else(|| Fail::usage("Give the app id: threadline device launch com.acme.shop"))?.to_string() },
        "screenshot" => DeviceCmd::Screenshot { path: words.get(1).map(|p| absolute(p)) },
        "record" => DeviceCmd::Record { path: words.get(1).map(|p| absolute(p)), seconds: number(args, "seconds")? },
        "snapshot" | "ax" => DeviceCmd::Snapshot { interactive: args.flag("interactive") },
        "wait" => {
            let timeout_ms = match args.value("timeout") {
                Some(t) => Some(t.parse::<f64>().map(|s| (s * 1000.0) as u32).map_err(|_| Fail::usage("--timeout takes seconds, like 10."))?),
                None => None,
            };
            let (text, gone) = (args.value("text").map(str::to_string), args.value("gone").map(str::to_string));
            if text.is_none() && gone.is_none() {
                return Err(Fail::usage("Say what to wait for: --text or --gone."));
            }
            DeviceCmd::Wait { text, gone, timeout_ms }
        }
        other => return Err(Fail::usage(format!("Unknown device command: {other}."))),
    })
}

/// Flags each device command takes, beyond the global ones.
pub fn flags(sub: Option<&str>) -> &'static [&'static str] {
    match sub {
        Some("snapshot" | "ax") => &["interactive"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(words: &[&str]) -> Result<DeviceCmd, Fail> {
        let args = Args::parse(words.iter().map(|w| w.to_string())).expect("args");
        let w: Vec<&str> = args.words.iter().map(String::as_str).collect();
        parse(&w[1..], &args)
    }

    #[test]
    fn reads_taps_by_position_ref_or_label() {
        assert_eq!(cmd(&["device", "tap", "0.5", "0.8"]).ok(), Some(DeviceCmd::Tap { target: None, x: Some(0.5), y: Some(0.8), hold_ms: None }));
        assert_eq!(cmd(&["device", "tap", "e3"]).ok(), Some(DeviceCmd::Tap { target: Some("e3".into()), x: None, y: None, hold_ms: None }));
        assert_eq!(cmd(&["device", "tap", "Sign", "in"]).ok(), Some(DeviceCmd::Tap { target: Some("Sign in".into()), x: None, y: None, hold_ms: None }));
        assert_eq!(cmd(&["device", "press", "0.5", "0.5"]).ok(), Some(DeviceCmd::Tap { target: None, x: Some(0.5), y: Some(0.5), hold_ms: Some(800) }));
        assert_eq!(cmd(&["device", "tap", "e3", "--hold", "1500"]).ok(), Some(DeviceCmd::Tap { target: Some("e3".into()), x: None, y: None, hold_ms: Some(1500) }));
        assert_eq!(cmd(&["device", "tap", "12", "40"]).ok(), Some(DeviceCmd::Tap { target: Some("12 40".into()), x: None, y: None, hold_ms: None }));
        assert!(cmd(&["device", "tap"]).is_err());
    }

    #[test]
    fn reads_gestures_buttons_and_the_rest() {
        assert_eq!(cmd(&["device", "swipe", "0.5", "0.8", "0.5", "0.2", "--duration", "400"]).ok(), Some(DeviceCmd::Swipe { x1: 0.5, y1: 0.8, x2: 0.5, y2: 0.2, duration_ms: Some(400) }));
        assert!(cmd(&["device", "swipe", "0.5", "0.8", "300", "0.2"]).is_err());
        assert_eq!(cmd(&["device", "type", "hello", "world"]).ok(), Some(DeviceCmd::Type { text: "hello world".into() }));
        assert_eq!(cmd(&["device", "button", "home"]).ok(), Some(DeviceCmd::Button { name: "home".into() }));
        assert_eq!(cmd(&["device", "rotate"]).ok(), Some(DeviceCmd::Rotate { to: None }));
        assert_eq!(cmd(&["device", "rotate", "landscape"]).ok(), Some(DeviceCmd::Rotate { to: Some("landscape".into()) }));
        assert_eq!(cmd(&["device", "open", "pocket://budget/3"]).ok(), Some(DeviceCmd::OpenUrl { url: "pocket://budget/3".into() }));
        assert_eq!(cmd(&["device", "attach", "iPhone", "17", "Pro"]).ok(), Some(DeviceCmd::Attach { device: Some("iPhone 17 Pro".into()) }));
        assert_eq!(cmd(&["device", "attach"]).ok(), Some(DeviceCmd::Attach { device: None }));
        assert_eq!(cmd(&["device", "snapshot", "--interactive"]).ok(), Some(DeviceCmd::Snapshot { interactive: true }));
        assert_eq!(cmd(&["device", "wait", "--text", "Saved", "--timeout", "2.5"]).ok(), Some(DeviceCmd::Wait { text: Some("Saved".into()), gone: None, timeout_ms: Some(2500) }));
        assert!(cmd(&["device", "wait"]).is_err());
        assert!(matches!(cmd(&["device", "screenshot", "shot.png"]), Ok(DeviceCmd::Screenshot { path: Some(p) }) if p.starts_with('/') && p.ends_with("/shot.png")));
        assert_eq!(cmd(&["device", "record", "/tmp/a.mp4", "--seconds", "3"]).ok(), Some(DeviceCmd::Record { path: Some("/tmp/a.mp4".into()), seconds: Some(3) }));
        assert!(cmd(&["device", "fly"]).is_err());
    }
}
