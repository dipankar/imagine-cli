use crate::api::types::{ImageModel, RawModel};
use crate::config::Config;
use crate::errors::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelCache {
    pub fetched_at: DateTime<Utc>,
    pub ttl_hours: u64,
    pub models: Vec<ImageModel>,
}

impl ModelCache {
    fn cache_path() -> PathBuf {
        Config::cache_dir().join("models.json")
    }

    fn vlm_cache_path() -> PathBuf {
        Config::cache_dir().join("vlm_models.json")
    }

    pub fn load_vlm() -> Result<Option<Self>> {
        let path = Self::vlm_cache_path();
        if !path.exists() {
            return Ok(None);
        }
        let contents = std::fs::read_to_string(&path)?;
        let cache: ModelCache = serde_json::from_str(&contents)?;
        Ok(Some(cache))
    }

    pub fn save_vlm(models: &[RawModel], ttl_hours: u64) -> Result<Vec<ImageModel>> {
        let image_models: Vec<ImageModel> =
            models.iter().map(|m| m.to_image_model()).collect();

        let cache = ModelCache {
            fetched_at: Utc::now(),
            ttl_hours,
            models: image_models.clone(),
        };

        let path = Self::vlm_cache_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = serde_json::to_string_pretty(&cache)?;
        std::fs::write(&path, contents)?;

        Ok(image_models)
    }

    pub fn load() -> Result<Option<Self>> {
        let path = Self::cache_path();
        if !path.exists() {
            return Ok(None);
        }
        let contents = std::fs::read_to_string(&path)?;
        let cache: ModelCache = serde_json::from_str(&contents)?;
        Ok(Some(cache))
    }

    pub fn is_valid(&self) -> bool {
        let age = Utc::now() - self.fetched_at;
        age.num_hours() < self.ttl_hours as i64
    }

    pub fn save(models: &[RawModel], ttl_hours: u64) -> Result<Vec<ImageModel>> {
        let image_models: Vec<ImageModel> =
            models.iter().map(|m| m.to_image_model()).collect();

        let cache = ModelCache {
            fetched_at: Utc::now(),
            ttl_hours,
            models: image_models.clone(),
        };

        let path = Self::cache_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = serde_json::to_string_pretty(&cache)?;
        std::fs::write(&path, contents)?;

        Ok(image_models)
    }
}
