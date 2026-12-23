use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tl_core::ports::{PortError, PortResult};
use tl_core::session::TurnRole;
use tl_core::session_search::{
    decode_cursor, encode_cursor, fts_query, indexable, page_limit, role_from, role_key, snippet, terms, FileState, MessageHit, SessionChunk, SessionFile, SessionHit, SessionSearchPage, SessionSearchQuery,
    SNIPPETS_PER_SESSION,
};

const VERSION: i64 = 1;
/// Messages kept; past this the sessions touched longest ago lose theirs.
pub const MAX_MESSAGES: i64 = 400_000;
/// Filed under this once its messages were dropped to keep the index small.
const TRIMMED: &str = "~trimmed";

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(format!("session index: {e}"))
}

/// Full text of every agent session on this Mac, kept in the app data and rebuilt from the agents' own files whenever it is missing or out of date.
pub struct SessionIndex {
    conn: Mutex<Connection>,
}

fn like(term: &str) -> String {
    format!("%{}%", term.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

impl SessionIndex {
    pub fn open(path: &Path) -> PortResult<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        match Self::try_open(path) {
            Ok(index) => Ok(index),
            Err(_) => {
                for file in [path.to_path_buf(), PathBuf::from(format!("{}-wal", path.display())), PathBuf::from(format!("{}-shm", path.display()))] {
                    let _ = fs::remove_file(file);
                }
                Self::try_open(path)
            }
        }
    }

    fn try_open(path: &Path) -> PortResult<Self> {
        let conn = Connection::open(path).map_err(err)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(err)?;
        let tables: i64 = conn.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'sessions'", [], |r| r.get(0)).map_err(err)?;
        if tables > 0 && version != VERSION {
            return Err(err("made by another version"));
        }
        Self::init(conn)
    }

    pub fn in_memory() -> PortResult<Self> {
        Self::init(Connection::open_in_memory().map_err(err)?)
    }

    fn init(conn: Connection) -> PortResult<Self> {
        conn.execute_batch(&format!(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS sessions (
               id INTEGER PRIMARY KEY,
               path TEXT NOT NULL UNIQUE,
               agent TEXT NOT NULL,
               session TEXT NOT NULL DEFAULT '',
               repo TEXT NOT NULL DEFAULT '',
               cwd TEXT NOT NULL DEFAULT '',
               title TEXT NOT NULL DEFAULT '',
               first TEXT NOT NULL DEFAULT '',
               branch TEXT,
               origin TEXT NOT NULL DEFAULT '',
               started INTEGER NOT NULL DEFAULT 0,
               updated INTEGER NOT NULL DEFAULT 0,
               size INTEGER NOT NULL DEFAULT 0,
               mtime INTEGER NOT NULL DEFAULT 0,
               offset INTEGER NOT NULL DEFAULT 0,
               turns INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS sessions_repo ON sessions(repo, updated);
             CREATE VIRTUAL TABLE IF NOT EXISTS messages USING fts5(text, sid UNINDEXED, n UNINDEXED, role UNINDEXED, at UNINDEXED, tokenize = 'trigram');
             PRAGMA user_version = {VERSION};"
        ))
        .map_err(err)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn conn(&self) -> PortResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(err)
    }

    pub fn state(&self, path: &str) -> Option<FileState> {
        let conn = self.conn().ok()?;
        conn.query_row("SELECT size, mtime, offset FROM sessions WHERE path = ?1", [path], |r| Ok(FileState { size: r.get::<_, i64>(0)? as u64, mtime_ms: r.get(1)?, offset: r.get::<_, i64>(2)? as u64 })).ok()
    }

    /// The folder a session file ran in, once it has been read.
    pub fn cwd(&self, path: &str) -> Option<String> {
        self.place(path).map(|(_, cwd)| cwd).filter(|c| !c.is_empty())
    }

    /// The repository a read file was filed under (empty when it belonged to none asked about so far) and its folder.
    pub fn place(&self, path: &str) -> Option<(String, String)> {
        let conn = self.conn().ok()?;
        conn.query_row("SELECT repo, cwd FROM sessions WHERE path = ?1", [path], |r| Ok((r.get(0)?, r.get(1)?))).ok()
    }

    /// Takes in what was read of a file. `reset` drops what the index had of it first, for a file that was rewritten.
    /// A session that belongs to no repository asked about is kept with an empty `repo`, so its file isn't read again.
    pub fn apply(&self, file: &SessionFile, repo: &str, chunk: &SessionChunk, reset: bool) -> PortResult<()> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("INSERT OR IGNORE INTO sessions (path, agent) VALUES (?1, ?2)", params![file.path, file.agent]).map_err(err)?;
        let (sid, mut turns): (i64, i64) = tx.query_row("SELECT id, turns FROM sessions WHERE path = ?1", [&file.path], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        if reset {
            tx.execute("DELETE FROM messages WHERE sid = ?1", [sid]).map_err(err)?;
            tx.execute("UPDATE sessions SET title = '', first = '', started = 0, turns = 0 WHERE id = ?1", [sid]).map_err(err)?;
            turns = 0;
        }
        let trimmed: bool = tx.query_row("SELECT repo = ?2 FROM sessions WHERE id = ?1", params![sid, TRIMMED], |r| r.get(0)).map_err(err)?;
        let repo = if trimmed && !reset { TRIMMED } else { repo };
        if !repo.is_empty() && repo != TRIMMED {
            let mut insert = tx.prepare("INSERT INTO messages (text, sid, n, role, at) VALUES (?1, ?2, ?3, ?4, ?5)").map_err(err)?;
            for (i, turn) in chunk.turns.iter().enumerate() {
                insert.execute(params![turn.text, sid, turns + i as i64, role_key(turn.role), turn.at_ms]).map_err(err)?;
            }
        }
        tx.execute(
            "UPDATE sessions SET
               session = CASE WHEN ?2 != '' THEN ?2 ELSE session END,
               repo = ?3,
               cwd = CASE WHEN ?4 != '' THEN ?4 ELSE cwd END,
               title = CASE WHEN ?5 != '' THEN ?5 ELSE title END,
               first = CASE WHEN first = '' THEN ?6 ELSE first END,
               branch = coalesce(?7, branch),
               origin = CASE WHEN origin = '' THEN ?8 ELSE origin END,
               started = CASE WHEN started = 0 THEN ?9 ELSE started END,
               updated = max(updated, ?10),
               size = ?11, mtime = ?12, offset = ?13, turns = ?14
             WHERE id = ?1",
            params![
                sid,
                chunk.id.clone().unwrap_or_default(),
                repo,
                chunk.cwd.clone().unwrap_or_default(),
                chunk.title.clone().unwrap_or_default(),
                chunk.first.clone().unwrap_or_default(),
                chunk.branch,
                chunk.origin.clone().unwrap_or_default(),
                chunk.started_ms.unwrap_or(file.mtime_ms),
                chunk.updated_ms.unwrap_or(file.mtime_ms),
                file.size as i64,
                file.mtime_ms,
                chunk.end as i64,
                turns + chunk.turns.len() as i64,
            ],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }

    /// Drops the sessions of `repo` whose files are gone.
    pub fn forget_missing(&self, repo: &str, present: &std::collections::HashSet<String>) -> PortResult<()> {
        let conn = self.conn()?;
        let gone: Vec<(i64, String)> = {
            let mut stmt = conn.prepare("SELECT id, path FROM sessions WHERE repo = ?1").map_err(err)?;
            let rows = stmt.query_map([repo], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
            rows.filter_map(Result::ok).filter(|(_, path): &(i64, String)| !present.contains(path)).collect()
        };
        for (sid, _) in gone {
            conn.execute("DELETE FROM messages WHERE sid = ?1", [sid]).map_err(err)?;
            conn.execute("DELETE FROM sessions WHERE id = ?1", [sid]).map_err(err)?;
        }
        Ok(())
    }

    /// Keeps the index bounded: past `max` messages, the sessions touched longest ago lose theirs (they stay listed as read, so they aren't read again).
    pub fn trim(&self, max: i64) -> PortResult<u32> {
        let conn = self.conn()?;
        let mut total: i64 = conn.query_row("SELECT count(*) FROM messages", [], |r| r.get(0)).map_err(err)?;
        let mut dropped = 0;
        while total > max {
            let oldest: Option<(i64, i64)> = conn.query_row("SELECT id, turns FROM sessions WHERE turns > 0 AND repo NOT IN ('', '~trimmed') ORDER BY updated LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).ok();
            let Some((sid, _)) = oldest else { break };
            let gone = conn.execute("DELETE FROM messages WHERE sid = ?1", [sid]).map_err(err)? as i64;
            conn.execute("UPDATE sessions SET repo = ?2, turns = 0 WHERE id = ?1", params![sid, TRIMMED]).map_err(err)?;
            total -= gone.max(1);
            dropped += 1;
        }
        Ok(dropped)
    }

    pub fn clear(&self) -> PortResult<()> {
        self.conn()?.execute_batch("DELETE FROM messages; DELETE FROM sessions;").map_err(err)
    }

    pub fn count(&self, repos: &[String]) -> u32 {
        let Ok(conn) = self.conn() else { return 0 };
        let marks = vec!["?"; repos.len()].join(",");
        conn.query_row(&format!("SELECT count(*) FROM sessions WHERE turns > 0 AND repo IN ({marks})"), params_from_iter(repos.iter()), |r| r.get::<_, i64>(0)).unwrap_or(0) as u32
    }

    /// Sessions with a matching message, the ones touched last first, each with its first few matching messages. `repo_name`, `feature` and `thread` are left for the caller.
    pub fn search(&self, q: &SessionSearchQuery, repos: &[String]) -> PortResult<SessionSearchPage> {
        let words = terms(&q.query);
        if words.is_empty() || repos.is_empty() {
            return Ok(SessionSearchPage { sessions: self.count(repos), ..SessionSearchPage::default() });
        }
        let mut conds: Vec<String> = Vec::new();
        let mut args: Vec<Value> = Vec::new();
        if let Some(fts) = fts_query(&words) {
            conds.push("m.text MATCH ?".into());
            args.push(Value::Text(fts));
        }
        for w in words.iter().filter(|w| !indexable(w)) {
            conds.push("m.text LIKE ? ESCAPE '\\'".into());
            args.push(Value::Text(like(w)));
        }
        if let Some(role) = q.role {
            conds.push("m.role = ?".into());
            args.push(Value::Text(role_key(role).into()));
        }
        if let Some(from) = q.from_ms {
            conds.push("coalesce(m.at, s.updated) >= ?".into());
            args.push(Value::Integer(from));
        }
        if let Some(to) = q.to_ms {
            conds.push("coalesce(m.at, s.updated) <= ?".into());
            args.push(Value::Integer(to));
        }
        let message_conds = conds.join(" AND ");
        let message_args = args.clone();
        conds.push(format!("s.repo IN ({})", vec!["?"; repos.len()].join(",")));
        args.extend(repos.iter().map(|r| Value::Text(r.clone())));
        if let Some(agent) = q.agent.as_deref().filter(|a| !a.is_empty()) {
            conds.push("s.agent = ?".into());
            args.push(Value::Text(agent.into()));
        }
        let sessions = self.count(repos);
        let limit = page_limit(q.limit);
        let offset = decode_cursor(q.cursor.as_deref());
        args.push(Value::Integer(i64::from(limit) + 1));
        args.push(Value::Integer(i64::from(offset)));
        let conn = self.conn()?;
        let sql = format!(
            "SELECT s.id, s.repo, s.agent, s.session, s.title, s.first, s.cwd, s.branch, s.origin, s.started, s.updated, count(*)
             FROM messages m JOIN sessions s ON s.id = m.sid
             WHERE {}
             GROUP BY s.id ORDER BY s.updated DESC, s.id DESC LIMIT ? OFFSET ?",
            conds.join(" AND ")
        );
        let mut stmt = conn.prepare(&sql).map_err(err)?;
        let mut found: Vec<(i64, SessionHit)> = stmt
            .query_map(params_from_iter(args.iter()), |r| {
                let title: String = r.get(4)?;
                let first: String = r.get(5)?;
                Ok((
                    r.get::<_, i64>(0)?,
                    SessionHit {
                        repo: r.get(1)?,
                        repo_name: String::new(),
                        agent: r.get(2)?,
                        id: r.get(3)?,
                        system: tl_core::system_text::system_run(&first),
                        title: tl_core::system_text::shown_title(if title.is_empty() { &first } else { &title }),
                        cwd: r.get(6)?,
                        branch: r.get(7)?,
                        origin: r.get(8)?,
                        started_ms: r.get(9)?,
                        updated_ms: r.get(10)?,
                        matches: r.get::<_, i64>(11)? as u32,
                        messages: Vec::new(),
                        feature: None,
                        feature_title: None,
                        thread: None,
                    },
                ))
            })
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
        let more = found.len() > limit as usize;
        found.truncate(limit as usize);
        let each = format!("SELECT m.n, m.role, m.at, m.text FROM messages m JOIN sessions s ON s.id = m.sid WHERE {message_conds} AND m.sid = ? ORDER BY m.n LIMIT {SNIPPETS_PER_SESSION}");
        let mut stmt = conn.prepare(&each).map_err(err)?;
        let mut hits = Vec::with_capacity(found.len());
        for (sid, mut hit) in found {
            let mut a = message_args.clone();
            a.push(Value::Integer(sid));
            hit.messages = stmt
                .query_map(params_from_iter(a.iter()), |r| {
                    let role: String = r.get(1)?;
                    let text: String = r.get(3)?;
                    Ok(MessageHit { n: r.get::<_, i64>(0)? as u32, role: role_from(&role).unwrap_or(TurnRole::Agent), at_ms: r.get(2)?, parts: snippet(&text, &words) })
                })
                .map_err(err)?
                .collect::<Result<_, _>>()
                .map_err(err)?;
            hits.push(hit);
        }
        Ok(SessionSearchPage { hits, next: more.then(|| encode_cursor(offset + limit)), sessions, indexing: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tl_core::session_search::IndexedTurn;

    fn file(path: &str) -> SessionFile {
        SessionFile { agent: "claude_code".into(), path: path.into(), size: 100, mtime_ms: 5_000 }
    }

    fn turn(role: TurnRole, text: &str, at: i64) -> IndexedTurn {
        IndexedTurn { role, text: text.into(), at_ms: Some(at) }
    }

    fn chunk(id: &str, updated: i64, turns: Vec<IndexedTurn>) -> SessionChunk {
        SessionChunk { id: Some(id.into()), first: turns.first().map(|t| t.text.clone()), cwd: Some("/r/shop".into()), origin: Some("cli".into()), started_ms: Some(1_000), updated_ms: Some(updated), turns, end: 100, ..SessionChunk::default() }
    }

    fn ask(query: &str) -> SessionSearchQuery {
        SessionSearchQuery { query: query.into(), ..SessionSearchQuery::default() }
    }

    fn seeded() -> SessionIndex {
        let index = SessionIndex::in_memory().expect("index");
        index
            .apply(
                &file("/s/a.jsonl"),
                "/r/shop",
                &chunk("a", 3_000, vec![turn(TurnRole::User, "Let a code stack with free shipping.", 1_000), turn(TurnRole::Agent, "Free shipping now stacks with one code.", 2_000), turn(TurnRole::Tool, "Edit coupon_service.py", 3_000)]),
                false,
            )
            .expect("apply");
        index.apply(&file("/s/b.jsonl"), "/r/api", &chunk("b", 9_000, vec![turn(TurnRole::User, "쿠폰함 화면에 무료 배송 표시", 9_000), turn(TurnRole::Agent, "See https://github.com/acme/shop/pull/12 for the free shipping change.", 9_500)]), false).expect("apply");
        index
    }

    fn both() -> Vec<String> {
        vec!["/r/shop".into(), "/r/api".into()]
    }

    #[test]
    fn finds_messages_across_repositories_newest_session_first() {
        let index = seeded();
        let page = index.search(&ask("free shipping"), &both()).expect("search");
        assert_eq!(page.hits.iter().map(|h| (h.id.as_str(), h.matches)).collect::<Vec<_>>(), [("b", 1), ("a", 2)]);
        assert_eq!(page.hits[1].messages.iter().map(|m| m.n).collect::<Vec<_>>(), [0, 1]);
        assert!(page.hits[1].messages[1].parts.iter().any(|p| p.hit && p.text == "Free shipping"));
        assert_eq!(page.hits[1].title, "Let a code stack with free shipping.");
        assert_eq!(page.sessions, 2);
        assert_eq!(index.search(&ask("free shipping"), &["/r/shop".into()]).expect("search").hits.len(), 1);
    }

    #[test]
    fn filters_by_role_agent_and_time() {
        let index = seeded();
        let mut q = ask("free shipping");
        q.role = Some(TurnRole::User);
        assert_eq!(index.search(&q, &both()).expect("search").hits.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["a"]);
        q.role = Some(TurnRole::Tool);
        q.query = "coupon_service".into();
        assert_eq!(index.search(&q, &both()).expect("search").hits[0].messages[0].n, 2);
        let mut q = ask("free shipping");
        q.from_ms = Some(5_000);
        assert_eq!(index.search(&q, &both()).expect("search").hits.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["b"]);
        q.from_ms = None;
        q.to_ms = Some(1_500);
        assert_eq!(index.search(&q, &both()).expect("search").hits[0].matches, 1);
        let mut q = ask("free shipping");
        q.agent = Some("codex".into());
        assert!(index.search(&q, &both()).expect("search").hits.is_empty());
    }

    #[test]
    fn finds_addresses_korean_and_two_letter_words() {
        let index = seeded();
        assert_eq!(index.search(&ask("github.com/acme/shop/pull/12"), &both()).expect("search").hits[0].id, "b");
        assert_eq!(index.search(&ask("쿠폰함"), &both()).expect("search").hits[0].id, "b");
        assert_eq!(index.search(&ask("배송"), &both()).expect("search").hits[0].id, "b");
        assert_eq!(index.search(&ask("py"), &both()).expect("search").hits[0].id, "a");
        assert!(index.search(&ask("100%"), &both()).expect("search").hits.is_empty());
    }

    #[test]
    fn pages_with_a_cursor() {
        let index = seeded();
        let mut q = ask("free shipping");
        q.limit = Some(1);
        let first = index.search(&q, &both()).expect("search");
        assert_eq!(first.hits[0].id, "b");
        q.cursor = first.next.clone();
        let second = index.search(&q, &both()).expect("search");
        assert_eq!(second.hits[0].id, "a");
        assert_eq!(second.next, None);
    }

    #[test]
    fn a_grown_file_adds_messages_and_a_rewritten_one_starts_over() {
        let index = seeded();
        assert_eq!(index.state("/s/a.jsonl"), Some(FileState { size: 100, mtime_ms: 5_000, offset: 100 }));
        let mut grown = file("/s/a.jsonl");
        grown.size = 180;
        let mut more = chunk("a", 4_000, vec![turn(TurnRole::User, "Now add a test for free shipping.", 4_000)]);
        more.end = 180;
        more.first = None;
        index.apply(&grown, "/r/shop", &more, false).expect("apply");
        let page = index.search(&ask("free shipping"), &["/r/shop".into()]).expect("search");
        assert_eq!(page.hits[0].matches, 3);
        assert_eq!(page.hits[0].messages.len(), 3);
        assert_eq!(page.hits[0].messages[2].n, 3);
        assert_eq!(page.hits[0].title, "Let a code stack with free shipping.");
        index.apply(&grown, "/r/shop", &chunk("a", 4_000, vec![turn(TurnRole::User, "Start over on gift cards.", 4_000)]), true).expect("apply");
        assert!(index.search(&ask("free shipping"), &["/r/shop".into()]).expect("search").hits.is_empty());
        assert_eq!(index.search(&ask("gift cards"), &["/r/shop".into()]).expect("search").hits[0].messages[0].n, 0);
    }

    #[test]
    fn stays_bounded_and_forgets_deleted_files() {
        let index = seeded();
        assert_eq!(index.trim(2).expect("trim"), 1);
        assert!(index.search(&ask("free shipping"), &["/r/shop".into()]).expect("search").hits.is_empty());
        assert_eq!(index.search(&ask("free shipping"), &both()).expect("search").hits.len(), 1);
        assert!(index.state("/s/a.jsonl").is_some());
        index.forget_missing("/r/api", &std::collections::HashSet::new()).expect("forget");
        assert!(index.search(&ask("free shipping"), &both()).expect("search").hits.is_empty());
        assert_eq!(index.state("/s/b.jsonl"), None);
    }

    #[test]
    fn an_index_from_another_version_is_rebuilt() {
        let dir = std::env::temp_dir().join(format!("tl-session-index-{}", std::process::id()));
        let path = dir.join("sessions.db");
        let _ = fs::remove_dir_all(&dir);
        {
            let index = SessionIndex::open(&path).expect("open");
            index.apply(&file("/s/a.jsonl"), "/r/shop", &chunk("a", 1, vec![turn(TurnRole::User, "free shipping", 1)]), false).expect("apply");
            index.conn().expect("conn").execute_batch("PRAGMA user_version = 99").expect("pragma");
        }
        let index = SessionIndex::open(&path).expect("reopen");
        assert_eq!(index.state("/s/a.jsonl"), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
