use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelsListParams {
    /// Model type: "image", "vlm", or "all" (default "image"; "vlm" for ollama)
    pub r#type: Option<String>,
    /// Sort by: "price", "name", "newest"
    pub sort: Option<String>,
    /// Filter by capability: "edit" for models supporting image input
    pub capability: Option<String>,
    /// Provider: "openrouter" (default) or "ollama" (local vision models)
    pub provider: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelsSearchParams {
    /// Search query (matches model name, ID, or description)
    pub query: String,
    /// Model type: "image" (default), "vlm", or "all"
    pub r#type: Option<String>,
    /// Provider: "openrouter" (default) or "ollama" (local vision models)
    pub provider: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelsInfoParams {
    /// Model ID (e.g., "google/gemini-3.1-flash-image-preview")
    pub model_id: String,
    /// Provider: "openrouter" (default) or "ollama" (local vision models)
    pub provider: Option<String>,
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
    /// Provider: "openrouter" (default) or "ollama" (local vision models)
    pub provider: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GenerateParams {
    /// Text prompt describing the image to generate
    pub prompt: String,
    /// Provider: "openrouter" (default). Ollama cannot generate images.
    pub provider: Option<String>,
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
    /// Print the request and a cost estimate without calling the API
    pub dry_run: Option<bool>,
    /// OpenRouter: fallback model IDs to try in order if the primary fails
    pub fallback_models: Option<Vec<String>>,
    /// OpenRouter: upstream provider slugs to try in order
    pub provider_order: Option<Vec<String>>,
    /// OpenRouter: set false to use only provider_order providers
    pub allow_fallbacks: Option<bool>,
    /// OpenRouter: "deny" to use only providers that don't store or train on data
    pub data_collection: Option<String>,
    /// OpenRouter: prefer providers by "price", "throughput" or "latency"
    pub provider_sort: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditParams {
    /// Path to the input image to edit
    pub input: String,
    /// Provider: "openrouter" (default). Ollama cannot edit images.
    pub provider: Option<String>,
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
    /// Print the request and a cost estimate without calling the API
    pub dry_run: Option<bool>,
    /// OpenRouter: fallback model IDs to try in order if the primary fails
    pub fallback_models: Option<Vec<String>>,
    /// OpenRouter: upstream provider slugs to try in order
    pub provider_order: Option<Vec<String>>,
    /// OpenRouter: set false to use only provider_order providers
    pub allow_fallbacks: Option<bool>,
    /// OpenRouter: "deny" to use only providers that don't store or train on data
    pub data_collection: Option<String>,
    /// OpenRouter: prefer providers by "price", "throughput" or "latency"
    pub provider_sort: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DescribeParams {
    /// Path to the image to analyze
    pub input: String,
    /// Question or instruction about the image (default: "Describe this image in detail.")
    pub prompt: Option<String>,
    /// VLM model ID (default: google/gemini-2.5-flash; on Ollama the first local vision model)
    pub model: Option<String>,
    /// Return these fields as a JSON object in `structured`
    pub fields: Option<Vec<String>>,
    /// JSON Schema object for structured output (alternative to fields)
    pub schema: Option<serde_json::Value>,
    /// Provider: "openrouter" (default) or "ollama" (local vision models)
    pub provider: Option<String>,
    /// Print the request and a cost estimate without calling the API
    pub dry_run: Option<bool>,
    /// OpenRouter: fallback model IDs to try in order if the primary fails
    pub fallback_models: Option<Vec<String>>,
    /// OpenRouter: upstream provider slugs to try in order
    pub provider_order: Option<Vec<String>>,
    /// OpenRouter: set false to use only provider_order providers
    pub allow_fallbacks: Option<bool>,
    /// OpenRouter: "deny" to use only providers that don't store or train on data
    pub data_collection: Option<String>,
    /// OpenRouter: prefer providers by "price", "throughput" or "latency"
    pub provider_sort: Option<String>,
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

#[derive(Debug, Deserialize, JsonSchema, Default)]
pub struct AccountParams {
    /// Provider: "openrouter" (default) or "ollama" (local vision models)
    pub provider: Option<String>,
}

/// Routing and dry-run options shared by generate, edit and describe.
pub struct CallOptions<'a> {
    pub dry_run: Option<bool>,
    pub fallback_models: &'a Option<Vec<String>>,
    pub provider_order: &'a Option<Vec<String>>,
    pub allow_fallbacks: Option<bool>,
    pub data_collection: &'a Option<String>,
    pub provider_sort: &'a Option<String>,
}

impl CallOptions<'_> {
    pub fn push_args(&self, args: &mut Vec<String>) {
        if self.dry_run.unwrap_or(false) {
            args.push("--dry-run".to_string());
        }
        for m in self.fallback_models.iter().flatten() {
            args.push(format!("--fallback-model={m}"));
        }
        if let Some(order) = self.provider_order.as_ref().filter(|o| !o.is_empty()) {
            args.push(format!("--provider-order={}", order.join(",")));
        }
        if self.allow_fallbacks == Some(false) {
            args.push("--no-provider-fallbacks".to_string());
        }
        if let Some(dc) = self.data_collection {
            args.push(format!("--data-collection={dc}"));
        }
        if let Some(sort) = self.provider_sort {
            args.push(format!("--provider-sort={sort}"));
        }
    }
}

macro_rules! call_options {
    ($p:expr) => {
        $crate::mcp::tools::CallOptions {
            dry_run: $p.dry_run,
            fallback_models: &$p.fallback_models,
            provider_order: &$p.provider_order,
            allow_fallbacks: $p.allow_fallbacks,
            data_collection: &$p.data_collection,
            provider_sort: &$p.provider_sort,
        }
    };
}
pub(crate) use call_options;

pub fn push_provider(args: &mut Vec<String>, provider: &Option<String>) {
    if let Some(p) = provider {
        args.push(format!("--provider={p}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_options_become_cli_flags() {
        let p: DescribeParams = serde_json::from_value(serde_json::json!({
            "input": "a.png",
            "dry_run": true,
            "fallback_models": ["a/b", "c/d"],
            "provider_order": ["x", "y"],
            "allow_fallbacks": false,
            "data_collection": "deny",
            "provider_sort": "price"
        }))
        .unwrap();
        let mut args = vec![];
        call_options!(p).push_args(&mut args);
        assert_eq!(
            args,
            [
                "--dry-run",
                "--fallback-model=a/b",
                "--fallback-model=c/d",
                "--provider-order=x,y",
                "--no-provider-fallbacks",
                "--data-collection=deny",
                "--provider-sort=price"
            ]
        );
        let mut args = vec![];
        push_provider(&mut args, &Some("ollama".into()));
        assert_eq!(args, ["--provider=ollama"]);
    }
}
