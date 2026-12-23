use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use tl_api::{HookAdded, HookDiffKind, HookDiffLine, HookPlanFile, HookPlan};
use tl_core::t;

/// What was agreed to, per settings file: the hooks, as `event<TAB>command`.
const FILE: &str = "hook-consent.json";
const CONTEXT: usize = 2;

/// One agent settings file as it is and as it would be written.
pub struct Change {
    pub agent: &'static str,
    pub name: &'static str,
    pub path: PathBuf,
    pub before: String,
    pub after: String,
}

fn hooks_of(text: &str) -> Vec<(String, String)> {
    let Ok(top) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let mut out = Vec::new();
    for (event, groups) in top.get("hooks").and_then(Value::as_object).into_iter().flatten() {
        for g in groups.as_array().into_iter().flatten() {
            for h in g.get("hooks").and_then(Value::as_array).into_iter().flatten() {
                if let Some(c) = h.get("command").and_then(Value::as_str) {
                    out.push((event.clone(), c.to_string()));
                }
            }
        }
    }
    out
}

impl Change {
    fn added(&self) -> Vec<(String, String)> {
        let mut had = hooks_of(&self.before);
        hooks_of(&self.after)
            .into_iter()
            .filter(|h| match had.iter().position(|x| x == h) {
                Some(i) => {
                    had.swap_remove(i);
                    false
                }
                None => true,
            })
            .collect()
    }
}

type Agreed = BTreeMap<String, BTreeSet<String>>;

fn agreed(data_dir: &Path) -> Agreed {
    std::fs::read_to_string(data_dir.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn entry((event, command): &(String, String)) -> String {
    format!("{event}\t{command}")
}

fn asks(agreed: &Agreed, c: &Change) -> bool {
    let known = agreed.get(c.path.to_string_lossy().as_ref());
    c.added().iter().any(|h| known.is_none_or(|k| !k.contains(&entry(h))))
}

fn token(changes: &[Change]) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for c in changes {
        (c.path.as_os_str(), &c.before, &c.after).hash(&mut h);
    }
    format!("{:016x}", h.finish())
}

/// The lines that differ, each stretch with a little of what surrounds it.
fn diff(before: &str, after: &str) -> Vec<HookDiffLine> {
    let (a, b): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let mut lcs = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let mut all: Vec<HookDiffLine> = Vec::new();
    let line = |kind, text: &str| HookDiffLine { kind, text: text.to_string() };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            all.push(line(HookDiffKind::Same, a[i]));
            i += 1;
            j += 1;
        } else if i < a.len() && (j == b.len() || lcs[i + 1][j] >= lcs[i][j + 1]) {
            all.push(line(HookDiffKind::Del, a[i]));
            i += 1;
        } else {
            all.push(line(HookDiffKind::Add, b[j]));
            j += 1;
        }
    }
    let near = |at: usize| all[at.saturating_sub(CONTEXT)..(at + CONTEXT + 1).min(all.len())].iter().any(|l| l.kind != HookDiffKind::Same);
    let mut out: Vec<HookDiffLine> = Vec::new();
    for (at, l) in all.iter().enumerate() {
        if near(at) {
            out.push(l.clone());
        } else if out.last().is_some_and(|l| l.kind != HookDiffKind::Gap) {
            out.push(line(HookDiffKind::Gap, ""));
        }
    }
    if out.last().is_some_and(|l| l.kind == HookDiffKind::Gap) {
        out.pop();
    }
    out
}

/// What would be written, for the person to read before agreeing. Files that stay as they are aren't listed.
pub fn plan(data_dir: &Path, changes: &[Change]) -> HookPlan {
    let agreed = agreed(data_dir);
    let changes: Vec<&Change> = changes.iter().filter(|c| c.before != c.after).collect();
    HookPlan {
        token: token(&changes.iter().map(|c| Change { agent: c.agent, name: c.name, path: c.path.clone(), before: c.before.clone(), after: c.after.clone() }).collect::<Vec<_>>()),
        needs_consent: changes.iter().any(|c| asks(&agreed, c)),
        files: changes
            .iter()
            .map(|c| HookPlanFile {
                agent: c.agent.into(),
                name: c.name.into(),
                path: c.path.to_string_lossy().into_owned(),
                creates: !c.path.is_file(),
                hooks: c.added().into_iter().map(|(event, command)| HookAdded { event, command }).collect(),
                diff: diff(&c.before, &c.after),
            })
            .collect(),
    }
}

/// True when these changes add nothing the person hasn't agreed to for that file.
pub fn agreed_to(data_dir: &Path, changes: &[Change]) -> bool {
    let agreed = agreed(data_dir);
    !changes.iter().any(|c| asks(&agreed, c))
}

