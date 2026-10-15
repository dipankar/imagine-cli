use crate::errors::{ImagineError, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub api: ApiConfig,
    #[serde(default)]
    pub defaults: DefaultsConfig,
    #[serde(default)]
    pub cache: CacheConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApiConfig {
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultsConfig {
    pub model: Option<String>,
    pub vlm_model: Option<String>,
    pub aspect_ratio: Option<String>,
    pub image_size: Option<String>,
    pub output_directory: Option<String>,
}

impl Default for DefaultsConfig {
    fn default() -> Self {
        Self {
            model: None,
            vlm_model: None,
            aspect_ratio: Some("1:1".to_string()),
            image_size: Some("1K".to_string()),
            output_directory: Some(".".to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    pub models_ttl_hours: u64,
    pub max_history_entries: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            models_ttl_hours: 24,
            max_history_entries: 1000,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let config_path = Self::config_path();
        let mut config = if config_path.exists() {
            let contents = std::fs::read_to_string(&config_path)
                .map_err(|e| ImagineError::Config(format!("Failed to read config: {e}")))?;
            toml::from_str(&contents)?
        } else {
            Config::default()
        };

        // Env var overrides config file
        if let Ok(key) = std::env::var("OPENROUTER_API_KEY") {
            config.api.api_key = Some(key);
        }

        Ok(config)
    }

    pub fn save(&self) -> Result<()> {
        let config_path = Self::config_path();
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = toml::to_string_pretty(self)
            .map_err(|e| ImagineError::Config(format!("Failed to serialize config: {e}")))?;
        std::fs::write(&config_path, contents)?;
        Ok(())
    }

    pub fn api_key(&self) -> Result<&str> {
        self.api
            .api_key
            .as_deref()
            .ok_or_else(|| {
                ImagineError::Auth(
                    "No API key found. Set OPENROUTER_API_KEY or run 'imagine config set api_key <key>'"
                        .to_string(),
                )
            })
    }

    pub fn imagine_dir() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".imagine")
    }

    pub fn config_path() -> PathBuf {
        Self::imagine_dir().join("config.toml")
    }

    pub fn cache_dir() -> PathBuf {
        Self::imagine_dir().join("cache")
    }

    pub fn default_output_dir(&self) -> &str {
        self.defaults
            .output_directory
            .as_deref()
            .unwrap_or(".")
    }

    pub fn default_aspect_ratio(&self) -> &str {
        self.defaults.aspect_ratio.as_deref().unwrap_or("1:1")
    }

    pub fn default_image_size(&self) -> &str {
        self.defaults.image_size.as_deref().unwrap_or("1K")
    }
}
