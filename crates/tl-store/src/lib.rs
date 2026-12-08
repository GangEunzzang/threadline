use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tl_core::event::EVENT_VERSION;
use tl_core::ports::{EventStore, PortError, PortResult, SpecFiles};
use tl_core::{Event, EventKind, FeatureId};

pub struct SqliteEventStore {
    conn: Mutex<Connection>,
}

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(format!("store: {e}"))
}

impl SqliteEventStore {
    pub fn open(path: &Path) -> PortResult<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        Self::init(Connection::open(path).map_err(err)?)
    }

    pub fn in_memory() -> PortResult<Self> {
        Self::init(Connection::open_in_memory().map_err(err)?)
    }

    fn init(conn: Connection) -> PortResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS events (
               seq INTEGER PRIMARY KEY AUTOINCREMENT,
               feature_id TEXT NOT NULL,
               at_ms INTEGER NOT NULL,
               v INTEGER NOT NULL,
               kind TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS events_feature ON events(feature_id, seq);",
        )
        .map_err(err)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn lock(&self) -> PortResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| PortError::new("store: lock poisoned"))
    }
}

impl EventStore for SqliteEventStore {
    fn append(&self, feature: &FeatureId, kind: EventKind, at_ms: i64) -> PortResult<Event> {
        let json = serde_json::to_string(&kind).map_err(err)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO events (feature_id, at_ms, v, kind) VALUES (?1, ?2, ?3, ?4)",
            params![feature.as_str(), at_ms, EVENT_VERSION, json],
        )
        .map_err(err)?;
        Ok(Event { seq: conn.last_insert_rowid(), feature_id: feature.clone(), at_ms, v: EVENT_VERSION, kind })
    }

    fn events(&self, feature: &FeatureId) -> PortResult<Vec<Event>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT seq, at_ms, v, kind FROM events WHERE feature_id = ?1 ORDER BY seq")
            .map_err(err)?;
        let rows = stmt
            .query_map([feature.as_str()], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, u16>(2)?, r.get::<_, String>(3)?))
            })
            .map_err(err)?;
        rows.map(|row| {
            let (seq, at_ms, v, kind) = row.map_err(err)?;
            let kind: EventKind = serde_json::from_str(&kind).map_err(err)?;
            Ok(Event { seq, feature_id: feature.clone(), at_ms, v, kind })
        })
        .collect()
    }

    fn feature_ids(&self) -> PortResult<Vec<FeatureId>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT feature_id FROM events GROUP BY feature_id ORDER BY MAX(seq) DESC")
            .map_err(err)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|s| FeatureId::parse(&s)).collect())
    }
}

pub struct RepoSpecFiles {
    dir: PathBuf,
}

impl RepoSpecFiles {
    pub fn new(repo_root: &Path) -> Self {
        Self { dir: repo_root.join("threadline").join("specs") }
    }
}

impl SpecFiles for RepoSpecFiles {
    fn write(&self, feature: &FeatureId, title: &str, body: &str, approved: bool) -> PortResult<()> {
        fs::create_dir_all(&self.dir).map_err(err)?;
        let status = if approved { "approved" } else { "draft" };
        let text = format!("---\nid: {feature}\ntitle: {title}\nstatus: {status}\n---\n\n{}\n", body.trim_end());
        fs::write(self.dir.join(format!("{feature}.md")), text).map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_and_reads_back_in_order() {
        let store = SqliteEventStore::in_memory().expect("opens");
        let a = FeatureId::from_number(1);
        let b = FeatureId::from_number(2);
        store.append(&a, EventKind::FeatureCreated { title: "A".into(), description: "a".into() }, 1).expect("append");
        store.append(&b, EventKind::FeatureCreated { title: "B".into(), description: "b".into() }, 2).expect("append");
        store.append(&a, EventKind::SpecApproved, 3).expect("append");
        let events = store.events(&a).expect("reads");
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].kind, EventKind::SpecApproved);
        assert_eq!(store.feature_ids().expect("ids"), vec![a, b]);
    }
}
