use rusqlite::{params, Connection};
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use tl_core::event::EVENT_VERSION;
use tl_core::ports::{ConfigFile, DesignFiles, EventStore, PortError, PortResult, SpecFiles};
use tl_core::{DesignVariant, RepoConfig};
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

pub struct RepoSpecFiles;

impl SpecFiles for RepoSpecFiles {
    fn write(&self, root: &Path, feature: &FeatureId, title: &str, body: &str) -> PortResult<()> {
        let dir = root.join("threadline").join("specs");
        fs::create_dir_all(&dir).map_err(err)?;
        let text = format!("---\nid: {feature}\ntitle: {title}\nstatus: approved\n---\n\n{}\n", body.trim_end());
        fs::write(dir.join(format!("{feature}.md")), text).map_err(err)
    }
}

pub struct RepoConfigFile;

const CONFIG: &str = "threadline/config.json";

impl ConfigFile for RepoConfigFile {
    fn read(&self, root: &Path) -> PortResult<Option<RepoConfig>> {
        match fs::read_to_string(root.join(CONFIG)) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| err(format!("{CONFIG}: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    fn write(&self, root: &Path, config: &RepoConfig) -> PortResult<()> {
        let path = root.join(CONFIG);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        let text = serde_json::to_string_pretty(config).map_err(err)?;
        fs::write(path, format!("{text}\n")).map_err(err)
    }
}

pub struct RepoDesignFiles;

const MAX_DESIGN_BYTES: u64 = 2 * 1024 * 1024;

fn html_title(text: &str) -> Option<String> {
    let start = text.find("<title>")? + "<title>".len();
    let end = text[start..].find("</title>")? + start;
    let title = text[start..end].trim();
    (!title.is_empty()).then(|| title.to_string())
}

impl DesignFiles for RepoDesignFiles {
    fn variants(&self, worktree: &Path, dir: &str) -> Vec<DesignVariant> {
        let Ok(entries) = fs::read_dir(worktree.join(dir)) else { return Vec::new() };
        let mut out: Vec<DesignVariant> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "html"))
            .filter_map(|p| {
                let key = p.file_stem()?.to_string_lossy().into_owned();
                let name = p.file_name()?.to_string_lossy().into_owned();
                let title = fs::read_to_string(&p).ok().and_then(|t| html_title(&t)).unwrap_or_else(|| key.clone());
                Some(DesignVariant { key, title, path: format!("{dir}/{name}") })
            })
            .collect();
        out.sort_by(|a, b| a.key.cmp(&b.key));
        out
    }

    fn read(&self, worktree: &Path, path: &str) -> PortResult<String> {
        let full = worktree.join(path);
        let size = fs::metadata(&full).map_err(err)?.len();
        if size > MAX_DESIGN_BYTES {
            return Err(err("This design file is larger than 2 MB."));
        }
        fs::read_to_string(full).map_err(err)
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

    #[test]
    fn lists_design_options_with_their_titles() {
        let root = std::env::temp_dir().join(format!("tl-store-designs-{}", std::process::id()));
        let dir = root.join("threadline/designs/cart/v1");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join("B.html"), "<html><title> B · Map </title></html>").expect("write");
        fs::write(dir.join("A.html"), "<p>no title</p>").expect("write");
        fs::write(dir.join("notes.md"), "x").expect("write");
        let found = RepoDesignFiles.variants(&root, "threadline/designs/cart/v1");
        assert_eq!(found.iter().map(|v| (v.key.as_str(), v.title.as_str())).collect::<Vec<_>>(), vec![("A", "A"), ("B", "B · Map")]);
        assert_eq!(found[1].path, "threadline/designs/cart/v1/B.html");
        assert!(RepoDesignFiles.read(&root, &found[1].path).expect("reads").contains("Map"));
    }

    #[test]
    fn config_round_trips_and_is_optional() {
        let root = std::env::temp_dir().join(format!("tl-store-config-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(RepoConfigFile.read(&root).expect("reads"), None);
        let config = RepoConfig { checks: Some("npm test".into()), ..RepoConfig::default() };
        RepoConfigFile.write(&root, &config).expect("writes");
        assert_eq!(RepoConfigFile.read(&root).expect("reads"), Some(config));
    }
}
