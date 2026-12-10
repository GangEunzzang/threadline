use crate::usage::{UsageReport, UsageStatus};
use serde::{Deserialize, Serialize};

/// The agent's own sign-in (`~/.claude`, `~/.codex`, or whatever its config folder variable says).
pub const SYSTEM_ACCOUNT: &str = "system";

/// One sign-in of an agent CLI that Threadline can run with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub agent: String,
    /// The config folder the CLI keeps this account's sign-in and sessions in. None for the agent's own.
    #[serde(default)]
    pub dir: Option<String>,
    #[serde(default)]
    pub added_ms: i64,
}

impl Account {
    pub fn system(agent: &str) -> Self {
        Self { id: SYSTEM_ACCOUNT.into(), agent: agent.into(), dir: None, added_ms: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AccountPrefs {
    /// A run that hits its limit goes on with the next ready account of the same agent.
    #[serde(default = "yes")]
    pub auto_switch: bool,
    /// A run that stopped at a limit goes on by itself once an account is ready again.
    #[serde(default = "yes")]
    pub auto_continue: bool,
    /// A switch leaves a note in the chat.
    #[serde(default = "yes")]
    pub note_switch: bool,
}

fn yes() -> bool {
    true
}

impl Default for AccountPrefs {
    fn default() -> Self {
        Self { auto_switch: true, auto_continue: true, note_switch: true }
    }
}

/// Every account on this Mac, in the order switching tries them, and which one each agent uses by default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AccountBook {
    #[serde(default)]
    pub accounts: Vec<Account>,
    /// `(agent, account id)`; an agent missing here uses its first account.
    #[serde(default)]
    pub defaults: Vec<(String, String)>,
    #[serde(default)]
    pub prefs: AccountPrefs,
}

impl AccountBook {
    /// Makes sure each agent has its own sign-in listed, first unless the person moved it.
    pub fn with_system(mut self, agents: &[&str]) -> Self {
        for agent in agents {
            if !self.accounts.iter().any(|a| a.agent == *agent && a.id == SYSTEM_ACCOUNT) {
                let at = self.accounts.iter().position(|a| a.agent == *agent).unwrap_or(self.accounts.len());
                self.accounts.insert(at, Account::system(agent));
            }
        }
        self
    }

    pub fn of(&self, agent: &str) -> Vec<&Account> {
        self.accounts.iter().filter(|a| a.agent == agent).collect()
    }

    pub fn get(&self, agent: &str, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.agent == agent && a.id == id)
    }

    pub fn default_for(&self, agent: &str) -> String {
        self.defaults
            .iter()
            .find(|(a, id)| a == agent && self.get(agent, id).is_some())
            .map(|(_, id)| id.clone())
            .or_else(|| self.of(agent).first().map(|a| a.id.clone()))
            .unwrap_or_else(|| SYSTEM_ACCOUNT.into())
    }

    pub fn set_default(&mut self, agent: &str, id: &str) {
        self.defaults.retain(|(a, _)| a != agent);
        self.defaults.push((agent.into(), id.into()));
    }

    /// Puts the agent's accounts in the given order; ids not listed keep their place after them.
    pub fn reorder(&mut self, agent: &str, ids: &[String]) {
        let mut mine: Vec<Account> = Vec::new();
        for id in ids {
            if let Some(a) = self.get(agent, id).cloned()
                && !mine.iter().any(|m| m.id == a.id)
            {
                mine.push(a);
            }
        }
        for a in self.of(agent) {
            if !mine.iter().any(|m| m.id == a.id) {
                mine.push(a.clone());
            }
        }
        let first = self.accounts.iter().position(|a| a.agent == agent).unwrap_or(self.accounts.len());
        self.accounts.retain(|a| a.agent != agent);
        let at = first.min(self.accounts.len());
        self.accounts.splice(at..at, mine);
    }
}

/// Signed in and not held back by a used-up limit right now.
pub fn ready(report: Option<&UsageReport>, now_ms: i64) -> bool {
    match report {
        None => true,
        Some(r) => !matches!(r.status, UsageStatus::SignedOut | UsageStatus::KeychainDenied) && r.blocked_until(now_ms).is_none(),
    }
}

/// The account a run should use: `wanted` when it's ready, otherwise (with switching on) the first ready
/// one in the list. `avoid` is an account that just hit its limit even if its reading doesn't show it yet.
pub fn pick<'a>(order: &[(&'a str, bool)], wanted: &'a str, avoid: Option<&str>, auto_switch: bool) -> &'a str {
    let usable = |id: &str, ok: bool| ok && Some(id) != avoid;
    if order.iter().any(|(id, ok)| *id == wanted && usable(id, *ok)) || !auto_switch {
        return wanted;
    }
    order.iter().find(|(id, ok)| usable(id, *ok)).map(|(id, _)| *id).unwrap_or(wanted)
}