/// The one place hooks are written into an agent's settings. New hooks go in only with the token of the plan the person
/// was shown, or when they agreed to the same hooks in that file before; taking Threadline's hooks out needs neither.
pub fn apply(data_dir: &Path, changes: Vec<Change>, consent: Option<&str>) -> Result<(), String> {
    let changes: Vec<Change> = changes.into_iter().filter(|c| c.before != c.after).collect();
    let mut known = agreed(data_dir);
    if let Some(first) = changes.iter().find(|c| asks(&known, c)) {
        let path = first.path.display();
        match consent {
            None => return Err(t!("Threadline hasn't been allowed to add hooks to {path}. Look at what it would add first.", "{path}에 훅을 넣어도 되는지 아직 확인받지 않았어요. 먼저 추가될 내용을 확인해 주세요.", path = path)),
            Some(given) if given != token(&changes) => return Err(t!("{path} changed since you looked. Look at what would be added again.", "확인한 뒤에 {path}이(가) 바뀌었어요. 추가될 내용을 다시 확인해 주세요.", path = path)),
            Some(_) => {}
        }
        for c in &changes {
            known.entry(c.path.to_string_lossy().into_owned()).or_default().extend(c.added().iter().map(entry));
        }
        let file = data_dir.join(FILE);
        std::fs::create_dir_all(data_dir).map_err(|e| format!("{}: {e}", data_dir.display()))?;
        std::fs::write(&file, serde_json::to_string_pretty(&known).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    for c in &changes {
        if c.after.trim().is_empty() && c.path.is_file() {
            std::fs::remove_file(&c.path).map_err(|e| format!("{}: {e}", c.path.display()))?;
        } else {
            crate::agent_hooks::write(&c.path, &c.before, &c.after)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "{\n  \"model\": \"fable\",\n  \"permissions\": {\n    \"allow\": [\n      \"Bash\"\n    ]\n  }\n}\n";
    const AFTER: &str = "{\n  \"model\": \"fable\",\n  \"permissions\": {\n    \"allow\": [\n      \"Bash\"\n    ]\n  },\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"tl stop\"\n          }\n        ]\n      }\n    ]\n  }\n}\n";

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tl-hook-consent-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("home")).expect("temp folder");
        d
    }

    fn change(d: &Path, after: &str) -> Change {
        let path = d.join("home/settings.json");
        Change { agent: "claude_code", name: "Claude Code", before: std::fs::read_to_string(&path).unwrap_or_default(), path, after: after.into() }
    }

    #[test]
    fn nothing_is_written_until_the_plan_that_was_shown_is_agreed_to() {
        let d = dir("gate");
        let file = d.join("home/settings.json");
        std::fs::write(&file, BEFORE).expect("settings");

        let shown = plan(&d, &[change(&d, AFTER)]);
        assert!(shown.needs_consent);
        assert_eq!(shown.files.len(), 1);
        assert_eq!(shown.files[0].hooks, vec![HookAdded { event: "Stop".into(), command: "tl stop".into() }]);
        assert!(!shown.files[0].creates);
        let added: Vec<&str> = shown.files[0].diff.iter().filter(|l| l.kind == HookDiffKind::Add).map(|l| l.text.as_str()).collect();
        assert!(added.contains(&"            \"command\": \"tl stop\""), "{added:?}");
        assert!(!shown.files[0].diff.iter().any(|l| l.text.contains("fable")), "untouched lines far from the change are left out");

        assert!(apply(&d, vec![change(&d, AFTER)], None).is_err());
        assert!(apply(&d, vec![change(&d, AFTER)], Some("0000")).is_err());
        assert_eq!(std::fs::read_to_string(&file).expect("settings"), BEFORE, "declining leaves the file byte for byte");

        apply(&d, vec![change(&d, AFTER)], Some(&shown.token)).expect("agreed");
        assert_eq!(std::fs::read_to_string(&file).expect("settings"), AFTER);
    }

    #[test]
    fn the_same_hooks_are_not_asked_about_twice_but_different_ones_are() {
        let d = dir("again");
        let file = d.join("home/settings.json");
        std::fs::write(&file, BEFORE).expect("settings");
        let shown = plan(&d, &[change(&d, AFTER)]);
        apply(&d, vec![change(&d, AFTER)], Some(&shown.token)).expect("agreed");

        apply(&d, vec![change(&d, BEFORE)], None).expect("taking hooks out needs no consent");
        assert_eq!(std::fs::read_to_string(&file).expect("settings"), BEFORE);
        assert!(!plan(&d, &[change(&d, AFTER)]).needs_consent);
        apply(&d, vec![change(&d, AFTER)], None).expect("agreed to before");

        std::fs::write(&file, BEFORE).expect("settings");
        let other = AFTER.replace("tl stop", "/elsewhere/tl stop");
        assert!(plan(&d, &[change(&d, &other)]).needs_consent, "another command is another question");
        assert!(apply(&d, vec![change(&d, &other)], None).is_err());

        std::fs::write(&file, BEFORE.replace("fable", "other")).expect("settings");
        assert!(apply(&d, vec![change(&d, &other)], Some(&plan(&d, &[Change { before: BEFORE.into(), ..change(&d, &other) }]).token)).is_err(), "the file changed since the plan was shown");
    }
}
