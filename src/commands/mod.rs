pub mod config_cmd;
pub mod cost;
pub mod credits;
pub mod describe;
pub mod examples;
pub mod generate;
pub mod history;
pub mod install_skill;
pub mod models;

use crate::api::types::ProviderPreferences;
use crate::config::Config;
use crate::providers::Routing;
use clap::{Args, Subcommand};

/// OpenRouter routing flags (ignored by other providers). Each overrides the
/// matching `[openrouter]` config value.
#[derive(Args, Debug, Clone, Default)]
pub struct RoutingArgs {
    /// Fallback model to try if the primary model fails (repeatable; OpenRouter `models`)
    #[arg(long = "fallback-model", value_name = "MODEL")]
    pub fallback_models: Vec<String>,
    /// Comma-separated upstream provider slugs to try in order (OpenRouter `provider.order`)
    #[arg(long, value_delimiter = ',', value_name = "SLUGS")]
    pub provider_order: Vec<String>,
    /// Only use the providers in --provider-order; don't fall back to others
    #[arg(long)]
    pub no_provider_fallbacks: bool,
    /// Data collection policy: deny = only providers that don't store or train on your data
    #[arg(long, value_parser = ["allow", "deny"])]
    pub data_collection: Option<String>,
    /// Prefer providers by price, throughput or latency (OpenRouter `provider.sort`)
    #[arg(long, value_parser = ["price", "throughput", "latency"])]
    pub provider_sort: Option<String>,
}

impl RoutingArgs {
    /// Merges flags over the `[openrouter]` config section.
    pub fn resolve(self, config: &Config) -> Routing {
        let or = &config.openrouter;
        let pick = |flag: Vec<String>, cfg: &Vec<String>| {
            if flag.is_empty() {
                cfg.clone()
            } else {
                flag
            }
        };
        let order = pick(self.provider_order, &or.provider_order);
        Routing {
            fallback_models: pick(self.fallback_models, &or.fallback_models),
            preferences: ProviderPreferences {
                order: (!order.is_empty()).then_some(order),
                allow_fallbacks: if self.no_provider_fallbacks {
                    Some(false)
                } else {
                    or.allow_fallbacks
                },
                data_collection: self.data_collection.or_else(|| or.data_collection.clone()),
                sort: self.provider_sort.or_else(|| or.sort.clone()),
            },
        }
    }
}

