use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;

pub fn show(config: &Config) -> Result<()> {
    output::print_json(config);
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
        "image_size" | "default_image_size" => {
            config.defaults.image_size = Some(value.to_string())
        }
        "output_directory" => config.defaults.output_directory = Some(value.to_string()),
        "models_ttl_hours" => {
            config.cache.models_ttl_hours = value.parse().map_err(|_| {
                ImagineError::InvalidArgument(format!("Invalid number: {value}"))
            })?;
        }
        "max_history_entries" => {
            config.cache.max_history_entries = value.parse().map_err(|_| {
                ImagineError::InvalidArgument(format!("Invalid number: {value}"))
            })?;
        }
        _ => {
            return Err(ImagineError::InvalidArgument(format!(
                "Unknown config key: {key}. Valid keys: api_key, default_model, aspect_ratio, image_size, output_directory, models_ttl_hours, max_history_entries"
            )));
        }
    }

    config.save()?;
    output::print_json(&serde_json::json!({
        "status": "ok",
        "key": key,
        "value": value
    }));
    Ok(())
}

pub fn init() -> Result<()> {
    let config = Config::default();
    config.save()?;
    output::print_json(&serde_json::json!({
        "status": "ok",
        "path": Config::config_path().to_string_lossy()
    }));
    Ok(())
}
