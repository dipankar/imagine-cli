use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;

pub fn show(config: &Config) -> Result<()> {
    output::print_json(&config.redacted_json());
    Ok(())
}

pub fn set(config: &mut Config, key: &str, value: &str) -> Result<()> {
    match key {
        "api_key" => config.api.api_key = Some(value.to_string()),
        "default_model" | "model" => config.defaults.model = Some(value.to_string()),
        "vlm_model" | "default_vlm_model" => config.defaults.vlm_model = Some(value.to_string()),
        "aspect_ratio" | "default_aspect_ratio" => {
            config.defaults.aspect_ratio = Some(value.to_string())
        }
        "image_size" | "default_image_size" => config.defaults.image_size = Some(value.to_string()),
        "output_directory" => config.defaults.output_directory = Some(value.to_string()),
        "provider" | "default_provider" => {
            crate::providers::ProviderKind::parse(value)?;
            config.defaults.provider = Some(value.to_string())
        }
        "openrouter.fallback_models" => config.openrouter.fallback_models = csv(value),
        "openrouter.provider_order" => config.openrouter.provider_order = csv(value),
        "openrouter.allow_fallbacks" => {
            config.openrouter.allow_fallbacks = Some(value.parse().map_err(|_| {
                ImagineError::InvalidArgument(format!("Expected true or false, got: {value}"))
            })?)
        }
        "openrouter.data_collection" => {
            config.openrouter.data_collection = Some(one_of(value, &["allow", "deny"])?)
        }
        "openrouter.sort" => {
            config.openrouter.sort = Some(one_of(value, &["price", "throughput", "latency"])?)
        }
        "ollama.host" => config.ollama.host = Some(value.to_string()),
        "ollama.vlm_model" => config.ollama.vlm_model = Some(value.to_string()),
        "models_ttl_hours" => {
            config.cache.models_ttl_hours = value
                .parse()
                .map_err(|_| ImagineError::InvalidArgument(format!("Invalid number: {value}")))?;
        }
        "max_history_entries" => {
            config.cache.max_history_entries = value
                .parse()
                .map_err(|_| ImagineError::InvalidArgument(format!("Invalid number: {value}")))?;
        }
        _ => {
            return Err(ImagineError::InvalidArgument(format!(
                "Unknown config key: {key}. Valid keys: api_key, provider, default_model, vlm_model, aspect_ratio, image_size, output_directory, models_ttl_hours, max_history_entries, openrouter.fallback_models, openrouter.provider_order, openrouter.allow_fallbacks, openrouter.data_collection, openrouter.sort, ollama.host, ollama.vlm_model"
            )));
        }
    }

    config.save()?;
    let shown = if key == "api_key" {
        crate::config::redact(value)
    } else {
        value.to_string()
    };
    output::print_json(&serde_json::json!({
        "status": "ok",
        "key": key,
        "value": shown
    }));
    Ok(())
}

/// Creates a default config file. An existing file (which may hold the API
/// key) is left untouched unless `force` is set.
pub fn init(force: bool) -> Result<()> {
    let path = Config::config_path();
    if path.exists() && !force {
        output::print_json(&serde_json::json!({
            "status": "exists",
            "path": path.to_string_lossy(),
            "message": "Config already exists; left unchanged. Use --force to overwrite."
        }));
        return Ok(());
    }
    Config::default().save()?;
    output::print_json(&serde_json::json!({
        "status": "ok",
        "path": path.to_string_lossy()
    }));
    Ok(())
}

fn csv(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn one_of(value: &str, allowed: &[&str]) -> Result<String> {
    if allowed.contains(&value) {
        Ok(value.to_string())
    } else {
        Err(ImagineError::InvalidArgument(format!(
            "Invalid value '{value}'; expected one of: {}",
            allowed.join(", ")
        )))
    }
}
