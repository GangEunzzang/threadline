//! `threadline orchestration …`: messages between a lead and its workers, and decisions for the person.

use crate::fail::Fail;
use crate::show::{ago, clip};
use crate::{no_feature, parse, place, Ctx, Out};
use serde_json::Value;
use tl_api::Request;
use tl_core::mailbox::{Delivery, GateView, Inbox, Mail, MailKind};
use tl_core::FeatureId;

fn me() -> Result<FeatureId, Fail> {
    place::feature(None).map_err(no_feature)
}

fn timeout(ctx: &Ctx) -> Result<Option<u32>, Fail> {
    ctx.args.value("timeout").map(|t| t.parse::<u32>().map_err(|_| Fail::usage("--timeout takes seconds, like 600."))).transpose()
}

fn text_from(words: &[String], from: usize, usage: &str) -> Result<String, Fail> {
    let text = words.get(from..).map(|w| w.join(" ")).unwrap_or_default();
    if text.trim().is_empty() {
        return Err(Fail::usage(format!("Write the message: {usage}")));
    }
    Ok(text)
}

fn target(words: &[String], i: usize, usage: &str) -> Result<FeatureId, Fail> {
    words.get(i).and_then(|w| place::feature_id(w)).ok_or_else(|| Fail::usage(format!("Name who gets it: {usage}")))
}

pub(crate) fn delivery_text(d: &Delivery) -> String {
    match d {
        Delivery::Live => "delivered into its session".into(),
        Delivery::Queued => "queued for its next turn".into(),
        Delivery::Started => "woke its agent".into(),
        Delivery::Answered => "answered its wait".into(),
        Delivery::Held { why } => format!("held: {why}"),
    }
}

fn sent(mail: &Mail) -> Out {
    Out::new(serde_json::to_value(mail).unwrap_or_default(), format!("✓ {} to {} · {}", mail.kind.as_str(), mail.to, delivery_text(&mail.delivery)))
}

fn send(ctx: &mut Ctx, kind: MailKind, to: FeatureId, text: String) -> Result<Out, Fail> {
    let from = me()?;
    let repo = ctx.repo()?;
    let mail: Mail = parse(ctx.call(Request::MailSend { repo, from: Some(from), to, kind, text, reply_to: None })?)?;
    Ok(sent(&mail))
}

fn inbox_text(inbox: &Inbox) -> String {
    if inbox.mail.is_empty() {
        return format!("No messages for {} yet.", inbox.id);
    }
    let mut out = format!("{} · {} unread · mailbox of {}\n", inbox.id, inbox.unread, inbox.lead);
    for m in &inbox.mail {
        let from = m.from.as_ref().map(|f| f.to_string()).unwrap_or_else(|| "you".into());
        let new = if m.to == inbox.id && !m.read { "*" } else { " " };
        out.push_str(&format!("{new}{:>4} {from} → {} {}: {}\n", ago(m.at_ms), m.to, m.kind.as_str(), clip(&m.text.replace('\n', " "), 120)));
    }
    out
}

/// The words after `orchestration`.
pub fn run(ctx: &mut Ctx) -> Result<Out, Fail> {
    let words = ctx.args.words.clone();
    match words.get(1).map(String::as_str) {
        Some("inbox") | None => {
            let id = match words.get(2) {
                Some(w) => place::feature_id(w).ok_or_else(|| Fail::usage(format!("{w} isn't a feature. Use an id like FEAT-3.")))?,
                None => me()?,
            };
            let repo = ctx.repo()?;
            let inbox: Inbox = parse(ctx.call(Request::MailInbox { repo, id, read: Some(!ctx.args.flag("peek")) })?)?;
            Ok(Out::new(serde_json::to_value(&inbox).unwrap_or_default(), inbox_text(&inbox)))
        }
        Some("ask") => {
            let text = text_from(&words, 2, "threadline orchestration ask \"<question>\" [--to FEAT-n]")?;
            let from = me()?;
            let to = ctx.args.value("to").map(|t| place::feature_id(t).ok_or_else(|| Fail::usage(format!("{t} isn't a feature. Use an id like FEAT-3.")))).transpose()?;
            let timeout_s = timeout(ctx)?;
            let repo = ctx.repo()?;
            let v = ctx.call(Request::MailAsk { repo, from, to, text, timeout_s })?;
            match v.get("answer").and_then(Value::as_str) {
                Some(answer) => Ok(Out::new(v.clone(), answer.to_string())),
                None => {
                    let mut out = Out::new(v, "No reply yet. Finish your turn and say what you're waiting for; the reply comes as your next message.");
                    out.code = 3;
                    Ok(out)
                }
            }
        }
        Some("report") => {
            let text = text_from(&words, 2, "threadline orchestration report \"<progress>\"")?;
            let lead = ctx.feature(&me()?)?.parent.ok_or_else(|| Fail::usage("This feature has no lead to report to. Use threadline note for your own log."))?;
            send(ctx, MailKind::Report, lead, text)
        }
        Some("reply") => {
            let usage = "threadline orchestration reply FEAT-n \"<answer>\"";
            let to = target(&words, 2, usage)?;
            let text = text_from(&words, 3, usage)?;
            send(ctx, MailKind::Reply, to, text)
        }
        Some("send") => {
            let usage = "threadline orchestration send FEAT-n \"<message>\"";
            let to = target(&words, 2, usage)?;
            let text = text_from(&words, 3, usage)?;
            send(ctx, MailKind::Send, to, text)
        }
        Some("gate") => {
            let question = text_from(&words, 2, "threadline orchestration gate \"<what needs deciding>\" --options \"A|B\"")?;
            let options: Vec<String> = ctx.args.value("options").map(|o| o.split('|').map(str::trim).filter(|o| !o.is_empty()).map(str::to_string).collect()).unwrap_or_default();
            let id = me()?;
            let timeout_s = timeout(ctx)?;
            let repo = ctx.repo()?;
            let v = ctx.call(Request::GateOpen { repo, id, question, options, timeout_s })?;
            match v.get("choice").and_then(Value::as_str) {
                Some(choice) => Ok(Out::new(v.clone(), format!("The person decided: {choice}"))),
                None => {
                    let gate: Option<GateView> = v.get("gate").cloned().and_then(|g| serde_json::from_value(g).ok());
                    let what = gate.map(|g| g.question).unwrap_or_default();
                    let mut out = Out::new(v, format!("Waiting on the person to decide \"{what}\". Finish your turn and say you're waiting; the decision comes as your next message."));
                    out.code = 3;
                    Ok(out)
                }
            }
        }
        Some(other) => Err(Fail::usage(format!("orchestration takes inbox, ask, report, reply, send or gate, not {other}."))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inbox_marks_unread_mail_to_me() {
        let id = FeatureId::from_number(2);
        let lead = FeatureId::from_number(1);
        let mail = |seq, from: Option<FeatureId>, to: FeatureId, read| Mail { seq, at_ms: 0, from, to, kind: MailKind::Send, text: "hi\nthere".into(), reply_to: None, delivery: Delivery::Live, read };
        let inbox = Inbox { id: id.clone(), lead: lead.clone(), mail: vec![mail(1, None, id.clone(), false), mail(2, Some(id.clone()), lead.clone(), false)], unread: 1 };
        let text = inbox_text(&inbox);
        assert!(text.contains("you → FEAT-2 send: hi there"), "{text}");
        assert_eq!(text.lines().filter(|l| l.starts_with('*')).count(), 1);
        assert_eq!(delivery_text(&Delivery::Held { why: "x".into() }), "held: x");
    }
}
