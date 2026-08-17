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
    input: &str,
    prompt: &str,
    model: Option<&str>,
    aspect_ratio: Option<&str>,
    image_size: Option<&str>,
    output_path: Option<&str>,
) -> Result<()> {
    let model_id = model
        .or(config.defaults.model.as_deref())
        .ok_or_else(|| {
            ImagineError::InvalidArgument(
                "No model specified. Use --model or set default_model in config.".to_string(),
            )
        })?;

    let input_path = PathBuf::from(input);
    if !input_path.exists() {
        return Err(ImagineError::InvalidArgument(format!(
            "Input image not found: {}",
            input
        )));
    }

    let ar = aspect_ratio.unwrap_or(config.default_aspect_ratio());
    let size = image_size.unwrap_or(config.default_image_size());

    // Encode input image to base64
    let image_data_url = image::encode_image_to_base64(&input_path)?;

    let modalities = if model_id.contains("gemini") || model_id.contains("gpt-5") {
        vec!["image".to_string(), "text".to_string()]
    } else {
        vec!["image".to_string()]
    };

    let request = ChatCompletionRequest {
        model: model_id.to_string(),
        messages: vec![RequestMessage {
            role: "user".to_string(),
            content: MessageContent::Parts(vec![
                ContentPart::ImageUrl {
                    image_url: ImageUrlValue {
                        url: image_data_url,
                    },
                },
                ContentPart::Text {
                    text: prompt.to_string(),
                },
            ]),
        }],
        modalities: Some(modalities),
        image_config: Some(ImageConfig {
            aspect_ratio: Some(ar.to_string()),
            image_size: Some(size.to_string()),
        }),
        stream: None,
        seed: None,
    };

    let start = Instant::now();
    let response = client.generate_image(&request).await?;
    let elapsed = start.elapsed().as_millis() as u64;

    // Extract image from response
    let choices = response.choices.as_ref().ok_or(ImagineError::NoImageInResponse)?;
    let choice = choices.first().ok_or(ImagineError::NoImageInResponse)?;
    let message = choice.message.as_ref().ok_or(ImagineError::NoImageInResponse)?;

    let output_image_data = message
        .images
        .as_ref()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img.image_url.as_ref())
        .and_then(|url| url.url.as_ref())
        .ok_or(ImagineError::NoImageInResponse)?;

    // Decode and save
    let bytes = image::decode_base64_image(output_image_data)?;
    let out_path = resolve_output_path(output_path, config, input);
    let file_size = image::save_image(&bytes, &out_path)?;

    let generation_id = response.id.clone();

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

    let abs_input = std::fs::canonicalize(&input_path)
        .unwrap_or(input_path.clone())
        .to_string_lossy()
        .to_string();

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
        was_edit: true,
        source_image: Some(abs_input.clone()),
        error: None,
    };

    // Save sidecar
    let sidecar_path = out_path.with_extension("json");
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
        was_edit: true,
        source_image: Some(abs_input),
        status: "success".to_string(),
    };
    let mut history = HistoryStore::load()?;
    history.append(entry, config.cache.max_history_entries)?;

    output::print_json(&result);
    Ok(())
}

fn resolve_output_path(output: Option<&str>, config: &Config, input: &str) -> PathBuf {
    if let Some(path) = output {
        PathBuf::from(path)
    } else {
        let dir = config.default_output_dir();
        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let stem = PathBuf::from(input)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "edited".to_string());
        PathBuf::from(dir).join(format!("{stem}_edited_{timestamp}.png"))
    }
}
