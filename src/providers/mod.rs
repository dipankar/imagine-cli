//! Image providers. `openrouter` is the hosted catalogue (generation, editing,
//! vision, billing); `ollama` runs vision models locally (analysis only: its
//! API has no image-generation endpoint).

pub mod ollama;
pub mod openrouter;

use crate::api::client::BilledCost;
use crate::api::types::{CostEstimate, ImageModel, ProviderPreferences, Usage};
use crate::config::Config;
use crate::errors::{ImagineError, Result};
use std::path::PathBuf;

pub use ollama::OllamaProvider;
pub use openrouter::OpenRouterProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ProviderKind {
    Openrouter,
    Ollama,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderKind::Openrouter => "openrouter",
            ProviderKind::Ollama => "ollama",
        }
    }

    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "openrouter" => Ok(ProviderKind::Openrouter),
            "ollama" => Ok(ProviderKind::Ollama),
            other => Err(ImagineError::InvalidArgument(format!(
                "Unknown provider '{other}'; expected openrouter or ollama"
            ))),
        }
    }

    /// `--provider` / `IMAGINE_PROVIDER` (merged by clap) > config > openrouter.
    pub fn resolve(flag: Option<Self>, config: &Config) -> Result<Self> {
        match (flag, config.defaults.provider.as_deref()) {
            (Some(kind), _) => Ok(kind),
            (None, Some(name)) => Self::parse(name),
            (None, None) => Ok(ProviderKind::Openrouter),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKind {
    /// Models that output images (generation/editing).
    Image,
    /// Models that take image input and output text (analysis).
    Vision,
    All,
}

impl ModelKind {
    pub fn parse(value: &str) -> Self {
        match value {
            "vlm" | "vision" => ModelKind::Vision,
            "all" => ModelKind::All,
            _ => ModelKind::Image,
        }
    }
}

/// OpenRouter routing: fallback models plus provider preferences.
#[derive(Debug, Clone, Default)]
pub struct Routing {
    pub fallback_models: Vec<String>,
    pub preferences: ProviderPreferences,
}

pub struct ImageRequest {
    pub model: String,
    pub prompt: String,
    pub aspect_ratio: String,
    pub image_size: String,
    pub seed: Option<i64>,
    /// Source image for edits.
    pub input: Option<PathBuf>,
    pub routing: Routing,
}

pub struct ImageOutcome {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub text: Option<String>,
    pub generation_id: Option<String>,
    pub served_model: Option<String>,
    pub usage: Option<Usage>,
    pub cost: BilledCost,
}

pub struct AnalyzeRequest {
    pub model: String,
    pub prompt: String,
    pub image: PathBuf,
    /// JSON Schema for structured output.
    pub schema: Option<serde_json::Value>,
    pub routing: Routing,
}

pub struct AnalyzeOutcome {
    pub text: String,
    pub generation_id: Option<String>,
    pub served_model: Option<String>,
    pub usage: Option<Usage>,
    pub cost: BilledCost,
}

/// What every provider offers. Unsupported operations return
/// `ImagineError::Unsupported` (exit 4) rather than pretending.
#[allow(async_fn_in_trait)] // used only via static dispatch in this crate
pub trait Provider {
    fn kind(&self) -> ProviderKind;
    async fn list_models(
        &self,
        config: &Config,
        kind: ModelKind,
        refresh: bool,
    ) -> Result<Vec<ImageModel>>;
    async fn generate(&self, req: &ImageRequest) -> Result<ImageOutcome>;
    async fn analyze(&self, req: &AnalyzeRequest) -> Result<AnalyzeOutcome>;
    async fn estimate_cost(
        &self,
        config: &Config,
        model_id: &str,
        aspect_ratio: &str,
        image_size: &str,
        prompt_chars: usize,
    ) -> Result<CostEstimate>;
    /// Model used by `describe` when none is given.
    async fn default_vision_model(&self, config: &Config) -> Result<String>;
    /// Credits / limits (OpenRouter) or reachability (Ollama).
    async fn account(&self) -> Result<serde_json::Value>;
    /// The HTTP request `generate` would send, for `--dry-run`.
    fn preview_generate(&self, req: &ImageRequest) -> Result<serde_json::Value>;
    /// The HTTP request `analyze` would send, for `--dry-run`.
    fn preview_analyze(&self, req: &AnalyzeRequest) -> Result<serde_json::Value>;
}

pub enum AnyProvider {
    OpenRouter(OpenRouterProvider),
    Ollama(OllamaProvider),
}

impl AnyProvider {
    /// Builds the selected provider. OpenRouter needs an API key unless
    /// `allow_missing_key` (dry runs never send a billed request).
    pub fn build(kind: ProviderKind, config: &Config, allow_missing_key: bool) -> Result<Self> {
        Ok(match kind {
            ProviderKind::Openrouter => {
                let key = match config.api_key() {
                    Ok(k) => k,
                    Err(_) if allow_missing_key => "",
                    Err(e) => return Err(e),
                };
                AnyProvider::OpenRouter(OpenRouterProvider::new(key)?)
            }
            ProviderKind::Ollama => AnyProvider::Ollama(OllamaProvider::from_config(config)?),
        })
    }

    pub fn openrouter(&self) -> Option<&OpenRouterProvider> {
        match self {
            AnyProvider::OpenRouter(p) => Some(p),
            AnyProvider::Ollama(_) => None,
        }
    }
}

macro_rules! dispatch {
    ($self:ident, $p:ident => $e:expr) => {
        match $self {
            AnyProvider::OpenRouter($p) => $e,
            AnyProvider::Ollama($p) => $e,
        }
    };
}

impl Provider for AnyProvider {
    fn kind(&self) -> ProviderKind {
        dispatch!(self, p => p.kind())
    }
    async fn list_models(
        &self,
        config: &Config,
        kind: ModelKind,
        refresh: bool,
    ) -> Result<Vec<ImageModel>> {
        dispatch!(self, p => p.list_models(config, kind, refresh).await)
    }
    async fn generate(&self, req: &ImageRequest) -> Result<ImageOutcome> {
        dispatch!(self, p => p.generate(req).await)
    }
    async fn analyze(&self, req: &AnalyzeRequest) -> Result<AnalyzeOutcome> {
        dispatch!(self, p => p.analyze(req).await)
    }
    async fn estimate_cost(
        &self,
        config: &Config,
        model_id: &str,
        aspect_ratio: &str,
        image_size: &str,
        prompt_chars: usize,
    ) -> Result<CostEstimate> {
        dispatch!(self, p => p.estimate_cost(config, model_id, aspect_ratio, image_size, prompt_chars).await)
    }
    async fn default_vision_model(&self, config: &Config) -> Result<String> {
        dispatch!(self, p => p.default_vision_model(config).await)
    }
    async fn account(&self) -> Result<serde_json::Value> {
        dispatch!(self, p => p.account().await)
    }
    fn preview_generate(&self, req: &ImageRequest) -> Result<serde_json::Value> {
        dispatch!(self, p => p.preview_generate(req))
    }
    fn preview_analyze(&self, req: &AnalyzeRequest) -> Result<serde_json::Value> {
        dispatch!(self, p => p.preview_analyze(req))
    }
}

/// Replaces long inline `data:` URLs and base64 blobs in a request preview.
pub fn elide_inline_images(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::String(s)
            if s.len() > 256
                && (s.starts_with("data:")
                    || s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))) =>
        {
            let head: String = s.chars().take(40).collect();
            *s = format!("{head}...<{} bytes elided>", s.len());
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(elide_inline_images),
        serde_json::Value::Object(o) => o.values_mut().for_each(elide_inline_images),
        _ => {}
    }
}