/// The account a session was saved under: the account of the run that reported it. None for sessions
/// from before accounts or picked from the agent's own history, which live with the agent's own sign-in.
pub fn session_account(events: &[crate::event::Event], session: &str) -> Option<String> {
    use crate::event::EventKind;
    let mut accounts: Vec<(&crate::ids::RunId, &str)> = Vec::new();
    let mut found = None;
    for e in events {
        match &e.kind {
            EventKind::RunAccount { run_id, account } => accounts.push((run_id, account)),
            EventKind::AgentSession { run_id, session_id } if session_id == session => {
                found = accounts.iter().rev().find(|(r, _)| *r == run_id).map(|(_, a)| a.to_string()).or(found);
            }
            _ => {}
        }
    }
    found
}

/// Who an account is, read from the CLI's own files. Never holds a token.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AccountIdentity {
    pub email: Option<String>,
    pub org: Option<String>,
    pub plan: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AccountView {
    pub id: String,
    pub agent: String,
    pub email: Option<String>,
    pub org: Option<String>,
    pub plan: Option<String>,
    /// The agent's own sign-in rather than one Threadline keeps.
    pub system: bool,
    /// New runs use it unless a feature picked another.
    pub default: bool,
    /// Added in Threadline and not signed in yet.
    pub pending: bool,
    pub ready: bool,
    pub usage: Option<UsageReport>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub blocked_until: Option<i64>,
    /// The folder the CLI keeps this account in, for signing in by hand.
    pub dir: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AccountsView {
    pub accounts: Vec<AccountView>,
    pub prefs: AccountPrefs,
}

/// A feature's chosen account for one agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AccountPick {
    pub agent: String,
    pub account: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{LimitWindow, UsageSource};

    fn book() -> AccountBook {
        let extra = |id: &str, agent: &str| Account { id: id.into(), agent: agent.into(), dir: Some(format!("/p/{id}")), added_ms: 1 };
        AccountBook { accounts: vec![extra("w", "claude_code"), extra("c2", "codex")], ..Default::default() }.with_system(&["claude_code", "codex"])
    }

    #[test]
    fn each_agent_lists_its_own_sign_in_first() {
        let b = book();
        assert_eq!(b.of("claude_code").iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["system", "w"]);
        assert_eq!(b.of("codex").iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["system", "c2"]);
        assert_eq!(b.default_for("claude_code"), "system");
        assert_eq!(b.clone().with_system(&["claude_code"]).accounts.len(), 4, "added once");
    }

    #[test]
    fn order_and_default_can_change() {
        let mut b = book();
        b.reorder("claude_code", &["w".into(), "system".into()]);
        assert_eq!(b.of("claude_code")[0].id, "w");
        assert_eq!(b.of("codex")[0].id, "system", "other agents keep their order");
        assert_eq!(b.default_for("claude_code"), "w", "the first account is the default until one is picked");
        b.set_default("claude_code", "system");
        assert_eq!(b.default_for("claude_code"), "system");
        b.set_default("claude_code", "gone");
        assert_eq!(b.default_for("claude_code"), "w", "a removed default falls back to the first");
    }

    #[test]
    fn a_used_up_account_is_not_ready() {
        let full = UsageReport::ok("codex", vec![LimitWindow::new(300, 100.0, Some(5_000))], None, UsageSource::Account, 0);
        assert!(!ready(Some(&full), 1_000));
        assert!(ready(Some(&full), 6_000), "ready again after the reset");
        assert!(!ready(Some(&UsageReport::failed("codex", UsageStatus::SignedOut, None, 0)), 0));
        assert!(ready(Some(&UsageReport::failed("codex", UsageStatus::Unavailable, None, 0)), 0), "an unreachable account is still worth a try");
        assert!(ready(None, 0));
    }

    #[test]
    fn a_session_belongs_to_the_account_its_run_used() {
        use crate::event::{Event, EventKind};
        use crate::ids::{FeatureId, RunId};
        let id = FeatureId::from_number(1);
        let ev = |seq: i64, kind: EventKind| Event { seq, feature_id: id.clone(), at_ms: seq, v: 1, kind };
        let (r1, r2) = (RunId::new(&id, 1), RunId::new(&id, 2));
        let events = vec![
            ev(1, EventKind::RunAccount { run_id: r1.clone(), account: "system".into() }),
            ev(2, EventKind::AgentSession { run_id: r1, session_id: "s-1".into() }),
            ev(3, EventKind::RunAccount { run_id: r2.clone(), account: "work".into() }),
            ev(4, EventKind::AgentSession { run_id: r2, session_id: "s-2".into() }),
        ];
        assert_eq!(session_account(&events, "s-1").as_deref(), Some("system"));
        assert_eq!(session_account(&events, "s-2").as_deref(), Some("work"));
        assert_eq!(session_account(&events, "s-old"), None);
    }

    #[test]
    fn picks_the_next_ready_account_down_the_list() {
        let order = [("a", false), ("b", true), ("c", true)];
        assert_eq!(pick(&order, "a", None, true), "b");
        assert_eq!(pick(&order, "a", None, false), "a", "switching off keeps the wanted account");
        assert_eq!(pick(&order, "c", None, true), "c");
        assert_eq!(pick(&order, "b", Some("b"), true), "c", "the account that just hit its limit is skipped");
        assert_eq!(pick(&[("a", false), ("b", false)], "a", None, true), "a", "nothing ready keeps the wanted one");
    }
}
