//! Messages between a lead and its workers, and the decisions only the person can make.

use crate::event::{Event, EventKind};
use crate::ids::FeatureId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum MailKind {
    /// A question for the recipient; the sender may wait for the reply.
    Ask,
    /// Progress for the lead; nothing to answer.
    Report,
    /// The answer to an ask.
    Reply,
    Send,
}

impl MailKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Report => "report",
            Self::Reply => "reply",
            Self::Send => "send",
        }
    }
}

/// How a message reached its recipient.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Delivery {
    /// Straight into its running session.
    Live,
    /// Waits for its current turn to end, then goes as the next one.
    Queued,
    /// Its agent was idle and started a turn with it.
    Started,
    /// It was waiting on `ask` or a gate, and got this as the answer.
    Answered,
    /// It couldn't go out; `why` says what's in the way. It stays in the inbox.
    Held { why: String },
}

/// One message in a lead's mailbox. `from` is none when the person wrote it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Mail {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    pub from: Option<FeatureId>,
    pub to: FeatureId,
    pub kind: MailKind,
    pub text: String,
    /// The ask this answers.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub reply_to: Option<i64>,
    pub delivery: Delivery,
    /// The recipient listed it in its inbox.
    pub read: bool,
}

/// A decision an agent can't make; its task waits until the person picks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GateView {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: i64,
    pub question: String,
    pub options: Vec<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

/// What a feature's agent sees with `threadline orchestration inbox`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Inbox {
    pub id: FeatureId,
    /// The lead whose mailbox it is.
    pub lead: FeatureId,
    /// To and from this feature, oldest first.
    pub mail: Vec<Mail>,
    pub unread: u32,
}

/// Every message in the lead's mailbox, oldest first.
pub fn mailbox(lead_events: &[Event]) -> Vec<Mail> {
    let mut out: Vec<Mail> = Vec::new();
    for e in lead_events {
        match &e.kind {
            EventKind::MailPosted { from, to, kind, text, reply_to, delivery } => out.push(Mail {
                seq: e.seq,
                at_ms: e.at_ms,
                from: from.clone(),
                to: to.clone(),
                kind: *kind,
                text: text.clone(),
                reply_to: *reply_to,
                delivery: delivery.clone(),
                read: false,
            }),
            EventKind::MailRead { reader, upto } => {
                for m in out.iter_mut().filter(|m| &m.to == reader && m.seq <= *upto) {
                    m.read = true;
                }
            }
            _ => {}
        }
    }
    out
}

/// The part of the mailbox one feature takes part in.
pub fn inbox(lead: &FeatureId, id: &FeatureId, lead_events: &[Event]) -> Inbox {
    let mail: Vec<Mail> = mailbox(lead_events).into_iter().filter(|m| &m.to == id || m.from.as_ref() == Some(id)).collect();
    let unread = mail.iter().filter(|m| &m.to == id && !m.read).count() as u32;
    Inbox { id: id.clone(), lead: lead.clone(), mail, unread }
}

/// The gate still open on a feature, from its own events.
pub fn open_gate(events: &[Event]) -> Option<GateView> {
    let mut gate = None;
    for e in events {
        match &e.kind {
            EventKind::GateOpened { question, options } => gate = Some(GateView { seq: e.seq, question: question.clone(), options: options.clone(), at_ms: e.at_ms }),
            EventKind::GateResolved { .. } => gate = None,
            _ => {}
        }
    }
    gate
}

/// The text a recipient's agent gets in its session.
pub fn delivered_text(mail_from: Option<(&FeatureId, &str)>, kind: MailKind, text: &str) -> String {
    let who = match mail_from {
        Some((id, role)) => format!("{id} ({role})"),
        None => "the person".to_string(),
    };
    let head = match kind {
        MailKind::Ask => format!("Question from {who}"),
        MailKind::Report => format!("Progress from {who}"),
        MailKind::Reply => format!("Reply from {who}"),
        MailKind::Send => format!("Message from {who}"),
    };
    let tail = match (kind, mail_from) {
        (MailKind::Ask, Some((id, _))) => format!("\n\nAnswer with: threadline orchestration reply {id} \"<answer>\""),
        _ => String::new(),
    };
    format!("{head}:\n{}{tail}", text.trim())
}

