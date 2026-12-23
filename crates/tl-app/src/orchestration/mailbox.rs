use super::PendingAsk;
use crate::session::SendOptions;
use crate::{App, AppError, AppResult};
use std::sync::mpsc;
use std::time::Duration;
use tl_core::mailbox::{decision_text, delivered_text, inbox, Delivery, GateView, Inbox, Mail, MailKind};
use tl_core::orchestration::MAX_WORKER_DEPTH;
use tl_core::{t, EventKind, FeatureId};

const MAX_OPTIONS: usize = 6;

impl App {
    /// The lead at the top of the feature's tree; the feature itself when it has no lead.
    pub(crate) fn root_of(&self, id: &FeatureId) -> AppResult<FeatureId> {
        let mut at = id.clone();
        for _ in 0..=MAX_WORKER_DEPTH {
            match self.load(&at)?.parent {
                Some(p) => at = p,
                None => break,
            }
        }
        Ok(at)
    }

    fn role(&self, id: &FeatureId) -> String {
        let Ok(f) = self.load(id) else { return String::new() };
        let agent = f.last_run.as_ref().map(|r| r.agent.clone()).or(f.waiting_agent.clone()).unwrap_or_default();
        let agent = match agent.as_str() {
            "claude_code" => "Claude Code",
            "codex" => "Codex",
            other => other,
        };
        let who = if f.parent.is_some() { "worker" } else { "lead" };
        if agent.is_empty() { who.to_string() } else { format!("{who}, {agent}") }
    }

    /// Hands the text to the feature's agent: to a waiting `ask` or gate, into its running session, queued for its next turn, or as a new turn.
    fn deliver(&self, to: &FeatureId, text: &str, answers: Option<bool>) -> Delivery {
        if let Some(gate) = answers {
            let waiting = self.inner.asks.lock().ok().and_then(|mut a| if a.get(to).is_some_and(|p| p.gate == gate) { a.remove(to) } else { None });
            if let Some(pending) = waiting
                && pending.answer.send(text.to_string()).is_ok()
            {
                return Delivery::Answered;
            }
        }
        let Ok(before) = self.load(to) else { return Delivery::Held { why: t!("{to} no longer exists.", "{to}이(가) 없어요.") } };
        let running = before.last_run.as_ref().is_some_and(|r| r.running);
        let agent = before.last_run.as_ref().map(|r| r.agent.clone());
        match self.send_message(to, text, SendOptions { agent, ..SendOptions::default() }) {
            Ok(after) if running && after.queued.len() > before.queued.len() => Delivery::Queued,
            Ok(_) if running => Delivery::Live,
            Ok(_) => Delivery::Started,
            Err(e) => Delivery::Held { why: e.to_string() },
        }
    }

