mod capture;
mod records;
mod passage_index;
mod session_index;

pub use capture::{LocalCapture, REPOS as CAPTURE_REPOS, SPOOL as CAPTURE_SPOOL};
pub use records::{main_checkout, LocalRecords};
pub use passage_index::PassageStore;
pub use session_index::{SessionIndex, MAX_MESSAGES as SESSION_INDEX_MAX_MESSAGES};
use std::sync::Arc;
use tl_core::t;
use rusqlite::{params, Connection};
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use tl_core::event::EVENT_VERSION;
use tl_core::ports::{ConfigFile, DesignFiles, EventStore, PortError, PortResult, Records, SpecFiles};
use tl_core::{DesignVariant, RepoConfig};
use tl_core::terminal::TermLayout;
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
             CREATE INDEX IF NOT EXISTS events_feature ON events(feature_id, seq);
             CREATE TABLE IF NOT EXISTS pins (
               position INTEGER PRIMARY KEY,
               feature_id TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS prompts (
               position INTEGER PRIMARY KEY,
               id TEXT NOT NULL,
               name TEXT NOT NULL,
               text TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS quick_commands (
               position INTEGER PRIMARY KEY,
               id TEXT NOT NULL,
               name TEXT NOT NULL,
               command TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS term_layouts (
               feature_id TEXT PRIMARY KEY,
               layout TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS asleep (
               id TEXT PRIMARY KEY,
               part TEXT NOT NULL

             );
             CREATE TABLE IF NOT EXISTS local_state (
               key TEXT PRIMARY KEY,
               value TEXT NOT NULL
             );",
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

    fn append_after(&self, feature: &FeatureId, kind: EventKind, at_ms: i64, after: i64) -> PortResult<Option<Event>> {
        let json = serde_json::to_string(&kind).map_err(err)?;
        let conn = self.lock()?;
        let written = conn
            .execute(
                "INSERT INTO events (feature_id, at_ms, v, kind) SELECT ?1, ?2, ?3, ?4 WHERE (SELECT COALESCE(MAX(seq), 0) FROM events WHERE feature_id = ?1) = ?5",
                params![feature.as_str(), at_ms, EVENT_VERSION, json, after],
            )
            .map_err(err)?;
        Ok((written == 1).then(|| Event { seq: conn.last_insert_rowid(), feature_id: feature.clone(), at_ms, v: EVENT_VERSION, kind }))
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

    fn pins(&self) -> PortResult<Vec<FeatureId>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT feature_id FROM pins ORDER BY position").map_err(err)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|s| FeatureId::parse(&s)).collect())
    }

    fn set_pins(&self, ids: &[FeatureId]) -> PortResult<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM pins", []).map_err(err)?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute("INSERT INTO pins (position, feature_id) VALUES (?1, ?2)", params![i as i64, id.as_str()]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    fn prompts(&self) -> PortResult<Vec<tl_core::SavedPrompt>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT id, name, text FROM prompts ORDER BY position").map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok(tl_core::SavedPrompt { id: r.get(0)?, name: r.get(1)?, text: r.get(2)? }))
            .map_err(err)?;
        rows.map(|r| r.map_err(err)).collect()
    }

    fn set_prompts(&self, prompts: &[tl_core::SavedPrompt]) -> PortResult<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM prompts", []).map_err(err)?;
        for (i, p) in prompts.iter().enumerate() {
            tx.execute("INSERT INTO prompts (position, id, name, text) VALUES (?1, ?2, ?3, ?4)", params![i as i64, p.id, p.name, p.text]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    fn quick_commands(&self) -> PortResult<Vec<tl_core::quick::QuickCommand>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT id, name, command FROM quick_commands ORDER BY position").map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok(tl_core::quick::QuickCommand { id: r.get(0)?, name: r.get(1)?, command: r.get(2)? }))
            .map_err(err)?;
        rows.map(|r| r.map_err(err)).collect()
    }

    fn set_quick_commands(&self, commands: &[tl_core::quick::QuickCommand]) -> PortResult<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM quick_commands", []).map_err(err)?;
        for (i, c) in commands.iter().enumerate() {
            tx.execute("INSERT INTO quick_commands (position, id, name, command) VALUES (?1, ?2, ?3, ?4)", params![i as i64, c.id, c.name, c.command]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    fn term_layout(&self, feature: &FeatureId) -> PortResult<Option<TermLayout>> {
        let conn = self.lock()?;
        match conn.query_row("SELECT layout FROM term_layouts WHERE feature_id = ?1", [feature.as_str()], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).ok()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    fn asleep(&self) -> PortResult<Vec<tl_core::resources::AsleepPart>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT part FROM asleep").map_err(err)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        Ok(rows.filter_map(Result::ok).filter_map(|t| serde_json::from_str(&t).ok()).collect())
    }

    fn set_asleep(&self, parts: &[tl_core::resources::AsleepPart]) -> PortResult<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM asleep", []).map_err(err)?;
        for p in parts {
            let json = serde_json::to_string(p).map_err(err)?;
            tx.execute("INSERT INTO asleep (id, part) VALUES (?1, ?2)", params![p.id, json]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    fn automation_local(&self) -> PortResult<tl_core::automation::AutomationLocal> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'automations'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
            Err(e) => Err(err(e)),
        }
    }

    fn set_automation_local(&self, local: &tl_core::automation::AutomationLocal) -> PortResult<()> {
        let json = serde_json::to_string(local).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('automations', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn ready_settings(&self) -> PortResult<tl_core::ready::ReadySettings> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'ready_settings'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
            Err(e) => Err(err(e)),
        }
    }

    fn set_ready_settings(&self, settings: &tl_core::ready::ReadySettings) -> PortResult<()> {
        let json = serde_json::to_string(settings).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('ready_settings', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn storage_settings(&self) -> PortResult<tl_core::storage::StorageSettings> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'storage_settings'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
            Err(e) => Err(err(e)),
        }
    }

    fn set_storage_settings(&self, settings: &tl_core::storage::StorageSettings) -> PortResult<()> {
        let json = serde_json::to_string(settings).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('storage_settings', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn map_living(&self) -> PortResult<tl_core::living::LivingMap> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'map_living'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
            Err(e) => Err(err(e)),
        }
    }

    fn set_map_living(&self, living: &tl_core::living::LivingMap) -> PortResult<()> {
        let json = serde_json::to_string(living).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('map_living', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn local(&self, key: &str) -> PortResult<Option<String>> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = ?1", params![format!("local:{key}")], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(Some(text)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    fn set_local(&self, key: &str, value: &str) -> PortResult<()> {
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![format!("local:{key}"), value])
            .map(|_| ())
            .map_err(err)
    }

    fn tidy(&self) -> PortResult<tl_core::tidy::TidyState> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'tidy'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
            Err(e) => Err(err(e)),
        }
    }

    fn domain_scan(&self) -> PortResult<Option<tl_core::domains::DomainScan>> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'domain_scan'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).ok()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    fn set_domain_scan(&self, scan: &tl_core::domains::DomainScan) -> PortResult<()> {
        let json = serde_json::to_string(scan).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('domain_scan', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn client_scan(&self) -> PortResult<Option<tl_core::api_links::ClientScan>> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'client_scan'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).ok()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    fn set_client_scan(&self, scan: &tl_core::api_links::ClientScan) -> PortResult<()> {
        let json = serde_json::to_string(scan).map_err(|e| PortError(e.to_string()))?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('client_scan', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn domain_living(&self) -> PortResult<tl_core::domains::DomainLiving> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'domain_living'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
            Err(e) => Err(err(e)),
        }
    }

    fn set_domain_living(&self, living: &tl_core::domains::DomainLiving) -> PortResult<()> {
        let json = serde_json::to_string(living).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('domain_living', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn set_tidy(&self, state: &tl_core::tidy::TidyState) -> PortResult<()> {
        let json = serde_json::to_string(state).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('tidy', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn rules_local(&self) -> PortResult<tl_core::rules::RulesLocal> {
        let conn = self.lock()?;
        match conn.query_row("SELECT value FROM local_state WHERE key = 'rules'", [], |r| r.get::<_, String>(0)) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(Default::default()),
            Err(e) => Err(err(e)),
        }
    }

    fn set_rules_local(&self, local: &tl_core::rules::RulesLocal) -> PortResult<()> {
        let json = serde_json::to_string(local).map_err(err)?;
        self.lock()?
            .execute("INSERT INTO local_state (key, value) VALUES ('rules', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![json])
            .map(|_| ())
            .map_err(err)
    }

    fn set_term_layout(&self, feature: &FeatureId, layout: &TermLayout) -> PortResult<()> {
        let json = serde_json::to_string(layout).map_err(err)?;
        self.lock()?
            .execute(
                "INSERT INTO term_layouts (feature_id, layout) VALUES (?1, ?2) ON CONFLICT(feature_id) DO UPDATE SET layout = excluded.layout",
                params![feature.as_str(), json],
            )
            .map(|_| ())
            .map_err(err)
    }
}

pub struct RepoSpecFiles {
    records: Arc<dyn Records>,
}

impl RepoSpecFiles {
    pub fn new(records: Arc<dyn Records>) -> Self {
        Self { records }
    }
}

impl SpecFiles for RepoSpecFiles {
    fn write(&self, root: &Path, feature: &FeatureId, title: &str, body: &str) -> PortResult<()> {
        let file = self.records.path(root, &format!("threadline/specs/{feature}.md"));
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        let text = format!("---\nid: {feature}\ntitle: {title}\nstatus: approved\n---\n\n{}\n", body.trim_end());
        fs::write(file, text).map_err(err)
    }
}

pub struct RepoConfigFile {
    records: Arc<dyn Records>,
}

impl RepoConfigFile {
    pub fn new(records: Arc<dyn Records>) -> Self {
        Self { records }
    }
}

impl Default for RepoConfigFile {
    fn default() -> Self {
        Self::new(tl_core::ports::in_repo())
    }
}

const CONFIG: &str = "threadline/config.json";

impl ConfigFile for RepoConfigFile {
    fn read(&self, root: &Path) -> PortResult<Option<RepoConfig>> {
        match fs::read_to_string(self.records.path(root, CONFIG)) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| err(format!("{CONFIG}: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(err(e)),
        }
    }

    fn write(&self, root: &Path, config: &RepoConfig) -> PortResult<()> {
        let path = self.records.path(root, CONFIG);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        let text = serde_json::to_string_pretty(config).map_err(err)?;
        fs::write(path, format!("{text}\n")).map_err(err)
    }
}

pub struct RepoDesignFiles;

const MAX_DESIGN_BYTES: u64 = 2 * 1024 * 1024;

fn html_meta(text: &str, name: &str) -> Option<String> {
    let rest = &text[text.find(&format!("name=\"{name}\""))?..];
    let start = rest.find("content=\"")? + 9;
    let end = rest[start..].find('"')? + start;
    let value = rest[start..end].trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn html_covers(text: &str) -> Vec<u32> {
    let Some(at) = text.find("threadline:covers") else { return Vec::new() };
    let rest = &text[at..];
    let Some(start) = rest.find("content=\"").map(|i| i + 9) else { return Vec::new() };
    let end = rest[start..].find('"').unwrap_or(0) + start;
    let mut out: Vec<u32> = rest[start..end].split(',').filter_map(|n| n.trim().parse().ok()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn html_title(text: &str) -> Option<String> {
    let start = text.find("<title>")? + "<title>".len();
    let end = text[start..].find("</title>")? + start;
    let title = text[start..end].trim();
    (!title.is_empty()).then(|| title.to_string())
}

/// A file read while it may still be written: whatever is whole so far, without a character cut in half at the end.
fn draft_text(file: &Path) -> Option<String> {
    let bytes = fs::read(file).ok()?;
    Some(match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => {
            let upto = e.utf8_error().valid_up_to();
            String::from_utf8_lossy(&e.as_bytes()[..upto]).into_owned()
        }
    })
}

fn variant_from(file: &Path, key: &str, path: String) -> Option<DesignVariant> {
    let text = fs::read_to_string(file).ok()?;
    let title = html_title(&text).unwrap_or_else(|| key.to_string());
    let files = html_meta(&text, "threadline:files").map(|f| f.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    Some(DesignVariant { key: key.into(), title, path, covers: html_covers(&text), route: html_meta(&text, "threadline:route"), files })
}

impl DesignFiles for RepoDesignFiles {
    fn variant_at(&self, worktree: &Path, path: &str, key: &str) -> Option<DesignVariant> {
        if path.contains("..") {
            return None;
        }
        variant_from(&worktree.join(path), key, path.to_string())
    }

    fn variants(&self, worktree: &Path, dir: &str) -> Vec<DesignVariant> {
        let Ok(entries) = fs::read_dir(worktree.join(dir)) else { return Vec::new() };
        let mut out: Vec<DesignVariant> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "html"))
            .filter_map(|p| {
                let key = p.file_stem()?.to_string_lossy().into_owned();
                if key.contains('.') {
                    return None;
                }
                let name = p.file_name()?.to_string_lossy().into_owned();
                variant_from(&p, &key, format!("{dir}/{name}"))
            })
            .collect();
        out.sort_by(|a, b| a.key.cmp(&b.key));
        out
    }

    fn import_image(&self, worktree: &Path, dir: &str, key: &str, image: &Path) -> PortResult<DesignVariant> {
        use base64::Engine;
        let mime = match image.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            _ => return Err(err(t!("Pick a PNG, JPEG, WebP or GIF image.", "PNG, JPEG, WebP, GIF 이미지를 골라 주세요."))),
        };
        let bytes = fs::read(image).map_err(err)?;
        if bytes.len() as u64 > MAX_DESIGN_BYTES * 3 / 4 {
            return Err(err(t!("That image is too large. Use one under 1.5 MB.", "이미지가 너무 커요. 1.5 MB보다 작은 이미지를 써 주세요.")));
        }
        let name = image.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "mockup".into());
        let title = format!("{key} · {name}");
        let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let html = format!(
            "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{}</title>\n<style>html,body{{margin:0;background:#fff}}img{{display:block;width:100%;height:auto}}</style></head>\n<body><img alt=\"{}\" src=\"data:{mime};base64,{data}\"></body></html>\n",
            title.replace('<', "&lt;"),
            name.replace('"', "&quot;"),
        );
        let folder = worktree.join(dir);
        fs::create_dir_all(&folder).map_err(err)?;
        fs::write(folder.join(format!("{key}.html")), html).map_err(err)?;
        Ok(DesignVariant { key: key.into(), title, path: format!("{dir}/{key}.html"), covers: Vec::new(), route: None, files: Vec::new() })
    }

    fn keep_image(&self, image: &Path, dir: &Path, name: &str) -> PortResult<std::path::PathBuf> {
        let shown = image.to_string_lossy();
        let Some(_) = tl_core::design::image_mime(&shown) else {
            return Err(err(t!("Pick a PNG, JPEG, WebP or GIF image.", "PNG, JPEG, WebP, GIF 이미지를 골라 주세요.")));
        };
        let size = fs::metadata(image).map_err(|_| err(t!("That image can't be read: {shown}", "이미지를 읽을 수 없어요: {shown}")))?.len();
        if size == 0 {
            return Err(err(t!("That image is empty.", "빈 이미지예요.")));
        }
        if size > tl_core::design::SOURCE_IMAGE_BYTES {
            return Err(err(t!("That image is too large. Use one under 20 MB.", "이미지가 너무 커요. 20 MB보다 작은 이미지를 써 주세요.")));
        }
        if image.parent().is_some_and(|p| p == dir) {
            return Ok(image.to_path_buf());
        }
        fs::create_dir_all(dir).map_err(err)?;
        let ext = image.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let out = dir.join(format!("{name}.{ext}"));
        fs::copy(image, &out).map_err(err)?;
        Ok(out)
    }

    fn image_data(&self, image: &Path) -> PortResult<String> {
        use base64::Engine;
        let mime = tl_core::design::image_mime(&image.to_string_lossy()).ok_or_else(|| err(t!("Pick a PNG, JPEG, WebP or GIF image.", "PNG, JPEG, WebP, GIF 이미지를 골라 주세요.")))?;
        let bytes = fs::read(image).map_err(|_| err(t!("The image is no longer there.", "이미지가 더 이상 없어요.")))?;
        if bytes.len() as u64 > tl_core::design::SOURCE_IMAGE_BYTES {
            return Err(err(t!("That image is too large. Use one under 20 MB.", "이미지가 너무 커요. 20 MB보다 작은 이미지를 써 주세요.")));
        }
        Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
    }

    fn drafts(&self, worktree: &Path, dir: &str) -> Vec<(String, u64)> {
        let Ok(entries) = fs::read_dir(worktree.join(dir)) else { return Vec::new() };
        let mut out: Vec<(String, u64)> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "html") && p.file_stem().is_some_and(|s| !s.to_string_lossy().contains('.')))
            .filter_map(|p| {
                let meta = fs::metadata(&p).ok().filter(|m| m.len() <= MAX_DESIGN_BYTES)?;
                let changed = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
                Some((format!("{dir}/{}", p.file_name()?.to_string_lossy()), changed ^ meta.len().rotate_left(40)))
            })
            .collect();
        out.sort();
        out
    }

    fn draft(&self, worktree: &Path, path: &str) -> Option<String> {
        if path.contains("..") {
            return None;
        }
        let file = worktree.join(path);
        fs::metadata(&file).is_ok_and(|m| m.len() <= MAX_DESIGN_BYTES).then(|| draft_text(&file)).flatten()
    }

    fn live_options(&self, worktree: &Path, dir: &str) -> Vec<tl_core::LiveOption> {
        fs::read_to_string(worktree.join(dir).join("options.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn save_live(&self, worktree: &Path, path: &str, option: &tl_core::LiveOption, shot: Option<&Path>, note: &str) -> PortResult<()> {
        use base64::Engine;
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
        let body = match shot.and_then(|p| fs::read(p).ok()) {
            Some(bytes) => format!("<img alt=\"{}\" src=\"data:image/png;base64,{}\">", esc(&option.title), base64::engine::general_purpose::STANDARD.encode(bytes)),
            None => format!("<p class=\"note\">{}</p>", esc(note)),
        };
        let covers = option.covers.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let html = format!(
            "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{}</title>\n<meta name=\"threadline:covers\" content=\"{covers}\">\n<meta name=\"threadline:route\" content=\"{}\">\n<meta name=\"threadline:files\" content=\"{}\">\n<style>html,body{{margin:0;background:#fff}}img{{display:block;width:100%;height:auto}}.note{{font:14px/1.5 system-ui;padding:24px;color:#555}}</style></head>\n<body>{body}</body></html>\n",
            esc(&option.title),
            esc(&option.route),
            esc(&option.files.join(",")),
        );
        let file = worktree.join(path);
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(err)?;
        }
        fs::write(file, html).map_err(err)
    }

    fn write(&self, worktree: &Path, path: &str, html: &str) -> PortResult<()> {
        if html.len() as u64 > MAX_DESIGN_BYTES {
            return Err(err(t!("This design is larger than 2 MB.", "이 디자인은 2 MB보다 커요.")));
        }
        let file = worktree.join(path);
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder).map_err(err)?;
        }
        fs::write(file, html).map_err(err)
    }

    fn read(&self, worktree: &Path, path: &str) -> PortResult<String> {
        let full = worktree.join(path);
        let size = fs::metadata(&full).map_err(err)?.len();
        if size > MAX_DESIGN_BYTES {
            return Err(err(t!("This design file is larger than 2 MB.", "이 디자인 파일은 2 MB보다 커요.")));
        }
        fs::read_to_string(full).map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_saved_terminal_commands_in_order() {
        let store = SqliteEventStore::in_memory().expect("opens");
        assert!(store.quick_commands().expect("reads").is_empty());
        let list = vec![
            tl_core::quick::QuickCommand { id: "q1".into(), name: "Test".into(), command: "pnpm test".into() },
            tl_core::quick::QuickCommand { id: "q2".into(), name: "Log".into(), command: "git log {base}..{branch}".into() },
        ];
        store.set_quick_commands(&list).expect("saves");
        assert_eq!(store.quick_commands().expect("reads"), list);
        store.set_quick_commands(&list[1..]).expect("replaces");
        assert_eq!(store.quick_commands().expect("reads"), list[1..]);
    }

    #[test]
    fn keeps_how_much_run_evidence_to_keep() {
        let store = SqliteEventStore::in_memory().expect("opens");
        assert_eq!(store.storage_settings().expect("reads"), tl_core::storage::StorageSettings { keep_videos: 2, cap_mb: 1024 });
        let small = tl_core::storage::StorageSettings { keep_videos: 5, cap_mb: 500 };
        store.set_storage_settings(&small).expect("saves");
        assert_eq!(store.storage_settings().expect("reads"), small);
    }

    #[test]
    fn keeps_what_getting_ready_may_do_without_asking() {
        let store = SqliteEventStore::in_memory().expect("opens");
        let first = store.ready_settings().expect("reads");
        assert!(first.fix_without_asking && !first.install_without_asking);
        let off = tl_core::ready::ReadySettings { fix_without_asking: false, install_without_asking: true };
        store.set_ready_settings(&off).expect("saves");
        assert_eq!(store.ready_settings().expect("reads"), off);
    }

    #[test]
    fn keeps_this_macs_automation_state() {
        let store = SqliteEventStore::in_memory().expect("opens");
        assert_eq!(store.automation_local().expect("reads"), Default::default());
        let mut local = tl_core::automation::AutomationLocal::default();
        local.set_on("nightly", true, 7);
        store.set_automation_local(&local).expect("saves");
        local.set_on("weekly", true, 9);
        store.set_automation_local(&local).expect("replaces");
        assert_eq!(store.automation_local().expect("reads"), local);
        let living = tl_core::living::LivingMap { head: Some("abc".into()), routes: vec!["/".into()], ..Default::default() };
        store.set_map_living(&living).expect("saves");
        assert_eq!(store.map_living().expect("reads"), living);
    }

    #[test]
    fn keeps_one_terminal_layout_per_feature() {
        let store = SqliteEventStore::in_memory().expect("opens");
        let id = FeatureId::from_number(4);
        assert_eq!(store.term_layout(&id).expect("reads"), None);
        store.set_term_layout(&id, &TermLayout::default()).expect("saves");
        let next = TermLayout { tabs: vec![], active: Some("t1".into()) };
        store.set_term_layout(&id, &next).expect("replaces");
        assert_eq!(store.term_layout(&id).expect("reads"), Some(next));
        assert_eq!(store.term_layout(&FeatureId::from_number(5)).expect("reads"), None);
    }

    #[test]
    fn real_page_options_keep_their_route_and_files() {
        let d = std::env::temp_dir().join(format!("tl-live-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let dir = "threadline/designs/tutor/v1";
        fs::create_dir_all(d.join(dir)).expect("dir");
        fs::write(d.join(dir).join("options.json"), r#"[{"key":"A","title":"A · Cards","route":"/threadline-preview/tutor-a","files":["src/pages/threadline-preview/tutor-a.tsx"],"covers":[1,2]}]"#).expect("manifest");
        let options = RepoDesignFiles.live_options(&d, dir);
        assert_eq!(options.len(), 1);
        let shot = d.join("A.png");
        fs::write(&shot, [137u8, 80, 78, 71]).expect("png");
        RepoDesignFiles.save_live(&d, &format!("{dir}/A.html"), &options[0], Some(&shot), "").expect("saves");
        RepoDesignFiles.save_live(&d, &tl_core::design::revision_path(dir, "A", 2), &options[0], Some(&shot), "").expect("saves a revision");
        assert_eq!(RepoDesignFiles.variants(&d, dir).len(), 1, "revisions are not options of their own");
        assert_eq!(RepoDesignFiles.variant_at(&d, &format!("{dir}/A.r2.html"), "A").expect("revision").route.as_deref(), Some("/threadline-preview/tutor-a"));
        let v = RepoDesignFiles.variants(&d, dir);
        assert_eq!(v[0].title, "A · Cards");
        assert_eq!(v[0].route.as_deref(), Some("/threadline-preview/tutor-a"));
        assert_eq!(v[0].files, vec!["src/pages/threadline-preview/tutor-a.tsx"]);
        assert_eq!(v[0].covers, vec![1, 2]);
        assert!(fs::read_to_string(d.join(dir).join("A.html")).expect("html").contains("data:image/png;base64,"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn wraps_an_image_as_an_option() {
        let d = std::env::temp_dir().join(format!("tl-img-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        let img = d.join("Login screen.png");
        fs::write(&img, [137u8, 80, 78, 71]).expect("img");
        let v = RepoDesignFiles.import_image(&d, "threadline/designs/login/v1", "A", &img).expect("imports");
        assert_eq!(v.title, "A · Login screen");
        let html = RepoDesignFiles.read(&d, &v.path).expect("reads");
        assert!(html.contains("data:image/png;base64,iVBORw=="));
        assert_eq!(RepoDesignFiles.variants(&d, "threadline/designs/login/v1")[0].title, "A · Login screen");
        assert!(RepoDesignFiles.import_image(&d, "x", "A", &d.join("a.txt")).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn keeps_the_image_a_design_starts_from() {
        let d = std::env::temp_dir().join(format!("tl-src-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        let img = d.join("Checkout sketch.JPG");
        fs::write(&img, [0xFFu8, 0xD8, 0xFF]).expect("img");
        let kept = d.join("kept");
        let out = RepoDesignFiles.keep_image(&img, &kept, "design-source-1").expect("keeps");
        assert_eq!(out, kept.join("design-source-1.jpg"));
        assert_eq!(RepoDesignFiles.keep_image(&out, &kept, "design-source-2").expect("stays"), out, "an image already there is not copied again");
        assert_eq!(RepoDesignFiles.image_data(&out).expect("reads"), "data:image/jpeg;base64,/9j/");
        fs::write(d.join("notes.txt"), "x").expect("txt");
        assert!(RepoDesignFiles.keep_image(&d.join("notes.txt"), &kept, "n").is_err(), "not an image");
        fs::write(d.join("empty.png"), "").expect("empty");
        assert!(RepoDesignFiles.keep_image(&d.join("empty.png"), &kept, "n").is_err(), "an empty file");
        assert!(RepoDesignFiles.keep_image(&d.join("gone.png"), &kept, "n").is_err(), "a missing file");
        assert!(RepoDesignFiles.image_data(&d.join("gone.png")).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn reads_which_criteria_an_option_covers() {
        assert_eq!(html_covers(r#"<head><meta name="threadline:covers" content="3, 1,1"></head>"#), vec![1, 3]);
        assert!(html_covers("<head></head>").is_empty());
    }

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
    fn appends_after_only_while_nothing_newer_was_written() {
        let store = SqliteEventStore::in_memory().expect("opens");
        let a = FeatureId::from_number(1);
        let b = FeatureId::from_number(2);
        let made = store.append(&a, EventKind::FeatureCreated { title: "A".into(), description: "a".into() }, 1).expect("append");
        store.append(&b, EventKind::FeatureCreated { title: "B".into(), description: "b".into() }, 2).expect("append");
        let edit = |body: &str| EventKind::SpecEdited { body: body.into() };
        let first = store.append_after(&a, edit("one"), 3, made.seq).expect("append").expect("nothing newer on this feature");
        assert!(store.append_after(&a, edit("stale"), 4, made.seq).expect("append").is_none(), "an edit was written since");
        assert!(store.append_after(&a, edit("two"), 5, first.seq).expect("append").is_some());
        let bodies: Vec<_> = store.events(&a).expect("reads").into_iter().filter_map(|e| if let EventKind::SpecEdited { body } = e.kind { Some(body) } else { None }).collect();
        assert_eq!(bodies, vec!["one", "two"]);
    }

    #[test]
    fn reads_design_files_while_they_are_written() {
        let root = std::env::temp_dir().join(format!("tl-store-drafts-{}", std::process::id()));
        let dir = "threadline/designs/cart/v1";
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(dir)).expect("dir");
        let whole = "<p>가나다</p>".as_bytes();
        fs::write(root.join(dir).join("A.html"), &whole[..whole.len() - 6]).expect("write");
        fs::write(root.join(dir).join("A.r2.html"), "<p>edited</p>").expect("write");
        fs::write(root.join(dir).join("A.timeline.json"), "{}").expect("write");
        let first = RepoDesignFiles.drafts(&root, dir);
        assert_eq!(first.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), vec!["threadline/designs/cart/v1/A.html"], "only options, not revisions or recordings");
        assert_eq!(RepoDesignFiles.draft(&root, &first[0].0).as_deref(), Some("<p>가나"), "a character cut in half is left off");
        fs::write(root.join(dir).join("A.html"), whole).expect("write");
        let second = RepoDesignFiles.drafts(&root, dir);
        assert_ne!(first[0].1, second[0].1, "the stamp changes when the file grows");
        assert_eq!(RepoDesignFiles.draft(&root, &second[0].0).as_deref(), Some("<p>가나다</p>"));
        assert!(RepoDesignFiles.draft(&root, "threadline/designs/../x.html").is_none());
        let _ = fs::remove_dir_all(&root);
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
        assert_eq!(RepoConfigFile::default().read(&root).expect("reads"), None);
        let config = RepoConfig { checks: Some("npm test".into()), ..RepoConfig::default() };
        RepoConfigFile::default().write(&root, &config).expect("writes");
        assert_eq!(RepoConfigFile::default().read(&root).expect("reads"), Some(config));
    }
}
