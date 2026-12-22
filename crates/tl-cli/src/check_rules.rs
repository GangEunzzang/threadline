//! `threadline check-rules`: the repository's rule checks, run from a git hook or in CI without the background service.

use crate::args::Args;
use crate::fail::Fail;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;
use tl_core::rule_checks::{self, CheckEvent, Changed, ChecksFile, Inputs, Stage, Violation};
use crate::check_git as rule_hooks;

pub struct Outcome {
    pub result: serde_json::Value,
    pub text: String,
    pub code: u8,
}

fn data_dir() -> PathBuf {
    crate::client::data_dir()
}

/// The checks file: committed in the repository, else in the record kept on this Mac.
fn config(top: &Path) -> Option<(PathBuf, String)> {
    let here = top.join(rule_checks::CONFIG);
    if let Ok(text) = std::fs::read_to_string(&here) {
        return Some((here, text));
    }
    let main = rule_hooks::common_dir(top).and_then(|c| (c.file_name()? == ".git").then(|| c.parent().map(Path::to_path_buf)).flatten()).unwrap_or_else(|| top.to_path_buf());
    let private = data_dir().join("records").join(tl_core::record::repo_folder(&main)).join(rule_checks::CONFIG);
    std::fs::read_to_string(&private).ok().map(|t| (private, t))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn shell(top: &Path, command: &str) -> Result<(), String> {
    let out = Command::new("/bin/sh").arg("-c").arg(command).current_dir(top).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let start = match args.value("repo") {
        Some(r) => PathBuf::from(r),
        None => std::env::current_dir().map_err(|e| Fail::new("not_a_repo", e.to_string()))?,
    };
    let top = rule_hooks::top(&start).ok_or_else(|| crate::not_a_repo(format!("{} isn't in a git repository.", start.display())))?;
    let stage = match args.value("hook") {
        Some(h) => Stage::hook(h).ok_or_else(|| Fail::usage(format!("--hook takes pre-commit, commit-msg or pre-push, not {h}.")))?,
        None => Stage::Ci,
    };
    let Some((file, text)) = config(&top) else {
        return Ok(Outcome { result: json!({ "stage": stage, "checks": 0, "violations": [] }), text: if stage == Stage::Ci { "No rule checks in this repository.".into() } else { String::new() }, code: 0 });
    };
    let checks = ChecksFile::parse(&text).map_err(|e| Fail::new("failed", format!("{} can't be read: {e}", file.display())).with_fix("Fix the file, or turn the check off on the Rules screen."))?.checks;
    let branch = rule_hooks::branch(&top);
    let (changes, messages): (Vec<Changed>, Vec<String>) = match stage {
        Stage::PreCommit => (rule_hooks::staged(&top), Vec::new()),
        Stage::CommitMsg => {
            let path = args.words.get(1).ok_or_else(|| Fail::usage("commit-msg passes the message file; none was given."))?;
            let msg = std::fs::read_to_string(top.join(path)).or_else(|_| std::fs::read_to_string(path)).map_err(|e| Fail::new("failed", format!("{path}: {e}")))?;
            (Vec::new(), vec![rule_checks::clean_message(&msg)])
        }
        Stage::PrePush => rule_hooks::push_base(&top).map(|b| rule_hooks::since(&top, &b)).unwrap_or_default(),
        _ => {
            let base = args.value("from").map(String::from).or_else(|| std::env::var("GITHUB_BASE_REF").ok().filter(|b| !b.is_empty()).map(|b| format!("origin/{b}"))).or_else(|| rule_hooks::push_base(&top));
            let base = base.ok_or_else(|| Fail::usage("Nothing to compare with: this branch has no upstream.").with_fix("Pass --from <base>, such as --from origin/main."))?;
            rule_hooks::since(&top, &base)
        }
    };
    let var = |k: &str| std::env::var(k).ok();
    let agent = rule_checks::by_agent(var);
    let allowed = rule_checks::overrides(var);
    let input = Inputs { branch: branch.as_deref(), changes: &changes, messages: &messages };
    let violations: Vec<Violation> = rule_checks::evaluate(&checks, stage, &input, &allowed, &mut |c| shell(&top, c));
    if !violations.is_empty() {
        let at_ms = now_ms();
        let events: Vec<CheckEvent> = violations.iter().map(|v| CheckEvent { at_ms, stage, check: v.check.clone(), rule: v.rule.clone(), file: v.file.clone(), reason: v.reason.clone(), overridden: v.overridden, agent }).collect();
        rule_hooks::log(&top, &events);
    }
    let blocked: Vec<&Violation> = violations.iter().filter(|v| !v.overridden).collect();
    let mut lines: Vec<String> = violations.iter().map(Violation::line).collect();
    if !blocked.is_empty() {
        let ids: Vec<&str> = blocked.iter().map(|v| v.check.as_str()).collect();
        lines.push(if agent {
            "Agents can't override rule checks. Change what you're committing so it follows the rule.".into()
        } else {
            format!("To let it through once (logged): {}={} git {}", rule_checks::OVERRIDE_ENV, ids.join(","), if stage == Stage::PrePush { "push" } else { "commit …" })
        });
    } else if stage == Stage::Ci && violations.is_empty() {
        lines.push(format!("{} rule {} passed.", checks.len(), if checks.len() == 1 { "check" } else { "checks" }));
    }
    let code = u8::from(!blocked.is_empty());
    Ok(Outcome { result: json!({ "stage": stage, "checks": checks.len(), "violations": violations }), text: lines.join("\n"), code })
}
