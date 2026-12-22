use rusqlite::{params, Connection};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tl_core::ask::{AskSource, Candidate, Chunk, IndexedFile};
use tl_core::ports::{PassageIndex, PortError, PortResult};
use tl_core::session_search::indexable;

const VERSION: i64 = 1;

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(format!("docs index: {e}"))
}

fn like(term: &str) -> String {
    format!("%{}%", term.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

/// Passages of every opened repository's docs and code, in the app data. Rebuilt from the files whenever it is missing or from another version.
pub struct PassageStore {
    conn: Mutex<Connection>,
}

impl PassageStore {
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
        let tables: i64 = conn.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'files'", [], |r| r.get(0)).map_err(err)?;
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
             CREATE TABLE IF NOT EXISTS files (repo TEXT NOT NULL, path TEXT NOT NULL, hash TEXT NOT NULL, PRIMARY KEY (repo, path));
             CREATE TABLE IF NOT EXISTS heads (repo TEXT PRIMARY KEY, head TEXT NOT NULL);
             CREATE VIRTUAL TABLE IF NOT EXISTS passages USING fts5(text, title, heading, repo UNINDEXED, path, source UNINDEXED, first UNINDEXED, last UNINDEXED, tokenize = 'trigram');
             PRAGMA user_version = {VERSION};"
        ))
        .map_err(err)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn conn(&self) -> PortResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(err)
    }
}

fn row(r: &rusqlite::Row, fit: f64) -> rusqlite::Result<Candidate> {
    let heading: String = r.get(3)?;
    Ok(Candidate {
        path: r.get(0)?,
        source: AskSource::parse(&r.get::<_, String>(1)?),
        chunk: Chunk { title: r.get(2)?, heading: (!heading.is_empty()).then_some(heading), start: r.get::<_, i64>(4)? as u32, end: r.get::<_, i64>(5)? as u32, text: r.get(6)? },
        fit,
    })
}