/// The text the agent waiting on a gate gets once the person picks.
pub fn decision_text(question: &str, choice: &str, note: Option<&str>) -> String {
    let note = note.map(str::trim).filter(|n| !n.is_empty()).map(|n| format!("\n{n}")).unwrap_or_default();
    format!("The person decided \"{}\": {}{note}", question.trim(), choice.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> FeatureId {
        FeatureId::parse(s).expect("id")
    }

    fn ev(seq: i64, kind: EventKind) -> Event {
        Event { seq, feature_id: id("FEAT-1"), at_ms: seq * 10, v: 1, kind }
    }

    fn post(seq: i64, from: Option<&str>, to: &str, kind: MailKind, text: &str) -> Event {
        ev(seq, EventKind::MailPosted { from: from.map(id), to: id(to), kind, text: text.into(), reply_to: None, delivery: Delivery::Live })
    }

    #[test]
    fn an_inbox_holds_what_a_feature_sent_and_got_and_counts_unread() {
        let events = vec![
            post(1, Some("FEAT-2"), "FEAT-1", MailKind::Ask, "Which table?"),
            post(2, Some("FEAT-1"), "FEAT-2", MailKind::Reply, "orders"),
            post(3, Some("FEAT-3"), "FEAT-1", MailKind::Report, "Half done"),
            post(4, None, "FEAT-2", MailKind::Send, "Keep it small"),
        ];
        let lead = inbox(&id("FEAT-1"), &id("FEAT-1"), &events);
        assert_eq!(lead.mail.len(), 3);
        assert_eq!(lead.unread, 2);
        let worker = inbox(&id("FEAT-1"), &id("FEAT-2"), &events);
        assert_eq!(worker.mail.iter().map(|m| m.seq).collect::<Vec<_>>(), [1, 2, 4]);
        assert_eq!(worker.unread, 2);
    }

    #[test]
    fn reading_marks_only_the_readers_mail_up_to_then() {
        let mut events = vec![post(1, Some("FEAT-2"), "FEAT-1", MailKind::Report, "a"), post(2, Some("FEAT-1"), "FEAT-2", MailKind::Send, "b")];
        events.push(ev(3, EventKind::MailRead { reader: id("FEAT-1"), upto: 2 }));
        events.push(post(4, Some("FEAT-3"), "FEAT-1", MailKind::Report, "c"));
        let lead = inbox(&id("FEAT-1"), &id("FEAT-1"), &events);
        assert_eq!(lead.unread, 1);
        assert!(lead.mail.iter().find(|m| m.seq == 1).is_some_and(|m| m.read));
        assert_eq!(inbox(&id("FEAT-1"), &id("FEAT-2"), &events).unread, 1);
    }

    #[test]
    fn a_gate_stays_open_until_resolved() {
        let opened = ev(5, EventKind::GateOpened { question: "Drop the old column?".into(), options: vec!["Drop".into(), "Keep".into()] });
        assert_eq!(open_gate(std::slice::from_ref(&opened)).map(|g| g.options.len()), Some(2));
        let resolved = ev(6, EventKind::GateResolved { choice: "Keep".into(), note: None });
        assert_eq!(open_gate(&[opened, resolved]), None);
    }

    #[test]
    fn delivered_text_says_who_and_how_to_answer() {
        let f2 = id("FEAT-2");
        let t = delivered_text(Some((&f2, "worker, Codex")), MailKind::Ask, " Which table? ");
        assert!(t.starts_with("Question from FEAT-2 (worker, Codex):\nWhich table?"));
        assert!(t.contains("threadline orchestration reply FEAT-2"));
        assert_eq!(delivered_text(None, MailKind::Send, "Hi"), "Message from the person:\nHi");
        assert_eq!(decision_text("Drop it?", "Keep", Some("  for now ")), "The person decided \"Drop it?\": Keep\nfor now");
    }
}
