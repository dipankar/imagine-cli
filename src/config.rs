use crate::errors::{ImagineError, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub api: ApiConfig,
    #[serde(default)]
    pub defaults: DefaultsConfig,
    #[serde(default)]
    pub cache: CacheConfig,
    #[serde(default)]
    pub openrouter: OpenRouterConfig,
    #[serde(default)]
    pub ollama: OllamaConfig,
}

/// OpenRouter routing preferences applied to every billed request.
/// CLI flags override these. See https://openrouter.ai/docs (provider routing).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OpenRouterConfig {
    /// Models to fall back to, in order (request field `models`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_models: Vec<String>,
    /// Provider slugs to try in order (`provider.order`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provider_order: Vec<String>,
    /// `provider.allow_fallbacks` (OpenRouter default: true).
    pub allow_fallbacks: Option<bool>,
    /// `provider.data_collection`: "allow" or "deny".
    pub data_collection: Option<String>,
    /// `provider.sort`: "price", "throughput" or "latency".
    pub sort: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OllamaConfig {
    /// Ollama base URL; `OLLAMA_HOST` overrides it. Default http://localhost:11434.
    pub host: Option<String>,
    /// Default vision model for `describe --provider ollama`.
    pub vlm_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApiConfig {
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultsConfig {
    /// Default provider: "openrouter" (default) or "ollama". `IMAGINE_PROVIDER` overrides it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    pub model: Option<String>,
    pub vlm_model: Option<String>,
    pub aspect_ratio: Option<String>,
    pub image_size: Option<String>,
    pub output_directory: Option<String>,
}

impl Default for DefaultsConfig {
    fn default() -> Self {
        Self {
            provider: None,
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

        // A non-empty env var overrides the config file. An empty one is
        // ignored so it can't mask a key stored in the config file.
        if let Some(key) = env_api_key() {
            config.api.api_key = Some(key);
        }

        Ok(config)
    }

    /// Writes the config file with owner-only permissions (0600 on Unix),
    /// since it can hold the API key. The env-var key is never persisted
    /// unless it was also set via `config set`.
    pub fn save(&self) -> Result<()> {
        let mut to_save = self.clone();
        if let Some(env_key) = env_api_key() {
            if to_save.api.api_key.as_deref() == Some(env_key.as_str()) {
                to_save.api.api_key = Self::load_file_key();
            }
        }
        let contents = toml::to_string_pretty(&to_save)
            .map_err(|e| ImagineError::Config(format!("Failed to serialize config: {e}")))?;
        write_atomic(&Self::config_path(), &contents, true)
    }

    fn load_file_key() -> Option<String> {
        let contents = std::fs::read_to_string(Self::config_path()).ok()?;
        let cfg: Config = toml::from_str(&contents).ok()?;
        cfg.api.api_key
    }

    /// Where the active API key comes from: "env", "config" or "none".
    pub fn api_key_source(&self) -> &'static str {
        match (&self.api.api_key, env_api_key()) {
            (None, _) => "none",
            (Some(k), Some(e)) if *k == e => "env",
            _ => "config",
        }
    }

    /// The config as JSON with the API key redacted, for `config show`.
    pub fn redacted_json(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(self).unwrap_or_default();
        if let Some(key) = self.api.api_key.as_deref() {
            v["api"]["api_key"] = serde_json::Value::String(redact(key));
        }
        v["api"]["api_key_source"] = self.api_key_source().into();
        v
    }

    pub fn api_key(&self) -> Result<&str> {
        self.api
            .api_key
            .as_deref()
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| {
                ImagineError::Auth(
                    "No API key found. Set OPENROUTER_API_KEY or run 'imagine config set api_key <key>'"
                        .to_string(),
                )
            })
    }

    /// `~/.imagine`, or `$IMAGINE_HOME` when set.
    pub fn imagine_dir() -> PathBuf {
        if let Some(dir) = std::env::var_os("IMAGINE_HOME").filter(|d| !d.is_empty()) {
            return PathBuf::from(dir);
        }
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
        self.defaults.output_directory.as_deref().unwrap_or(".")
    }

    pub fn default_aspect_ratio(&self) -> &str {
        self.defaults.aspect_ratio.as_deref().unwrap_or("1:1")
    }

    pub fn default_image_size(&self) -> &str {
        self.defaults.image_size.as_deref().unwrap_or("1K")
    }
}

fn env_api_key() -> Option<String> {
    std::env::var("OPENROUTER_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
}

/// Shows only enough of a secret to recognise it: `sk-or-...abcd`.
pub fn redact(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 12 {
        return "***".to_string();
    }
    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}...{tail}")
}

/// Writes `contents` to `path` via a temp file + rename, so readers never see
/// a half-written file. With `private`, the file is created 0600 on Unix.
pub fn write_atomic(path: &Path, contents: &str, private: bool) -> Result<()> {
    use std::io::Write;
    let parent = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        uuid::Uuid::new_v4().simple()
    ));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let result = (|| {
        let mut f = opts.open(&tmp)?;
        f.write_all(contents.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(result?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_hides_most_of_the_key() {
        assert_eq!(redact("sk-or-v1-0123456789abcdef"), "sk-or-...cdef");
        assert_eq!(redact("short"), "***");
    }

    #[test]
    fn redacted_json_never_contains_the_key() {
        let mut cfg = Config::default();
        cfg.api.api_key = Some("sk-or-v1-supersecretvalue1234".into());
        let out = cfg.redacted_json().to_string();
        assert!(!out.contains("supersecret"));
        assert!(out.contains("sk-or-...1234"));
    }

    #[test]
    fn blank_api_key_is_treated_as_missing() {
        let mut cfg = Config::default();
        cfg.api.api_key = Some("  ".into());
        assert_eq!(cfg.api_key().unwrap_err().exit_code(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn private_atomic_write_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub/config.toml");
        write_atomic(&p, "a = 1", true).unwrap();
        write_atomic(&p, "a = 2", true).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "a = 2");
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    }
}