impl PassageIndex for PassageStore {
    fn state(&self, repo: &str) -> (Option<String>, HashMap<String, String>) {
        let Ok(conn) = self.conn() else { return Default::default() };
        let head = conn.query_row("SELECT head FROM heads WHERE repo = ?1", [repo], |r| r.get(0)).ok();
        let mut files = HashMap::new();
        if let Ok(mut q) = conn.prepare("SELECT path, hash FROM files WHERE repo = ?1")
            && let Ok(rows) = q.query_map([repo], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        {
            files.extend(rows.flatten());
        }
        (head, files)
    }

    fn put(&self, repo: &str, files: &[IndexedFile]) -> PortResult<()> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(err)?;
        for f in files {
            tx.execute("DELETE FROM passages WHERE repo = ?1 AND path = ?2", params![repo, f.path]).map_err(err)?;
            tx.execute("INSERT OR REPLACE INTO files (repo, path, hash) VALUES (?1, ?2, ?3)", params![repo, f.path, f.hash]).map_err(err)?;
            for c in &f.chunks {
                tx.execute(
                    "INSERT INTO passages (text, title, heading, repo, path, source, first, last) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![c.text, c.title, c.heading.as_deref().unwrap_or(""), repo, f.path, f.source.key(), c.start, c.end],
                )
                .map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }

    fn forget(&self, repo: &str, paths: &[String]) -> PortResult<()> {
        let mut conn = self.conn()?;
        let tx = conn.transaction().map_err(err)?;
        for p in paths {
            tx.execute("DELETE FROM passages WHERE repo = ?1 AND path = ?2", params![repo, p]).map_err(err)?;
            tx.execute("DELETE FROM files WHERE repo = ?1 AND path = ?2", params![repo, p]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    fn set_head(&self, repo: &str, head: &str) -> PortResult<()> {
        self.conn()?.execute("INSERT OR REPLACE INTO heads (repo, head) VALUES (?1, ?2)", params![repo, head]).map_err(err)?;
        Ok(())
    }

    fn search(&self, repo: &str, terms: &[String], limit: usize) -> PortResult<Vec<Candidate>> {
        let conn = self.conn()?;
        let mut out: Vec<Candidate> = Vec::new();
        let long: Vec<String> = terms.iter().filter(|t| indexable(t)).map(|t| format!("\"{}\"", t.replace('"', "\"\""))).collect();
        if !long.is_empty() {
            let mut q = conn.prepare("SELECT path, source, title, heading, first, last, text, bm25(passages, 1.0, 4.0, 4.0, 0.0, 3.0) FROM passages WHERE passages MATCH ?1 AND repo = ?2 ORDER BY bm25(passages, 1.0, 4.0, 4.0, 0.0, 3.0) LIMIT ?3").map_err(err)?;
            let rows = q.query_map(params![long.join(" OR "), repo, limit as i64], |r| row(r, -r.get::<_, f64>(7)?)).map_err(err)?;
            out.extend(rows.flatten());
        }
        // The trigram index can't answer two-letter words (and two-syllable Korean ones), so those are looked up in the text itself.
        for t in terms.iter().filter(|t| !indexable(t)).take(4) {
            if out.len() >= limit {
                break;
            }
            let mut q = conn.prepare("SELECT path, source, title, heading, first, last, text FROM passages WHERE repo = ?1 AND (text LIKE ?2 ESCAPE '\\' OR heading LIKE ?2 ESCAPE '\\') LIMIT ?3").map_err(err)?;
            let rows = q.query_map(params![repo, like(t), (limit - out.len()) as i64], |r| row(r, 0.5)).map_err(err)?;
            for c in rows.flatten() {
                if !out.iter().any(|o| o.path == c.path && o.chunk.start == c.chunk.start) {
                    out.push(c);
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(heading: Option<&str>, start: u32, text: &str) -> Chunk {
        Chunk { title: "Orders".into(), heading: heading.map(String::from), start, end: start + 3, text: text.into() }
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn seeded() -> PassageStore {
        let index = PassageStore::in_memory().expect("opens");
        index.put("/r", &[IndexedFile { path: "docs/orders.md".into(), hash: "h1".into(), source: AskSource::Doc, chunks: vec![chunk(Some("Refunds"), 4, "Refunds go back to the card within 30 days."), chunk(Some("Limits"), 9, "A list returns up to 50 orders. 환불 한도는 30일.")] }]).expect("put");
        index.put("/r", &[IndexedFile { path: "app/orders/service.py".into(), hash: "h2".into(), source: AskSource::Code, chunks: vec![chunk(None, 1, "def refund_order(order):\n    return gateway.refund(order.id)")] }]).expect("put");
        index.put("/other", &[IndexedFile { path: "docs/orders.md".into(), hash: "h9".into(), source: AskSource::Doc, chunks: vec![chunk(Some("Refunds"), 1, "Another repository's refunds.")] }]).expect("put");
        index
    }

    #[test]
    fn finds_passages_of_one_repository_headings_first() {
        let index = seeded();
        let found = index.search("/r", &words(&["refunds"]), 10).expect("search");
        assert_eq!(found.iter().map(|c| (c.path.as_str(), c.chunk.heading.as_deref(), c.chunk.start)).collect::<Vec<_>>(), [("docs/orders.md", Some("Refunds"), 4)]);
        let any = index.search("/r", &words(&["refund", "limits"]), 10).expect("search");
        assert_eq!(any.len(), 3, "any of the terms, not all of them");
        assert_eq!((any[0].source, any.iter().find(|c| c.source == AskSource::Code).map(|c| c.chunk.end)), (AskSource::Doc, Some(4)));
        assert!(any.iter().all(|c| c.fit > 0.0));
        assert_eq!(index.search("/r", &words(&["service"]), 10).expect("search").first().map(|c| c.path.clone()).as_deref(), Some("app/orders/service.py"), "a file is found by its path");
    }

    #[test]
    fn short_and_korean_words_are_found_in_the_text() {
        let index = seeded();
        assert_eq!(index.search("/r", &words(&["환불"]), 10).expect("search").len(), 1);
        assert_eq!(index.search("/r", &words(&["50"]), 10).expect("search").len(), 1);
        assert!(index.search("/r", &words(&["zebra"]), 10).expect("search").is_empty());
    }

    #[test]
    fn a_file_read_again_replaces_its_passages_and_a_gone_one_is_forgotten() {
        let index = seeded();
        index.set_head("/r", "abc").expect("head");
        let (head, files) = index.state("/r");
        assert_eq!((head.as_deref(), files.len(), files.get("docs/orders.md").map(String::as_str)), (Some("abc"), 2, Some("h1")));
        index.put("/r", &[IndexedFile { path: "docs/orders.md".into(), hash: "h3".into(), source: AskSource::Doc, chunks: vec![chunk(Some("Returns"), 4, "Returns are free.")] }]).expect("put");
        assert!(index.search("/r", &words(&["refunds"]), 10).expect("search").is_empty());
        assert_eq!(index.state("/r").1.get("docs/orders.md").map(String::as_str), Some("h3"));
        index.forget("/r", &words(&["app/orders/service.py"])).expect("forget");
        assert!(index.search("/r", &words(&["refund_order"]), 10).expect("search").is_empty());
        assert_eq!(index.search("/other", &words(&["refunds"]), 10).expect("search").len(), 1);
    }
}
