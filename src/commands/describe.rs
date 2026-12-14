use crate::api::client::OpenRouterClient;
use crate::api::image;
use crate::api::types::*;
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use crate::output;
use std::path::PathBuf;
use std::time::Instant;

const DEFAULT_VLM_MODEL: &str = "google/gemini-2.5-flash";
const DEFAULT_DESCRIBE_PROMPT: &str = "Describe this image in detail.";

pub async fn run(
    client: &OpenRouterClient,
    config: &Config,
    input: &str,
    prompt: Option<&str>,
    model: Option<&str>,
    dry_run: bool,
) -> Result<()> {
    let model_id = model
        .or(config.defaults.vlm_model.as_deref())
        .unwrap_or(DEFAULT_VLM_MODEL);

    let prompt_text = prompt.unwrap_or(DEFAULT_DESCRIBE_PROMPT);

    let input_path = PathBuf::from(input);
    if !input_path.exists() {
        return Err(ImagineError::InvalidArgument(format!(
            "Input image not found: {}",
            input
        )));
    }

    let image_data_url = image::encode_image_to_base64(&input_path)?;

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
                    text: prompt_text.to_string(),
                },
            ]),
        }],
        modalities: None, // text output only
        image_config: None,
        stream: None,
        seed: None,
        usage: Some(UsageOptions { include: true }),
    };

    if dry_run {
        let out = crate::commands::generate::dry_run_output(client.base_url(), &request, None);
        output::print_json(&out);
        return Ok(());
    }

    let start = Instant::now();
    let response = client.chat_completion(&request).await?;
    let elapsed = start.elapsed().as_millis() as u64;

    let text_response = response
        .choices
        .as_ref()
        .and_then(|c| c.first())
        .and_then(|c| c.message.as_ref())
        .and_then(|m| m.content.clone())
        .ok_or_else(|| ImagineError::Api {
            code: 502,
            message: "Model returned no message content".to_string(),
        })?;

    let actual_cost = client.actual_cost(&response).await;

    let abs_input = std::fs::canonicalize(&input_path)
        .unwrap_or_else(|_| input_path.clone())
        .to_string_lossy()
        .to_string();

    let result = DescribeResult {
        status: "success".to_string(),
        model: model_id.to_string(),
        input_image: abs_input,
        prompt: prompt_text.to_string(),
        response: text_response,
        usage: response.usage,
        actual_cost_usd: actual_cost,
        generation_time_ms: elapsed,
    };

    output::print_json(&result);
    Ok(())
}
