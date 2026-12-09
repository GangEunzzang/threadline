use crate::event::{Event, EventKind};
use serde::{Deserialize, Serialize};

/// Idle times a cloud machine may be stopped after, in minutes.
pub const IDLE_CHOICES: [u32; 3] = [10, 20, 60];
pub const DEFAULT_IDLE_MIN: u32 = 20;

/// A place a feature can run other than this Mac, as one provider sees it right now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CloudProvider {
    pub id: String,
    pub label: String,
    /// What the machine is, e.g. "2 cores · 8 GB · Linux".
    pub machine: String,
    pub ready: bool,
    /// Why it can't be used yet, and what to do about it.
    pub reason: Option<String>,
    /// A command that fixes `reason`, such as signing in with the needed scope.
    pub fix: Option<String>,
    /// Billed by the provider; None when it costs nothing or isn't known.
    pub cost_per_hour: Option<f64>,
    /// Free to run, like Docker on this Mac.
    pub free: bool,
    /// Tried end to end with Threadline. Others follow their CLI's documentation and may need adjusting.
    pub tested: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CloudState {
    Starting,
    Ready,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CloudStop {
    /// The person stopped it.
    You,
    /// Nothing ran for the idle time they picked.
    Idle,
}

/// A feature's cloud machine, projected from its thread.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CloudView {
    pub provider: String,
    pub label: String,
    pub machine: String,
    pub state: CloudState,
    /// The provider's name for the machine, once it exists.
    pub name: Option<String>,
    /// The feature's folder on the machine.
    pub dir: Option<String>,
    pub region: Option<String>,
    pub cost_per_hour: Option<f64>,
    pub idle_min: u32,
    /// When the current running stretch began; None while it isn't running.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub up_since_ms: Option<i64>,
    /// Running time of earlier stretches.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub used_ms: i64,
    pub stopped_by: Option<CloudStop>,
    pub error: Option<String>,
    /// What it's doing now or did last, e.g. "Copying the branch".
    pub step: Option<String>,
    /// A command that opens a shell on the machine.
    pub shell: Option<String>,
    /// Files the last run changed there and brought back to the feature folder.
    pub pulled: Option<u32>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_ms: i64,
}

impl CloudView {
    /// The feature's machine, or None when the feature runs on this Mac.
    pub fn project(events: &[Event]) -> Option<CloudView> {
        let mut view: Option<CloudView> = None;
        for e in events {
            match &e.kind {
                EventKind::CloudRequested { provider, label, machine, idle_min, cost_per_hour } => {
                    view = Some(CloudView {
                        provider: provider.clone(),
                        label: label.clone(),
                        machine: machine.clone(),
                        state: CloudState::Starting,
                        name: None,
                        dir: None,
                        region: None,
                        cost_per_hour: *cost_per_hour,
                        idle_min: *idle_min,
                        up_since_ms: None,
                        used_ms: 0,
                        stopped_by: None,
                        error: None,
                        step: None,
                        shell: None,
                        pulled: None,
                        started_ms: e.at_ms,
                    })
                }
                EventKind::CloudStep { text } => {
                    if let Some(v) = view.as_mut() {
                        v.step = Some(text.clone());
                    }
                }
                EventKind::CloudReady { name, dir, region, shell } => {
                    if let Some(v) = view.as_mut() {
                        v.state = CloudState::Ready;
                        v.name = Some(name.clone());
                        v.dir = Some(dir.clone());
                        v.region = region.clone();
                        v.shell = Some(shell.clone());
                        v.up_since_ms.get_or_insert(e.at_ms);
                        v.stopped_by = None;
                        v.error = None;
                        v.step = None;
                    }
                }
                EventKind::CloudPulled { files } => {
                    if let Some(v) = view.as_mut() {
                        v.pulled = Some(*files);
                    }
                }
                EventKind::CloudStopping => {
                    if let Some(v) = view.as_mut() {
                        v.state = CloudState::Stopping;
                    }
                }
                EventKind::CloudStopped { by } => {
                    if let Some(v) = view.as_mut() {
                        v.state = CloudState::Stopped;
                        v.stopped_by = Some(*by);
                        if let Some(since) = v.up_since_ms.take() {
                            v.used_ms += (e.at_ms - since).max(0);
                        }
                        v.step = None;
                    }
                }
                EventKind::CloudFailed { message } => {
                    if let Some(v) = view.as_mut() {
                        if let Some(since) = v.up_since_ms.take() {
                            v.used_ms += (e.at_ms - since).max(0);
                        }
                        v.state = CloudState::Failed;
                        v.error = Some(message.clone());
                        v.step = None;
                    }
                }
                EventKind::CloudRemoved { .. } => view = None,
                _ => {}
            }
        }
        view
    }

    /// Running time so far, counting the current stretch up to `now_ms`.
    pub fn running_ms(&self, now_ms: i64) -> i64 {
        self.used_ms + self.up_since_ms.map(|s| (now_ms - s).max(0)).unwrap_or(0)
    }

    /// What the machine has cost so far, when the provider bills by the hour.
    pub fn cost_so_far(&self, now_ms: i64) -> Option<f64> {
        self.cost_per_hour.map(|rate| rate * self.running_ms(now_ms) as f64 / 3_600_000.0)
    }

    /// Whether nothing has run for the idle time since `last_active_ms`.
    pub fn idle_for(&self, last_active_ms: i64, now_ms: i64) -> bool {
        self.state == CloudState::Ready && now_ms - last_active_ms >= i64::from(self.idle_min) * 60_000
    }
}

