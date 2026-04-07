use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelsListParams {
    /// Model type: "image" (default), "vlm", or "all"
    pub r#type: Option<String>,
    /// Sort by: "price", "name", "newest"
    pub sort: Option<String>,
    /// Filter by capability: "edit" for models supporting image input
    pub capability: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelsSearchParams {
    /// Search query (matches model name, ID, or description)
    pub query: String,
    /// Model type: "image" (default), "vlm", or "all"
    pub r#type: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelsInfoParams {
    /// Model ID (e.g., "google/gemini-3.1-flash-image-preview")
    pub model_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CostParams {
    /// Model ID to estimate cost for
    pub model_id: String,
    /// Aspect ratio (e.g., "1:1", "16:9", "9:16")
    pub aspect_ratio: Option<String>,
    /// Image size: "0.5K", "1K", "2K", "4K"
    pub size: Option<String>,
    /// Prompt text (used to estimate input token cost)
    pub prompt: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GenerateParams {
    /// Text prompt describing the image to generate
    pub prompt: String,
    /// Model ID (e.g., "google/gemini-3.1-flash-image-preview")
    pub model: Option<String>,
    /// Aspect ratio (e.g., "1:1", "16:9")
    pub aspect_ratio: Option<String>,
    /// Image size: "0.5K", "1K", "2K", "4K"
    pub size: Option<String>,
    /// Output file path (auto-generated if omitted)
    pub output: Option<String>,
    /// Random seed for reproducibility
    pub seed: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditParams {
    /// Path to the input image to edit
    pub input: String,
    /// Instructions for how to edit the image
    pub prompt: String,
    /// Model ID (must support image input)
    pub model: Option<String>,
    /// Aspect ratio for output
    pub aspect_ratio: Option<String>,
    /// Image size for output
    pub size: Option<String>,
    /// Output file path
    pub output: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DescribeParams {
    /// Path to the image to analyze
    pub input: String,
    /// Question or instruction about the image (default: "Describe this image in detail.")
    pub prompt: Option<String>,
    /// VLM model ID (default: google/gemini-2.5-flash)
    pub model: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HistoryParams {
    /// Subcommand: "last" or "stats" (omit for recent list)
    pub action: Option<String>,
    /// Number of entries to show (default: 20)
    pub limit: Option<usize>,
    /// Filter by model name substring
    pub model: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExamplesParams {
    /// Model family: "flux", "gemini", "gpt", "seedream", "riverflow" (omit for summary of all families)
    pub family: Option<String>,
    /// Filter by tag (e.g., "portrait", "photorealistic", "nature")
    pub tag: Option<String>,
    /// Filter by category (e.g., "photography", "illustration", "typography")
    pub category: Option<String>,
    /// Return one random example from the filtered set
    pub random: Option<bool>,
}
