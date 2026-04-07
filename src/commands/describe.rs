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
    };

    let start = Instant::now();
    let response = client.chat_completion(&request).await?;
    let elapsed = start.elapsed().as_millis() as u64;

    let choices = response.choices.as_ref().ok_or_else(|| {
        ImagineError::Api {
            code: 500,
            message: "No response from model".to_string(),
        }
    })?;
    let choice = choices.first().ok_or_else(|| {
        ImagineError::Api {
            code: 500,
            message: "Empty choices in response".to_string(),
        }
    })?;
    let message = choice.message.as_ref().ok_or_else(|| {
        ImagineError::Api {
            code: 500,
            message: "No message in response".to_string(),
        }
    })?;

    let text_response = message.content.clone().unwrap_or_default();

    let actual_cost = if let Some(gen_id) = &response.id {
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
