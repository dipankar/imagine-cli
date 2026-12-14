pub mod config_cmd;
pub mod cost;
pub mod credits;
pub mod describe;
pub mod examples;
pub mod generate;
pub mod history;
pub mod install_skill;
pub mod models;

use clap::Subcommand;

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
    },
    /// Describe/analyze an image using a vision language model
    Describe {
        /// Path to the input image
        #[arg(long, short)]
        input: String,
        /// Question or instruction about the image
        #[arg(long)]
        prompt: Option<String>,
        /// VLM model ID to use (default: google/gemini-2.5-flash)
        #[arg(long)]
        model: Option<String>,
        /// Print the request that would be sent without calling the API
        #[arg(long)]
        dry_run: bool,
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
        /// Model type: image (default), vlm, all
        #[arg(long, default_value = "image")]
        r#type: String,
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
        /// Model type: image (default), vlm, all
        #[arg(long, default_value = "image")]
        r#type: String,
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
