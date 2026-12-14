use crate::api::types::HistoryEntry;
use crate::config::{write_atomic, Config};
use crate::errors::{ImagineError, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    fn history_path() -> PathBuf {
        Config::imagine_dir().join("history.json")
    }

    pub fn load() -> Result<Self> {
        Self::load_from(&Self::history_path())
    }

    fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = std::fs::read_to_string(path)?;
        serde_json::from_str(&contents).map_err(|e| {
            ImagineError::Config(format!(
                "History file {} is corrupt ({e}); move it aside to start a new one",
                path.display()
            ))
        })
    }

    /// Appends an entry, pruning the oldest beyond `max_entries`.
    /// Holds a lock file so concurrent invocations (e.g. parallel MCP tool
    /// calls) don't overwrite each other's entries; the write is atomic.
    pub fn record(entry: HistoryEntry, max_entries: u64) -> Result<()> {
        Self::record_at(&Self::history_path(), entry, max_entries)
    }

    fn record_at(path: &Path, entry: HistoryEntry, max_entries: u64) -> Result<()> {
        let _lock = FileLock::acquire(&path.with_extension("json.lock"))?;
        let mut store = Self::load_from(path)?;
        store.append(entry, max_entries);
        write_atomic(path, &serde_json::to_string_pretty(&store)?, false)
    }

    fn append(&mut self, entry: HistoryEntry, max_entries: u64) {
        self.entries.push(entry);
        let max = max_entries.max(1) as usize;
        if self.entries.len() > max {
            let excess = self.entries.len() - max;
            self.entries.drain(0..excess);
        }
    }
}

/// Minimal cross-process lock: exclusive creation of a lock file. Locks older
/// than 30s are considered stale (a crashed process) and broken.
struct FileLock(PathBuf);

impl FileLock {
    fn acquire(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(_) => return Ok(Self(path.to_path_buf())),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let stale = std::fs::metadata(path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age > Duration::from_secs(30));
                    if stale {
                        let _ = std::fs::remove_file(path);
                        continue;
                    }
                    if Instant::now() > deadline {
                        return Err(ImagineError::Config(format!(
                            "Timed out waiting for lock {}",
                            path.display()
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => return Err(e.into()),
            }
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn entry(id: &str, model: &str, cost: Option<f64>) -> HistoryEntry {
        HistoryEntry {
            id: id.into(),
            timestamp: "2026-01-01T00:00:00Z".into(),
            model: model.into(),
            prompt: "p".into(),
            aspect_ratio: "1:1".into(),
            image_size: "1K".into(),
            output_path: None,
            cost_usd: cost,
            was_edit: false,
            source_image: None,
            status: "success".into(),
            provider: None,
            kind: None,
        }
    }

    #[test]
    fn record_appends_and_prunes_oldest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        for i in 0..5 {
            HistoryStore::record_at(&path, entry(&i.to_string(), "m", Some(0.01)), 3).unwrap();
        }
        let store = HistoryStore::load_from(&path).unwrap();
        let ids: Vec<_> = store.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["2", "3", "4"]);
        assert!(!path.with_extension("json.lock").exists());
    }

    #[test]
    fn concurrent_records_are_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    HistoryStore::record_at(&path, entry(&i.to_string(), "m", None), 100).unwrap()
                })
            })
            .collect();
        handles.into_iter().for_each(|h| h.join().unwrap());
        assert_eq!(HistoryStore::load_from(&path).unwrap().entries.len(), 8);
    }

    #[test]
    fn corrupt_history_is_a_config_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        std::fs::write(&path, "{not json").unwrap();
        let err = HistoryStore::load_from(&path).unwrap_err();
        assert_eq!(err.code(), "CONFIG_ERROR");
    }
}