/// When the feature last did anything on its machine: a run ending or starting, or the machine coming up.
pub fn last_active_ms(events: &[Event]) -> Option<i64> {
    events
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EventKind::CloudReady { .. } | EventKind::RunStarted { .. } | EventKind::RunFinished { .. } | EventKind::MessageSent { .. } | EventKind::CloudPulled { .. }))
        .map(|e| e.at_ms)
}

/// How to start a program on a machine elsewhere so that its input and output stream through this Mac.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteExec {
    /// Words that come before the program, e.g. `docker exec -i -w /work tl-feat-3`.
    pub prefix: Vec<String>,
    /// The folder the program runs in there.
    pub dir: String,
    /// The provider runs a shell line rather than words (as ssh does), so the program goes in as one quoted line.
    pub line: bool,
}

impl RemoteExec {
    pub fn argv(&self, bin: &str, args: &[String]) -> Vec<String> {
        let mut out = self.prefix.clone();
        if self.line {
            let words: Vec<String> = std::iter::once(bin.to_string()).chain(args.iter().cloned()).map(|w| shell_quote(&w)).collect();
            out.push(format!("cd {} && exec {}", shell_quote(&self.dir), words.join(" ")));
        } else {
            out.push(bin.to_string());
            out.extend(args.iter().cloned());
        }
        out
    }
}

pub fn shell_quote(word: &str) -> String {
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:@,+%".contains(c)) {
        return word.to_string();
    }
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// The machine's name at the provider: short, lower case, and unique per repository and feature.
pub fn machine_name(repo_name: &str, feature: &str) -> String {
    let clean = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>();
    let repo: String = clean(repo_name).trim_matches('-').chars().take(24).collect();
    format!("tl-{}-{}", repo.trim_end_matches('-'), clean(feature))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::FeatureId;

    fn ev(seq: i64, at_ms: i64, kind: EventKind) -> Event {
        Event { seq, feature_id: FeatureId::from_number(1), at_ms, v: 1, kind }
    }

    fn requested() -> EventKind {
        EventKind::CloudRequested { provider: "docker".into(), label: "Docker".into(), machine: "Linux".into(), idle_min: 20, cost_per_hour: Some(0.36) }
    }

    fn ready() -> EventKind {
        EventKind::CloudReady { name: "tl-x".into(), dir: "/root/threadline/FEAT-1".into(), region: None, shell: "docker exec -it tl-x sh".into() }
    }

    #[test]
    fn a_machine_counts_its_running_time_across_stops() {
        let events = vec![
            ev(1, 0, requested()),
            ev(2, 1_000, ready()),
            ev(3, 3_601_000, EventKind::CloudStopped { by: CloudStop::Idle }),
            ev(4, 4_000_000, ready()),
        ];
        let view = CloudView::project(&events).expect("in the cloud");
        assert_eq!(view.state, CloudState::Ready);
        assert_eq!(view.used_ms, 3_600_000);
        assert_eq!(view.running_ms(4_000_000 + 1_800_000), 5_400_000);
        let cost = view.cost_so_far(4_000_000 + 1_800_000).expect("billed");
        assert!((cost - 0.54).abs() < 1e-9);
    }

    #[test]
    fn a_removed_machine_leaves_the_feature_on_this_mac() {
        let events = vec![ev(1, 0, requested()), ev(2, 5, ready()), ev(3, 9, EventKind::CloudRemoved { files: 2 })];
        assert!(CloudView::project(&events).is_none());
    }

    #[test]
    fn a_failure_keeps_the_message_and_stops_the_clock() {
        let events = vec![ev(1, 0, requested()), ev(2, 10, EventKind::CloudStep { text: "Copying".into() }), ev(3, 20, EventKind::CloudFailed { message: "no docker".into() })];
        let view = CloudView::project(&events).expect("kept");
        assert_eq!(view.state, CloudState::Failed);
        assert_eq!(view.error.as_deref(), Some("no docker"));
        assert_eq!(view.step, None);
        assert_eq!(view.running_ms(1_000), 0);
    }

    #[test]
    fn idle_counts_from_the_last_activity() {
        let events = vec![ev(1, 0, requested()), ev(2, 0, ready())];
        let view = CloudView::project(&events).expect("ready");
        assert!(!view.idle_for(0, 19 * 60_000));
        assert!(view.idle_for(0, 20 * 60_000));
        assert_eq!(last_active_ms(&events), Some(0));
    }

    #[test]
    fn remote_programs_get_words_or_one_quoted_line() {
        let docker = RemoteExec { prefix: vec!["docker".into(), "exec".into(), "-i".into(), "tl-x".into()], dir: "/w".into(), line: false };
        assert_eq!(docker.argv("claude", &["-p".into(), "it's".into()]), vec!["docker", "exec", "-i", "tl-x", "claude", "-p", "it's"]);
        let ssh = RemoteExec { prefix: vec!["gh".into(), "codespace".into(), "ssh".into(), "--".into()], dir: "/home/me/threadline/FEAT-1".into(), line: true };
        let argv = ssh.argv("claude", &["-p".into(), "it's".into()]);
        assert_eq!(argv.last().map(String::as_str), Some("cd /home/me/threadline/FEAT-1 && exec claude -p 'it'\\''s'"));
    }

    #[test]
    fn machine_names_are_safe_for_every_provider() {
        assert_eq!(machine_name("My Shop_API", "FEAT-12"), "tl-my-shop-api-feat-12");
    }
}