#[derive(Subcommand)]
pub enum Commands {
    /// List, search, and inspect image generation and vision models
    Models {
        #[command(subcommand)]
        action: ModelsAction,
    },
    /// Estimate the cost of generating an image
    Cost {
        /// Model ID (e.g., google/gemini-3.1-flash-image-preview)
        model_id: String,
        /// Aspect ratio
        #[arg(long, default_value = None)]
        aspect_ratio: Option<String>,
        /// Image size (0.5K, 1K, 2K, 4K)
        #[arg(long, default_value = None)]
        size: Option<String>,
        /// Prompt text (used to estimate input token cost)
        #[arg(long)]
        prompt: Option<String>,
        /// Human-readable output
        #[arg(long)]
        human: bool,
    },
    /// Generate an image from a text prompt
    Generate {
        /// Text prompt describing the image
        #[arg(long)]
        prompt: String,
        /// Model ID to use
        #[arg(long)]
        model: Option<String>,
        /// Aspect ratio (e.g., 1:1, 16:9, 9:16)
        #[arg(long)]
        aspect_ratio: Option<String>,
        /// Image size (0.5K, 1K, 2K, 4K)
        #[arg(long)]
        size: Option<String>,
        /// Output file path
        #[arg(long, short)]
        output: Option<String>,
        /// Random seed for reproducibility
        #[arg(long)]
        seed: Option<i64>,
        /// Print the request that would be sent (and a cost estimate) without calling the API
        #[arg(long)]
        dry_run: bool,
        #[command(flatten)]
        routing: RoutingArgs,
    },
    /// Edit an existing image using AI
    Edit {
        /// Path to the input image
        #[arg(long, short)]
        input: String,
        /// Instructions for editing
        #[arg(long)]
        prompt: String,
        /// Model ID to use (must support image input)
        #[arg(long)]
        model: Option<String>,
        /// Aspect ratio for output
        #[arg(long)]
        aspect_ratio: Option<String>,
        /// Image size for output
        #[arg(long)]
        size: Option<String>,
        /// Output file path
        #[arg(long, short)]
        output: Option<String>,
        /// Print the request that would be sent (and a cost estimate) without calling the API
        #[arg(long)]
        dry_run: bool,
        #[command(flatten)]
        routing: RoutingArgs,
    },
    /// Describe/analyze an image using a vision language model
    #[command(visible_alias = "analyze")]
    Describe {
        /// Path to the input image
        #[arg(long, short)]
        input: String,
        /// Question or instruction about the image
        #[arg(long)]
        prompt: Option<String>,
        /// VLM model ID (default: google/gemini-2.5-flash on OpenRouter; first local vision model on Ollama)
        #[arg(long)]
        model: Option<String>,
        /// Return these comma-separated fields as JSON in `structured` (structured output)
        #[arg(long, value_delimiter = ',', value_name = "FIELDS")]
        fields: Vec<String>,
        /// JSON Schema for structured output, inline JSON or a file path
        #[arg(long, value_name = "JSON|PATH")]
        schema: Option<String>,
        /// Print the request that would be sent without calling the API
        #[arg(long)]
        dry_run: bool,
        #[command(flatten)]
        routing: RoutingArgs,
    },
    /// Browse curated prompt examples by model family
    Examples {
        /// Model family: flux, gemini, gpt, seedream, riverflow (omit for summary)
        family: Option<String>,
        /// Filter by tag
        #[arg(long)]
        tag: Option<String>,
        /// Filter by category (photography, illustration, portrait, etc.)
        #[arg(long)]
        category: Option<String>,
        /// Show one random example
        #[arg(long)]
        random: bool,
        /// Refresh cached examples from bundled data
        #[arg(long)]
        refresh: bool,
    },
    /// View generation history
    History {
        #[command(subcommand)]
        action: Option<HistoryAction>,
        /// Number of entries to show
        #[arg(long, default_value = "20")]
        limit: usize,
        /// Filter by model name
        #[arg(long)]
        model: Option<String>,
    },
    /// Show account limits and credits (OpenRouter) or check Ollama is reachable
    Account,
    /// Check remaining API credits (OpenRouter)
    Credits {
        /// Human-readable output
        #[arg(long)]
        human: bool,
    },
    /// Manage configuration
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Run as an MCP (Model Context Protocol) server over stdio
    Mcp,
    /// Install the Claude Code skill for imagine
    InstallSkill,
    /// Print a shell completion script (bash, zsh, fish, elvish, powershell)
    Completions {
        /// Target shell
        shell: clap_complete::Shell,
    },
}

#[derive(Subcommand)]
pub enum ModelsAction {
    /// List available models
    List {
        /// Model type: image, vlm, all (default: image; vlm with --provider ollama)
        #[arg(long)]
        r#type: Option<String>,
        /// Sort by: price, name, newest
        #[arg(long, default_value = "name")]
        sort: String,
        /// Filter: edit (models supporting image input)
        #[arg(long)]
        capability: Option<String>,
        /// Human-readable table output
        #[arg(long)]
        human: bool,
        /// Force refresh from API (ignore cache)
        #[arg(long)]
        refresh: bool,
    },
    /// Search models by name or description
    Search {
        /// Search query
        query: String,
        /// Model type: image, vlm, all (default: image; vlm with --provider ollama)
        #[arg(long)]
        r#type: Option<String>,
        /// Human-readable output
        #[arg(long)]
        human: bool,
    },
    /// Get detailed information about a specific model
    Info {
        /// Model ID (e.g., google/gemini-3.1-flash-image-preview)
        model_id: String,
        /// Human-readable output
        #[arg(long)]
        human: bool,
    },
}

#[derive(Subcommand)]
pub enum HistoryAction {
    /// Show the last generation
    Last,
    /// Show cost and usage statistics
    Stats,
}

#[derive(Subcommand)]
pub enum ConfigAction {
    /// Show current configuration
    Show,
    /// Set a configuration value
    Set {
        /// Configuration key
        key: String,
        /// Configuration value
        value: String,
    },
    /// Create default configuration file (leaves an existing one unchanged)
    Init {
        /// Overwrite an existing config file
        #[arg(long)]
        force: bool,
    },
}
