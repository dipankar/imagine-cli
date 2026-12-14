//! Ollama: local vision models via `/api/chat`, discovered with `/api/tags`
//! and `/api/show` capabilities. Ollama's API takes images as input only, so
//! image generation and editing are reported as unsupported. Cost is zero.

use super::{
    elide_inline_images, AnalyzeOutcome, AnalyzeRequest, ImageOutcome, ImageRequest, ModelKind,
    Provider, ProviderKind,
};
use crate::api::client::BilledCost;
use crate::api::image;
use crate::api::types::{CostEstimate, ImageModel, ModelPricing, Usage};
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use serde::Deserialize;
use std::time::Duration;

pub const DEFAULT_HOST: &str = "http://localhost:11434";

pub struct OllamaProvider {
    client: reqwest::Client,
    base_url: String,
}

#[derive(Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<TagModel>,
}

#[derive(Deserialize)]
struct TagModel {
    name: String,
    #[serde(default)]
    details: Option<TagDetails>,
}

#[derive(Deserialize, Default, Clone)]
struct TagDetails {
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    parameter_size: Option<String>,
}

#[derive(Deserialize)]
struct ShowResponse {
    #[serde(default)]
    capabilities: Vec<String>,
}

#[derive(Deserialize)]
struct ChatResponse {
    #[serde(default)]
    model: Option<String>,
    message: ChatMessage,
    #[serde(default)]
    prompt_eval_count: Option<u64>,
    #[serde(default)]
    eval_count: Option<u64>,
}

#[derive(Deserialize)]
struct ChatMessage {
    #[serde(default)]
    content: String,
}

