use serde::{Deserialize, Serialize};

// --- Models API Response ---

#[derive(Debug, Clone, Deserialize)]
pub struct ModelsResponse {
    pub data: Vec<RawModel>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct RawModel {
    pub id: String,
    pub canonical_slug: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub created: Option<u64>,
    pub context_length: Option<u64>,
    pub architecture: Option<Architecture>,
    pub pricing: Option<RawPricing>,
    pub top_provider: Option<TopProvider>,
    pub supported_parameters: Option<Vec<String>>,
    pub default_parameters: Option<serde_json::Value>,
    pub knowledge_cutoff: Option<String>,
    pub expiration_date: Option<String>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct Architecture {
    pub tokenizer: Option<String>,
    pub instruct_type: Option<String>,
    pub modality: Option<String>,
    pub input_modalities: Option<Vec<String>>,
    pub output_modalities: Option<Vec<String>>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct RawPricing {
    pub prompt: Option<String>,
    pub completion: Option<String>,
    pub image: Option<String>,
    pub request: Option<String>,
    pub input_cache_read: Option<String>,
    pub input_cache_write: Option<String>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct TopProvider {
    pub context_length: Option<u64>,
    pub max_completion_tokens: Option<u64>,
    pub is_moderated: Option<bool>,
}

// --- Enriched Model (our output format) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageModel {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_slug: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub pricing: ModelPricing,
    pub input_modalities: Vec<String>,
    pub output_modalities: Vec<String>,
    pub supported_parameters: Vec<String>,
    pub supported_aspect_ratios: Vec<String>,
    pub supported_image_sizes: Vec<String>,
    pub context_length: Option<u64>,
    pub max_completion_tokens: Option<u64>,
    pub supports_image_input: bool,
    pub supports_image_output: bool,
    pub created: Option<u64>,
}

/// Model pricing as reported by OpenRouter's `/models` endpoint.
///
/// Note: despite the `_per_mtok` suffix (kept for output compatibility), the
/// token prices are USD **per token**, exactly as OpenRouter reports them.
/// Multiply by 1,000,000 for USD per million tokens. A negative value (OpenRouter
/// uses `-1`) means the price is variable, e.g. for router models.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPricing {
    pub prompt_per_mtok: Option<f64>,
    pub completion_per_mtok: Option<f64>,
    pub image_per_image: Option<f64>,
    pub request_flat: Option<f64>,
}

impl RawModel {
    pub fn to_image_model(&self) -> ImageModel {
        let input_modalities = self
            .architecture
            .as_ref()
            .and_then(|a| a.input_modalities.clone())
            .unwrap_or_default();

        let output_modalities = self
            .architecture
            .as_ref()
            .and_then(|a| a.output_modalities.clone())
            .unwrap_or_default();

        let supports_image_input = input_modalities.iter().any(|m| m == "image");
        let supports_image_output = output_modalities.iter().any(|m| m == "image");

        let pricing = self.pricing.as_ref().map_or_else(
            || ModelPricing {
                prompt_per_mtok: None,
                completion_per_mtok: None,
                image_per_image: None,
                request_flat: None,
            },
            |p| ModelPricing {
                prompt_per_mtok: p.prompt.as_ref().and_then(|s| s.parse().ok()),
                completion_per_mtok: p.completion.as_ref().and_then(|s| s.parse().ok()),
                image_per_image: p.image.as_ref().and_then(|s| s.parse().ok()),
                request_flat: p.request.as_ref().and_then(|s| s.parse().ok()),
            },
        );

        // Determine supported aspect ratios and sizes based on model
        let (aspect_ratios, image_sizes) = derive_supported_options(&self.id);

        ImageModel {
            id: self.id.clone(),
            canonical_slug: self.canonical_slug.clone(),
            name: self.name.clone().unwrap_or_else(|| self.id.clone()),
            description: self.description.clone(),
            pricing,
            input_modalities,
            output_modalities,
            supported_parameters: self.supported_parameters.clone().unwrap_or_default(),
            supported_aspect_ratios: aspect_ratios,
            supported_image_sizes: image_sizes,
            context_length: self.context_length,
            max_completion_tokens: self
                .top_provider
                .as_ref()
                .and_then(|tp| tp.max_completion_tokens),
            supports_image_input,
            supports_image_output,
            created: self.created,
        }
    }
}

fn derive_supported_options(model_id: &str) -> (Vec<String>, Vec<String>) {
    let standard_ratios: Vec<String> = vec![
        "1:1", "16:9", "9:16", "2:3", "3:2", "4:3", "3:4", "21:9", "9:21",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let extended_ratios: Vec<String> = {
        let mut r = standard_ratios.clone();
        r.extend(["1:4", "4:1", "1:8", "8:1"].iter().map(|s| s.to_string()));
        r
    };

    let all_sizes: Vec<String> = vec!["0.5K", "1K", "2K", "4K"]
        .into_iter()
        .map(String::from)
        .collect();

    let standard_sizes: Vec<String> = vec!["1K", "2K", "4K"]
        .into_iter()
        .map(String::from)
        .collect();

    if model_id.contains("gemini-3") {
        (extended_ratios, all_sizes)
    } else if model_id.contains("gemini") {
        (standard_ratios.clone(), all_sizes)
    } else {
        // FLUX, Seedream, Sourceful, GPT-5, etc.
        (standard_ratios, standard_sizes)
    }
}

// --- Model Endpoints (per-provider detail) ---

#[derive(Debug, Clone, Deserialize)]
pub struct EndpointsResponse {
    pub data: EndpointsData,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct EndpointsData {
    pub id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub endpoints: Option<Vec<Endpoint>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Endpoint {
    pub name: Option<String>,
    pub provider_name: Option<String>,
    pub context_length: Option<u64>,
    pub max_completion_tokens: Option<u64>,
    pub pricing: Option<EndpointPricing>,
    pub quantization: Option<String>,
    pub status: Option<u32>,
    pub uptime_last_30m: Option<f64>,
    pub uptime_last_1d: Option<f64>,
    pub latency_last_30m: Option<LatencyStats>,
    pub throughput_last_30m: Option<ThroughputStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointPricing {
    pub prompt: Option<String>,
    pub completion: Option<String>,
    pub image_output: Option<String>,
    pub discount: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyStats {
    pub p50: Option<f64>,
    pub p75: Option<f64>,
    pub p90: Option<f64>,
    pub p99: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThroughputStats {
    pub p50: Option<f64>,
    pub p75: Option<f64>,
    pub p90: Option<f64>,
    pub p99: Option<f64>,
}

// --- Enriched model detail output (for `models info`) ---

#[derive(Debug, Clone, Serialize)]
pub struct ModelDetail {
    // Core identity
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub provider: String,
    pub model_family: String,
    pub model_variant: String,

    // Capabilities
    pub input_modalities: Vec<String>,
    pub output_modalities: Vec<String>,
    pub supports_image_input: bool,
    pub supports_image_output: bool,
    pub supports_editing: bool,
    pub supports_text_output: bool,
    pub supported_parameters: Vec<String>,
    pub supported_aspect_ratios: Vec<String>,
    pub supported_image_sizes: Vec<String>,
    pub context_length: Option<u64>,
    pub max_completion_tokens: Option<u64>,

    // Pricing
    pub pricing: ModelPricing,
    pub image_output_cost: Option<f64>,

    // Strengths derived from description
    pub strengths: Vec<String>,
    pub best_for: Vec<String>,

    // Search keywords for benchmarks/reviews
    pub search_keywords: Vec<String>,

    // Provider endpoints with live performance data
    pub endpoints: Vec<EndpointSummary>,

    pub created: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EndpointSummary {
    pub provider: String,
    pub uptime_24h: Option<f64>,
    pub latency_p50_ms: Option<f64>,
    pub latency_p90_ms: Option<f64>,
    pub throughput_p50_tps: Option<f64>,
    pub image_output_cost: Option<f64>,
}

// --- Chat Completion Request ---

#[derive(Debug, Clone, Serialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<RequestMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modalities: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_config: Option<ImageConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    /// Fallback models, tried in order if `model` fails.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
    /// Provider routing preferences.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<ProviderPreferences>,
    /// Structured output, e.g. `{"type": "json_schema", "json_schema": {...}}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<serde_json::Value>,
}

/// OpenRouter `provider` routing object (subset of fields).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ProviderPreferences {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_fallbacks: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_collection: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
}

impl ProviderPreferences {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RequestMessage {
    pub role: String,
    pub content: MessageContent,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum MessageContent {
    Text(String),
    Parts(Vec<ContentPart>),
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum ContentPart {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "image_url")]
    ImageUrl { image_url: ImageUrlValue },
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageUrlValue {
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_size: Option<String>,
}

// --- Chat Completion Response ---

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ChatCompletionResponse {
    pub id: Option<String>,
    pub choices: Option<Vec<Choice>>,
    pub model: Option<String>,
    pub usage: Option<Usage>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct Choice {
    pub index: Option<u32>,
    pub message: Option<ResponseMessage>,
    pub finish_reason: Option<String>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ResponseMessage {
    pub role: Option<String>,
    pub content: Option<String>,
    pub images: Option<Vec<ImageOutput>>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ImageOutput {
    #[serde(rename = "type")]
    pub output_type: Option<String>,
    pub image_url: Option<ImageUrlValue2>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImageUrlValue2 {
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    /// Billed cost in USD (present when usage accounting is enabled).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
}

// --- Generation Stats ---

#[derive(Debug, Clone, Deserialize)]
pub struct GenerationStatsResponse {
    pub data: Option<GenerationStats>,
}

// Mirrors the API schema; not every field is used.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct GenerationStats {
    pub id: Option<String>,
    pub total_cost: Option<f64>,
    pub model: Option<String>,
    pub provider_name: Option<String>,
    pub tokens_prompt: Option<u64>,
    pub tokens_completion: Option<u64>,
    pub generation_time: Option<f64>,
}

// --- Credits API ---

#[derive(Debug, Clone, Deserialize)]
pub struct CreditsResponse {
    pub data: CreditsData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditsData {
    pub total_credits: f64,
    pub total_usage: f64,
}

// --- Key info (GET /key) ---

#[derive(Debug, Clone, Deserialize)]
pub struct KeyResponse {
    pub data: KeyData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyData {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub limit: Option<f64>,
    #[serde(default)]
    pub limit_remaining: Option<f64>,
    #[serde(default)]
    pub limit_reset: Option<String>,
    #[serde(default)]
    pub usage: Option<f64>,
    #[serde(default)]
    pub usage_daily: Option<f64>,
    #[serde(default)]
    pub usage_weekly: Option<f64>,
    #[serde(default)]
    pub usage_monthly: Option<f64>,
    #[serde(default)]
    pub is_free_tier: Option<bool>,
}

// --- Output types (what we return to the agent) ---

#[derive(Debug, Clone, Serialize)]
pub struct GenerationResult {
    pub status: String,
    pub provider: String,
    pub model: String,
    /// Model that actually served the request (differs from `model` after a fallback).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub served_model: Option<String>,
    /// Upstream provider that served the request, from generation stats.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub served_by: Option<String>,
    pub prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_size_bytes: Option<u64>,
    pub aspect_ratio: String,
    pub image_size: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual_cost_usd: Option<f64>,
    /// Where the cost came from: "generation_stats", "usage" or "local" (free).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_source: Option<String>,
    pub generation_time_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_response: Option<String>,
    pub was_edit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostEstimate {
    pub model_id: String,
    pub aspect_ratio: String,
    pub image_size: String,
    pub estimated_resolution: (u32, u32),
    pub estimated_megapixels: f64,
    pub estimated_cost_usd: f64,
    pub cost_breakdown: CostBreakdown,
    pub pricing_model: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostBreakdown {
    pub input_tokens_estimated: Option<u64>,
    pub input_cost: Option<f64>,
    pub output_cost: Option<f64>,
    pub image_surcharge: Option<f64>,
    /// Flat per-request fee, when the model has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_fee: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub model: String,
    pub prompt: String,
    pub aspect_ratio: String,
    pub image_size: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    pub was_edit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_image: Option<String>,
    pub status: String,
    /// "openrouter" or "ollama"; absent on entries written before providers existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// "generate", "edit" or "analyze"; absent on older entries (generate/edit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

impl HistoryEntry {
    pub fn is_analysis(&self) -> bool {
        self.kind.as_deref() == Some("analyze")
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DescribeResult {
    pub status: String,
    pub provider: String,
    pub model: String,
    pub input_image: String,
    pub prompt: String,
    pub response: String,
    /// Parsed JSON when a schema or fields were requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structured: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual_cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_source: Option<String>,
    pub generation_time_ms: u64,
}
