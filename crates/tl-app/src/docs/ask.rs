use crate::{App, AppError, AppResult};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tl_core::ask::{self, AskSource, AskState, AskView};
use tl_core::doc_index::DocKind;
use tl_core::docs::DocsView;
use tl_core::ports::{AgentEvent, RunHandle, RunRequest};
use tl_core::t;

const KEPT: usize = 30;
/// Files written to the index in one go.
const BATCH: usize = 400;

/// The questions asked since the service started, and the agents still answering.
#[derive(Default)]
pub(crate) struct AskBook {
    next: u32,
    asks: Vec<AskView>,
    runs: Vec<(String, Box<dyn RunHandle>)>,
    /// Held while the index is brought up to date, so two questions at once read the files once.
    syncing: Arc<Mutex<()>>,
}

fn source_of(doc: &tl_core::DocEntry) -> AskSource {
    if tl_core::wiki::is_wiki_path(&doc.path) {
        AskSource::Wiki
    } else if tl_core::reference::is_generated_path(&doc.path) {
        AskSource::Reference
    } else if doc.kind == DocKind::Agent || tl_core::rules::is_team_rule(&doc.path) {
        AskSource::Rule
    } else if doc.kind == DocKind::Decision {
        AskSource::Decision
    } else {
        AskSource::Doc
    }
}

impl App {
    fn ask_book<T>(&self, with: impl FnOnce(&mut AskBook) -> T) -> AppResult<T> {
        self.inner.doc_asks.lock().map(|mut b| with(&mut b)).map_err(|_| AppError::Rejected("lock".into()))
    }

    /// Brings the passages of this repository's docs and code up to date: every doc is compared by its text,
    /// code is read again when HEAD moved, and otherwise only the files changed since the last commit.
    pub(crate) fn sync_passages(&self) -> AppResult<()> {
        let lock = self.ask_book(|b| b.syncing.clone())?;
        let _one = lock.lock();
        let ports = &self.inner.ports;
        let root = self.repo();
        let repo = root.to_string_lossy().into_owned();
        let head = ports.vcs.head(root).unwrap_or_default();
        let (was, known) = ports.passages.state(&repo);
        let full = was.as_deref() != Some(head.as_str()) || known.is_empty();
        let built = self.doc_index()?;
        let mut seen: HashSet<String> = HashSet::new();
        let mut batch: Vec<ask::IndexedFile> = Vec::new();
        for (d, (_, text)) in built.docs.iter().zip(built.texts.iter()).filter(|(d, _)| !d.obsolete) {
            seen.insert(d.path.clone());
            let hash = tl_core::doc_index::text_hash(text);
            if known.get(&d.path) != Some(&hash) {
                batch.push(ask::IndexedFile { path: d.path.clone(), hash, source: source_of(d), chunks: ask::chunk_doc(&d.title, text) });
            }
        }
        for (path, title, text) in self.unsaved_wiki() {
            if seen.contains(&path) {
                continue;
            }
            let hash = tl_core::doc_index::text_hash(&text);
            if known.get(&path) != Some(&hash) {
                batch.push(ask::IndexedFile { path: path.clone(), hash, source: AskSource::Wiki, chunks: ask::chunk_doc(&title, &text) });
            }
            seen.insert(path);
        }
        let files = ports.files.index(root).unwrap_or_default();
        let dirty: HashSet<String> = if full { HashSet::new() } else { ports.files.changes(root, None).into_iter().map(|c| c.path).collect() };
        let code: Vec<&String> = files.iter().filter(|f| tl_core::wiki::is_code(f) && !seen.contains(*f)).take(ask::MAX_FILES).collect();
        for f in code {
            seen.insert(f.clone());
            if !full && !dirty.contains(f) && known.contains_key(f) {
                continue;
            }
            let Some(text) = ports.files.read(root, f).ok().filter(|c| !c.truncated).and_then(|c| c.body).filter(|b| !b.starts_with("data:") && b.len() <= ask::MAX_FILE_BYTES) else { continue };
            let hash = tl_core::doc_index::text_hash(&text);
            if known.get(f) != Some(&hash) {
                batch.push(ask::IndexedFile { path: f.clone(), hash, source: AskSource::Code, chunks: ask::chunk_code(&text) });
            }
            if batch.len() >= BATCH {
                ports.passages.put(&repo, &batch)?;
                batch.clear();
            }
        }
        ports.passages.put(&repo, &batch)?;
        let gone: Vec<String> = known.keys().filter(|p| !seen.contains(*p)).cloned().collect();
        if !gone.is_empty() {
            ports.passages.forget(&repo, &gone)?;
        }
        ports.passages.set_head(&repo, &head)?;
        Ok(())
    }

    fn installed_agent(&self) -> Option<Arc<dyn tl_core::ports::AgentDriver>> {
        self.agent_driver(None).ok().filter(|d| d.detect().installed).or_else(|| self.inner.ports.agents.all().iter().find(|d| d.detect().installed).cloned())
    }

    fn set_ask(&self, id: &str, change: impl FnOnce(&mut AskView)) {
        let _ = self.ask_book(|b| {
            if let Some(a) = b.asks.iter_mut().find(|a| a.id == id) {
                change(a);
            }
            b.runs.retain(|(run, _)| run != id);
        });
    }

