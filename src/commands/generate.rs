use crate::api::image;
use crate::api::types::{CostEstimate, GenerationResult, HistoryEntry};
use crate::cache::history::HistoryStore;
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;
use crate::providers::{AnyProvider, ImageRequest, Provider, ProviderKind, Routing};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Everything needed to run one image generation or edit.
pub struct ImageJob<'a> {
    pub prompt: &'a str,
    pub model: Option<&'a str>,
    pub aspect_ratio: Option<&'a str>,
    pub image_size: Option<&'a str>,
    pub output_path: Option<&'a str>,
    pub seed: Option<i64>,
    /// Source image for edits.
    pub input: Option<&'a str>,
    pub dry_run: bool,
    pub routing: Routing,
}

pub async fn run(provider: &AnyProvider, config: &Config, job: ImageJob<'_>) -> Result<()> {
    let model_id = job
        .model
        .or(config.defaults.model.as_deref())
        .ok_or_else(|| {
            ImagineError::InvalidArgument(
                "No model specified. Use --model or set default_model in config.".to_string(),
            )
        })?;

    let ar = job.aspect_ratio.unwrap_or(config.default_aspect_ratio());
    let size = job.image_size.unwrap_or(config.default_image_size());

    let input_path = job.input.map(PathBuf::from);
    if let Some(path) = &input_path {
        if !path.exists() {
            return Err(ImagineError::InvalidArgument(format!(
                "Input image not found: {}",
                path.display()
            )));
        }
    }

    let request = ImageRequest {
        model: model_id.to_string(),
        prompt: job.prompt.to_string(),
        aspect_ratio: ar.to_string(),
        image_size: size.to_string(),
        seed: job.seed,
        input: input_path.clone(),
        routing: job.routing,
    };

    if job.dry_run {
        let preview = provider.preview_generate(&request)?;
        let estimate = provider
            .estimate_cost(config, model_id, ar, size, job.prompt.chars().count())
            .await
            .ok();
        output::print_json(&dry_run_output(provider.kind(), preview, estimate));
        return Ok(());
    }

    let start = Instant::now();
    let outcome = provider.generate(&request).await?;
    let elapsed = start.elapsed().as_millis() as u64;

    let out_path = resolve_output_path(job.output_path, config, job.input, outcome.extension);
    let file_size = image::save_image(&outcome.bytes, &out_path)?;

    let source_image = input_path.as_ref().map(|p| {
        std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.clone())
            .to_string_lossy()
            .to_string()
    });
    let was_edit = source_image.is_some();
    let out_str = out_path.to_string_lossy().to_string();
    let provider_name = provider.kind().as_str().to_string();

    let result = GenerationResult {
        status: "success".to_string(),
        provider: provider_name.clone(),
        model: model_id.to_string(),
        served_model: outcome.served_model.filter(|m| m != model_id),
        served_by: outcome.cost.served_by.clone(),
        prompt: job.prompt.to_string(),
        output_path: Some(out_str.clone()),
        file_size_bytes: Some(file_size),
        aspect_ratio: ar.to_string(),
        image_size: size.to_string(),
        generation_id: outcome.generation_id.clone(),
        usage: outcome.usage,
        actual_cost_usd: outcome.cost.cost_usd,
        cost_source: outcome.cost.source.map(str::to_string),
        generation_time_ms: elapsed,
        text_response: outcome.text,
        was_edit,
        source_image: source_image.clone(),
        error: None,
    };

    // Sidecar metadata next to the image (best effort).
    if let Ok(json) = serde_json::to_string_pretty(&result) {
        if let Err(e) = std::fs::write(out_path.with_extension("json"), json) {
            eprintln!("warning: could not write metadata sidecar: {e}");
        }
    }

    // Record spend. The image is already paid for and saved, so a history
    // failure is reported as a warning instead of failing the command.
    let entry = HistoryEntry {
        id: outcome
            .generation_id
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        timestamp: chrono::Utc::now().to_rfc3339(),
        model: result
            .served_model
            .clone()
            .unwrap_or_else(|| model_id.to_string()),
        prompt: job.prompt.to_string(),
        aspect_ratio: ar.to_string(),
        image_size: size.to_string(),
        output_path: Some(out_str),
        cost_usd: outcome.cost.cost_usd,
        was_edit,
        source_image,
        status: "success".to_string(),
        provider: Some(provider_name),
        kind: Some(if was_edit { "edit" } else { "generate" }.to_string()),
    };
    if let Err(e) = HistoryStore::record(entry, config.cache.max_history_entries) {
        eprintln!("warning: could not update history: {e}");
    }

    output::print_json(&result);
    Ok(())
}

/// What `--dry-run` prints: the provider request that would be sent (inline
/// image data elided) plus a pre-call cost estimate when one is available.
pub fn dry_run_output(
    provider: ProviderKind,
    preview: serde_json::Value,
    estimate: Option<CostEstimate>,
) -> serde_json::Value {
    serde_json::json!({
        "dry_run": true,
        "provider": provider.as_str(),
        "method": preview["method"],
        "url": preview["url"],
        "body": preview["body"],
        "estimated_cost_usd": estimate.as_ref().map(|e| e.estimated_cost_usd),
        "cost_estimate": estimate,
    })
}

fn resolve_output_path(
    output: Option<&str>,
    config: &Config,
    input: Option<&str>,
    ext: &str,
) -> PathBuf {
    if let Some(path) = output {
        return PathBuf::from(path);
    }
    let dir = config.default_output_dir();
    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let name = match input {
        Some(input) => {
            let stem = Path::new(input)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "edited".to_string());
            format!("{stem}_edited_{timestamp}.{ext}")
        }
        None => {
            let short_id = &uuid::Uuid::new_v4().to_string()[..8];
            format!("imagine_{timestamp}_{short_id}.{ext}")
        }
    };
    PathBuf::from(dir).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_run_output_shape() {
        let preview = serde_json::json!({"method": "POST", "url": "https://x/api/v1/chat/completions", "body": {"seed": 7}});
        let out = dry_run_output(ProviderKind::Openrouter, preview, None);
        assert_eq!(out["dry_run"], true);
        assert_eq!(out["provider"], "openrouter");
        assert_eq!(out["url"], "https://x/api/v1/chat/completions");
        assert_eq!(out["body"]["seed"], 7);
        assert!(out["estimated_cost_usd"].is_null());
    }

    #[test]
    fn output_path_uses_extension_and_edit_stem() {
        let cfg = Config::default();
        let p = resolve_output_path(None, &cfg, Some("/tmp/cat.jpg"), "webp");
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("cat_edited_") && name.ends_with(".webp"));
        let p = resolve_output_path(Some("out/x.png"), &cfg, None, "jpg");
        assert_eq!(p, PathBuf::from("out/x.png"));
    }
}