/// JSON Schema for `describe --fields a,b,c`: an object of required strings.
pub fn schema_for_fields(fields: &[String]) -> serde_json::Value {
    let props: serde_json::Map<String, serde_json::Value> = fields
        .iter()
        .map(|f| (f.clone(), serde_json::json!({"type": "string"})))
        .collect();
    serde_json::json!({
        "type": "object",
        "properties": props,
        "required": fields,
        "additionalProperties": false
    })
}

/// Parses a model's structured-output reply, tolerating a ```json fence.
pub fn parse_structured(text: &str) -> Option<serde_json::Value> {
    let t = text.trim();
    let t = t
        .strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .map(|rest| rest.trim_end().trim_end_matches("```").trim())
        .unwrap_or(t);
    serde_json::from_str(t).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_resolution_order() {
        let mut cfg = Config::default();
        assert_eq!(
            ProviderKind::resolve(None, &cfg).unwrap(),
            ProviderKind::Openrouter
        );
        cfg.defaults.provider = Some("ollama".into());
        assert_eq!(
            ProviderKind::resolve(None, &cfg).unwrap(),
            ProviderKind::Ollama
        );
        assert_eq!(
            ProviderKind::resolve(Some(ProviderKind::Openrouter), &cfg).unwrap(),
            ProviderKind::Openrouter
        );
        cfg.defaults.provider = Some("dalle".into());
        assert_eq!(
            ProviderKind::resolve(None, &cfg).unwrap_err().exit_code(),
            4
        );
    }

    #[test]
    fn fields_schema_is_strict_object() {
        let s = schema_for_fields(&["subject".into(), "mood".into()]);
        assert_eq!(s["required"], serde_json::json!(["subject", "mood"]));
        assert_eq!(s["properties"]["mood"]["type"], "string");
        assert_eq!(s["additionalProperties"], false);
    }

    #[test]
    fn structured_reply_parsing() {
        assert_eq!(
            parse_structured("```json\n{\"a\": 1}\n```").unwrap()["a"],
            1
        );
        assert_eq!(parse_structured(" {\"a\": 2} ").unwrap()["a"], 2);
        assert!(parse_structured("not json").is_none());
    }

    #[test]
    fn previews_elide_base64() {
        let mut v = serde_json::json!({"images": ["A".repeat(1000)], "prompt": "short"});
        elide_inline_images(&mut v);
        assert!(v["images"][0].as_str().unwrap().contains("elided"));
        assert_eq!(v["prompt"], "short");
    }
}
