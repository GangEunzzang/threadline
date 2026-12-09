use std::time::{Duration, Instant};

pub const HANG: Duration = Duration::from_secs(5);
/// A tick this late means the Mac slept or the process was suspended, not that the window froze.
const SUSPENDED: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Started { secs: u64 },
    Ended { secs: u64 },
}

/// Heartbeats come from the window every second; silence while it was visible is a freeze.
#[derive(Default)]
pub struct Watchdog {
    last_beat: Option<Instant>,
    awake: bool,
    last_tick: Option<Instant>,
    hung_from: Option<Instant>,
}

impl Watchdog {
    pub fn beat(&mut self, now: Instant, awake: bool) -> Option<Action> {
        let ended = self.hung_from.take().map(|from| Action::Ended { secs: now.saturating_duration_since(from).as_secs() });
        self.last_beat = Some(now);
        self.awake = awake;
        ended
    }

    pub fn has_beat(&self) -> bool {
        self.last_beat.is_some()
    }

    pub fn tick(&mut self, now: Instant) -> Option<Action> {
        if self.last_tick.is_some_and(|t| now.saturating_duration_since(t) > SUSPENDED) && self.hung_from.is_none() {
            self.last_beat = self.last_beat.map(|_| now);
        }
        self.last_tick = Some(now);
        let last = self.last_beat?;
        let silent = now.saturating_duration_since(last);
        if self.hung_from.is_none() && self.awake && silent >= HANG {
            self.hung_from = Some(last);
            return Some(Action::Started { secs: silent.as_secs() });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(w: &mut Watchdog, start: Instant, from: u64, to: u64) -> Vec<Action> {
        (from..=to).filter_map(|s| w.tick(start + Duration::from_secs(s))).collect()
    }

    #[test]
    fn reports_a_freeze_once_and_its_end() {
        let t = Instant::now();
        let mut w = Watchdog::default();
        assert_eq!(w.beat(t, true), None);
        assert_eq!(run(&mut w, t, 1, 12), vec![Action::Started { secs: 5 }]);
        assert_eq!(w.beat(t + Duration::from_secs(12), true), Some(Action::Ended { secs: 12 }));
        assert_eq!(run(&mut w, t, 13, 15), vec![]);
    }

    #[test]
    fn a_freeze_that_never_ends_is_still_reported() {
        let t = Instant::now();
        let mut w = Watchdog::default();
        w.beat(t, true);
        assert_eq!(run(&mut w, t, 1, 600), vec![Action::Started { secs: 5 }]);
    }

    #[test]
    fn ignores_hidden_windows_sleep_and_no_heartbeat_yet() {
        let t = Instant::now();
        let mut w = Watchdog::default();
        assert_eq!(run(&mut w, t, 1, 10), vec![], "no heartbeat yet");
        w.beat(t + Duration::from_secs(10), false);
        assert_eq!(run(&mut w, t, 11, 30), vec![], "window hidden");
        w.beat(t + Duration::from_secs(30), true);
        w.tick(t + Duration::from_secs(31));
        assert_eq!(w.tick(t + Duration::from_secs(3600)), None, "the Mac slept");
        assert_eq!(w.beat(t + Duration::from_secs(3601), true), None);
    }
}
