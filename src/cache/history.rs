use crate::api::types::HistoryEntry;
use crate::config::Config;
use crate::errors::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    fn history_path() -> PathBuf {
        Config::imagine_dir().join("history.json")
    }

    pub fn load() -> Result<Self> {
        let path = Self::history_path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = std::fs::read_to_string(&path)?;
        let store: HistoryStore = serde_json::from_str(&contents)?;
        Ok(store)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::history_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, contents)?;
        Ok(())
    }

    pub fn append(&mut self, entry: HistoryEntry, max_entries: u64) -> Result<()> {
        self.entries.push(entry);
        if self.entries.len() > max_entries as usize {
            let excess = self.entries.len() - max_entries as usize;
            self.entries.drain(0..excess);
        }
        self.save()
    }
}
