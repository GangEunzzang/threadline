use std::path::{Path, PathBuf};
use tl_core::cost::{PriceTable, PricesView};

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("prices.json")
}

fn own(data_dir: &Path) -> Result<PriceTable, String> {
    match std::fs::read_to_string(file(data_dir)) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
        Err(_) => Ok(PriceTable::default()),
    }
}

pub fn load(data_dir: &Path) -> PriceTable {
    PriceTable::standard().with(&own(data_dir).unwrap_or_default())
}

pub fn view(data_dir: &Path) -> PricesView {
    let (n, error) = match own(data_dir) {
        Ok(t) => (t.prices.len(), None),
        Err(e) => (0, Some(e)),
    };
    PricesView { file: file(data_dir).to_string_lossy().into_owned(), own: n, error, prices: load(data_dir).prices }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_file_adds_to_the_table() {
        let dir = std::env::temp_dir().join(format!("tl-prices-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        assert_eq!(view(&dir).own, 0);
        std::fs::write(file(&dir), r#"{"prices":[{"model":"llama","input":1,"cached_input":0.5,"output":2}]}"#).expect("write");
        assert_eq!(view(&dir).own, 1);
        assert!(load(&dir).find("llama-4").is_some());
        std::fs::write(file(&dir), "{").expect("write");
        assert!(view(&dir).error.is_some());
        assert!(load(&dir).find("opus").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
