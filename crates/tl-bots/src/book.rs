use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tl_core::bot::{BotActivity, BotLink, BotPending, BotSettings};
use tl_core::ports::{BotBook, PortError, PortResult};

const KEEP: usize = 500;

/// Bot state as files in the app data folder: `bots/settings.json`, `links.json`, `pending.json` and `activity.jsonl`.
pub struct FileBook {
    dir: PathBuf,
    write: Mutex<()>,
}

impl FileBook {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("bots"), write: Mutex::new(()) }
    }

    fn read<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        std::fs::read_to_string(self.dir.join(name)).ok().and_then(|s| serde_json::from_str(&s).ok())
    }

    fn save<T: serde::Serialize + ?Sized>(&self, name: &str, value: &T) -> PortResult<()> {
        let _one = self.write.lock().map_err(|_| PortError::new("bots lock poisoned"))?;
        std::fs::create_dir_all(&self.dir).map_err(|e| PortError(e.to_string()))?;
        let json = serde_json::to_string_pretty(value).map_err(|e| PortError(e.to_string()))?;
        let tmp = self.dir.join(format!("{name}.tmp"));
        std::fs::write(&tmp, json).map_err(|e| PortError(e.to_string()))?;
        std::fs::rename(&tmp, self.dir.join(name)).map_err(|e| PortError(e.to_string()))
    }
}

impl BotBook for FileBook {
    fn settings(&self) -> BotSettings {
        self.read("settings.json").unwrap_or_default()
    }

    fn save_settings(&self, settings: &BotSettings) -> PortResult<()> {
        self.save("settings.json", settings)
    }

    fn links(&self) -> Vec<BotLink> {
        self.read("links.json").unwrap_or_default()
    }

    fn save_links(&self, links: &[BotLink]) -> PortResult<()> {
        self.save("links.json", links)
    }

    fn pending(&self) -> Vec<BotPending> {
        self.read("pending.json").unwrap_or_default()
    }

    fn save_pending(&self, pending: &[BotPending]) -> PortResult<()> {
        self.save("pending.json", pending)
    }

    fn activity(&self, limit: usize) -> Vec<BotActivity> {
        let text = std::fs::read_to_string(self.dir.join("activity.jsonl")).unwrap_or_default();
        text.lines().rev().filter_map(|l| serde_json::from_str(l).ok()).take(limit).collect()
    }

    fn log(&self, entry: &BotActivity) -> PortResult<()> {
        let _one = self.write.lock().map_err(|_| PortError::new("bots lock poisoned"))?;
        std::fs::create_dir_all(&self.dir).map_err(|e| PortError(e.to_string()))?;
        let file = self.dir.join("activity.jsonl");
        let line = serde_json::to_string(entry).map_err(|e| PortError(e.to_string()))?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&file).map_err(|e| PortError(e.to_string()))?;
        writeln!(f, "{line}").map_err(|e| PortError(e.to_string()))?;
        drop(f);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() > KEEP + 100 {
            let kept = lines[lines.len() - KEEP..].join("\n") + "\n";
            std::fs::write(&file, kept).map_err(|e| PortError(e.to_string()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tl_core::bot::{BotKind, BotOutcome};

    #[test]
    fn keeps_settings_and_newest_activity_first() {
        let dir = std::env::temp_dir().join(format!("tl-bots-book-{}", std::process::id()));
        let book = FileBook::new(&dir);
        assert!(book.settings().on, "bots start on, each one off");
        let mut s = book.settings();
        s.ask_first = false;
        book.save_settings(&s).expect("saves");
        assert!(!book.settings().ask_first);
        for n in 0..3 {
            let entry = BotActivity { at_ms: n, kind: BotKind::Slack, who: "mina".into(), place: "#dev".into(), url: None, text: format!("ask {n}"), outcome: BotOutcome::Started, note: None, repo: None, feature: None };
            book.log(&entry).expect("logs");
        }
        let list = book.activity(2);
        assert_eq!(list.iter().map(|a| a.at_ms).collect::<Vec<_>>(), vec![2, 1]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
