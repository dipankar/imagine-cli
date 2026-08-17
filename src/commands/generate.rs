use crate::api::client::OpenRouterClient;
use crate::api::image;
use crate::api::types::*;
use crate::cache::history::HistoryStore;
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;
use std::path::PathBuf;
use std::time::Instant;

pub async fn run(
    client: &OpenRouterClient,
    config: &Config,
    prompt: &str,
    model: Option<&str>,
    aspect_ratio: Option<&str>,
    image_size: Option<&str>,
    output_path: Option<&str>,
    seed: Option<i64>,
) -> Result<()> {
    let model_id = model
        .or(config.defaults.model.as_deref())
        .ok_or_else(|| {
            ImagineError::InvalidArgument(
                "No model specified. Use --model or set default_model in config.".to_string(),
            )
        })?;

    let ar = aspect_ratio.unwrap_or(config.default_aspect_ratio());
    let size = image_size.unwrap_or(config.default_image_size());

    // Determine output modalities based on model
    let modalities = determine_modalities(model_id);

    let request = ChatCompletionRequest {
        model: model_id.to_string(),
        messages: vec![RequestMessage {
            role: "user".to_string(),
            content: MessageContent::Text(prompt.to_string()),
        }],
        modalities: Some(modalities),
        image_config: Some(ImageConfig {
            aspect_ratio: Some(ar.to_string()),
            image_size: Some(size.to_string()),
        }),
        stream: None,
        seed,
    };

    let start = Instant::now();
    let response = client.generate_image(&request).await?;
    let elapsed = start.elapsed().as_millis() as u64;

    // Extract image from response
    let choices = response.choices.as_ref().ok_or(ImagineError::NoImageInResponse)?;
    let choice = choices.first().ok_or(ImagineError::NoImageInResponse)?;
    let message = choice.message.as_ref().ok_or(ImagineError::NoImageInResponse)?;

    let image_data = message
        .images
        .as_ref()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img.image_url.as_ref())
        .and_then(|url| url.url.as_ref())
        .ok_or(ImagineError::NoImageInResponse)?;

    // Decode and save
    let bytes = image::decode_base64_image(image_data)?;
    let out_path = resolve_output_path(output_path, config);
    let file_size = image::save_image(&bytes, &out_path)?;

    // Save metadata sidecar
    let sidecar_path = out_path.with_extension("json");
    let generation_id = response.id.clone();

    // Get actual cost if possible
    let actual_cost = if let Some(gen_id) = &generation_id {
        client
            .get_generation_stats(gen_id)
            .await
            .ok()
            .flatten()
            .and_then(|s| s.total_cost)
    } else {
        None
    };

    let result = GenerationResult {
        status: "success".to_string(),
        model: model_id.to_string(),
        prompt: prompt.to_string(),
        output_path: Some(out_path.to_string_lossy().to_string()),
        file_size_bytes: Some(file_size),
        aspect_ratio: ar.to_string(),
        image_size: size.to_string(),
        generation_id: generation_id.clone(),
        usage: response.usage.clone(),
        actual_cost_usd: actual_cost,
        generation_time_ms: elapsed,
        text_response: message.content.clone(),
        was_edit: false,
        source_image: None,
        error: None,
    };

    // Save sidecar metadata
    if let Ok(json) = serde_json::to_string_pretty(&result) {
        let _ = std::fs::write(&sidecar_path, json);
    }

    // Append to history
    let entry = HistoryEntry {
        id: generation_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        timestamp: chrono::Utc::now().to_rfc3339(),
        model: model_id.to_string(),
        prompt: prompt.to_string(),
        aspect_ratio: ar.to_string(),
        image_size: size.to_string(),
        output_path: Some(out_path.to_string_lossy().to_string()),
        cost_usd: actual_cost,
        was_edit: false,
        source_image: None,
        status: "success".to_string(),
    };
    let mut history = HistoryStore::load()?;
    history.append(entry, config.cache.max_history_entries)?;

    output::print_json(&result);
    Ok(())
}

fn determine_modalities(model_id: &str) -> Vec<String> {
    // Gemini and GPT-5 support text+image output, others are image-only
    if model_id.contains("gemini") || model_id.contains("gpt-5") {
        vec!["image".to_string(), "text".to_string()]
    } else {
        vec!["image".to_string()]
    }
}

fn resolve_output_path(output: Option<&str>, config: &Config) -> PathBuf {
    if let Some(path) = output {
        PathBuf::from(path)
    } else {
        let dir = config.default_output_dir();
        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let short_id = &uuid::Uuid::new_v4().to_string()[..8];
        PathBuf::from(dir).join(format!("imagine_{timestamp}_{short_id}.png"))
    }
}
