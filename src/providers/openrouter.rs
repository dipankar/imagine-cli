//! OpenRouter: live catalogue, image generation/editing via chat completions,
//! vision analysis (with structured outputs), routing, and billed cost.

use super::{
    elide_inline_images, AnalyzeOutcome, AnalyzeRequest, ImageOutcome, ImageRequest, ModelKind,
    Provider, ProviderKind, Routing,
};
use crate::api::client::{download_image, OpenRouterClient};
use crate::api::image;
use crate::api::types::*;
use crate::config::Config;
use crate::errors::{ImagineError, Result};

pub const DEFAULT_VLM_MODEL: &str = "google/gemini-2.5-flash";

pub struct OpenRouterProvider {
    pub client: OpenRouterClient,
}

impl OpenRouterProvider {
    pub fn new(api_key: &str) -> Result<Self> {
        Ok(Self {
            client: OpenRouterClient::new(api_key)?,
        })
    }

    pub fn image_request_body(&self, req: &ImageRequest) -> Result<ChatCompletionRequest> {
        let content = match &req.input {
            Some(path) => MessageContent::Parts(vec![
                ContentPart::ImageUrl {
                    image_url: ImageUrlValue {
                        url: image::encode_image_to_base64(path)?,
                    },
                },
                ContentPart::Text {
                    text: req.prompt.clone(),
                },
            ]),
            None => MessageContent::Text(req.prompt.clone()),
        };
        let mut body = base_request(&req.model, content, &req.routing);
        body.modalities = Some(determine_modalities(&req.model));
        body.image_config = Some(ImageConfig {
            aspect_ratio: Some(req.aspect_ratio.clone()),
            image_size: Some(req.image_size.clone()),
        });
        body.seed = req.seed;
        Ok(body)
    }

    pub fn analyze_request_body(&self, req: &AnalyzeRequest) -> Result<ChatCompletionRequest> {
        let content = MessageContent::Parts(vec![
            ContentPart::ImageUrl {
                image_url: ImageUrlValue {
                    url: image::encode_image_to_base64(&req.image)?,
                },
            },
            ContentPart::Text {
                text: req.prompt.clone(),
            },
        ]);
        let mut body = base_request(&req.model, content, &req.routing);
        body.response_format = req.schema.as_ref().map(|schema| {
            serde_json::json!({
                "type": "json_schema",
                "json_schema": {"name": "image_analysis", "strict": true, "schema": schema}
            })
        });
        Ok(body)
    }

    fn preview(&self, body: &ChatCompletionRequest) -> serde_json::Value {
        let mut body = serde_json::to_value(body).unwrap_or_default();
        elide_inline_images(&mut body);
        serde_json::json!({
            "method": "POST",
            "url": format!("{}/chat/completions", self.client.base_url()),
            "body": body,
        })
    }
}

fn base_request(model: &str, content: MessageContent, routing: &Routing) -> ChatCompletionRequest {
    ChatCompletionRequest {
        model: model.to_string(),
        messages: vec![RequestMessage {
            role: "user".to_string(),
            content,
        }],
        modalities: None,
        image_config: None,
        stream: None,
        seed: None,
        models: (!routing.fallback_models.is_empty()).then(|| {
            // `model` is tried first, then `models` in order.
            routing.fallback_models.clone()
        }),
        provider: (!routing.preferences.is_empty()).then(|| routing.preferences.clone()),
        response_format: None,
    }
}

/// Gemini and GPT-5 image models return text alongside the image; the
/// others are image-only.
pub fn determine_modalities(model_id: &str) -> Vec<String> {
    if model_id.contains("gemini") || model_id.contains("gpt-5") {
        vec!["image".to_string(), "text".to_string()]
    } else {
        vec!["image".to_string()]
    }
}