/// Accepts `OLLAMA_HOST` forms such as `localhost`, `127.0.0.1:11434`,
/// `0.0.0.0` or `http://host:port`.
pub fn normalize_host(host: &str) -> String {
    let host = host.trim().trim_end_matches('/');
    let (scheme, rest) = match host.split_once("://") {
        Some((s, r)) => (s.to_string(), r.to_string()),
        None => ("http".to_string(), host.to_string()),
    };
    // 0.0.0.0 is a bind address; connect to loopback instead.
    let rest = rest.replacen("0.0.0.0", "127.0.0.1", 1);
    let has_port = rest
        .rsplit_once(':')
        .is_some_and(|(_, p)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if has_port || scheme == "https" {
        format!("{scheme}://{rest}")
    } else {
        format!("{scheme}://{rest}:11434")
    }
}

impl OllamaProvider {
    /// Host: `OLLAMA_HOST` > config `ollama.host` > http://localhost:11434.
    pub fn from_config(config: &Config) -> Result<Self> {
        let host = std::env::var("OLLAMA_HOST")
            .ok()
            .filter(|h| !h.trim().is_empty())
            .or_else(|| config.ollama.host.clone())
            .unwrap_or_else(|| DEFAULT_HOST.to_string());
        Self::new(&host)
    }

    pub fn new(host: &str) -> Result<Self> {
        let timeout = std::env::var("IMAGINE_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(300);
        let client = reqwest::Client::builder()
            .user_agent(concat!("imagine-cli/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(5))
            // Local models can be slow to load on first use.
            .timeout(Duration::from_secs(timeout))
            .build()?;
        Ok(Self {
            client,
            base_url: normalize_host(host),
        })
    }

    fn map_send_error(&self, e: reqwest::Error) -> ImagineError {
        if e.is_connect() {
            ImagineError::ProviderUnavailable(format!(
                "Ollama is not reachable at {} ({e})",
                self.base_url
            ))
        } else {
            e.into()
        }
    }

    async fn request<T: serde::de::DeserializeOwned>(
        &self,
        req: reqwest::RequestBuilder,
        model: Option<&str>,
    ) -> Result<T> {
        let resp = req.send().await.map_err(|e| self.map_send_error(e))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let message = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_string))
                .unwrap_or(body);
            if status.as_u16() == 404 {
                if let Some(model) = model {
                    return Err(ImagineError::ModelNotFound(format!(
                        "{model} (not installed in Ollama; run `ollama pull {model}`)"
                    )));
                }
            }
            return Err(ImagineError::Api {
                code: status.as_u16(),
                message,
            });
        }
        Ok(resp.json().await?)
    }

    async fn capabilities(&self, model: &str) -> Result<Vec<String>> {
        let req = self
            .client
            .post(format!("{}/api/show", self.base_url))
            .json(&serde_json::json!({"model": model}));
        let show: ShowResponse = self.request(req, Some(model)).await?;
        Ok(show.capabilities)
    }

    fn chat_body(&self, req: &AnalyzeRequest) -> Result<serde_json::Value> {
        let mut body = serde_json::json!({
            "model": req.model,
            "messages": [{
                "role": "user",
                "content": req.prompt,
                "images": [image::encode_image_raw_base64(&req.image)?],
            }],
            "stream": false,
        });
        if let Some(schema) = &req.schema {
            body["format"] = schema.clone();
        }
        Ok(body)
    }

    fn unsupported_generation() -> ImagineError {
        ImagineError::Unsupported(
            "Image generation and editing are not supported by the ollama provider: \
             Ollama's API accepts images as input only. Use --provider openrouter."
                .to_string(),
        )
    }
}

impl Provider for OllamaProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Ollama
    }

    async fn list_models(
        &self,
        _config: &Config,
        kind: ModelKind,
        _refresh: bool,
    ) -> Result<Vec<ImageModel>> {
        let req = self.client.get(format!("{}/api/tags", self.base_url));
        let tags: TagsResponse = self.request(req, None).await?;
        let mut models = Vec::new();
        for tag in tags.models {
            let caps = self.capabilities(&tag.name).await?;
            let vision = caps.iter().any(|c| c == "vision");
            let wanted = match kind {
                // No documented Ollama capability produces images.
                ModelKind::Image => false,
                ModelKind::Vision => vision,
                ModelKind::All => true,
            };
            if !wanted {
                continue;
            }
            let details = tag.details.clone().unwrap_or_default();
            let description = match (details.family, details.parameter_size) {
                (Some(f), Some(p)) => Some(format!("{f} {p} (local, Ollama)")),
                (Some(f), None) => Some(format!("{f} (local, Ollama)")),
                _ => Some("Local model (Ollama)".to_string()),
            };
            let mut input_modalities = vec!["text".to_string()];
            if vision {
                input_modalities.push("image".to_string());
            }
            models.push(ImageModel {
                id: tag.name.clone(),
                canonical_slug: None,
                name: tag.name,
                description,
                pricing: ModelPricing {
                    prompt_per_mtok: Some(0.0),
                    completion_per_mtok: Some(0.0),
                    image_per_image: None,
                    request_flat: Some(0.0),
                },
                input_modalities,
                output_modalities: vec!["text".to_string()],
                supported_parameters: caps,
                supported_aspect_ratios: vec![],
                supported_image_sizes: vec![],
                context_length: None,
                max_completion_tokens: None,
                supports_image_input: vision,
                supports_image_output: false,
                created: None,
            });
        }
        Ok(models)
    }

    async fn generate(&self, _req: &ImageRequest) -> Result<ImageOutcome> {
        Err(Self::unsupported_generation())
    }

    async fn analyze(&self, req: &AnalyzeRequest) -> Result<AnalyzeOutcome> {
        let caps = self.capabilities(&req.model).await?;
        if !caps.iter().any(|c| c == "vision") {
            return Err(ImagineError::InvalidArgument(format!(
                "Ollama model '{}' has no vision capability (capabilities: {}). \
                 Pull a vision model, e.g. `ollama pull qwen2.5vl`.",
                req.model,
                caps.join(", ")
            )));
        }
        let http = self
            .client
            .post(format!("{}/api/chat", self.base_url))
            .json(&self.chat_body(req)?);
        let resp: ChatResponse = self.request(http, Some(&req.model)).await?;
        let usage = Usage {
            prompt_tokens: resp.prompt_eval_count,
            completion_tokens: resp.eval_count,
            total_tokens: match (resp.prompt_eval_count, resp.eval_count) {
                (Some(p), Some(e)) => Some(p + e),
                _ => None,
            },
            cost: Some(0.0),
        };
        Ok(AnalyzeOutcome {
            text: resp.message.content,
            generation_id: None,
            served_model: resp.model,
            usage: Some(usage),
            cost: BilledCost {
                cost_usd: Some(0.0),
                source: Some("local"),
                served_by: Some("ollama".to_string()),
            },
        })
    }

    async fn estimate_cost(
        &self,
        _config: &Config,
        _model_id: &str,
        _aspect_ratio: &str,
        _image_size: &str,
        _prompt_chars: usize,
    ) -> Result<CostEstimate> {
        Err(Self::unsupported_generation())
    }

    async fn default_vision_model(&self, config: &Config) -> Result<String> {
        if let Some(m) = &config.ollama.vlm_model {
            return Ok(m.clone());
        }
        self.list_models(config, ModelKind::Vision, false)
            .await?
            .into_iter()
            .next()
            .map(|m| m.id)
            .ok_or_else(|| {
                ImagineError::InvalidArgument(
                    "No vision-capable Ollama model installed. Pull one, e.g. \
                     `ollama pull qwen2.5vl`, or pass --model."
                        .to_string(),
                )
            })
    }

    async fn account(&self) -> Result<serde_json::Value> {
        let req = self.client.get(format!("{}/api/version", self.base_url));
        let version: serde_json::Value = self.request(req, None).await?;
        Ok(serde_json::json!({
            "provider": "ollama",
            "host": self.base_url,
            "reachable": true,
            "version": version.get("version"),
            "billed": false,
        }))
    }

    fn preview_generate(&self, _req: &ImageRequest) -> Result<serde_json::Value> {
        Err(Self::unsupported_generation())
    }

    fn preview_analyze(&self, req: &AnalyzeRequest) -> Result<serde_json::Value> {
        let mut body = self.chat_body(req)?;
        elide_inline_images(&mut body);
        Ok(serde_json::json!({
            "method": "POST",
            "url": format!("{}/api/chat", self.base_url),
            "body": body,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::Routing;
    use wiremock::matchers::{body_partial_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    async fn mock_catalogue(server: &MockServer) {
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"models": [
                    {"name": "llama3.2:latest", "model": "llama3.2:latest",
                     "details": {"family": "llama", "parameter_size": "3.2B"}},
                    {"name": "qwen2.5vl:7b", "model": "qwen2.5vl:7b",
                     "details": {"family": "qwen25vl", "parameter_size": "8.3B"}}
                ]})),
            )
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/show"))
            .and(body_partial_json(
                serde_json::json!({"model": "llama3.2:latest"}),
            ))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"capabilities": ["completion", "tools"]})),
            )
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/show"))
            .and(body_partial_json(
                serde_json::json!({"model": "qwen2.5vl:7b"}),
            ))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"capabilities": ["completion", "vision"]})),
            )
            .mount(server)
            .await;
    }

    fn image(dir: &tempfile::TempDir) -> std::path::PathBuf {
        let p = dir.path().join("cat.png");
        std::fs::write(&p, b"hi").unwrap();
        p
    }

    #[test]
    fn host_normalisation() {
        assert_eq!(normalize_host("localhost"), "http://localhost:11434");
        assert_eq!(normalize_host("0.0.0.0"), "http://127.0.0.1:11434");
        assert_eq!(normalize_host("10.0.0.5:8080"), "http://10.0.0.5:8080");
        assert_eq!(normalize_host("http://box:11434/"), "http://box:11434");
        assert_eq!(
            normalize_host("https://ollama.example.com"),
            "https://ollama.example.com"
        );
    }

    #[tokio::test]
    async fn lists_only_vision_models_by_capability() {
        let server = MockServer::start().await;
        mock_catalogue(&server).await;
        let p = OllamaProvider::new(&server.uri()).unwrap();
        let cfg = Config::default();
        let vision = p.list_models(&cfg, ModelKind::Vision, false).await.unwrap();
        assert_eq!(vision.len(), 1);
        assert_eq!(vision[0].id, "qwen2.5vl:7b");
        assert!(vision[0].supports_image_input && !vision[0].supports_image_output);
        assert_eq!(vision[0].pricing.prompt_per_mtok, Some(0.0));
        assert!(p
            .list_models(&cfg, ModelKind::Image, false)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            p.list_models(&cfg, ModelKind::All, false)
                .await
                .unwrap()
                .len(),
            2
        );
        assert_eq!(p.default_vision_model(&cfg).await.unwrap(), "qwen2.5vl:7b");
    }

    #[tokio::test]
    async fn analyze_sends_base64_images_and_schema_format() {
        let server = MockServer::start().await;
        mock_catalogue(&server).await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_partial_json(serde_json::json!({
                "model": "qwen2.5vl:7b",
                "stream": false,
                "messages": [{"role": "user", "content": "what?", "images": ["aGk="]}],
                "format": {"type": "object"}
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "qwen2.5vl:7b", "created_at": "2026-01-01T00:00:00Z",
                "message": {"role": "assistant", "content": "{\"subject\":\"cat\"}"},
                "done": true, "prompt_eval_count": 600, "eval_count": 12
            })))
            .expect(1)
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let p = OllamaProvider::new(&server.uri()).unwrap();
        let out = p
            .analyze(&AnalyzeRequest {
                model: "qwen2.5vl:7b".into(),
                prompt: "what?".into(),
                image: image(&dir),
                schema: Some(serde_json::json!({"type": "object"})),
                routing: Routing::default(),
            })
            .await
            .unwrap();
        assert_eq!(out.text, "{\"subject\":\"cat\"}");
        assert_eq!(out.cost.cost_usd, Some(0.0));
        assert_eq!(out.cost.source, Some("local"));
        assert_eq!(out.usage.unwrap().total_tokens, Some(612));
    }

    #[tokio::test]
    async fn analyze_rejects_models_without_vision() {
        let server = MockServer::start().await;
        mock_catalogue(&server).await;
        let dir = tempfile::tempdir().unwrap();
        let err = OllamaProvider::new(&server.uri())
            .unwrap()
            .analyze(&AnalyzeRequest {
                model: "llama3.2:latest".into(),
                prompt: "x".into(),
                image: image(&dir),
                schema: None,
                routing: Routing::default(),
            })
            .await
            .err()
            .unwrap();
        assert_eq!(err.code(), "INVALID_ARGUMENT");
    }

    #[tokio::test]
    async fn missing_model_is_model_not_found() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/show"))
            .respond_with(
                ResponseTemplate::new(404)
                    .set_body_json(serde_json::json!({"error": "model 'nope' not found"})),
            )
            .mount(&server)
            .await;
        let p = OllamaProvider::new(&server.uri()).unwrap();
        let err = p.capabilities("nope").await.unwrap_err();
        assert_eq!(err.code(), "MODEL_NOT_FOUND");
        assert!(err.to_string().contains("ollama pull nope"));
    }

    #[tokio::test]
    async fn ollama_down_is_provider_unavailable() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let p = OllamaProvider::new(&format!("127.0.0.1:{port}")).unwrap();
        let err = p
            .list_models(&Config::default(), ModelKind::Vision, false)
            .await
            .unwrap_err();
        assert_eq!((err.code(), err.exit_code()), ("PROVIDER_UNAVAILABLE", 6));
        assert!(err.hint().unwrap().contains("ollama serve"));
    }

    #[tokio::test]
    async fn generation_is_unsupported() {
        let p = OllamaProvider::new("localhost").unwrap();
        let req = ImageRequest {
            model: "x".into(),
            prompt: "x".into(),
            aspect_ratio: "1:1".into(),
            image_size: "1K".into(),
            seed: None,
            input: None,
            routing: Routing::default(),
        };
        let err = p.generate(&req).await.err().unwrap();
        assert_eq!(
            (err.code(), err.exit_code()),
            ("UNSUPPORTED_BY_PROVIDER", 4)
        );
        assert!(p.preview_generate(&req).is_err());
    }
}
