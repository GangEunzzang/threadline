//! Computer use on macOS: list an app's windows, read its accessibility tree, click, type, press
//! keys and screenshot its window, through `osascript` (JavaScript for Automation) and `screencapture`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tl_core::computer::{ComputerAction, ComputerOutcome};
use tl_core::evidence::{EvidenceStep, Manifest, StepStatus};
use tl_core::ports::{ComputerPrefs, PortError, PortResult};
use tl_core::t;

const SCRIPT: &str = include_str!("ax.js");
const TIMEOUT: Duration = Duration::from_secs(30);

/// Runs a program, stopping it after `limit`. Returns its output, or None when it ran out of time.
fn run_for(cmd: &mut Command, limit: Duration) -> Option<(bool, String, String)> {
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return None,
        }
    }
    let out = child.wait_with_output().ok()?;
    Some((out.status.success(), String::from_utf8_lossy(&out.stdout).trim().to_string(), String::from_utf8_lossy(&out.stderr).trim().to_string()))
}

/// The script's answer, as plain words a person (or the agent) can act on.
pub fn explain(app: &str, error: &str) -> String {
    let e = error.to_lowercase();
    if error == "LOCKED" {
        t!("The Mac is locked, so apps can’t be seen or driven. Unlock it and try again.", "Mac이 잠겨 있어 앱을 보거나 조작할 수 없어요. 잠금을 풀고 다시 시도해 주세요.")
    } else if error.contains("NOT_RUNNING") {
        t!("{app} isn’t open. Open it first.", "{app}이(가) 열려 있지 않아요. 먼저 열어 주세요.")
    } else if error.contains("NO_ELEMENT") {
        t!("Nothing in {app}’s window has that name. Read the window to see what’s there.", "{app} 창에 그런 이름의 요소가 없어요. 창 내용을 먼저 읽어 보세요.")
    } else if error.contains("NOT_QUIT") {
        t!("{app} is still open. Something on screen may be waiting for an answer; read the window.", "{app}이(가) 아직 열려 있어요. 화면에서 답을 기다리는 게 있을 수 있어요. 창 내용을 읽어 보세요.")
    } else if error.contains("NO_WINDOW") {
        t!("{app} has no window open.", "{app}에 열린 창이 없어요.")
    } else if e.contains("assistive") || e.contains("보조 접근") || error.contains("-1719") || error.contains("-25211") {
        t!(
            "Threadline isn’t allowed to control apps. Turn it on in System Settings → Privacy & Security → Accessibility.",
            "Threadline에 앱 제어 권한이 없어요. 시스템 설정 → 개인정보 보호 및 보안 → 손쉬운 사용에서 켜 주세요."
        )
    } else if error.contains("-1743") || e.contains("not authorized to send apple events") {
        t!(
            "Threadline isn’t allowed to control {app}. Allow it in System Settings → Privacy & Security → Automation.",
            "Threadline에 {app} 제어 권한이 없어요. 시스템 설정 → 개인정보 보호 및 보안 → 자동화에서 허용해 주세요."
        )
    } else {
        error.to_string()
    }
}

fn script(app: &str, action: &serde_json::Value) -> Result<String, String> {
    let req = serde_json::json!({ "app": app, "action": action }).to_string();
    let mut cmd = Command::new("osascript");
    cmd.args(["-l", "JavaScript", "-e", SCRIPT, &req]);
    let (_, stdout, stderr) = run_for(&mut cmd, TIMEOUT).ok_or_else(|| t!("{app} didn’t answer within 30 seconds.", "{app}이(가) 30초 안에 응답하지 않았어요."))?;
    let answer: serde_json::Value = serde_json::from_str(&stdout).map_err(|_| explain(app, if stderr.is_empty() { &stdout } else { &stderr }))?;
    if answer["ok"].as_bool() == Some(true) {
        Ok(answer["output"].as_str().unwrap_or_default().to_string())
    } else {
        Err(explain(app, answer["error"].as_str().unwrap_or("error")))
    }
}

/// Does one action to `app` and, when `shot` is given, screenshots its front window there afterwards.
pub fn act(app: &str, action: &ComputerAction, shot: Option<&Path>) -> ComputerOutcome {
    let value = serde_json::to_value(action).unwrap_or_default();
    // `open -a` returns at once and reopens an app that runs with no window, where an Apple event could wait on a dialog.
    if matches!(action, ComputerAction::Open) && !locked() {
        let opened = run_for(Command::new("open").args(["-a", app]), TIMEOUT);
        if !opened.is_some_and(|(ok, _, _)| ok) {
            return ComputerOutcome { ok: false, output: t!("There’s no app called {app} on this Mac.", "이 Mac에 {app} 앱이 없어요."), shot: None, no_shot: None };
        }
    }
    let (ok, output) = match script(app, &value) {
        Ok(out) => (true, out),
        Err(e) => (false, e),
    };
    let mut outcome = ComputerOutcome { ok, output, shot: None, no_shot: None };
    if let Some(path) = shot.filter(|_| !matches!(action, ComputerAction::Quit)) {
        if matches!(action, ComputerAction::Click { .. } | ComputerAction::Type { .. } | ComputerAction::Key { .. } | ComputerAction::Open) {
            std::thread::sleep(Duration::from_millis(300));
        }
        match screenshot(app, path) {
            Ok(()) => outcome.shot = path.file_name().map(|n| n.to_string_lossy().into_owned()),
            Err(e) => outcome.no_shot = Some(e),
        }
    }
    outcome
}

