pub mod cost;
pub mod credits;
pub mod edit;
pub mod generate;
pub mod history;
pub mod models;
pub mod config_cmd;

use clap::Subcommand;

#[derive(Subcommand)]
pub enum Commands {
    /// List, search, and inspect image generation models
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
    /// Check remaining API credits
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
}

#[derive(Subcommand)]
pub enum ModelsAction {
    /// List all available image generation models
    List {
        /// Sort by: price, name, newest
        #[arg(long, default_value = "name")]
        sort: String,
        /// Filter: edit (models supporting image input), generate (all image output)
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
    /// Create default configuration file
    Init,
}