    /// Looks the question up in the docs, rules, decisions and code, and has the agent answer from what was found.
    /// With `passages_only`, or with no agent installed, the ranked passages are the answer.
    pub fn ask_docs(&self, question: &str, passages_only: bool) -> AppResult<AskView> {
        let question = question.trim();
        if question.is_empty() {
            return Err(AppError::Rejected(t!("Type a question first.", "먼저 질문을 입력해 주세요.")));
        }
        self.sync_passages()?;
        let repo = self.repo().to_string_lossy().into_owned();
        let terms = ask::terms(question);
        let found = self.inner.ports.passages.search(&repo, &terms, ask::CANDIDATES)?;
        let passages = ask::rank(found, &terms, ask::SHOWN);
        let id = self.ask_book(|b| {
            b.next += 1;
            b.next.to_string()
        })?;
        let mut view = AskView { id: id.clone(), question: question.to_string(), state: AskState::Done, answer: String::new(), cited: Vec::new(), not_found: passages.is_empty(), passages, agent: None, no_agent: false, note: None, saved_as: None };
        let driver = if view.not_found || passages_only { None } else { self.installed_agent() };
        view.no_agent = !view.not_found && !passages_only && driver.is_none();
        let Some(driver) = driver else {
            self.keep_ask(view.clone())?;
            return Ok(view);
        };
        view.state = AskState::Answering;
        view.agent = Some(driver.id().to_string());
        self.keep_ask(view.clone())?;

        let app = self.clone();
        let ask_id = id.clone();
        let count = view.passages.len();
        let said = Arc::new(Mutex::new(String::new()));
        let sink = Arc::new(move |ev: AgentEvent| match ev {
            AgentEvent::Text(text) => {
                if let Ok(mut s) = said.lock() {
                    s.push_str(&text);
                    s.push('\n');
                }
            }
            AgentEvent::Finished { ok, summary, .. } => {
                let reply = summary.unwrap_or_else(|| said.lock().map(|s| s.clone()).unwrap_or_default());
                let (answer, cited, not_found) = ask::read_answer(&reply, count);
                app.set_ask(&ask_id, |a| {
                    if !ok && not_found {
                        a.state = AskState::Failed;
                        a.note = Some(tl_core::spec::without_blocks(&reply).trim().chars().take(400).collect::<String>()).filter(|n| !n.is_empty());
                    } else {
                        a.state = AskState::Done;
                        a.answer = answer;
                        a.cited = cited;
                        a.not_found = not_found;
                    }
                });
            }
            _ => {}
        });
        let model = self.repo_config().ok().flatten().and_then(|c| c.models.get(driver.id()).cloned()).unwrap_or_default();
        let cwd = self.repo().to_path_buf();
        let home = self.inner.ports.usage.home(driver.id(), &self.inner.ports.usage.choose(driver.id(), None, None));
        let mut text = ask::prompt(question, &view.passages);
        if tl_core::i18n::korean() {
            text.push_str("\n\n(Answer in Korean unless the question is in another language.)");
        }
        let request = RunRequest { env: self.repo_agent_env(&cwd).unwrap_or_default(), cwd, prompt: text, resume_session: None, allow_commands: false, read_only: true, extra_dirs: Vec::new(), allowed_tools: Vec::new(), model, resume_at: None, fork_session: false, home, remote: None };
        match self.start_side(tl_core::housekeeping::SideKind::DocsAnswer, false, None, &driver, request, sink) {
            Ok(handle) => {
                let _ = self.ask_book(|b| {
                    if b.asks.iter().any(|a| a.id == id && a.state == AskState::Answering) {
                        b.runs.push((id.clone(), handle));
                    }
                });
            }
            Err(e) => self.set_ask(&id, |a| {
                a.state = AskState::Failed;
                a.note = Some(e.to_string());
            }),
        }
        self.asked(&id)
    }

    fn keep_ask(&self, view: AskView) -> AppResult<()> {
        self.ask_book(|b| {
            b.asks.push(view);
            if b.asks.len() > KEPT {
                let dropped = b.asks.remove(0);
                b.runs.retain(|(id, _)| *id != dropped.id);
            }
        })
    }

    /// A question asked earlier, as it stands now.
    pub fn asked(&self, id: &str) -> AppResult<AskView> {
        self.ask_book(|b| b.asks.iter().find(|a| a.id == id).cloned())?.ok_or_else(|| AppError::Rejected(t!("That question is gone. Ask it again.", "그 질문은 없어요. 다시 물어봐 주세요.")))
    }

    /// Stops the agent answering a question; the passages stay.
    pub fn stop_ask(&self, id: &str) -> AppResult<AskView> {
        let handle = self.ask_book(|b| b.runs.iter().position(|(run, _)| run == id).map(|i| b.runs.remove(i).1))?;
        if let Some(h) = handle {
            h.cancel();
        }
        self.set_ask(id, |a| {
            if a.state == AskState::Answering {
                a.state = AskState::Done;
            }
        });
        self.asked(id)
    }

    /// Starts a docs round that turns an answer into a how-to page; the draft is reviewed on the Docs screen.
    pub fn save_ask(&self, id: &str) -> AppResult<DocsView> {
        let view = self.asked(id)?;
        if view.answer.trim().is_empty() {
            return Err(AppError::Rejected(t!("There is no answer to save yet.", "아직 저장할 답이 없어요.")));
        }
        if view.saved_as.is_some() {
            return Err(AppError::Rejected(t!("A how-to from this answer is already being drafted.", "이 답으로 방법 안내를 이미 만들고 있어요.")));
        }
        let docs: Vec<String> = self.doc_entries()?.into_iter().filter(|d| !d.generated).map(|d| d.path).collect();
        let short: String = view.question.chars().take(60).collect();
        let round = self.docs_round(&t!("How-to: {short}", "방법 안내: {short}"), "A how-to page drafted from an answer to a question asked of the docs. Reviewed on the Docs screen.", &format!("ask:{short}"))?;
        self.run_docs_agent(&round, self.repo().to_string_lossy().into_owned(), ask::how_to_prompt(&view, &docs), false)?;
        self.set_ask(id, |a| a.saved_as = Some(round.clone()));
        self.docs_view()
    }
}