/// The Mac's screen is locked, so nothing can be opened, seen or driven.
fn locked() -> bool {
    let mut cmd = Command::new("ioreg");
    cmd.args(["-n", "Root", "-d1"]);
    run_for(&mut cmd, Duration::from_secs(5)).is_some_and(|(_, out, _)| out.lines().any(|l| l.contains("CGSSessionScreenIsLocked") && l.contains("Yes")))
}

/// Screenshots the app's front window into a PNG.
pub fn screenshot(app: &str, out: &Path) -> Result<(), String> {
    let id = script(app, &serde_json::json!({ "do": "shot_id" }))?;
    if id.is_empty() {
        return Err(t!("{app} has no window to capture.", "{app}에 캡처할 창이 없어요."));
    }
    let mut cmd = Command::new("screencapture");
    cmd.args(["-x", "-o", "-l", &id]).arg(out);
    match run_for(&mut cmd, TIMEOUT) {
        Some((true, _, _)) if out.exists() => Ok(()),
        _ => Err(t!(
            "The window couldn’t be captured. Allow Threadline in System Settings → Privacy & Security → Screen Recording.",
            "창을 캡처하지 못했어요. 시스템 설정 → 개인정보 보호 및 보안 → 화면 기록에서 Threadline을 허용해 주세요."
        )),
    }
}

/// Adds a step to a journey run's `manifest.json`, so computer-use commands are journey steps too.
pub fn add_step(run_dir: &Path, step: EvidenceStep) -> PortResult<()> {
    let file = run_dir.join("manifest.json");
    let mut manifest: Manifest = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    manifest.steps.push(step);
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| PortError::new(e.to_string()))?;
    std::fs::write(&file, json).map_err(|e| PortError::new(e.to_string()))
}

/// The step written for an action, numbered after the steps already in the run.
pub fn step_for(app: &str, action: &ComputerAction, name: Option<&str>, outcome: &ComputerOutcome, ms: u64, n: usize) -> EvidenceStep {
    EvidenceStep {
        journey: app.to_string(),
        id: format!("cu-{n}"),
        name: name.map(str::to_string).unwrap_or_else(|| action.describe(app)),
        status: if outcome.ok { StepStatus::Pass } else { StepStatus::Fail },
        detail: if outcome.ok { outcome.no_shot.clone().unwrap_or_default() } else { outcome.output.clone() },
        ms: Some(ms),
        screenshot: outcome.shot.clone(),
        ..EvidenceStep::default()
    }
}

/// How many steps a run folder's manifest has so far.
pub fn steps_in(run_dir: &Path) -> usize {
    std::fs::read_to_string(run_dir.join("manifest.json")).ok().and_then(|s| serde_json::from_str::<Manifest>(&s).ok()).map(|m| m.steps.len()).unwrap_or(0)
}

/// Apps allowed always, kept in the repository's git-ignored `.threadline/computer.json`.
pub struct LocalComputerPrefs;

fn prefs_file(repo: &Path) -> PathBuf {
    repo.join(".threadline").join("computer.json")
}

impl ComputerPrefs for LocalComputerPrefs {
    fn always(&self, repo: &Path) -> Vec<String> {
        std::fs::read_to_string(prefs_file(repo))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v["always"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
            .unwrap_or_default()
    }

    fn set_always(&self, repo: &Path, apps: &[String]) -> PortResult<()> {
        let file = prefs_file(repo);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| PortError::new(e.to_string()))?;
        }
        std::fs::write(&file, serde_json::json!({ "always": apps }).to_string()).map_err(|e| PortError::new(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journey_steps_pile_up_in_the_manifest() {
        let dir = std::env::temp_dir().join(format!("tl-computer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let ok = ComputerOutcome { ok: true, output: "Typed".into(), shot: Some("cu-1.png".into()), no_shot: None };
        add_step(&dir, step_for("TextEdit", &ComputerAction::Type { text: "hi".into(), target: None }, Some("Type a line"), &ok, 120, 1)).expect("first");
        let failed = ComputerOutcome { ok: false, output: "TextEdit isn’t open.".into(), shot: None, no_shot: None };
        add_step(&dir, step_for("TextEdit", &ComputerAction::Shot, None, &failed, 5, 2)).expect("second");
        let m: Manifest = serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json")).expect("read")).expect("json");
        assert_eq!(m.steps.len(), 2);
        assert_eq!(m.steps[0].name, "Type a line");
        assert_eq!(m.steps[0].screenshot.as_deref(), Some("cu-1.png"));
        assert_eq!(m.steps[1].status, StepStatus::Fail);
        assert_eq!(m.steps[1].detail, "TextEdit isn’t open.");
        assert_eq!(steps_in(&dir), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn always_allowed_apps_round_trip() {
        let repo = std::env::temp_dir().join(format!("tl-computer-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        assert!(LocalComputerPrefs.always(&repo).is_empty());
        LocalComputerPrefs.set_always(&repo, &["TextEdit".into()]).expect("save");
        assert_eq!(LocalComputerPrefs.always(&repo), vec!["TextEdit".to_string()]);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn a_locked_mac_is_explained() {
        assert!(explain("TextEdit", "LOCKED").contains("locked") || explain("TextEdit", "LOCKED").contains("잠겨"));
    }
}