    /// Posts a message in the lead's mailbox and wakes the recipient with it. `from` is none for the person.
    pub fn send_mail(&self, from: Option<&FeatureId>, to: &FeatureId, kind: MailKind, text: &str, reply_to: Option<i64>) -> AppResult<Mail> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::Rejected(t!("Write the message first.", "먼저 메시지를 적어 주세요.")));
        }
        if from == Some(to) {
            return Err(AppError::Rejected(t!("Send it to another feature: the lead or one of its workers.", "다른 기능에 보내 주세요: 리드나 워커.")));
        }
        let lead = self.root_of(to)?;
        if let Some(from) = from
            && self.root_of(from)? != lead
        {
            return Err(AppError::Rejected(t!("{to} isn’t in this lead’s team. Message the lead or one of its workers.", "{to}은(는) 이 리드의 팀이 아니에요. 리드나 그 워커에게 보내 주세요.")));
        }
        let role = from.map(|f| self.role(f));
        let body = delivered_text(from.zip(role.as_deref()), kind, text);
        let answers = (kind == MailKind::Reply).then_some(false);
        if answers.is_some() && self.load(to)?.asked.is_some() && self.inner.asks.lock().ok().is_some_and(|a| a.get(to).is_some_and(|p| !p.gate)) {
            self.record(to, EventKind::AskAnswered { answer: text.into() })?;
        }
        let delivery = self.deliver(to, if answers.is_some() && self.waiting(to, false) { text } else { &body }, answers);
        let e = self.record(&lead, EventKind::MailPosted { from: from.cloned(), to: to.clone(), kind, text: text.into(), reply_to, delivery: delivery.clone() })?;
        Ok(Mail { seq: e.seq, at_ms: e.at_ms, from: from.cloned(), to: to.clone(), kind, text: text.into(), reply_to, delivery, read: false })
    }

    fn waiting(&self, id: &FeatureId, gate: bool) -> bool {
        self.inner.asks.lock().ok().is_some_and(|a| a.get(id).is_some_and(|p| p.gate == gate))
    }

    fn wait_for(&self, id: &FeatureId, gate: bool) -> (u64, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel();
        let token = self.inner.ask_tokens.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut asks) = self.inner.asks.lock() {
            asks.insert(id.clone(), PendingAsk { token, answer: tx, gate });
        }
        (token, rx)
    }

    fn give_up(&self, id: &FeatureId, token: u64) {
        if let Ok(mut asks) = self.inner.asks.lock()
            && asks.get(id).is_some_and(|a| a.token == token)
        {
            asks.remove(id);
        }
    }

    /// Asks another agent in the team (the lead when `to` is none) and waits up to `timeout` for its reply.
    pub fn ask_agent(&self, from: &FeatureId, to: Option<&FeatureId>, question: &str, timeout: Duration) -> AppResult<(Mail, Option<String>)> {
        let to = match to {
            Some(t) => t.clone(),
            None => self.load(from)?.parent.ok_or_else(|| AppError::Rejected(t!("{from} has no lead to ask. Name a worker with --to, or ask the person with threadline ask.", "{from}에는 물어볼 리드가 없어요. --to로 워커를 지정하거나 threadline ask로 사람에게 물어봐 주세요.")))?,
        };
        let (token, rx) = self.wait_for(from, false);
        let mail = match self.send_mail(Some(from), &to, MailKind::Ask, question, None) {
            Ok(m) => m,
            Err(e) => {
                self.give_up(from, token);
                return Err(e);
            }
        };
        if timeout.is_zero() {
            self.give_up(from, token);
            return Ok((mail, None));
        }
        match rx.recv_timeout(timeout) {
            Ok(answer) => Ok((mail, Some(answer))),
            Err(_) => {
                self.give_up(from, token);
                Ok((mail, None))
            }
        }
    }

    /// The feature's part of its lead's mailbox; `mark` marks what it got as read.
    pub fn inbox(&self, id: &FeatureId, mark: bool) -> AppResult<Inbox> {
        let lead = self.root_of(id)?;
        let events = self.thread(&lead)?;
        let mut view = inbox(&lead, id, &events);
        if mark && view.unread > 0
            && let Some(upto) = view.mail.iter().filter(|m| &m.to == id).map(|m| m.seq).max()
        {
            self.record(&lead, EventKind::MailRead { reader: id.clone(), upto })?;
        }
        if mark {
            view.unread = 0;
        }
        Ok(view)
    }

    /// Stops the feature's task for a decision only the person can make; waits up to `timeout` for it.
    pub fn open_gate(&self, id: &FeatureId, question: &str, options: &[String], timeout: Duration) -> AppResult<(GateView, Option<String>)> {
        let question = question.trim();
        if question.is_empty() {
            return Err(AppError::Rejected(t!("Say what needs deciding.", "무엇을 정해야 하는지 적어 주세요.")));
        }
        let options: Vec<String> = options.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
        if options.len() > MAX_OPTIONS {
            return Err(AppError::Rejected(t!("Give at most {MAX_OPTIONS} options.", "선택지는 {MAX_OPTIONS}개까지예요.")));
        }
        if let Some(open) = self.load(id)?.gate {
            return Err(AppError::Rejected(t!("{id} already waits on a decision: {q}", "{id}은(는) 이미 결정을 기다려요: {q}", q = open.question)));
        }
        let (token, rx) = self.wait_for(id, true);
        let e = self.record(id, EventKind::GateOpened { question: question.into(), options: options.clone() })?;
        let gate = GateView { seq: e.seq, question: question.into(), options, at_ms: e.at_ms };
        if timeout.is_zero() {
            self.give_up(id, token);
            return Ok((gate, None));
        }
        match rx.recv_timeout(timeout) {
            Ok(choice) => Ok((gate, Some(choice))),
            Err(_) => {
                self.give_up(id, token);
                Ok((gate, None))
            }
        }
    }

    /// The person's decision; it goes to the waiting agent, or as its next message.
    pub fn resolve_gate(&self, id: &FeatureId, choice: &str, note: Option<&str>) -> AppResult<tl_core::FeatureView> {
        let choice = choice.trim();
        if choice.is_empty() {
            return Err(AppError::Rejected(t!("Pick an option or write what to do.", "선택지를 고르거나 할 일을 적어 주세요.")));
        }
        let gate = self.load(id)?.gate.ok_or_else(|| AppError::Rejected(t!("That decision was already made.", "이미 정한 결정이에요.")))?;
        let note = note.map(str::trim).filter(|n| !n.is_empty());
        self.record(id, EventKind::GateResolved { choice: choice.into(), note: note.map(str::to_string) })?;
        if let Delivery::Held { why } = self.deliver(id, &decision_text(&gate.question, choice, note), Some(true)) {
            eprintln!("threadline: couldn't hand the decision to {id}: {why}");
        }
        self.load(id)
    }
}
