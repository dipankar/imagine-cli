use crate::api::client::OpenRouterClient;
use crate::api::image;
use crate::api::types::*;
use crate::cache::history::HistoryStore;
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;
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
}

pub async fn run(client: &OpenRouterClient, config: &Config, job: ImageJob<'_>) -> Result<()> {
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
    let content = match &input_path {
        Some(path) => {
            if !path.exists() {
                return Err(ImagineError::InvalidArgument(format!(
                    "Input image not found: {}",
                    path.display()
                )));
            }
            MessageContent::Parts(vec![
                ContentPart::ImageUrl {
                    image_url: ImageUrlValue {
                        url: image::encode_image_to_base64(path)?,
                    },
                },
                ContentPart::Text {
                    text: job.prompt.to_string(),
                },
            ])
        }
        None => MessageContent::Text(job.prompt.to_string()),
    };

    let request = ChatCompletionRequest {
        model: model_id.to_string(),
        messages: vec![RequestMessage {
            role: "user".to_string(),
            content,
        }],
        modalities: Some(determine_modalities(model_id)),
        image_config: Some(ImageConfig {
            aspect_ratio: Some(ar.to_string()),
            image_size: Some(size.to_string()),
        }),
        stream: None,
        seed: job.seed,
        usage: Some(UsageOptions { include: true }),
    };

    if job.dry_run {
        let estimate = match crate::commands::models::list_models_raw(client, config).await {
            Ok(models) => models.iter().find(|m| m.id == model_id).and_then(|m| {
                crate::commands::cost::compute_cost_estimate(
                    m,
                    ar,
                    size,
                    job.prompt.chars().count(),
                )
                .ok()
            }),
            Err(_) => None,
        };
        output::print_json(&dry_run_output(client.base_url(), &request, estimate));
        return Ok(());
    }

    let start = Instant::now();
    let response = client.chat_completion(&request).await?;
    let elapsed = start.elapsed().as_millis() as u64;

    let (image_data, text_response) = image::extract_image(&response)?;
    let bytes = image::decode_base64_image(&image_data)?;
    let ext = image::extension_for_data_url(&image_data);
    let out_path = resolve_output_path(job.output_path, config, job.input, ext);
    let file_size = image::save_image(&bytes, &out_path)?;

    let generation_id = response.id.clone();
    let actual_cost = client.actual_cost(&response).await;

    let source_image = input_path.as_ref().map(|p| {
        std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.clone())
            .to_string_lossy()
            .to_string()
    });
    let was_edit = source_image.is_some();
    let out_str = out_path.to_string_lossy().to_string();

    let result = GenerationResult {
        status: "success".to_string(),
        model: model_id.to_string(),
        prompt: job.prompt.to_string(),
        output_path: Some(out_str.clone()),
        file_size_bytes: Some(file_size),
        aspect_ratio: ar.to_string(),
        image_size: size.to_string(),
        generation_id: generation_id.clone(),
        usage: response.usage.clone(),
        actual_cost_usd: actual_cost,
        generation_time_ms: elapsed,
        text_response,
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
        id: generation_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        timestamp: chrono::Utc::now().to_rfc3339(),
        model: model_id.to_string(),
        prompt: job.prompt.to_string(),
        aspect_ratio: ar.to_string(),
        image_size: size.to_string(),
        output_path: Some(out_str),
        cost_usd: actual_cost,
        was_edit,
        source_image,
        status: "success".to_string(),
    };
    if let Err(e) = HistoryStore::record(entry, config.cache.max_history_entries) {
        eprintln!("warning: could not update history: {e}");
    }

    output::print_json(&result);
    Ok(())
}

/// What `--dry-run` prints: the request that would be sent (inline image
/// data elided) plus a pre-call cost estimate when one can be computed.
pub fn dry_run_output(
    base_url: &str,
    request: &ChatCompletionRequest,
    estimate: Option<CostEstimate>,
) -> serde_json::Value {
    let mut body = serde_json::to_value(request).unwrap_or_default();
    elide_data_urls(&mut body);
    serde_json::json!({
        "dry_run": true,
        "method": "POST",
        "url": format!("{base_url}/chat/completions"),
        "body": body,
        "estimated_cost_usd": estimate.as_ref().map(|e| e.estimated_cost_usd),
        "cost_estimate": estimate,
    })
}

fn elide_data_urls(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::String(s) if s.starts_with("data:") && s.len() > 64 => {
            let head: String = s.chars().take(40).collect();
            *s = format!("{head}...<{} bytes elided>", s.len());
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(elide_data_urls),
        serde_json::Value::Object(o) => o.values_mut().for_each(elide_data_urls),
        _ => {}
    }
}

pub fn determine_modalities(model_id: &str) -> Vec<String> {
    // Gemini and GPT-5 support text+image output, others are image-only
    if model_id.contains("gemini") || model_id.contains("gpt-5") {
        vec!["image".to_string(), "text".to_string()]
    } else {
        vec!["image".to_string()]
    }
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
    fn dry_run_elides_inline_images() {
        let req = ChatCompletionRequest {
            model: "m".into(),
            messages: vec![RequestMessage {
                role: "user".into(),
                content: MessageContent::Parts(vec![ContentPart::ImageUrl {
                    image_url: ImageUrlValue {
                        url: format!("data:image/png;base64,{}", "A".repeat(5000)),
                    },
                }]),
            }],
            modalities: Some(vec!["image".into()]),
            image_config: None,
            stream: None,
            seed: Some(7),
            usage: Some(UsageOptions { include: true }),
        };
        let out = dry_run_output("https://x/api/v1", &req, None);
        assert_eq!(out["dry_run"], true);
        assert_eq!(out["url"], "https://x/api/v1/chat/completions");
        assert_eq!(out["body"]["seed"], 7);
        assert_eq!(out["body"]["usage"]["include"], true);
        let url = out["body"]["messages"][0]["content"][0]["image_url"]["url"]
            .as_str()
            .unwrap();
        assert!(url.len() < 100 && url.contains("elided"));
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