impl Provider for OpenRouterProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Openrouter
    }

    async fn list_models(
        &self,
        config: &Config,
        kind: ModelKind,
        refresh: bool,
    ) -> Result<Vec<ImageModel>> {
        crate::commands::models::catalogue(&self.client, config, kind, refresh).await
    }

    async fn generate(&self, req: &ImageRequest) -> Result<ImageOutcome> {
        let body = self.image_request_body(req)?;
        let response = self.client.chat_completion(&body).await?;
        let (url, text) = image::extract_image(&response)?;
        let (bytes, extension) = if url.starts_with("http://") || url.starts_with("https://") {
            let bytes = download_image(&url).await?;
            let ext = image::extension_for_bytes(&bytes);
            (bytes, ext)
        } else {
            (
                image::decode_base64_image(&url)?,
                image::extension_for_data_url(&url),
            )
        };
        let cost = self.client.billed_cost(&response).await;
        Ok(ImageOutcome {
            bytes,
            extension,
            text,
            generation_id: response.id.clone(),
            served_model: response.model.clone(),
            usage: response.usage.clone(),
            cost,
        })
    }

    async fn analyze(&self, req: &AnalyzeRequest) -> Result<AnalyzeOutcome> {
        let body = self.analyze_request_body(req)?;
        let response = self.client.chat_completion(&body).await?;
        let text = response
            .choices
            .as_ref()
            .and_then(|c| c.first())
            .and_then(|c| c.message.as_ref())
            .and_then(|m| m.content.clone())
            .ok_or_else(|| ImagineError::Api {
                code: 502,
                message: "Model returned no message content".to_string(),
            })?;
        let cost = self.client.billed_cost(&response).await;
        Ok(AnalyzeOutcome {
            text,
            generation_id: response.id.clone(),
            served_model: response.model.clone(),
            usage: response.usage.clone(),
            cost,
        })
    }

    async fn estimate_cost(
        &self,
        config: &Config,
        model_id: &str,
        aspect_ratio: &str,
        image_size: &str,
        prompt_chars: usize,
    ) -> Result<CostEstimate> {
        let models = self.list_models(config, ModelKind::Image, false).await?;
        let model = models
            .iter()
            .find(|m| m.id == model_id)
            .ok_or_else(|| ImagineError::ModelNotFound(model_id.to_string()))?;
        crate::commands::cost::compute_cost_estimate(model, aspect_ratio, image_size, prompt_chars)
    }

    async fn default_vision_model(&self, config: &Config) -> Result<String> {
        Ok(config
            .defaults
            .vlm_model
            .clone()
            .unwrap_or_else(|| DEFAULT_VLM_MODEL.to_string()))
    }

    async fn account(&self) -> Result<serde_json::Value> {
        let key = self.client.get_key().await?.data;
        // /credits may be restricted for some key types; report what we can.
        let credits = self.client.get_credits().await.ok().map(|c| c.data);
        Ok(serde_json::json!({
            "provider": "openrouter",
            "key_label": key.label,
            "is_free_tier": key.is_free_tier,
            "limit_usd": key.limit,
            "limit_remaining_usd": key.limit_remaining,
            "limit_reset": key.limit_reset,
            "usage_usd": key.usage,
            "usage_daily_usd": key.usage_daily,
            "usage_weekly_usd": key.usage_weekly,
            "usage_monthly_usd": key.usage_monthly,
            "total_credits_usd": credits.as_ref().map(|c| c.total_credits),
            "total_usage_usd": credits.as_ref().map(|c| c.total_usage),
            "credits_remaining_usd": credits.as_ref().map(|c| c.total_credits - c.total_usage),
        }))
    }

    fn preview_generate(&self, req: &ImageRequest) -> Result<serde_json::Value> {
        Ok(self.preview(&self.image_request_body(req)?))
    }

    fn preview_analyze(&self, req: &AnalyzeRequest) -> Result<serde_json::Value> {
        Ok(self.preview(&self.analyze_request_body(req)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::client::RetryPolicy;
    use std::time::Duration;
    use wiremock::matchers::{body_partial_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn provider(server: &MockServer) -> OpenRouterProvider {
        OpenRouterProvider {
            client: OpenRouterClient::with_options(
                "sk-test",
                &server.uri(),
                Duration::from_secs(5),
                RetryPolicy {
                    max_retries: 0,
                    base_delay: Duration::from_millis(1),
                },
            )
            .unwrap(),
        }
    }

    fn routing() -> Routing {
        Routing {
            fallback_models: vec!["black-forest-labs/flux.2-pro".into()],
            preferences: ProviderPreferences {
                order: Some(vec!["google-ai-studio".into()]),
                allow_fallbacks: Some(false),
                data_collection: Some("deny".into()),
                sort: Some("price".into()),
            },
        }
    }

    fn image_req() -> ImageRequest {
        ImageRequest {
            model: "google/gemini-2.5-flash-image".into(),
            prompt: "a fox".into(),
            aspect_ratio: "16:9".into(),
            image_size: "2K".into(),
            seed: Some(1),
            input: None,
            routing: routing(),
        }
    }

    #[tokio::test]
    async fn preview_contains_routing_and_image_config() {
        let server = MockServer::start().await;
        let v = provider(&server).preview_generate(&image_req()).unwrap();
        let body = &v["body"];
        assert_eq!(body["modalities"], serde_json::json!(["image", "text"]));
        assert_eq!(body["image_config"]["aspect_ratio"], "16:9");
        assert_eq!(body["image_config"]["image_size"], "2K");
        assert_eq!(
            body["models"],
            serde_json::json!(["black-forest-labs/flux.2-pro"])
        );
        assert_eq!(
            body["provider"]["order"],
            serde_json::json!(["google-ai-studio"])
        );
        assert_eq!(body["provider"]["allow_fallbacks"], false);
        assert_eq!(body["provider"]["data_collection"], "deny");
        assert_eq!(body["provider"]["sort"], "price");
        assert!(body.get("usage").is_none());
    }

    #[tokio::test]
    async fn empty_routing_is_omitted() {
        let server = MockServer::start().await;
        let mut req = image_req();
        req.routing = Routing::default();
        let body = &provider(&server).preview_generate(&req).unwrap()["body"];
        assert!(body.get("models").is_none() && body.get("provider").is_none());
    }

    #[tokio::test]
    async fn generate_records_served_model_and_billed_cost() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .and(body_partial_json(
                serde_json::json!({"provider": {"data_collection": "deny"}}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "gen-9", "model": "black-forest-labs/flux.2-pro",
                "choices": [{"message": {"images": [{"type": "image_url",
                    "image_url": {"url": "data:image/jpeg;base64,/9j/4AAQ"}}]}}],
                "usage": {"cost": 0.05}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/generation"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {"id": "gen-9", "total_cost": 0.0525, "provider_name": "Black Forest Labs"}
            })))
            .mount(&server)
            .await;
        let out = provider(&server).generate(&image_req()).await.unwrap();
        assert_eq!(out.extension, "jpg");
        assert_eq!(
            out.served_model.as_deref(),
            Some("black-forest-labs/flux.2-pro")
        );
        assert_eq!(out.cost.cost_usd, Some(0.0525));
        assert_eq!(out.cost.served_by.as_deref(), Some("Black Forest Labs"));
    }

    #[tokio::test]
    async fn analyze_sends_json_schema_response_format() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .and(body_partial_json(serde_json::json!({
                "response_format": {"type": "json_schema",
                    "json_schema": {"name": "image_analysis", "strict": true}}
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "gen-a", "choices": [{"message": {"content": "{\"subject\": \"fox\"}"}}],
                "usage": {"cost": 0.0001}
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/generation"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("a.png");
        std::fs::write(&img, b"png").unwrap();
        let req = AnalyzeRequest {
            model: "google/gemini-2.5-flash".into(),
            prompt: "what".into(),
            image: img,
            schema: Some(crate::providers::schema_for_fields(&["subject".into()])),
            routing: Routing::default(),
        };
        let out = provider(&server).analyze(&req).await.unwrap();
        assert_eq!(out.text, "{\"subject\": \"fox\"}");
        assert_eq!(out.cost.source, Some("usage"));
    }
}
